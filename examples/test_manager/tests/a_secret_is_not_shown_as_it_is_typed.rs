// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of the example at a terminal, which a person types a secret at
//! (docs/adr/0247, D4 and D12). The terminal here is a pseudo terminal whose other
//! end the test has, and the suite's program is a shell that answers with the frames
//! of an exchange.
//!
//! It is of Linux alone, as the call that gives a process its terminal is.

#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{self, Read, Write};
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::ptr;
use std::sync::mpsc;
use std::time::Duration;

use tempfile::TempDir;

/// How long the program has before the test says that it hangs.
const AT_MOST: Duration = Duration::from_secs(60);

/// The program at a terminal, which has asked for the secret.
struct Asking {
    process: Child,
    errors: ChildStderr,
    /// The end of the terminal a person is at.
    person: File,
    /// The end the program is at, which keeps the terminal after it has gone.
    terminal: OwnedFd,
    _files: TempDir,
}

impl Asking {
    /// The program, started and at the point where it has asked for the value of
    /// `access_key`, the one secret of the suite, and was given every other.
    fn for_the_secret() -> Self {
        let exchange = "../../sce-build/tests/fixtures/test_run_exchanges";
        let exchange = Path::new(env!("CARGO_MANIFEST_DIR")).join(exchange);
        let described = exchange.join("describes_what_a_person_fills_in/stdout.jsonl");
        let files = tempfile::tempdir().expect("a directory");
        let values = files.path().join("values.json");
        std::fs::write(&values, "{\"device_address\":\"bench-3\"}").expect("it is written");
        let (person, terminal) = terminal();
        let at_the_terminal = terminal.try_clone().expect("a second handle of it");
        let mut command = Command::new(env!("CARGO_BIN_EXE_test_manager"));
        command
            .arg("--values")
            .arg(&values)
            .arg("--out")
            .arg(files.path().join("out"))
            // It describes the suite, and says nothing to the check after it.
            .args(["sh", "-c"])
            .arg(
                "case $(cat \"$frames.asked\" 2>/dev/null) in 1) exit 3;; esac; \
                  echo 1 > \"$frames.asked\"; cat \"$frames\"",
            )
            .env("frames", files.path().join("frames"))
            // Where one of the signals here leaves an image of the program.
            .current_dir(files.path())
            .stdin(at_the_terminal)
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        std::fs::copy(described, files.path().join("frames")).expect("the exchange is there");
        // SAFETY: `take_the_terminal` calls only what a child of a fork may.
        unsafe { command.pre_exec(take_the_terminal) };
        let mut process = command.spawn().expect("the program starts");
        let mut errors = process.stderr.take().expect("a piped error output");
        let mut said = String::new();
        while !said.ends_with("): ") {
            let mut byte = [0];
            let read = errors.read(&mut byte).expect("it can be read");
            assert_eq!(read, 1, "it asks for the secret: {said}");
            said.push(char::from(byte[0]));
        }
        assert!(said.contains("access_key"), "{said}");
        Asking {
            process,
            errors,
            person,
            terminal,
            _files: files,
        }
    }

    /// Whether the terminal shows what is typed at it.
    fn is_shown(&self) -> bool {
        let mut how = MaybeUninit::<libc::termios>::uninit();
        // SAFETY: `how` is a place for one `termios`, which the call fills where it
        // answers 0.
        let answer = unsafe { libc::tcgetattr(self.terminal.as_raw_fd(), how.as_mut_ptr()) };
        assert_eq!(answer, 0, "{}", io::Error::last_os_error());
        // SAFETY: the call above answered 0.
        unsafe { how.assume_init() }.c_lflag & libc::ECHO != 0
    }

    fn types(&mut self, keys: &[u8]) {
        self.person.write_all(keys).expect("the terminal is open");
    }

    /// How the program ended, and whether the terminal then shows what is typed.
    fn ended(mut self) -> (ExitStatus, bool) {
        let number = self.process.id();
        let (says, ends) = mpsc::channel();
        let waits = std::thread::spawn(move || {
            // Its error output is at its end when it has ended.
            let mut rest = Vec::new();
            let _ = self.errors.read_to_end(&mut rest);
            let status = self.process.wait().expect("it is a child of this");
            // Nobody hears it where the test has failed.
            let _ = says.send(status);
            self.is_shown()
        });
        let status = ends.recv_timeout(AT_MOST);
        if status.is_err() {
            signal(number, libc::SIGKILL);
        }
        let is_shown = waits.join().expect("the terminal can be asked");
        (status.expect("the program ends"), is_shown)
    }
}

/// Both ends of a new terminal: the person's, and the program's.
fn terminal() -> (File, OwnedFd) {
    let (mut person, mut program) = (-1, -1);
    // SAFETY: the first two are places for one number each, and the others may be
    // none.
    let answer = unsafe {
        libc::openpty(
            &mut person,
            &mut program,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
        )
    };
    assert_eq!(answer, 0, "{}", io::Error::last_os_error());
    // SAFETY: the call above opened both, and nothing else has them.
    unsafe { (File::from_raw_fd(person), OwnedFd::from_raw_fd(program)) }
}

/// The signals that end a program that does not handle them.
const ENDING: [libc::c_int; 4] = [libc::SIGINT, libc::SIGHUP, libc::SIGQUIT, libc::SIGTERM];

/// Has this process lead a session whose terminal is its standard input, which a
/// Ctrl-C at that terminal then reaches, and heed what ends a program. A test that
/// runs in the background may have been started to ignore some of it, and what it
/// starts would too.
fn take_the_terminal() -> io::Result<()> {
    for signal in ENDING {
        // SAFETY: the call takes two numbers.
        unsafe { libc::signal(signal, libc::SIG_DFL) };
    }
    // SAFETY: both calls take numbers.
    let answer = unsafe {
        match libc::setsid() {
            -1 => -1,
            _ => libc::ioctl(libc::STDIN_FILENO, libc::TIOCSCTTY, 0),
        }
    };
    match answer {
        -1 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

fn signal(number: u32, signal: libc::c_int) {
    let number = libc::pid_t::try_from(number).expect("a process has a number");
    // SAFETY: the call takes two numbers. The process is a child nobody has waited
    // for, so the number is its own.
    let answer = unsafe { libc::kill(number, signal) };
    assert_eq!(answer, 0, "{}", io::Error::last_os_error());
}

/// The terminal shows nothing from before the secret is asked for until it is typed,
/// and then shows what is typed again. Ctrl-Z does not stop the program in between.
#[test]
fn the_terminal_shows_again_once_the_secret_is_typed() {
    let mut asking = Asking::for_the_secret();
    assert!(!asking.is_shown(), "what is typed now is a secret");
    // Ctrl-Z, and the secret after it.
    asking.types(b"\x1a");
    asking.types(b"0A0B\n");
    let (status, is_shown) = asking.ended();
    // The program of the suite does not answer the check, so nothing was run.
    assert_eq!(status.code(), Some(2), "{status}");
    assert!(is_shown);
}

/// Whoever leaves in the middle of the secret, by Ctrl-C or by a signal that ends the
/// program, finds the terminal as it was, and the program ended by that signal.
#[test]
fn the_terminal_shows_again_however_the_program_is_ended() {
    let mut pressed = Asking::for_the_secret();
    assert!(!pressed.is_shown());
    // Half of the secret, and Ctrl-C.
    pressed.types(b"0A\x03");
    let (status, is_shown) = pressed.ended();
    assert_eq!(status.signal(), Some(libc::SIGINT), "{status}");
    assert!(is_shown, "after Ctrl-C");

    for ending in ENDING {
        let asking = Asking::for_the_secret();
        assert!(!asking.is_shown());
        signal(asking.process.id(), ending);
        let (status, is_shown) = asking.ended();
        assert_eq!(status.signal(), Some(ending), "{status}");
        assert!(is_shown, "after {status}");
    }
}
