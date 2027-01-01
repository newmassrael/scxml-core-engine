// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of a suite as a test manager runs it (docs/adr/0247): the use
//! `--managed` makes of the `main` of a generated suite ([`super::runner`]), the
//! protocol `sce-test-run.v1`.
//!
//! The program speaks first and the manager asks once. The program says `hello`
//! on its standard output, reads one request from its standard input, a
//! `describe`, a `check` or a `run`, and answers it with frames, the last of
//! which, `end`, says how the exchange ended. A `run` tells its records and what
//! crossed its system adapter as it makes them, and is stopped by a `stop` on
//! the standard input or by the end of it, which is also what a manager that
//! died leaves. The two forms are `schemas/sce-test-run-frame.v1.schema.json` and
//! `schemas/sce-test-run-request.v1.schema.json`.
//!
//! A process serves one exchange. It ends with status 0 where its `end` was
//! written whole, whatever that says, so the status is no verdict; with 2 where
//! there was no exchange, because the first line of the input was no request of
//! a protocol the program speaks or because the program serves no test manager on
//! this system (D11); and with 1 where it could not speak to the end, its manager
//! gone among the causes.

mod frame;
mod outlet;
mod request;
mod streams;

use std::collections::BTreeSet;
use std::io::{self, BufRead, BufReader, Write};
use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::thread;

use self::frame::Direction;
use self::outlet::{Counts, Kind, Outlet, Told};
use self::request::{NotRead, Request};
use super::clock::Clock;
use super::crossing::{Codecs, Crossing};
use super::failure::{AdapterFailure, FailureClass, RunFailure};
use super::module_parameters::{GivenValues, ModuleParameters};
use super::port::Instant;
use super::run::{caught, FailedRun, RunObserver, StoppedRun, TestCaseEnd};
use super::stop::Stop;
use super::suite::{played, Features, Suite};
use super::system_adapter::{AdapterFactory, SystemAdapter};
use super::test_log::TestLogRecord;
use super::trace::TraceMessage;
use crate::json::Value;

/// The name of the protocol a request and the frames of its answer are of.
pub const TEST_RUN_PROTOCOL: &str = "sce-test-run.v1";

/// The stability status of the frames' wire schema, pinned to the schema file's
/// own `x-sce-schema-status` by `the_schema_files_declare_their_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const TEST_RUN_FRAME_SCHEMA_STATUS: &str = "pre-release";

/// The stability status of the requests' wire schema, pinned as
/// [`TEST_RUN_FRAME_SCHEMA_STATUS`] is.
pub const TEST_RUN_REQUEST_SCHEMA_STATUS: &str = "pre-release";

/// The runtime a frame says it was written by, as the generator names it.
const TEST_RUN_BACKEND: &str = "rust";

/// The digest of the sources of this runtime and of the crates of SCE it links,
/// which a frame says it was written by, or `unavailable` where the build could
/// not read them (`sce_rust_runtime_digest::SOURCE_DIGEST`).
#[cfg(feature = "test-component")]
pub const TEST_RUN_RUNTIME_DIGEST: &str = sce_rust_runtime_digest::SOURCE_DIGEST;

/// The digest a build without the feature `test-component` states, which takes
/// none: no generated suite is built so, since the policy of its components asks
/// for that feature.
#[cfg(not(feature = "test-component"))]
pub const TEST_RUN_RUNTIME_DIGEST: &str = "unavailable";

/// The status of a program whose `end` was written whole.
const SAID: u8 = 0;
/// The status of a program that could not say how its exchange ended.
const UNSAID: u8 = 1;
/// The status of a program that had no exchange.
const NO_EXCHANGE: u8 = 2;

/// The program of `suite` for the test manager that started the process, against
/// the system adapters `adapters` makes, or none.
pub(super) fn main(suite: &Suite, adapters: Option<&AdapterFactory>) -> ExitCode {
    // Before any code of the suite or of the adapter runs.
    let taken = streams::take();
    ExitCode::from(served(taken, |input, output| {
        exchange(suite, adapters, BufReader::new(input), output)
    }))
}

/// The status of a program that holds `exchange` on the standard streams
/// `taken`. Where the system does not let them be moved it holds none and writes
/// nothing, so the manager reads an output with no `hello` and has no run whose
/// frames an adapter may have printed among (docs/adr/0247, D11).
fn served<I, O>(taken: io::Result<Option<(I, O)>>, exchange: impl FnOnce(I, O) -> u8) -> u8 {
    match taken {
        Ok(Some((input, output))) => exchange(input, output),
        Ok(None) => {
            eprintln!(
                "--managed: platform-unsupported: on this system the program cannot move its \
                 standard streams out of reach of a system adapter, whose output would stand \
                 among the frames"
            );
            NO_EXCHANGE
        }
        Err(error) => {
            eprintln!("the standard streams are not taken for the protocol: {error}");
            UNSAID
        }
    }
}

/// Writes `frame` to `output`.
fn say(output: &mut impl Write, frame: &Value) -> io::Result<()> {
    output.write_all(&frame::line(frame))?;
    output.flush()
}

/// Writes `frames`, the last of an exchange, to `output`; the status that says
/// whether that was done.
fn say_last(mut output: impl Write, frames: &[Value]) -> u8 {
    for frame in frames {
        if let Err(error) = say(&mut output, frame) {
            return unsaid(&error);
        }
    }
    SAID
}

/// The status of a program whose manager does not take what it says, as `error`
/// shows.
fn unsaid(error: &io::Error) -> u8 {
    eprintln!("a frame is not written, so the test manager is not told how this ended: {error}");
    UNSAID
}

/// The one exchange of a process: the requests of a manager on `input` and the
/// frames for it on `output`. The status of the process.
fn exchange<R, W>(
    suite: &Suite,
    adapters: Option<&AdapterFactory>,
    mut input: R,
    mut output: W,
) -> u8
where
    R: BufRead + Send + 'static,
    W: Write + Send + 'static,
{
    let Some(source_hash) = &suite.source_hash else {
        eprintln!(
            "the unit of the suite '{}' does not say which documents it was generated from, so no \
             test manager can be told which suite this is",
            suite.name
        );
        return UNSAID;
    };
    if let Err(error) = say(&mut output, &frame::hello(suite, source_hash)) {
        return unsaid(&error);
    }
    let mut line = Vec::new();
    if let Err(error) = input.read_until(b'\n', &mut line) {
        eprintln!("the request is not read: {error}");
        return NO_EXCHANGE;
    }
    let answer = match request::read(&line) {
        Ok(Request::Describe { world }) => caught(|| described(suite, &world)),
        Ok(Request::Check {
            world,
            test_cases,
            parameters,
        }) => caught(|| checked(suite, &world, &test_cases, &parameters)),
        Ok(Request::Run(asked)) => return run(suite, adapters, asked, input, output),
        Err(NotRead::Refused(refusals)) => Ok(vec![frame::refused(&refusals)]),
        Err(NotRead::NoProtocol(why)) => {
            eprintln!("{why}");
            return NO_EXCHANGE;
        }
    };
    say_last(
        output,
        &answer.unwrap_or_else(|fault| vec![frame::failed(&fault, None, &Counts::default())]),
    )
}

/// The answer of a `describe`.
fn described(suite: &Suite, world: &Features) -> Vec<Value> {
    match suite.judged_world(world) {
        Ok(()) => vec![frame::suite(suite, world), frame::described()],
        Err(refusals) => vec![frame::refused(&refusals)],
    }
}

/// The answer of a `check`.
fn checked(
    suite: &Suite,
    world: &Features,
    test_cases: &BTreeSet<String>,
    parameters: &GivenValues,
) -> Vec<Value> {
    vec![match suite.judged_for(world, test_cases, parameters) {
        Ok(_) => frame::accepted(),
        Err(refusals) => frame::refused(&refusals),
    }]
}

/// How a manager had a run stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StoppedBy {
    /// It wrote a `stop`.
    Request,
    /// Its end of the input is closed, or it is gone.
    EndOfInput,
}

impl StoppedBy {
    fn name(self) -> &'static str {
        match self {
            StoppedBy::Request => "request",
            StoppedBy::EndOfInput => "end-of-input",
        }
    }
}

/// What came after the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Stop(StoppedBy),
    /// A line that is no `stop`: what it asks for cannot be done.
    OtherLine,
}

/// The first thing that came after the request, which is why the stop of the run
/// is raised. It is said before the stop is, so whoever sees the stop raised and
/// finds nothing here knows that the manager did not raise it.
#[derive(Clone, Default)]
struct Hearing(Arc<OnceLock<Heard>>);

impl Hearing {
    fn heard(&self) -> Option<Heard> {
        self.0.get().copied()
    }

    /// How a run ended whose stop was raised: as the manager asked, or by the
    /// failure of the test system the stop was raised for.
    fn stopped(&self) -> Result<StoppedBy, RunFailure> {
        let (class, detail) = match self.heard() {
            Some(Heard::Stop(by)) => return Ok(by),
            Some(Heard::OtherLine) => (
                FailureClass::RequestBroken,
                "the line after the request is no stop",
            ),
            None => (
                FailureClass::Adapter(AdapterFailure::AdapterFailed),
                "the system adapter raised the stop of its run",
            ),
        };
        Err(RunFailure {
            class,
            system_port: None,
            detail: detail.to_string(),
        })
    }
}

/// Reads `input` beside a run, whose stop `stop` the first thing that comes on it
/// raises, the end of it among them (docs/adr/0247, D5).
fn listen<R: BufRead + Send + 'static>(mut input: R, stop: Stop, hearing: Hearing) {
    thread::spawn(move || {
        let mut line = Vec::new();
        let heard = match input.read_until(b'\n', &mut line) {
            // What has no line feed after it is no line: the input ended in it.
            Ok(_) if !line.ends_with(b"\n") => Heard::Stop(StoppedBy::EndOfInput),
            Ok(_) if request::is_stop(&line) => Heard::Stop(StoppedBy::Request),
            Ok(_) => Heard::OtherLine,
            Err(_) => Heard::Stop(StoppedBy::EndOfInput),
        };
        // The first and only word: nobody else says any.
        let _ = hearing.0.set(heard);
        stop.stop();
        // Whatever else is written changes nothing, and a manager that writes it
        // finds a reader and not a closed pipe.
        let _ = io::copy(&mut input, &mut io::sink());
    });
}

/// Tells the manager of a run as it goes.
struct Teller {
    outlet: Outlet,
    test_case: String,
    codecs: Codecs,
    hearing: Hearing,
}

impl Teller {
    fn crossed(
        &self,
        direction: Direction,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure> {
        let message = TraceMessage::crossed(at, system_port, crossing, &self.codecs);
        self.outlet
            .tell(Kind::Crossing, &frame::crossing(direction, &message))
    }
}

impl RunObserver for Teller {
    fn started(&mut self, clock: Clock) {
        self.outlet
            .start(clock, &frame::started(&self.test_case, clock));
    }

    fn recorded(&mut self, record: &TestLogRecord) -> Result<(), RunFailure> {
        self.outlet.tell(Kind::Record, &frame::record(record))
    }

    fn taken(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure> {
        self.crossed(Direction::Input, at, system_port, crossing)
    }

    fn sent(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure> {
        self.crossed(Direction::Output, at, system_port, crossing)
    }

    fn unsent(
        &mut self,
        at: Instant,
        system_port: &str,
        crossing: &Crossing,
    ) -> Result<(), RunFailure> {
        let message = TraceMessage::crossed(at, system_port, crossing, &self.codecs);
        self.outlet.tell(Kind::Unsent, &frame::unsent(&message))
    }

    fn stopped(&mut self) -> Option<RunFailure> {
        self.hearing.stopped().err()
    }
}

/// The answer of a `run`, and the status of the process.
fn run<R, W>(
    suite: &Suite,
    adapters: Option<&AdapterFactory>,
    asked: request::Run,
    input: R,
    output: W,
) -> u8
where
    R: BufRead + Send + 'static,
    W: Write + Send + 'static,
{
    let named = BTreeSet::from([asked.test_case.clone()]);
    let judged = caught(|| suite.judged_for(&asked.world, &named, &asked.parameters));
    let parameters = match judged {
        Ok(Ok(parameters)) => parameters,
        Ok(Err(refusals)) => return say_last(output, &[frame::refused(&refusals)]),
        Err(fault) => {
            return say_last(output, &[frame::failed(&fault, None, &Counts::default())]);
        }
    };
    let (stop, hearing) = (Stop::new(), Hearing::default());
    let (outlet, writing) = outlet::open(output, asked.buffer_bytes, &stop);
    listen(input, stop.clone(), hearing.clone());
    let end = caught(|| carried_out(suite, adapters, asked, parameters, outlet, &stop, &hearing))
        .unwrap_or_else(not_started);
    if let TestCaseEnd::Failed(run) = &end {
        if let Some(failure) = &run.close_failure {
            eprintln!("as the system adapter was closed: {failure}");
        }
    }
    match writing.finish() {
        Ok((output, told)) => say_last(output, &[ended(&end, &told, &hearing)]),
        Err(error) => unsaid(&error),
    }
}

/// The end of a run that failed by `failure` before its test case started.
fn not_started(failure: RunFailure) -> TestCaseEnd {
    TestCaseEnd::Failed(FailedRun::not_started(failure))
}

/// Runs what `asked` names with `parameters`, which are judged, and tells `outlet`
/// of it: against the player of its trace, or an adapter `adapters` makes.
fn carried_out(
    suite: &Suite,
    adapters: Option<&AdapterFactory>,
    asked: request::Run,
    parameters: ModuleParameters,
    outlet: Outlet,
    stop: &Stop,
    hearing: &Hearing,
) -> TestCaseEnd {
    let known = suite.test_cases(&asked.world);
    let execute = known
        .into_iter()
        .find(|execute| execute.test_case.name == asked.test_case)
        .unwrap_or_else(|| unreachable!("a run of a test case the suite does not have is refused"));
    let adapter: Box<dyn SystemAdapter> = match (asked.replay, adapters) {
        (Some(trace), _) => match played(suite, &execute.test_case, Ok(trace)) {
            Ok(player) => Box::new(player),
            Err(failure) => return not_started(failure),
        },
        (None, None) => {
            return not_started(RunFailure {
                class: FailureClass::AdapterMissing,
                system_port: None,
                detail: "this program was built with no system adapter, and the request holds no \
                         trace to replay"
                    .to_string(),
            })
        }
        (None, Some(make)) => match make(&execute.test_bed(&parameters, stop)) {
            Ok(adapter) => adapter,
            // What a wait the manager ended answered is no failure of the test
            // system, as it is none of an adapter's.
            Err(failure) => {
                return if stop.is_stopped() && hearing.heard().is_some() {
                    match hearing.stopped() {
                        Ok(_) => TestCaseEnd::Stopped(StoppedRun::not_started()),
                        Err(broken) => not_started(broken),
                    }
                } else {
                    not_started(failure.into())
                }
            }
        },
    };
    let teller = Teller {
        outlet,
        test_case: execute.test_case.name.clone(),
        codecs: execute.test_case.codecs,
        hearing: hearing.clone(),
    };
    execute
        .run_against(adapter, parameters)
        .told_to(Box::new(teller))
        .run_caught(stop)
}

/// The `end` of the run that ended as `end` says, of which the manager was told
/// `told`.
fn ended(end: &TestCaseEnd, told: &Told, hearing: &Hearing) -> Value {
    let counts = &told.counts;
    let at = |instant: Instant| told.started.then_some(instant);
    let cut_off = |instant: Instant| match hearing.stopped() {
        Ok(by) => frame::stopped(by.name(), at(instant), counts),
        Err(failure) => frame::failed(&failure, at(instant), counts),
    };
    match end {
        TestCaseEnd::Ended(result) if counts.lost == 0 => frame::verdict(result, counts),
        // The stop ended a wait for room, so the manager was not given all that
        // the verdict is of (docs/adr/0247, D9).
        TestCaseEnd::Ended(result) => cut_off(result.ended_at),
        TestCaseEnd::Stopped(run) => cut_off(run.stopped_at),
        TestCaseEnd::Failed(run) => frame::failed(&run.failure, at(run.failed_at), counts),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;
    use crate::json;
    use crate::test::{
        no_inputs, ComponentContext, ComponentMachine, Configuration, Endpoint, Execute, Message,
        ModuleParameter, ModuleParameterType, TestBed, TestCase, TestSystemFailure, Verdict,
    };

    /// How long a test waits for what is to come before it says it did not.
    const AT_MOST: Duration = Duration::from_secs(30);

    const FRAME: &str = include_str!("../../../../../schemas/sce-test-run-frame.v1.schema.json");
    const REQUEST: &str =
        include_str!("../../../../../schemas/sce-test-run-request.v1.schema.json");

    #[test]
    fn the_schema_files_declare_their_status() {
        for (schema, declared) in [
            (FRAME, TEST_RUN_FRAME_SCHEMA_STATUS),
            (REQUEST, TEST_RUN_REQUEST_SCHEMA_STATUS),
        ] {
            let schema = json::parse(schema).expect("the schema is JSON");
            assert_eq!(
                schema.member("x-sce-schema-status"),
                Some(&Value::Text(declared.to_string())),
                "x-sce-schema-status disagrees with the constant; SCE_WIRE_CONTRACTS.md \
                 requires one commit to move both: {:?}",
                schema.member("$id"),
            );
        }
        assert!(
            REQUEST.contains(&format!("\"const\": \"{TEST_RUN_PROTOCOL}\"")),
            "a request names the protocol the program speaks"
        );
    }

    // ── A manager in this process ───────────────────────────────────

    /// What the manager writes as the program reads it: a line when there is one,
    /// and the end once the manager writes no more.
    struct Input {
        lines: mpsc::Receiver<Vec<u8>>,
        read: io::Cursor<Vec<u8>>,
    }

    impl io::Read for Input {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            let held = self.fill_buf()?;
            let taken = held.len().min(into.len());
            into[..taken].copy_from_slice(&held[..taken]);
            self.consume(taken);
            Ok(taken)
        }
    }

    impl BufRead for Input {
        fn fill_buf(&mut self) -> io::Result<&[u8]> {
            if self.read.fill_buf()?.is_empty() {
                self.read = io::Cursor::new(self.lines.recv().unwrap_or_default());
            }
            self.read.fill_buf()
        }

        fn consume(&mut self, taken: usize) {
            self.read.consume(taken);
        }
    }

    /// What the program writes, a line a call, as the manager reads it.
    struct Output(mpsc::Sender<Vec<u8>>);

    impl Write for Output {
        fn write(&mut self, line: &[u8]) -> io::Result<usize> {
            match self.0.send(line.to_vec()) {
                Ok(()) => Ok(line.len()),
                Err(_) => Err(io::ErrorKind::BrokenPipe.into()),
            }
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// What makes the adapters of a program, or nothing where it has none.
    type Making =
        Option<Box<dyn Fn(&TestBed) -> Result<Box<dyn SystemAdapter>, TestSystemFailure> + Send>>;

    /// A manager, and the program it runs on a thread of this process.
    struct Manager {
        writes: mpsc::Sender<Vec<u8>>,
        reads: mpsc::Receiver<Vec<u8>>,
        program: thread::JoinHandle<u8>,
    }

    /// A manager that has started the program of `suite`, and has written
    /// `request`, a line, or nothing.
    fn manager(suite: Suite, adapters: Making, request: &str) -> Manager {
        let (writes, lines) = mpsc::channel();
        let (says, reads) = mpsc::channel();
        writes
            .send(request.as_bytes().to_vec())
            .expect("the program is there");
        let program = thread::spawn(move || {
            let input = Input {
                lines,
                read: io::Cursor::default(),
            };
            let adapters = adapters.as_deref().map(|make| make as &AdapterFactory);
            exchange(&suite, adapters, input, Output(says))
        });
        Manager {
            writes,
            reads,
            program,
        }
    }

    impl Manager {
        /// The next frame, or none once the program writes no more.
        fn frame(&self) -> Option<Value> {
            match self.reads.recv_timeout(AT_MOST) {
                Ok(line) => {
                    let line = String::from_utf8(line).expect("a line of text");
                    let text = line.strip_suffix('\n').expect("a whole line");
                    Some(json::parse(text).expect("a frame is JSON"))
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => None,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("the program says nothing more"),
            }
        }

        /// Every frame after `hello` to the end of the program, and its status.
        /// The input is held open until the program has ended.
        fn answer(self) -> (Vec<Value>, u8) {
            let mut frames: Vec<Value> = std::iter::from_fn(|| self.frame()).collect();
            let status = self.program.join().expect("the program does not panic");
            assert_eq!(kind(&frames.remove(0)), "hello");
            (frames, status)
        }
    }

    // ── What the frames say ─────────────────────────────────────────

    fn text<'v>(frame: &'v Value, path: &[&str]) -> &'v str {
        let held = path
            .iter()
            .try_fold(frame, |value, name| value.member(name));
        match held {
            Some(Value::Text(text)) => text,
            other => panic!("{path:?} is a text of {frame:?}: {other:?}"),
        }
    }

    fn kind(frame: &Value) -> &str {
        text(frame, &["kind"])
    }

    /// The frame in short: its kind, with what a `record` is of, which way a
    /// `crossing` went, and how an `end` says it ended.
    fn short(frame: &Value) -> String {
        match kind(frame) {
            "record" => format!("record {}", text(frame, &["record", "kind"])),
            "crossing" => format!("crossing {}", text(frame, &["direction"])),
            "end" => format!("end {}", text(frame, &["outcome"])),
            other => other.to_string(),
        }
    }

    fn shorts(frames: &[Value]) -> Vec<String> {
        frames.iter().map(short).collect()
    }

    /// The last frame of `frames`, in its one text.
    fn last(frames: &[Value]) -> String {
        json::write_canonical(frames.last().expect("a frame")).expect("a frame has one text")
    }

    // ── A suite, and what stands for its system under test ──────────

    fn message(event: &str) -> Message {
        Message::new(event, (), "empty", |_: &()| Value::Object(Vec::new()))
    }

    /// An MTC that asks as it starts and passes on the answer, or fails when none
    /// came in a second.
    #[derive(Default)]
    struct Asker {
        context: Option<ComponentContext>,
        ended: bool,
    }

    impl ComponentMachine for Asker {
        fn start(&mut self, context: ComponentContext) {
            context.send("p", message("ping"));
            context.start_timer("reply", 1_000_000);
            self.context = Some(context);
        }

        fn deliver_snapshot(&mut self) {
            let context = self.context.as_ref().expect("a started machine");
            if context.snapshot_present("p") {
                context.receive("p");
                context.stop_timer("reply");
                context.setverdict(Verdict::Pass, "");
            } else if context.timed_out("reply") {
                context.timeout("reply");
                context.setverdict(Verdict::Fail, "no answer in time");
            } else {
                return;
            }
            self.ended = true;
        }

        fn terminated(&self) -> bool {
            self.ended
        }
    }

    /// The `<sce:execute>` of a test case of the name `name`, whose MTC is an
    /// [`Asker`].
    fn asks(name: &str) -> Execute {
        let one = |id: &str| BTreeMap::from([("Asker".to_string(), vec![id.to_string()])]);
        Execute {
            test_case: TestCase {
                name: name.to_string(),
                description: None,
                configuration: Configuration {
                    mtc_type: "Asker".to_string(),
                    ports_of_type: one("p"),
                    timers_of_type: one("reply"),
                    capacities_of_type: BTreeMap::new(),
                    mappings: vec![(Endpoint::new("mtc", "p"), "sut".to_string())],
                    ..Configuration::default()
                },
                machines: Arc::new(|_: &str| {
                    Some(Box::<Asker>::default() as Box<dyn ComponentMachine>)
                }),
                module_parameters: Vec::new(),
                system_ports: Vec::new(),
                inputs: no_inputs,
                codecs: Codecs::NONE,
            },
            guard: None,
            selection: None,
            max_rounds: None,
        }
    }

    fn suite(executes: Vec<Execute>) -> Suite {
        Suite {
            name: "s".to_string(),
            version: None,
            source_hash: Some("0".repeat(64)),
            features: Vec::new(),
            module_parameters: Vec::new(),
            executes,
        }
    }

    const RUN: &str = "{\"protocol\":\"sce-test-run.v1\",\"request\":\"run\",\"world\":[],\
                       \"test_case\":\"asks\",\"parameters\":{}}\n";

    /// What a [`Standing`] adapter does.
    #[derive(Clone)]
    enum Does {
        /// Answers what it was sent half a second after it.
        Answers,
        /// Cannot send.
        LosesTheLink,
        /// Panics where it is asked for the next input.
        Panics,
        /// Panics as it is closed.
        PanicsAsItCloses,
        /// Waits for its stop where it is asked for the next input, and says that
        /// it does.
        Waits(mpsc::Sender<()>),
        /// Raises its stop itself, where it is asked for the next input.
        RaisesTheStop,
    }

    /// What stands for the system under test, on the virtual clock.
    struct Standing {
        does: Does,
        stop: Stop,
        answer_at: Option<Instant>,
    }

    impl SystemAdapter for Standing {
        fn start(&mut self) -> Result<Clock, TestSystemFailure> {
            Ok(Clock::Virtual)
        }

        fn send(
            &mut self,
            system_port: &str,
            _crossing: &Crossing,
            now: Instant,
        ) -> Result<(), TestSystemFailure> {
            if let Does::LosesTheLink = self.does {
                let lost = AdapterFailure::TestLinkUnavailable;
                return Err(TestSystemFailure::new(lost, "the link is gone").on(system_port));
            }
            self.answer_at = Some(now + 500_000);
            Ok(())
        }

        fn next_input(
            &mut self,
            _until: Option<Instant>,
        ) -> Result<Option<Instant>, TestSystemFailure> {
            match &self.does {
                Does::Panics => panic!("the adapter has no answer"),
                Does::Waits(waits) => {
                    let (raised, was_raised) = mpsc::channel();
                    let _on_stop = self.stop.on_stop(move || {
                        // The wait below hears it, and is over where it does not.
                        let _ = raised.send(());
                    });
                    waits.send(()).expect("the test waits for it");
                    was_raised
                        .recv_timeout(AT_MOST)
                        .expect("the stop is raised");
                    Ok(None)
                }
                Does::RaisesTheStop => {
                    self.stop.stop();
                    Ok(None)
                }
                Does::Answers | Does::LosesTheLink | Does::PanicsAsItCloses => Ok(self.answer_at),
            }
        }

        fn take_inputs_due(
            &mut self,
            now: Instant,
        ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
            let due = self.answer_at.take_if(|at| *at <= now);
            Ok(due
                .map(|_| ("sut".to_string(), Crossing::Value(message("pong"))))
                .into_iter()
                .collect())
        }

        fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
            match self.does {
                Does::PanicsAsItCloses => panic!("the adapter cannot let go"),
                Does::Answers
                | Does::LosesTheLink
                | Does::Panics
                | Does::Waits(_)
                | Does::RaisesTheStop => Ok(()),
            }
        }
    }

    fn standing(does: Does) -> Making {
        Some(Box::new(move |bed: &TestBed| {
            Ok(Box::new(Standing {
                does: does.clone(),
                stop: bed.stop.clone(),
                answer_at: None,
            }))
        }))
    }

    /// The answer to [`RUN`] of the program whose adapter does `does`.
    fn ran(does: Does) -> (Vec<Value>, u8) {
        manager(suite(vec![asks("asks")]), standing(does), RUN).answer()
    }

    // ── The cases ───────────────────────────────────────────────────

    /// A run is told as it goes: a message the adapter took directly after the
    /// record that it was sent, and an input as the run takes it, before any record
    /// of it. The end counts both.
    #[test]
    fn a_run_is_told_in_the_order_it_makes() {
        let (frames, status) = ran(Does::Answers);
        assert_eq!(status, SAID);
        assert_eq!(
            shorts(&frames),
            [
                "started",
                "record test-case-started",
                "record component-created",
                "record message-sent",
                "crossing output",
                "record timer-started",
                "crossing input",
                "record message-detected",
                "record message-received",
                "record timer-stopped",
                "record verdict-set",
                "record component-done",
                "record test-case-ended",
                "end verdict",
            ]
        );
        assert_eq!(
            last(&frames),
            "{\"crossings\":\"2\",\"kind\":\"end\",\"outcome\":\"verdict\",\"records\":\"10\",\
             \"verdict\":\"pass\"}"
        );
        assert_eq!(text(&frames[6], &["crossing", "at"]), "500000");
    }

    /// A message the adapter did not take has its frame where the crossing of it
    /// would stand, and is counted apart; the failure says where it arose.
    #[test]
    fn a_message_the_adapter_did_not_take_is_said_to_be_unsent() {
        let (frames, status) = ran(Does::LosesTheLink);
        assert_eq!(status, SAID);
        assert_eq!(
            shorts(&frames)[3..],
            [
                "record message-sent",
                "unsent",
                "record timer-started",
                "end failed"
            ]
        );
        assert_eq!(
            last(&frames),
            "{\"at\":\"0\",\"crossings\":\"0\",\
             \"failure\":{\"class\":\"test-link-unavailable\",\"detail\":\"the link is gone\",\
             \"system_port\":\"sut\"},\"kind\":\"end\",\"lost\":\"0\",\"outcome\":\"failed\",\
             \"records\":\"4\",\"unsent\":\"1\"}"
        );
    }

    /// The failure an `end` says, by its class and the words of it, and whether
    /// the test case had started by then.
    fn failure(frames: &[Value]) -> (&str, &str, bool) {
        let end = frames.last().expect("a frame");
        (
            text(end, &["failure", "class"]),
            text(end, &["failure", "detail"]),
            end.member("at").is_some(),
        )
    }

    /// A panic of the program is a failure of the test system, wherever it is: in
    /// the middle of a run, as the adapter closes, and as it is made, where no test
    /// case started.
    #[test]
    fn a_panic_is_a_fault_of_the_program() {
        let (frames, status) = ran(Does::Panics);
        let words = "the program stopped on a panic: the adapter has no answer";
        assert_eq!(status, SAID);
        assert_eq!(failure(&frames), ("program-fault", words, true));

        let (frames, status) = ran(Does::PanicsAsItCloses);
        let words = "the program stopped on a panic: the adapter cannot let go";
        assert_eq!(status, SAID);
        assert_eq!(failure(&frames), ("program-fault", words, true));
        assert_eq!(
            shorts(&frames)[frames.len() - 2..],
            ["record test-case-ended", "end failed"]
        );

        let makes: Making = Some(Box::new(|_: &TestBed| panic!("nothing is made")));
        let (frames, status) = manager(suite(vec![asks("asks")]), makes, RUN).answer();
        let words = "the program stopped on a panic: nothing is made";
        assert_eq!(status, SAID);
        assert_eq!(shorts(&frames), ["end failed"]);
        assert_eq!(failure(&frames), ("program-fault", words, false));
    }

    /// What the manager writes, or its end of the input that is closed, stops a run
    /// whose adapter waits, and says how the run ended. What the input ends in with
    /// no line feed after it is no line. One that is no stop is a failure of the
    /// test system, since what it asks for cannot be done.
    #[test]
    fn what_comes_after_the_request_ends_the_run() {
        let stopped_by = |written: &str, closes: bool| {
            let (waits, waiting) = mpsc::channel();
            let mut manager = manager(suite(vec![asks("asks")]), standing(Does::Waits(waits)), RUN);
            waiting.recv_timeout(AT_MOST).expect("the adapter waits");
            if !written.is_empty() {
                let written = written.as_bytes().to_vec();
                manager.writes.send(written).expect("the program listens");
            }
            if closes {
                manager.writes = mpsc::channel().0;
            }
            let (frames, status) = manager.answer();
            assert_eq!(status, SAID);
            last(&frames)
        };
        let said = |by: &str| {
            format!(
                "{{\"at\":\"0\",\"by\":\"{by}\",\"crossings\":\"1\",\"kind\":\"end\",\
                 \"lost\":\"0\",\"outcome\":\"stopped\",\"records\":\"4\"}}"
            )
        };
        let stop = "{\"request\":\"stop\"}";
        assert_eq!(stopped_by(&format!("{stop}\n"), false), said("request"));
        assert_eq!(stopped_by("", true), said("end-of-input"));
        assert_eq!(stopped_by(stop, true), said("end-of-input"));
        let other = stopped_by("{\"request\":\"describe\"}\n", false);
        assert!(other.contains("\"class\":\"request-broken\""), "{other}");
    }

    /// A stop nobody but the adapter raised is a failure of the adapter: the
    /// manager asked for no end.
    #[test]
    fn a_stop_the_adapter_raised_is_its_failure() {
        let (frames, status) = ran(Does::RaisesTheStop);
        let words = "the system adapter raised the stop of its run";
        assert_eq!(status, SAID);
        assert_eq!(failure(&frames), ("adapter-failed", words, true));
    }

    /// An adapter that cannot be made is the failure it answers with; a program
    /// that has none says so.
    #[test]
    fn a_run_with_no_adapter_does_not_start() {
        let makes: Making = Some(Box::new(|_: &TestBed| {
            let nobody = AdapterFailure::UpperTesterUnreachable;
            Err(TestSystemFailure::new(nobody, ""))
        }));
        let (frames, status) = manager(suite(vec![asks("asks")]), makes, RUN).answer();
        assert_eq!(status, SAID);
        assert_eq!(shorts(&frames), ["end failed"]);
        // No words of it: the frame then says the class again, since a detail is
        // never empty.
        let class = "upper-tester-unreachable";
        assert_eq!(failure(&frames), (class, class, false));

        let (frames, status) = manager(suite(vec![asks("asks")]), None, RUN).answer();
        assert_eq!(status, SAID);
        assert_eq!(failure(&frames).0, "adapter-missing");
        assert_eq!(shorts(&frames), ["end failed"]);
    }

    /// A manager that is gone in the middle of a run ends it, and the program says
    /// by its status that nobody was told how.
    #[test]
    fn a_program_whose_manager_is_gone_ends() {
        let (waits, waiting) = mpsc::channel();
        let Manager {
            writes,
            reads,
            program,
        } = manager(suite(vec![asks("asks")]), standing(Does::Waits(waits)), RUN);
        waiting.recv_timeout(AT_MOST).expect("the adapter waits");
        drop(reads);
        drop(writes);
        assert_eq!(program.join().expect("no panic"), UNSAID);
    }

    /// Where the first line is no request there is no exchange, and the status
    /// says so; the program had spoken first.
    #[test]
    fn a_first_line_that_is_no_request_is_answered_by_the_status() {
        for line in ["", "describe\n", "{\"protocol\":\"sce-test-run.v2\"}\n"] {
            let mut manager = manager(suite(vec![asks("asks")]), None, line);
            manager.writes = mpsc::channel().0;
            let (frames, status) = manager.answer();
            assert_eq!((frames, status), (Vec::new(), NO_EXCHANGE), "{line:?}");
        }
    }

    /// Where the standard streams cannot be moved the program holds no exchange,
    /// and where they were not moved though they can be it could say nothing: a
    /// manager tells the two apart by the status.
    #[test]
    fn a_program_that_cannot_move_its_streams_holds_no_exchange() {
        let said = |taken: io::Result<Option<(u8, u8)>>| {
            let mut held = None;
            let status = served(taken, |input, output| {
                held = Some((input, output));
                SAID
            });
            (status, held)
        };
        assert_eq!(said(Ok(Some((3, 4)))), (SAID, Some((3, 4))));
        assert_eq!(said(Ok(None)), (NO_EXCHANGE, None));
        assert_eq!(said(Err(io::ErrorKind::NotFound.into())), (UNSAID, None));
    }

    /// A program whose unit names no documents says nothing: a manager could not
    /// tell which suite it is.
    #[test]
    fn a_suite_that_does_not_say_its_documents_says_nothing() {
        let unnamed = Suite {
            source_hash: None,
            ..suite(vec![asks("asks")])
        };
        let manager = manager(unnamed, None, RUN);
        assert_eq!(manager.frame(), None);
        assert_eq!(manager.program.join().expect("no panic"), UNSAID);
    }

    /// The answer to a request whose members after its protocol are `members`.
    fn answered(suite: Suite, members: &str) -> Vec<Value> {
        let request = format!("{{\"protocol\":\"sce-test-run.v1\",{members}}}\n");
        let (frames, status) = manager(suite, None, &request).answer();
        assert_eq!(status, SAID);
        frames
    }

    /// A test case two `<sce:execute>` run is one test case, described by the one
    /// the world selects, which is the one a run is made by.
    #[test]
    fn a_test_case_is_described_once_as_the_world_selects_it() {
        let selected = Execute {
            guard: Some(7),
            max_rounds: None,
            ..asks("asks")
        };
        let not = Execute {
            guard: Some(5),
            max_rounds: None,
            selection: Some(|_| false),
            ..asks("asks")
        };
        let twice = suite(vec![not, selected, asks("asks")]);
        let frames = answered(twice, "\"request\":\"describe\",\"world\":[]");
        assert_eq!(shorts(&frames), ["suite", "end described"]);
        let Some(Value::Array(test_cases)) = frames[0].member("test_cases") else {
            panic!("a suite says its test cases: {frames:?}");
        };
        assert_eq!(test_cases.len(), 1);
        assert_eq!(text(&test_cases[0], &["guard_us"]), "7");
        assert_eq!(test_cases[0].member("selected"), Some(&Value::Bool(true)));
    }

    /// A `check` is of the test cases it names alone: a value another one reads is
    /// not missed. Everything that does not fit is refused at once, the world, then
    /// the test cases, then the values.
    #[test]
    fn a_check_is_of_the_test_cases_it_names() {
        let reads = |name: &str, id: &str| {
            let mut execute = asks(name);
            execute.test_case.module_parameters = vec![id.to_string()];
            execute
        };
        let checked = |world: &str, test_cases: &str| {
            let never = Execute {
                selection: Some(|_| false),
                ..asks("never")
            };
            let asked = Suite {
                module_parameters: vec![ModuleParameter {
                    id: "job".to_string(),
                    parameter_type: ModuleParameterType::Bool,
                    default: None,
                    description: None,
                    secret: false,
                }],
                ..suite(vec![reads("reads", "job"), asks("asks"), never])
            };
            let frames = answered(
                asked,
                &format!(
                    "\"request\":\"check\",\"world\":[{world}],\
                     \"test_cases\":[{test_cases}],\"parameters\":{{}}"
                ),
            );
            assert_eq!(frames.len(), 1);
            last(&frames)
        };
        assert_eq!(
            checked("", "\"asks\""),
            "{\"kind\":\"end\",\"outcome\":\"accepted\"}"
        );
        let refused = json::parse(&checked(
            "\"night\"",
            "\"none\",\"reads\",\"never\",\"asks\"",
        ))
        .expect("a frame is JSON");
        let Some(Value::Array(refusals)) = refused.member("refusals") else {
            panic!("it is refused: {refused:?}");
        };
        let said: Vec<[&str; 3]> = refusals
            .iter()
            .map(|refusal| ["subject", "name", "reason"].map(|name| text(refusal, &[name])))
            .collect();
        assert_eq!(
            said,
            [
                ["feature", "night", "unknown"],
                ["test-case", "never", "not-selected"],
                ["test-case", "none", "unknown"],
                ["module-parameter", "job", "missing"],
            ]
        );
    }
}
