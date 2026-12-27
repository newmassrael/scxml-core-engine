// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One exchange with one process: the manager's half of the protocol
//! (docs/adr/0247, D2, D5 and D13).

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::reader::{Asked, Conclusion, Left, Reader, NOT_STARTED};

/// How long a manager waits, and for what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
    /// For the program to say `hello`, and to answer a `describe` or a `check`.
    pub answer: Duration,
    /// For a test case to end, from its request on, before it is asked to stop.
    /// None where it may take as long as it does.
    pub run: Option<Duration>,
    /// For the run to end once it is asked to stop, and for the process to end once
    /// it has nothing more to say, before it is killed.
    pub grace: Duration,
}

/// What the manager hears of a program it started.
enum Event {
    /// A line of its output, without the line feed that ended it.
    Line(Vec<u8>),
    /// Its output is at its end, after these bytes that are no line.
    OutputEnds(Vec<u8>),
    /// The process has ended. It is not yet taken note of, so its number, which is
    /// that of its group, is still its own.
    Ends,
}

/// What the manager does when it has waited long enough.
#[derive(Clone, Copy)]
enum Then {
    /// Asks the run to stop.
    Stop,
    /// Kills the group, or gives up on the output where the process has ended.
    Kill,
}

/// The process of one exchange and what the manager does about it.
struct Exchange {
    process: Child,
    /// What is written on the input of the program, which a thread of its own
    /// writes: a program that does not read must not hold up its manager. None once
    /// the manager has closed its end.
    input: Option<Sender<Vec<u8>>>,
    patience: Patience,
    /// When the manager has waited long enough, and what it does then.
    due: Option<(Instant, Then)>,
}

/// Starts `command` with `--managed`, asks `request`, which is a request of the
/// kind `asked`, and concludes. `heard` is given every frame that stands where it
/// may, as it comes.
///
/// The standard error of the program is the one `command` has. It is for a person,
/// and it must be one that cannot fill, since a program that waits to write there
/// is a run that waits (docs/adr/0247, D11).
pub fn exchange(
    mut command: Command,
    asked: Asked,
    request: &Value,
    patience: Patience,
    heard: &mut dyn FnMut(&Value),
) -> Conclusion {
    command
        .arg("--managed")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let started = group::of_its_own(&mut command).and_then(|()| command.spawn());
    let mut process = match started {
        Ok(process) => process,
        Err(error) => {
            let program = command.get_program().to_string_lossy();
            return Conclusion::failed(NOT_STARTED, format!("{program}: {error}"));
        }
    };
    let events = listening_to(&mut process);
    let input = writing_to(&mut process);
    let exchange = Exchange {
        process,
        input: Some(input),
        patience,
        due: Some((Instant::now() + patience.answer, Then::Kill)),
    };
    exchange.held(asked, request, &events, heard)
}

/// A thread that reads the output of `process` and one that waits for its end. The
/// channel is short: a manager that is behind lets the pipe fill, and the program
/// has a buffer of its own for that (docs/adr/0247, D9).
fn listening_to(process: &mut Child) -> Receiver<Event> {
    let (says, events): (SyncSender<Event>, _) = mpsc::sync_channel(64);
    let mut output = BufReader::new(process.stdout.take().expect("the output is piped"));
    let lines = says.clone();
    thread::spawn(move || loop {
        let mut line = Vec::new();
        // An output that cannot be read is one that ends there.
        let _ = output.read_until(b'\n', &mut line);
        let event = match line.pop() {
            Some(b'\n') => Event::Line(line),
            last => {
                line.extend(last);
                Event::OutputEnds(line)
            }
        };
        let ends = matches!(event, Event::OutputEnds(_));
        // Nobody hears it where the manager has given up on this output.
        if lines.send(event).is_err() || ends {
            return;
        }
    });
    let number = process.id();
    thread::spawn(move || {
        group::wait_for_the_end_of(number);
        let _ = says.send(Event::Ends);
    });
    events
}

/// A thread that writes what it is sent on the input of `process`, and closes it
/// once nobody sends any more.
fn writing_to(process: &mut Child) -> Sender<Vec<u8>> {
    let mut input = process.stdin.take().expect("the input is piped");
    let (writes, lines) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        for line in lines {
            // A program that has gone reads nothing more, and how it went is what
            // the manager concludes from.
            if input.write_all(&line).and_then(|()| input.flush()).is_err() {
                return;
            }
        }
    });
    writes
}

impl Exchange {
    /// Holds the exchange to its end, and concludes.
    fn held(
        mut self,
        asked: Asked,
        request: &Value,
        events: &Receiver<Event>,
        heard: &mut dyn FnMut(&Value),
    ) -> Conclusion {
        let mut reader = Reader::new(asked);
        let mut is_asked = false;
        let mut is_killed = false;
        let mut output_ended = false;
        let mut left = None;
        while !(output_ended && left.is_some()) {
            match self.next(events) {
                Some(Event::Line(line)) => {
                    let was_done = reader.is_done();
                    if let Some(frame) = reader.line(&line) {
                        heard(&frame);
                    }
                    if reader.is_done() {
                        if !was_done {
                            self.lets_it_leave();
                        }
                    } else if reader.is_greeted() && !is_asked && !is_killed && left.is_none() {
                        is_asked = true;
                        self.write(request);
                        self.due = match asked {
                            Asked::Describe | Asked::Check => {
                                Some((Instant::now() + self.patience.answer, Then::Kill))
                            }
                            Asked::Run => {
                                let patience = self.patience.run;
                                patience.map(|patience| (Instant::now() + patience, Then::Stop))
                            }
                        };
                    }
                }
                Some(Event::OutputEnds(tail)) => {
                    output_ended = true;
                    let was_done = reader.is_done();
                    reader.tail(&tail);
                    if !was_done {
                        self.lets_it_leave();
                    }
                }
                Some(Event::Ends) => {
                    // The group first, while its number is held by the process that
                    // led it, and then the note that the process has ended: what the
                    // program started and did not end holds its links, and perhaps
                    // its output (docs/adr/0247, D13).
                    group::end(&self.process);
                    left = Some(self.process.wait().map_or(Left::Killed, Left::Ended));
                    self.lets_it_leave();
                }
                None => match self.due.take() {
                    Some((_, Then::Stop)) => {
                        self.write(&json!({ "request": "stop" }));
                        self.due = Some((Instant::now() + self.patience.grace, Then::Kill));
                    }
                    // The process has ended and something that left its group holds
                    // the output, or it is killed and does not end. Neither is
                    // waited for any longer.
                    Some((_, Then::Kill)) | None if is_killed || left.is_some() => break,
                    Some((_, Then::Kill)) | None => {
                        group::end(&self.process);
                        is_killed = true;
                        self.due = Some((Instant::now() + self.patience.grace, Then::Kill));
                    }
                },
            }
        }
        reader.conclude(left.unwrap_or(Left::Killed))
    }

    /// The next thing the manager hears, or none where it has waited long enough.
    fn next(&self, events: &Receiver<Event>) -> Option<Event> {
        let Some((at, _)) = self.due else {
            return events.recv().ok();
        };
        let left = at.saturating_duration_since(Instant::now());
        if left.is_zero() {
            // Though there is something to hear: a program that never stops writing
            // is one that is waited for as well.
            return None;
        }
        events.recv_timeout(left).ok()
    }

    /// Writes `request` on a line of its own.
    fn write(&self, request: &Value) {
        if let Some(input) = &self.input {
            // Nobody writes it where the program has gone, and then nobody reads it.
            let _ = input.send(format!("{request}\n").into_bytes());
        }
    }

    /// The manager has nothing more to say, which it says by closing its end, and
    /// the process has as long as the grace is to end. Its end stays open until
    /// then: the end of the input is a stop (docs/adr/0247, D5).
    fn lets_it_leave(&mut self) {
        self.input = None;
        self.due = Some((Instant::now() + self.patience.grace, Then::Kill));
    }
}

/// The process group of a program and all it starts (docs/adr/0247, D13).
#[cfg(unix)]
mod group {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    /// Has the process of `command` lead a group of its own.
    pub(super) fn of_its_own(command: &mut Command) -> io::Result<()> {
        command.process_group(0);
        Ok(())
    }

    /// Waits until the process `number`, a child of this one, has ended, and leaves
    /// it to be waited for, so that its number stays its own.
    pub(super) fn wait_for_the_end_of(number: u32) {
        loop {
            let mut info = std::mem::MaybeUninit::<libc::siginfo_t>::zeroed();
            // SAFETY: `info` is a place for one `siginfo_t` this call may write, and
            // nothing reads it after. `number` is a child nobody waits for before
            // this has returned.
            let waited = unsafe {
                libc::waitid(
                    libc::P_PID,
                    number,
                    info.as_mut_ptr(),
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            if waited == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                return;
            }
        }
    }

    /// Kills every process of the group `leader` leads. There may be none left but
    /// the leader itself, which has ended and is not yet waited for.
    pub(super) fn end(leader: &Child) {
        let Ok(number) = libc::pid_t::try_from(leader.id()) else {
            return;
        };
        // SAFETY: the call takes two numbers. The leader is not waited for yet, so
        // the number is still that of its group and of no other.
        unsafe { libc::kill(-number, libc::SIGKILL) };
    }
}

/// Where a system has no process groups, what stands for one is another thing (on
/// Windows a job object), and this example makes none. It starts nothing there: a
/// manager that cannot end what a program leaves behind has the next test case
/// find its link taken.
#[cfg(not(unix))]
mod group {
    use std::io;
    use std::process::{Child, Command};

    pub(super) fn of_its_own(_: &mut Command) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "this example ends a program with all it started on a POSIX system alone",
        ))
    }

    pub(super) fn wait_for_the_end_of(_: u32) {}

    pub(super) fn end(_: &Child) {}
}
