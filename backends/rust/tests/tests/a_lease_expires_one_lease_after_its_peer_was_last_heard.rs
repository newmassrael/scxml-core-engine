// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input a Rust machine's host provides and the instant a turn opened at (docs/adr/0172,
// D1 to D3; docs/SCE_ACCEPTED_SUBSET.md §2.15, "An input the host provides" and "The
// turn's instant"), run with no script engine on a manual clock. The machine is generated
// from `sce-build/tests/fixtures/static_datamodel/static_lease.scxml` by the build script
// of `sce-rust-scenarios` (tree `rust-static-datamodel`).
//
// The machine keeps a lease re-armed lazily: the host writes the instant the peer was last
// heard into its own row on every receipt, and the lease's event, when it comes due, reads
// that word and the turn's instant and either re-arms for the time left or expires. The
// lease comes due one lease after the last receipt exactly, however coarse the steps the
// host advances its clock by, and a host action a turn performs does not change what that
// turn reads of the host.

use std::cell::Cell;

use sce_rust_runtime::{Engine, SceClock};
use sce_rust_scenarios::integration::static_datamodel::static_lease_sm::{
    StaticLeaseActions, StaticLeasePolicy,
};

/// The lease the fixture declares, in milliseconds.
const LEASE_MS: u64 = 100;

/// The host's row: `heard_ms`, the instant the peer was last heard, which a receipt writes
/// with no call into the machine, and what the machine's `hear` act writes into it.
#[derive(Default)]
struct Row {
    heard_ms: Cell<u64>,
    hear_writes: Cell<u64>,
}

impl StaticLeaseActions for Row {
    fn hear(&mut self) {
        self.heard_ms.set(self.hear_writes.get());
    }

    fn heard_ms(&self) -> u64 {
        self.heard_ms.get()
    }
}

/// The machine over `row`, on a manual clock at 0, started.
fn started(row: Row) -> Engine<StaticLeasePolicy<Row>> {
    let mut engine = Engine::new(StaticLeasePolicy::new(row));
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    engine
}

/// The instant of the machine's clock its next delayed event comes due at.
fn deadline(engine: &Engine<StaticLeasePolicy<Row>>) -> Option<u64> {
    engine
        .time_until_next_scheduled_ms()
        .map(|until| engine.now_ms() + until)
}

/// The peer is heard once, at the first step at or after 35 ms, and never again. The lease
/// is re-armed once, for exactly one lease after that receipt, and expires at the first turn
/// at or after that instant: never earlier, and never later than one step, whatever the
/// step. A re-arm measured from the event's processing would come due later by the lateness
/// of the turn that re-armed it.
#[test]
fn the_lease_comes_due_one_lease_after_the_peer_was_last_heard() {
    for step in [1u64, 7, 13, 50] {
        let mut engine = started(Row::default());
        assert_eq!(
            deadline(&engine),
            Some(LEASE_MS),
            "step {step}: the start arms the lease one lease after the host's word, 0"
        );
        let mut heard = None;
        let mut now = 0u64;
        while !engine.is_in_final_state() {
            now += step;
            assert!(now <= 10 * LEASE_MS, "step {step}: the lease never expired");
            if heard.is_none() && now >= 35 {
                // A receipt: the host writes its row, and calls nothing of the machine.
                engine.policy().actions().heard_ms.set(now);
                heard = Some(now);
            }
            engine.advance_time_ms(step);
            if let (Some(heard), false) = (heard, engine.is_in_final_state()) {
                if engine.policy().rearmed() == 1 {
                    assert_eq!(
                        deadline(&engine),
                        Some(heard + LEASE_MS),
                        "step {step}: re-armed for one lease after the receipt, exactly"
                    );
                }
            }
        }
        let heard = heard.expect("the peer was heard");
        let policy = engine.policy();
        assert_eq!(policy.rearmed(), 1, "step {step}: one receipt, one re-arm");
        let expired_at = policy.expired_at();
        assert!(
            expired_at >= heard + LEASE_MS && expired_at < heard + LEASE_MS + step,
            "step {step}: expired at {expired_at}, one lease after {heard} is {}",
            heard + LEASE_MS
        );
        assert_eq!(
            expired_at, now,
            "step {step}: `_x.now_ms` is the instant of the turn that found it expired"
        );
    }
}

/// With a clock the host advances one millisecond at a time, the lease expires at the very
/// instant one lease after the last receipt, however many receipts the host took.
#[test]
fn every_receipt_moves_the_expiry_to_one_lease_after_it() {
    let mut engine = started(Row::default());
    let receipts = [30u64, 90, 170];
    let mut now = 0u64;
    while !engine.is_in_final_state() {
        now += 1;
        assert!(now <= 1_000, "the lease never expired");
        if receipts.contains(&now) {
            engine.policy().actions().heard_ms.set(now);
        }
        engine.advance_time_ms(1);
    }
    assert_eq!(engine.policy().expired_at(), 170 + LEASE_MS);
}

/// A turn reads each input once, as it opens: the host's `hear`, performed between two
/// reads of the input in one transition, changes the host's word and not what the turn
/// reads, and the next turn reads the word the act wrote.
#[test]
fn a_host_action_does_not_change_what_its_turn_reads() {
    let row = Row::default();
    row.heard_ms.set(10);
    row.hear_writes.set(40);
    let mut engine = started(row);

    engine.raise_external_by_name("probe", "");
    engine.step();
    let policy = engine.policy();
    assert_eq!(
        policy.actions().heard_ms.get(),
        40,
        "the act wrote the host's word"
    );
    assert_eq!(policy.before(), 10, "the turn read the word it opened with");
    assert_eq!(
        policy.after(),
        10,
        "the act ran in the turn, and the turn's sample stood"
    );

    engine.raise_external_by_name("probe", "");
    engine.step();
    let policy = engine.policy();
    assert_eq!(
        policy.before(),
        40,
        "the next turn read the word the act wrote"
    );
    assert_eq!(policy.after(), 40);
}
