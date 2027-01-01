// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The run of one test case of the test profile (docs/SCE_TEST_PROFILE.md §2 to
//! §5, §12): its entities, its ports and timers, the round scheduler on the
//! logical clock, and the test case verdict.
//!
//! A component's machine is generated from its `test-component` and reaches
//! this run only through its [`ComponentContext`] (§12.3): the snapshot its
//! branches' guards read, the statement each taken branch runs first, the
//! statements of the profile, and the doors of a send and of a PTC. The run
//! knows nothing of the engine or of the record types, so it is written once
//! for every suite and tested on its own.
//!
//! # Ownership
//!
//! The state of a run is shared between the run and a handle per component,
//! as the C++ runtime's context holds a reference to its run: the machine
//! keeps its [`ComponentContext`] from `start` on, and so may the host
//! processors it registers on its engine for the doors of a send and of a PTC,
//! which the engine holds as `Send + 'static` closures. The state is therefore
//! an `Arc<Mutex<_>>`, although a run is driven on one thread.
//!
//! The run never holds the lock across a call into a machine: it takes the
//! machine out of its entity, lets the lock go, calls it, and puts it back. So
//! every call the machine makes into its context finds the lock free. A call
//! that finds it held is a call made while the run, or the same component, is
//! already inside the state, which on one thread can only be a re-entrant call
//! (a snapshot reader that calls its context, say), and it panics, naming the
//! component, rather than deadlocking.
//!
//! # What a caller may add
//!
//! A sink is handed the test log as the run writes it
//! ([`TestCaseRun::with_record_sink`]), and a stop ends a run from outside
//! before its test case ends ([`TestCaseRun::run_unless_stopped`]). Neither is
//! part of the semantics: a run with a sink writes the log it writes without
//! one, and a run that is not stopped is the run [`TestCaseRun::run`] makes.
//!
//! A sink is one [`RunObserver`], the module's own word for whoever is told of a
//! run as it goes: beside the records, of the clock that started and of what
//! crossed the system adapter. The program a test manager starts is another.
//!
//! # The three ends of a run
//!
//! The test case ends, with its verdict; or the stop ends the run; or the test
//! system fails, which the [`SystemAdapter`] says in answer to one of its calls
//! (docs/adr/0247, D6). A run looks in one order for what ended it, so that one
//! that could have had two ends has the first ([`TestCaseEnd`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use super::clock::Clock;
use super::crossing::{Codecs, Crossing};
use super::failure::{FailureClass, RunFailure};
use super::module_parameters::ModuleParameters;
use super::port::{
    Duration, Instant, Message, Port, Queued, UnreadableOctets, DEFAULT_PORT_CAPACITY,
};
use super::stop::Stop;
use super::system_adapter::SystemAdapter;
use super::test_log::{MessageContent, TestLogEvent, TestLogRecord};
use super::timer::{Timer, TimerStatus};
use super::verdict::{worse, Verdict};
use crate::helpers::session_id::Incarnation;
use crate::saved_state::StateRefusal;

/// The name of the MTC in a configuration; no PTC takes it (§11.6).
pub const MTC_NAME: &str = "mtc";

/// The incarnation of the session of every component of a run (docs/adr/0150,
/// D6), which a generated component is built under with its name as the id.
///
/// One value, and not one drawn for each. An incarnation keeps the identity of
/// an invocation unique over time where a host keeps it, and a component has no
/// such host: its sends leave through its ports, its invocations create the
/// PTCs of its run, and its state is not saved. So a run is the same run each
/// time it is made, as its logical clock has it, and a component starts on a
/// target with no source of randomness the runtime reads
/// (`wasm32-unknown-unknown`), which this module is compiled for too.
pub const COMPONENT_INCARNATION: Incarnation = [0; 16];

/// Microseconds in a second, the unit of a duration's expression
/// (docs/SCE_TEST_PROFILE.md §4.7), as the clock counts them (§3.3).
const MICROSECONDS_PER_SECOND: Duration = 1_000_000;

/// A component port named in a configuration: the component's name (`mtc` or a
/// PTC's id) and the port's id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Endpoint {
    /// The component's name.
    pub component: String,
    /// The port's id.
    pub port: String,
}

impl Endpoint {
    /// The port `port` of the component `component`.
    pub fn new(component: impl Into<String>, port: impl Into<String>) -> Self {
        Endpoint {
            component: component.into(),
            port: port.into(),
        }
    }

    fn is(&self, component: &str, port: &str) -> bool {
        self.component == component && self.port == port
    }
}

/// A `test-configuration` as the run reads it (§11.6).
///
/// Generated from the configuration document. Each port takes part in one
/// connection or one mapping (§2.2), which the build has checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Configuration {
    /// The MTC's component type.
    pub mtc_type: String,
    /// Each PTC's name and its component type.
    pub ptc_types: BTreeMap<String, String>,
    /// The port ids each component type declares.
    pub ports_of_type: BTreeMap<String, Vec<String>>,
    /// The timer ids each component type declares.
    pub timers_of_type: BTreeMap<String, Vec<String>>,
    /// The queue capacity of each port of a component type that states one;
    /// every other port holds [`DEFAULT_PORT_CAPACITY`] (docs/adr/0242, D8).
    pub capacities_of_type: BTreeMap<String, BTreeMap<String, u32>>,
    /// The `<sce:connect>` pairs (-4 §9.10).
    pub connections: Vec<(Endpoint, Endpoint)>,
    /// The `<sce:map>` entries: a component port and its system port (-4 §9.32).
    pub mappings: Vec<(Endpoint, String)>,
}

/// What a line of the run's log records (§12.5): the run as a reader follows
/// it, with the removals of PTCs and the cause of an `error` in the runtime's
/// words. The test log, which two runtimes compare, is
/// [`TestCaseResult::records`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogKind {
    /// The MTC was created and started.
    Start,
    /// A PTC was created and started.
    Create,
    /// A component sent on a port.
    Send,
    /// Octets of the system under test came to a port, and no codec read them:
    /// the one place that says why (docs/adr/0102, amendment of 2026-12-26).
    Unreadable,
    /// A receive branch removed the head of a port.
    Receive,
    /// A timeout branch took a timer.
    Timeout,
    /// A PTC terminated (P10).
    Done,
    /// A PTC was removed.
    Kill,
    /// A component set its local verdict.
    Verdict,
    /// A `<log>`.
    Log,
    /// A dynamic error ended the run (P13).
    Error,
}

/// One line of the run's log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogRecord {
    /// `NOW` when it was recorded.
    pub at: Instant,
    /// The component it is of.
    pub component: String,
    /// What it records.
    pub kind: LogKind,
    /// The port and event, the port and why its octets could not be read, the
    /// timer, the verdict and reason, the text or the error, by kind; empty for
    /// a kind that has none.
    pub detail: String,
}

/// What of its documents a test case could not be carried out by, which gives it
/// the verdict `error` (P13).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCause {
    /// A dynamic error, the codec failure of a value among them.
    DynamicError,
    /// The guard of the test case was reached (§4.11).
    Guard,
    /// No branch can fire and nothing is left to wait for.
    NeverEnds,
}

impl ErrorCause {
    /// The name a program reads the cause by.
    pub fn name(self) -> &'static str {
        match self {
            ErrorCause::DynamicError => "dynamic-error",
            ErrorCause::Guard => "guard",
            ErrorCause::NeverEnds => "never-ends",
        }
    }
}

/// The error of a test case: the one its run ended by, which is the first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCaseError {
    /// Its cause.
    pub cause: ErrorCause,
    /// The component it is of; the MTC, where it is of the whole test case.
    pub component: String,
    /// Words for a person.
    pub detail: String,
}

/// The words, after the component whose dynamic error it is; the other two
/// causes are of the whole test case.
impl fmt::Display for TestCaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cause {
            ErrorCause::DynamicError => write!(f, "{}: {}", self.component, self.detail),
            ErrorCause::Guard | ErrorCause::NeverEnds => f.write_str(&self.detail),
        }
    }
}

/// The outcome of one test case: its verdict, the instant it ended at, the
/// lines of its log, and its test log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestCaseResult {
    /// The test case verdict (P14).
    pub verdict: Verdict,
    /// Why the verdict is [`Verdict::Error`]; none of any other.
    pub error: Option<TestCaseError>,
    /// `NOW` when the run ended.
    pub ended_at: Instant,
    /// The lines of the run's log, for a reader.
    pub log: Vec<LogRecord>,
    /// The test log (docs/adr/0091, C3): the records of TCI's test logging
    /// interface, in the order the run produced them, which
    /// [`TestCaseResult::canonical_log`] writes.
    pub records: Vec<TestLogRecord>,
}

/// How a run came to its end ([`TestCaseRun::run_unless_stopped`]).
///
/// The first cause stands. At the boundary of a round the run asks first
/// whether the test system failed, since a test case that ended with a message
/// its adapter could not send did not have the exchange its verdict is about;
/// then whether the test case ended; then for the stop. When the adapter has
/// answered, the run asks for the stop before it looks at the answer, a failure
/// among them. The adapter is closed last, and a failure of its close outranks a
/// verdict and a stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TestCaseEnd {
    /// The test case ended, with its verdict and its logs.
    Ended(TestCaseResult),
    /// The stop ended the run before the test case ended, so it has no verdict.
    Stopped(StoppedRun),
    /// The test system failed, so the run has no verdict, whatever the test
    /// case had come to.
    Failed(FailedRun),
}

impl TestCaseEnd {
    /// The result of the test case, where it ended; none of a run that was
    /// stopped or failed.
    pub fn result(&self) -> Option<&TestCaseResult> {
        match self {
            TestCaseEnd::Ended(result) => Some(result),
            TestCaseEnd::Stopped(_) | TestCaseEnd::Failed(_) => None,
        }
    }

    /// The lines of the run's log, however it ended.
    pub fn log(&self) -> &[LogRecord] {
        match self {
            TestCaseEnd::Ended(result) => &result.log,
            TestCaseEnd::Stopped(run) => &run.log,
            TestCaseEnd::Failed(run) => &run.log,
        }
    }

    /// This end, where the adapter was then closed and failed to.
    fn failed_to_close(self, failure: RunFailure) -> Self {
        TestCaseEnd::Failed(match self {
            TestCaseEnd::Ended(result) => FailedRun {
                failed_at: result.ended_at,
                log: result.log,
                records: result.records,
                failure,
                close_failure: None,
            },
            TestCaseEnd::Stopped(run) => FailedRun {
                failed_at: run.stopped_at,
                log: run.log,
                records: run.records,
                failure,
                close_failure: None,
            },
            TestCaseEnd::Failed(run) => FailedRun {
                close_failure: Some(failure),
                ..run
            },
        })
    }
}

/// What a stopped run had written, and where its clock stood.
///
/// It holds no verdict, because a test case that did not end has none: the
/// local verdicts its components set so far are in the records and say nothing
/// of what the rest of the test case would have set. For the same reason it has
/// no [`TestCaseResult::canonical_log`], whose text states a verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedRun {
    /// `NOW` where the run was stopped: the instant of its last round, on the
    /// logical clock; 0 where the test case never started, of which there is no
    /// record.
    pub stopped_at: Instant,
    /// The lines of the run's log up to the stop, for a reader. The removal of
    /// the components by the stop is no step of the test case and writes none.
    pub log: Vec<LogRecord>,
    /// The records of the test log up to the stop, in the order the run
    /// produced them. The last is not [`TestLogEvent::TestCaseEnded`], since
    /// the test case did not end; there is none at all where the stop was
    /// raised before the test case started.
    pub records: Vec<TestLogRecord>,
}

impl StoppedRun {
    /// A run that was stopped before its test case started.
    pub(super) fn not_started() -> Self {
        StoppedRun {
            stopped_at: 0,
            log: Vec::new(),
            records: Vec::new(),
        }
    }
}

/// What a run the test system failed in had written, where its clock stood, and
/// the failure.
///
/// It holds no verdict: a failure of the test system says nothing of the test
/// case nor of the system under test. It has no
/// [`TestCaseResult::canonical_log`] either, whose text states one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedRun {
    /// `NOW` where the run stood; 0 where the test case never started, of which
    /// there is no record.
    pub failed_at: Instant,
    /// The lines of the run's log until then, for a reader.
    pub log: Vec<LogRecord>,
    /// The records of the test log until then, in the order the run produced
    /// them. The last is [`TestLogEvent::TestCaseEnded`] only where the adapter
    /// failed to close, and says the verdict the test case had come to, which
    /// may have been drawn from what the close lost and counts for nothing.
    pub records: Vec<TestLogRecord>,
    /// What failed first.
    pub failure: RunFailure,
    /// What failed as the adapter was closed, where that did as well.
    pub close_failure: Option<RunFailure>,
}

impl FailedRun {
    /// A run that failed before its test case started.
    pub(super) fn not_started(failure: RunFailure) -> Self {
        FailedRun {
            failed_at: 0,
            log: Vec::new(),
            records: Vec::new(),
            failure,
            close_failure: None,
        }
    }
}

impl fmt::Display for FailedRun {
    /// The failure alone, which is why there is no verdict.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.failure.fmt(f)
    }
}

impl std::error::Error for FailedRun {}

/// What is handed each record of a run's test log as the run writes it
/// ([`TestCaseRun::with_record_sink`]).
///
/// `Send` because the run's state, which holds it, is shared with the
/// components' host processors (see the module's documentation), as the
/// [`SystemAdapter`] is. It is called on the thread that drives the run and on
/// no other, so it need not be `Sync`.
pub type RecordSink = Box<dyn FnMut(&TestLogRecord) + Send>;

/// Whoever is told of a run as it goes: what it writes and what crosses its
/// system adapter, in the order the run makes them.
///
/// Every call is made on the thread that drives the run, while the run's state
/// is held, and none inside a call of the [`SystemAdapter`]. A failure one
/// answers is a failure of the test system: it is kept until the next boundary
/// of a round, as that of a send is, and the first of the two stands. The
/// adapter is asked and handed everything until then.
pub(super) trait RunObserver: Send {
    /// The adapter has started the clock of the run, `clock`: the first call of
    /// a run whose test case starts, and none of one whose does not.
    fn started(&mut self, clock: Clock);

    /// The run wrote `record` into its test log.
    fn recorded(&mut self, record: &TestLogRecord) -> Result<(), RunFailure>;

    /// `crossing` came in on `system_port`, as the run takes it at `at`: each
    /// input the adapter handed over in one answer, before the record of any.
    fn taken(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure>;

    /// The adapter took `crossing`, sent to `system_port` at `at`: directly after
    /// the record that it was sent.
    fn sent(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure>;

    /// The adapter did not take `crossing`: the send of it failed, or one before
    /// it had. In the place of [`RunObserver::sent`].
    fn unsent(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure>;

    /// The run is ending because of the stop: the failure of the test system it
    /// was raised for, or none where whoever raised it asked for the end.
    fn stopped(&mut self) -> Option<RunFailure>;
}

/// The sink of [`TestCaseRun::with_record_sink`], which is told of the records
/// alone.
struct Records(RecordSink);

impl RunObserver for Records {
    fn started(&mut self, _clock: Clock) {}

    fn recorded(&mut self, record: &TestLogRecord) -> Result<(), RunFailure> {
        (self.0)(record);
        Ok(())
    }

    fn taken(&mut self, _: Instant, _: &str, _: &Crossing) -> Result<(), RunFailure> {
        Ok(())
    }

    fn sent(&mut self, _: Instant, _: &str, _: &Crossing) -> Result<(), RunFailure> {
        Ok(())
    }

    fn unsent(&mut self, _: Instant, _: &str, _: &Crossing) -> Result<(), RunFailure> {
        Ok(())
    }

    fn stopped(&mut self) -> Option<RunFailure> {
        None
    }
}

/// A component's machine, as the run drives it (§12.3).
///
/// Generated from a `test-component`: the backend's statechart machine, with
/// each branch a transition on the round's snapshot event.
pub trait ComponentMachine: Send {
    /// Enter the initial configuration and complete the first macrostep. The
    /// machine keeps `context`, and every call it makes, now and on each later
    /// delivery, goes to it.
    fn start(&mut self, context: ComponentContext);

    /// Deliver the round's snapshot event: the machine takes the first branch
    /// whose guard holds on the snapshot (P3) and completes its macrostep (P4),
    /// or takes none.
    fn deliver_snapshot(&mut self);

    /// The machine has entered a top-level `<final>` (P10).
    fn terminated(&self) -> bool;

    /// A macrostep of the machine was stopped before it ended, which ends the
    /// test case with `error` (docs/adr/0242, D6): the ceiling is the length the
    /// document is proven to take, so no accepted document meets it. A
    /// component that runs no macrostep of its own answers no.
    fn macrostep_cut(&self) -> bool {
        false
    }
}

/// Builds the machine of a component type, or none for a type it does not make,
/// which ends the run with `error` where a component of that type is created.
pub type MachineFactory = Arc<dyn Fn(&str) -> Option<Box<dyn ComponentMachine>> + Send + Sync>;

/// What one component holds in the run.
#[derive(Default)]
struct ComponentState {
    ports: BTreeMap<String, Port>,
    timers: BTreeMap<String, Timer>,
    done_snapshot: BTreeSet<String>,
    verdict: Verdict,
    branch_taken: bool,
}

struct Entity {
    /// Which creation this is: a PTC removed and created again in one round is
    /// a new component, which took no snapshot in it.
    serial: u64,
    state: ComponentState,
    /// The machine, or none while the run has it out to call it.
    machine: Option<Box<dyn ComponentMachine>>,
    terminated: bool,
}

/// The machines a step of the run took out of the state, dropped by the caller
/// once the lock is let go: dropping a machine is a call into it too.
type Released = Vec<Box<dyn ComponentMachine>>;

/// The state of one run, shared by the run and every component's context.
struct RunState {
    configuration: Configuration,
    factory: MachineFactory,
    /// The adapter, until the run is over and takes it to close it.
    adapter: Option<Box<dyn SystemAdapter>>,
    codecs: Codecs,
    guard: Option<Duration>,
    /// The most rounds one instant takes, if the test case states a bound
    /// (docs/adr/0242, D7).
    max_rounds: Option<u32>,
    /// The rounds begun at `rounds_at`, counted where there is a bound.
    rounds: u32,
    rounds_at: Instant,
    module_parameters: ModuleParameters,

    now: Instant,
    created: u64,
    entities: BTreeMap<String, Entity>,
    order: Vec<String>,
    done: BTreeSet<String>,
    removed_verdict: Verdict,
    mtc_terminated: bool,
    /// The failure of the test system the run ends by at the next boundary of a
    /// round: the first, of the adapter or of who is told of the run.
    failure: Option<RunFailure>,
    /// A send failed, so the adapter is handed nothing more.
    unhanded: bool,
    result: TestCaseResult,
    observer: Option<Box<dyn RunObserver>>,
    /// Whether the result holds the lines and the records of the run too. It
    /// does not where they are told as the run goes to someone who has them
    /// then, so that no one holds the whole of a run (docs/adr/0247, D8).
    keeps: bool,
}

type SharedRun = Arc<Mutex<RunState>>;

/// The state, for `component`; a call that finds it held is re-entrant.
fn lock<'r>(run: &'r Mutex<RunState>, component: &str) -> MutexGuard<'r, RunState> {
    match run.try_lock() {
        Ok(state) => state,
        Err(TryLockError::WouldBlock) => {
            panic!("re-entrant access to the test run from {component}")
        }
        Err(TryLockError::Poisoned(_)) => panic!(
            "the test run was left mid-step by an earlier panic, so {component} cannot go on"
        ),
    }
}

impl RunState {
    // ── The round (§3.2, §12.4) ──────────────────────────────────────

    /// Counts the round about to begin at `NOW`. False where it is one past
    /// the most the test case allows an instant, which ends the run with
    /// `error` before anything of the round is delivered (docs/adr/0242, D7).
    fn count_round(&mut self) -> bool {
        let Some(max) = self.max_rounds else {
            return true;
        };
        if self.rounds_at != self.now {
            self.rounds_at = self.now;
            self.rounds = 0;
        }
        if self.rounds == max {
            self.fail(
                MTC_NAME,
                format!("the instant took more than the {max} rounds the test case allows one"),
            );
            return false;
        }
        self.rounds += 1;
        true
    }

    /// Step 2, the update: inputs and timer expiries due at `NOW`. Then step 3,
    /// the snapshot: every waiting component at once. Returns the components
    /// that took it, in creation order, each with its serial, or none where
    /// `stop` was raised by the time the adapter answered, or the adapter
    /// failed.
    fn update_and_snapshot(&mut self, stop: &Stop) -> Option<Vec<(String, u64)>> {
        let now = self.now;
        let answer = self.adapter.as_mut()?.take_inputs_due(now);
        // An adapter that a stop woke may answer anything, at once, a failure
        // among it, and what it then hands over may be cut short. Going on
        // would time out every timer due at `now` with an input before it left
        // out, and a timeout branch could end the test case with a verdict. So
        // the look is here, after the answer and before any of it is used.
        if stop.is_stopped() {
            return None;
        }
        let due = match answer {
            Ok(due) => due,
            Err(failure) => {
                self.failed(failure.into());
                return None;
            }
        };
        // Each of them crossed, the ones a dynamic error keeps from being
        // delivered among them (docs/adr/0247, D8).
        for (system_port, crossing) in &due {
            self.tell(|observer| observer.taken(now, system_port, crossing));
        }
        for (system_port, crossing) in due {
            // docs/adr/0102, section 2.3: nothing more is delivered once a
            // dynamic error ended the run.
            if self.result.error.is_some() {
                break;
            }
            self.deliver_input(&system_port, crossing);
        }
        for entity in self.entities.values_mut() {
            for timer in entity.state.timers.values_mut() {
                timer.update(now);
            }
        }
        let mut waiting = Vec::new();
        for name in &self.order {
            let Some(entity) = self.entities.get_mut(name) else {
                continue;
            };
            if entity.terminated {
                continue;
            }
            for port in entity.state.ports.values_mut() {
                port.take_snapshot();
            }
            for timer in entity.state.timers.values_mut() {
                timer.take_snapshot();
            }
            entity.state.done_snapshot = self.done.clone();
            waiting.push((name.clone(), entity.serial));
        }
        Some(waiting)
    }

    /// The machine of a component that took this round's snapshot, out of its
    /// entity to be delivered; none for one removed or terminated earlier in
    /// the round, which does not select (§3.2 step 5).
    fn take_for_delivery(&mut self, name: &str, serial: u64) -> Option<Box<dyn ComponentMachine>> {
        let entity = self.entities.get_mut(name)?;
        if entity.serial != serial || entity.terminated {
            return None;
        }
        entity.state.branch_taken = false;
        entity.machine.take()
    }

    fn branch_taken(&self, name: &str, serial: u64) -> bool {
        self.entities
            .get(name)
            .is_some_and(|entity| entity.serial == serial && entity.state.branch_taken)
    }

    /// The instant of the next timer expiry or of the guard, whichever is
    /// first; none where no timer runs and the test case has no guard.
    fn until(&self) -> Option<Instant> {
        self.entities
            .values()
            .filter(|entity| !entity.terminated)
            .flat_map(|entity| entity.state.timers.values())
            .filter_map(Timer::expiry)
            .chain(self.guard)
            .min()
    }

    /// No branch fired: time advances to the next instant something can happen
    /// at (§3.3), or the test case can never end (P13). Where `stop` was raised
    /// by the time the adapter answered, or the adapter failed, neither.
    fn advance(&mut self, stop: &Stop) {
        let until = self.until();
        let Some(adapter) = &mut self.adapter else {
            return;
        };
        let answer = adapter.next_input(until);
        // An adapter that waits here for an input returns because of the stop,
        // and its "none" then does not mean that no input will come. Going on
        // would take it for a quiescent system: an error with no timer running,
        // and the guard's error with no timer before it. The look before the
        // next round comes after that verdict, so the look is here, before
        // anything is concluded from the answer.
        if stop.is_stopped() {
            return;
        }
        let input = match answer {
            Ok(input) => input,
            Err(failure) => {
                self.failed(failure.into());
                return;
            }
        };
        let Some(next) = input.into_iter().chain(until).min() else {
            self.fail_by(
                ErrorCause::NeverEnds,
                MTC_NAME,
                "no branch can fire and no instant is pending: the test case can never end"
                    .to_string(),
            );
            return;
        };
        // An input read late may have arrived before `NOW`, which does not go
        // back (docs/adr/0247, D6).
        self.now = self.now.max(next);
        if let Some(guard) = self.guard.filter(|guard| self.now >= *guard) {
            self.fail_by(
                ErrorCause::Guard,
                MTC_NAME,
                format!("the test case did not end within its guard of {guard} microseconds"),
            );
        }
    }

    /// A component's machine has just run and is put back. If it terminated,
    /// P10 applies.
    ///
    /// The entity is still there: a component whose machine is running is not
    /// removed (`RunState::kill`), and nothing else removes one mid-round.
    fn settle(
        &mut self,
        name: &str,
        serial: u64,
        machine: Box<dyn ComponentMachine>,
        terminated: bool,
    ) {
        let entity = match self.entities.get_mut(name) {
            Some(entity) if entity.serial == serial => entity,
            _ => panic!("the component {name} was removed while its machine ran"),
        };
        entity.machine = Some(machine);
        if entity.terminated || !terminated {
            return;
        }
        entity.terminated = true;
        let verdict = entity.state.verdict;
        self.trace(TestLogEvent::ComponentDone {
            component: name.to_string(),
            verdict,
        });
        if name == MTC_NAME {
            self.mtc_terminated = true;
            return;
        }
        self.done.insert(name.to_string());
        self.record(name, LogKind::Done, String::new());
    }

    fn ended(&self) -> bool {
        self.mtc_terminated || self.result.error.is_some()
    }

    /// The MTC terminated or the run ended in error: every PTC still present is
    /// removed, and the test case verdict is the worst local verdict (P10,
    /// P14).
    fn finish(&mut self) -> (TestCaseResult, Released) {
        let released = self.release();
        let mut verdict = self.removed_verdict;
        if let Some(mtc) = self.entities.get(MTC_NAME) {
            verdict = worse(verdict, mtc.state.verdict);
        }
        if self.result.error.is_some() {
            verdict = Verdict::Error;
        }
        self.result.verdict = verdict;
        self.result.ended_at = self.now;
        self.trace(TestLogEvent::TestCaseEnded { verdict });
        (std::mem::take(&mut self.result), released)
    }

    /// The run ends before the test case ended: what it wrote. That is taken
    /// before its components are removed, because their removal here is no step
    /// of the test case.
    fn leave(&mut self) -> (TestCaseResult, Released) {
        let written = std::mem::take(&mut self.result);
        (written, self.release())
    }

    /// Removes every PTC still present and hands back its machine, and the
    /// MTC's too, so that no machine outlives its run holding a context of it.
    fn release(&mut self) -> Released {
        let ptcs: Vec<String> = self
            .entities
            .keys()
            .filter(|name| name.as_str() != MTC_NAME)
            .cloned()
            .collect();
        let mut released: Released = ptcs
            .iter()
            .filter_map(|name| self.remove_entity(name))
            .collect();
        if let Some(mtc) = self.entities.get_mut(MTC_NAME) {
            released.extend(mtc.machine.take());
        }
        released
    }

    // ── Entities (§2.1, P9) ──────────────────────────────────────────

    /// Enters a new component of the type `component_type` into the table,
    /// with its ports and timers, and logs its creation. Returns its serial.
    fn enter(&mut self, name: &str, component_type: &str) -> u64 {
        self.created += 1;
        let mut state = ComponentState::default();
        if let Some(ports) = self.configuration.ports_of_type.get(component_type) {
            let stated = self.configuration.capacities_of_type.get(component_type);
            for port in ports {
                let capacity = stated.and_then(|of| of.get(port)).copied();
                state.ports.entry(port.clone()).or_insert_with(|| {
                    Port::with_capacity(capacity.unwrap_or(DEFAULT_PORT_CAPACITY))
                });
            }
        }
        if let Some(timers) = self.configuration.timers_of_type.get(component_type) {
            for timer in timers {
                state.timers.entry(timer.clone()).or_default();
            }
        }
        self.entities.insert(
            name.to_string(),
            Entity {
                serial: self.created,
                state,
                machine: None,
                terminated: false,
            },
        );
        self.order.push(name.to_string());
        let kind = if name == MTC_NAME {
            LogKind::Start
        } else {
            LogKind::Create
        };
        self.record(name, kind, component_type.to_string());
        self.trace(TestLogEvent::ComponentCreated {
            component: name.to_string(),
            component_type: component_type.to_string(),
        });
        self.created
    }

    /// The type of the PTC `ptc` that `creator` creates, or none, with the
    /// dynamic error, when it cannot be created.
    fn ptc_to_create(&mut self, creator: &str, ptc: &str) -> Option<String> {
        // Nothing a component does after the run ended in error happens.
        if self.result.error.is_some() {
            return None;
        }
        let Some(component_type) = self.configuration.ptc_types.get(ptc).cloned() else {
            self.fail(
                creator,
                format!("creates '{ptc}', which the configuration does not declare"),
            );
            return None;
        };
        if self.entities.contains_key(ptc) {
            self.fail(
                creator,
                format!("creates '{ptc}', which is already present"),
            );
            return None;
        }
        self.done.remove(ptc);
        Some(component_type)
    }

    /// The kill of the PTC `ptc` by `killer` (P9). A component whose machine
    /// is running, up the call stack of this one, is not removed under it: that
    /// is a dynamic error. A PTC that is present is removed and the test log
    /// records its kill (docs/SCE_TEST_PROFILE.md §12.5); the kill of one that
    /// is not present removes nothing and writes nothing.
    fn kill(&mut self, killer: &str, ptc: &str) -> Option<Box<dyn ComponentMachine>> {
        if self.entities.get(ptc)?.machine.is_none() {
            self.fail(killer, format!("kills '{ptc}', whose machine is running"));
            return None;
        }
        let machine = self.remove_entity(ptc);
        self.trace(TestLogEvent::ComponentKilled {
            component: ptc.to_string(),
        });
        machine
    }

    /// Removes a PTC: its local verdict still counts (-4 §9.29a.2), and its
    /// ports are gone, so a send to one of them is an error. Hands back its
    /// machine, to be dropped outside the lock.
    fn remove_entity(&mut self, name: &str) -> Option<Box<dyn ComponentMachine>> {
        let entity = self.entities.remove(name)?;
        self.removed_verdict = worse(self.removed_verdict, entity.state.verdict);
        self.record(name, LogKind::Kill, String::new());
        self.order.retain(|present| present != name);
        self.done.remove(name);
        entity.machine
    }

    // ── Ports (§2.2, P6) ─────────────────────────────────────────────

    fn send(&mut self, sender: &str, port: &str, message: Message) {
        // Nothing a component does after the run ended in error happens: a
        // system under test would be sent what no test case says.
        if self.result.error.is_some() {
            return;
        }
        self.record(sender, LogKind::Send, format!("{port} {}", message.event));
        self.trace(TestLogEvent::MessageSent {
            component: sender.to_string(),
            port: port.to_string(),
            message_type: message.type_name().to_string(),
            value: message.canonical_value(),
        });
        let peer = self.configuration.connections.iter().find_map(|(a, b)| {
            if a.is(sender, port) {
                Some(b.clone())
            } else if b.is(sender, port) {
                Some(a.clone())
            } else {
                None
            }
        });
        if let Some(to) = peer {
            if let Some(entity) = self.entities.get_mut(&to.component) {
                let queue = entity.state.ports.entry(to.port.clone()).or_default();
                if !queue.enqueue(Queued::Message(message)) {
                    let why = full_queue(&to.component, &to.port, queue.capacity());
                    self.fail(sender, why);
                }
                return;
            }
            self.fail(
                sender,
                format!(
                    "sends on '{port}', whose peer '{}' is not present",
                    to.component
                ),
            );
            return;
        }
        let mapped = self
            .configuration
            .mappings
            .iter()
            .find(|(endpoint, _)| endpoint.is(sender, port))
            .map(|(_, system_port)| system_port.clone());
        if let Some(system_port) = mapped {
            // docs/adr/0102, sections 2.2 and 2.3: a message of a codec type
            // crosses as the octets its codec encodes it to, after its
            // `message-sent`; a value the codec refuses ends the run.
            let crossing = match (self.codecs.encode)(&message) {
                None => Crossing::Value(message),
                Some(Ok(octets)) => Crossing::Octets {
                    type_name: message.type_name().to_string(),
                    octets,
                },
                Some(Err(why)) => {
                    self.fail(
                        sender,
                        format!(
                            "sends '{}' on '{port}', a value its codec refuses: {why}",
                            message.type_name()
                        ),
                    );
                    return;
                }
            };
            self.hand(&system_port, &crossing);
            return;
        }
        self.fail(
            sender,
            format!("sends on '{port}', which is neither connected nor mapped"),
        );
    }

    /// Hands the adapter a message sent to `system_port`. After a send that
    /// failed the adapter is handed nothing: a system under test that got the
    /// second of two messages and not the first would have seen an exchange no
    /// test case describes (docs/adr/0247, D8).
    fn hand(&mut self, system_port: &str, crossing: &Crossing) {
        let now = self.now;
        if !self.unhanded {
            let Some(adapter) = &mut self.adapter else {
                return;
            };
            match adapter.send(system_port, crossing, now) {
                Ok(()) => {
                    self.tell(|observer| observer.sent(now, system_port, crossing));
                    return;
                }
                Err(failure) => {
                    self.unhanded = true;
                    self.failed(failure.into());
                }
            }
        }
        self.tell(|observer| observer.unsent(now, system_port, crossing));
    }

    /// The test system failed. The first failure is the one the run ends by.
    fn failed(&mut self, failure: RunFailure) {
        self.failure.get_or_insert(failure);
    }

    /// Tells whoever is told of the run, if anyone is, by `call`.
    fn tell(&mut self, call: impl FnOnce(&mut dyn RunObserver) -> Result<(), RunFailure>) {
        let Some(observer) = &mut self.observer else {
            return;
        };
        let told = call(observer.as_mut());
        if let Err(failure) = told {
            self.failed(failure);
        }
    }

    fn deliver_input(&mut self, system_port: &str, crossing: Crossing) {
        let endpoint = self
            .configuration
            .mappings
            .iter()
            .find(|(_, mapped)| mapped == system_port)
            .map(|(endpoint, _)| endpoint.clone());
        let Some(endpoint) = endpoint else {
            self.fail(
                MTC_NAME,
                format!("an input on system port '{system_port}', which no port maps"),
            );
            return;
        };
        if !self.entities.contains_key(&endpoint.component) {
            self.fail(
                &endpoint.component,
                format!("an input on system port '{system_port}' found no component"),
            );
            return;
        }
        let Some(entry) = self.read_input(&endpoint.component, system_port, crossing) else {
            return;
        };
        let Some(entity) = self.entities.get_mut(&endpoint.component) else {
            return;
        };
        // docs/adr/0102, section 2.4: the input is recorded as it is queued,
        // before any snapshot of the round.
        let detected = TestLogEvent::MessageDetected {
            component: endpoint.component.clone(),
            port: endpoint.port.clone(),
            message_type: entry.type_name().to_string(),
            content: MessageContent::from(&entry),
        };
        let unread = match &entry {
            Queued::Message(_) => None,
            Queued::Unreadable(unreadable) => Some(format!(
                "{} octets of '{}' that could not be read: {}",
                endpoint.port, unreadable.type_name, unreadable.why
            )),
        };
        let queue = entity.state.ports.entry(endpoint.port.clone()).or_default();
        if !queue.enqueue(entry) {
            let why = full_queue(&endpoint.component, &endpoint.port, queue.capacity());
            self.fail(&endpoint.component, why);
            return;
        }
        if let Some(detail) = unread {
            self.record(&endpoint.component, LogKind::Unreadable, detail);
        }
        self.trace(detected);
    }

    /// What an input that crossed as `crossing` on `system_port` puts into the
    /// queue of its port (docs/adr/0102, section 2.2): the value of an event
    /// schema as it is; of a codec type, the message its octets decode to, or
    /// the octets where they decode to none (amendment of 2026-12-26): the
    /// system under test sent them, so what they mean for the verdict is the
    /// test case's to say.
    ///
    /// None where the input is a dynamic error of `component`, the component
    /// the port is mapped to (section 2.3), which ends the run: a value handed
    /// for a codec type that its codec does not encode, or whose octets it does
    /// not read back, since no octets of the system under test are in it; and
    /// octets of a type that is no codec type of the configuration.
    fn read_input(
        &mut self,
        component: &str,
        system_port: &str,
        crossing: Crossing,
    ) -> Option<Queued> {
        let why = match crossing {
            Crossing::Value(message) => match (self.codecs.encode)(&message) {
                None => return Some(Queued::Message(message)),
                Some(Ok(octets)) => {
                    let type_name = message.type_name();
                    match (self.codecs.decode)(type_name, &octets) {
                        Some(Ok(message)) => return Some(Queued::Message(message)),
                        Some(Err(why)) => format!(
                            "the input of '{type_name}' on system port '{system_port}' is a value \
                             whose octets its codec does not read back: {why}"
                        ),
                        None => no_codec_type(type_name, system_port),
                    }
                }
                Some(Err(why)) => format!(
                    "the input of '{}' on system port '{system_port}' is a value its codec \
                     refuses: {why}",
                    message.type_name()
                ),
            },
            Crossing::Octets { type_name, octets } => {
                match (self.codecs.decode)(&type_name, &octets) {
                    Some(Ok(message)) => return Some(Queued::Message(message)),
                    Some(Err(why)) => {
                        return Some(Queued::Unreadable(UnreadableOctets {
                            type_name,
                            octets,
                            why,
                        }))
                    }
                    None => no_codec_type(&type_name, system_port),
                }
            }
        };
        self.fail(component, why);
        None
    }

    // ── A component's own state, through its context ─────────────────

    fn component(&self, name: &str, serial: u64) -> &ComponentState {
        match self.entities.get(name) {
            Some(entity) if entity.serial == serial => &entity.state,
            _ => panic!("the component {name} was removed, and its context outlived it"),
        }
    }

    fn component_mut(&mut self, name: &str, serial: u64) -> &mut ComponentState {
        match self.entities.get_mut(name) {
            Some(entity) if entity.serial == serial => &mut entity.state,
            _ => panic!("the component {name} was removed, and its context outlived it"),
        }
    }

    fn receive(&mut self, name: &str, serial: u64, port: &str) -> Queued {
        let component = self.component_mut(name, serial);
        component.branch_taken = true;
        let Some(queue) = component.ports.get_mut(port) else {
            panic!("{name} receives on '{port}', which its component type does not declare");
        };
        let entry = queue.remove_head();
        let detail = match &entry {
            Queued::Message(message) => format!("{port} {}", message.event),
            Queued::Unreadable(unreadable) => format!(
                "{port} octets of '{}' that could not be read",
                unreadable.type_name
            ),
        };
        self.record(name, LogKind::Receive, detail);
        self.trace(TestLogEvent::MessageReceived {
            component: name.to_string(),
            port: port.to_string(),
            message_type: entry.type_name().to_string(),
            content: MessageContent::from(&entry),
        });
        entry
    }

    fn timeout(&mut self, name: &str, serial: u64, timer: &str) {
        let component = self.component_mut(name, serial);
        component.branch_taken = true;
        let Some(binding) = component.timers.get_mut(timer) else {
            panic!("{name} times out on '{timer}', which its component type does not declare");
        };
        binding.timeout_taken();
        self.record(name, LogKind::Timeout, timer.to_string());
        self.trace(TestLogEvent::TimerTimedOut {
            component: name.to_string(),
            timer: timer.to_string(),
        });
    }

    fn setverdict(&mut self, name: &str, serial: u64, verdict: Verdict, reason: &str) {
        let component = self.component_mut(name, serial);
        component.verdict = worse(component.verdict, verdict);
        let detail = if reason.is_empty() {
            verdict.name().to_string()
        } else {
            format!("{} {reason}", verdict.name())
        };
        self.record(name, LogKind::Verdict, detail);
        self.trace(TestLogEvent::VerdictSet {
            component: name.to_string(),
            verdict,
            reason: (!reason.is_empty()).then(|| reason.to_string()),
        });
    }

    // ── The verdict and the log (§5, §12.5) ──────────────────────────

    /// A dynamic error (P13): the run ends with `error`.
    fn fail(&mut self, component: &str, why: String) {
        self.fail_by(ErrorCause::DynamicError, component, why);
    }

    /// The test case cannot be carried out as its documents say, by `cause`: the
    /// run ends with `error`. The test log records the verdict without `why`,
    /// which is this runtime's own prose.
    fn fail_by(&mut self, cause: ErrorCause, component: &str, why: String) {
        self.record(component, LogKind::Error, why.clone());
        self.trace(TestLogEvent::VerdictSet {
            component: component.to_string(),
            verdict: Verdict::Error,
            reason: None,
        });
        // Set after the record of it, which is the last the test log holds
        // before the test case ends.
        self.result.error.get_or_insert_with(|| TestCaseError {
            cause,
            component: component.to_string(),
            detail: why,
        });
    }

    /// A line of the run's log, at `NOW`, for a reader.
    fn record(&mut self, component: &str, kind: LogKind, detail: String) {
        if !self.keeps {
            return;
        }
        self.result.log.push(LogRecord {
            at: self.now,
            component: component.to_string(),
            kind,
            detail,
        });
    }

    /// A record of the test log, at `NOW`: told to whoever is told of the run,
    /// and kept where the run keeps them. The one place a record is written.
    fn trace(&mut self, event: TestLogEvent) {
        // Once the run ended in error, the test log holds nothing more of what
        // a component does, only that the test case ended.
        if self.result.error.is_some() && !matches!(event, TestLogEvent::TestCaseEnded { .. }) {
            return;
        }
        let record = TestLogRecord {
            at: self.now,
            event,
        };
        self.tell(|observer| observer.recorded(&record));
        if self.keeps {
            self.result.records.push(record);
        }
    }
}

/// Why an append to the port `port` of `component`, whose queue holds its
/// `capacity` already, ends the run (docs/adr/0242, D8).
fn full_queue(component: &str, port: &str, capacity: u32) -> String {
    format!("the queue of the port '{port}' of '{component}' holds its {capacity} messages and takes no more")
}

/// Why octets of `type_name` on `system_port` end the run: no codec type of the
/// configuration has the name, so nothing says what would read them.
fn no_codec_type(type_name: &str, system_port: &str) -> String {
    format!(
        "an input of '{type_name}' on system port '{system_port}' comes as octets, and \
         '{type_name}' is no codec type of the configuration"
    )
}

/// Creates the component `name` of the type `component_type` and starts its
/// machine, with the lock let go while the factory and the machine run.
fn create_entity(run: &SharedRun, name: &str, component_type: &str) {
    let factory = Arc::clone(&lock(run, name).factory);
    let Some(mut machine) = factory(component_type) else {
        lock(run, name).fail(
            name,
            format!(
                "is of the component type '{component_type}', which the factory of machines does not make"
            ),
        );
        return;
    };
    let serial = lock(run, name).enter(name, component_type);
    machine.start(ComponentContext {
        run: Arc::clone(run),
        name: name.to_string(),
        serial,
    });
    let terminated = machine.terminated();
    let mut state = lock(run, name);
    if machine.macrostep_cut() {
        state.fail(name, cut_macrostep(name));
    }
    state.settle(name, serial, machine, terminated);
}

/// Why a cut macrostep of `component` ends the run.
fn cut_macrostep(component: &str) -> String {
    format!(
        "a macrostep of '{component}' did not end within the microsteps its document is proven to \
         take"
    )
}

/// One round (§3.2, §12.4). It is cut short where `stop` is raised while the
/// adapter is asked, or the adapter fails, which the look at the next round's
/// boundary then sees: a raised stop stays raised, and a failure is kept. The
/// failure of a send cuts nothing short: each component completes the macrostep
/// it is owed.
fn round(run: &SharedRun, stop: &Stop) {
    if !lock(run, MTC_NAME).count_round() {
        return;
    }
    let Some(waiting) = lock(run, MTC_NAME).update_and_snapshot(stop) else {
        return;
    };
    // Steps 4 and 5: one component at a time, in creation order, each selects
    // on its own snapshot and runs the macrostep of the branch it took. A
    // component removed or terminated earlier in the round does not select,
    // and nothing does once the MTC has terminated (§3.2).
    let mut any_taken = false;
    for (name, serial) in waiting {
        let machine = {
            let mut state = lock(run, &name);
            if state.ended() {
                break;
            }
            state.take_for_delivery(&name, serial)
        };
        let Some(mut machine) = machine else {
            continue;
        };
        machine.deliver_snapshot();
        let terminated = machine.terminated();
        let mut state = lock(run, &name);
        any_taken = any_taken || state.branch_taken(&name, serial);
        if machine.macrostep_cut() {
            state.fail(&name, cut_macrostep(&name));
        }
        state.settle(&name, serial, machine, terminated);
    }
    let mut state = lock(run, MTC_NAME);
    if state.failure.is_some() || state.ended() || any_taken {
        return;
    }
    state.advance(stop);
}

/// What `call` answers, or the failure of the test system its panic is.
pub(super) fn caught<T>(call: impl FnOnce() -> T) -> Result<T, RunFailure> {
    panic::catch_unwind(AssertUnwindSafe(call)).map_err(|payload| {
        let words = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str));
        RunFailure {
            class: FailureClass::ProgramFault,
            system_port: None,
            detail: match words {
                Some(words) => format!("the program stopped on a panic: {words}"),
                None => "the program stopped on a panic".to_string(),
            },
        }
    })
}

/// What ended a run ([`TestCaseEnd`]).
enum Cause {
    /// The test case ended.
    End,
    /// The stop was raised before it did.
    Stop,
    /// The test system failed.
    Failure(RunFailure),
}

/// What a component's machine reads and does through the run (§12.3).
///
/// A handle: the machine keeps it from `start` on, and a clone of it may be
/// captured by the host processors the machine registers for the doors of a
/// send and of a PTC. Each call takes the run's state for its own length and
/// lets it go before it returns, so no call holds it across a call into a
/// machine. A call made while the state is held, from inside a snapshot reader
/// say, is re-entrant and panics, naming the component.
#[derive(Clone)]
pub struct ComponentContext {
    run: SharedRun,
    name: String,
    serial: u64,
}

impl fmt::Debug for ComponentContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ComponentContext")
            .field("name", &self.name)
            .field("serial", &self.serial)
            .finish_non_exhaustive()
    }
}

impl ComponentContext {
    fn lock(&self) -> MutexGuard<'_, RunState> {
        lock(&self.run, &self.name)
    }

    /// The component's name: `mtc`, or the PTC's id.
    pub fn name(&self) -> &str {
        &self.name
    }

    // ── The snapshot, read by the branches' guards (P2) ──────────────

    /// Hands `read` what the snapshot saw at the head of `port`, a message or
    /// octets no codec read, or none, and returns what it returns. `read` runs
    /// while the run's state is held, so it must not call this context: such a
    /// call panics.
    pub fn with_snapshot<R>(&self, port: &str, read: impl FnOnce(Option<&Queued>) -> R) -> R {
        let state = self.lock();
        let head = state
            .component(&self.name, self.serial)
            .ports
            .get(port)
            .and_then(Port::snapshot);
        read(head)
    }

    /// The snapshot saw a message at the head of `port`, one no codec read
    /// among them: the guard of a receive any branch.
    pub fn snapshot_present(&self, port: &str) -> bool {
        self.with_snapshot(port, |head| head.is_some())
    }

    /// The snapshot saw `timer` timed out.
    pub fn timed_out(&self, timer: &str) -> bool {
        self.lock()
            .component(&self.name, self.serial)
            .timers
            .get(timer)
            .is_some_and(Timer::snapshot_timed_out)
    }

    /// The snapshot saw the PTC `ptc` in `DONE`.
    pub fn done(&self, ptc: &str) -> bool {
        self.lock()
            .component(&self.name, self.serial)
            .done_snapshot
            .contains(ptc)
    }

    // ── Taking a branch (P4 step 1), the first statement of each ─────

    /// A receive branch with a template: remove the head of `port`, which its
    /// content reads as `_event.data`.
    ///
    /// # Panics
    ///
    /// When the component type declares no port `port`, its queue is empty, or
    /// its head is octets no codec read: such a branch is taken only on a
    /// snapshot that saw a message its template matches ([`receives`]), and a
    /// machine that takes any head takes it by [`ComponentContext::receive_any`].
    pub fn receive(&self, port: &str) -> Message {
        let entry = self.lock().receive(&self.name, self.serial, port);
        match entry {
            Queued::Message(message) => message,
            Queued::Unreadable(unreadable) => panic!(
                "{} takes octets of '{}' on '{port}' by a receive with a template, which \
                 matches a message alone",
                self.name, unreadable.type_name
            ),
        }
    }

    /// A receive any branch: remove the head of `port`, a message or octets no
    /// codec read. It answers nothing, since a message a receive any takes is
    /// not stored (docs/SCE_TEST_PROFILE.md §4.4): the test log says which it
    /// was.
    ///
    /// # Panics
    ///
    /// When the component type declares no port `port`, or its queue is empty:
    /// a receive branch is taken only on a snapshot that saw a message there.
    pub fn receive_any(&self, port: &str) {
        self.lock().receive(&self.name, self.serial, port);
    }

    /// A timeout branch: `timer` becomes idle.
    ///
    /// # Panics
    ///
    /// When the component type declares no timer `timer`.
    pub fn timeout(&self, timer: &str) {
        self.lock().timeout(&self.name, self.serial, timer);
    }

    /// A done branch on the PTC `_ptc`: nothing is removed (-4 §9.16); the
    /// component took a branch in this round.
    pub fn done_taken(&self, _ptc: &str) {
        self.lock()
            .component_mut(&self.name, self.serial)
            .branch_taken = true;
    }

    // ── Statements of the profile ────────────────────────────────────

    /// `<sce:setverdict>` (P12): the local verdict becomes the worse of the
    /// two, and the verdict and its reason are logged.
    pub fn setverdict(&self, verdict: Verdict, reason: &str) {
        self.lock()
            .setverdict(&self.name, self.serial, verdict, reason);
    }

    /// A dynamic error a statement of the component meets (P13), which its
    /// machine finds itself: the send of a template whose `<sce:replace>`
    /// writes past the end of the byte string it replaces into
    /// (docs/SCE_TEST_PROFILE.md §11.4). The run ends with `error`; `why` is
    /// the machine's own prose, which the test log does not record.
    pub fn dynamic_error(&self, why: &str) {
        self.lock().fail(&self.name, why.to_string());
    }

    /// `<sce:start-timer>` (P7), for `duration` microseconds from `NOW`.
    pub fn start_timer(&self, timer: &str, duration: Duration) {
        let mut state = self.lock();
        let now = state.now;
        state
            .component_mut(&self.name, self.serial)
            .timers
            .entry(timer.to_string())
            .or_default()
            .start(now, duration);
        state.trace(TestLogEvent::TimerStarted {
            component: self.name.clone(),
            timer: timer.to_string(),
            duration,
        });
    }

    /// `<sce:start-timer durationexpr>` (P7), for `numerator` / `denominator`
    /// seconds from `NOW`, the one fraction a duration's expression of the
    /// module parameters is (docs/SCE_TEST_PROFILE.md §4.7): its microseconds,
    /// truncated toward zero. A denominator of zero is a division by zero and
    /// a negative duration a negative timer value, each a dynamic error (P13)
    /// that starts nothing. The generator proved `numerator` microseconds
    /// within `i64`.
    pub fn start_timer_seconds(&self, timer: &str, numerator: i64, denominator: i64) {
        if denominator == 0 {
            self.dynamic_error(&format!(
                "the duration of the timer '{timer}' divides by zero"
            ));
            return;
        }
        let duration = numerator * MICROSECONDS_PER_SECOND / denominator;
        if duration < 0 {
            self.dynamic_error(&format!(
                "the duration of the timer '{timer}' is negative: {duration} microseconds"
            ));
            return;
        }
        self.start_timer(timer, duration);
    }

    /// `<sce:stop-timer>` (P7). The test log records the stop of a running
    /// timer; the stop of one that is not running changes nothing.
    pub fn stop_timer(&self, timer: &str) {
        let mut state = self.lock();
        let binding = state
            .component_mut(&self.name, self.serial)
            .timers
            .entry(timer.to_string())
            .or_default();
        let running = binding.status() == TimerStatus::Running;
        binding.stop();
        if running {
            state.trace(TestLogEvent::TimerStopped {
                component: self.name.clone(),
                timer: timer.to_string(),
            });
        }
    }

    /// A `<log>` (P8): recorded in the test log with `NOW` and the component.
    pub fn log(&self, text: &str) {
        let mut state = self.lock();
        state.record(&self.name, LogKind::Log, text.to_string());
        state.trace(TestLogEvent::Log {
            component: self.name.clone(),
            text: text.to_string(),
        });
    }

    // ── Doors (§12.3) ────────────────────────────────────────────────

    /// A send on `port` (P6): to the queue of the connected port, or to the
    /// system adapter when the port is mapped.
    pub fn send(&self, port: &str, message: Message) {
        self.lock().send(&self.name, port, message);
    }

    /// The start of the invocation that creates the PTC `ptc` (P9): the PTC
    /// is created and its machine started before this returns.
    pub fn create(&self, ptc: &str) {
        let component_type = self.lock().ptc_to_create(&self.name, ptc);
        if let Some(component_type) = component_type {
            create_entity(&self.run, ptc, &component_type);
        }
    }

    /// The cancel of that invocation: the PTC is removed (P9).
    pub fn kill(&self, ptc: &str) {
        let machine = self.lock().kill(&self.name, ptc);
        drop(machine);
    }

    // ── Module parameters (§11.5, §11.8) ─────────────────────────────

    /// Hands `read` the module parameters of the run, which it reads into the
    /// variables the component declares as module parameters, before the
    /// component's machine starts. A value the run was not given
    /// ([`ModuleParameters::of`]), or one `read` refuses as not of the type the
    /// component declares, is a dynamic error (P13): the run ends with `error`
    /// and false is returned, so the machine is not started on a value made up
    /// in its place. `read` runs with the run's state let go.
    pub fn read_module_parameters(
        &self,
        read: impl FnOnce(&ModuleParameters) -> Result<(), StateRefusal>,
    ) -> bool {
        let given = self.lock().module_parameters.clone();
        match read(&given) {
            Ok(()) => true,
            Err(refused) => {
                self.lock().fail(&self.name, refused.reason().to_string());
                false
            }
        }
    }

    /// `NOW`.
    pub fn now(&self) -> Instant {
        self.lock().now
    }
}

/// Whether a receive branch with a template matches the snapshot of `context`
/// (P2, docs/SCE_TEST_PROFILE.md §12.3).
///
/// The snapshot saw a message at the head of `port`, under `event`, the event
/// name of the template's record, whose value is a `V`, and `matches`, the
/// template's `match` bound to its arguments, holds of that value. A message of
/// another record, one whose value is of another type, and octets no codec read
/// do not match: a template that matches every value of its type matches none of
/// these. `matches` runs while the run's state is held, as a reader of
/// [`ComponentContext::with_snapshot`] does.
pub fn receives<V: 'static>(
    context: &ComponentContext,
    port: &str,
    event: &str,
    matches: impl FnOnce(&V) -> bool,
) -> bool {
    context.with_snapshot(port, |head| match head {
        Some(Queued::Message(message)) if message.event == event => {
            message.value_as::<V>().is_some_and(matches)
        }
        Some(Queued::Message(_) | Queued::Unreadable(_)) | None => false,
    })
}

/// One run of one test case (§2.3, §3, §4.9 to §4.11, §5).
///
/// The components run on the calling thread, in the order they were created;
/// §3.2 shows that the order within a round does not change the result.
pub struct TestCaseRun {
    run: SharedRun,
}

impl TestCaseRun {
    /// A run of the test case whose configuration is `configuration`, whose
    /// machines `factory` builds, against `adapter`.
    ///
    /// `guard` is the test case's guard duration (P11), if it has one, and
    /// `module_parameters` the values of the module parameters the components
    /// read (§11.8): the suite's, with any the caller overrides.
    ///
    /// The run closes `adapter` as it ends ([`SystemAdapter::close`]). A run
    /// that is dropped without having been run drops it.
    pub fn new(
        configuration: Configuration,
        factory: MachineFactory,
        adapter: Box<dyn SystemAdapter>,
        guard: Option<Duration>,
        module_parameters: ModuleParameters,
    ) -> Self {
        TestCaseRun {
            run: Arc::new(Mutex::new(RunState {
                configuration,
                factory,
                adapter: Some(adapter),
                codecs: Codecs::NONE,
                guard,
                max_rounds: None,
                rounds: 0,
                rounds_at: 0,
                module_parameters,
                now: 0,
                created: 0,
                entities: BTreeMap::new(),
                order: Vec::new(),
                done: BTreeSet::new(),
                removed_verdict: Verdict::None,
                mtc_terminated: false,
                failure: None,
                unhanded: false,
                result: TestCaseResult::default(),
                observer: None,
                keeps: true,
            })),
        }
    }

    /// This run, ended with `error` by the round past the most `max_rounds`
    /// states one instant takes (docs/adr/0242, D7); `None` bounds none.
    pub fn with_max_rounds(self, max_rounds: Option<u32>) -> Self {
        lock(&self.run, MTC_NAME).max_rounds = max_rounds;
        self
    }

    /// This run, with the messages of each codec type its configuration's
    /// system ports carry decoded and encoded through `codecs`, the codec door
    /// of the configuration (docs/adr/0102, section 2.2); a run made by
    /// [`TestCaseRun::new`] has none, and every message crosses as its value.
    pub fn with_codecs(self, codecs: Codecs) -> Self {
        lock(&self.run, MTC_NAME).codecs = codecs;
        self
    }

    /// This run, with `sink` handed each record of its test log as the run
    /// writes it, in the order of [`TestCaseResult::records`],
    /// [`StoppedRun::records`] or [`FailedRun::records`], which hold the same
    /// records as without it: the sink is given those and no other.
    ///
    /// The sink is called on the thread that called [`TestCaseRun::run`], while
    /// the run's state is held. So it reaches nothing of the run (a call it
    /// makes into a [`ComponentContext`] panics as a re-entrant one), and it
    /// should not block: the run waits for it, and on a real clock its timers
    /// do not. It is never called inside a call of the [`SystemAdapter`], nor
    /// the adapter inside it, so the two may share a lock.
    ///
    /// # A message record and the adapter's call of the same message
    ///
    /// - [`TestLogEvent::MessageSent`] on a mapped port comes before
    ///   [`SystemAdapter::send`] of that message, and nothing is written between
    ///   the two: the last record the sink was given when `send` is called is
    ///   the record of that message.
    /// - [`TestLogEvent::MessageDetected`] comes after
    ///   [`SystemAdapter::take_inputs_due`] returned the message, and after it
    ///   returned every other message due then: the records of one answer follow
    ///   it one by one, in the answer's order.
    ///
    /// A record names the component and its port, not the system port. The
    /// system port is the one [`Configuration::mappings`] maps that port to; a
    /// message sent on a port with no entry there never reaches the adapter. A
    /// port of either side takes part in one connection or one mapping (§2.2,
    /// §11.6), so the n-th `MessageDetected` of a system port is the n-th message
    /// `take_inputs_due` returned for it, and up to the run's first dynamic error
    /// or the first `send` that failed the n-th `MessageSent` of a system port is
    /// the n-th `send` to it.
    ///
    /// A dynamic error, which the log records as a verdict of
    /// [`Verdict::Error`], is where a count of the sends stops being one: a
    /// message its codec refuses has its record and is not sent, and the sender
    /// runs its macrostep to the end all the same. So is a `send` that failed:
    /// its message has its record and did not cross, and those sent after it have
    /// theirs and are not handed to the adapter. An input that is an error
    /// itself (a value its codec refuses, a system port no component port maps)
    /// has no record, and none after it is delivered. Octets no codec read are
    /// no error: they have their record, as every input the run queues has, and
    /// the record says them and why ([`MessageContent::Unreadable`]). A stop
    /// raised while the adapter answers leaves the whole answer without a record.
    pub fn with_record_sink(self, sink: RecordSink) -> Self {
        lock(&self.run, MTC_NAME).observer = Some(Box::new(Records(sink)));
        self
    }

    /// This run, with `observer` told of it as it goes, in place of any other,
    /// and its end without the lines and the records that were told.
    pub(super) fn told_to(self, observer: Box<dyn RunObserver>) -> Self {
        {
            let mut state = lock(&self.run, MTC_NAME);
            state.observer = Some(observer);
            state.keeps = false;
        }
        self
    }

    /// Runs the test case to its end and returns its verdict and logs, or how
    /// the test system failed.
    pub fn run(self) -> Result<TestCaseResult, Box<FailedRun>> {
        match self.run_unless_stopped(&Stop::new()) {
            TestCaseEnd::Ended(result) => Ok(result),
            TestCaseEnd::Failed(run) => Err(Box::new(run)),
            TestCaseEnd::Stopped(_) => unreachable!("no one else holds the stop of this run"),
        }
    }

    /// Runs the test case to its end, or until `stop` is raised or the test
    /// system fails, and closes the adapter ([`TestCaseEnd`]).
    ///
    /// The stop is looked for before the run starts, where it asks the adapter
    /// nothing; once the adapter has started the clock, where the run creates no
    /// component and writes no record; at the boundary of each round, before
    /// the first one too; and each time the system adapter has answered. A
    /// component that has taken its branch completes its macrostep. A test case
    /// that has ended by the time of the look is [`TestCaseEnd::Ended`], with
    /// the verdict it ended with.
    ///
    /// An adapter that waits, in [`SystemAdapter::next_input`] for an input or
    /// before it starts the clock, holds a clone of `stop` and returns when it is
    /// raised ([`Stop::on_stop`]), or the run stops only when the wait is over.
    /// Nothing of an answer given once the stop is raised is used, so what the
    /// adapter then answers does not matter: a stop raised during a wait gives
    /// [`TestCaseEnd::Stopped`], and never the error or the timeout that a wait
    /// with no input would, nor the failure a wait cut short may be taken for.
    pub fn run_unless_stopped(self, stop: &Stop) -> TestCaseEnd {
        let (end, adapter) = self.run_over(stop);
        // Last, once the run is over: what the close says is of the whole run.
        match adapter.map(|adapter| adapter.close()) {
            Some(Err(failure)) => end.failed_to_close(failure.into()),
            Some(Ok(())) | None => end,
        }
    }

    /// [`TestCaseRun::run_unless_stopped`], where a panic of the program is a
    /// failure of the test system as well ([`FailureClass::ProgramFault`],
    /// docs/adr/0247, D6): it is no answer of the adapter, which is then dropped
    /// and not closed.
    ///
    /// What the run held when it panicked stands as the panic left it, so of a
    /// failed run its records are the ones written until then. Its components'
    /// machines are not dropped, since a machine that is dropped may call the
    /// run. They are for a program that ends with the run.
    pub(super) fn run_caught(self, stop: &Stop) -> TestCaseEnd {
        let run = Arc::clone(&self.run);
        match caught(|| self.run_over(stop)) {
            Ok((end, adapter)) => {
                let closed = adapter.map(|adapter| caught(|| adapter.close()));
                match closed {
                    Some(Err(fault)) => end.failed_to_close(fault),
                    Some(Ok(Err(failure))) => end.failed_to_close(failure.into()),
                    Some(Ok(Ok(()))) | None => end,
                }
            }
            Err(failure) => {
                let mut state = run.lock().unwrap_or_else(PoisonError::into_inner);
                let written = std::mem::take(&mut state.result);
                let adapter = state.adapter.take();
                let failed_at = state.now;
                drop(state);
                let dropped = caught(|| drop(adapter));
                TestCaseEnd::Failed(FailedRun {
                    failed_at,
                    log: written.log,
                    records: written.records,
                    failure,
                    close_failure: dropped.err(),
                })
            }
        }
    }

    /// Runs the test case until the run is over, and hands back the adapter,
    /// which is still to be closed.
    fn run_over(self, stop: &Stop) -> (TestCaseEnd, Option<Box<dyn SystemAdapter>>) {
        let cause = self.drive(stop);
        // The machines and the observer are dropped with the lock let go, since
        // dropping either is a call into it. The observer and the adapter are
        // taken out first, so a machine that writes to the log or sends as it is
        // dropped tells the one of no record the result does not hold, and hands
        // the other nothing once the run is over.
        let (end, released, observer, adapter) = {
            let mut state = lock(&self.run, MTC_NAME);
            let at = state.now;
            let failed = |written: TestCaseResult, failure: RunFailure| {
                TestCaseEnd::Failed(FailedRun {
                    failed_at: at,
                    log: written.log,
                    records: written.records,
                    failure,
                    close_failure: None,
                })
            };
            let (end, released) = match cause {
                Cause::End => {
                    let (result, released) = state.finish();
                    // The end of the test case is a record too, which whoever is
                    // told of the run may have been the first to fail at.
                    let end = match state.failure.take() {
                        Some(failure) => failed(result, failure),
                        None => TestCaseEnd::Ended(result),
                    };
                    (end, released)
                }
                Cause::Stop => {
                    let asked_for = state
                        .observer
                        .as_mut()
                        .and_then(|observer| observer.stopped());
                    let (written, released) = state.leave();
                    let end = match asked_for {
                        Some(failure) => failed(written, failure),
                        None => TestCaseEnd::Stopped(StoppedRun {
                            stopped_at: at,
                            log: written.log,
                            records: written.records,
                        }),
                    };
                    (end, released)
                }
                Cause::Failure(failure) => {
                    let (written, released) = state.leave();
                    (failed(written, failure), released)
                }
            };
            (end, released, state.observer.take(), state.adapter.take())
        };
        drop(released);
        drop(observer);
        (end, adapter)
    }

    /// Runs the test case until it ends, `stop` is raised or the adapter fails,
    /// and answers which.
    fn drive(&self, stop: &Stop) -> Cause {
        // Before anything is done, not only before the first round: the start
        // of the MTC may already send to the system under test.
        if stop.is_stopped() {
            return Cause::Stop;
        }
        let started = lock(&self.run, MTC_NAME)
            .adapter
            .as_mut()
            .map(|adapter| adapter.start());
        if stop.is_stopped() {
            return Cause::Stop;
        }
        let clock = match started {
            Some(Ok(clock)) => clock,
            Some(Err(failure)) => return Cause::Failure(failure.into()),
            None => unreachable!("a run has its adapter until it is over"),
        };
        let mtc_type = {
            let mut state = lock(&self.run, MTC_NAME);
            if let Some(observer) = &mut state.observer {
                observer.started(clock);
            }
            state.trace(TestLogEvent::TestCaseStarted);
            state.configuration.mtc_type.clone()
        };
        create_entity(&self.run, MTC_NAME, &mtc_type);
        loop {
            // In this order ([`TestCaseEnd`]): a failure outranks the end of the
            // test case, and a test case that ended has its verdict, however
            // soon after it the stop was raised.
            let (failure, ended) = {
                let mut state = lock(&self.run, MTC_NAME);
                (state.failure.take(), state.ended())
            };
            if let Some(failure) = failure {
                return Cause::Failure(failure);
            }
            if ended {
                return Cause::End;
            }
            if stop.is_stopped() {
                return Cause::Stop;
            }
            round(&self.run, stop);
        }
    }
}
