// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The example of a test manager with a program that does not do its part
//! (docs/adr/0247, D5, D7 and D13): each of these is a shell that stands for one.
//! Whatever it does, the exchange ends, and never as a verdict it did not have.

#![cfg(unix)]

use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use test_manager::process::{exchange, Patience};
use test_manager::reader::{self, Asked, Conclusion, Outcome};

/// Longer than any of these takes that is not waited for, on a busy machine too.
const LONG: Duration = Duration::from_secs(120);
/// How long a test waits for what does not come.
const SHORT: Duration = Duration::from_millis(300);

const PATIENT: Patience = Patience {
    answer: LONG,
    run: None,
    grace: LONG,
};

/// The exchange in which a test case passes, whose output a program here writes, or
/// a part of it.
fn passes() -> String {
    let path = "../../sce-build/tests/fixtures/test_run_exchanges/passes/stdout.jsonl";
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    path.to_str().expect("a path in text").to_string()
}

/// The program that is the shell script `script`, where `$frames` is the file of
/// [`passes`].
fn program(script: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", script]).env("frames", passes());
    command
}

/// What the manager concludes of the program that is the shell script `script`, and
/// the frames it heard.
fn concludes(
    script: &str,
    asked: Asked,
    request: &Value,
    patience: Patience,
) -> (Conclusion, Vec<Value>) {
    let mut frames = Vec::new();
    let heard = &mut |frame: &Value| frames.push(frame.clone());
    let conclusion = exchange(program(script), asked, request, patience, heard);
    (conclusion, frames)
}

fn ran(script: &str, patience: Patience) -> Conclusion {
    concludes(script, Asked::Run, &json!({ "request": "run" }), patience).0
}

/// The name of the failure `conclusion` is.
fn failure(conclusion: &Conclusion) -> &str {
    match &conclusion.outcome {
        Outcome::Failed(failure) => &failure.name,
        other => panic!("it is no failure: {other:?}"),
    }
}

/// A program that does its part: it says hello, reads the request, says how the test
/// case ran, and ends. The manager hears each frame of it and closes nothing before
/// the end is said, since the end of the input is a stop.
#[test]
fn a_program_that_does_its_part_is_believed() {
    let script = "test \"$0\" = --managed || exit 3; head -n 1 \"$frames\"; read -r request; \
                  test \"$request\" = '{\"request\":\"run\"}' || exit 4; \
                  tail -n +2 \"$frames\"; read -r nothing; test $? -ne 0";
    let request = json!({ "request": "run" });
    let (conclusion, frames) = concludes(script, Asked::Run, &request, PATIENT);
    assert!(conclusion.passed(), "{conclusion:?}");
    let written = std::fs::read_to_string(passes()).expect("the exchange is there");
    let written: Vec<Value> = written
        .lines()
        .map(|line| serde_json::from_str(line).expect("a frame is JSON"))
        .collect();
    assert_eq!(frames, written);
}

#[test]
fn a_program_that_is_not_there_is_not_started() {
    let command = Command::new("./no_such_program_is_there");
    let conclusion = exchange(command, Asked::Run, &json!({}), PATIENT, &mut |_| {});
    assert_eq!(failure(&conclusion), reader::NOT_STARTED);
}

/// A program that says nothing, and one that does not answer a request that asks
/// for no run, are waited for no longer than the manager is patient. The request is
/// longer than a pipe holds, so the manager would hang in its own writing.
#[test]
fn a_program_that_does_not_answer_is_killed() {
    let patience = Patience {
        answer: SHORT,
        ..PATIENT
    };
    let conclusion = ran("exec sleep 600", patience);
    assert_eq!(failure(&conclusion), reader::NO_HELLO);

    let patience = Patience {
        answer: Duration::from_secs(5),
        ..PATIENT
    };
    let script = "head -n 1 \"$frames\"; exec sleep 600";
    let request = json!({ "request": "check", "world": "x".repeat(1 << 20) });
    let (conclusion, _) = concludes(script, Asked::Check, &request, patience);
    assert_eq!(failure(&conclusion), reader::NO_END_FRAME);
}

/// A program that says a test case passed and does not leave has not ended by
/// itself, so its verdict is shown and not believed.
#[test]
fn a_program_that_does_not_leave_has_no_verdict() {
    let patience = Patience {
        grace: SHORT,
        ..PATIENT
    };
    let conclusion = ran("cat \"$frames\"; exec sleep 600", patience);
    assert_eq!(failure(&conclusion), reader::EXIT_DISAGREES);
    let unbelieved = conclusion.unbelieved.expect("it said how it ended");
    assert_eq!(unbelieved["verdict"], "pass");
}

/// A run that takes too long is asked to stop, and killed where it does not.
#[test]
fn a_run_that_does_not_stop_is_killed() {
    let directory = tempfile::tempdir().expect("a directory");
    let asked = directory.path().join("asked");
    let script = format!(
        "head -n 2 \"$frames\"; read -r run; read -r stop; echo \"$stop\" > '{}'; exec sleep 600",
        asked.display()
    );
    let patience = Patience {
        run: Some(SHORT),
        grace: Duration::from_secs(5),
        ..PATIENT
    };
    let conclusion = ran(&script, patience);
    assert_eq!(failure(&conclusion), reader::NO_END_FRAME);
    let asked = std::fs::read_to_string(asked).expect("the stop is read");
    assert_eq!(asked, "{\"request\":\"stop\"}\n");
}

/// A program that writes without end is one the manager stops waiting for as well,
/// whatever there is still to read.
#[test]
fn a_program_that_never_stops_writing_is_killed() {
    let patience = Patience {
        grace: SHORT,
        ..PATIENT
    };
    let conclusion = ran("while :; do echo no frame; done", patience);
    assert_eq!(failure(&conclusion), reader::NO_HELLO);
}

/// A program that died has no verdict, and a person is told how it did.
#[test]
fn a_program_that_dies_has_no_verdict() {
    let conclusion = ran("head -n 8 \"$frames\"; kill -KILL $$", PATIENT);
    let Outcome::Failed(failure) = conclusion.outcome else {
        panic!("{conclusion:?}");
    };
    assert_eq!(failure.name, reader::NO_END_FRAME);
    assert!(failure.detail.contains("signal"), "{}", failure.detail);
}

/// What the program started and left behind holds its output, and is ended with it,
/// so the manager waits for neither. A process that has left the group is out of
/// its reach, and is waited for no longer than the grace.
#[test]
fn a_child_left_behind_holds_nobody_up() {
    let begins = Instant::now();
    let conclusion = ran("sleep 600 & cat \"$frames\"", PATIENT);
    assert!(conclusion.passed(), "{conclusion:?}");
    assert!(
        begins.elapsed() < LONG,
        "the child is ended with its parent"
    );

    let patience = Patience {
        grace: Duration::from_secs(2),
        ..PATIENT
    };
    let mut command = program("cat \"$frames\"");
    // SAFETY: `leave_the_group` calls only what a child of a fork may.
    unsafe { command.pre_exec(leave_the_group) };
    let begins = Instant::now();
    let request = json!({ "request": "run" });
    let conclusion = exchange(command, Asked::Run, &request, patience, &mut |_| {});
    assert!(conclusion.passed(), "{conclusion:?}");
    let took = begins.elapsed();
    // A child that was still of the group would have been ended at once, and this
    // would have waited for nothing.
    assert!(took >= patience.grace, "it held the output: {took:?}");
    assert!(took < Duration::from_secs(50), "{took:?}");
}

/// Starts, from the process that is to be the program, a child that holds its output
/// for a minute in a session and so a group of its own. No tool does it: a system
/// need not have one (`setsid`), and the test would then hold nothing.
fn leave_the_group() -> io::Result<()> {
    // SAFETY: the calls are ones a child of a fork may make, and the texts end in the
    // zero they are read up to. A call that fails leaves no child, which the test
    // says.
    unsafe {
        match libc::fork() {
            -1 => Err(io::Error::last_os_error()),
            0 => {
                if libc::setsid() != -1 {
                    let name = c"sleep".as_ptr();
                    libc::execlp(name, name, c"60".as_ptr(), ptr::null::<libc::c_char>());
                }
                libc::_exit(1)
            }
            _ => Ok(()),
        }
    }
}
