// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two keyed pools of one server bound to each other over its store (docs/adr/0182): the orders a
//! client places, one session per order, and the stock they reserve, one session per item.
//!
//! Both machines are written by hand in the shape a generated machine has to the pool, as the
//! ledger is ([`crate::ledger`]). What they do is a saga (Garcia-Molina and Salem, "Sagas",
//! SIGMOD 1987), each step one session's transaction, of the kind a deployment's documents state
//! across aggregates:
//!
//! * [`ORDER`] (`{"key", "items": [..]}`) is answered at once ([`ORDERED`]), and its session
//!   reserves the items one after another: it sends the stock [`RESERVE`] for the next item and
//!   waits for the answer the item's session sends to its origin, `mesh://orders/<key>`.
//! * The stock session of an item holds at most [`UNITS`] orders: it answers [`RESERVED`] while it
//!   has room and [`REFUSED`] when it has none, and lets an order go at [`RELEASE`].
//! * An order whose items were all reserved is confirmed. One refused an item compensates: it sends
//!   [`RELEASE`] for every item it reserved. A reserve the binding refuses at admit, its queue's
//!   window full (D6), is told to the order as `error.communication`, and the order ends unsent,
//!   compensating as a refused one does. Either way the order tells its client how it ended
//!   ([`SETTLED`]): a send that answers the request later, not a reply.
//!
//! A reserve, its answer and a release reach their session once, whatever kills the server: each
//! is appended to its queue by the write that keeps the state that sent it (D2), and taken in by a
//! session that keeps the queue's position with what it did (D3). [`audit`] holds what a store
//! keeps to that.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use sce_rust_mesh::checkpoint;
use sce_rust_mesh::endpoint::{EngineCall, Environment, Transport, MESH_ORIGIN_SCHEME};
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::peers::{KeyFrom, Machine, Peer, PeerLink};
use sce_rust_mesh::pool::{SessionEndpoint, SessionFactory, SessionMachine};
use sce_rust_mesh::router::{PeerConfig, Responders};
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_session_store::{Queue, QueueStore, SessionStore, SqliteStore};

use crate::ledger::{client, keyed, Binding, CLIENT, MAX_KEY_BYTES};
use crate::shape;
use crate::wire::Seen;

/// The machine whose sessions are the orders, keyed by the `key` field of the client's requests.
pub const ORDERS: &str = "orders";
/// The machine whose sessions are the items of stock, keyed by the `item` field of what the
/// orders send.
pub const STOCK: &str = "stock";

/// The field an order is keyed by.
pub const KEY_FIELD: &str = "key";
/// The field an item of stock is keyed by.
pub const ITEM_FIELD: &str = "item";

/// The client's request to place an order: `{"key", "items": [..]}`.
pub const ORDER: &str = "service.request.order";
/// Its reply, at once: `{"key", "accepted"}`, `accepted` false for a second request of one
/// order that reached its session.
pub const ORDERED: &str = "service.response.order";
/// How an order ended, sent to the client once it did: `{"key", "outcome"}`.
pub const SETTLED: &str = "settled";
/// An order's request to the stock session of an item: `{"item", "order"}`.
pub const RESERVE: &str = "stock.reserve";
/// The item's answer that it holds a unit for the order: `{"item", "order"}`.
pub const RESERVED: &str = "stock.reserved";
/// The item's answer that it has no unit left for the order: `{"item", "order"}`.
pub const REFUSED: &str = "stock.refused";
/// An order's compensation: the item lets it go (`{"item", "order"}`).
pub const RELEASE: &str = "stock.release";
/// What a send refused at admit is told as (SCE_MESH.md section 16.7 row 9).
pub const COMMUNICATION: &str = "error.communication";

/// How many orders one item holds at once.
pub const UNITS: usize = 5;

/// The items the scenarios' orders reserve.
pub const ITEMS: [&str; 4] = ["i0", "i1", "i2", "i3"];

/// deploy.yaml's `window` of the orders' binding to the stock in the wide build: more envelopes
/// than any scenario's orders send at once, so no reserve is refused at admit.
pub const WIDE: u32 = 1_024;

/// The window of the narrow build: one envelope not yet taken in. Its scenario places orders of
/// one item each, so no order has a release to send through a full window.
pub const NARROW: u32 = 1;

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
    pub fn name(self) -> &'static str {
        match self {
            Outcome::Confirmed => "confirmed",
            Outcome::Refused => "refused",
            Outcome::Unsent => "unsent",
        }
    }

    pub fn parse(name: &str) -> Option<Outcome> {
        [Outcome::Confirmed, Outcome::Refused, Outcome::Unsent]
            .into_iter()
            .find(|outcome| outcome.name() == name)
    }
}

/// The binding of one machine of the saga to `peer` over the store, as deploy.yaml would declare
/// it (`transport: store` with `window`), the peer's sessions keyed by its `field`: a session
/// drops a repeat by the position it keeps, so the core's duplicate window does not run, and
/// nothing on it is a reply.
fn over_store(
    peer: &'static str,
    responders: &'static [&'static str],
    window: u32,
    field: &'static str,
) -> Peer {
    Peer {
        name: peer,
        config: PeerConfig {
            transport: "store",
            buffer: None,
            retry: None,
            stamp_sequence: false,
            delivery: Delivery {
                dedup: false,
                ordered: false,
            },
            responders: Responders::Named(responders),
            deadline_ms: None,
            reply_events: &[],
            causal: None,
        },
        link: PeerLink::Store {
            window,
            key_from: KeyFrom::Field(field),
            max_key_bytes: MAX_KEY_BYTES,
        },
    }
}

/// The orders as deploy.yaml would declare them: the client, reached over `binding` and answered
/// [`ORDERED`], and the stock over the store, its queue `window` envelopes wide; a keyed pool
/// whose key is the [`KEY_FIELD`] of the client's requests.
pub fn orders(binding: Binding, window: u32, idle_ms: u64) -> Machine {
    let peers: &'static [Peer] = Box::leak(Box::new([
        client(binding, &[ORDERED]),
        over_store(STOCK, &[STOCK], window, ITEM_FIELD),
    ]));
    keyed(ORDERS, peers, KEY_FIELD, idle_ms)
}

/// The stock as deploy.yaml would declare it: the orders over the store, answered at the origin of
/// each order's session; a keyed pool whose key is the [`ITEM_FIELD`] of what the orders send.
pub fn stock(idle_ms: u64) -> Machine {
    let peers: &'static [Peer] =
        Box::leak(Box::new([over_store(ORDERS, &[ORDERS], WIDE, KEY_FIELD)]));
    keyed(STOCK, peers, ITEM_FIELD, idle_ms)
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

/// The data of what an order and an item send each other: the item and the order.
fn item_data(item: &str, order: &str) -> String {
    format!(
        r#"{{"{ITEM_FIELD}":{},"order":{}}}"#,
        json::quote(item),
        json::quote(order)
    )
}

/// Whether the `error.communication` whose data is `data` tells of a send this machine made
/// that went nowhere (SCE_MESH.md section 16.7): a row that names its `source` tells instead of
/// what that peer sent this machine. So does `restored` (row 17), raised after a restore from a
/// checkpoint that is not clean for each peer whose route can lose what it sent, the client's
/// here: an order restored waiting for its reserve's answer sent that reserve by the write that
/// kept the checkpoint (docs/adr/0182, D2), and the answer, sent over the store, still comes (D3),
/// so the restore tells the stock peer nothing.
fn tells_of_a_send(data: &Value) -> bool {
    data.member("source").is_none()
}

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
    /// What `state`, an order's saved state, holds; refused for a state of another machine.
    pub fn from_state(state: &SavedState) -> Result<Order, String> {
        if state.shape != ORDERS {
            return Err(format!(
                "a state of shape {} is not an order's",
                state.shape
            ));
        }
        let outcome = match shape::text(state, "outcome")?.as_str() {
            "" => None,
            name => Some(Outcome::parse(name).ok_or_else(|| format!("an outcome {name}"))?),
        };
        Ok(Order {
            items: shape::texts(state, "items")?,
            reserved: shape::texts(state, "reserved")?,
            waiting: shape::flag(state, "waiting")?,
            outcome,
            placed: shape::number(state, "placed")?,
        })
    }

    /// The saved state of the order `key` holding this.
    pub fn to_state(&self, key: &str) -> SavedState {
        let outcome = self.outcome.map_or("", Outcome::name);
        shape::saved(
            ORDERS,
            "open",
            format!("{ORDERS}-{key}"),
            vec![
                ("items".to_string(), shape::texts_value(&self.items)),
                ("reserved".to_string(), shape::texts_value(&self.reserved)),
                ("waiting".to_string(), Value::Bool(self.waiting)),
                ("outcome".to_string(), Value::Text(outcome.to_string())),
                ("placed".to_string(), Value::Number(self.placed.to_string())),
            ],
            Vec::new(),
        )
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
    /// What `state`, an item's saved state, holds; refused for a state of another machine.
    pub fn from_state(state: &SavedState) -> Result<Shelf, String> {
        if state.shape != STOCK {
            return Err(format!("a state of shape {} is not an item's", state.shape));
        }
        Ok(Shelf {
            held: shape::texts(state, "held")?,
            reserves: shape::texts(state, "reserves")?,
            releases: shape::texts(state, "releases")?,
        })
    }

    /// The saved state of the item `key` holding this.
    pub fn to_state(&self, key: &str) -> SavedState {
        shape::saved(
            STOCK,
            "open",
            format!("{STOCK}-{key}"),
            vec![
                ("held".to_string(), shape::texts_value(&self.held)),
                ("reserves".to_string(), shape::texts_value(&self.reserves)),
                ("releases".to_string(), shape::texts_value(&self.releases)),
            ],
            Vec::new(),
        )
    }
}

/// How the pool builds an order's session.
#[derive(Debug, Default, Clone, Copy)]
pub struct Orders;

impl<T, E> SessionFactory<T, E> for Orders
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    type Machine = Placing<T, E>;

    fn start(
        &self,
        key: &str,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Placing<T, E>, String> {
        Ok(Placing {
            key: key.to_string(),
            order: Order::default(),
            endpoint: Arc::clone(endpoint),
        })
    }

    fn restore(
        &self,
        key: &str,
        state: &SavedState,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Placing<T, E>, String> {
        Ok(Placing {
            key: key.to_string(),
            order: Order::from_state(state)?,
            endpoint: Arc::clone(endpoint),
        })
    }
}

/// One order's session.
pub struct Placing<T, E> {
    key: String,
    order: Order,
    endpoint: SessionEndpoint<T, E>,
}

impl<T: Transport, E: Environment> Placing<T, E> {
    /// The client's request `invoke_id` to place the order of `data`: answered at once, and the
    /// first item reserved. A second request is answered, and changes nothing.
    fn place(&mut self, invoke_id: &str, data: &Value) {
        self.order.placed += 1;
        let first = self.order.placed == 1;
        let answer = format!(
            r#"{{"{KEY_FIELD}":{},"accepted":{first}}}"#,
            json::quote(&self.key)
        );
        shape::send(&self.endpoint, CLIENT, ORDERED, &answer, invoke_id);
        if !first {
            return;
        }
        if let Some(Value::Array(items)) = data.member("items") {
            self.order.items = items
                .iter()
                .filter_map(|item| match item {
                    Value::Text(item) => Some(item.clone()),
                    _ => None,
                })
                .collect();
        }
        self.reserve_next();
    }

    /// Reserve the next item, or confirm the order when none is left.
    fn reserve_next(&mut self) {
        match self.order.items.get(self.order.reserved.len()) {
            Some(item) => {
                let data = item_data(item, &self.key);
                shape::send(&self.endpoint, STOCK, RESERVE, &data, "");
                self.order.waiting = true;
            }
            None => self.settle(Outcome::Confirmed),
        }
    }

    /// The stock session of `item` answered a reserve: the order goes on when it is the reserve
    /// out and it was `reserved`, and compensates when it was refused.
    fn answered(&mut self, item: &str, reserved: bool) {
        let awaited = self.order.waiting
            && self
                .order
                .items
                .get(self.order.reserved.len())
                .is_some_and(|next| next == item);
        if !awaited {
            return;
        }
        self.order.waiting = false;
        if reserved {
            self.order.reserved.push(item.to_string());
            self.reserve_next();
        } else {
            self.compensate(Outcome::Refused);
        }
    }

    /// The reserve out was refused at admit: it was never sent, and the order compensates. Told
    /// of by an `error.communication` that [`tells_of_a_send`] reads in `data`; any other is
    /// none of the reserve's.
    fn unsent(&mut self, data: &Value) {
        if self.order.waiting && tells_of_a_send(data) {
            self.order.waiting = false;
            self.compensate(Outcome::Unsent);
        }
    }

    /// Release every item reserved, and end as `outcome`.
    fn compensate(&mut self, outcome: Outcome) {
        for item in &self.order.reserved {
            let data = item_data(item, &self.key);
            shape::send(&self.endpoint, STOCK, RELEASE, &data, "");
        }
        self.settle(outcome);
    }

    /// End as `outcome`, and tell the client.
    fn settle(&mut self, outcome: Outcome) {
        self.order.outcome = Some(outcome);
        let data = format!(
            r#"{{"{KEY_FIELD}":{},"outcome":{}}}"#,
            json::quote(&self.key),
            json::quote(outcome.name())
        );
        shape::send(&self.endpoint, CLIENT, SETTLED, &data, "");
    }
}

impl<T, E> SessionMachine for Placing<T, E>
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            stepped = true;
            // An order starts no request of its own, so nothing ends one.
            let EngineCall::Raise(event) = call else {
                continue;
            };
            let data = json::parse(&event.metadata.data).unwrap_or(Value::Null);
            let item = shape::member_text(&data, ITEM_FIELD);
            match event.name.as_str() {
                ORDER => self.place(&event.metadata.invoke_id, &data),
                RESERVED => self.answered(&item, true),
                REFUSED => self.answered(&item, false),
                COMMUNICATION => self.unsent(&data),
                // An event the order has no transition for.
                _ => {}
            }
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(self.order.to_state(&self.key))
    }

    fn finished(&self) -> bool {
        false
    }
}

/// How the pool builds an item's session.
#[derive(Debug, Default, Clone, Copy)]
pub struct Shelves;

impl<T, E> SessionFactory<T, E> for Shelves
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    type Machine = Stocking<T, E>;

    fn start(
        &self,
        key: &str,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Stocking<T, E>, String> {
        Ok(Stocking {
            key: key.to_string(),
            shelf: Shelf::default(),
            endpoint: Arc::clone(endpoint),
        })
    }

    fn restore(
        &self,
        key: &str,
        state: &SavedState,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Stocking<T, E>, String> {
        Ok(Stocking {
            key: key.to_string(),
            shelf: Shelf::from_state(state)?,
            endpoint: Arc::clone(endpoint),
        })
    }
}

/// One item's session.
pub struct Stocking<T, E> {
    key: String,
    shelf: Shelf,
    endpoint: SessionEndpoint<T, E>,
}

impl<T: Transport, E: Environment> Stocking<T, E> {
    /// A reserve of `item` for `order`, from the order's session at `origin`: held while a unit
    /// is left, and answered at the origin either way.
    fn reserve(&mut self, origin: &str, item: &str, order: &str) {
        self.shelf.reserves.push(order.to_string());
        let held = self.shelf.held.iter().any(|holding| holding == order);
        let reserved = held || self.shelf.held.len() < UNITS;
        if reserved && !held {
            self.shelf.held.push(order.to_string());
        }
        let answer = if reserved { RESERVED } else { REFUSED };
        shape::send(&self.endpoint, origin, answer, &item_data(item, order), "");
    }

    /// A release of `order`: its unit is let go.
    fn release(&mut self, order: &str) {
        self.shelf.releases.push(order.to_string());
        self.shelf.held.retain(|holding| holding != order);
    }
}

impl<T, E> SessionMachine for Stocking<T, E>
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            stepped = true;
            let EngineCall::Raise(event) = call else {
                continue;
            };
            // docs/adr/0182, D4: what an order's session sends comes from its origin,
            // `mesh://orders/<key>`, where its answer goes.
            let origin = event
                .metadata
                .origin_address()
                .strip_prefix(MESH_ORIGIN_SCHEME)
                .unwrap_or_default()
                .to_string();
            let data = json::parse(&event.metadata.data).unwrap_or(Value::Null);
            let item = shape::member_text(&data, ITEM_FIELD);
            let order = shape::member_text(&data, "order");
            match event.name.as_str() {
                RESERVE => self.reserve(&origin, &item, &order),
                RELEASE => self.release(&order),
                _ => {}
            }
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(self.shelf.to_state(&self.key))
    }

    fn finished(&self) -> bool {
        false
    }
}

/// What `store`, a machine's handle, keeps of its session `key`, read by `from_state` from its
/// last durable checkpoint; `None` when it keeps no such session.
fn read<S, V>(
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
    use sce_rust_mesh::signal::Signal;

    fn texts(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    #[test]
    fn an_order_and_a_shelf_are_read_back_from_the_states_they_save() {
        let order = Order {
            items: texts(&["i0", "i1"]),
            reserved: texts(&["i0"]),
            waiting: false,
            outcome: Some(Outcome::Refused),
            placed: 1,
        };
        let state = order.to_state("o1");
        assert_eq!(state.session_id, "orders-o1");
        assert_eq!(Order::from_state(&state), Ok(order.clone()));
        let open = Order {
            outcome: None,
            waiting: true,
            ..order
        };
        assert_eq!(Order::from_state(&open.to_state("o1")), Ok(open));

        let shelf = Shelf {
            held: texts(&["o2"]),
            reserves: texts(&["o1", "o2"]),
            releases: texts(&["o1"]),
        };
        let state = shelf.to_state("i0");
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
        for outcome in [Outcome::Confirmed, Outcome::Refused, Outcome::Unsent] {
            assert_eq!(Outcome::parse(outcome.name()), Some(outcome));
        }
        assert_eq!(Outcome::parse("held"), None);
    }

    /// A reserve refused at admit is told as a row of the send, and a restore from a checkpoint
    /// that is not clean as a row of a peer that sent the machine something: only the first ends
    /// an order unsent, whichever peer the row names. Red if `tells_of_a_send` reads `restored` as a send that failed,
    /// which compensates an order whose reserve its item took in.
    #[test]
    fn only_a_row_of_the_orders_send_tells_it_the_reserve_was_unsent() {
        let row =
            |signal: Signal| json::parse(&signal.event_data(None)).expect("a row's data is JSON");
        assert!(tells_of_a_send(&row(Signal::BackpressureDrop { depth: 4 })));
        assert!(tells_of_a_send(&row(Signal::SendFailed {
            transport_error: None,
        })));
        for peer in [CLIENT, STOCK] {
            assert!(!tells_of_a_send(&row(Signal::Restored {
                source: peer.to_string(),
            })));
        }
    }

    #[test]
    fn an_orders_data_names_its_key_and_its_items() {
        assert_eq!(
            order_data("o1", &texts(&["i0", "i3"])),
            r#"{"key":"o1","items":["i0","i3"]}"#
        );
        assert_eq!(item_data("i0", "o1"), r#"{"item":"i0","order":"o1"}"#);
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
