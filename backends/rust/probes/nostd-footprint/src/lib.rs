// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The MCU footprint instrument: one `Engine<P>`, actually driven.
//!
//! Nothing here is a test of behaviour. Its whole job is to make the engine's
//! generic code EXIST in an object file for an MCU target, so `nm` can weigh
//! it and a gate can hold it to a budget.
//!
//! A generic function costs nothing until something instantiates it. The
//! sibling `nostd-build` probe defines a `StatePolicy` and stops there, so
//! `Engine<ThatPolicy>` is never monomorphised and its rlib contains zero
//! engine symbols — measured 2026-08-21, which is how a consumer's firmware
//! came to be the only witness in existence for a per-instantiation
//! regression this repository shipped twice.
//!
//! The entry points below are `#[no_mangle] extern "C"` for two reasons: they
//! cannot be dead-code-eliminated out of the rlib, and their names survive
//! into `nm` output unmangled so a gate can find them without matching a
//! Rust symbol hash that changes with the compiler.
//!
//! ⚠ The engine methods named here are the ones a host actually calls, and the
//! set is load-bearing: a method left out of this file is a method whose
//! footprint no gate can see. When `Engine` grows a driving entry point, it
//! belongs here too.

#![no_std]
#![deny(warnings)]

#[cfg(not(feature = "compiled-documents"))]
use sce_rust_runtime::Engine;

#[cfg(any(
    all(feature = "history-and-parallel", feature = "plain-documents"),
    all(feature = "history-and-parallel", feature = "compiled-documents"),
    all(feature = "plain-documents", feature = "compiled-documents"),
    not(any(
        feature = "history-and-parallel",
        feature = "plain-documents",
        feature = "compiled-documents"
    ))
))]
compile_error!(
    "`history-and-parallel`, the default, `plain-documents` and `compiled-documents` each name \
     the image's first machine; ask for one, the last two with `--no-default-features`"
);

// The first machine: a `<parallel>` with two `<history>`, or with
// `plain-documents` one with neither (docs/adr/0066, decision 4). The image
// links only the one named here. With `compiled-documents` the image's
// machines are the ones `compiled_documents` below names instead.
#[cfg(feature = "history-and-parallel")]
use sce_nostd_build_probe::{
    ParallelHistoryProbeEvent as FirstEvent, ParallelHistoryProbePolicy as FirstPolicy,
};
#[cfg(feature = "plain-documents")]
use sce_nostd_plain_machine::{
    PlainFootprintProbeEvent as FirstEvent, PlainFootprintProbePolicy as FirstPolicy,
};

/// A staticlib for a bare target has to name what happens on panic. Halting is
/// the honest answer for something that is never run — this crate is compiled
/// and weighed, never executed — and `panic = "abort"` in the profile keeps
/// the unwinder out of the bytes being measured.
#[panic_handler]
fn on_panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// The session id the host gives the machine where it builds it, as a `no_std`
/// host must: there is no source of randomness to draw one from
/// (docs/adr/0045). Proven an Nmtoken while the probe is compiled, as a
/// consumer that states its id as a literal proves it (docs/adr/0073), so the
/// image carries no run-time check of it.
const PROBE_SESSION_ID: sce_rust_runtime::helpers::session_id::SessionId =
    sce_rust_runtime::session_id!("footprint-probe");

/// `Engine::step` — the synchronous driving call, and the one whose inlined
/// body carries `run_main_event_loop`.
///
/// Returns the engine's running flag so the call cannot be folded away as
/// having no observable result.
#[cfg(not(feature = "compiled-documents"))]
#[no_mangle]
pub extern "C" fn sce_footprint_step() -> bool {
    let policy = FirstPolicy::new_with_checked_session_id(PROBE_SESSION_ID);
    let mut engine = Engine::new(policy);
    let Ok(()) = engine.initialize();
    engine.step();
    engine.is_running()
}

/// `Engine::process_event` — the external-event path, which reaches the main
/// loop by a different route than `step` and is the one a consumer driving
/// from an interrupt handler uses.
#[cfg(not(feature = "compiled-documents"))]
#[no_mangle]
pub extern "C" fn sce_footprint_process_event() -> bool {
    let policy = FirstPolicy::new_with_checked_session_id(PROBE_SESSION_ID);
    let mut engine = Engine::new(policy);
    let Ok(()) = engine.initialize();
    engine.process_event(FirstEvent::E1);
    engine.is_running()
}

/// `Engine::tick` — the call a host with a clock drives a machine with: it
/// dispatches the delayed sends that are due, then runs the macrostep. The path
/// through the scheduler is the one `step` never reaches, so without this
/// entry point a document's `<send delay>` cost nothing in the image and its
/// footprint was the one a consumer's firmware alone could see.
#[cfg(not(feature = "compiled-documents"))]
#[no_mangle]
pub extern "C" fn sce_footprint_tick() -> bool {
    let policy = FirstPolicy::new_with_checked_session_id(PROBE_SESSION_ID);
    let mut engine = Engine::new(policy);
    let Ok(()) = engine.initialize();
    engine.tick();
    engine.is_running()
}

/// A second machine of a different document, driven the way the first is, with
/// the `second-machine` feature only (docs/adr/0064, decision 7). The gate
/// weighs the image with and without it: the difference is what one more
/// machine costs, and the code the machines share is in both.
#[cfg(all(feature = "second-machine", not(feature = "compiled-documents")))]
#[no_mangle]
pub extern "C" fn sce_footprint_second_machine() -> bool {
    use sce_nostd_queue_size_machine::{
        EventQueueCapacityProbeEvent, EventQueueCapacityProbePolicy,
    };
    let policy = EventQueueCapacityProbePolicy::new_with_checked_session_id(PROBE_SESSION_ID);
    let mut engine = Engine::new(policy);
    let Ok(()) = engine.initialize();
    engine.step();
    // A host with a clock drives each of its machines with `tick`, so the
    // second machine's `tick` is weighed as the first's is: what the two share
    // is in both images, and what each brings is the difference
    // (docs/adr/0069). This document has no delayed send and no `<cancel>`, so
    // its policy names the zero-size `NoDelayedSends` and its `tick` drains no
    // queue.
    engine.tick();
    engine.process_event(EventQueueCapacityProbeEvent::Stop);
    engine.is_running()
}

/// The diagnostic counters an MCU host reads, kept in the instrument because
/// reading them is what keeps the fields — and the code that maintains them —
/// alive in the image. A consumer that never reads them pays for them anyway;
/// that is the question the budget exists to make answerable.
///
/// Present with this crate's `macrostep-diagnostics` feature only, because the
/// accessor itself is present with the runtime's feature of that name only:
/// leaving this out is how the two configurations are weighed against each
/// other, and an entry point that called an accessor the build does not have
/// would just be a build error dressed as a measurement.
#[cfg(all(feature = "macrostep-diagnostics", not(feature = "compiled-documents")))]
#[no_mangle]
pub extern "C" fn sce_footprint_diagnostics() -> u32 {
    let policy = FirstPolicy::new_with_checked_session_id(PROBE_SESSION_ID);
    let mut engine = Engine::new(policy);
    let Ok(()) = engine.initialize();
    engine.step();
    engine.truncated_macrosteps()
}

/// A sink of the runtime's log records (docs/adr/0244), installed with the
/// `log-sink` feature only. It hands each record on as the three numbers it
/// is, so the image weighs what a device that keeps or sends its records as
/// numbers pays for them: the gate holds that this is no template and no
/// formatting.
#[cfg(feature = "log-sink")]
mod log_sink {
    use sce_rust_runtime::log_seam::{set_sink, LogSink, Record};

    extern "C" {
        /// Where the probe's sink hands each record, left undefined as the host
        /// call of the compiled documents is: the staticlib is weighed, never
        /// linked into a program, and a call the optimiser cannot see is one it
        /// can neither fold nor drop.
        fn sce_footprint_log_record(event: u16, level: u8, values: usize);
    }

    struct ProbeSink;

    impl LogSink for ProbeSink {
        fn record(&self, record: &Record<'_>) {
            // SAFETY: `sce_footprint_log_record` takes three numbers and
            // returns nothing; the probe is weighed and never run.
            unsafe { sce_footprint_log_record(record.event, record.level as u8, record.args.len()) }
        }
    }

    static SINK: ProbeSink = ProbeSink;

    /// Installs the probe's sink, as a device's start does before it drives
    /// a machine; the engine's entry points above then hand it their records.
    #[no_mangle]
    pub extern "C" fn sce_footprint_install_log_sink() -> bool {
        set_sink(&SINK).is_ok()
    }
}

/// A logger of the `log` facade, installed with the `log-facade` feature
/// only: the control of the gate's reading (docs/adr/0244). With no logger
/// installed nothing in the image raises the facade's maximum level from
/// `Off`, so the optimiser folds that level into every record and drops the
/// record with its template, and the control would show an image without text
/// where the feature writes text. It hands each record's text on in the pieces
/// the formatting makes of it.
#[cfg(feature = "log-facade")]
mod log_facade {
    use core::fmt::Write;

    use sce_rust_runtime::log;

    extern "C" {
        /// Where the probe's logger hands each piece of a record's text, left
        /// undefined for the reason the sink's call is.
        fn sce_footprint_log_text(text: *const u8, length: usize);
    }

    struct Pieces;

    impl Write for Pieces {
        fn write_str(&mut self, piece: &str) -> core::fmt::Result {
            // SAFETY: `piece` is `length` readable bytes for the whole call;
            // the probe is weighed and never run.
            unsafe { sce_footprint_log_text(piece.as_ptr(), piece.len()) }
            Ok(())
        }
    }

    struct ProbeLogger;

    impl log::Log for ProbeLogger {
        fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &log::Record<'_>) {
            let _ = Pieces.write_fmt(*record.args());
        }

        fn flush(&self) {}
    }

    static LOGGER: ProbeLogger = ProbeLogger;

    /// Installs the probe's logger at every level, as a host's start does.
    #[no_mangle]
    pub extern "C" fn sce_footprint_install_logger() -> bool {
        let installed = log::set_logger(&LOGGER).is_ok();
        log::set_max_level(log::LevelFilter::Trace);
        installed
    }
}

/// The machines of a program whose documents are of the compiled class
/// (docs/adr/0159), with `compiled-documents`: each driven as `Engine` over
/// its tables, or with `compiled-form` as its own transition body, by the same
/// calls, so the two images differ only in the form.
///
/// The calls are the ones a host of such a machine makes: build it, start it,
/// hand it an external event, stop it. A machine of the class takes no
/// `step` or `tick`: one external event is one microstep and nothing is
/// queued or delayed (docs/adr/0148). The machine and the event pass through
/// `black_box`, so neither form is weighed with its state or its event known
/// to the optimiser: a printed body's `match` would otherwise fold to the one
/// arm of a constant pair, and be weighed smaller than any host's.
#[cfg(feature = "compiled-documents")]
mod compiled_documents {
    use core::hint::black_box;

    use sce_nostd_compiled_machine::{
        ReactiveSessionActions, ReactiveSessionEvent, ReactiveSessionPolicy,
    };
    #[cfg(feature = "compiled-second-machine")]
    use sce_nostd_compiled_second::{
        CompiledLinkProbeActions, CompiledLinkProbeEvent, CompiledLinkProbePolicy,
    };

    extern "C" {
        /// The host's side of every `<sce:action>` of the probe's documents,
        /// left undefined: the staticlib is weighed, never linked into a
        /// program, and a call to a function the optimiser cannot see is one it
        /// can neither fold nor drop, as a host's own call is.
        fn sce_footprint_host_call(operation: u32);
    }

    /// The host of the probe's machines: each operation is one call out.
    pub struct ProbeHost;

    impl ProbeHost {
        fn call(operation: u32) {
            // SAFETY: `sce_footprint_host_call` takes a number and returns
            // nothing; the probe is weighed and never run.
            unsafe { sce_footprint_host_call(operation) }
        }
    }

    impl ReactiveSessionActions for ProbeHost {
        fn note_idle(&mut self) {
            Self::call(0)
        }
        fn dial(&mut self) {
            Self::call(1)
        }
        fn arm_timer(&mut self) {
            Self::call(2)
        }
        fn disarm_timer(&mut self) {
            Self::call(3)
        }
        fn report_timeout(&mut self) {
            Self::call(4)
        }
        fn send_init(&mut self) {
            Self::call(5)
        }
        fn send_open(&mut self) {
            Self::call(6)
        }
        fn left_confirming(&mut self) {
            Self::call(7)
        }
        fn start_lease(&mut self) {
            Self::call(8)
        }
        fn note_established(&mut self) {
            Self::call(9)
        }
        fn stop_lease(&mut self) {
            Self::call(10)
        }
        fn note_ping(&mut self) {
            Self::call(11)
        }
        fn send_close(&mut self) {
            Self::call(12)
        }
        fn start_send(&mut self) {
            Self::call(13)
        }
        fn stop_send(&mut self) {
            Self::call(14)
        }
        fn note_closed(&mut self) {
            Self::call(15)
        }
        fn release(&mut self) {
            Self::call(16)
        }
    }

    #[cfg(feature = "compiled-second-machine")]
    impl CompiledLinkProbeActions for ProbeHost {
        fn link_down(&mut self) {
            Self::call(100)
        }
        fn start_connect(&mut self) {
            Self::call(101)
        }
        fn arm_connect_timer(&mut self) {
            Self::call(102)
        }
        fn disarm_connect_timer(&mut self) {
            Self::call(103)
        }
        fn count_failure(&mut self) {
            Self::call(104)
        }
        fn link_up(&mut self) {
            Self::call(105)
        }
        fn flush(&mut self) {
            Self::call(106)
        }
        fn send_bye(&mut self) {
            Self::call(107)
        }
        fn open_frame(&mut self) {
            Self::call(108)
        }
        fn append_frame(&mut self) {
            Self::call(109)
        }
        fn deliver_frame(&mut self) {
            Self::call(110)
        }
        fn released(&mut self) {
            Self::call(111)
        }
    }

    /// The machine a host builds over `$policy`, in the form the build asks
    /// for, started, handed `$event` and stopped; its running flag is the
    /// result, so the calls cannot be folded away as having none.
    macro_rules! drive {
        ($compiled:path, $policy:expr, $event:expr) => {{
            #[cfg(feature = "compiled-form")]
            let mut machine = <$compiled>::new($policy);
            #[cfg(not(feature = "compiled-form"))]
            let mut machine = sce_rust_runtime::Engine::new($policy);
            let Ok(()) = machine.initialize();
            let machine = black_box(&mut machine);
            machine.process_event(black_box($event));
            machine.stop();
            machine.is_running()
        }};
    }

    /// The first machine (tests/integration/static_class/reactive_session.scxml).
    #[no_mangle]
    pub extern "C" fn sce_footprint_compiled_first() -> bool {
        drive!(
            sce_nostd_compiled_machine::ReactiveSessionCompiled<ProbeHost>,
            ReactiveSessionPolicy::new_with_checked_session_id(super::PROBE_SESSION_ID, ProbeHost),
            ReactiveSessionEvent::Open
        )
    }

    /// The second machine (sce-build/tests/fixtures/no_std/compiled_link_probe.scxml),
    /// with `compiled-second-machine` only: the difference of the two images is what one
    /// more machine of the class costs in the form asked for.
    #[cfg(feature = "compiled-second-machine")]
    #[no_mangle]
    pub extern "C" fn sce_footprint_compiled_second() -> bool {
        drive!(
            sce_nostd_compiled_second::CompiledLinkProbeCompiled<ProbeHost>,
            CompiledLinkProbePolicy::new_with_checked_session_id(
                super::PROBE_SESSION_ID,
                ProbeHost
            ),
            CompiledLinkProbeEvent::Connect
        )
    }
}
