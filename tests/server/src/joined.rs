// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a scenario knows of the machine that is bound every way at once a sealed store keeps
//! (tests/server/deployments/joined, whose documents are tests/server/documents/hold.scxml and
//! hold_book.scxml): it accepts the instances of an open machine (docs/adr/0113), reserves of the
//! stock over the store (docs/adr/0182) and says what it did into its journal (docs/adr/0114).
//!
//! An instance asks [`HOLD`], is answered at once, and is told how the order ended by a later send
//! ([`SETTLED`](crate::saga::SETTLED)). The stock is the saga's ([`crate::saga`]), whose item holds
//! a unit for at most [`UNITS`] orders. The book follows the journal of the orders and keeps how
//! each ended. So one order is in four places, each kept by another part of the store, and
//! [`audit`] holds the four to each other.

use std::collections::BTreeMap;

use sce_rust_runtime::json;
use sce_rust_runtime::saved_state::SavedState;

use crate::saga::{self, Outcome, Shelf, STOCK, UNITS};
use crate::sealed::SealedFile;
use crate::shape;
use crate::wire::Speaker;

/// The instance that places the orders: one of the open machine `phone`.
pub const INSTANCE: Speaker = Speaker {
    machine: "phone",
    instance: Some("a1"),
};

/// The machine that follows the journal of the orders.
pub const BOOK: &str = "book";

/// The request that places an order for a unit of an item: `{"order", "item"}`.
pub const HOLD: &str = "service.request.hold";

/// The data of a [`HOLD`] request.
pub fn hold_data(order: &str, item: &str) -> String {
    format!(
        r#"{{"order":{},"item":{}}}"#,
        json::quote(order),
        json::quote(item)
    )
}

/// How each order ended, in the order its session said it, as the book's saved state holds it.
fn written(state: &SavedState) -> Result<Vec<(String, Outcome)>, String> {
    let orders = shape::texts(state, "orders")?;
    let outcomes = shape::texts(state, "outcomes")?;
    if orders.len() != outcomes.len() {
        return Err(format!("the book holds {orders:?} and {outcomes:?}"));
    }
    orders
        .into_iter()
        .zip(outcomes)
        .map(|(order, outcome)| {
            Outcome::parse(&outcome)
                .map(|outcome| (order, outcome))
                .ok_or_else(|| format!("the book holds the outcome {outcome}"))
        })
        .collect()
}

/// Hold what `store` keeps of `placed`, each order and the item it names, to what its instance was
/// told of each, `settled` ([`saga::settled`]):
///
/// * every order's instance was told how it ended;
/// * the book holds each order once, ended as its instance was told;
/// * each item took in one reserve of every order that names it, holds a unit for exactly the
///   confirmed ones, and for [`UNITS`] of them when as many asked;
/// * both queues hold nothing.
///
/// Answers how many orders were confirmed, or the first rule broken.
pub fn audit(
    store: &SealedFile,
    placed: &[(String, String)],
    settled: &BTreeMap<String, Outcome>,
) -> Result<usize, String> {
    let mut orders: Vec<&String> = placed.iter().map(|(order, _)| order).collect();
    orders.sort_unstable();
    if !settled.keys().eq(orders.iter().copied()) {
        return Err(format!("of {orders:?} was told {settled:?}"));
    }

    let mut book = saga::read(&store.of(BOOK), "", written)?.unwrap_or_default();
    book.sort_unstable();
    let told: Vec<(String, Outcome)> = settled
        .iter()
        .map(|(order, outcome)| (order.clone(), *outcome))
        .collect();
    if book != told {
        return Err(format!("the book holds {book:?}, and was told {told:?}"));
    }

    let mut asked: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    for (order, item) in placed {
        asked.entry(item).or_default().push(order);
    }
    let stock = store.of(STOCK);
    let mut confirmed = 0;
    for (item, mut orders) in asked {
        let shelf = saga::read(&stock, item, Shelf::from_state)?.unwrap_or_default();
        let mut reserves: Vec<&String> = shelf.reserves.iter().collect();
        reserves.sort_unstable();
        orders.sort_unstable();
        if reserves != orders {
            return Err(format!(
                "the item {item} took in a reserve of {reserves:?}, and {orders:?} name it"
            ));
        }
        let mut held: Vec<&String> = shelf.held.iter().collect();
        held.sort_unstable();
        let ended_well: Vec<&String> = orders
            .iter()
            .copied()
            .filter(|order| settled.get(*order) == Some(&Outcome::Confirmed))
            .collect();
        if held != ended_well || held.len() != orders.len().min(UNITS) {
            return Err(format!(
                "the item {item} holds a unit for {held:?}, and {ended_well:?} of {orders:?} were \
                 told so"
            ));
        }
        confirmed += held.len();
    }

    if !saga::queues_empty(&stock) {
        return Err("a queue holds an envelope not taken in".to_string());
    }
    Ok(confirmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The book is read back as the pairs it holds, a second mention of an order beside the first,
    /// and refused for an outcome no order has. Red if a repeat is folded into one.
    #[test]
    fn a_book_is_read_back_as_every_line_it_holds() {
        let state = |orders: &[&str], outcomes: &[&str]| {
            let texts = |items: &[&str]| {
                shape::texts_value(
                    &items
                        .iter()
                        .map(|item| item.to_string())
                        .collect::<Vec<_>>(),
                )
            };
            shape::saved(
                "the shape of hold_book.scxml",
                "reading",
                "book".to_string(),
                vec![
                    ("orders".to_string(), texts(orders)),
                    ("outcomes".to_string(), texts(outcomes)),
                ],
                Vec::new(),
            )
        };
        assert_eq!(
            written(&state(
                &["o1", "o2", "o1"],
                &["confirmed", "refused", "confirmed"]
            )),
            Ok(vec![
                ("o1".to_string(), Outcome::Confirmed),
                ("o2".to_string(), Outcome::Refused),
                ("o1".to_string(), Outcome::Confirmed),
            ])
        );
        assert!(written(&state(&["o1"], &["held"])).is_err());
        assert!(written(&state(&["o1", "o2"], &["refused"])).is_err());
    }

    #[test]
    fn a_holds_data_names_its_order_and_its_item() {
        assert_eq!(hold_data("o1", "i0"), r#"{"order":"o1","item":"i0"}"#);
    }
}
