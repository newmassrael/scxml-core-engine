// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//! The runtime's diagnostics are its `log` feature (docs/adr/0053, amendment of
//! 2026-11-25).
//!
//! With the feature each `sce_log_*!` call is one record of the `log` facade at
//! its level, under the target `sce`, reached through the runtime's re-export,
//! and so is each of the runtime's own events when no sink is installed, in the
//! text of its template (docs/adr/0244). Without it the crate has no facade,
//! and a call evaluates none of its arguments and writes nothing.
//!
//! The default build runs the first module; `scripts/gates/nostd-mcu.sh` runs
//! this crate's tests with `--no-default-features --features std`, which runs
//! the second.

#[cfg(feature = "log")]
mod with_the_feature {
    use std::sync::{Mutex, Once};
    use std::thread::{self, ThreadId};

    use sce_rust_runtime::log::{self, Level, LevelFilter, Log, Metadata, Record};

    /// One record as the facade was handed it: its level, its target and its
    /// text.
    type Seen = (Level, String, String);

    /// Each record the facade was handed, with the thread that made it: the
    /// tests of this binary run at once, on threads of their own, and each
    /// reads its own records.
    static RECORDS: Mutex<Vec<(ThreadId, Seen)>> = Mutex::new(Vec::new());

    struct Capture;

    impl Log for Capture {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &Record<'_>) {
            RECORDS
                .lock()
                .expect("no test panics holding the records")
                .push((
                    thread::current().id(),
                    (
                        record.level(),
                        record.target().to_owned(),
                        record.args().to_string(),
                    ),
                ));
        }

        fn flush(&self) {}
    }

    static CAPTURE: Capture = Capture;
    static INSTALL: Once = Once::new();

    /// Install the capture, once for the binary.
    fn capture() {
        INSTALL.call_once(|| {
            log::set_logger(&CAPTURE).expect("nothing else in this binary installs a logger");
            log::set_max_level(LevelFilter::Trace);
        });
    }

    /// The records this thread made.
    fn mine() -> Vec<Seen> {
        let here = thread::current().id();
        RECORDS
            .lock()
            .expect("no test panics holding the records")
            .iter()
            .filter(|(thread, _)| *thread == here)
            .map(|(_, seen)| seen.clone())
            .collect()
    }

    #[test]
    fn each_call_is_one_record_at_its_level_under_the_target_sce() {
        capture();

        let count = 3;
        sce_rust_runtime::sce_log_debug!("debug {count}");
        sce_rust_runtime::sce_log_info!("info {}", count);
        sce_rust_runtime::sce_log_warn!("warn {}", count + 1);
        let why = "text";
        sce_rust_runtime::sce_log_error!("error {why}");

        assert_eq!(
            mine(),
            [
                (Level::Debug, "sce".to_owned(), "debug 3".to_owned()),
                (Level::Info, "sce".to_owned(), "info 3".to_owned()),
                (Level::Warn, "sce".to_owned(), "warn 4".to_owned()),
                (Level::Error, "sce".to_owned(), "error text".to_owned()),
            ]
        );
    }

    /// With no sink installed, an event of the runtime's own is written to
    /// the facade in the text its call site wrote before it was an event.
    #[cfg(feature = "std")]
    #[test]
    fn a_runtime_event_is_written_in_the_text_it_always_had() {
        use sce_rust_runtime::invoke::{cancel_invokes_for_state, defer_invoke, PendingInvoke};

        capture();
        let mut pending = Vec::new();
        defer_invoke(
            &mut pending,
            PendingInvoke {
                invoke_id: "s1.probe.0".to_owned(),
                state: 1u8,
                document_id: "probe",
            },
        );
        cancel_invokes_for_state(&mut pending, 1u8);

        let debug = |text: &str| (Level::Debug, "sce".to_owned(), text.to_owned());
        assert_eq!(
            mine(),
            [
                debug("InvokeHelper: Deferred invoke s1.probe.0"),
                debug("InvokeHelper: Cancelled pending invoke s1.probe.0"),
                debug("InvokeHelper: Cancelled 1 pending invokes for state"),
            ]
        );
    }
}

#[cfg(not(feature = "log"))]
mod without_the_feature {
    use std::cell::Cell;

    #[test]
    fn a_call_evaluates_none_of_its_arguments() {
        let evaluated = Cell::new(0u32);
        let note = || {
            evaluated.set(evaluated.get() + 1);
            evaluated.get()
        };

        sce_rust_runtime::sce_log_debug!("debug {}", note());
        sce_rust_runtime::sce_log_info!("info {}", note());
        sce_rust_runtime::sce_log_warn!("warn {}", note());
        sce_rust_runtime::sce_log_error!("error {}", note());

        assert_eq!(evaluated.get(), 0);
    }
}
