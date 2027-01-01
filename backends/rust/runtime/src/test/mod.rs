// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The runtime of the test profile (docs/SCE_TEST_PROFILE.md §12.2): the round
//! scheduler, `NOW`, port queues and snapshots, timer bindings, verdicts, the
//! entity table and the guard, written once for every suite.
//!
//! A suite's generated units reach it from here: a test component's machine
//! through [`ComponentContext`], which it keeps from [`ComponentMachine::start`]
//! on; a configuration as a [`Configuration`] and a [`MachineFactory`]; a test
//! case and a suite as [`TestCase`] and [`Suite`], which [`run_suite`] runs in a
//! world of the suite's features and with the values it is given, each judged
//! before the first test case runs ([`Suite::judged`], [`Refusals`]). The
//! algorithm is the one the document specifies and the C++ runtime
//! (`sce/include/test/`) implements, type for type.
//!
//! The TTCN-3 length of a text, which a template's length restriction holds a
//! `string[N]` to (§6.1, §11.4), is its count of characters, `str::chars().count()`
//! in Rust, so it needs no function here.
//!
//! A run's test log (§12.5) is its [`TestCaseResult::records`], written in its
//! one canonical text by [`TestCaseResult::canonical_log`]; a message's value
//! reaches it in the canonical form [`canonical`] spells, which the generated
//! unit of a template over a record writes (`<template>::canonical`).
//!
//! A run's inputs may be a recorded trace (docs/SCE_TTCN3_LANE.md §10), the
//! wire surface `schemas/sce-test-trace.v1.schema.json`: a [`Trace`], played
//! by a [`TraceAdapter`], each value read back from its canonical form by
//! [`from_canonical`] through the reader of the test case's configuration
//! ([`TestCase::inputs`]). A message of a codec type crosses the system
//! adapter as its octets ([`Crossing`]), which the run decodes and encodes
//! through the configuration's codec door ([`Codecs`], [`TestCase::codecs`];
//! docs/adr/0102, section 2.2); octets of an input that no codec reads stand in
//! the queue of their port as they came ([`Queued`]). [`run_suite_with_traces`]
//! runs a suite so, and [`runner`] is the program of a generated suite that does.
//!
//! The system under test is a [`SystemAdapter`], made for the [`TestBed`] of one
//! test case: a trace player, or an adapter of a real link, which keeps a
//! [`RealClock`]. The test bed says which system ports the test case maps, which
//! message types cross each and what its map hands over with it, all of it read
//! from the tables of the configuration ([`TestCase::system_ports`]). A call an
//! adapter cannot carry out it answers with a [`TestSystemFailure`], which ends
//! the run with no verdict: it says that this test bed could not carry the test
//! case out, and nothing of the test case (§12.4; docs/adr/0247, D6).
//!
//! A caller may follow a run and stop it (§12.4, §12.5): a [`RecordSink`] is
//! handed each record of the test log as the run writes it, and a [`Stop`],
//! raised from any thread, ends the run before its test case ends, with no
//! verdict. A system adapter that waits says with [`Stop::on_stop`] how a stop
//! wakes it. So a run has one of three ends ([`TestCaseEnd`]).
//!
//! What crosses the system adapter of a run is recorded by a
//! [`RecordingAdapter`], which wraps any adapter, as a trace of the test case
//! with its `outputs` (docs/adr/0102, section 3), which a replay plays again;
//! [`record_suite_with_traces`] records a replay so, which the runner's
//! `--record-dir` writes.
//!
//! The program of a suite is also one a test manager starts, a process for each
//! test case, and talks to on its standard streams ([`runner::main_with`],
//! docs/adr/0247): it says what the suite asks a person for, judges what it is
//! given, runs one test case and tells each record and each message that crossed
//! the system adapter as the run makes it, and says how the run ended.
//!
//! ⚠ `std` only: a run holds its components' values, queues and log on the heap.

#![cfg(feature = "std")]

pub mod canonical;
mod clock;
mod crossing;
mod failure;
pub mod from_canonical;
mod managed;
mod module_parameters;
mod port;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
mod real_clock;
mod recorder;
mod refusal;
mod run;
pub mod runner;
mod stop;
mod suite;
mod system_adapter;
mod system_port;
mod test_log;
mod timer;
mod trace;
mod verdict;

pub use clock::Clock;
pub use crossing::{CodecRefusal, Codecs, Crossing, Decode, Encode};
pub use failure::{AdapterFailure, FailureClass, RunFailure, TestSystemFailure};
pub use managed::{
    TEST_RUN_FRAME_SCHEMA_STATUS, TEST_RUN_PROTOCOL, TEST_RUN_REQUEST_SCHEMA_STATUS,
    TEST_RUN_RUNTIME_DIGEST,
};
pub use module_parameters::{
    GivenValues, IntegerType, ModuleParameter, ModuleParameterType, ModuleParameterValue,
    ModuleParameters,
};
pub use port::{
    message_value, Duration, Instant, Message, MessageValue, Port, Queued, TestValue,
    UnreadableOctets, DEFAULT_PORT_CAPACITY,
};
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub use real_clock::RealClock;
pub use recorder::{Record, Recorded, RecordingAdapter};
pub use refusal::{
    FeatureMisfit, Misfit, Refusal, Refusals, RequestMisfit, TestCaseMisfit, ValueMisfit,
};
pub use run::{
    receives, ComponentContext, ComponentMachine, Configuration, Endpoint, ErrorCause, FailedRun,
    LogKind, LogRecord, MachineFactory, RecordSink, StoppedRun, TestCaseEnd, TestCaseError,
    TestCaseResult, TestCaseRun, COMPONENT_INCARNATION, MTC_NAME,
};
pub use stop::{Stop, StopCallback};
pub use suite::{
    enabled, record_suite_with_traces, run_suite, run_suite_with_traces, CaseResult, Execute,
    Feature, Features, RecordedCase, Selection, Suite, TestCase,
};
pub use system_adapter::{AdapterFactory, SystemAdapter, TestBed, TestBedPort};
pub use system_port::{MapParam, MapValue, PortMessage, SystemPort};
pub use test_log::{
    MessageContent, TestLogEvent, TestLogRecord, TEST_LOG_SCHEMA, TEST_LOG_SCHEMA_STATUS,
};
pub use timer::{Timer, TimerStatus};
pub use trace::{
    no_inputs, InputReader, SystemOutput, SystemOutputs, Trace, TraceAdapter, TraceMessage,
    TracePayload, TraceRefusal, TEST_TRACE_SCHEMA, TEST_TRACE_SCHEMA_STATUS,
};
pub use verdict::{worse, Verdict};
