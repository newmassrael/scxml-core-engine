// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The example of a test manager as a program: it runs the test cases of a suite's
//! program and prints how each ended.
//!
//! ```text
//! test_manager [--world <feature>,…] [--test-case <name>]… [--values <file>] [--traces <dir>]
//!              [--out <dir>] [--time-limit <seconds>] [--grace <seconds>] <program> [<argument>]…
//! ```
//!
//! It ends with status 0 where test cases ran and all of them passed, with 1 where
//! one did not, and with 2 where none could be run.

use std::io::{self, IsTerminal, Write};
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Duration;

use serde_json::{Map, Value};

use test_manager::campaign::{Campaign, Needed};
use test_manager::process::Patience;

const USAGE: &str = "usage: test_manager [--world <feature>,...] [--test-case <name>]... \
                     [--values <file>] [--traces <dir>] [--out <dir>] [--time-limit <seconds>] \
                     [--grace <seconds>] <program> [<argument>]...";

/// What the command line asks for.
#[derive(Debug, PartialEq)]
struct Options {
    world: Vec<String>,
    test_cases: Vec<String>,
    values: Option<PathBuf>,
    traces: Option<PathBuf>,
    directory: PathBuf,
    patience: Patience,
    /// The suite's program, and what is written before `--managed`: a program may be
    /// run through another, in a container or on another machine.
    program: Vec<String>,
}

fn main() -> ExitCode {
    let options = match Options::parse(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let report = match options.campaign() {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    print!("{report}");
    ExitCode::from(match (&report.not_run, report.passed()) {
        (None, true) => 0,
        (None, false) if !report.rows.is_empty() => 1,
        _ => 2,
    })
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = Options {
            world: Vec::new(),
            test_cases: Vec::new(),
            values: None,
            traces: None,
            directory: PathBuf::from("test-run"),
            patience: Patience {
                answer: Duration::from_secs(30),
                run: None,
                grace: Duration::from_secs(10),
            },
            program: Vec::new(),
        };
        let mut args = args.into_iter();
        while let Some(option) = args.next() {
            if !option.starts_with("--") {
                options.program = std::iter::once(option).chain(args).collect();
                return Ok(options);
            }
            let Some(value) = args.next() else {
                return Err(format!("{option} is given no value"));
            };
            let seconds = || {
                let seconds = value.parse::<NonZeroU64>();
                let seconds = seconds.map(|seconds| Duration::from_secs(seconds.get()));
                seconds.map_err(|_| format!("{option} is a whole number of seconds, 1 or more"))
            };
            match option.as_str() {
                "--world" => options.world.extend(value.split(',').map(str::to_string)),
                "--test-case" => options.test_cases.push(value),
                "--values" => options.values = Some(PathBuf::from(value)),
                "--traces" => options.traces = Some(PathBuf::from(value)),
                "--out" => options.directory = PathBuf::from(value),
                "--time-limit" => options.patience.run = Some(seconds()?),
                "--grace" => options.patience.grace = seconds()?,
                _ => return Err(format!("{option} is no option")),
            }
        }
        Err("no program is named".to_string())
    }

    fn campaign(self) -> io::Result<test_manager::report::Report> {
        let values = match &self.values {
            Some(path) => values(path)?,
            None => Map::new(),
        };
        let program = self.program;
        let campaign = Campaign {
            program: &|| {
                let mut command = Command::new(&program[0]);
                command.args(&program[1..]);
                command
            },
            world: self.world,
            test_cases: self.test_cases,
            values,
            traces: self.traces,
            directory: self.directory,
            patience: self.patience,
        };
        campaign.run(&mut asked)
    }
}

/// The values in the file `path`, a JSON object as the `parameters` of a request
/// are. They are never on the command line, where every process of the machine can
/// read them (docs/adr/0247, D4).
fn values(path: &Path) -> io::Result<Map<String, Value>> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    // The error of a reader may repeat what it read, which may be a secret.
    serde_json::from_str(&text).map_err(|error| {
        let (line, column) = (error.line(), error.column());
        let path = path.display();
        let why = format!("{path}: no JSON object of values, at line {line}, column {column}");
        io::Error::new(io::ErrorKind::InvalidData, why)
    })
}

/// Asks the person at the terminal for the value `needed`.
fn asked(needed: &Needed) -> io::Result<String> {
    if let Some(description) = needed.description {
        eprintln!("{description}");
    }
    let answered = || {
        eprint!("{} ({}): ", needed.name, needed.form);
        io::stderr().flush()?;
        read_line()
    };
    let line = if needed.is_secret && io::stdin().is_terminal() {
        // It is asked for once nothing typed is shown, so that whoever answers at
        // once is not seen to.
        let line = terminal::without_echo(answered);
        eprintln!();
        line?
    } else {
        answered()?
    };
    line.ok_or_else(|| {
        let why = format!("no value is given for {}", needed.name);
        io::Error::new(io::ErrorKind::UnexpectedEof, why)
    })
}

/// The next line of the standard input, or none at its end.
fn read_line() -> io::Result<Option<String>> {
    let mut line = String::new();
    let read = io::stdin().read_line(&mut line)?;
    let line = line.trim_end_matches(['\n', '\r']);
    Ok((read > 0).then(|| line.to_string()))
}

#[cfg(unix)]
mod terminal {
    use std::io;
    use std::mem::MaybeUninit;
    use std::ptr;
    use std::sync::OnceLock;

    use libc::{c_int, sigaction, sighandler_t, termios};

    /// What `read` reads, which the terminal of the standard input does not show as
    /// it is typed. The terminal is put back on every way out of this: a panic, and
    /// a signal that ends the program, which a person who presses Ctrl-C raises. A
    /// program that is killed (`SIGKILL`) has no way out to put it back on.
    pub(super) fn without_echo<T>(read: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let _hidden = Hidden::from_now()?;
        read()
    }

    /// The terminal as it was before this program changed it, where a signal finds
    /// it: a handler is told of nothing but the signal.
    static SHOWN: OnceLock<termios> = OnceLock::new();

    /// The signals that ask a program to end, and end one that does not handle them.
    const ENDING: [c_int; 4] = [libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM];

    /// A terminal that does not show what is typed, for as long as this lives.
    struct Hidden {
        shown: termios,
        /// What each signal did before.
        before: Vec<(c_int, sigaction)>,
    }

    impl Hidden {
        fn from_now() -> io::Result<Self> {
            let mut shown = MaybeUninit::<termios>::uninit();
            // SAFETY: `shown` is a place for one `termios`, which the call fills
            // where it answers 0.
            answered(unsafe { libc::tcgetattr(libc::STDIN_FILENO, shown.as_mut_ptr()) })?;
            // SAFETY: the call above answered 0.
            let shown = *SHOWN.get_or_init(|| unsafe { shown.assume_init() });
            // From here on a return, too, is by way of its end.
            let mut hidden = Hidden {
                shown,
                before: Vec::new(),
            };
            let put_back: extern "C" fn(c_int) = put_back;
            for signal in ENDING {
                hidden.on(signal, put_back as *const () as sighandler_t)?;
            }
            // Ctrl-Z does nothing while a secret is typed: a program that goes on
            // after it would find the terminal as the shell left it.
            hidden.on(libc::SIGTSTP, libc::SIG_IGN)?;
            let mut silent = shown;
            silent.c_lflag &= !libc::ECHO;
            set(&silent)?;
            Ok(hidden)
        }

        /// Has `signal` do `action`, once. One the program was started to ignore
        /// stays ignored.
        fn on(&mut self, signal: c_int, action: sighandler_t) -> io::Result<()> {
            let mut before = MaybeUninit::<sigaction>::uninit();
            // SAFETY: `before` is a place for one `sigaction`, which the call fills
            // where it answers 0. It changes nothing.
            answered(unsafe { sigaction(signal, ptr::null(), before.as_mut_ptr()) })?;
            // SAFETY: the call above answered 0.
            let before = unsafe { before.assume_init() };
            if before.sa_sigaction == libc::SIG_IGN {
                return Ok(());
            }
            // SAFETY: every member of a `sigaction` is a number, or an address that
            // may be none.
            let mut now = unsafe { MaybeUninit::<sigaction>::zeroed().assume_init() };
            now.sa_sigaction = action;
            now.sa_flags = libc::SA_RESETHAND;
            // SAFETY: `now` is a whole `sigaction`, whose handler calls nothing that a
            // handler may not. The mask is a member of it.
            answered(unsafe { libc::sigemptyset(&mut now.sa_mask) })?;
            // SAFETY: as above.
            answered(unsafe { sigaction(signal, &now, ptr::null_mut()) })?;
            self.before.push((signal, before));
            Ok(())
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            // Nothing is left to try where the terminal does not take what it had.
            let _ = set(&self.shown);
            for (signal, before) in &self.before {
                // SAFETY: `before` is what the system said the signal did.
                unsafe { sigaction(*signal, before, ptr::null_mut()) };
            }
        }
    }

    /// Puts the terminal back and lets `signal` do what it does to a program that
    /// does not handle it, so that a shell sees this one ended by it. The handler is
    /// taken off as it is called (`SA_RESETHAND`), and the signal raised here comes
    /// once it returns. Both calls are ones a handler may make.
    extern "C" fn put_back(signal: c_int) {
        if let Some(shown) = SHOWN.get() {
            let _ = set(shown);
        }
        // SAFETY: the call takes a number.
        unsafe { libc::raise(signal) };
    }

    /// Sets the terminal, once what is written is shown; what is typed and not read
    /// is dropped, so no part of a secret is left for the next one who reads.
    fn set(how: &termios) -> io::Result<()> {
        // SAFETY: `how` is a whole `termios`, which the call reads.
        answered(unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, how) })
    }

    /// The error of a call that did not answer 0.
    fn answered(answer: c_int) -> io::Result<()> {
        match answer {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

#[cfg(not(unix))]
mod terminal {
    use std::io;

    /// A secret is not asked for where it would be shown.
    pub(super) fn without_echo<T>(_: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "a secret is given in the file of --values on this system",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<Options, String> {
        Options::parse(args.iter().map(ToString::to_string))
    }

    /// Everything after the program is the program's own, an option of this name
    /// among it.
    #[test]
    fn a_command_line_is_read_up_to_the_program() {
        let options = parsed(&[
            "--world",
            "ptcs,removal",
            "--test-case",
            "one",
            "--test-case",
            "two",
            "--values",
            "v.json",
            "--traces",
            "t",
            "--out",
            "o",
            "--time-limit",
            "5",
            "--grace",
            "2",
            "run",
            "--world",
            "suite",
        ]);
        let expected = Options {
            world: vec!["ptcs".to_string(), "removal".to_string()],
            test_cases: vec!["one".to_string(), "two".to_string()],
            values: Some(PathBuf::from("v.json")),
            traces: Some(PathBuf::from("t")),
            directory: PathBuf::from("o"),
            patience: Patience {
                answer: Duration::from_secs(30),
                run: Some(Duration::from_secs(5)),
                grace: Duration::from_secs(2),
            },
            program: ["run", "--world", "suite"].map(str::to_string).to_vec(),
        };
        assert_eq!(options, Ok(expected));
        for (args, why) in [
            (vec![], "no program is named"),
            (vec!["--out"], "--out is given no value"),
            (vec!["--value", "job=7", "run"], "--value is no option"),
            (
                vec!["--grace", "0", "run"],
                "--grace is a whole number of seconds, 1 or more",
            ),
        ] {
            assert_eq!(parsed(&args), Err(why.to_string()));
        }
    }
}
