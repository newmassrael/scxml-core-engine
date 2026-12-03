// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart calls the operations of a seam through the checked caller of a
//! body, the one that is proved among them (docs/adr/0170, the amendment of
//! order step 6).
//!
//! The machine under `src/integration/seam_call/` is generated from
//! `backends/rust/seam-conformance/documents/shop.scxml` by the crate's build
//! script (tree `rust-integration`), beside the unit of the seam `stock` that
//! sce-seam-conformance holds: the unit its body `ShelfStock` implements and
//! docs/formal/seams.json proves it against. The host answers the machine's
//! `ShopSeams` with a `StockCaller` of a body over a shelf, the world below
//! the seam.
//!
//! # What is held
//!
//! - Over the proved body the machine reserves what it wants through its
//!   `<invoke type="sce:seam">`, reads the result as the completion's
//!   `_event.data.result`, and puts the items back through its
//!   `<sce:action>`: it ends in `granted`, the shelf as it was (items 4, 6
//!   and 8).
//! - A shelf short of what is wanted gives less, which keeps the contract: the
//!   machine reads what it gave and ends in `short`.
//! - A body that answers more than was wanted breaks the postcondition the
//!   caller checks after it, and the machine is told `error.seam.contract` in
//!   place of the completion (items 5 and 6).
//! - An action whose call returns later than its operation allows raises
//!   `error.seam.timeout` and ends its block, so what the block does after the
//!   action is never done (items 5 and 8).

use sce_rust_tests::integration::seam_call::{ShopActions, ShopPolicy, ShopSeams, ShopState};
use sce_seam_conformance::generated::stock::{Stock, StockCaller, StockCalls, StockWorld};
use sce_seam_conformance::stock_bodies::ShelfStock;

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// The world below the seam: a shelf of `on_hand` items, which gives up to
/// what is wanted of it and takes back what is put on it.
#[derive(Debug)]
struct Shelf {
    on_hand: u16,
}

impl StockWorld for Shelf {
    fn take(&mut self, wanted: u16) -> u16 {
        let taken = wanted.min(self.on_hand);
        self.on_hand -= taken;
        taken
    }

    fn put(&mut self, count: u16) {
        self.on_hand = self.on_hand.saturating_add(count);
    }
}

/// A body that answers one more than the world gave it: one the seam's proof
/// refuses, run here for what the checked caller makes of it.
#[derive(Debug)]
struct Overreaching;

impl<W: StockWorld> Stock<W> for Overreaching {
    fn reserve(&mut self, world: &mut W, wanted: u16) -> u16 {
        world.take(wanted).saturating_add(1)
    }

    fn restock(&mut self, world: &mut W, count: u16) {
        world.put(count);
    }
}

/// The machine's host: the checked caller of the seam it imports as `stock`.
struct Host<T: Stock<Shelf>> {
    stock: StockCaller<T, Shelf, Clock>,
}

impl<T: Stock<Shelf>> ShopSeams for Host<T> {
    fn stock(&mut self) -> &mut dyn StockCalls {
        &mut self.stock
    }
}

impl<T: Stock<Shelf> + 'static> ShopActions for Host<T> {}

/// A clock that does not move: every call returns in no time.
fn still() -> Clock {
    Box::new(|| 0_u64)
}

/// A clock that moves `step` microseconds each time it is read, so every
/// call takes `step` microseconds.
fn ticking(step: u64) -> Clock {
    let mut now: u64 = 0;
    Box::new(move || {
        now += step;
        now
    })
}

/// The machine over `body` and a shelf of `on_hand` items, each call timed
/// by `clock`, run until it ends: the final state it ended in, and what the
/// shelf holds then.
fn run<T: Stock<Shelf> + 'static>(body: T, on_hand: u16, clock: Clock) -> (Option<ShopState>, u16) {
    let host = Host {
        stock: StockCaller::new(body, Shelf { on_hand }, clock),
    };
    let mut engine = sce_rust_runtime::Engine::new(ShopPolicy::new(host));
    assert!(engine.initialize().is_ok(), "the machine starts");
    // The call `asking` makes as it is entered answers on the external queue;
    // what follows it is one macrostep.
    for _ in 0..4 {
        if engine.is_in_final_state() {
            break;
        }
        engine.step();
    }
    let on_hand = engine.policy().actions().stock.world().on_hand;
    (engine.terminal_state(), on_hand)
}

/// Items 4, 6 and 8: over the proved body, the invocation reserves the three
/// the machine wants and the action puts them back. Red if the start site does
/// not call the operation through the host's caller, if the completion does
/// not carry what the body answered, or if the action does not reach the body.
#[test]
fn the_proved_body_reserves_and_restocks_what_the_machine_wants() {
    let (ended, on_hand) = run(ShelfStock, 10, still());
    assert_eq!(ended, Some(ShopState::Granted));
    assert_eq!(on_hand, 10, "the three reserved are put back");
}

/// A result below what was wanted keeps the contract, and the machine reads
/// it as the body answered it. Red if the completion's result is not the
/// body's answer, or if a result the contract admits is taken for a breach.
#[test]
fn a_shelf_short_of_the_want_gives_what_it_holds() {
    let (ended, on_hand) = run(ShelfStock, 2, still());
    assert_eq!(ended, Some(ShopState::Short));
    assert_eq!(on_hand, 0, "the shelf gave the two it held");
}

/// Items 5 and 6: a result above what was wanted breaks the postcondition,
/// which the caller checks after the body ran, and the machine is told
/// `error.seam.contract` in place of the completion. Red if the caller does not
/// check the postcondition, or if the start site delivers a fault as anything
/// but the breach.
#[test]
fn a_body_that_answers_more_than_was_wanted_breaks_the_contract() {
    let (ended, on_hand) = run(Overreaching, 10, still());
    assert_eq!(ended, Some(ShopState::Broken));
    assert_eq!(
        on_hand, 7,
        "the body ran, and its answer broke the contract"
    );
}

/// Items 5 and 8: `restock` returns within 500 microseconds, and a clock that
/// moves 1000 between the two readings of the call makes it late. The action
/// raises `error.seam.timeout` on the internal queue and ends its block, so
/// `got` is not zeroed after it and the machine's guard on it holds. Red if
/// the caller does not time the call, if the act drops the fault, or if the
/// block runs on after the breach.
#[test]
fn an_action_whose_call_is_late_raises_a_timeout_and_ends_its_block() {
    let (ended, on_hand) = run(ShelfStock, 10, ticking(1_000));
    assert_eq!(ended, Some(ShopState::Late));
    assert_eq!(on_hand, 10, "the body ran before its time was judged");
}
