// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a long judgement shows as it goes: a line as each run of TLC or of
//! Apalache starts, which counts the run, names the step of the judgement it
//! is made for (the guarantee, the alteration, the run of a manifest, the
//! obligation, each with its place among the others) and what it checks; each
//! line in which TLC says how far its search has gone; and a line as the run
//! ends, with its status and how long it took. So a judgement that is cut off
//! says which run it was in, the one that started and never ended, and one
//! that ends says what each of its runs cost. The account of a violation a
//! judge shows is headed the same way ([`violation_head`]): by the number of
//! the run that found it and what it broke, so a run that checked many things
//! at once is read back to the one it broke.
//!
//! The lines go where the command line asked them to ([`show_with`]), which
//! is the standard error of the human form, and nowhere where it asked for
//! none: in the form of records the standard error carries records alone
//! (`SCE_ERROR_CONTRACT.md` §10.2), and no line of progress is ever a part of
//! a judge's answer on the standard output.

use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

/// Where the lines of progress go.
type Sink = Box<dyn Fn(&str) + Send + Sync>;

static SHOWN: OnceLock<Sink> = OnceLock::new();

/// The runs of TLC this process has made, each started or read from the
/// store of runs (`super::run_store`).
static RUNS: AtomicUsize = AtomicUsize::new(0);

/// The runs of Apalache this process has started.
static APALACHE_RUNS: AtomicUsize = AtomicUsize::new(0);

/// The tool a run is of, by the name its lines give it.
const TLC: &str = "TLC";
const APALACHE: &str = "Apalache";

/// What opens each line TLC prints that says how far its search has gone:
/// the states it found and those left on its queue (`Progress(n) at ...`),
/// the end of the initial states, and the start of the check of the
/// temporal properties, which runs long after the last of the others.
const TLC_PROGRESS: [&str; 3] = [
    "Progress(",
    "Finished computing initial states",
    "Checking temporal properties",
];

thread_local! {
    /// The steps the judgement on this thread is in, outermost first.
    static STEPS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Give every line of progress to `sink`, for as long as the process runs.
/// The command line asks for it once, before a judge runs; where it does
/// not, no line is shown.
pub fn show_with(sink: impl Fn(&str) + Send + Sync + 'static) {
    let _ = SHOWN.set(Box::new(sink));
}

/// A step of the judgement on this thread, named in the line of each run
/// made until it is dropped.
#[must_use = "a step is named only until it is dropped"]
pub(crate) struct Step {
    /// A step is of the thread that took it.
    _thread: PhantomData<*const ()>,
}

/// Enter the step `named`, which names its place among the steps beside it
/// (`guarantee 2 of 5, REQ-4`).
pub(crate) fn step(named: String) -> Step {
    STEPS.with(|steps| steps.borrow_mut().push(named));
    Step {
        _thread: PhantomData,
    }
}

/// The steps the judgement on this thread is in, outermost first, which a
/// thread that makes a run for it enters as its own ([`step`]), so the line
/// of that run names them as a run made on this thread would.
pub(crate) fn steps_here() -> Vec<String> {
    STEPS.with(|steps| steps.borrow().clone())
}

impl Drop for Step {
    fn drop(&mut self) {
        STEPS.with(|steps| {
            steps.borrow_mut().pop();
        });
    }
}

/// Count a run of TLC as it starts and show its line: `module` checked
/// under `config`. The run's number is returned, which its lines of
/// progress carry ([`tlc_printed`]).
pub(crate) fn tlc_started(module: &str, config: &str) -> usize {
    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(sink) = SHOWN.get() {
        let line = STEPS.with(|steps| started_line(run, &steps.borrow(), module, config));
        sink(&line);
    }
    run
}

/// Say that the run of TLC numbered `run` ended with `status`, `took` after
/// it started.
pub(crate) fn tlc_ended(run: usize, status: i32, took: Duration) {
    ended(TLC, run, status, took);
}

/// Count a run of Apalache as it starts and show its line: `invariants`
/// checked of `module` within `length` steps. The run's number is returned,
/// by which its end is told ([`apalache_ended`]): Apalache says nothing of
/// how far its search has gone, so the two lines are all that is seen of it.
pub(crate) fn apalache_started(module: &str, invariants: &[String], length: u32) -> usize {
    let run = APALACHE_RUNS.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(sink) = SHOWN.get() {
        let line =
            STEPS.with(|steps| apalache_line(run, &steps.borrow(), module, invariants, length));
        sink(&line);
    }
    run
}

/// Say that the run of Apalache numbered `run` ended with `status`, `took`
/// after it started.
pub(crate) fn apalache_ended(run: usize, status: i32, took: Duration) {
    ended(APALACHE, run, status, took);
}

/// Show the line of the end of a run of `tool`.
fn ended(tool: &str, run: usize, status: i32, took: Duration) {
    if let Some(sink) = SHOWN.get() {
        sink(&ended_line(tool, run, status, took));
    }
}

/// The line that says the run of `tool` numbered `run` ended with `status`,
/// `took` after it started.
fn ended_line(tool: &str, run: usize, status: i32, took: Duration) -> String {
    format!(
        "formal: {tool} run {run}: ended with status {status} after {:.1} s",
        took.as_secs_f64()
    )
}

/// The line that shows the run of Apalache numbered `run` starting in
/// `steps`: `invariants` checked of `module` within `length` steps, the
/// invariants by their names.
fn apalache_line(
    run: usize,
    steps: &[String],
    module: &str,
    invariants: &[String],
    length: u32,
) -> String {
    format!(
        "formal: {APALACHE} run {run}{}: module {module}, {} within {length} step(s)",
        within(steps),
        invariants.join(", ")
    )
}

/// Count a run of TLC whose answer is read from the store of runs under
/// `key` (`super::run_store`), `module` checked under `config`, and show
/// its line as a run's that starts is shown, with where its answer was read.
/// The run's number is returned, which the account of a violation it
/// answered is headed by ([`violation_head`]).
pub(crate) fn tlc_read(module: &str, config: &str, key: &str) -> usize {
    let run = RUNS.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(sink) = SHOWN.get() {
        sink(&format!(
            "formal: {}: {}",
            run_named(run, module, config),
            read_from(key)
        ));
    }
    run
}

/// The run numbered `run`, `module` checked under `config`, named with the
/// steps of the judgement on this thread, as its line names it.
pub(crate) fn run_named(run: usize, module: &str, config: &str) -> String {
    STEPS.with(|steps| named(run, &steps.borrow(), module, config))
}

/// What says of a run that its answer was read from the store of runs under
/// `key`.
pub(crate) fn read_from(key: &str) -> String {
    format!("read from the store under {key}")
}

/// Show `line`, which the run of TLC numbered `run` printed, where it says
/// how far the search has gone.
pub(crate) fn tlc_printed(run: usize, line: &str) {
    if let Some(sink) = SHOWN.get() {
        if let Some(shown) = progress_line(run, line) {
            sink(&shown);
        }
    }
}

/// The line that shows the run numbered `run` starting in `steps`.
fn started_line(run: usize, steps: &[String], module: &str, config: &str) -> String {
    format!("formal: {}", named(run, steps, module, config))
}

/// The run numbered `run` in `steps`, `module` checked under `config`.
fn named(run: usize, steps: &[String], module: &str, config: &str) -> String {
    format!(
        "{TLC} run {run}{}: module {module}, configuration {config}",
        within(steps)
    )
}

/// `steps` as the line of a run names them after its number, or nothing
/// where the judgement is in none.
fn within(steps: &[String]) -> String {
    if steps.is_empty() {
        String::new()
    } else {
        format!(" ({})", steps.join(", "))
    }
}

/// The line that heads the account of a violation the run of TLC numbered
/// `run` found of `broken`, a property by the name the run checked it by and
/// the name its document gives it.
pub(crate) fn violation_head(run: usize, broken: &str) -> String {
    format!("formal: TLC run {run}: {broken} is violated")
}

/// The line that shows what the run numbered `run` printed as `line`, where
/// it says how far its search has gone.
fn progress_line(run: usize, line: &str) -> Option<String> {
    let line = line.trim();
    TLC_PROGRESS
        .iter()
        .any(|opening| line.starts_with(opening))
        .then(|| format!("formal: TLC run {run}: {line}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if the line of a run loses its number, the steps it is
    /// made in or what it checks.
    #[test]
    fn a_run_is_shown_with_its_number_its_steps_and_what_it_checks() {
        assert_eq!(
            started_line(3, &[], "Door", "Door.cfg"),
            "formal: TLC run 3: module Door, configuration Door.cfg"
        );
        let steps = [
            "alteration 1 of 4".to_string(),
            "guarantee 2 of 5, REQ-4".to_string(),
        ];
        assert_eq!(
            started_line(7, &steps, "Props", "Props.cfg"),
            "formal: TLC run 7 (alteration 1 of 4, guarantee 2 of 5, REQ-4): module Props, \
             configuration Props.cfg"
        );
    }

    /// Turns red if the line of a run of Apalache loses its number, the steps
    /// it is made in, or what it checks and how far.
    #[test]
    fn a_run_of_apalache_is_shown_with_its_steps_and_what_it_checks() {
        let checked = ["Kept".to_string(), "Bounded".to_string()];
        assert_eq!(
            apalache_line(2, &[], "DoorInductive", &checked, 0),
            "formal: Apalache run 2: module DoorInductive, Kept, Bounded within 0 step(s)"
        );
        let steps = [
            "Door.cfg [Houdini of Door]".to_string(),
            "a step of Call".to_string(),
        ];
        assert_eq!(
            apalache_line(5, &steps, "DoorHoudini", &checked[..1], 1),
            "formal: Apalache run 5 (Door.cfg [Houdini of Door], a step of Call): module \
             DoorHoudini, Kept within 1 step(s)"
        );
    }

    /// Turns red if the end of a run is not told by its tool and its number,
    /// with its status and the time it took.
    #[test]
    fn the_end_of_a_run_is_told_with_its_status_and_its_time() {
        assert_eq!(
            ended_line(APALACHE, 5, 12, Duration::from_millis(61_340)),
            "formal: Apalache run 5: ended with status 12 after 61.3 s"
        );
        assert_eq!(
            ended_line(TLC, 1, 0, Duration::from_secs(2)),
            "formal: TLC run 1: ended with status 0 after 2.0 s"
        );
    }

    /// docs/adr/0230, D7: a run read from the store of runs is named as a
    /// run started is, with the steps of this thread, and said read under
    /// its key. Turns red if the report names a read run otherwise than the
    /// run it stands for.
    #[test]
    fn a_run_read_from_the_store_is_named_as_a_run_started() {
        let _step = step("guarantee 4 of 5, TURN-4".to_string());
        assert_eq!(
            run_named(9, "Props", "Props.cfg"),
            "TLC run 9 (guarantee 4 of 5, TURN-4): module Props, configuration Props.cfg"
        );
        assert_eq!(
            read_from(&"a".repeat(64)),
            format!("read from the store under {}", "a".repeat(64))
        );
    }

    /// Turns red if the account of a violation is not headed as the run's
    /// own line is, by its number, with what it broke.
    #[test]
    fn a_violation_is_headed_by_its_run_and_what_it_broke() {
        assert_eq!(
            violation_head(4, "Guarantee2 (REQ-4)"),
            "formal: TLC run 4: Guarantee2 (REQ-4) is violated"
        );
    }

    /// Turns red if a line in which TLC says how far its search has gone is
    /// not shown, or another line of TLC's is.
    #[test]
    fn only_what_says_how_far_a_search_has_gone_is_shown() {
        assert_eq!(
            progress_line(
                2,
                "Progress(4) at 2026-12-09 10:00:01: 120 states generated (120 s/min), 80 \
                 distinct states found, 40 states left on queue.\r"
            )
            .as_deref(),
            Some(
                "formal: TLC run 2: Progress(4) at 2026-12-09 10:00:01: 120 states generated \
                 (120 s/min), 80 distinct states found, 40 states left on queue."
            )
        );
        assert!(progress_line(
            1,
            "Finished computing initial states: 1 distinct state generated at 2026-12-09 10:00:00."
        )
        .is_some());
        assert!(progress_line(1, "Checking temporal properties for the complete state space with 80 total distinct states at (2026-12-09 10:00:02)").is_some());
        for other in [
            "Starting... (2026-12-09 10:00:00)",
            "Error: Invariant Safe is violated.",
            "Model checking completed. No error has been found.",
            "",
        ] {
            assert_eq!(progress_line(1, other), None, "{other}");
        }
    }

    /// Turns red if a step is still named once it is dropped, or the steps
    /// of one thread are named in another's runs.
    #[test]
    fn a_step_is_named_until_it_is_dropped_and_on_its_thread_alone() {
        let named = || STEPS.with(|steps| steps.borrow().clone());
        let outer = step("alteration 1 of 2".to_string());
        {
            let _inner = step("guarantee 1 of 1, REQ-1".to_string());
            assert_eq!(named(), ["alteration 1 of 2", "guarantee 1 of 1, REQ-1"]);
            let elsewhere = std::thread::spawn(move || STEPS.with(|steps| steps.borrow().len()))
                .join()
                .expect("the thread ends");
            assert_eq!(elsewhere, 0);
        }
        assert_eq!(named(), ["alteration 1 of 2"]);
        drop(outer);
        assert!(named().is_empty());
    }
}
