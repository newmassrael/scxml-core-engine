// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The frames of a run on their way to the test manager (docs/adr/0247, D9): a
//! queue the run puts them into and a thread that writes them, so that a manager
//! that reads slowly keeps no run on a real clock waiting.
//!
//! What waits is bounded in bytes. On a real clock a frame that finds no room
//! ends the run as a failure of the test system, and neither it nor any after it
//! is written: what the manager is given is the beginning of the run with no gap
//! in it. On a virtual clock the run waits for the room, which changes nothing of
//! it, until a stop is raised or the manager is gone.

use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use super::frame;
use crate::json::Value;
use crate::test::{Clock, FailureClass, RunFailure, Stop, StopCallback};

/// The kinds of frame the bound is of, each of which the `end` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A `record`.
    Record,
    /// A `crossing`.
    Crossing,
    /// An `unsent`.
    Unsent,
}

/// How many frames of each kind the manager is given, and how many it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counts {
    pub(super) records: u64,
    pub(super) crossings: u64,
    pub(super) unsent: u64,
    /// Those of any kind the run made and that are not written.
    pub(super) lost: u64,
}

/// What became of the stream of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Told {
    /// Whether `started` is in it.
    pub(super) started: bool,
    pub(super) counts: Counts,
}

/// A line that waits to be written.
struct Line {
    text: Vec<u8>,
    /// How much of the bound it takes up.
    bytes: usize,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Line>,
    /// How much of the bound is taken up: by the lines that wait and the one
    /// that is being written.
    taken: usize,
    /// The run waits for room: its clock is virtual.
    waits: bool,
    /// The stop of the run is raised, so nobody waits for room any more.
    stopped: bool,
    /// A frame found no room, so none after it is written.
    cut: bool,
    /// The manager is gone: its end of the output failed.
    unread: bool,
    /// The run is over: no frame comes any more.
    over: bool,
    started: bool,
    counts: Counts,
}

struct Shared {
    /// The most bytes of the counted frames that may wait.
    bound: usize,
    state: Mutex<State>,
    /// Notified as anything of the state changes.
    changed: Condvar,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change<'s>(&self, state: MutexGuard<'s, State>) -> MutexGuard<'s, State> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// The end of the queue the run puts its frames into.
pub(super) struct Outlet {
    shared: Arc<Shared>,
}

/// The end the thread writes from.
pub(super) struct Writing<W> {
    shared: Arc<Shared>,
    writer: JoinHandle<io::Result<W>>,
    on_stop: StopCallback,
}

/// The queue of a run that `stop` stops, in which `bound` bytes may wait to be
/// written to `output`.
pub(super) fn open<W>(output: W, bound: usize, stop: &Stop) -> (Outlet, Writing<W>)
where
    W: Write + Send + 'static,
{
    let shared = Arc::new(Shared {
        bound,
        state: Mutex::default(),
        changed: Condvar::new(),
    });
    let on_stop = stop.on_stop({
        let shared = Arc::clone(&shared);
        move || {
            shared.state().stopped = true;
            shared.changed.notify_all();
        }
    });
    let writer = thread::spawn({
        let (shared, stop) = (Arc::clone(&shared), stop.clone());
        move || write_out(&shared, output, &stop)
    });
    let writing = Writing {
        shared: Arc::clone(&shared),
        writer,
        on_stop,
    };
    (Outlet { shared }, writing)
}

impl Outlet {
    /// Hands over `started`, the first frame of a run, whose clock is `clock`. It
    /// is not counted in the bound: there is one of it, and nothing stands
    /// before it.
    pub(super) fn start(&self, clock: Clock, started: &Value) {
        let mut state = self.shared.state();
        state.waits = match clock {
            Clock::Virtual => true,
            Clock::Real { .. } => false,
        };
        state.started = true;
        state.waiting.push_back(Line {
            text: frame::line(started),
            bytes: 0,
        });
        drop(state);
        self.shared.changed.notify_all();
    }

    /// Hands over `said`, a frame of the kind `kind`. The first that finds no room
    /// is the failure of the run; it is lost, and so is each one after it. One
    /// that found none because the run is to end anyway, by a stop or without its
    /// manager, is lost and no failure.
    pub(super) fn tell(&self, kind: Kind, said: &Value) -> Result<(), RunFailure> {
        let text = frame::line(said);
        let bytes = text.len();
        let bound = self.shared.bound;
        let mut state = self.shared.state();
        let failure = loop {
            if state.cut || state.unread {
                break None;
            }
            if bytes > bound {
                break Some(format!(
                    "a frame of {bytes} bytes is longer than the {bound} bytes that may wait for \
                     the test manager to read them"
                ));
            }
            if state.taken <= bound - bytes {
                state.taken += bytes;
                state.waiting.push_back(Line { text, bytes });
                match kind {
                    Kind::Record => state.counts.records += 1,
                    Kind::Crossing => state.counts.crossings += 1,
                    Kind::Unsent => state.counts.unsent += 1,
                }
                drop(state);
                self.shared.changed.notify_all();
                return Ok(());
            }
            if !state.waits {
                break Some(format!(
                    "the test manager had not read the frames that wait, {} of the {bound} bytes \
                     that may, and a frame of {bytes} bytes found no room",
                    state.taken
                ));
            }
            if state.stopped {
                break None;
            }
            state = self.shared.change(state);
        };
        state.cut = true;
        state.counts.lost += 1;
        match failure {
            None => Ok(()),
            Some(detail) => Err(RunFailure {
                class: FailureClass::FramesNotTaken,
                system_port: None,
                detail,
            }),
        }
    }
}

impl<W> Writing<W> {
    /// The run is over: waits until every frame that waits is written, however
    /// long the manager takes to read them, and answers the output and what it
    /// was given; or how the output failed, which is that the manager is gone.
    pub(super) fn finish(self) -> io::Result<(W, Told)> {
        self.shared.state().over = true;
        self.shared.changed.notify_all();
        let written = self.writer.join().unwrap_or_else(|_| {
            Err(io::Error::other(
                "the thread that writes the frames panicked",
            ))
        });
        drop(self.on_stop);
        let state = self.shared.state();
        let told = Told {
            started: state.started,
            counts: state.counts,
        };
        Ok((written?, told))
    }
}

/// Writes the lines of `shared` to `output` as they come, each whole and at
/// once, until the run is over and none waits. Where the output fails the
/// manager is gone, and with it whoever would stop the run: `stop` is raised.
fn write_out<W: Write>(shared: &Shared, mut output: W, stop: &Stop) -> io::Result<W> {
    loop {
        let line = {
            let mut state = shared.state();
            loop {
                if let Some(line) = state.waiting.pop_front() {
                    break line;
                }
                if state.over {
                    return Ok(output);
                }
                state = shared.change(state);
            }
        };
        let written = output.write_all(&line.text).and_then(|()| output.flush());
        {
            let mut state = shared.state();
            state.taken -= line.bytes;
            state.unread = written.is_err();
        }
        shared.changed.notify_all();
        if let Err(error) = written {
            stop.stop();
            return Err(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// How long a test waits for what is to come before it says it did not.
    const AT_MOST: Duration = Duration::from_secs(30);

    /// An output that takes nothing until it is opened, and then a line a call.
    struct Shut {
        opened: mpsc::Receiver<()>,
        open: bool,
        written: Vec<String>,
    }

    impl Write for Shut {
        fn write(&mut self, line: &[u8]) -> io::Result<usize> {
            if !self.open {
                self.opened.recv_timeout(AT_MOST).expect("it is opened");
                self.open = true;
            }
            let line = String::from_utf8(line.to_vec()).expect("a line of text");
            self.written.push(line);
            Ok(self.written.last().map_or(0, String::len))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A shut output, and what opens it.
    fn shut() -> (mpsc::Sender<()>, Shut) {
        let (open, opened) = mpsc::channel();
        let output = Shut {
            opened,
            open: false,
            written: Vec::new(),
        };
        (open, output)
    }

    /// A frame of the text `text`, and the bytes of its line.
    fn of(text: &str) -> (Value, usize) {
        let frame = Value::Text(text.to_string());
        let bytes = frame::line(&frame).len();
        (frame, bytes)
    }

    fn lost(told: &Result<(), RunFailure>) -> bool {
        matches!(
            told,
            Err(RunFailure {
                class: FailureClass::FramesNotTaken,
                system_port: None,
                ..
            })
        )
    }

    /// What is handed over is written whole and in its order, a line a frame, and
    /// counted by its kind.
    #[test]
    fn what_is_told_is_written_in_its_order_and_counted() {
        let (outlet, writing) = open(Vec::new(), 100, &Stop::new());
        outlet.start(Clock::Real { utc_us: 1 }, &of("started").0);
        for (kind, text) in [
            (Kind::Record, "a"),
            (Kind::Crossing, "b"),
            (Kind::Record, "c"),
            (Kind::Unsent, "d"),
        ] {
            assert_eq!(outlet.tell(kind, &of(text).0), Ok(()));
        }
        let (output, told) = writing.finish().expect("a vector takes every line");
        assert_eq!(
            String::from_utf8(output).expect("lines of text"),
            "\"started\"\n\"a\"\n\"b\"\n\"c\"\n\"d\"\n"
        );
        let counts = Counts {
            records: 2,
            crossings: 1,
            unsent: 1,
            lost: 0,
        };
        let started = true;
        assert_eq!(told, Told { started, counts });
    }

    /// A run on a real clock waits for nobody: the first frame that finds no room
    /// is its failure, and neither it nor one after it is written, though one that
    /// is shorter would fit. The first frame of all is not of the bound.
    #[test]
    fn a_frame_that_finds_no_room_on_a_real_clock_ends_the_stream() {
        let (first, bytes) = of("the first");
        let (opens, output) = shut();
        let (outlet, writing) = open(output, bytes, &Stop::new());
        outlet.start(Clock::Real { utc_us: 1 }, &of("started").0);
        assert_eq!(outlet.tell(Kind::Record, &first), Ok(()));
        assert!(lost(&outlet.tell(Kind::Crossing, &of("x").0)));
        opens.send(()).expect("the writer waits");
        assert_eq!(outlet.tell(Kind::Record, &of("y").0), Ok(()));
        let (output, told) = writing.finish().expect("the output takes them");
        assert_eq!(output.written, ["\"started\"\n", "\"the first\"\n"]);
        let counts = Counts {
            records: 1,
            lost: 2,
            ..Counts::default()
        };
        assert_eq!(told.counts, counts);
    }

    /// A frame that is longer than all that may wait would wait for ever, so it is
    /// refused on either clock.
    #[test]
    fn a_frame_longer_than_the_bound_is_refused_on_either_clock() {
        for clock in [Clock::Virtual, Clock::Real { utc_us: 1 }] {
            let (frame, bytes) = of("longer");
            let (outlet, writing) = open(Vec::new(), bytes - 1, &Stop::new());
            outlet.start(clock, &of("started").0);
            assert!(lost(&outlet.tell(Kind::Record, &frame)), "{clock:?}");
            let (_, told) = writing.finish().expect("a vector takes every line");
            assert_eq!((told.counts.records, told.counts.lost), (0, 1), "{clock:?}");
        }
    }

    /// A run on a virtual clock that is told to a shut output, which has room for
    /// one frame and is given two, on a thread of its own; and what the second of
    /// them came to, when it has come to something.
    struct Waiting {
        opens: mpsc::Sender<()>,
        writing: Writing<Shut>,
        second: mpsc::Receiver<Result<(), RunFailure>>,
    }

    fn waiting(stop: &Stop) -> Waiting {
        let (first, bytes) = of("the first");
        let (opens, output) = shut();
        let (outlet, writing) = open(output, bytes, stop);
        outlet.start(Clock::Virtual, &of("started").0);
        assert_eq!(outlet.tell(Kind::Record, &first), Ok(()));
        let (says, second) = mpsc::channel();
        thread::spawn(move || {
            // Nobody may be there to hear it, where the test has failed.
            let _ = says.send(outlet.tell(Kind::Record, &of("the next").0));
        });
        // It has not come to anything while the output is shut. A thread that has
        // not run yet has not either, so this never fails for want of time.
        assert_eq!(
            second.recv_timeout(Duration::from_millis(50)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        Waiting {
            opens,
            writing,
            second,
        }
    }

    /// A run on a virtual clock waits for room, and then nothing is lost.
    #[test]
    fn a_run_on_a_virtual_clock_waits_for_room() {
        let run = waiting(&Stop::new());
        run.opens.send(()).expect("the writer waits");
        assert_eq!(run.second.recv_timeout(AT_MOST), Ok(Ok(())));
        let (output, told) = run.writing.finish().expect("the output takes them");
        assert_eq!(
            output.written,
            ["\"started\"\n", "\"the first\"\n", "\"the next\"\n"]
        );
        assert_eq!((told.counts.records, told.counts.lost), (2, 0));
    }

    /// The stop of the run ends its wait for room. The frame is lost and no failure
    /// is, since the run ends by the stop.
    #[test]
    fn a_stop_ends_the_wait_for_room() {
        let stop = Stop::new();
        let run = waiting(&stop);
        stop.stop();
        assert_eq!(run.second.recv_timeout(AT_MOST), Ok(Ok(())));
        run.opens.send(()).expect("the writer waits");
        let (output, told) = run.writing.finish().expect("the output takes them");
        assert_eq!(output.written, ["\"started\"\n", "\"the first\"\n"]);
        assert_eq!((told.counts.records, told.counts.lost), (1, 1));
    }

    /// The output of a manager that is gone.
    struct Gone;

    impl Write for Gone {
        fn write(&mut self, _line: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A manager that is gone is the end of the run: the stop is raised, a run that
    /// waits for room waits no more, and what the output answered is what the end
    /// of the writing says.
    #[test]
    fn a_manager_that_is_gone_stops_the_run() {
        let stop = Stop::new();
        let (raised, was_raised) = mpsc::channel();
        let _on_stop = stop.on_stop(move || raised.send(()).expect("the test waits"));
        let (frame, bytes) = of("a frame");
        let (outlet, writing) = open(Gone, bytes, &stop);
        outlet.start(Clock::Virtual, &of("started").0);
        for _ in 0..3 {
            assert_eq!(outlet.tell(Kind::Record, &frame), Ok(()));
        }
        assert_eq!(was_raised.recv_timeout(AT_MOST), Ok(()));
        let error = writing
            .finish()
            .map(|(_, told)| told)
            .expect_err("it is gone");
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
}
