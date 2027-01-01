// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The test profile's runtime (docs/SCE_TEST_PROFILE.md §12.2), held to the
// rules of §2 to §5 with components written here by hand, before any machine
// is generated: each one keeps its context from `start` on, reads its snapshot
// and calls its context as a generated machine does (§12.3). The runner of a
// suite is held to P11 over test cases made of the same components.
//
// Each module and case is the twin of the C++ gtest of the same name in
// tests/test_runtime/TestCaseRunTest.cpp (`TestCaseRunTest.AnAnsweredRequest...`
// is `test_case_run_test::an_answered_request_...`), with the same scenario,
// verdict, `NOW` and log. The cases of `the_shared_handle` hold what only the
// Rust runtime has to: its context is a handle, which is refused re-entrant
// use, and outlives no component it names. So do the cases of
// `the_record_sink`, `the_stop` and `the_test_system`: what a caller sees of a
// run while it runs, how it ends one from outside, and what a run is that the
// test system failed in. The case of `the_doors` reaches the
// run only through the two host processors a generated component registers on
// its engine (§12.3), written here with the bounds the engine registers them
// under.

// The test profile's runtime is the `std` profile's.
#![cfg(feature = "std")]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::{bytes_to_saved, SavedValue};
use sce_rust_runtime::test::{
    canonical, enabled, no_inputs, receives, run_suite, worse, AdapterFailure, Clock, Codecs,
    ComponentContext, ComponentMachine, Configuration, Crossing, Duration, Endpoint, Execute,
    FailedRun, Feature, FeatureMisfit, Features, GivenValues, Instant, IntegerType, LogKind,
    MachineFactory, MapParam, Message, Misfit, ModuleParameter, ModuleParameterType,
    ModuleParameters, Port, PortMessage, Queued, RecordSink, Refusal, RunFailure, Stop, StoppedRun,
    Suite, SystemAdapter, SystemPort, TestBed, TestBedPort, TestCase, TestCaseEnd, TestCaseResult,
    TestCaseRun, TestLogEvent, TestLogRecord, TestSystemFailure, Timer, TimerStatus,
    UnreadableOctets, ValueMisfit, Verdict, MTC_NAME,
};

/// What a system adapter answers a call with.
type Answer<T> = Result<T, TestSystemFailure>;

const SECOND: Duration = 1_000_000;

/// What a hand-written component does when it starts, or on a snapshot.
type Step = Arc<dyn Fn(&ComponentContext, &mut Scripted) + Send + Sync>;

fn step(f: impl Fn(&ComponentContext, &mut Scripted) + Send + Sync + 'static) -> Step {
    Arc::new(f)
}

fn idle() -> Step {
    step(|_, _| {})
}

/// A component written by hand: what it does when it starts, and what it does
/// on each snapshot. Either may end it, as entering a top-level final does.
struct Scripted {
    on_start: Step,
    on_snapshot: Step,
    context: Option<ComponentContext>,
    ended: bool,
}

impl Scripted {
    fn end(&mut self) {
        self.ended = true;
    }
}

impl ComponentMachine for Scripted {
    fn start(&mut self, context: ComponentContext) {
        self.context = Some(context.clone());
        let on_start = Arc::clone(&self.on_start);
        on_start(&context, self);
    }

    fn deliver_snapshot(&mut self) {
        let context = self
            .context
            .clone()
            .expect("a snapshot is delivered only to a started machine");
        let on_snapshot = Arc::clone(&self.on_snapshot);
        on_snapshot(&context, self);
    }

    fn terminated(&self) -> bool {
        self.ended
    }
}

/// The machines of a test, by component type.
#[derive(Default)]
struct Machines {
    types: BTreeMap<String, (Step, Step)>,
}

impl Machines {
    fn with(mut self, component_type: &str, steps: (Step, Step)) -> Self {
        self.types.insert(component_type.to_string(), steps);
        self
    }

    fn factory(&self) -> MachineFactory {
        let types = self.types.clone();
        Arc::new(
            move |component_type: &str| -> Option<Box<dyn ComponentMachine>> {
                let (on_start, on_snapshot) = types.get(component_type)?;
                Some(Box::new(Scripted {
                    on_start: Arc::clone(on_start),
                    on_snapshot: Arc::clone(on_snapshot),
                    context: None,
                    ended: false,
                }))
            },
        )
    }
}

/// One input of a trace, or one send the adapter was handed.
struct Input {
    at: Instant,
    system_port: String,
    event: String,
}

fn input(at: Instant, system_port: &str, event: &str) -> Input {
    Input {
        at,
        system_port: system_port.to_string(),
        event: event.to_string(),
    }
}

/// A system adapter that replays a trace and records what was sent to it.
#[derive(Default)]
struct TraceAdapter {
    trace: Vec<Input>,
    next: usize,
    sent: Arc<Mutex<Vec<Input>>>,
}

impl TraceAdapter {
    fn replaying(trace: Vec<Input>) -> Self {
        TraceAdapter {
            trace,
            ..TraceAdapter::default()
        }
    }
}

impl SystemAdapter for TraceAdapter {
    fn start(&mut self) -> Answer<Clock> {
        Ok(Clock::Virtual)
    }

    fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) -> Answer<()> {
        let Crossing::Value(message) = crossing else {
            panic!("no codec type crosses this adapter: {crossing:?}");
        };
        self.sent
            .lock()
            .unwrap()
            .push(input(now, system_port, &message.event));
        Ok(())
    }

    fn next_input(&mut self, _until: Option<Instant>) -> Answer<Option<Instant>> {
        Ok(self.trace.get(self.next).map(|input| input.at))
    }

    fn take_inputs_due(&mut self, now: Instant) -> Answer<Vec<(String, Crossing)>> {
        let mut due = Vec::new();
        while let Some(input) = self.trace.get(self.next).filter(|input| input.at <= now) {
            due.push((
                input.system_port.clone(),
                Crossing::Value(message(&input.event)),
            ));
            self.next += 1;
        }
        Ok(due)
    }

    fn close(self: Box<Self>) -> Answer<()> {
        Ok(())
    }
}

/// The canonical form of a message whose record holds no field.
fn no_fields(_: &()) -> Value {
    Value::Object(Vec::new())
}

/// A message of the record `event` that holds no field: `{}` in the test log,
/// of the record type `empty`.
fn message(event: &str) -> Message {
    Message::new(event, (), "empty", no_fields)
}

fn logged(result: &TestCaseResult, component: &str, kind: LogKind) -> bool {
    result
        .log
        .iter()
        .any(|record| record.component == component && record.kind == kind)
}

fn ids(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// The ids each component type declares, from `(type, id)` pairs.
fn by_type(entries: &[(&str, &str)]) -> BTreeMap<String, Vec<String>> {
    let mut declared: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (component_type, id) in entries {
        declared
            .entry(component_type.to_string())
            .or_default()
            .push(id.to_string());
    }
    declared
}

/// An MTC and one PTC joined by one connection, the MTC's `p` to the PTC's `q`.
fn mtc_and_echo() -> Configuration {
    Configuration {
        mtc_type: "Tester".to_string(),
        ptc_types: BTreeMap::from([("echo".to_string(), "Echo".to_string())]),
        ports_of_type: by_type(&[("Tester", "p"), ("Echo", "q")]),
        timers_of_type: by_type(&[("Tester", "reply")]),
        capacities_of_type: BTreeMap::new(),
        connections: vec![(Endpoint::new("mtc", "p"), Endpoint::new("echo", "q"))],
        mappings: Vec::new(),
    }
}

/// An MTC alone, of the type `component_type`, whose port `p` is mapped to the
/// system port `sut`.
fn mapped(component_type: &str) -> Configuration {
    Configuration {
        mtc_type: component_type.to_string(),
        ports_of_type: by_type(&[(component_type, "p")]),
        mappings: vec![(Endpoint::new("mtc", "p"), "sut".to_string())],
        ..Configuration::default()
    }
}

/// An MTC alone, of the type `component_type`, with no port and no timer.
fn lone(component_type: &str) -> Configuration {
    Configuration {
        mtc_type: component_type.to_string(),
        ..Configuration::default()
    }
}

/// The MTC creates the echo, sends to it, and waits for the answer within a
/// second: a receive branch passes, a timeout branch fails.
fn tester() -> (Step, Step) {
    (
        step(|context, _| {
            context.create("echo");
            context.send("p", message("ping"));
            context.start_timer("reply", SECOND);
        }),
        replies_in_time(),
    )
}

fn replies_in_time() -> Step {
    step(|context, this| {
        if context.snapshot_present("p") {
            assert_eq!(context.receive("p").event, "pong");
            context.stop_timer("reply");
            context.setverdict(Verdict::Pass, "");
            this.end();
        } else if context.timed_out("reply") {
            context.timeout("reply");
            context.setverdict(Verdict::Fail, "no reply in time");
            this.end();
        }
    })
}

/// An MTC whose port `p` is mapped to `sut`: it asks there, and waits for the
/// answer within a second.
fn asks_the_sut() -> (Configuration, Machines) {
    let configuration = Configuration {
        timers_of_type: by_type(&[("Tester", "reply")]),
        ..mapped("Tester")
    };
    let machines = Machines::default().with(
        "Tester",
        (
            step(|context, _| {
                context.send("p", message("ping"));
                context.start_timer("reply", SECOND);
            }),
            replies_in_time(),
        ),
    );
    (configuration, machines)
}

fn run(
    configuration: Configuration,
    machines: &Machines,
    adapter: impl SystemAdapter + 'static,
    guard: Option<Duration>,
) -> TestCaseResult {
    run_with(
        configuration,
        machines,
        adapter,
        guard,
        ModuleParameters::default(),
    )
}

fn run_with(
    configuration: Configuration,
    machines: &Machines,
    adapter: impl SystemAdapter + 'static,
    guard: Option<Duration>,
    parameters: ModuleParameters,
) -> TestCaseResult {
    prepared(configuration, machines, adapter, guard, parameters)
        .run()
        .expect("no call of the adapter fails")
}

/// The run `run_with` runs, not started yet.
fn prepared(
    configuration: Configuration,
    machines: &Machines,
    adapter: impl SystemAdapter + 'static,
    guard: Option<Duration>,
    parameters: ModuleParameters,
) -> TestCaseRun {
    TestCaseRun::new(
        configuration,
        machines.factory(),
        Box::new(adapter),
        guard,
        parameters,
    )
}

/// The records a sink was given so far, which a test reads beside the run.
type Given = Arc<Mutex<Vec<TestLogRecord>>>;

/// A sink that keeps every record it is given.
fn keeping() -> (RecordSink, Given) {
    let given = Given::default();
    let keeps = Arc::clone(&given);
    let sink: RecordSink =
        Box::new(move |record: &TestLogRecord| keeps.lock().unwrap().push(record.clone()));
    (sink, given)
}

/// The kinds of `records`, as the test log names them.
fn kinds(records: &[TestLogRecord]) -> Vec<&'static str> {
    records.iter().map(|record| record.event.kind()).collect()
}

mod test_verdict {
    use super::*;

    #[test]
    fn only_ever_becomes_worse() {
        assert_eq!(worse(Verdict::Pass, Verdict::None), Verdict::Pass);
        assert_eq!(
            worse(Verdict::Pass, Verdict::Inconclusive),
            Verdict::Inconclusive
        );
        assert_eq!(worse(Verdict::Fail, Verdict::Pass), Verdict::Fail);
        assert_eq!(worse(Verdict::Fail, Verdict::Error), Verdict::Error);
    }
}

mod test_port {
    use super::*;

    /// The event of `entry`, which is a message.
    fn event(entry: &Queued) -> &str {
        match entry {
            Queued::Message(message) => &message.event,
            Queued::Unreadable(unreadable) => panic!("no message: {unreadable:?}"),
        }
    }

    #[test]
    fn a_snapshot_sees_only_what_was_queued_when_it_was_taken() {
        let mut port = Port::default();
        port.take_snapshot();
        assert!(port.enqueue(Queued::Message(message("late"))));
        assert!(
            port.snapshot().is_none(),
            "a message that arrives after the snapshot is not in it"
        );
        port.take_snapshot();
        assert!(port.snapshot().is_some());
        assert!(port.enqueue(Queued::Message(message("behind"))));
        assert_eq!(
            event(port.snapshot().unwrap()),
            "late",
            "a later message goes behind the head"
        );
        assert_eq!(event(&port.remove_head()), "late");
        assert_eq!(port.len(), 1);
    }

    /// docs/adr/0102, amendment of 2026-12-26: octets no codec read take their
    /// turn in the queue as a message does, and are removed as they came.
    #[test]
    fn octets_no_codec_read_take_their_turn_in_the_queue() {
        let unreadable = UnreadableOctets {
            type_name: "frame".to_string(),
            octets: vec![0xFF, 0x00],
            why: "0xFF is no frame".to_string(),
        };
        let mut port = Port::default();
        assert!(port.enqueue(Queued::Message(message("first"))));
        assert!(port.enqueue(Queued::Unreadable(unreadable.clone())));
        assert!(port.enqueue(Queued::Message(message("last"))));
        assert_eq!(event(&port.remove_head()), "first");
        port.take_snapshot();
        assert_eq!(port.snapshot().unwrap().type_name(), "frame");
        let Queued::Unreadable(removed) = port.remove_head() else {
            panic!("the octets were behind the first message");
        };
        assert_eq!(removed, unreadable);
        assert_eq!(event(&port.remove_head()), "last");
        assert!(port.is_empty());
    }
}

mod test_timer {
    use super::*;

    #[test]
    fn times_out_at_its_instant_and_restarts_when_started_again() {
        let mut timer = Timer::default();
        timer.start(0, 10);
        timer.update(9);
        assert_eq!(timer.status(), TimerStatus::Running);
        timer.start(5, 10);
        assert_eq!(
            timer.expiry(),
            Some(15),
            "a running timer that is started again restarts"
        );
        timer.update(15);
        assert_eq!(timer.status(), TimerStatus::Timeout);
        timer.take_snapshot();
        assert!(timer.snapshot_timed_out());
        timer.timeout_taken();
        assert_eq!(timer.status(), TimerStatus::Idle);
        timer.stop();
        assert_eq!(
            timer.status(),
            TimerStatus::Idle,
            "stopping a timer that is not running does nothing"
        );
    }
}

mod test_case_run_test {
    use super::*;

    /// P6, P9, §3.2: a message sent in a round is taken in a later round, and
    /// the whole exchange happens at one instant, because a branch fired in each
    /// round.
    #[test]
    fn an_answered_request_passes_without_time_moving() {
        let machines = Machines::default().with("Tester", tester()).with(
            "Echo",
            (
                idle(),
                step(|context, _| {
                    if context.snapshot_present("q") {
                        assert_eq!(context.receive("q").event, "ping");
                        context.send("q", message("pong"));
                    }
                }),
            ),
        );
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(result.ended_at, 0);
        assert!(
            logged(&result, "echo", LogKind::Kill),
            "the MTC's end removes the PTC (P10)"
        );
    }

    /// P7, §3.3: with nothing to receive, time advances to the timer's instant.
    #[test]
    fn an_unanswered_request_fails_when_its_timer_expires() {
        let machines = Machines::default()
            .with("Tester", tester())
            .with("Echo", (idle(), idle()));
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Fail);
        assert_eq!(result.ended_at, SECOND);
    }

    /// P13: no branch can fire and no instant is pending, so the test case can
    /// never end; the runtime ends it with error.
    #[test]
    fn a_test_case_that_can_never_end_is_an_error() {
        let machines = Machines::default().with("Waiter", (idle(), idle()));
        let result = run(mapped("Waiter"), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Error);
        assert!(logged(&result, "mtc", LogKind::Error));
    }

    /// P11: the guard instant ends a test case that has not ended, with error.
    #[test]
    fn the_guard_ends_a_test_case_with_error() {
        let machines = Machines::default().with(
            "Waiter",
            (
                step(|context, _| context.setverdict(Verdict::Pass, "")),
                idle(),
            ),
        );
        let result = run(
            mapped("Waiter"),
            &machines,
            TraceAdapter::default(),
            Some(5 * SECOND),
        );
        assert_eq!(result.verdict, Verdict::Error);
        assert_eq!(result.ended_at, 5 * SECOND);
    }

    /// §2.2, §12.2: a mapped port's sends reach the adapter, and the trace's
    /// inputs reach the port at their instants.
    #[test]
    fn a_mapped_port_talks_to_the_system_adapter_on_the_logical_clock() {
        let (configuration, machines) = asks_the_sut();
        let adapter = TraceAdapter::replaying(vec![input(500, "sut", "pong")]);
        let sent = Arc::clone(&adapter.sent);
        let result = run(configuration, &machines, adapter, None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(result.ended_at, 500);
        let sent = sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].system_port, "sut");
        assert_eq!(sent[0].event, "ping");
    }

    /// P9, P14: a removed PTC's verdict still counts in the test case verdict.
    #[test]
    fn a_removed_ptcs_verdict_still_counts() {
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| {
                        context.create("echo");
                        context.start_timer("reply", 10);
                    }),
                    step(|context, this| {
                        if context.timed_out("reply") {
                            context.timeout("reply");
                            context.kill("echo");
                            context.setverdict(Verdict::Pass, "");
                            this.end();
                        }
                    }),
                ),
            )
            .with(
                "Echo",
                (
                    step(|context, _| context.setverdict(Verdict::Fail, "")),
                    idle(),
                ),
            );
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Fail);
    }

    /// §3.2 step 4: components select one at a time in creation order, so when
    /// the MTC terminates in a round, a PTC that would have selected after it in
    /// that round does not.
    #[test]
    fn nothing_selects_after_the_mtc_terminates_in_the_round() {
        let mut configuration = mtc_and_echo();
        configuration
            .timers_of_type
            .insert("Echo".to_string(), ids(&["late"]));
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| {
                        context.create("echo");
                        context.start_timer("reply", 10);
                    }),
                    step(|context, this| {
                        if context.timed_out("reply") {
                            context.timeout("reply");
                            context.setverdict(Verdict::Pass, "");
                            this.end();
                        }
                    }),
                ),
            )
            .with(
                "Echo",
                (
                    step(|context, _| context.start_timer("late", 10)),
                    step(|context, _| {
                        if context.timed_out("late") {
                            context.timeout("late");
                            context.setverdict(Verdict::Fail, "");
                        }
                    }),
                ),
            );
        let result = run(configuration, &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert!(!logged(&result, "echo", LogKind::Timeout));
    }

    /// P2, P10: a PTC that terminates is in DONE from the next snapshot on, and
    /// a done branch removes nothing.
    #[test]
    fn a_done_branch_sees_a_ptc_that_terminated() {
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| context.create("echo")),
                    step(|context, this| {
                        if context.done("echo") {
                            context.done_taken("echo");
                            context.kill("echo");
                            this.end();
                        }
                    }),
                ),
            )
            .with(
                "Echo",
                (
                    step(|context, this| {
                        context.setverdict(Verdict::Pass, "");
                        this.end();
                    }),
                    idle(),
                ),
            );
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert!(logged(&result, "echo", LogKind::Done));
    }

    /// The SUT's four messages, all at `NOW = 0`: a record of another type,
    /// another event, another value, and the one the template matches.
    #[derive(Default)]
    struct FourInputs {
        given: bool,
    }

    impl SystemAdapter for FourInputs {
        fn start(&mut self) -> Answer<Clock> {
            Ok(Clock::Virtual)
        }

        fn send(&mut self, _port: &str, _crossing: &Crossing, _now: Instant) -> Answer<()> {
            Ok(())
        }

        fn next_input(&mut self, _until: Option<Instant>) -> Answer<Option<Instant>> {
            Ok(None)
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }

        fn take_inputs_due(&mut self, now: Instant) -> Answer<Vec<(String, Crossing)>> {
            if now != 0 || self.given {
                return Ok(Vec::new());
            }
            self.given = true;
            let written = |written: &String| canonical::text(written);
            let number = |n: &i32| canonical::integer(*n);
            Ok(vec![
                (
                    "sut".to_string(),
                    Crossing::Value(Message::new("number", "7".to_string(), "text", written)),
                ),
                (
                    "sut".to_string(),
                    Crossing::Value(Message::new("other", 7_i32, "number", number)),
                ),
                (
                    "sut".to_string(),
                    Crossing::Value(Message::new("number", 6_i32, "number", number)),
                ),
                (
                    "sut".to_string(),
                    Crossing::Value(Message::new("number", 7_i32, "number", number)),
                ),
            ])
        }
    }

    /// P2, §12.3: a receive branch with a template matches only a message of
    /// its record, under its record's event, whose value its `match` holds; the
    /// guard reads the snapshot and removes nothing.
    #[test]
    fn a_receive_with_a_template_matches_only_its_records_value() {
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let saw = Arc::clone(&seen);
        let machines = Machines::default().with(
            "Reader",
            (
                idle(),
                step(move |context, this| {
                    let is_seven = |value: &i32| *value == 7;
                    if receives::<i32>(context, "p", "number", is_seven) {
                        saw.lock().unwrap().push("seven".to_string());
                        assert!(
                            receives::<i32>(context, "p", "number", is_seven),
                            "a guard that matched removed the message"
                        );
                        context.receive("p");
                        this.end();
                    } else if context.snapshot_present("p") {
                        let event = context.with_snapshot("p", |head| match head {
                            Some(Queued::Message(message)) => Some(message.event.clone()),
                            Some(Queued::Unreadable(_)) | None => None,
                        });
                        saw.lock().unwrap().extend(event);
                        context.receive("p");
                    }
                }),
            ),
        );
        let result = run(mapped("Reader"), &machines, FourInputs::default(), None);
        assert_eq!(
            *seen.lock().unwrap(),
            ids(&["number", "other", "number", "seven"]),
            "a value of another type, another event and another value do not match"
        );
        assert_eq!(result.verdict, Verdict::None);
    }

    /// §11.5, §11.8: a component reads the module parameters of its run into
    /// its variables before it starts, as a generated machine reads each through
    /// the reader of the type it declares.
    pub(super) fn reads_job(job: &Arc<Mutex<Option<u32>>>) -> (Step, Step) {
        let job = Arc::clone(job);
        (
            step(move |context, this| {
                let read = context.read_module_parameters(|given| {
                    let value = u32::from_saved(given.of("job")?, "job")?;
                    *job.lock().unwrap() = Some(value);
                    Ok(())
                });
                if !read {
                    return;
                }
                context.setverdict(Verdict::Pass, "");
                this.end();
            }),
            idle(),
        )
    }

    /// §11.8: the value the run is given is the one the component reads, and
    /// the component starts on it.
    #[test]
    fn a_component_reads_the_module_parameter_its_run_is_given() {
        let job = Arc::new(Mutex::new(None));
        let machines = Machines::default().with("Reader", reads_job(&job));
        let mut parameters = ModuleParameters::default();
        parameters.set("job", 7_u32.to_saved());
        let result = run_with(
            lone("Reader"),
            &machines,
            TraceAdapter::default(),
            None,
            parameters,
        );
        assert_eq!(*job.lock().unwrap(), Some(7));
        assert_eq!(result.verdict, Verdict::Pass);
    }

    /// P13: a module parameter the run has no value for is a dynamic error,
    /// named in the log, and the component goes no further than the read.
    #[test]
    fn a_module_parameter_the_run_is_not_given_is_an_error() {
        let job = Arc::new(Mutex::new(None));
        let machines = Machines::default().with("Reader", reads_job(&job));
        let result = run(lone("Reader"), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Error);
        assert_eq!(*job.lock().unwrap(), None);
        let last = result.log.last().expect("the run logged its error");
        assert_eq!(last.kind, LogKind::Error);
        assert!(last.detail.contains("'job'"), "{}", last.detail);
    }

    /// P13: a value that is not of the type the component declares is refused
    /// as a restored value of another type is, and not converted.
    #[test]
    fn a_module_parameter_of_another_type_is_an_error() {
        let job = Arc::new(Mutex::new(None));
        let machines = Machines::default().with("Reader", reads_job(&job));
        let mut parameters = ModuleParameters::default();
        parameters.set("job", "seven".to_string().to_saved());
        let result = run_with(
            lone("Reader"),
            &machines,
            TraceAdapter::default(),
            None,
            parameters,
        );
        assert_eq!(result.verdict, Verdict::Error);
        assert_eq!(*job.lock().unwrap(), None);
        assert!(logged(&result, "mtc", LogKind::Error));
    }

    /// P13: a component type the factory of machines makes no machine for ends
    /// the run with error where a component of it is created.
    #[test]
    fn a_component_type_with_no_machine_is_an_error() {
        let none: MachineFactory =
            Arc::new(|_: &str| -> Option<Box<dyn ComponentMachine>> { None });
        let result = TestCaseRun::new(
            lone("Ghost"),
            none,
            Box::new(TraceAdapter::default()),
            None,
            ModuleParameters::default(),
        )
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(result.verdict, Verdict::Error);
        assert!(logged(&result, "mtc", LogKind::Error));
        assert!(
            !logged(&result, "mtc", LogKind::Start),
            "no component of the type was created"
        );
    }

    /// P6, P13: a send on a port whose peer is not present is a dynamic error.
    #[test]
    fn a_send_to_an_absent_peer_is_an_error() {
        let machines = Machines::default().with(
            "Tester",
            (
                step(|context, _| context.send("p", message("ping"))),
                idle(),
            ),
        );
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Error);
        assert_eq!(result.ended_at, 0);
    }
}

mod test_suite_run {
    use super::test_case_run_test::reads_job;
    use super::*;

    /// A test case whose MTC, of type `component_type`, sets `verdict` as it
    /// starts and ends there.
    fn ends_with(name: &str, component_type: &str, verdict: Verdict) -> TestCase {
        let machines = Machines::default().with(
            component_type,
            (
                step(move |context, this| {
                    context.setverdict(verdict, "");
                    this.end();
                }),
                idle(),
            ),
        );
        TestCase {
            name: name.to_string(),
            description: None,
            configuration: lone(component_type),
            machines: machines.factory(),
            module_parameters: Vec::new(),
            system_ports: Vec::new(),
            inputs: no_inputs,
            codecs: Codecs::NONE,
        }
    }

    /// The adapters of a suite's run, each a fresh TraceAdapter, recording the
    /// test case each was built for.
    fn tracing(
        built: &mut Vec<String>,
    ) -> impl FnMut(&TestBed) -> Answer<Box<dyn SystemAdapter>> + '_ {
        move |bed: &TestBed| -> Answer<Box<dyn SystemAdapter>> {
            built.push(bed.test_case.clone());
            Ok(Box::new(TraceAdapter::default()))
        }
    }

    fn selects_x(world: &Features) -> bool {
        enabled(world, "x")
    }

    fn selects_y(world: &Features) -> bool {
        enabled(world, "y")
    }

    fn world(features: &[&str]) -> Features {
        features.iter().map(|feature| feature.to_string()).collect()
    }

    fn feature(name: &str, requires: &[&str]) -> Feature {
        Feature {
            name: name.to_string(),
            requires: ids(requires),
        }
    }

    /// The module parameter `id` of the type `parameter_type`, at the default
    /// `default` in the canonical form where it has one.
    fn parameter(
        id: &str,
        parameter_type: ModuleParameterType,
        default: Option<Value>,
    ) -> ModuleParameter {
        ModuleParameter {
            id: id.to_string(),
            parameter_type,
            default,
            description: None,
            secret: false,
        }
    }

    fn execute(test_case: TestCase, guard: Option<Duration>) -> Execute {
        Execute {
            test_case,
            guard,
            max_rounds: None,
            selection: None,
        }
    }

    /// P11: the runner runs the test cases a world selects, in the suite's
    /// order, and skips the others; a test case with no selection runs in every
    /// world.
    #[test]
    fn runs_the_test_cases_a_world_selects_in_the_suites_order() {
        let suite = Suite {
            name: "ordered".to_string(),
            version: None,
            source_hash: None,
            features: vec![feature("x", &[]), feature("y", &[])],
            module_parameters: Vec::new(),
            executes: vec![
                execute(ends_with("first", "First", Verdict::Pass), None),
                Execute {
                    selection: Some(selects_x),
                    ..execute(ends_with("second", "Second", Verdict::Fail), None)
                },
                Execute {
                    selection: Some(selects_y),
                    ..execute(ends_with("third", "Third", Verdict::Inconclusive), None)
                },
            ],
        };
        let mut built = Vec::new();
        let results = run_suite(
            &suite,
            &world(&["y"]),
            tracing(&mut built),
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].test_case, "first");
        assert_eq!(results[0].verdict(), Some(Verdict::Pass));
        assert_eq!(results[1].test_case, "third");
        assert_eq!(results[1].verdict(), Some(Verdict::Inconclusive));
        assert_eq!(
            built,
            ids(&["first", "third"]),
            "an adapter is built for each case run"
        );
    }

    /// P11: each test case is a fresh run from NOW = 0 under its own guard.
    #[test]
    fn each_test_case_is_a_fresh_run_under_its_own_guard() {
        let waiting = Machines::default().with("Waiter", (idle(), idle()));
        let stuck = TestCase {
            name: "stuck".to_string(),
            description: None,
            configuration: lone("Waiter"),
            machines: waiting.factory(),
            module_parameters: Vec::new(),
            system_ports: Vec::new(),
            inputs: no_inputs,
            codecs: Codecs::NONE,
        };
        let suite = Suite {
            name: "guarded".to_string(),
            version: None,
            source_hash: None,
            features: Vec::new(),
            module_parameters: Vec::new(),
            executes: vec![
                execute(stuck, Some(5 * SECOND)),
                execute(ends_with("quick", "Quick", Verdict::Pass), None),
            ],
        };
        let mut built = Vec::new();
        let results = run_suite(
            &suite,
            &BTreeSet::new(),
            tracing(&mut built),
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit");
        assert_eq!(results.len(), 2);
        let ended: Vec<(Verdict, Instant)> = results
            .iter()
            .filter_map(|case| case.end.result())
            .map(|result| (result.verdict, result.ended_at))
            .collect();
        assert_eq!(
            ended,
            [(Verdict::Error, 5 * SECOND), (Verdict::Pass, 0)],
            "the guard ends the first, and the second starts again at NOW = 0"
        );
    }

    const UINT32: ModuleParameterType = ModuleParameterType::Integer(IntegerType::Uint32);

    /// The suite whose one test case, `reads`, reads the module parameter
    /// `job`, a `uint32` at the default `default` where it has one, and hands
    /// `job` what its component read.
    fn suite_that_reads_a_job(default: Option<Value>, job: &Arc<Mutex<Option<u32>>>) -> Suite {
        let machines = Machines::default().with("Reader", reads_job(job));
        Suite {
            name: "parameters".to_string(),
            version: None,
            source_hash: None,
            features: Vec::new(),
            module_parameters: vec![parameter("job", UINT32, default)],
            executes: vec![execute(
                TestCase {
                    name: "reads".to_string(),
                    description: None,
                    configuration: lone("Reader"),
                    machines: machines.factory(),
                    module_parameters: ids(&["job"]),
                    system_ports: Vec::new(),
                    inputs: no_inputs,
                    codecs: Codecs::NONE,
                },
                None,
            )],
        }
    }

    /// -1 §8.2.1: a value the caller gives a module parameter replaces the
    /// suite's default, in the canonical form of its type or as the literal a
    /// command line holds, and stands where there is no default.
    #[test]
    fn a_value_given_stands_in_place_of_the_default_of_a_module_parameter() {
        let mut nine = GivenValues::default();
        nine.give("job", canonical::integer(9_u32));
        let mut eleven = GivenValues::default();
        eleven.give_literal("job", "11");
        let seven = Some(canonical::integer(7_u32));
        for (default, given, read) in [
            (seven.clone(), GivenValues::default(), 7),
            (seven, nine.clone(), 9),
            (None, nine, 9),
            (None, eleven, 11),
        ] {
            let job = Arc::new(Mutex::new(None));
            let suite = suite_that_reads_a_job(default, &job);
            let mut built = Vec::new();
            let results = run_suite(&suite, &BTreeSet::new(), tracing(&mut built), &given)
                .expect("the value is one of a uint32");
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].verdict(), Some(Verdict::Pass));
            assert_eq!(*job.lock().unwrap(), Some(read));
        }
    }

    /// §12.4, docs/adr/0247, D4: what a run is asked with is judged before its
    /// first test case, and everything that does not fit is refused at once: a
    /// feature the world has without what it requires, and one the suite does
    /// not have; then the module parameters in the suite's order, one that a
    /// test case reads and nothing gives a value, and each value that is none
    /// of its type; and last the one the suite does not declare. No adapter is
    /// built and nothing of any test case runs, not of one nothing is wrong
    /// with either.
    #[test]
    fn everything_that_does_not_fit_the_suite_is_refused_before_any_test_case_runs() {
        let answers = TestCase {
            module_parameters: ids(&["answer_limit_ms", "device_address"]),
            ..ends_with("answers_in_time", "Tester", Verdict::Pass)
        };
        let suite = Suite {
            name: "bench".to_string(),
            version: None,
            source_hash: None,
            features: vec![feature("retry", &[]), feature("retry-twice", &["retry"])],
            module_parameters: vec![
                parameter(
                    "device_address",
                    ModuleParameterType::Text { bound: 64 },
                    None,
                ),
                parameter("access_key", ModuleParameterType::Bytes { bound: 16 }, None),
                parameter(
                    "expected_mode",
                    ModuleParameterType::Enum {
                        name: "device_mode".to_string(),
                        variants: ids(&["idle", "active", "faulted"]),
                    },
                    Some(canonical::enumerated("idle")),
                ),
                parameter("answer_limit_ms", UINT32, Some(canonical::integer(500_u32))),
                parameter("unread", UINT32, None),
            ],
            executes: vec![
                execute(ends_with("quick", "Quick", Verdict::Pass), None),
                execute(answers, None),
            ],
        };
        let mut given = GivenValues::default();
        given.give("access_key", canonical::text("0AF"));
        given.give_literal("answer_limit_ms", "-1");
        given.give("device_addres", canonical::text("bench-3"));
        given.give("expected_mode", canonical::text("sleeping"));
        let mut built = Vec::new();
        let refusals = run_suite(
            &suite,
            &world(&["retry-twice", "turbo"]),
            tracing(&mut built),
            &given,
        )
        .expect_err("nearly nothing of it fits");
        assert!(built.is_empty(), "{built:?}");
        let refused = |name: &str, misfit: Misfit, detail: &str| Refusal {
            name: name.to_string(),
            misfit,
            detail: detail.to_string(),
        };
        let value = Misfit::ModuleParameter;
        assert_eq!(
            refusals.all(),
            [
                refused(
                    "retry-twice",
                    Misfit::Feature(FeatureMisfit::RequirementMissing),
                    "retry-twice requires retry, which the world does not have"
                ),
                refused(
                    "turbo",
                    Misfit::Feature(FeatureMisfit::Unknown),
                    "the suite has no such feature"
                ),
                refused(
                    "device_address",
                    value(ValueMisfit::Missing),
                    "answers_in_time reads it and it has no default"
                ),
                refused(
                    "access_key",
                    value(ValueMisfit::WrongForm),
                    "octets are written as pairs of upper-case hex digits"
                ),
                refused(
                    "expected_mode",
                    value(ValueMisfit::NoSuchVariant),
                    "a device_mode is one of idle, active, faulted"
                ),
                refused(
                    "answer_limit_ms",
                    value(ValueMisfit::OutOfRange),
                    "a uint32 is at least 0"
                ),
                refused(
                    "device_addres",
                    value(ValueMisfit::Unknown),
                    "the suite declares no such module parameter"
                ),
            ]
        );
        let said = refusals.to_string();
        assert_eq!(said.lines().count(), 7, "each on a line of its own: {said}");
        assert_eq!(
            said.lines().nth(5),
            Some("module-parameter answer_limit_ms: out-of-range: a uint32 is at least 0")
        );

        let mut fitting = GivenValues::default();
        fitting.give("device_address", canonical::text("bench-3"));
        let results = run_suite(
            &suite,
            &world(&["retry", "retry-twice"]),
            tracing(&mut built),
            &fitting,
        )
        .expect("a parameter no test case reads needs no value");
        assert_eq!(results.len(), 2);
    }

    /// §12.4: only a test case the world selects has to have its values, and a
    /// module parameter a test case reads that a hand-written suite does not
    /// declare is refused as one that has none.
    #[test]
    fn a_test_case_the_world_does_not_select_needs_no_value() {
        let job = Arc::new(Mutex::new(None));
        let mut suite = suite_that_reads_a_job(None, &job);
        suite.features = vec![feature("x", &[])];
        suite.executes[0].selection = Some(selects_x);
        let none = GivenValues::default();
        assert_eq!(
            suite.judged(&world(&[]), &none),
            Ok(ModuleParameters::default())
        );
        let missing = |detail: &str| {
            vec![Refusal {
                name: "job".to_string(),
                misfit: Misfit::ModuleParameter(ValueMisfit::Missing),
                detail: detail.to_string(),
            }]
        };
        let refused = |suite: &Suite| {
            suite
                .judged(&world(&["x"]), &none)
                .expect_err("the test case reads a value nothing gives")
                .all()
                .to_vec()
        };
        assert_eq!(
            refused(&suite),
            missing("reads reads it and it has no default")
        );
        suite.module_parameters.clear();
        assert_eq!(
            refused(&suite),
            missing("a test case reads it and the suite does not declare it")
        );
    }

    /// The suite whose one test case, `linked`, maps two system ports. It hands
    /// the adapter of the first a value the document fixes and the values of
    /// three module parameters, two of which have no default, and the adapter of
    /// the second none; its component reads a fourth.
    fn suite_whose_map_hands_values_over() -> Suite {
        let ends = ends_with("linked", "Linked", Verdict::Pass);
        let linked = TestCase {
            configuration: Configuration {
                mappings: vec![
                    (Endpoint::new("mtc", "control"), "upper".to_string()),
                    (Endpoint::new("peer", "link"), "sut".to_string()),
                ],
                ..ends.configuration.clone()
            },
            module_parameters: ids(&["patience"]),
            system_ports: vec![
                SystemPort {
                    id: "sut".to_string(),
                    inputs: vec![PortMessage::octets("frame"), PortMessage::value("sign")],
                    outputs: vec![PortMessage::octets("frame")],
                    map_params: vec![
                        MapParam::fixed("opens_the_link", true.to_saved()),
                        MapParam::module_parameter("link_address", "device_address"),
                        MapParam::module_parameter("link_key", "access_key"),
                        MapParam::module_parameter("link_limit", "answer_limit_ms"),
                    ],
                },
                SystemPort {
                    id: "upper".to_string(),
                    inputs: Vec::new(),
                    outputs: vec![PortMessage::value("mode_request")],
                    map_params: Vec::new(),
                },
            ],
            ..ends
        };
        Suite {
            name: "linking".to_string(),
            version: None,
            source_hash: None,
            features: Vec::new(),
            module_parameters: vec![
                parameter(
                    "device_address",
                    ModuleParameterType::Text { bound: 64 },
                    None,
                ),
                parameter("access_key", ModuleParameterType::Bytes { bound: 16 }, None),
                parameter("answer_limit_ms", UINT32, Some(canonical::integer(500_u32))),
                parameter("patience", UINT32, Some(canonical::integer(7_u32))),
            ],
            executes: vec![execute(linked, None)],
        }
    }

    /// docs/adr/0247, D6 and D12: what makes an adapter is told of each system
    /// port the test case maps, in the order its configuration declares them:
    /// the port of the component behind it, the message types of its two lists,
    /// and what its map hands over by the names the type of the port declares, a
    /// value the document fixes beside one that was given and a default. What
    /// the components read and no map names is not told, and printed a value
    /// is its name alone.
    #[test]
    fn an_adapter_is_told_of_the_ports_it_is_made_for_and_what_their_maps_hand_over() {
        let mut given = GivenValues::default();
        given.give("device_address", canonical::text("bench-3"));
        given.give("access_key", canonical::text("0AFF"));
        let mut beds: Vec<TestBed> = Vec::new();
        let results = run_suite(
            &suite_whose_map_hands_values_over(),
            &Features::default(),
            |bed: &TestBed| -> Answer<Box<dyn SystemAdapter>> {
                beds.push(bed.clone());
                Ok(Box::new(TraceAdapter::default()))
            },
            &given,
        )
        .expect("every value fits");
        assert_eq!(results[0].verdict(), Some(Verdict::Pass));
        let mut handed = ModuleParameters::default();
        handed.set("opens_the_link", true.to_saved());
        handed.set("link_address", "bench-3".to_string().to_saved());
        handed.set("link_key", bytes_to_saved(&[0x0a, 0xff]));
        handed.set("link_limit", 500_u32.to_saved());
        let [bed] = beds.as_slice() else {
            panic!("one test case has one test bed: {beds:?}");
        };
        assert_eq!(bed.test_case, "linked");
        assert_eq!(
            bed.ports,
            [
                TestBedPort {
                    system_port: "sut".to_string(),
                    component_port: Endpoint::new("peer", "link"),
                    inputs: vec![PortMessage::octets("frame"), PortMessage::value("sign")],
                    outputs: vec![PortMessage::octets("frame")],
                    values: handed,
                },
                TestBedPort {
                    system_port: "upper".to_string(),
                    component_port: Endpoint::new("mtc", "control"),
                    inputs: Vec::new(),
                    outputs: vec![PortMessage::value("mode_request")],
                    values: ModuleParameters::default(),
                },
            ]
        );
        let printed = format!("{bed:?}");
        assert!(printed.contains("link_address"), "{printed}");
        assert!(!printed.contains("bench-3"), "{printed}");
    }

    /// §12.4, docs/adr/0247, D4 and D12: a module parameter a map hands over
    /// has to have a value as one a component reads has, and to be declared.
    #[test]
    fn a_module_parameter_only_a_map_names_has_to_have_a_value() {
        let mut suite = suite_whose_map_hands_values_over();
        assert_eq!(
            suite.executes[0].test_case.test_bed_values(),
            BTreeSet::from(["access_key", "answer_limit_ms", "device_address"])
        );
        let missing = |suite: &Suite| -> Vec<(String, String)> {
            suite
                .judged(&Features::default(), &GivenValues::default())
                .expect_err("a map hands over a value nothing gives")
                .all()
                .iter()
                .map(|refusal| {
                    assert_eq!(
                        refusal.misfit,
                        Misfit::ModuleParameter(ValueMisfit::Missing)
                    );
                    (refusal.name.clone(), refusal.detail.clone())
                })
                .collect()
        };
        let refused = |name: &str, detail: &str| (name.to_string(), detail.to_string());
        let no_default = "linked reads it and it has no default";
        assert_eq!(
            missing(&suite),
            [
                refused("device_address", no_default),
                refused("access_key", no_default),
            ]
        );
        suite.module_parameters.remove(0);
        assert_eq!(
            missing(&suite),
            [
                refused("access_key", no_default),
                refused(
                    "device_address",
                    "a test case reads it and the suite does not declare it"
                ),
            ]
        );
    }

    /// §12.4, docs/adr/0247, D6: a test case for which no adapter could be made
    /// never started: it has no verdict, no record and so no test log, which
    /// states a verdict. It says why, and the test case after it is run. Where
    /// the wait of the making was ended by the stop of the run, what the maker
    /// answered is no failure, and the run was stopped.
    #[test]
    fn a_test_case_whose_adapter_cannot_be_made_has_no_verdict() {
        let suite = Suite {
            name: "unadapted".to_string(),
            version: None,
            source_hash: None,
            features: Vec::new(),
            module_parameters: Vec::new(),
            executes: ["unreachable", "stopped", "reached"]
                .map(|name| execute(ends_with(name, "Only", Verdict::Pass), None))
                .to_vec(),
        };
        let unreachable = TestSystemFailure::new(
            AdapterFailure::UpperTesterUnreachable,
            "the upper tester did not answer",
        );
        let results = run_suite(
            &suite,
            &BTreeSet::new(),
            |bed: &TestBed| -> Answer<Box<dyn SystemAdapter>> {
                if bed.test_case == "reached" {
                    return Ok(Box::new(TraceAdapter::default()));
                }
                if bed.test_case == "stopped" {
                    bed.stop.stop();
                }
                Err(unreachable.clone())
            },
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit");
        let ends: Vec<&TestCaseEnd> = results.iter().map(|case| &case.end).collect();
        assert_eq!(
            ends[0],
            &TestCaseEnd::Failed(FailedRun {
                failed_at: 0,
                log: Vec::new(),
                records: Vec::new(),
                failure: unreachable.clone().into(),
                close_failure: None,
            })
        );
        assert_eq!(
            ends[1],
            &TestCaseEnd::Stopped(StoppedRun {
                stopped_at: 0,
                log: Vec::new(),
                records: Vec::new(),
            })
        );
        let logged: Vec<bool> = results
            .iter()
            .map(|case| case.canonical_log(&suite.name).is_some())
            .collect();
        assert_eq!(logged, [false, false, true]);
        let verdicts: Vec<Option<Verdict>> = results.iter().map(|case| case.verdict()).collect();
        assert_eq!(verdicts, [None, None, Some(Verdict::Pass)]);
    }
}

mod the_shared_handle {
    use super::*;

    /// A snapshot reader runs while the run's state is held, so a call it makes
    /// into its context is re-entrant: it panics, naming the component, and
    /// does not deadlock.
    #[test]
    #[should_panic(expected = "re-entrant access to the test run from mtc")]
    fn a_call_into_the_context_from_a_snapshot_reader_panics() {
        let machines = Machines::default().with(
            "Reader",
            (
                step(|context, _| {
                    context.with_snapshot("p", |_| context.log("inside the reader"));
                }),
                idle(),
            ),
        );
        run(mapped("Reader"), &machines, TraceAdapter::default(), None);
    }

    /// P9, P13: a component whose machine is running is not removed under it.
    /// The PTC's start kills the MTC, whose own start is still running; that is
    /// a dynamic error, and the MTC stays.
    #[test]
    fn a_kill_of_a_component_whose_machine_runs_is_an_error() {
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| {
                        context.create("echo");
                        context.setverdict(Verdict::Pass, "");
                    }),
                    idle(),
                ),
            )
            .with("Echo", (step(|context, _| context.kill("mtc")), idle()));
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Error);
        assert!(logged(&result, "echo", LogKind::Error));
        assert!(
            !logged(&result, "mtc", LogKind::Kill),
            "the MTC was not removed"
        );
        assert!(
            logged(&result, "mtc", LogKind::Verdict),
            "the MTC's start ran on after the refused kill"
        );
    }

    /// A context names one creation of its component: once the PTC is removed,
    /// a call through a context it handed out panics instead of reaching
    /// another component.
    #[test]
    #[should_panic(expected = "the component echo was removed, and its context outlived it")]
    fn a_context_does_not_outlive_its_component() {
        let kept: Arc<Mutex<Option<ComponentContext>>> = Arc::new(Mutex::new(None));
        let keeps = Arc::clone(&kept);
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(move |context, _| {
                        context.create("echo");
                        context.kill("echo");
                        let echo = kept
                            .lock()
                            .unwrap()
                            .clone()
                            .expect("the echo kept its context");
                        echo.setverdict(Verdict::Fail, "after its removal");
                    }),
                    idle(),
                ),
            )
            .with(
                "Echo",
                (
                    step(move |context, _| *keeps.lock().unwrap() = Some(context.clone())),
                    idle(),
                ),
            );
        run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
    }
}

mod the_doors {
    use super::*;
    use sce_rust_runtime::test::message_value;
    use sce_rust_runtime::{
        HostInvokeCancel, HostInvokeEvent, HostInvokeRequest, HostInvokeResponse, HostSendRequest,
        HostSendResponse,
    };

    /// The test-port processor, under the bounds `Engine::register_event_processor`
    /// takes a handler with.
    type SendProcessor = Box<dyn FnMut(HostSendRequest) -> Vec<HostSendResponse> + Send + 'static>;

    /// The test-component invoker, under the bounds `Engine::register_invoker`
    /// takes a handler with.
    type Invoker = Box<dyn FnMut(HostInvokeEvent) -> Option<HostInvokeResponse> + Send + 'static>;

    /// A send (P6): the request carries the template's value, which the run
    /// appends to the connected port, or hands the system adapter.
    fn test_port_processor(context: ComponentContext) -> SendProcessor {
        Box::new(move |request: HostSendRequest| {
            let value = request
                .value
                .expect("a test-port send carries its template's value");
            context.send(
                &request.target,
                Message {
                    event: request.event_name,
                    value,
                },
            );
            Vec::new()
        })
    }

    /// A PTC (P9): the start creates it, the cancel removes it.
    fn test_component_invoker(context: ComponentContext) -> Invoker {
        Box::new(move |event: HostInvokeEvent| {
            match event {
                HostInvokeEvent::Start(request) => context.create(&request.invoke_id),
                HostInvokeEvent::Cancel(cancel) => context.kill(&cancel.invoke_id),
            }
            None
        })
    }

    /// The record a template of the port type reads.
    struct Ping {
        n: u32,
    }

    /// A `Ping` in the canonical form of the test log, as the unit of a
    /// template over its record writes it.
    fn ping_canonical(ping: &Ping) -> Value {
        canonical::record([("n", Some(canonical::integer(ping.n)))])
    }

    /// An MTC wired as a generated one is: its start registers the two
    /// processors, each holding a clone of its context, and it reaches the doors
    /// of the run only through them. Entering its state invokes `echo` and
    /// sends it a `Ping`; a timeout leaves the state, which cancels the invoke.
    #[derive(Default)]
    struct Tester {
        invoker: Option<Invoker>,
        context: Option<ComponentContext>,
        ended: bool,
    }

    impl ComponentMachine for Tester {
        fn start(&mut self, context: ComponentContext) {
            let mut send = test_port_processor(context.clone());
            let mut invoker = test_component_invoker(context.clone());
            invoker(HostInvokeEvent::Start(Box::new(HostInvokeRequest {
                invoke_id: "echo".to_string(),
                ..HostInvokeRequest::default()
            })));
            send(HostSendRequest {
                event_name: "ping".to_string(),
                target: "p".to_string(),
                value: Some(message_value(Ping { n: 3 }, "ping", ping_canonical)),
                ..HostSendRequest::default()
            });
            context.start_timer("reply", 10);
            self.invoker = Some(invoker);
            self.context = Some(context);
        }

        fn deliver_snapshot(&mut self) {
            let context = self
                .context
                .clone()
                .expect("a snapshot is delivered only to a started machine");
            if !context.timed_out("reply") {
                return;
            }
            context.timeout("reply");
            let invoker = self
                .invoker
                .as_mut()
                .expect("the start registered the invoker");
            invoker(HostInvokeEvent::Cancel(HostInvokeCancel {
                invoke_id: "echo".to_string(),
                ..HostInvokeCancel::default()
            }));
            context.setverdict(Verdict::Pass, "");
            self.ended = true;
        }

        fn terminated(&self) -> bool {
            self.ended
        }
    }

    fn position(result: &TestCaseResult, component: &str, kind: LogKind) -> usize {
        result
            .log
            .iter()
            .position(|record| record.component == component && record.kind == kind)
            .unwrap_or_else(|| panic!("no {kind:?} of {component} in {:?}", result.log))
    }

    /// §12.3: the PTC the invoker's start creates receives the value the
    /// processor's send carried, by its type, and the invoker's cancel removes
    /// it at the timeout, before the MTC's verdict.
    #[test]
    fn a_send_and_a_ptc_go_through_the_host_processors() {
        let echo = step(|context, _| {
            if receives::<Ping>(context, "q", "ping", |ping| ping.n == 3) {
                context.receive("q");
                context.setverdict(Verdict::Pass, "the value arrived");
            } else if context.snapshot_present("q") {
                context.receive("q");
                context.setverdict(Verdict::Fail, "another value arrived");
            }
        });
        let factory: MachineFactory = Arc::new(
            move |component_type: &str| -> Option<Box<dyn ComponentMachine>> {
                match component_type {
                    "Tester" => Some(Box::new(Tester::default())),
                    "Echo" => Some(Box::new(Scripted {
                        on_start: idle(),
                        on_snapshot: Arc::clone(&echo),
                        context: None,
                        ended: false,
                    })),
                    _ => None,
                }
            },
        );
        let result = TestCaseRun::new(
            mtc_and_echo(),
            factory,
            Box::new(TraceAdapter::default()),
            None,
            ModuleParameters::default(),
        )
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(result.verdict, Verdict::Pass, "{:?}", result.log);
        let created = position(&result, "echo", LogKind::Create);
        let sent = position(&result, "mtc", LogKind::Send);
        let received = position(&result, "echo", LogKind::Receive);
        let killed = position(&result, "echo", LogKind::Kill);
        let verdict = position(&result, "mtc", LogKind::Verdict);
        assert!(created < sent && sent < received, "{:?}", result.log);
        assert_eq!(result.log[sent].detail, "p ping");
        assert_eq!(result.log[received].detail, "q ping");
        assert_eq!(result.log[killed].at, 10, "the cancel came at the timeout");
        assert!(killed < verdict, "the cancel removed the PTC, not the end");
        assert!(logged(&result, "echo", LogKind::Verdict));
    }
}

/// The test log (docs/SCE_TEST_PROFILE.md §12.5; docs/adr/0091, C3): each
/// record written where the semantics places its event, in the order the
/// rounds produce them, and the whole log in its one canonical text. The C++
/// runtime writes the same bytes of the same runs (`TheTestLog` in
/// `tests/test_runtime/TestCaseRunTest.cpp`).
mod the_test_log {
    use super::*;

    /// An MTC and its echo, joined `p` to `q`; the MTC has two timers.
    fn pinging() -> Configuration {
        Configuration {
            mtc_type: "Tester".to_string(),
            ptc_types: BTreeMap::from([("echo".to_string(), "Echo".to_string())]),
            ports_of_type: by_type(&[("Tester", "p"), ("Echo", "q")]),
            timers_of_type: by_type(&[("Tester", "t"), ("Tester", "s")]),
            capacities_of_type: BTreeMap::new(),
            connections: vec![(Endpoint::new("mtc", "p"), Endpoint::new("echo", "q"))],
            mappings: Vec::new(),
        }
    }

    /// The ping's value, a record of one number of the record type `ping`, as
    /// the unit of a template over it writes it.
    fn ping(n: u32) -> Message {
        Message::new("ping", n, "ping", |n| {
            canonical::record([("n", Some(canonical::integer(*n)))])
        })
    }

    /// The MTC creates the echo, pings it, starts two timers and logs; at the
    /// first timer's timeout it stops the second, and the first again, which
    /// no longer runs, and passes. The echo takes the ping, passes with a
    /// reason, and terminates.
    fn pinging_machines() -> Machines {
        Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| {
                        context.create("echo");
                        context.send("p", ping(3));
                        context.start_timer("t", 10);
                        context.start_timer("s", 20);
                        context.log("asked \"echo\"");
                    }),
                    step(|context, this| {
                        if context.timed_out("t") {
                            context.timeout("t");
                            context.stop_timer("s");
                            context.stop_timer("t");
                            context.setverdict(Verdict::Pass, "");
                            this.end();
                        }
                    }),
                ),
            )
            .with(
                "Echo",
                (
                    idle(),
                    step(|context, this| {
                        if context.snapshot_present("q") {
                            context.receive("q");
                            context.setverdict(Verdict::Pass, "pinged");
                            this.end();
                        }
                    }),
                ),
            )
    }

    fn suite_of(test_case: TestCase) -> Suite {
        Suite {
            name: "logged_suite".to_string(),
            version: None,
            source_hash: None,
            features: Vec::new(),
            module_parameters: Vec::new(),
            executes: vec![Execute {
                test_case,
                guard: None,
                max_rounds: None,
                selection: None,
            }],
        }
    }

    /// P4, P6, P7, P8, P9, P10, P12, P14: the whole log of a run through the
    /// suite's runner. The echo's work comes in the round after the MTC's
    /// start, at NOW = 0, the timeout at 10; the stop of a timer that no
    /// longer runs, and the removal of the terminated echo when the MTC ends,
    /// write no record.
    #[test]
    fn a_run_writes_each_record_where_its_event_happens() {
        let suite = suite_of(TestCase {
            name: "pings_the_echo".to_string(),
            description: None,
            configuration: pinging(),
            machines: pinging_machines().factory(),
            module_parameters: Vec::new(),
            system_ports: Vec::new(),
            inputs: no_inputs,
            codecs: Codecs::NONE,
        });
        let results = run_suite(
            &suite,
            &Features::default(),
            |_: &TestBed| -> Answer<Box<dyn SystemAdapter>> {
                Ok(Box::new(TraceAdapter::default()))
            },
            &GivenValues::default(),
        )
        .expect("nothing is asked that does not fit");
        assert_eq!(results.len(), 1);
        assert_eq!(
            results[0].canonical_log(&suite.name).as_deref(),
            Some(concat!(
                "{\"records\":[",
                "{\"at\":\"0\",\"kind\":\"test-case-started\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Tester\"},",
                "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-created\",\"type\":\"Echo\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"message-sent\",\"port\":\"p\",",
                "\"type\":\"ping\",\"value\":{\"n\":\"3\"}},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"10\",\"kind\":\"timer-started\",",
                "\"timer\":\"t\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"20\",\"kind\":\"timer-started\",",
                "\"timer\":\"s\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"log\",\"text\":\"asked \\\"echo\\\"\"},",
                "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"message-received\",\"port\":\"q\",",
                "\"type\":\"ping\",\"value\":{\"n\":\"3\"}},",
                "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"verdict-set\",\"reason\":\"pinged\",",
                "\"verdict\":\"pass\"},",
                "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-done\",\"verdict\":\"pass\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-timed-out\",\"timer\":\"t\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-stopped\",\"timer\":\"s\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"pass\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"component-done\",\"verdict\":\"pass\"},",
                "{\"at\":\"10\",\"kind\":\"test-case-ended\",\"verdict\":\"pass\"}",
                "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\",",
                "\"test_case\":\"pings_the_echo\",\"verdict\":\"pass\"}",
            ))
        );
    }

    /// P9: the kill of a PTC that still runs writes `component-killed` where
    /// it happens, before what the killer does next; a second kill of it finds
    /// nothing present and writes nothing. The MTC's end then removes no PTC,
    /// so the end writes no kill either (P10).
    #[test]
    fn a_kill_writes_its_record_where_it_happens() {
        let machines = Machines::default()
            .with(
                "Tester",
                (
                    step(|context, _| {
                        context.create("echo");
                        context.start_timer("reply", 10);
                    }),
                    step(|context, this| {
                        if context.timed_out("reply") {
                            context.timeout("reply");
                            context.kill("echo");
                            context.kill("echo");
                            context.setverdict(Verdict::Pass, "");
                            this.end();
                        }
                    }),
                ),
            )
            .with("Echo", (idle(), idle()));
        let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(
            result.canonical_log("logged_suite", "kills_the_echo"),
            concat!(
                "{\"records\":[",
                "{\"at\":\"0\",\"kind\":\"test-case-started\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Tester\"},",
                "{\"at\":\"0\",\"component\":\"echo\",\"kind\":\"component-created\",\"type\":\"Echo\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"duration_us\":\"10\",\"kind\":\"timer-started\",",
                "\"timer\":\"reply\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"timer-timed-out\",\"timer\":\"reply\"},",
                "{\"at\":\"10\",\"component\":\"echo\",\"kind\":\"component-killed\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"pass\"},",
                "{\"at\":\"10\",\"component\":\"mtc\",\"kind\":\"component-done\",\"verdict\":\"pass\"},",
                "{\"at\":\"10\",\"kind\":\"test-case-ended\",\"verdict\":\"pass\"}",
                "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\",",
                "\"test_case\":\"kills_the_echo\",\"verdict\":\"pass\"}",
            )
        );
    }

    /// P13: an error the runtime sets is a verdict without the runtime's own
    /// reason, which another runtime would not write alike.
    #[test]
    fn an_error_the_runtime_sets_is_logged_without_its_cause() {
        let machines = Machines::default().with("Waiter", (idle(), idle()));
        let result = run(lone("Waiter"), &machines, TraceAdapter::default(), Some(7));
        assert_eq!(result.verdict, Verdict::Error);
        assert_eq!(
            result.canonical_log("logged_suite", "waits"),
            concat!(
                "{\"records\":[",
                "{\"at\":\"0\",\"kind\":\"test-case-started\"},",
                "{\"at\":\"0\",\"component\":\"mtc\",\"kind\":\"component-created\",\"type\":\"Waiter\"},",
                "{\"at\":\"7\",\"component\":\"mtc\",\"kind\":\"verdict-set\",\"verdict\":\"error\"},",
                "{\"at\":\"7\",\"kind\":\"test-case-ended\",\"verdict\":\"error\"}",
                "],\"schema\":\"sce-test-log.v1\",\"suite\":\"logged_suite\",",
                "\"test_case\":\"waits\",\"verdict\":\"error\"}",
            )
        );
    }
}

/// The sink of the test log (docs/SCE_TEST_PROFILE.md §12.5), which a caller
/// follows a run by.
mod the_record_sink {
    use super::*;

    /// The sink is given each record of the result once, in the result's
    /// order, and the result is the one a run without a sink gives.
    #[test]
    fn a_sink_is_given_the_records_of_the_result_in_their_order() {
        let (configuration, machines) = asks_the_sut();
        let answers = || TraceAdapter::replaying(vec![input(500, "sut", "pong")]);
        let (sink, given) = keeping();
        let result = prepared(
            configuration.clone(),
            &machines,
            answers(),
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(*given.lock().unwrap(), result.records);
        assert_eq!(result, run(configuration, &machines, answers(), None));
    }

    /// The system under test that never answers, and notes what the sink holds
    /// when the run asks it for its next input.
    struct Watching {
        given: Given,
        held: Arc<Mutex<Vec<&'static str>>>,
    }

    impl SystemAdapter for Watching {
        fn start(&mut self) -> Answer<Clock> {
            Ok(Clock::Virtual)
        }

        fn send(&mut self, _port: &str, _crossing: &Crossing, _now: Instant) -> Answer<()> {
            Ok(())
        }

        fn next_input(&mut self, _until: Option<Instant>) -> Answer<Option<Instant>> {
            let held = kinds(&self.given.lock().unwrap());
            self.held.lock().unwrap().extend(held);
            Ok(None)
        }

        fn take_inputs_due(&mut self, _now: Instant) -> Answer<Vec<(String, Crossing)>> {
            Ok(Vec::new())
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }
    }

    /// The sink is given a record as it is written and not when the run ends:
    /// while the run waits for an input, it holds what the MTC's start wrote.
    #[test]
    fn a_sink_holds_what_was_written_while_the_run_asks_for_its_next_input() {
        let (configuration, machines) = asks_the_sut();
        let (sink, given) = keeping();
        let held = Arc::new(Mutex::new(Vec::new()));
        let adapter = Watching {
            given,
            held: Arc::clone(&held),
        };
        let result = prepared(
            configuration,
            &machines,
            adapter,
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(result.verdict, Verdict::Fail, "nothing answered in time");
        assert_eq!(
            *held.lock().unwrap(),
            [
                "test-case-started",
                "component-created",
                "message-sent",
                "timer-started"
            ]
        );
    }

    /// The system under test that plays a trace, and notes each message it is
    /// sent and each it hands the run in the list the sink notes its records in.
    struct Noting {
        plays: TraceAdapter,
        notes: Arc<Mutex<Vec<String>>>,
    }

    impl SystemAdapter for Noting {
        fn start(&mut self) -> Answer<Clock> {
            self.plays.start()
        }

        fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) -> Answer<()> {
            self.notes
                .lock()
                .unwrap()
                .push(format!("sent to {system_port}"));
            self.plays.send(system_port, crossing, now)
        }

        fn next_input(&mut self, until: Option<Instant>) -> Answer<Option<Instant>> {
            self.plays.next_input(until)
        }

        fn take_inputs_due(&mut self, now: Instant) -> Answer<Vec<(String, Crossing)>> {
            let due = self.plays.take_inputs_due(now)?;
            self.notes
                .lock()
                .unwrap()
                .extend(due.iter().map(|(port, _)| format!("taken from {port}")));
            Ok(due)
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }
    }

    /// Where a message's record stands to the adapter's call of it: the record
    /// of a send right before the call, and the records of the inputs of one
    /// answer right after it, one for each in the answer's order. This is what
    /// lets a caller go from the n-th record of a port to the n-th message.
    #[test]
    fn a_message_record_stands_beside_the_adapters_call_of_the_message() {
        let machines = Machines::default().with(
            "Asker",
            (
                step(|context, _| context.send("p", message("ping"))),
                step(|context, this| {
                    if !context.snapshot_present("p") {
                        return;
                    }
                    if context.receive("p").event == "pong" {
                        context.send("p", message("thanks"));
                    } else {
                        this.end();
                    }
                }),
            ),
        );
        let notes = Arc::new(Mutex::new(Vec::new()));
        let adapter = Noting {
            plays: TraceAdapter::replaying(vec![
                input(500, "sut", "pong"),
                input(500, "sut", "bye"),
            ]),
            notes: Arc::clone(&notes),
        };
        let written = Arc::clone(&notes);
        let sink: RecordSink = Box::new(move |record: &TestLogRecord| {
            written
                .lock()
                .unwrap()
                .push(record.event.kind().to_string());
        });
        prepared(
            mapped("Asker"),
            &machines,
            adapter,
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(
            *notes.lock().unwrap(),
            [
                "test-case-started",
                "component-created",
                "message-sent",
                "sent to sut",
                "taken from sut",
                "taken from sut",
                "message-detected",
                "message-detected",
                "message-received",
                "message-sent",
                "sent to sut",
                "message-received",
                "component-done",
                "test-case-ended",
            ]
        );
    }

    /// The machines are dropped before the run returns, with its state let go,
    /// and what one writes then is in neither log, and the sink is not given it.
    #[test]
    fn a_sink_is_not_given_what_a_machine_writes_as_it_is_dropped() {
        let (factory, left) = leaving(true);
        let (sink, given) = keeping();
        let result = TestCaseRun::new(
            mtc_and_echo(),
            factory,
            Box::new(TraceAdapter::default()),
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(*left.lock().unwrap(), ids(&["echo", "mtc"]));
        assert_eq!(*given.lock().unwrap(), result.records);
        assert!(!logged(&result, "mtc", LogKind::Log));
    }
}

/// A machine that writes to the log as it is dropped, through the context it
/// keeps, and says that it was dropped.
struct Leaving {
    context: Option<ComponentContext>,
    ends: bool,
    left: Arc<Mutex<Vec<String>>>,
}

impl ComponentMachine for Leaving {
    fn start(&mut self, context: ComponentContext) {
        if context.name() == MTC_NAME {
            context.create("echo");
        }
        self.context = Some(context);
    }

    fn deliver_snapshot(&mut self) {}

    fn terminated(&self) -> bool {
        self.ends
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        if let Some(context) = &self.context {
            context.log("dropped");
            self.left.lock().unwrap().push(context.name().to_string());
        }
    }
}

/// The machines of an MTC and its echo, each a `Leaving`, and the names of
/// those dropped so far. The MTC creates the echo as it starts, and terminates
/// there where `ends` is set.
fn leaving(ends: bool) -> (MachineFactory, Arc<Mutex<Vec<String>>>) {
    let left = Arc::new(Mutex::new(Vec::new()));
    let leaves = Arc::clone(&left);
    let factory: MachineFactory = Arc::new(
        move |component_type: &str| -> Option<Box<dyn ComponentMachine>> {
            Some(Box::new(Leaving {
                context: None,
                ends: ends && component_type == "Tester",
                left: Arc::clone(&leaves),
            }))
        },
    );
    (factory, left)
}

/// The stop of a run from outside (docs/SCE_TEST_PROFILE.md §12.4): it ends the
/// run with what was written and no verdict, and never in the place of an end
/// of the test case.
mod the_stop {
    use super::*;

    /// The run a stop ended; the test fails where its test case ended.
    fn stopped(end: TestCaseEnd) -> StoppedRun {
        match end {
            TestCaseEnd::Stopped(run) => run,
            TestCaseEnd::Ended(result) => panic!("the test case ended: {result:?}"),
            TestCaseEnd::Failed(run) => panic!("the test system failed: {run:?}"),
        }
    }

    /// The system under test on a real clock, which never answers: it says that
    /// it waits for an input, and until when, waits until the stop wakes it, and
    /// then says that none is pending.
    struct WaitsForAnInput {
        stop: Stop,
        waits: mpsc::Sender<Option<Instant>>,
    }

    impl SystemAdapter for WaitsForAnInput {
        fn start(&mut self) -> Answer<Clock> {
            Ok(Clock::Real { utc_us: 0 })
        }

        fn send(&mut self, _port: &str, _crossing: &Crossing, _now: Instant) -> Answer<()> {
            Ok(())
        }

        fn next_input(&mut self, until: Option<Instant>) -> Answer<Option<Instant>> {
            let (wakes, woken) = mpsc::channel();
            let _call = self.stop.on_stop(move || {
                let _ = wakes.send(());
            });
            self.waits
                .send(until)
                .expect("the test listens for the wait");
            woken.recv().expect("the stop wakes the wait");
            Ok(None)
        }

        fn take_inputs_due(&mut self, _now: Instant) -> Answer<Vec<(String, Crossing)>> {
            assert!(!self.stop.is_stopped(), "the run went on after its stop");
            Ok(Vec::new())
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }
    }

    /// The system under test that never answers, and whose stop is raised while
    /// it is asked what is due at the first instant past the start: it then
    /// hands the run `answer`.
    struct StopsAsItIsAsked {
        stop: Stop,
        answer: Vec<(String, Crossing)>,
    }

    impl SystemAdapter for StopsAsItIsAsked {
        fn start(&mut self) -> Answer<Clock> {
            Ok(Clock::Virtual)
        }

        fn send(&mut self, _port: &str, _crossing: &Crossing, _now: Instant) -> Answer<()> {
            Ok(())
        }

        fn next_input(&mut self, _until: Option<Instant>) -> Answer<Option<Instant>> {
            Ok(None)
        }

        fn take_inputs_due(&mut self, now: Instant) -> Answer<Vec<(String, Crossing)>> {
            assert!(!self.stop.is_stopped(), "the run went on after its stop");
            if now == 0 {
                return Ok(Vec::new());
            }
            self.stop.stop();
            Ok(std::mem::take(&mut self.answer))
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }
    }

    /// A stop raised from another thread while the adapter waits for an input,
    /// which wakes it. The adapter's "none" is not taken for a system that will
    /// never answer: with no timer running that is an error, and so is the guard
    /// it would move the clock to.
    #[test]
    fn a_stop_raised_from_another_thread_ends_a_wait_for_an_input() {
        for guard in [None, Some(5 * SECOND)] {
            let machines = Machines::default().with(
                "Asker",
                (
                    step(|context, _| context.send("p", message("ping"))),
                    idle(),
                ),
            );
            let stop = Stop::new();
            let (waits, waited) = mpsc::channel();
            let adapter = WaitsForAnInput {
                stop: stop.clone(),
                waits,
            };
            let (sink, given) = keeping();
            let case = prepared(
                mapped("Asker"),
                &machines,
                adapter,
                guard,
                ModuleParameters::default(),
            )
            .with_record_sink(sink);
            let raised = &stop;
            let end = std::thread::scope(|scope| {
                scope.spawn(move || {
                    let until = waited.recv().expect("the run waits for an input");
                    raised.stop();
                    assert_eq!(until, guard, "the adapter is told how long to wait");
                });
                case.run_unless_stopped(raised)
            });
            let run = stopped(end);
            assert_eq!(
                kinds(&run.records),
                ["test-case-started", "component-created", "message-sent"]
            );
            assert_eq!(*given.lock().unwrap(), run.records);
            assert_eq!(run.stopped_at, 0, "the clock did not move");
        }
    }

    /// A stop raised before the adapter has answered what is due at the instant
    /// of a timer. The timer does not time out on that answer, which would end
    /// the test case with `fail`, and an input the answer holds is not used
    /// either.
    #[test]
    fn a_stop_raised_as_the_inputs_due_are_asked_for_times_no_timer_out() {
        let pong = ("sut".to_string(), Crossing::Value(message("pong")));
        for answer in [Vec::new(), vec![pong]] {
            let (configuration, machines) = asks_the_sut();
            let stop = Stop::new();
            let adapter = StopsAsItIsAsked {
                stop: stop.clone(),
                answer,
            };
            let end = prepared(
                configuration,
                &machines,
                adapter,
                None,
                ModuleParameters::default(),
            )
            .run_unless_stopped(&stop);
            let run = stopped(end);
            assert_eq!(
                kinds(&run.records),
                [
                    "test-case-started",
                    "component-created",
                    "message-sent",
                    "timer-started"
                ]
            );
            assert_eq!(run.stopped_at, SECOND, "the instant it was asked for");
        }
    }

    /// A stop raised once the MTC has terminated, before the run looks for it,
    /// changes nothing: the test case ended, with the result `run` gives.
    #[test]
    fn a_stop_raised_after_the_end_leaves_the_verdict() {
        let (configuration, machines) = asks_the_sut();
        let answers = || TraceAdapter::replaying(vec![input(500, "sut", "pong")]);
        let stop = Stop::new();
        let raised = stop.clone();
        let sink: RecordSink = Box::new(move |record: &TestLogRecord| {
            if matches!(record.event, TestLogEvent::ComponentDone { .. }) {
                raised.stop();
            }
        });
        let end = prepared(
            configuration.clone(),
            &machines,
            answers(),
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run_unless_stopped(&stop);
        assert!(stop.is_stopped(), "the MTC's end raised the stop");
        let result = run(configuration, &machines, answers(), None);
        assert_eq!(result.verdict, Verdict::Pass);
        assert_eq!(end, TestCaseEnd::Ended(result));
    }

    /// A stop raised while the MTC starts is seen before the first round: the
    /// start is completed, and the adapter is never asked for an input.
    #[test]
    fn a_stop_raised_in_the_start_is_seen_before_the_first_round() {
        let stop = Stop::new();
        let raised = stop.clone();
        let machines = Machines::default().with(
            "Asker",
            (
                step(move |context, _| {
                    raised.stop();
                    context.send("p", message("ping"));
                }),
                idle(),
            ),
        );
        let adapter = StopsAsItIsAsked {
            stop: stop.clone(),
            answer: Vec::new(),
        };
        let end = prepared(
            mapped("Asker"),
            &machines,
            adapter,
            None,
            ModuleParameters::default(),
        )
        .run_unless_stopped(&stop);
        assert_eq!(
            kinds(&stopped(end).records),
            ["test-case-started", "component-created", "message-sent"]
        );
    }

    /// A run handed a stop that is already raised does nothing: no component is
    /// created, so nothing is sent to the system under test, and nothing is
    /// written.
    #[test]
    fn a_stop_raised_before_the_run_starts_nothing() {
        let machines = Machines::default().with(
            "Asker",
            (
                step(|_, _| panic!("the MTC started after the stop")),
                idle(),
            ),
        );
        let stop = Stop::new();
        stop.stop();
        let end = prepared(
            mapped("Asker"),
            &machines,
            TraceAdapter::default(),
            None,
            ModuleParameters::default(),
        )
        .run_unless_stopped(&stop);
        assert_eq!(
            stopped(end),
            StoppedRun {
                stopped_at: 0,
                log: Vec::new(),
                records: Vec::new(),
            }
        );
    }

    /// A stopped run drops its machines before it returns, with its state let
    /// go, as a run whose test case ended does. What they write then, and the
    /// removal of the echo, which is no step of the test case (P10 did not
    /// come), are in neither log, and the sink is not given them.
    #[test]
    fn a_stopped_run_lets_its_machines_go() {
        let (factory, left) = leaving(false);
        let stop = Stop::new();
        let raised = stop.clone();
        let (mut keeps, given) = keeping();
        let sink: RecordSink = Box::new(move |record: &TestLogRecord| {
            raised.stop();
            keeps(record);
        });
        let end = TestCaseRun::new(
            mtc_and_echo(),
            factory,
            Box::new(TraceAdapter::default()),
            None,
            ModuleParameters::default(),
        )
        .with_record_sink(sink)
        .run_unless_stopped(&stop);
        let run = stopped(end);
        assert_eq!(*left.lock().unwrap(), ids(&["echo", "mtc"]));
        assert_eq!(
            kinds(&run.records),
            [
                "test-case-started",
                "component-created",
                "component-created"
            ]
        );
        assert_eq!(*given.lock().unwrap(), run.records);
        let lines: Vec<LogKind> = run.log.iter().map(|line| line.kind).collect();
        assert_eq!(lines, [LogKind::Start, LogKind::Create]);
    }
}

/// The failures of the test system (docs/SCE_TEST_PROFILE.md §12.4;
/// docs/adr/0247, D6): a call the adapter cannot carry out ends the run with no
/// verdict, whatever the test case had come to, and the adapter is closed last,
/// however the run ended.
mod the_test_system {
    use super::*;

    /// The calls an adapter was asked, by name, in their order.
    type Calls = Arc<Mutex<Vec<&'static str>>>;

    /// The failure this adapter answers the call `call` with.
    fn lost(call: &str) -> TestSystemFailure {
        TestSystemFailure::new(
            AdapterFailure::TestLinkUnavailable,
            format!("the link was gone at {call}"),
        )
        .on("sut")
    }

    /// The system under test that plays a trace, notes each call it is asked,
    /// and fails at those `fails` names, each a call and how many of its name
    /// were asked before it.
    struct Failing {
        plays: TraceAdapter,
        fails: Vec<(&'static str, usize)>,
        /// Raised with each failure, as by a caller who stops the run while the
        /// call is made.
        raises: Option<Stop>,
        calls: Calls,
    }

    impl Failing {
        fn at(fails: &[(&'static str, usize)]) -> (Self, Calls) {
            let calls = Calls::default();
            let adapter = Failing {
                plays: TraceAdapter::replaying(vec![input(500, "sut", "pong")]),
                fails: fails.to_vec(),
                raises: None,
                calls: Arc::clone(&calls),
            };
            (adapter, calls)
        }

        fn called(&self, call: &'static str) -> Answer<()> {
            let mut calls = self.calls.lock().unwrap();
            let before = calls.iter().filter(|other| **other == call).count();
            calls.push(call);
            if !self.fails.contains(&(call, before)) {
                return Ok(());
            }
            if let Some(stop) = &self.raises {
                stop.stop();
            }
            Err(lost(call))
        }
    }

    impl SystemAdapter for Failing {
        fn start(&mut self) -> Answer<Clock> {
            self.called("start")?;
            self.plays.start()
        }

        fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) -> Answer<()> {
            self.called("send")?;
            self.plays.send(system_port, crossing, now)
        }

        fn next_input(&mut self, until: Option<Instant>) -> Answer<Option<Instant>> {
            self.called("next_input")?;
            self.plays.next_input(until)
        }

        fn take_inputs_due(&mut self, now: Instant) -> Answer<Vec<(String, Crossing)>> {
            self.called("take_inputs_due")?;
            self.plays.take_inputs_due(now)
        }

        fn close(self: Box<Self>) -> Answer<()> {
            self.called("close")
        }
    }

    /// The run the test system failed in; the test fails where it ended
    /// otherwise.
    fn failed(end: TestCaseEnd) -> FailedRun {
        match end {
            TestCaseEnd::Failed(run) => run,
            TestCaseEnd::Ended(result) => panic!("the test case ended: {result:?}"),
            TestCaseEnd::Stopped(run) => panic!("the run was stopped: {run:?}"),
        }
    }

    /// The run of an MTC that asks the system under test and passes on its
    /// answer, which comes at 500, against `adapter`.
    fn asking(adapter: Failing) -> TestCaseRun {
        let (configuration, machines) = asks_the_sut();
        prepared(
            configuration,
            &machines,
            adapter,
            None,
            ModuleParameters::default(),
        )
    }

    /// Each call that is asked for something fails: the run ends there, with
    /// the records written so far, which the sink was given, and the instant it
    /// stood at. A call is the last the adapter is asked but for its close.
    #[test]
    fn a_failure_ends_the_run_where_the_adapter_answered() {
        let started: &[&str] = &[
            "test-case-started",
            "component-created",
            "message-sent",
            "timer-started",
        ];
        let none: &[&str] = &[];
        for (fails, asked, records, at) in [
            (("start", 0), 1, none, 0),
            (("take_inputs_due", 0), 3, started, 0),
            (("next_input", 0), 4, started, 0),
            (("take_inputs_due", 1), 5, started, 500),
        ] {
            let (adapter, calls) = Failing::at(&[fails]);
            let (sink, given) = keeping();
            let run = failed(
                asking(adapter)
                    .with_record_sink(sink)
                    .run_unless_stopped(&Stop::new()),
            );
            assert_eq!(run.failure, RunFailure::from(lost(fails.0)), "{fails:?}");
            assert_eq!(run.failed_at, at, "{fails:?}");
            assert_eq!(kinds(&run.records), records, "{fails:?}");
            assert_eq!(*given.lock().unwrap(), run.records, "{fails:?}");
            assert_eq!(run.close_failure, None);
            let calls = calls.lock().unwrap();
            assert_eq!(calls.len(), asked + 1, "{fails:?}: {calls:?}");
            assert_eq!(calls[asked - 1..], [fails.0, "close"], "{calls:?}");
        }
    }

    /// The run of an MTC that sends three messages as it starts, passes and
    /// ends there, against `adapter`.
    fn sending(adapter: Failing) -> TestCaseEnd {
        let machines = Machines::default().with(
            "Asker",
            (
                step(|context, this| {
                    for event in ["first", "second", "third"] {
                        context.send("p", message(event));
                    }
                    context.setverdict(Verdict::Pass, "");
                    this.end();
                }),
                idle(),
            ),
        );
        prepared(
            mapped("Asker"),
            &machines,
            adapter,
            None,
            ModuleParameters::default(),
        )
        .run_unless_stopped(&Stop::new())
    }

    /// A send that fails is kept until the next boundary of a round: the
    /// macrostep under way is completed, each message it sends has its record,
    /// and the adapter is handed none after the one it failed to take. Its
    /// failure then outranks the verdict the test case came to: it did not have
    /// the exchange the verdict is about. So no `test-case-ended` is written.
    #[test]
    fn a_message_whose_send_failed_ends_the_run_at_the_next_boundary() {
        for (nth, handed) in [(0, 1), (1, 2), (2, 3)] {
            let (adapter, calls) = Failing::at(&[("send", nth)]);
            let run = failed(sending(adapter));
            assert_eq!(run.failure, RunFailure::from(lost("send")));
            assert_eq!(
                kinds(&run.records),
                [
                    "test-case-started",
                    "component-created",
                    "message-sent",
                    "message-sent",
                    "message-sent",
                    "verdict-set",
                    "component-done",
                ]
            );
            let expected: Vec<&str> = std::iter::once("start")
                .chain(std::iter::repeat_n("send", handed))
                .chain(["close"])
                .collect();
            assert_eq!(*calls.lock().unwrap(), expected);
        }
    }

    /// The adapter is closed once and last, however the run ended: where the
    /// test case ended, and where a stop was raised before it started, which
    /// asks the adapter nothing else.
    #[test]
    fn the_adapter_is_closed_last_however_the_run_ended() {
        let (adapter, calls) = Failing::at(&[]);
        let end = asking(adapter).run_unless_stopped(&Stop::new());
        assert_eq!(
            end.result().map(|result| result.verdict),
            Some(Verdict::Pass)
        );
        assert_eq!(
            *calls.lock().unwrap(),
            [
                "start",
                "send",
                "take_inputs_due",
                "next_input",
                "take_inputs_due",
                "close"
            ]
        );
        let (adapter, calls) = Failing::at(&[]);
        let stop = Stop::new();
        stop.stop();
        let end = asking(adapter).run_unless_stopped(&stop);
        assert!(matches!(end, TestCaseEnd::Stopped(_)), "{end:?}");
        assert_eq!(*calls.lock().unwrap(), ["close"]);
    }

    /// A failure of the close outranks the verdict the test case came to, which
    /// its last record alone still says; and it outranks a stop.
    #[test]
    fn a_failure_of_the_close_outranks_a_verdict_and_a_stop() {
        let (adapter, _) = Failing::at(&[("close", 0)]);
        let run = failed(asking(adapter).run_unless_stopped(&Stop::new()));
        assert_eq!(run.failure, RunFailure::from(lost("close")));
        assert_eq!(run.failed_at, 500);
        assert_eq!(
            run.records.last().map(|record| &record.event),
            Some(&TestLogEvent::TestCaseEnded {
                verdict: Verdict::Pass
            })
        );
        assert_eq!(run.close_failure, None);

        let (adapter, _) = Failing::at(&[("close", 0)]);
        let stop = Stop::new();
        stop.stop();
        let run = failed(asking(adapter).run_unless_stopped(&stop));
        assert_eq!(run.failure, RunFailure::from(lost("close")));
        assert!(run.records.is_empty(), "{:?}", run.records);
    }

    /// Where the run had failed already, the first failure stands, and what the
    /// close answered stands beside it.
    #[test]
    fn a_close_that_fails_after_a_failure_leaves_the_first() {
        let (adapter, _) = Failing::at(&[("send", 0), ("close", 0)]);
        let failure = asking(adapter).run().expect_err("the send fails");
        assert_eq!(failure.failure, RunFailure::from(lost("send")));
        assert_eq!(failure.close_failure, Some(RunFailure::from(lost("close"))));
        assert_eq!(
            failure.to_string(),
            "test-link-unavailable: system port 'sut': the link was gone at send"
        );
    }

    /// The run asks for the stop before it looks at an answer, a failure among
    /// them: an adapter that a stop woke may answer anything. The failure of a
    /// send came before the stop, and stands.
    #[test]
    fn a_stop_stands_before_the_failure_that_was_answered_with_it() {
        for call in ["start", "next_input", "take_inputs_due"] {
            let stop = Stop::new();
            let (mut adapter, _) = Failing::at(&[(call, 0)]);
            adapter.raises = Some(stop.clone());
            let end = asking(adapter).run_unless_stopped(&stop);
            assert!(matches!(end, TestCaseEnd::Stopped(_)), "{call}: {end:?}");
        }
        let stop = Stop::new();
        let (mut adapter, _) = Failing::at(&[("send", 0)]);
        adapter.raises = Some(stop.clone());
        let run = failed(asking(adapter).run_unless_stopped(&stop));
        assert_eq!(run.failure, RunFailure::from(lost("send")));
    }

    /// The system under test on a clock of its own: it notes the `until` of
    /// each wait and answers with the next of `answers`, and hands over an input
    /// for each instant it answered.
    struct Answering {
        answers: Vec<Option<Instant>>,
        arrived: Vec<(String, Crossing)>,
        untils: Arc<Mutex<Vec<Option<Instant>>>>,
    }

    impl SystemAdapter for Answering {
        fn start(&mut self) -> Answer<Clock> {
            Ok(Clock::Real { utc_us: 0 })
        }

        fn send(&mut self, _port: &str, _crossing: &Crossing, _now: Instant) -> Answer<()> {
            Ok(())
        }

        fn next_input(&mut self, until: Option<Instant>) -> Answer<Option<Instant>> {
            self.untils.lock().unwrap().push(until);
            let at = self.answers.remove(0);
            if at.is_some() {
                self.arrived
                    .push(("sut".to_string(), Crossing::Value(message("pong"))));
            }
            Ok(at)
        }

        fn take_inputs_due(&mut self, _now: Instant) -> Answer<Vec<(String, Crossing)>> {
            Ok(std::mem::take(&mut self.arrived))
        }

        fn close(self: Box<Self>) -> Answer<()> {
            Ok(())
        }
    }

    /// The adapter is told the instant of the next timer expiry or of the
    /// guard, whichever is first, and none where neither runs. Where it answers
    /// that nothing arrived, that instant has come: the timer times out. An
    /// input it read late, whose instant has passed, is taken at `NOW`, which
    /// does not go back.
    #[test]
    fn a_wait_is_told_until_when_and_a_late_input_is_taken_at_now() {
        let machines = Machines::default().with(
            "Asker",
            (
                step(|context, _| {
                    context.start_timer("long", 700);
                    context.start_timer("short", 10);
                }),
                step(|context, this| {
                    if context.timed_out("short") {
                        context.timeout("short");
                    } else if context.snapshot_present("p") {
                        context.receive_any("p");
                        context.setverdict(Verdict::Pass, "");
                    } else if context.timed_out("long") {
                        context.timeout("long");
                        this.end();
                    }
                }),
            ),
        );
        let configuration = Configuration {
            timers_of_type: BTreeMap::from([("Asker".to_string(), ids(&["long", "short"]))]),
            ..mapped("Asker")
        };
        for (guard, last) in [(None, 700), (Some(400), 400)] {
            let untils = Arc::new(Mutex::new(Vec::new()));
            let adapter = Answering {
                answers: vec![None, Some(8), None],
                arrived: Vec::new(),
                untils: Arc::clone(&untils),
            };
            let result = run(configuration.clone(), &machines, adapter, guard);
            assert_eq!(*untils.lock().unwrap(), [Some(10), Some(last), Some(last)]);
            assert_eq!(result.ended_at, last);
            let detected: Vec<Instant> = result
                .records
                .iter()
                .filter(|record| record.event.kind() == "message-detected")
                .map(|record| record.at)
                .collect();
            assert_eq!(detected, [10], "it arrived at 8 and is taken at NOW");
        }
        let untils = Arc::new(Mutex::new(Vec::new()));
        let adapter = Answering {
            answers: vec![None],
            arrived: Vec::new(),
            untils: Arc::clone(&untils),
        };
        let waiting = Machines::default().with("Waiter", (idle(), idle()));
        let result = run(mapped("Waiter"), &waiting, adapter, None);
        assert_eq!(*untils.lock().unwrap(), [None]);
        assert_eq!(result.verdict, Verdict::Error, "nothing will come any more");
    }

    /// A machine that ends as it starts, and sends through the context it keeps
    /// as it is dropped.
    struct SendsAsItGoes(Option<ComponentContext>);

    impl ComponentMachine for SendsAsItGoes {
        fn start(&mut self, context: ComponentContext) {
            self.0 = Some(context);
        }

        fn deliver_snapshot(&mut self) {}

        fn terminated(&self) -> bool {
            true
        }
    }

    impl Drop for SendsAsItGoes {
        fn drop(&mut self) {
            if let Some(context) = &self.0 {
                context.send("p", message("late"));
            }
        }
    }

    /// Once the run is over the adapter is closed and nothing else: what a
    /// machine sends as it is dropped does not reach it.
    #[test]
    fn a_message_sent_once_the_run_is_over_reaches_no_adapter() {
        let factory: MachineFactory = Arc::new(|_: &str| -> Option<Box<dyn ComponentMachine>> {
            Some(Box::new(SendsAsItGoes(None)))
        });
        let (adapter, calls) = Failing::at(&[]);
        TestCaseRun::new(
            mapped("Leaver"),
            factory,
            Box::new(adapter),
            None,
            ModuleParameters::default(),
        )
        .run()
        .expect("no call of the adapter fails");
        assert_eq!(*calls.lock().unwrap(), ["start", "close"]);
    }
}

/// An MTC that restarts a zero-duration timer `restarts` times and then passes:
/// it takes one round to start and one for each restart, all at the instant 0.
fn restarts_at_once(restarts: usize) -> (Configuration, Machines) {
    let configuration = Configuration {
        timers_of_type: by_type(&[("Tester", "reply")]),
        ..lone("Tester")
    };
    let left = Arc::new(Mutex::new(restarts));
    let machines = Machines::default().with(
        "Tester",
        (
            step(|context, _| context.start_timer("reply", 0)),
            step(move |context, this| {
                if !context.timed_out("reply") {
                    return;
                }
                context.timeout("reply");
                let mut left = left.lock().unwrap();
                if *left == 0 {
                    context.setverdict(Verdict::Pass, "");
                    this.end();
                } else {
                    *left -= 1;
                    context.start_timer("reply", 0);
                }
            }),
        ),
    );
    (configuration, machines)
}

fn run_with_max_rounds(
    (configuration, machines): (Configuration, Machines),
    max_rounds: u32,
) -> TestCaseResult {
    prepared(
        configuration,
        &machines,
        TraceAdapter::default(),
        None,
        ModuleParameters::default(),
    )
    .with_max_rounds(Some(max_rounds))
    .run()
    .expect("no call of the adapter fails")
}

// docs/adr/0242, D7: the instant takes the rounds the test case allows, and
// the round past them is a dynamic error at that NOW, with nothing of it
// delivered.
#[test]
fn an_instant_takes_at_most_the_rounds_the_test_case_allows() {
    let within = run_with_max_rounds(restarts_at_once(2), 3);
    assert_eq!(within.verdict, Verdict::Pass, "{:?}", within.log);

    let past = run_with_max_rounds(restarts_at_once(3), 3);
    assert_eq!(past.verdict, Verdict::Error, "{:?}", past.log);
    assert_eq!(past.ended_at, 0);
    assert!(logged(&past, MTC_NAME, LogKind::Error), "{:?}", past.log);
}

// The count is of one instant: a test case that takes a round or two at each
// of many instants is not past a bound of two.
#[test]
fn the_rounds_of_one_instant_are_not_those_of_another() {
    let (configuration, machines) = asks_the_sut();
    let result = prepared(
        configuration,
        &machines,
        TraceAdapter::replaying(vec![input(500_000, "sut", "pong")]),
        None,
        ModuleParameters::default(),
    )
    .with_max_rounds(Some(2))
    .run()
    .expect("no call of the adapter fails");
    assert_eq!(result.verdict, Verdict::Pass, "{:?}", result.log);
}

/// An MTC whose echo's port holds one message and which sends it `sends` at
/// once, and then sets a verdict and sends again, which nothing after a
/// dynamic error may do.
fn sends_to_a_full_queue(sends: usize) -> (Configuration, Machines) {
    let configuration = Configuration {
        capacities_of_type: BTreeMap::from([(
            "Echo".to_string(),
            BTreeMap::from([("q".to_string(), 1)]),
        )]),
        ..mtc_and_echo()
    };
    let machines = Machines::default()
        .with(
            "Tester",
            (
                step(move |context, this| {
                    context.create("echo");
                    for _ in 0..sends {
                        context.send("p", message("ping"));
                    }
                    context.setverdict(Verdict::Pass, "");
                    this.end();
                }),
                idle(),
            ),
        )
        .with("Echo", (idle(), idle()));
    (configuration, machines)
}

// docs/adr/0242, D8: a message appended to a full queue is a dynamic error of
// the sender; the test log holds its `message-sent`, the error verdict and the
// end of the test case, and nothing the component did after.
#[test]
fn a_send_past_the_capacity_of_a_queue_ends_the_test_case() {
    let (configuration, machines) = sends_to_a_full_queue(1);
    let within = run(configuration, &machines, TraceAdapter::default(), None);
    assert_eq!(within.verdict, Verdict::Pass, "{:?}", within.log);

    let (configuration, machines) = sends_to_a_full_queue(3);
    let past = run(configuration, &machines, TraceAdapter::default(), None);
    assert_eq!(past.verdict, Verdict::Error, "{:?}", past.log);
    let kinds: Vec<String> = past
        .records
        .iter()
        .map(|record| match &record.event {
            TestLogEvent::MessageSent { .. } => "sent".to_string(),
            TestLogEvent::VerdictSet { verdict, .. } => format!("verdict {verdict:?}"),
            TestLogEvent::TestCaseEnded { .. } => "ended".to_string(),
            _ => "other".to_string(),
        })
        .collect();
    assert_eq!(
        kinds
            .iter()
            .skip_while(|kind| *kind != "sent")
            .collect::<Vec<_>>(),
        ["sent", "sent", "verdict Error", "ended"],
        "{kinds:?}"
    );
}

// docs/adr/0242, D9: nothing a component does after the error it raised
// happens, the creation of a PTC among it.
#[test]
fn a_component_creates_no_ptc_after_the_error_it_raised() {
    let started = Arc::new(AtomicBool::new(false));
    let started_by_echo = Arc::clone(&started);
    let machines = Machines::default()
        .with(
            "Tester",
            (
                step(|context, this| {
                    context.dynamic_error("error.execution (test): raised");
                    context.create("echo");
                    this.end();
                }),
                idle(),
            ),
        )
        .with(
            "Echo",
            (
                step(move |_, _| started_by_echo.store(true, Ordering::SeqCst)),
                idle(),
            ),
        );
    let result = run(mtc_and_echo(), &machines, TraceAdapter::default(), None);
    assert_eq!(result.verdict, Verdict::Error, "{:?}", result.log);
    assert!(!started.load(Ordering::SeqCst), "{:?}", result.records);
}

// The same of what the system adapter delivers, which the log does not record
// as detected: it was never queued.
#[test]
fn an_input_past_the_capacity_of_a_queue_ends_the_test_case() {
    let configuration = Configuration {
        capacities_of_type: BTreeMap::from([(
            "Tester".to_string(),
            BTreeMap::from([("p".to_string(), 1)]),
        )]),
        ..mapped("Tester")
    };
    let machines = Machines::default().with("Tester", (idle(), idle()));
    let result = run(
        configuration,
        &machines,
        TraceAdapter::replaying(vec![
            input(5, "sut", "first"),
            input(5, "sut", "second"),
            input(5, "sut", "third"),
        ]),
        None,
    );
    assert_eq!(result.verdict, Verdict::Error, "{:?}", result.log);
    assert_eq!(result.ended_at, 5);
    let detected = result
        .records
        .iter()
        .filter(|record| matches!(record.event, TestLogEvent::MessageDetected { .. }))
        .count();
    assert_eq!(detected, 1, "{:?}", result.records);
}

/// A component whose machine says a macrostep of it was cut.
struct Cut;

impl ComponentMachine for Cut {
    fn start(&mut self, context: ComponentContext) {
        context.setverdict(Verdict::Pass, "");
    }

    fn deliver_snapshot(&mut self) {}

    fn terminated(&self) -> bool {
        false
    }

    fn macrostep_cut(&self) -> bool {
        true
    }
}

// docs/adr/0242, D6: a macrostep that was cut is a dynamic error, recorded as
// every dynamic error is.
#[test]
fn a_cut_macrostep_ends_the_test_case_with_error() {
    let factory: MachineFactory = Arc::new(|_| Some(Box::new(Cut)));
    let result = TestCaseRun::new(
        mtc_and_echo(),
        factory,
        Box::new(TraceAdapter::default()),
        None,
        ModuleParameters::default(),
    )
    .run()
    .expect("no call of the adapter fails");
    assert_eq!(result.verdict, Verdict::Error, "{:?}", result.log);
    let last: Vec<&TestLogEvent> = result
        .records
        .iter()
        .rev()
        .take(2)
        .map(|record| &record.event)
        .collect();
    assert!(
        matches!(
            last.as_slice(),
            [
                TestLogEvent::TestCaseEnded { .. },
                TestLogEvent::VerdictSet {
                    verdict: Verdict::Error,
                    ..
                }
            ]
        ),
        "{:?}",
        result.records
    );
}
