// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the scenarios know of the saga (docs/adr/0182): the orders a client places, one session per
//! order, and the stock they reserve, one session per item, two keyed pools of one server bound to
//! each other over its store (tests/server/deployments/saga).
//!
//! The machines are documents (tests/server/documents/orders.scxml and stock.scxml). What they do is
//! a saga (Garcia-Molina and Salem, "Sagas", SIGMOD 1987), each step one session's transaction:
//!
//! * [`ORDER`] (`{"key", "items": [..]}`) is answered at once ([`ORDERED`]), and its session
//!   reserves the items one after another, waiting for each answer.
//! * The stock session of an item holds a unit for at most [`UNITS`] orders, refuses one more, and
//!   takes a unit back when an order releases it.
//! * An order whose items were all reserved is confirmed. One refused an item compensates: it
//!   releases every item it reserved. A reserve the binding refuses at admit, its queue's window
//!   full (D6), ends the order unsent, compensating as a refused one does. Either way the order
//!   tells its client how it ended ([`SETTLED`]): a send that answers the request later, not a reply.
//!
//! A reserve, its answer and a release reach their session once, whatever kills the server: each
//! is appended to its queue by the write that keeps the state that sent it (D2), and taken in by a
//! session that keeps the queue's position with what it did (D3). [`audit`] holds what a store
//! keeps to that.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json;
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_session_store::{Queue, QueueStore, SessionStore, SqliteStore};

use crate::shape;
use crate::wire::Seen;

/// The machine whose sessions are the orders, keyed by the `key` field of the client's requests.
pub const ORDERS: &str = "orders";
/// The machine whose sessions are the items of stock, keyed by the `item` field of what the
/// orders send.
pub const STOCK: &str = "stock";

/// The field an order is keyed by.
pub const KEY_FIELD: &str = "key";

/// The client's request to place an order: `{"key", "items": [..]}`.
pub const ORDER: &str = "service.request.order";
/// Its reply, at once: `{"key", "accepted"}`, `accepted` false for a second request of one
/// order that reached its session.
pub const ORDERED: &str = "service.response.order";
/// How an order ended, sent to the client once it did: `{"key", "outcome"}`.
pub const SETTLED: &str = "settled";

/// How many orders one item holds at once: the capacity of `held` in stock.scxml.
pub const UNITS: usize = 5;

/// The items the scenarios' orders reserve.
pub const ITEMS: [&str; 4] = ["i0", "i1", "i2", "i3"];

/// How an order ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// Every item was reserved.
    Confirmed,
    /// An item had no unit left; what was reserved was released.
    Refused,
    /// A reserve was refused at admit, its queue's window full; what was reserved was released.
    Unsent,
}

impl Outcome {
    pub const EVERY: [Outcome; 3] = [Outcome::Confirmed, Outcome::Refused, Outcome::Unsent];

    /// The outcome's name: the state of orders.scxml an order that ended so stands in, and what its
    /// client is told.
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Confirmed => "confirmed",
            Outcome::Refused => "refused",
            Outcome::Unsent => "unsent",
        }
    }

    pub fn parse(name: &str) -> Option<Outcome> {
        Outcome::EVERY
            .into_iter()
            .find(|outcome| outcome.name() == name)
    }
}

/// The data of the client's [`ORDER`] of `items` under `key`.
pub fn order_data(key: &str, items: &[String]) -> String {
    let items: Vec<String> = items.iter().map(|item| json::quote(item)).collect();
    format!(
        r#"{{"{KEY_FIELD}":{},"items":[{}]}}"#,
        json::quote(key),
        items.join(",")
    )
}

/// The state of orders.scxml an order that awaits a reserve's answer stands in.
const RESERVING: &str = "reserving";

/// What an order holds, as its saved state keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Order {
    /// The items it reserves, in the order it reserves them.
    pub items: Vec<String>,
    /// The items reserved: the first of `items`, in their order.
    pub reserved: Vec<String>,
    /// Whether the reserve of the next item is out, its answer awaited.
    pub waiting: bool,
    /// How it ended, once it did.
    pub outcome: Option<Outcome>,
    /// How many requests to place it the session took in: one, since a repeat the client sends is
    /// answered by the duplicate window with the first reply.
    pub placed: u64,
}

impl Order {
    /// What `state`, an order's saved state, holds: how it ended, or that it waits, by the state of
    /// orders.scxml it stands in. A state of another machine keeps no such variables and is refused.
    pub fn from_state(state: &SavedState) -> Result<Order, String> {
        let stands_in = |name: &str| state.configuration.iter().any(|active| active == name);
        Ok(Order {
            items: shape::texts(state, "items")?,
            reserved: shape::texts(state, "reserved")?,
            waiting: stands_in(RESERVING),
            outcome: Outcome::EVERY
                .into_iter()
                .find(|outcome| stands_in(outcome.name())),
            placed: shape::number(state, "placed")?,
        })
    }

    /// The items whose stock took in a reserve of the order: every one reserved, and the one that
    /// refused it, when one did.
    pub fn reached(&self) -> &[String] {
        let reached = match self.outcome {
            Some(Outcome::Refused) => self.reserved.len() + 1,
            _ => self.reserved.len(),
        };
        &self.items[..reached.min(self.items.len())]
    }
}

/// What an item of stock holds, as its saved state keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shelf {
    /// The orders it holds a unit for, in the order reserved.
    pub held: Vec<String>,
    /// Every order whose reserve it took in, in the order taken in: an order twice is a reserve
    /// taken in twice.
    pub reserves: Vec<String>,
    /// Every order whose release it took in, in the order taken in.
    pub releases: Vec<String>,
}

impl Shelf {
    /// What `state`, an item's saved state, holds; refused for a state of another machine, which
    /// keeps no such variables.
    pub fn from_state(state: &SavedState) -> Result<Shelf, String> {
        Ok(Shelf {
            held: shape::texts(state, "held")?,
            reserves: shape::texts(state, "reserves")?,
            releases: shape::texts(state, "releases")?,
        })
    }
}

/// What `store`, a machine's handle, keeps of its session `key`, read by `from_state` from its
/// last durable checkpoint; `None` when it keeps no such session.
pub(crate) fn read<S, V>(
    store: &S,
    key: &str,
    from_state: fn(&SavedState) -> Result<V, String>,
) -> Result<Option<V>, String>
where
    S: SessionStore + ?Sized,
{
    let Some(loaded) = checkpoint::load(store, key).map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    from_state(&loaded.checkpoint.state).map(Some)
}

/// How the client was told each order ended, by the order's key, read from `notices`: what the
/// server sent it that answers no request, in the order read. Refused when a notice is no
/// settlement, or a copy of one order's settlement is other bytes than its first: a settlement
/// sent again after a kill is the envelope the checkpoint held, byte for byte.
pub fn settled(notices: &[Seen]) -> Result<BTreeMap<String, Outcome>, String> {
    let mut first: BTreeMap<String, (&Seen, Outcome)> = BTreeMap::new();
    for seen in notices {
        if seen.event != SETTLED {
            return Err(format!("a notice {} that is no settlement", seen.event));
        }
        let data = json::parse(&seen.data)
            .map_err(|_| format!("a settlement whose data is {}", seen.data))?;
        let outcome = Outcome::parse(&shape::member_text(&data, "outcome"))
            .ok_or_else(|| format!("a settlement with no outcome: {}", seen.data))?;
        match first.entry(shape::member_text(&data, KEY_FIELD)) {
            Entry::Occupied(earlier) => {
                let (earlier_seen, _) = earlier.get();
                if earlier_seen.bytes != seen.bytes {
                    return Err(format!(
                        "the order {} was settled {} and again {}",
                        earlier.key(),
                        earlier_seen.data,
                        seen.data
                    ));
                }
            }
            Entry::Vacant(vacant) => {
                vacant.insert((seen, outcome));
            }
        }
    }
    Ok(first
        .into_iter()
        .map(|(key, (_, outcome))| (key, outcome))
        .collect())
}

/// Whether both queues of `store` hold nothing: every envelope appended to them was taken in,
/// and their readers' marks passed it. A store that cannot be read holds something as far as
/// this says.
pub fn queues_empty<S: QueueStore + ?Sized>(store: &S) -> bool {
    [(ORDERS, STOCK), (STOCK, ORDERS)]
        .into_iter()
        .all(|(sender, receiver)| {
            store
                .queue_depth(Queue { sender, receiver })
                .is_ok_and(|depth| depth == 0)
        })
}

/// What [`audit`] counted of the orders it held to the saga.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub confirmed: usize,
    pub refused: usize,
    pub unsent: usize,
    /// The orders that ended refused or unsent after an item was reserved, and so released one.
    pub compensated: usize,
}

/// Hold what `store` keeps of `placed`, each order's key and its items as the client placed it,
/// to the saga, given `settled`, how the client was told each ended ([`settled`]):
///
/// * every order placed ended, its session having taken its request in once, and its client was
///   told how;
/// * a confirmed order reserved every item; a refused or unsent one the first of them, and no
///   reserve is out;
/// * each item took in a reserve of exactly the orders that reached it and a release of exactly
///   the orders that compensated it, each once (none lost, none taken in twice), and holds a unit
///   for exactly the confirmed orders that name it, never more than [`UNITS`];
/// * both queues hold nothing ([`queues_empty`]).
///
/// Answers the count of each outcome, or the first rule broken.
pub fn audit(
    store: &SqliteStore,
    placed: &[(String, Vec<String>)],
    settled: &BTreeMap<String, Outcome>,
) -> Result<Tally, String> {
    let (orders, stock) = (store.of_machine(ORDERS), store.of_machine(STOCK));
    let mut tally = Tally::default();
    let mut reached: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut held: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut released: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut kept: BTreeMap<String, Order> = BTreeMap::new();
    for (key, items) in placed {
        let order = read(&orders, key, Order::from_state)?
            .ok_or_else(|| format!("the store keeps no order {key}"))?;
        kept.insert(key.clone(), order.clone());
        if order.items != *items || order.placed != 1 {
            return Err(format!(
                "the order {key}, placed once with {items:?}, holds {order:?}"
            ));
        }
        let Some(outcome) = order.outcome else {
            return Err(format!("the order {key} never ended: {order:?}"));
        };
        if settled.get(key) != Some(&outcome) {
            return Err(format!(
                "the order {key} ended {} and its client was told {:?}",
                outcome.name(),
                settled.get(key)
            ));
        }
        let all = order.reserved.len() == items.len();
        if order.waiting
            || !items.starts_with(&order.reserved)
            || all != (outcome == Outcome::Confirmed)
        {
            return Err(format!(
                "the order {key} ended {} holding {order:?}",
                outcome.name()
            ));
        }
        for item in order.reached() {
            reached.entry(item.clone()).or_default().insert(key.clone());
        }
        match outcome {
            Outcome::Confirmed => {
                tally.confirmed += 1;
                for item in &order.items {
                    held.entry(item.clone()).or_default().insert(key.clone());
                }
            }
            Outcome::Refused | Outcome::Unsent => {
                if outcome == Outcome::Refused {
                    tally.refused += 1;
                } else {
                    tally.unsent += 1;
                }
                if !order.reserved.is_empty() {
                    tally.compensated += 1;
                }
                for item in &order.reserved {
                    released
                        .entry(item.clone())
                        .or_default()
                        .insert(key.clone());
                }
            }
        }
    }
    let items: BTreeSet<&String> = placed.iter().flat_map(|(_, items)| items).collect();
    for item in items {
        let shelf = read(&stock, item, Shelf::from_state)?.unwrap_or_default();
        let once = |what: &str, orders: &[String]| -> Result<BTreeSet<String>, String> {
            let set: BTreeSet<String> = orders.iter().cloned().collect();
            if set.len() == orders.len() {
                Ok(set)
            } else {
                Err(format!(
                    "the item {item} took in a {what} of one order twice: {orders:?}"
                ))
            }
        };
        let of =
            |made: &BTreeMap<String, BTreeSet<String>>| made.get(item).cloned().unwrap_or_default();
        for (what, taken, wanted) in [
            ("reserve", shelf.reserves.as_slice(), of(&reached)),
            ("release", shelf.releases.as_slice(), of(&released)),
            ("unit", shelf.held.as_slice(), of(&held)),
        ] {
            let taken = once(what, taken)?;
            if taken != wanted {
                // What each order on one side and not the other holds, which says how it ended
                // and how far it got.
                let apart: Vec<String> = taken
                    .symmetric_difference(&wanted)
                    .map(|key| format!("{key} holds {:?}", kept.get(key)))
                    .collect();
                return Err(format!(
                    "the item {item} holds a {what} of {taken:?}, and the orders that make one \
                     are {wanted:?}: {}",
                    apart.join("; ")
                ));
            }
        }
        if shelf.held.len() > UNITS {
            return Err(format!(
                "the item {item} holds {} orders, past its {UNITS} units",
                shelf.held.len()
            ));
        }
    }
    for (sender, receiver) in [(ORDERS, STOCK), (STOCK, ORDERS)] {
        let depth = store
            .queue_depth(Queue { sender, receiver })
            .map_err(|failure| failure.to_string())?;
        if depth != 0 {
            return Err(format!(
                "the queue from {sender} to {receiver} holds {depth} envelopes not taken in"
            ));
        }
    }
    Ok(tally)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_mesh::generated::pattern_kind::PatternKind;
    use sce_rust_runtime::json::Value;

    fn texts(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// The variables an order's machine saves, standing in `state`.
    fn order_in(state: &str) -> SavedState {
        shape::saved(
            "the shape of orders.scxml",
            state,
            "orders-o1".to_string(),
            vec![
                (
                    "items".to_string(),
                    shape::texts_value(&texts(&["i0", "i1"])),
                ),
                ("reserved".to_string(), shape::texts_value(&texts(&["i0"]))),
                ("placed".to_string(), Value::Number("1".to_string())),
            ],
            Vec::new(),
        )
    }

    /// An order is read by the state it stands in: waiting in `reserving`, ended in the state each
    /// outcome names, and neither in the state it starts in. Red if a name of a state in
    /// orders.scxml and an outcome's name part.
    #[test]
    fn an_order_and_a_shelf_are_read_back_from_the_states_they_save() {
        let ended = Order {
            items: texts(&["i0", "i1"]),
            reserved: texts(&["i0"]),
            waiting: false,
            outcome: Some(Outcome::Refused),
            placed: 1,
        };
        for outcome in Outcome::EVERY {
            assert_eq!(
                Order::from_state(&order_in(outcome.name())),
                Ok(Order {
                    outcome: Some(outcome),
                    ..ended.clone()
                })
            );
        }
        let open = Order {
            outcome: None,
            ..ended
        };
        assert_eq!(Order::from_state(&order_in("open")), Ok(open.clone()));
        assert_eq!(
            Order::from_state(&order_in(RESERVING)),
            Ok(Order {
                waiting: true,
                ..open
            })
        );

        let shelf = Shelf {
            held: texts(&["o2"]),
            reserves: texts(&["o1", "o2"]),
            releases: texts(&["o1"]),
        };
        let state = shape::saved(
            "the shape of stock.scxml",
            "open",
            "stock-i0".to_string(),
            vec![
                ("held".to_string(), shape::texts_value(&shelf.held)),
                ("reserves".to_string(), shape::texts_value(&shelf.reserves)),
                ("releases".to_string(), shape::texts_value(&shelf.releases)),
            ],
            Vec::new(),
        );
        assert_eq!(Shelf::from_state(&state), Ok(shelf));
        assert!(
            Order::from_state(&state).is_err(),
            "an item's state is no order's"
        );
    }

    /// The items a reserve of an order reached: those reserved, and the one that refused it; a
    /// reserve refused at admit reached none. Red if an unsent order counts its last reserve.
    #[test]
    fn an_order_reached_what_it_reserved_and_what_refused_it() {
        let order = |reserved: &[&str], outcome| Order {
            items: texts(&["i0", "i1", "i2"]),
            reserved: texts(reserved),
            waiting: false,
            outcome: Some(outcome),
            placed: 1,
        };
        assert_eq!(order(&["i0"], Outcome::Refused).reached(), ["i0", "i1"]);
        assert_eq!(order(&["i0"], Outcome::Unsent).reached(), ["i0"]);
        assert_eq!(
            order(&["i0", "i1", "i2"], Outcome::Confirmed).reached(),
            ["i0", "i1", "i2"]
        );
        for outcome in Outcome::EVERY {
            assert_eq!(Outcome::parse(outcome.name()), Some(outcome));
        }
        assert_eq!(Outcome::parse("held"), None);
    }

    #[test]
    fn an_orders_data_names_its_key_and_its_items() {
        assert_eq!(
            order_data("o1", &texts(&["i0", "i3"])),
            r#"{"key":"o1","items":["i0","i3"]}"#
        );
    }

    fn settlement(key: &str, outcome: &str, id: u8) -> Seen {
        let data = format!(r#"{{"key":"{key}","outcome":"{outcome}"}}"#);
        Seen {
            bytes: [data.as_bytes(), &[id]].concat(),
            id: [id; 16],
            event: SETTLED.to_string(),
            pattern: PatternKind::FireForget,
            status: None,
            wire_id: None,
            data,
            reason: None,
        }
    }

    /// A settlement read again is its first copy; another is refused, as is a notice that is no
    /// settlement. Red if a copy with other bytes passes.
    #[test]
    fn a_settlement_is_read_once_and_its_copies_are_its_first() {
        let first = settlement("o1", "confirmed", 1);
        let read = settled(&[first.clone(), settlement("o2", "unsent", 2), first.clone()]);
        assert_eq!(
            read,
            Ok(BTreeMap::from([
                ("o1".to_string(), Outcome::Confirmed),
                ("o2".to_string(), Outcome::Unsent)
            ]))
        );
        assert!(settled(&[first.clone(), settlement("o1", "refused", 1)]).is_err());
        let stray = Seen {
            event: ORDERED.to_string(),
            ..first
        };
        assert!(settled(&[stray]).is_err());
    }
}
