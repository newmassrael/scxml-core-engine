// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of a generated suite, which has two uses (docs/adr/0247, D1).
//!
//! The unit of a suite generates the program's `main` (`<suite>::main`), which
//! hands [`main`] the suite's tables; a crate makes it a program with a one-line
//! binary target. Whoever builds a program against a real system writes that line
//! with [`main_with`] in its place, which takes what makes the system adapter of a
//! test case:
//!
//! ```text
//! fn main() -> std::process::ExitCode {
//!     runner::main_with(&<suite>::suite(), std::env::args().skip(1), &|bed| make(bed))
//! }
//! ```
//!
//! `--managed`, alone on the command line, is the protocol `sce-test-run.v1`: a
//! test manager starts a process for each test case it runs, asks on its standard
//! input and reads on its standard output, and gives the values of the suite's
//! module parameters there, where no other process of the machine can read them.
//! Where the program cannot move its standard streams out of reach of a system
//! adapter, on a system that is no POSIX one, it refuses: it writes no frame, says
//! `platform-unsupported` on its standard error and ends with status 2.
//!
//! Any other command line is the lane's (docs/SCE_TTCN3_LANE.md §4, §10.5), which
//! takes no system adapter: the program runs every test case a world selects
//! against its recorded input trace and writes each one's canonical test log. That
//! command line is the same on every backend:
//!
//! ```text
//! <runner> --trace-dir <dir> --log-dir <dir> [--record-dir <dir>] [--world <feature>,…] [--module-parameter <id>=<value>]…
//! ```
//!
//! - `--trace-dir`: the directory of the traces, `<test case>.json` each
//!   (`schemas/sce-test-trace.v1.schema.json`);
//! - `--log-dir`: the directory the logs are written to, `<test case>.log.json`
//!   each, the canonical test log's text with nothing after it
//!   (`schemas/sce-test-log.v1.schema.json`), made where it is missing;
//! - `--record-dir`: the directory the records are written to, `<test case>.json`
//!   each, the canonical text of the trace of what crossed the system adapter
//!   of the run, its `outputs` given, with nothing after it (docs/adr/0102,
//!   section 3), made where it is missing; none is written where it is not
//!   given, nor for a test case whose trace was not played;
//! - `--world`: the features the world enables, by name, separated by commas,
//!   each with every feature it requires; none where it is not given (ADR 0057
//!   §2);
//! - `--module-parameter`: a module parameter's value in place of its default,
//!   written as `<sce:module-parameter value>` writes a literal of its type
//!   (docs/SCE_TEST_PROFILE.md §11.4, §11.8); repeated, one per parameter.
//!
//! Each test case run prints `<test case> <verdict>` on its own line. A test
//! case whose trace is missing or refused has no verdict: the test system
//! failed before it started, so no line is printed for it and no log written,
//! its reason goes to the standard error, and the next test case is run. A log
//! or a record of it that an earlier run left in the directories is removed, so
//! that what they hold is of this run; a trace is never removed, also where the
//! records go to the directory of the traces. The exit status is 0 when every selected
//! test case ran and its log was written, whatever its verdict: the verdict is
//! the log's. It is 2 when a test case has none, the command line is not one of
//! the above, the world or a module parameter's value does not fit the suite,
//! or a log or a record cannot be written. Everything that does not fit,
//! a module parameter a selected test case reads and that has no value among
//! it, is said at once on the standard error, a line for each, and no test case
//! is run ([`Suite::judged`]).
//!
//! The record of a replay is a trace of the same test case (`--record-dir`):
//! the same inputs, each at the instant the run took it, a value of a codec
//! type as the octets its codec encodes it to, and the run's sends to the
//! system ports. Replayed, it is the same run.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use super::managed;
use super::module_parameters::GivenValues;
use super::run::{LogKind, TestCaseEnd};
use super::suite::{
    record_suite_with_traces, run_suite_with_traces, Features, RecordedCase, Suite,
};
use super::system_adapter::AdapterFactory;
use super::trace::{Trace, TraceRefusal};

/// The program's usage, a line for each of its two uses.
pub const USAGE: &str = "usage: <runner> --trace-dir <dir> --log-dir <dir> \
                         [--record-dir <dir>] [--world <feature>,...] \
                         [--module-parameter <id>=<value>]...\n\
                         usage: <runner> --managed";

/// The command line of a test manager.
const MANAGED: &str = "--managed";

/// What the command line asks of the runner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunnerOptions {
    /// The directory of the traces, `<test case>.json` each.
    pub trace_dir: PathBuf,
    /// The directory the logs are written to, `<test case>.log.json` each.
    pub log_dir: PathBuf,
    /// The directory the records are written to, `<test case>.json` each;
    /// none where no record is asked for.
    pub record_dir: Option<PathBuf>,
    /// The features the world enables.
    pub world: Features,
    /// What each `--module-parameter` gives: a literal of its type.
    pub module_parameters: GivenValues,
}

impl RunnerOptions {
    /// The options `args` give, the program's name not among them; refused,
    /// naming why, where they are not the program's command line.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut options = RunnerOptions::default();
        let (mut trace_dir, mut log_dir, mut world) = (None, None, None);
        let mut record_dir = None;
        // Every option takes one value: the line is read a pair at a time.
        let args: Vec<String> = args.into_iter().collect();
        for pair in args.chunks(2) {
            if pair[0] == MANAGED {
                return Err(format!("{MANAGED} stands alone on the command line"));
            }
            let [option, value] = pair else {
                return Err(format!("{} is given no value", pair[0]));
            };
            match option.as_str() {
                "--trace-dir" if trace_dir.is_none() => trace_dir = Some(PathBuf::from(value)),
                "--log-dir" if log_dir.is_none() => log_dir = Some(PathBuf::from(value)),
                "--record-dir" if record_dir.is_none() => record_dir = Some(PathBuf::from(value)),
                "--world" if world.is_none() => world = Some(value.clone()),
                "--module-parameter" => {
                    // What it holds is not repeated: it may be a secret's value.
                    let (id, literal) = value
                        .split_once('=')
                        .ok_or("what --module-parameter is given is not <id>=<value>")?;
                    if options.module_parameters.has(id) {
                        return Err(format!("the module parameter '{id}' is given twice"));
                    }
                    options.module_parameters.give_literal(id, literal);
                }
                "--trace-dir" | "--log-dir" | "--record-dir" | "--world" => {
                    return Err(format!("{option} is given twice"));
                }
                _ => return Err(format!("{option} is no option of the runner")),
            }
        }
        options.trace_dir = trace_dir.ok_or("--trace-dir is not given")?;
        options.log_dir = log_dir.ok_or("--log-dir is not given")?;
        options.record_dir = record_dir;
        options.world = world
            .iter()
            .flat_map(|features| features.split(','))
            .filter(|feature| !feature.is_empty())
            .map(str::to_string)
            .collect();
        Ok(options)
    }
}

/// The trace of the test case `test_case`, `<dir>/<test case>.json`.
pub fn read_trace(dir: &Path, test_case: &str) -> Result<Trace, TraceRefusal> {
    let path = dir.join(format!("{test_case}.json"));
    let text = std::fs::read_to_string(&path)
        .map_err(|error| TraceRefusal::new(format!("{} is not read: {error}", path.display())))?;
    Trace::parse(&text)
}

/// Writes `text` to `path`; refused, naming the file, where it cannot be done.
fn written(path: &Path, text: String) -> Result<(), String> {
    std::fs::write(path, text)
        .map_err(|error| format!("{} is not written: {error}", path.display()))
}

/// Removes what an earlier run left at `path`, which may be nothing; refused,
/// naming the file, where it cannot be done.
fn removed(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(format!("{} is not removed: {error}", path.display()))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}

/// Whether `a` and `b` are one directory, however each is written.
fn one_directory(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        (Err(_), _) | (_, Err(_)) => false,
    }
}

/// Writes what the run of `ran` in the suite `suite` came to: its lines on the
/// standard error, its files and its verdict. Whether it has a verdict, or why
/// a file cannot be written.
fn report(suite: &str, options: &RunnerOptions, ran: &RecordedCase) -> Result<bool, String> {
    let RecordedCase { case, record } = ran;
    let name = &case.test_case;
    // What the test log leaves out because two runtimes word it each in its
    // own way: the cause of an `error`, and why octets of the system under
    // test could not be read (docs/SCE_TEST_PROFILE.md §12.5).
    for line in case.end.log() {
        if matches!(line.kind, LogKind::Error | LogKind::Unreadable) {
            eprintln!("{name}: {}: {}", line.component, line.detail);
        }
    }
    match &case.end {
        TestCaseEnd::Ended(_) => {}
        TestCaseEnd::Stopped(_) => eprintln!("{name}: the run was stopped"),
        TestCaseEnd::Failed(run) => {
            eprintln!("{name}: {}", run.failure);
            if let Some(failure) = &run.close_failure {
                eprintln!("{name}: as the adapter was closed: {failure}");
            }
        }
    }
    let log = options.log_dir.join(format!("{name}.log.json"));
    match case.canonical_log(suite) {
        Some(text) => written(&log, text)?,
        None => removed(&log)?,
    }
    if let Some(dir) = &options.record_dir {
        let path = dir.join(format!("{name}.json"));
        match record {
            Some(record) => written(&path, record.canonical_text())?,
            // What stands there is the trace that was not played.
            None if one_directory(dir, &options.trace_dir) => {}
            None => removed(&path)?,
        }
    }
    if let Some(verdict) = case.verdict() {
        println!("{name} {}", verdict.name());
    }
    Ok(case.verdict().is_some())
}

/// The program of `suite` on the command line `args`, the program's name not among
/// them: see the module's documentation. It has no system adapter, so a test
/// manager can have it replay a trace and nothing else.
pub fn main(suite: &Suite, args: impl IntoIterator<Item = String>) -> ExitCode {
    program(suite, args, None)
}

/// [`main`], of a program that runs a test case a test manager asks for against
/// the system adapter `adapters` makes for it.
///
/// `adapters` is asked once for each such run, when its values are judged and
/// before the test case starts, on the thread of the run. On Unix the standard
/// output of the process is its standard error by then, and its standard input is
/// at its end, for it and for each process it starts. Elsewhere the two are the
/// protocol's still: what an adapter prints there stands among the frames, and
/// the test manager says that the run failed.
pub fn main_with(
    suite: &Suite,
    args: impl IntoIterator<Item = String>,
    adapters: &AdapterFactory,
) -> ExitCode {
    program(suite, args, Some(adapters))
}

fn program(
    suite: &Suite,
    args: impl IntoIterator<Item = String>,
    adapters: Option<&AdapterFactory>,
) -> ExitCode {
    let args: Vec<String> = args.into_iter().collect();
    if args == [MANAGED] {
        return managed::main(suite, adapters);
    }
    replay(suite, args)
}

/// The program of `suite` on a command line of the lane (docs/SCE_TTCN3_LANE.md
/// §4).
fn replay(suite: &Suite, args: Vec<String>) -> ExitCode {
    let options = match RunnerOptions::parse(args) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let given = &options.module_parameters;
    let traces = |test_case: &str| read_trace(&options.trace_dir, test_case);
    let ran = match &options.record_dir {
        Some(_) => record_suite_with_traces(suite, &options.world, traces, given),
        None => run_suite_with_traces(suite, &options.world, traces, given).map(|cases| {
            cases
                .into_iter()
                .map(|case| RecordedCase { case, record: None })
                .collect()
        }),
    };
    let ran = match ran {
        Ok(ran) => ran,
        Err(refusals) => {
            eprintln!("{refusals}");
            return ExitCode::from(2);
        }
    };
    for dir in std::iter::once(&options.log_dir).chain(&options.record_dir) {
        if let Err(error) = std::fs::create_dir_all(dir) {
            eprintln!("{} is not made: {error}", dir.display());
            return ExitCode::from(2);
        }
    }
    let mut every_verdict = true;
    for case in &ran {
        match report(&suite.name, &options, case) {
            Ok(verdict) => every_verdict &= verdict,
            Err(why) => {
                eprintln!("{why}");
                return ExitCode::from(2);
            }
        }
    }
    if every_verdict {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    /// The command line every backend's runner takes.
    #[test]
    fn the_command_line_is_read_as_every_runner_reads_it() {
        let options = RunnerOptions::parse(args(&[
            "--trace-dir",
            "traces",
            "--log-dir",
            "logs",
            "--world",
            "ptcs,guard",
            "--module-parameter",
            "job=9",
            "--module-parameter",
            "label=a=b",
        ]))
        .expect("the program's command line");
        assert_eq!(options.trace_dir, PathBuf::from("traces"));
        assert_eq!(options.log_dir, PathBuf::from("logs"));
        assert_eq!(options.record_dir, None);
        assert_eq!(
            options.world,
            Features::from(["ptcs".to_string(), "guard".to_string()])
        );
        let mut given = GivenValues::default();
        given.give_literal("job", "9");
        given.give_literal("label", "a=b");
        assert_eq!(options.module_parameters, given);
        let bare = RunnerOptions::parse(args(&["--log-dir", "l", "--trace-dir", "t"]))
            .expect("no world and no parameter");
        assert!(bare.world.is_empty());
        let recording = RunnerOptions::parse(args(&[
            "--record-dir",
            "records",
            "--trace-dir",
            "t",
            "--log-dir",
            "l",
        ]))
        .expect("a record directory");
        assert_eq!(recording.record_dir, Some(PathBuf::from("records")));
        for (line, why) in [
            (args(&["--log-dir", "l"]), "--trace-dir is not given"),
            (args(&["--trace-dir", "t"]), "--log-dir is not given"),
            (
                args(&["--trace-dir", "t", "--log-dir", "l", "--trace-dir", "u"]),
                "--trace-dir is given twice",
            ),
            (
                args(&[
                    "--trace-dir",
                    "t",
                    "--log-dir",
                    "l",
                    "--record-dir",
                    "r",
                    "--record-dir",
                    "s",
                ]),
                "--record-dir is given twice",
            ),
            (
                args(&["--trace-dir", "t", "--log-dir", "l", "--record-dir"]),
                "--record-dir is given no value",
            ),
            (
                args(&["--trace-dir", "t", "--log-dir", "l", "--seed", "1"]),
                "--seed is no option",
            ),
            (args(&["--trace-dir"]), "--trace-dir is given no value"),
            (
                args(&["--trace-dir", "t", "--log-dir", "l", "--managed"]),
                "--managed stands alone",
            ),
            (
                args(&["--managed", "--world", "ptcs"]),
                "--managed stands alone",
            ),
            (
                args(&[
                    "--trace-dir",
                    "t",
                    "--log-dir",
                    "l",
                    "--module-parameter",
                    "job",
                ]),
                "is not <id>=<value>",
            ),
            (
                args(&[
                    "--trace-dir",
                    "t",
                    "--log-dir",
                    "l",
                    "--module-parameter",
                    "job=1",
                    "--module-parameter",
                    "job=2",
                ]),
                "'job' is given twice",
            ),
        ] {
            let refused = RunnerOptions::parse(line).expect_err(why);
            assert!(refused.contains(why), "{why}: {refused}");
        }
    }
}
