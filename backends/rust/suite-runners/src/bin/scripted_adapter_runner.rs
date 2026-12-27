// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of a generated suite linked with a system adapter
//! (docs/adr/0247, D1), which does what a script says: what an exchange of the
//! protocol `sce-test-run.v1` says its adapter does, or what a live link and a
//! process of its own do to a run. What starts it is
//! `tools/test-run/hold_exchanges.py`, for
//! `tests/a_suites_program_holds_the_exchanges_of_a_test_manager.rs`, and
//! `tests/the_example_of_a_manager_runs_a_suites_program.rs`. The C++ twin, which has the
//! same scripts, is `tests/integration/scripted_adapter_runner.cpp` of the repository.
//!
//! A command line has `--managed` alone, so the variable
//! `SCE_SCRIPTED_ADAPTER` names the script. The script says the suite too. Where
//! it opens a test link, `SCE_SCRIPTED_LINK` is the address it listens at.
//!
//! ```text
//! SCE_SCRIPTED_ADAPTER=<script> scripted_adapter_runner --managed
//! ```

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
#[cfg(unix)]
use std::process::Child;
use std::process::{Command, ExitCode};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use sce_rust_runtime::test::{
    runner, AdapterFailure, Clock, Crossing, Instant, RealClock, Stop, Suite, SystemAdapter,
    TestBed, TestCase, TestSystemFailure, Trace, TraceAdapter,
};
use sce_rust_scenarios::integration::static_datamodel::{
    answers_the_job, bench_suite, completes_in_time, job_suite, nested_case, nested_suite,
    runtime_suite,
};

/// The variable that names the script.
const SCRIPT: &str = "SCE_SCRIPTED_ADAPTER";

/// The variable that has the address the test link of a script listens at.
const LINK: &str = "SCE_SCRIPTED_LINK";

/// The longest a script waits for what ends it, so that a run nobody ends leaves
/// no process behind. The tests wait for less.
const AT_MOST: Duration = Duration::from_secs(150);

/// The trace of each test case a script answers as it was answered once.
const ANSWERS_THE_JOB: &str = include_str!(
    "../../../../../sce-build/tests/fixtures/test_profile/runtime/traces/answers_the_job.json"
);
const COMPLETES_IN_TIME: &str = include_str!(
    "../../../../../sce-build/tests/fixtures/test_profile/runs/job_suite/traces/completes_in_time.json"
);
const NESTED_CASE: &str = include_str!(
    "../../../../../sce-build/tests/fixtures/test_profile/runs/nested_suite/traces/nested_case.json"
);

type Adapter = Box<dyn SystemAdapter>;

fn main() -> ExitCode {
    let script = std::env::var(SCRIPT).unwrap_or_default();
    let Some((suite, adapters)) = script_of(&script) else {
        eprintln!("{SCRIPT} names no script: '{script}'");
        return ExitCode::from(2);
    };
    runner::main_with(&suite, std::env::args().skip(1), &*adapters)
}

/// What makes the adapter of a script.
type Making = Box<dyn Fn(&TestBed) -> Result<Adapter, TestSystemFailure>>;

/// The script `name`: the suite its program is of, and what makes its adapter.
fn script_of(name: &str) -> Option<(Suite, Making)> {
    let does =
        |does: fn(&TestBed) -> Scripted| -> Making { Box::new(move |bed| Ok(Box::new(does(bed)))) };
    Some(match name {
        "cannot_open_the_test_link" => (
            runtime_suite::suite(),
            Box::new(|_| {
                let taken = AdapterFailure::TestLinkUnavailable;
                Err(TestSystemFailure::new(taken, "the local address is in use").on("sut"))
            }),
        ),
        "does_not_reach_the_upper_tester" => (
            runtime_suite::suite(),
            Box::new(|_| {
                let nobody = AdapterFailure::UpperTesterUnreachable;
                let words = "no answer from the upper tester within 5 s";
                Err(TestSystemFailure::new(nobody, words))
            }),
        ),
        "cannot_send_in_the_middle_of_a_run" => (
            bench_suite::suite(),
            does(|bed| {
                let down = "the network interface of the link went down";
                Scripted::of(bed).taking(1, down)
            }),
        ),
        "fails_in_its_adapter" => (
            runtime_suite::suite(),
            does(|bed| {
                let forbidden = "the program has no permission to send on the interface";
                Scripted::of(bed).taking(0, forbidden)
            }),
        ),
        "is_not_read_fast_enough"
        | "is_stopped_by_a_request"
        | "is_stopped_by_the_end_of_its_input"
        | "is_written_a_line_that_is_no_stop" => (runtime_suite::suite(), does(Scripted::of)),
        "loses_its_recorder" => (
            runtime_suite::suite(),
            does(|bed| Scripted {
                closes: Err(TestSystemFailure::new(
                    AdapterFailure::RecorderFailed,
                    "the capture ended before it was written out",
                )),
                ..Scripted::of(bed).answering(ANSWERS_THE_JOB, &answers_the_job::test_case())
            }),
        ),
        "loses_the_upper_tester" => (
            job_suite::suite(),
            does(|bed| Scripted {
                then: Then::Fails(TestSystemFailure::new(
                    AdapterFailure::UpperTesterLost,
                    "the upper tester closed its connection",
                )),
                ..Scripted::of(bed).answering(COMPLETES_IN_TIME, &completes_in_time::test_case())
            }),
        ),
        "loses_what_it_was_to_observe" => (
            nested_suite::suite(),
            does(|bed| {
                let full = "the buffer of the capture was full and 12 messages were dropped";
                let incomplete = AdapterFailure::ObservationIncomplete;
                Scripted {
                    then: Then::Fails(TestSystemFailure::new(incomplete, full).on("sut")),
                    ..Scripted::of(bed).answering(NESTED_CASE, &nested_case::test_case())
                }
            }),
        ),
        "meets_a_fault_of_its_own" => (
            runtime_suite::suite(),
            does(|bed| Scripted {
                then: Then::Panics,
                ..Scripted::of(bed)
            }),
        ),
        "prints_and_starts_a_child" => (
            runtime_suite::suite(),
            does(|bed| {
                print_and_read();
                Scripted::of(bed).answering(ANSWERS_THE_JOB, &answers_the_job::test_case())
            }),
        ),
        "outlives_its_manager" => (
            runtime_suite::suite(),
            does(|bed| Scripted {
                then: Then::WaitsForItsStop,
                ..Scripted::of(bed)
            }),
        ),
        "does_not_hear_its_stop" => (
            runtime_suite::suite(),
            does(|bed| Scripted {
                then: Then::DoesNotHearItsStop,
                ..Scripted::of(bed)
            }),
        ),
        #[cfg(unix)]
        "crashes_with_a_child_on_its_link" => (
            runtime_suite::suite(),
            Box::new(|bed| {
                let link = opened_link()?;
                let child = left_on(&link);
                Ok(Box::new(Scripted {
                    then: Then::Crashes(child),
                    ..Scripted::of(bed)
                }))
            }),
        ),
        "opens_its_link" => (
            runtime_suite::suite(),
            Box::new(|bed| {
                opened_link()?;
                let scripted = Scripted::of(bed);
                let answers = scripted.answering(ANSWERS_THE_JOB, &answers_the_job::test_case());
                Ok(Box::new(answers))
            }),
        ),
        "hears_an_answer_on_a_thread" => (runtime_suite::suite(), Box::new(hearing)),
        "is_refused_before_the_test_case" => (
            runtime_suite::suite(),
            Box::new(|_| match TcpStream::connect(nobody_listens()) {
                Ok(_) => panic!("nobody listens there"),
                Err(refused) => {
                    let unavailable = AdapterFailure::TestLinkUnavailable;
                    Err(TestSystemFailure::new(unavailable, refused.to_string()).on("sut"))
                }
            }),
        ),
        "is_refused_in_the_middle_of_a_run" => (
            runtime_suite::suite(),
            Box::new(|bed| {
                Ok(Box::new(Link {
                    peer: nobody_listens(),
                    stream: None,
                    silence: Scripted::of(bed),
                }))
            }),
        ),
        "sends_to_a_link_its_peer_has_closed" => {
            (runtime_suite::suite(), Box::new(closed_by_its_peer))
        }
        _ => return None,
    })
}

/// An adapter that takes what it is sent and does what its script says.
struct Scripted {
    clock: RealClock,
    stop: Stop,
    /// How many messages it takes, and the failure the next one meets; none
    /// where it takes them all.
    takes: Option<(usize, TestSystemFailure)>,
    /// What it hands the run, each at its instant.
    inputs: Option<TraceAdapter>,
    /// What it does once it has handed the run all of that.
    then: Then,
    /// What it answers as it closes.
    closes: Result<(), TestSystemFailure>,
}

enum Then {
    /// Has nothing more for the run, and says so when the instant it is asked
    /// for has come or the run is stopped.
    IsSilent,
    /// Answers its next wait with a failure.
    Fails(TestSystemFailure),
    /// Panics in its next wait.
    Panics,
    /// Leaves its wait by the stop of its run alone.
    WaitsForItsStop,
    /// Waits as one that hears no stop.
    DoesNotHearItsStop,
    /// Ends its program as a fault of the machine does, with nothing said, and
    /// leaves the child behind.
    #[cfg(unix)]
    Crashes(Child),
}

impl Scripted {
    /// One that takes everything and never answers.
    fn of(bed: &TestBed) -> Self {
        Scripted {
            clock: RealClock::start(),
            stop: bed.stop.clone(),
            takes: None,
            inputs: None,
            then: Then::IsSilent,
            closes: Ok(()),
        }
    }

    /// This one, whose link fails with `words` once it has taken `count`
    /// messages.
    fn taking(self, count: usize, words: &str) -> Self {
        let failure = TestSystemFailure::new(AdapterFailure::AdapterFailed, words).on("sut");
        Scripted {
            takes: Some((count, failure)),
            ..self
        }
    }

    /// This one, which hands the run the first input of `trace`, a trace of
    /// `test_case`.
    fn answering(self, trace: &str, test_case: &TestCase) -> Self {
        let mut trace = Trace::parse(trace).expect("a trace of the corpus");
        trace.inputs.truncate(1);
        let inputs = TraceAdapter::replaying(&trace, test_case.inputs);
        let inputs = inputs.expect("the trace is one of the test case");
        Scripted {
            inputs: Some(inputs),
            ..self
        }
    }

    /// Waits until `at` has come, or for as long as a script may, and no longer
    /// than until the run is stopped.
    fn wait_until(&self, at: Option<Instant>) {
        let (raises, raised) = mpsc::channel();
        let _on_stop = self.stop.on_stop(move || {
            // Nobody waits any more where the instant came as the stop was raised.
            let _ = raises.send(());
        });
        let left = at.map_or(AT_MOST, |at| self.clock.left_until(at));
        // By the time and by the stop alike, the wait is over.
        let _ = raised.recv_timeout(left);
    }
}

impl SystemAdapter for Scripted {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        self.clock = RealClock::start();
        Ok(self.clock.clock())
    }

    fn send(
        &mut self,
        _system_port: &str,
        _crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        match &mut self.takes {
            None => Ok(()),
            Some((0, failure)) => Err(failure.clone()),
            Some((left, _)) => {
                *left -= 1;
                Ok(())
            }
        }
    }

    fn next_input(&mut self, until: Option<Instant>) -> Result<Option<Instant>, TestSystemFailure> {
        if let Some(inputs) = &mut self.inputs {
            if let Some(at) = inputs.next_input(until)? {
                self.wait_until(Some(at));
                return Ok(Some(at));
            }
        }
        match &self.then {
            Then::IsSilent => self.wait_until(until),
            Then::Fails(failure) => return Err(failure.clone()),
            Then::Panics => panic!("index out of range"),
            Then::WaitsForItsStop => self.wait_until(None),
            Then::DoesNotHearItsStop => thread::sleep(AT_MOST),
            #[cfg(unix)]
            Then::Crashes(child) => {
                eprintln!("the child {} is left behind", child.id());
                std::process::abort()
            }
        }
        Ok(None)
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        match &mut self.inputs {
            Some(inputs) => inputs.take_inputs_due(now),
            None => Ok(Vec::new()),
        }
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        self.closes
    }
}

/// Prints on the standard output and reads the standard input to its end, itself
/// and by a child, which has the two its parent has.
fn print_and_read() {
    println!("the adapter prints");
    let mut read = Vec::new();
    std::io::stdin()
        .read_to_end(&mut read)
        .expect("the standard input can be read");
    println!("the adapter read {} bytes", read.len());
    let status = Command::new("sh")
        .args([
            "-c",
            "echo 'a child prints'; cat; echo 'a child read to the end'",
        ])
        .status()
        .expect("a shell starts");
    assert!(status.success(), "{status}");
}

/// A message the system under test sent, on its system port, with the instant it
/// arrived at.
type Arrival = (Instant, String, Crossing);

/// An adapter whose link has a thread that receives, as one of a real link has:
/// the thread stamps what arrives with the clock of the run, and the adapter
/// waits for it.
struct Hearing {
    clock: RealClock,
    stop: Stop,
    /// The answer to the job, handed to the thread that stands for the link.
    answer: Option<(String, Crossing)>,
    /// What the thread says: an arrival, or none, since the run is stopped.
    heard: mpsc::Receiver<Option<Arrival>>,
    says: mpsc::Sender<Option<Arrival>>,
    /// What the run is told of and has not taken.
    arrived: Option<Arrival>,
}

/// How long the system under test takes to answer, on the clock of the machine.
const ANSWERS_AFTER: Duration = Duration::from_millis(30);

fn hearing(bed: &TestBed) -> Result<Adapter, TestSystemFailure> {
    let trace = Trace::parse(ANSWERS_THE_JOB).expect("a trace of the corpus");
    let input = &trace.inputs[0];
    let read = answers_the_job::test_case().inputs;
    let answer = read(&input.port, &input.message_type, &input.payload);
    let answer = answer.expect("the trace is one of the test case");
    let (says, heard) = mpsc::channel();
    Ok(Box::new(Hearing {
        clock: RealClock::start(),
        stop: bed.stop.clone(),
        answer: Some((input.port.clone(), answer)),
        heard,
        says,
        arrived: None,
    }))
}

impl SystemAdapter for Hearing {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        self.clock = RealClock::start();
        Ok(self.clock.clock())
    }

    fn send(
        &mut self,
        _system_port: &str,
        _crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        let (port, answer) = self.answer.take().expect("one job is asked for");
        let (clock, says) = (self.clock, self.says.clone());
        thread::spawn(move || {
            thread::sleep(ANSWERS_AFTER);
            // The run may be over, and then nobody hears it.
            let _ = says.send(Some((clock.now(), port, answer)));
        });
        Ok(())
    }

    fn next_input(&mut self, until: Option<Instant>) -> Result<Option<Instant>, TestSystemFailure> {
        let stopped = self.says.clone();
        let _on_stop = self.stop.on_stop(move || {
            let _ = stopped.send(None);
        });
        let left = until.map_or(AT_MOST, |at| self.clock.left_until(at));
        self.arrived = self.heard.recv_timeout(left).ok().flatten();
        Ok(self.arrived.as_ref().map(|(at, _, _)| *at))
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        let due = self.arrived.take_if(|(at, _, _)| *at <= now);
        Ok(due
            .map(|(at, port, crossing)| {
                // For the test, which holds the instant of the crossing to it.
                eprintln!("arrived at {at}");
                (port, crossing)
            })
            .into_iter()
            .collect())
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}

/// The test link of a script, which listens at the address of [`LINK`].
fn opened_link() -> Result<TcpListener, TestSystemFailure> {
    let address = std::env::var(LINK).expect("the address of the link is given");
    TcpListener::bind(address).map_err(|error| {
        let unavailable = AdapterFailure::TestLinkUnavailable;
        TestSystemFailure::new(unavailable, error.to_string()).on("sut")
    })
}

/// A child that has `link` open and does not end by itself, as a tool an
/// adapter starts to serve a link does where nobody ends it.
#[cfg(unix)]
fn left_on(link: &TcpListener) -> Child {
    let link = link.try_clone().expect("a second handle of the link");
    Command::new("sleep")
        .arg(AT_MOST.as_secs().to_string())
        .stdin(std::os::fd::OwnedFd::from(link))
        .spawn()
        .expect("a child starts")
}

/// An address of this machine nobody listens at: one a listener has just let go
/// of.
fn nobody_listens() -> SocketAddr {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    listener.local_addr().expect("a bound address")
}

/// An adapter whose link is a TCP connection, to a peer that never answers.
struct Link {
    peer: SocketAddr,
    /// None before it is opened, which the first message does.
    stream: Option<TcpStream>,
    silence: Scripted,
}

/// An adapter with an open link whose peer has closed its end, of which the
/// machine has heard.
fn closed_by_its_peer(bed: &TestBed) -> Result<Adapter, TestSystemFailure> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a free port");
    let peer = listener.local_addr().expect("a bound address");
    let mut stream = TcpStream::connect(peer).expect("the peer listens");
    let (accepted, _) = listener.accept().expect("the link is opened");
    drop((accepted, listener));
    let read = stream.read(&mut [0]).expect("the end of the peer is read");
    assert_eq!(read, 0, "the peer wrote nothing");
    // The first octets after it draw the refusal of the peer's machine, which the
    // next ones meet.
    while stream.write_all(b"is anybody there?").is_ok() {
        thread::yield_now();
    }
    Ok(Box::new(Link {
        peer,
        stream: Some(stream),
        silence: Scripted::of(bed),
    }))
}

impl SystemAdapter for Link {
    fn start(&mut self) -> Result<Clock, TestSystemFailure> {
        self.silence.start()
    }

    /// What the system under test does to the link is its behaviour: the message
    /// is taken, whether it is refused or its end is closed (docs/adr/0247, D6).
    /// Every other error is the test bed's.
    fn send(
        &mut self,
        system_port: &str,
        _crossing: &Crossing,
        _now: Instant,
    ) -> Result<(), TestSystemFailure> {
        let sent = match &mut self.stream {
            Some(stream) => stream.write_all(b"a job"),
            None => TcpStream::connect(self.peer).and_then(|mut stream| {
                stream.write_all(b"a job")?;
                self.stream = Some(stream);
                Ok(())
            }),
        };
        match sent.map_err(|error| (error.kind(), error)) {
            Ok(()) => panic!("this peer takes nothing"),
            Err((
                ErrorKind::ConnectionRefused
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::BrokenPipe,
                error,
            )) => {
                // For the test, which holds the script to have met the peer's end.
                eprintln!("the peer took nothing: {error}");
                Ok(())
            }
            Err((_, error)) => {
                let failed = AdapterFailure::AdapterFailed;
                Err(TestSystemFailure::new(failed, error.to_string()).on(system_port))
            }
        }
    }

    fn next_input(&mut self, until: Option<Instant>) -> Result<Option<Instant>, TestSystemFailure> {
        self.silence.next_input(until)
    }

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure> {
        self.silence.take_inputs_due(now)
    }

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure> {
        Ok(())
    }
}
