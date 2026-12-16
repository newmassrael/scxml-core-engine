// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A compiled machine's run is kept apart from its host, and each call lends it
// the host it reaches (docs/adr/0235).
//
// A host that keeps many sessions keeps each one's run in a row beside the
// parts its host is made of: here a log of the acts asked of it and a count of
// the timers it holds armed. The row names no host type, since the run names
// none (`<Machine>Run`). Each call borrows the host it lends from two fields
// of the row, beside the run, in the one call that steps it, with no unsafe
// code; the host lives no longer than the call, so it carries no `'static`
// life. A host lent as a trait object is lent as well, the lend asking no size
// of it.
//
// Fixture: tests/integration/static_class/reactive_session.scxml.
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use sce_rust_runtime::compiled::LentHost;
use sce_rust_tests::integration::reactive_session::{
    ReactiveSessionActions, ReactiveSessionEvent, ReactiveSessionPolicy, ReactiveSessionRun,
    ReactiveSessionState,
};

/// One session of a host that keeps many: its run, and the parts of its host,
/// in a type that names no host.
struct Row {
    run: ReactiveSessionRun,
    log: Vec<&'static str>,
    armed: u32,
}

impl Row {
    fn new() -> Self {
        Self {
            run: ReactiveSessionRun::new(ReactiveSessionPolicy::new(LentHost)),
            log: Vec::new(),
            armed: 0,
        }
    }
}

/// The host one call lends a row's run: two fields of the row, borrowed for
/// that call alone.
struct RowHost<'r> {
    log: &'r mut Vec<&'static str>,
    armed: &'r mut u32,
}

impl ReactiveSessionActions for RowHost<'_> {
    fn note_idle(&mut self) {
        self.log.push("note_idle");
    }

    fn dial(&mut self) {
        self.log.push("dial");
    }

    fn arm_timer(&mut self) {
        *self.armed += 1;
        self.log.push("arm_timer");
    }

    fn disarm_timer(&mut self) {
        *self.armed -= 1;
        self.log.push("disarm_timer");
    }

    fn report_timeout(&mut self) {
        self.log.push("report_timeout");
    }

    fn send_init(&mut self) {
        self.log.push("send_init");
    }

    fn send_open(&mut self) {
        self.log.push("send_open");
    }

    fn left_confirming(&mut self) {
        self.log.push("left_confirming");
    }

    fn start_lease(&mut self) {
        self.log.push("start_lease");
    }

    fn note_established(&mut self) {
        self.log.push("note_established");
    }

    fn stop_lease(&mut self) {
        self.log.push("stop_lease");
    }

    fn note_ping(&mut self) {
        self.log.push("note_ping");
    }

    fn send_close(&mut self) {
        self.log.push("send_close");
    }

    fn start_send(&mut self) {
        self.log.push("start_send");
    }

    fn stop_send(&mut self) {
        self.log.push("stop_send");
    }

    fn note_closed(&mut self) {
        self.log.push("note_closed");
    }

    fn release(&mut self) {
        self.log.push("release");
    }
}

#[test]
fn a_row_steps_its_run_with_a_host_borrowed_from_its_own_fields() {
    let mut rows: Vec<Row> = (0..2).map(|_| Row::new()).collect();
    for row in &mut rows {
        let Ok(()) = row.run.initialize_in(&mut RowHost {
            log: &mut row.log,
            armed: &mut row.armed,
        });
    }

    // The first row's session opens: the host each call lends is the row's
    // own, and what the session asked of it is in the row.
    let row = &mut rows[0];
    row.run.process_event_in(
        ReactiveSessionEvent::Open,
        &mut RowHost {
            log: &mut row.log,
            armed: &mut row.armed,
        },
    );
    assert_eq!(row.armed, 1, "{:?}", row.log);
    assert_eq!(
        row.run.get_current_state(),
        ReactiveSessionState::AwaitingAck
    );
    for event in [
        ReactiveSessionEvent::Ack,
        ReactiveSessionEvent::Confirmed,
        ReactiveSessionEvent::Close,
    ] {
        row.run.process_event_in(
            event,
            &mut RowHost {
                log: &mut row.log,
                armed: &mut row.armed,
            },
        );
    }
    assert!(row.run.is_in_final_state());
    assert_eq!(row.armed, 0);
    assert_eq!(
        row.log,
        [
            "note_idle",
            "dial",
            "arm_timer",
            "send_init",
            "send_open",
            "left_confirming",
            "disarm_timer",
            "note_established",
            "start_lease",
            "stop_lease",
            "send_close",
            "note_closed",
            "release",
        ]
    );

    // The second row's session was lent only its own host: it started, and
    // nothing the first one did reached it.
    assert_eq!(rows[1].log, ["note_idle"]);
    assert_eq!(rows[1].armed, 0);
    assert_eq!(rows[1].run.get_current_state(), ReactiveSessionState::Idle);
}

#[test]
fn a_run_is_lent_a_host_it_knows_only_as_a_trait_object() {
    let mut row = Row::new();
    let mut host = RowHost {
        log: &mut row.log,
        armed: &mut row.armed,
    };
    let lent: &mut dyn ReactiveSessionActions = &mut host;
    let Ok(()) = row.run.initialize_in(lent);
    row.run.process_event_in(ReactiveSessionEvent::Open, lent);
    row.run
        .process_event_in(ReactiveSessionEvent::Timeout, lent);
    row.run.stop_in(lent);
    assert!(!row.run.is_running());
    assert_eq!(
        row.log,
        [
            "note_idle",
            "dial",
            "arm_timer",
            "send_init",
            "disarm_timer",
            "report_timeout",
            "note_idle",
        ]
    );
    assert_eq!(row.armed, 0);
}
