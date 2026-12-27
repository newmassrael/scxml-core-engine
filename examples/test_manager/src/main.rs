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
    eprint!("{} ({}): ", needed.name, needed.form);
    io::stderr().flush()?;
    let hides = needed.is_secret && io::stdin().is_terminal();
    let line = if hides {
        let line = terminal::without_echo(read_line);
        eprintln!();
        line?
    } else {
        read_line()?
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

    /// What `read` reads, which the terminal of the standard input does not show as
    /// it is typed.
    pub(super) fn without_echo<T>(read: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let mut shown = MaybeUninit::<libc::termios>::uninit();
        // SAFETY: `shown` is a place for one `termios`, which the call fills where it
        // answers 0.
        if unsafe { libc::tcgetattr(libc::STDIN_FILENO, shown.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call above answered 0.
        let shown = unsafe { shown.assume_init() };
        let mut hidden = shown;
        hidden.c_lflag &= !libc::ECHO;
        set(&hidden)?;
        let read = read();
        set(&shown)?;
        read
    }

    fn set(how: &libc::termios) -> io::Result<()> {
        // SAFETY: `how` is a whole `termios`, which the call reads.
        match unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSAFLUSH, how) } {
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
