// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of TLC (docs/adr/0146, D4): a module, a configuration, the
//! workers and memory the judge was given and, when asked, the state graph TLC
//! writes. Every level that runs TLC runs it here, and its answer is read
//! here: the exit status, the count of distinct states, the depth of its
//! search, the invariant it names violated, and the graph.
//!
//! The workers are a count, never TLC's `auto`: a judge is given a share of a
//! machine (a build machine's grant, a hosted runner's processors), and TLC's
//! `auto` is every processor the machine has, whatever share the judge was
//! given. On 2026-11-27 a unit granted one core ran TLC with `auto` on a
//! machine of many and did not end within the hour. The Java virtual machine
//! TLC runs on is told the same count, so its own threads (the collector's
//! among them) stay within it too.
//!
//! The memory is decided here too, never left to the virtual machine, whose
//! own choice is a quarter of what its machine or container holds. Two
//! liveness runs given that quarter ended with TLC's "Java ran out of memory
//! during liveness checking", and the judge reported each as a failed
//! property. A judge is given a total ([`Memory`]), split into TLC's
//! heap and the store it keeps off the heap; a run that still runs out of it
//! judged nothing, and is reported as a tool that could not judge, never as a
//! verdict. The same total sizes Apalache's virtual machine
//! (`super::apalache`), so every virtual machine the judge runs is sized from
//! the one memory it was given.
//!
//! That virtual machine is the pinned runtime's (docs/adr/0146, D3), run by its
//! path: the `java` a search path finds first is the machine's, whatever its
//! release.
//!
//! TLC's two random choices are fixed: the irreducible polynomial its
//! fingerprints are taken by (`-fp`) and its seed (`-seed`). Unfixed, TLC
//! draws both afresh on every run, and the run it reports of a violated
//! temporal property is the one its search of the state graph met first,
//! which the fingerprints order. Measured 2026-11-28 on one machine, one
//! worker and one tree: four runs of the turnstile's broken properties gave
//! three runs of its `<sce:recurs>` violation and three of its
//! `<sce:leads-to>`, while each invariant's violation was the same four
//! times. A scenario written of a violation is committed and replayed on
//! every lane (docs/adr/0115, D15), so the run that gives it must be the
//! same run wherever it is judged.
//!
//! A run writes nothing another run reads or writes, of this judge or of
//! another process. The parser of TLC copies each standard module it reads
//! from its jar under `java.io.tmpdir` (`util.SimpleFilenameToStream`) and has
//! it deleted when its virtual machine exits. The 1.7.4 TLC pinned until
//! 2026-12-10 copied it to that directory itself, under the module's own name
//! (`FiniteSets.tla`): left at the machine's temporary directory, which every
//! run shares, one run's exit deleted the copy another run was about to read,
//! and two runs wrote one file at once, so SANY said "Cannot find source file
//! for module FiniteSets" or "Module-Table lookup failure" of runs made at
//! once, and a run made alone passed. The pinned commit of the 1.8 line copies
//! it into a directory of its own process made there (`tlc-<random>`), which
//! keeps the copies of two runs apart. Each run's `java.io.tmpdir` and TLC's
//! `-metadir` are still directories of the run's own (`super::WorkDir`),
//! removed with it, so nothing it makes there outlives it, and the virtual machine
//! writes no file of its performance data under the machine's `/tmp`
//! (`-XX:-UsePerfData`), which it names by a process number two containers may
//! both have.
//!
//! The state graph a run is asked for (`-dump dot`) never reaches the disk.
//! TLC writes it into a pipe in the run's directory, and the judge reads it as
//! it is written ([`graph_read_as_written`]): 21 GB of one consumer's in 16
//! minutes, of which a judgement reads the fingerprints, the steps and the
//! predicates the states carry. The pinned TLC (`tlc2.util.DotStateWriter` of
//! its 1.8 line) writes a line for every step, and each state once ([`DotState`]):
//! its label, the state as the configuration's `ALIAS` gives it, and, but for
//! a state the run starts in, a tooltip of the whole state, every variable as
//! TLC prints it. The tooltip is written whatever the alias, so an `ALIAS`
//! does not make the graph smaller than the whole states; it keeps the label to
//! the values the judge reads, where without one the label is the whole state
//! a second time. A `VIEW` would be the state's fingerprint too, so a graph of
//! fewer values would be a graph of fewer states.

use std::io::{BufRead, BufReader};
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::toolchain::{self, Toolchain};
use super::{ending, progress, stage_modules, FormalError, MemoryLimit, WorkDir};

/// TLC's exit status for a run that found no violation.
pub const HOLDS: i32 = 0;
/// TLC's exit status for a violated invariant or assertion.
pub const SAFETY: i32 = 12;
/// TLC's exit status for a violated temporal property. Any status but these
/// three is a run that did not judge.
pub const LIVENESS: i32 = 13;
/// TLC's exit status where SANY, the parser TLC reads its modules with,
/// refused one: a parse error or a semantic error. TLC checked nothing, and
/// what it printed last is SANY's abort (`Could not parse module`), which
/// does not say what SANY refused: [`sany_report`] reads that.
pub const SANY_REFUSED: i32 = 150;
/// The status this runner gives a run a signal ended, which has none of TLC's:
/// it judged nothing, as any status but TLC's three does.
pub const ENDED_BY_SIGNAL: i32 = -1;

/// The directory inside a run's own that is its virtual machine's
/// `java.io.tmpdir`, where TLC's parser copies the standard modules it reads.
pub const TEMPORARY_DIR: &str = "tmp";
/// The directory inside a run's own where TLC writes its states (`-metadir`).
pub const META_DIR: &str = "states";

/// The index of the irreducible polynomial TLC takes its fingerprints by
/// (`-fp`, one of TLC's 131), the same on every run.
pub const FINGERPRINT_POLYNOMIAL: u8 = 0;
/// The seed of TLC's random choices (`-seed`), the same on every run.
pub const SEED: u64 = 0;

/// The stack of each thread of TLC's virtual machine, in megabytes (`-Xss`).
/// TLC evaluates a definition by recursion on the Java stack, and Appendix
/// D's steps nest deep: a refinement's action property evaluates a step of
/// AppendixD.tla through every operator it is written with. The virtual
/// machine's own default (a megabyte on 64-bit Linux) overflowed there, and
/// where it overflows moves with the code the compiler has made of the
/// evaluator, so the same run held once and failed once. The stacks are
/// part of the overhead [`Memory::of_total`] keeps back.
pub const THREAD_STACK_MB: u64 = 16;

/// The number an answer of SANY alone ([`parse`]) carries: it is no run of
/// TLC, so no line of progress names it, and the runs are numbered from 1.
pub const NO_RUN: usize = 0;

/// What one run of TLC answered.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The run's number among the runs this process started, as its line of
    /// progress names it (`super::progress`); [`NO_RUN`] for a read of
    /// SANY alone ([`parse`]), which starts no run of TLC.
    pub run: usize,
    /// TLC's exit status.
    pub status: i32,
    /// What TLC printed, its standard output then its standard error.
    pub output: String,
    /// The graph TLC wrote in the dot form, when it was asked for one.
    pub graph: Option<String>,
}

impl Answer {
    /// The last count of distinct states TLC reported.
    pub fn distinct_states(&self) -> Option<u64> {
        distinct_states(&self.output)
    }

    /// The depth of the complete search TLC reported.
    pub fn search_depth(&self) -> Option<u64> {
        search_depth(&self.output)
    }
}

/// The last count of distinct states in a TLC report: the digits before each
/// " distinct states found", which TLC prints alone and inside a longer line
/// ("12 states generated, 9 distinct states found, 0 states left on queue.").
pub fn distinct_states(output: &str) -> Option<u64> {
    output
        .match_indices(" distinct states found")
        .filter_map(|(at, _)| {
            let before = &output[..at];
            let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
            before[at - digits..].parse().ok()
        })
        .last()
}

/// The last depth of a complete search in a TLC report: the digits of each
/// "The depth of the complete state graph search is N.", which TLC prints
/// after a search that explored every reachable state. TLC numbers an
/// initial state 1 and a state first reached by a step from a state of depth
/// n with n + 1, so every reachable state is the last of a behaviour from an
/// initial state of at most N - 1 steps.
pub fn search_depth(output: &str) -> Option<u64> {
    const SAID: &str = "The depth of the complete state graph search is ";
    output
        .match_indices(SAID)
        .filter_map(|(at, _)| {
            let after = &output[at + SAID.len()..];
            let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            after[..digits].parse().ok()
        })
        .last()
}

/// The invariants a TLC report names violated, in order.
pub fn violated_invariants(output: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in output.match_indices("Invariant ") {
        let rest = &output[at + "Invariant ".len()..];
        let name: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !name.is_empty() && rest[name.len()..].starts_with(" is violated") {
            found.push(name);
        }
    }
    found
}

/// What TLC prints where an action leaves a variable with no value in the
/// successor state it writes, before the variables it names.
pub const UNSPECIFIED: &str = "Successor state is not completely specified";

/// The variables TLC names unassigned where an action leaves a successor
/// state with no value for them ("Successor state is not completely
/// specified by action ... The following variables are not defined: a, b.",
/// as the pinned TLC's `tlc2.output.MP` words it; 1.7.4 said "not
/// assigned"), in its order; None where it names no such state.
pub fn unassigned_variables(output: &str) -> Option<Vec<String>> {
    let at = output.find(UNSPECIFIED)?;
    let (_, after) = output[at..].split_once("not defined:")?;
    let line = after.lines().next().unwrap_or_default();
    Some(
        line.trim()
            .trim_end_matches('.')
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect(),
    )
}

/// A line of the graph TLC writes (`-dump dot`) that writes a state, as the
/// pinned TLC's `tlc2.util.DotStateWriter` writes it: a state the run starts
/// in as `<fingerprint> [label="<label>",style = filled]`, and every other
/// state once, as `<fingerprint> [label="<label>",tooltip="<state>"];`. The
/// label is the state as the configuration's `ALIAS` gives it, the state
/// itself where it names none; the tooltip is the whole state. In both TLC
/// doubles each backslash, escapes each quote and writes each line break as
/// `\n`, so the label is what lies before the first quote it did not escape
/// ([`dot_unescaped`] undoes the escapes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DotState<'a> {
    /// The state's fingerprint, as the lines of its steps name it.
    pub fingerprint: &'a str,
    /// The state's label as TLC wrote it, its escapes in.
    pub label: &'a str,
    /// What the line holds past the label's closing quote.
    rest: &'a str,
}

impl<'a> DotState<'a> {
    /// The state `line` writes, or None where it writes none: a step's line,
    /// a line of the graph's head or of its levels, or a label with no
    /// closing quote.
    pub fn of(line: &'a str) -> Option<Self> {
        let (fingerprint, after) = fingerprint_at(line)?;
        let quoted = after.strip_prefix(" [label=\"")?;
        let mut escaped = false;
        for (at, c) in quoted.char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                return Some(DotState {
                    fingerprint,
                    label: &quoted[..at],
                    rest: &quoted[at + 1..],
                });
            }
        }
        None
    }

    /// Whether the run starts in the state: TLC fills its node.
    pub fn initial(&self) -> bool {
        self.rest.starts_with(",style = filled]")
    }
}

/// A line of the graph TLC writes that writes a step, `<from> -> <to>;` (with
/// a label of the step after where TLC was asked for one): the fingerprints
/// of the state it leaves and of the state it reaches, or None.
pub fn dot_step(line: &str) -> Option<(&str, &str)> {
    let (from, after) = fingerprint_at(line)?;
    let (to, _) = fingerprint_at(after.strip_prefix(" -> ")?)?;
    Some((from, to))
}

/// The fingerprint `text` opens with, a number TLC writes signed, and what
/// follows it; None where it opens with none.
fn fingerprint_at(text: &str) -> Option<(&str, &str)> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let length = digits.len()
        - digits
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .len();
    (length > 0).then(|| text.split_at(text.len() - digits.len() + length))
}

/// A label of TLC's graph ([`DotState`]) with its escapes undone: TLC doubles
/// each backslash, escapes each quote and writes each line break as `\n`.
pub fn dot_unescaped(label: &str) -> String {
    let mut text = String::with_capacity(label.len());
    let mut chars = label.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => text.push('\n'),
            Some(other) => text.push(other),
            None => text.push('\\'),
        }
    }
    text
}

/// The most lines of one block TLC opens with `Error:` that a report shows.
const ERROR_BLOCK_LINES: usize = 60;

/// What a report shows of TLC's `output`: SANY's report where SANY refused a
/// module ([`sany_report`]); otherwise its last `count` lines, and before
/// them each block above those lines that TLC opened with a line `Error:`.
/// TLC names an error there (what it could not evaluate, and the expressions
/// it was evaluating when it could not) and prints the behaviour that reached
/// it after, so the last lines of a run that ended in an error of its own (an
/// evaluation error, 75; a failure of the tool, 255) are that behaviour, and
/// say nothing of the error.
pub fn reported(output: &str, count: usize) -> String {
    if let Some(refused) = sany_report(output) {
        return refused;
    }
    let lines: Vec<&str> = output.lines().collect();
    let tail = lines.len().saturating_sub(count);
    let mut shown: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < tail {
        if !lines[at].starts_with("Error:") {
            at += 1;
            continue;
        }
        let end = (at + 1..tail)
            .find(|&next| ends_error_block(lines[next]))
            .unwrap_or(tail)
            .min(at + ERROR_BLOCK_LINES);
        shown.extend_from_slice(&lines[at..end]);
        at = end;
    }
    if !shown.is_empty() {
        shown.push("...");
    }
    shown.extend_from_slice(&lines[tail..]);
    shown.join("\n")
}

/// Whether `line` begins what follows a block TLC opened with `Error:`: the
/// next such block, a state of the behaviour it prints, or the counts and
/// the time it ends with.
fn ends_error_block(line: &str) -> bool {
    line.starts_with("Error:")
        || line.starts_with("State ")
        || line.contains(" states generated")
        || line.starts_with("Finished in")
}

/// The line SANY opens its report of a parse error with.
const SANY_PARSE_ERROR: &str = "***Parse Error***";
/// The line SANY opens its report of semantic errors with.
const SANY_SEMANTIC_ERRORS: &str = "Semantic errors:";
/// The line inside a report of semantic errors that counts the errors; a
/// report of warnings alone has none, and refused nothing.
const SANY_ERROR_COUNT: &str = "*** Errors:";
/// What SANY prints before it parses a module file, then its path.
const SANY_PARSING: &str = "Parsing file ";
/// What SANY prints before it checks a module's semantics, then its name.
const SANY_SEMANTIC_PROCESSING: &str = "Semantic processing of module ";

/// SANY's report in TLC's `output` of the module it refused ([`SANY_REFUSED`]),
/// or none where SANY refused none. A parse error is the module file SANY was
/// parsing (its `Parsing file` line) and the error (`***Parse Error***`,
/// then what SANY encountered where), without the residual stack trace SANY
/// prints after it. A semantic error is the module SANY was processing (its
/// `Semantic processing of module` line) and its errors (`Semantic errors:`,
/// `*** Errors: N`, then each error's place and message), without the
/// warnings after them. Either way TLC's own lines after it (the abort,
/// `Could not parse module`, and `Error: Parsing or semantic analysis
/// failed.`) are left out: they say only that SANY refused a module.
pub fn sany_report(output: &str) -> Option<String> {
    let lines: Vec<&str> = output.lines().collect();
    let (at, semantic) = lines.iter().enumerate().find_map(|(at, line)| {
        if line.contains(SANY_PARSE_ERROR) {
            Some((at, false))
        } else if line.starts_with(SANY_SEMANTIC_ERRORS) {
            Some((at, true))
        } else {
            None
        }
    })?;
    let end = (at + 1..lines.len())
        .find(|&next| ends_sany_report(lines[next]))
        .unwrap_or(lines.len())
        .min(at + ERROR_BLOCK_LINES);
    let block = &lines[at..end];
    if semantic && !block.iter().any(|line| line.starts_with(SANY_ERROR_COUNT)) {
        return None;
    }
    // The block's first line is never blank, so a last line that is not is
    // always found.
    let kept = block
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .map_or(1, |last| last + 1);
    let opened_by = if semantic {
        SANY_SEMANTIC_PROCESSING
    } else {
        SANY_PARSING
    };
    let module = lines[..at]
        .iter()
        .rev()
        .find(|line| line.starts_with(opened_by));
    let shown: Vec<&str> = module.into_iter().chain(&block[..kept]).copied().collect();
    Some(shown.join("\n"))
}

/// What a run SANY refused a module of ([`SANY_REFUSED`]) is said to have
/// answered, in the one line a judge's verdict gives a run (docs/adr/0211,
/// D5): SANY's report ([`sany_report`]), each line of it that says anything
/// after the other; or, where TLC left with that status and printed no report
/// the judge reads, that.
pub fn sany_refusal(output: &str) -> String {
    let said = sany_report(output).map_or_else(
        || "it printed no report the judge reads".to_string(),
        |report| {
            report
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect::<Vec<_>>()
                .join("; ")
        },
    );
    format!("SANY refused a module, so TLC checked nothing: {said}")
}

/// Whether `line` begins what follows SANY's report of a parse or semantic
/// error: the residual stack trace of a parse error, the warnings after the
/// errors, SANY's abort and TLC's lines after it, or the next module SANY
/// reads.
fn ends_sany_report(line: &str) -> bool {
    [
        "Residual stack trace follows",
        "*** Warnings:",
        "*** Abort messages:",
        "Fatal errors while parsing",
        "Could not parse module",
        SANY_PARSING,
        SANY_SEMANTIC_PROCESSING,
        "Starting...",
        "Error:",
        "Finished in",
    ]
    .iter()
    .any(|opening| line.starts_with(opening))
}

/// Read the workers a judge is given: a count of at least one, or `auto`,
/// every processor this process may run on
/// ([`std::thread::available_parallelism`], which reads the processors the
/// process is confined to). Either way the answer is a count, so TLC is never
/// handed its own `auto`.
pub fn workers_spec(text: &str) -> Result<NonZeroUsize, String> {
    if text == "auto" {
        return Ok(available_workers());
    }
    text.parse::<NonZeroUsize>()
        .map_err(|_| format!("workers is a count of at least 1, or auto, got {text:?}"))
}

/// Every processor this process may run on, and one when that cannot be read.
pub fn available_workers() -> NonZeroUsize {
    std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN)
}

/// The fewest megabytes a judge may give TLC's virtual machine: below it the
/// overhead the virtual machine needs leaves too little heap to judge in.
pub const MEMORY_FLOOR_MB: u64 = 512;

/// The total `auto` gives where this process cannot read the memory it may
/// use (a platform without `/proc` or the cgroup file system).
pub const UNREAD_MEMORY_MB: u64 = 4096;

/// What a virtual machine the judge runs is given: its heap (`-Xmx`) and the
/// memory off the heap (`-XX:MaxDirectMemorySize`), both in megabytes, split
/// from one total by [`Memory::of_total`]. TLC's is given both; Apalache's is
/// given the heap, and the rest is left to the solver it runs in its process
/// (`super::apalache`), split for it where the solver holds the larger part
/// ([`Memory::solver_first`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    total_mb: u64,
    heap_mb: NonZeroU64,
    direct_mb: NonZeroU64,
}

impl Memory {
    /// Split a total of `total_mb` megabytes, the most the virtual machine
    /// may use, at least [`MEMORY_FLOOR_MB`].
    ///
    /// An overhead of a tenth of the total, and never under 256 megabytes, is
    /// kept back for what the virtual machine holds beside the heap and the
    /// store off it: its classes' metadata, its compiled code, its threads'
    /// stacks and the collector's own tables. Two thirds of the rest is the
    /// heap, which checking a temporal property fills (its behaviour graph is
    /// held there), and the last third the store off the heap, where TLC keeps
    /// the fingerprints of the states it has seen.
    pub fn of_total(total_mb: u64) -> Self {
        let overhead = (total_mb / 10).max(256);
        let rest = total_mb.saturating_sub(overhead);
        let heap = rest * 2 / 3;
        Self {
            total_mb,
            heap_mb: at_least_one(heap),
            direct_mb: at_least_one(rest - heap),
        }
    }

    /// The same total split for a virtual machine that shares its process
    /// with a solver whose memory grows past the heap's: a third of what the
    /// overhead leaves is the heap, and the two thirds left off it are the
    /// solver's (`super::apalache`, `super::symbolic`). The overhead is
    /// [`Memory::of_total`]'s, and no megabyte moves out of what the heap and
    /// the memory off it share.
    pub fn solver_first(self) -> Self {
        let shared = self.heap_mb.get() + self.direct_mb.get();
        let heap = shared / 3;
        Self {
            total_mb: self.total_mb,
            heap_mb: at_least_one(heap),
            direct_mb: at_least_one(shared - heap),
        }
    }

    /// The total the split is of, in megabytes.
    pub fn total_mb(self) -> u64 {
        self.total_mb
    }

    /// The heap, in megabytes.
    pub fn heap_mb(self) -> u64 {
        self.heap_mb.get()
    }

    /// The memory off the heap, in megabytes.
    pub fn direct_mb(self) -> u64 {
        self.direct_mb.get()
    }
}

/// `n`, or one where `n` is zero, which no total of at least
/// [`MEMORY_FLOOR_MB`] splits into.
fn at_least_one(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap_or(NonZeroU64::MIN)
}

/// Read the memory a judge is given: a count of megabytes of at least
/// [`MEMORY_FLOOR_MB`], the most each virtual machine it runs, TLC's or
/// Apalache's, may use, or `auto`, what this process may use
/// ([`available_memory`]).
pub fn memory_spec(text: &str) -> Result<Memory, String> {
    if text == "auto" {
        return Ok(available_memory());
    }
    let total = text
        .parse::<u64>()
        .map_err(|_| format!("memory is a count of megabytes, or auto, got {text:?}"))?;
    if total < MEMORY_FLOOR_MB {
        return Err(format!(
            "memory is at least {MEMORY_FLOOR_MB} megabytes, or auto, got {total}"
        ));
    }
    Ok(Memory::of_total(total))
}

/// The memory this process may use, split: the smallest limit of the cgroup it
/// runs in and every cgroup above it, or the memory the machine has available
/// where that is less or no cgroup limits it (`allowed_megabytes`). Where
/// neither can be read, [`UNREAD_MEMORY_MB`]. Never under
/// [`MEMORY_FLOOR_MB`]: a judge given less would have no room to judge in,
/// and a run that runs out of what it was given is reported as no verdict.
pub fn available_memory() -> Memory {
    let total = read_allowed_megabytes().unwrap_or(UNREAD_MEMORY_MB);
    Memory::of_total(total.max(MEMORY_FLOOR_MB))
}

/// The megabytes this process may use, from what it reads of its cgroup
/// (`/proc/self/cgroup` and each `memory.max` from its cgroup's directory up
/// to `/sys/fs/cgroup`) and of `/proc/meminfo`; none where nothing is read.
/// The runner of TLAPS divides it among the processes it runs at once.
pub(crate) fn read_allowed_megabytes() -> Option<u64> {
    let root = Path::new("/sys/fs/cgroup");
    let mut limits = Vec::new();
    let membership = std::fs::read_to_string("/proc/self/cgroup").ok();
    if let Some(path) = membership.as_deref().and_then(unified_cgroup) {
        let mut level = root.join(path.trim_start_matches('/'));
        while level.starts_with(root) {
            if let Ok(text) = std::fs::read_to_string(level.join("memory.max")) {
                limits.push(text);
            }
            if !level.pop() {
                break;
            }
        }
    }
    let limits: Vec<&str> = limits.iter().map(String::as_str).collect();
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok();
    allowed_megabytes(&limits, meminfo.as_deref())
}

/// The path of this process's cgroup in the unified hierarchy (cgroup v2):
/// the line `0::<path>` of `/proc/self/cgroup`.
fn unified_cgroup(membership: &str) -> Option<&str> {
    membership.lines().find_map(|line| line.strip_prefix("0::"))
}

/// The megabytes a process may use, from the texts of the `memory.max` of
/// its cgroup and of each cgroup above it (`limits`) and the text of
/// `/proc/meminfo`: the smallest limit and `MemAvailable`, whichever is
/// less. A level whose `memory.max` is `max` sets no limit; none where no
/// level sets one and `MemAvailable` is not read.
fn allowed_megabytes(limits: &[&str], meminfo: Option<&str>) -> Option<u64> {
    let limit = limits
        .iter()
        .filter_map(|text| text.trim().parse::<u64>().ok())
        .min()
        .map(|bytes| bytes / (1024 * 1024));
    let available = meminfo.and_then(available_kibibytes).map(|kib| kib / 1024);
    limit.into_iter().chain(available).min()
}

/// The `MemAvailable` of a `/proc/meminfo`, in kibibytes (its `kB`).
fn available_kibibytes(meminfo: &str) -> Option<u64> {
    meminfo.lines().find_map(|line| {
        line.strip_prefix("MemAvailable:")?
            .trim()
            .strip_suffix("kB")?
            .trim()
            .parse()
            .ok()
    })
}

/// What a judge is given, and every run of TLC it makes: the processors and
/// the memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resources {
    pub workers: NonZeroUsize,
    pub memory: Memory,
}

/// What every run of a judge is given: `java`, the program of the pinned Java
/// runtime, `jar`, the pinned TLC, and `library`, when given, a directory of
/// standard modules TLC reads beside its own (SANY's `TLA-Library`): the
/// pinned Apalache's, for a model that extends the module `Apalache`.
#[derive(Debug, Clone, Copy)]
pub struct Tools<'a> {
    pub java: &'a Path,
    pub jar: &'a Path,
    pub library: Option<&'a Path>,
}

/// The pinned tools every run of a judge is made with, admitted before its
/// first run: the Java runtime, TLC, and, for a judge whose modules extend
/// Apalache's (`super::models::extends_apalache`), the pinned Apalache's
/// standard modules. Every judge that runs TLC admits them here, so none
/// reaches TLC without the modules its models read.
#[derive(Debug, Clone)]
pub struct Admitted {
    java_home: PathBuf,
    java: PathBuf,
    jar: PathBuf,
    library: Option<PathBuf>,
}

impl Admitted {
    /// Admit the tools `pins` pins, Apalache's standard modules among them
    /// when `reads_apalache`. The modules are admitted first: a machine that
    /// holds TLC and not Apalache is refused by their name, not by TLC's
    /// parser at the first run ("Cannot find source file for module
    /// Apalache").
    pub fn pinned(pins: &Toolchain, reads_apalache: bool) -> Result<Self, FormalError> {
        let library = if reads_apalache {
            Some(toolchain::admitted_apalache_modules(&pins.apalache)?)
        } else {
            None
        };
        let jar = toolchain::admitted_tlc(&pins.tlc)?;
        // TLC and Apalache run on the pinned Java runtime, never the machine's.
        let java_home = toolchain::admitted_java(&pins.java)?;
        let java = toolchain::java_program(&java_home);
        Ok(Self {
            java_home,
            java,
            jar,
            library,
        })
    }

    /// The home of the pinned Java runtime, which Apalache is run under too.
    pub fn java_home(&self) -> &Path {
        &self.java_home
    }

    /// What every run of TLC is given.
    pub fn tools(&self) -> Tools<'_> {
        Tools {
            java: &self.java,
            jar: &self.jar,
            library: self.library.as_deref(),
        }
    }
}

/// One run: the modules of `sources` (every `.tla` there) and the semantics
/// the judge carries (`super::stage_modules`), the configuration
/// `config_text` written as `config_name`, `extra` modules written beside them,
/// and `module` checked under it, by `tools`, with the `resources` the judge
/// was given.
pub struct Run<'a> {
    pub tools: Tools<'a>,
    pub sources: &'a Path,
    pub module: &'a str,
    pub config_name: &'a str,
    pub config_text: &'a str,
    pub extra: &'a [(String, String)],
    pub resources: Resources,
    pub write_graph: bool,
}

/// Run TLC as `run` says, in a directory of its own. A run whose virtual
/// machine ran out of memory judged nothing, and is no answer but
/// `formal/tool-out-of-memory` (`answer`). The graph it was asked to write
/// (`Run::write_graph`) is its answer's, whole: none where TLC wrote none,
/// or wrote what is not text.
pub fn run(run: &Run<'_>) -> Result<Answer, FormalError> {
    let (mut answer, graph) = run_reading(run, |graph| {
        let mut text = String::new();
        match std::io::Read::read_to_string(graph, &mut text) {
            Ok(_) if !text.is_empty() => Some(text),
            _ => None,
        }
    })?;
    answer.graph = graph;
    Ok(answer)
}

/// Run TLC as [`run`] does, and give `read` the graph it was asked to
/// write (`Run::write_graph`) as TLC writes it, on a thread of its own while
/// TLC runs ([`graph_read_as_written`]): the answer's own graph is none, and
/// the graph is never held whole, in memory or on the disk. A run asked for
/// no graph, or whose TLC wrote none, gives `read` an empty one; what `read`
/// returned is read with the answer, whose status says whether TLC wrote the
/// graph whole.
pub fn run_reading<T: Send>(
    run: &Run<'_>,
    read: impl FnOnce(&mut dyn BufRead) -> T + Send,
) -> Result<(Answer, T), FormalError> {
    let work = WorkDir::new("tlc")?;
    let mut staged = run.extra.to_vec();
    staged.push((run.config_name.to_string(), run.config_text.to_string()));
    stage_modules(run.sources, work.path(), &staged)?;
    let temporary = work.path().join(TEMPORARY_DIR);
    std::fs::create_dir(&temporary).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot create {}: {e}", temporary.display()),
    })?;
    // Each run is shown as it starts, and what TLC says of how far its
    // search has gone as it says it (`super::progress`).
    let number = progress::tlc_started(run.module, run.config_name);
    let mut command = java_command(run, work.path());
    let mut tool = || {
        ending::output(&mut command, &|line: &str| {
            progress::tlc_printed(number, line)
        })
    };
    let (ran, read) = if run.write_graph {
        let graph = work.path().join(GRAPH_FILE);
        graph_read_as_written(&graph, tool, read).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!(
                "cannot make the pipe TLC writes its graph into, {}: {e}",
                graph.display()
            ),
        })?
    } else {
        (tool(), read(&mut std::io::empty()))
    };
    let ran = ran.map_err(|e| FormalError::ToolUnavailable {
        tool: "Java".to_string(),
        detail: format!(
            "cannot run the pinned runtime's {}: {e}",
            run.tools.java.display()
        ),
    })?;
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    let answer = answer(
        number,
        ran.status.code().unwrap_or(ENDED_BY_SIGNAL),
        output,
        None,
        run.resources.memory,
    )?;
    Ok((answer, read))
}

/// The name TLC is told to write its graph into, in the run's directory: a
/// pipe the judge reads ([`graph_read_as_written`]).
const GRAPH_FILE: &str = "graph.dot";

/// What a read of the graph takes of it at once, in bytes.
const GRAPH_BUFFER: usize = 1 << 20;

/// Run `tool`, which runs TLC told to write its graph into `path`, while
/// `read` reads the graph on a thread of its own as TLC writes it, and give
/// what each returned.
///
/// `path` is made a pipe (a FIFO), so what TLC writes passes through the
/// pipe's buffer and never reaches the disk, and the judgement is read while
/// TLC searches, not after. The judge holds the pipe open for writing
/// as well until `tool` returns: TLC's open of it never waits for a reader,
/// `read` sees the graph end only once TLC has ended, and a TLC that ended
/// before it opened the graph leaves `read` an empty one, never a wait for
/// a writer that will not come. On Linux a FIFO opened for reading and
/// writing at once opens without waiting for another end (fifo(7)). What
/// `read` leaves unread is read and let go before its thread ends, whether
/// it returned early or panicked, so TLC never waits on a pipe no one reads.
#[cfg(target_os = "linux")]
fn graph_read_as_written<R, T: Send>(
    path: &Path,
    tool: impl FnOnce() -> R,
    read: impl FnOnce(&mut dyn BufRead) -> T + Send,
) -> std::io::Result<(R, T)> {
    use rustix::fs::{mkfifoat, Mode, CWD};
    mkfifoat(CWD, path, Mode::RUSR | Mode::WUSR)?;
    let held_open = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let written = std::fs::File::open(path)?;
    let (ran, reading) = std::thread::scope(|scope| {
        let reading = scope.spawn(move || {
            let mut graph = BufReader::with_capacity(GRAPH_BUFFER, written);
            let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&mut graph)));
            let _ = std::io::copy(&mut graph, &mut std::io::sink());
            read
        });
        let ran = tool();
        drop(held_open);
        (ran, reading.join())
    });
    let read = match reading {
        Ok(Ok(read)) => read,
        Ok(Err(panicked)) | Err(panicked) => std::panic::resume_unwind(panicked),
    };
    Ok((ran, read))
}

/// Run `tool`, which runs TLC told to write its graph into `path`, then
/// give `read` the file TLC wrote, or an empty graph where it wrote none.
/// POSIX leaves a FIFO opened for reading and writing at once undefined, which
/// the pipe of Linux rests on, so elsewhere the graph is a file of the run's
/// directory, read once TLC has ended and removed with the directory.
#[cfg(not(target_os = "linux"))]
fn graph_read_as_written<R, T: Send>(
    path: &Path,
    tool: impl FnOnce() -> R,
    read: impl FnOnce(&mut dyn BufRead) -> T + Send,
) -> std::io::Result<(R, T)> {
    let ran = tool();
    let read = match std::fs::File::open(path) {
        Ok(written) => read(&mut BufReader::with_capacity(GRAPH_BUFFER, written)),
        Err(_) => read(&mut std::io::empty()),
    };
    Ok((ran, read))
}

/// What the run numbered `number` that ended with `status`, printed `output`
/// and wrote `graph` answered, given `memory`: a run whose virtual machine
/// ran out of memory is no answer, whatever its status: it ended before its
/// search did, so a verdict read of its status would be read of a search that
/// never finished.
fn answer(
    number: usize,
    status: i32,
    output: String,
    graph: Option<String>,
    memory: Memory,
) -> Result<Answer, FormalError> {
    if ran_out_of_memory(&output) {
        return Err(FormalError::OutOfMemory {
            tool: "TLC".to_string(),
            limit: MemoryLimit::Jvm {
                heap_mb: memory.heap_mb(),
                direct_mb: memory.direct_mb(),
            },
        });
    }
    Ok(Answer {
        run: number,
        status,
        output,
        graph,
    })
}

/// Whether TLC's output says its virtual machine ran out of memory: TLC's own
/// report of it, or the virtual machine's error.
fn ran_out_of_memory(output: &str) -> bool {
    output.contains("Java ran out of memory") || output.contains("java.lang.OutOfMemoryError")
}

/// The command of `run`, in the directory `work` it was staged in.
///
/// `-fp` and `-seed` are [`FINGERPRINT_POLYNOMIAL`] and [`SEED`], so a run
/// on any machine searches its state graph in one order.
/// `-workers` is the count the judge was given, and
/// `-XX:ActiveProcessorCount` makes it the processors the virtual machine
/// sees, which sizes the collector's threads and any pool TLC sizes by them.
/// `-Xmx` and `-XX:MaxDirectMemorySize` are the heap and the memory off the
/// heap of the judge's [`Memory`], and `-Xss` each thread's stack
/// ([`THREAD_STACK_MB`]), so the virtual machine never sizes any of them by
/// the machine it runs on.
/// The program is the pinned runtime's `java`, never one a search path finds.
/// `java.io.tmpdir` is [`TEMPORARY_DIR`] and `-metadir` [`META_DIR`], both in
/// `work`, and `-XX:-UsePerfData` keeps the virtual machine out of the
/// machine's `/tmp`: a run writes only inside its own directory.
pub(crate) fn java_command(run: &Run<'_>, work: &Path) -> Command {
    let workers = run.resources.workers.to_string();
    let memory = run.resources.memory;
    let mut temporary = std::ffi::OsString::from("-Djava.io.tmpdir=");
    temporary.push(work.join(TEMPORARY_DIR));
    let mut command = Command::new(run.tools.java);
    command
        .current_dir(work)
        .arg("-XX:+UseParallelGC")
        .arg("-XX:-UsePerfData")
        .arg(format!("-XX:ActiveProcessorCount={workers}"))
        .arg(format!("-Xmx{}m", memory.heap_mb()))
        .arg(format!("-XX:MaxDirectMemorySize={}m", memory.direct_mb()))
        .arg(format!("-Xss{THREAD_STACK_MB}m"))
        .arg(temporary);
    if let Some(library) = run.tools.library {
        let mut property = std::ffi::OsString::from("-DTLA-Library=");
        property.push(library);
        command.arg(property);
    }
    command
        .arg("-cp")
        .arg(run.tools.jar)
        .arg("tlc2.TLC")
        .args(["-workers", workers.as_str()])
        .args(["-fp", FINGERPRINT_POLYNOMIAL.to_string().as_str()])
        .args(["-seed", SEED.to_string().as_str()])
        .arg("-metadir")
        .arg(work.join(META_DIR));
    if run.write_graph {
        command.args(["-dump", "dot", GRAPH_FILE]);
    }
    command
        .args(["-config", run.config_name])
        .arg(format!("{}.tla", run.module));
    command
}

/// The class of SANY, the parser TLC reads a model's modules with, in the
/// pinned TLC's jar. Run alone it reads one module and every module that one
/// extends or instantiates, and checks nothing of a model.
const SANY_CLASS: &str = "tla2sany.SANY";

/// The status SANY run alone ends with where it read its module. It ends so
/// after a semantic error as well, and with 255 after a parse error or a
/// module it cannot find: measured of 1.7.4 on 2026-12-09, and so in the
/// source of the pinned commit (`tla2sany.drivers.SANY`, which returns a
/// semantic error's status only when asked with `-error-codes`, and ends a
/// parse error with `SanyExitCode.ERROR`). So only its report
/// ([`sany_report`]) says whether it refused a module it ended 0 on.
pub const SANY_READ: i32 = 0;

/// The last lines of what SANY printed that a refusal it printed no report of
/// shows ([`parse_judged`]): the place of its abort and the abort's message.
const REFUSAL_LINES: usize = 4;

/// Read the module `module` of the directory `work` with SANY alone, by
/// `tools`, its virtual machine given `memory`: no configuration and no
/// run, so seconds where a run of a model is minutes
/// (`super::models::Units::Parse`). Its virtual machine's temporary
/// directory is one of its own in `work` (`sany_temporary`), so modules
/// read at once never share the copies of the standard modules SANY makes
/// there.
pub fn parse(
    tools: Tools<'_>,
    work: &Path,
    module: &str,
    memory: Memory,
) -> Result<Answer, FormalError> {
    let temporary = sany_temporary(work, module);
    std::fs::create_dir(&temporary).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot create {}: {e}", temporary.display()),
    })?;
    // Ended with the judge where a signal ends it, as every tool is
    // (`super::ending`).
    let ran = ending::output(
        &mut sany_command(tools, work, module, memory, &temporary),
        &|_line: &str| {},
    )
    .map_err(|e| FormalError::ToolUnavailable {
        tool: "Java".to_string(),
        detail: format!(
            "cannot run the pinned runtime's {}: {e}",
            tools.java.display()
        ),
    })?;
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    answer(
        NO_RUN,
        ran.status.code().unwrap_or(ENDED_BY_SIGNAL),
        output,
        None,
        memory,
    )
}

/// The temporary directory of the virtual machine that reads `module` of
/// `work` with SANY ([`parse`]): a directory of `work` named for the
/// module, so no two modules of one directory are given one.
pub(crate) fn sany_temporary(work: &Path, module: &str) -> PathBuf {
    work.join(format!("{TEMPORARY_DIR}-{module}"))
}

/// The command that reads `module` of `work` with SANY ([`parse`]), its
/// virtual machine's temporary directory `temporary`. The program is the
/// pinned runtime's `java`, the virtual machine sees one processor and is
/// given `memory`'s heap and TLC's stack ([`THREAD_STACK_MB`]), since SANY
/// reads a module by recursion on the Java stack as TLC evaluates one, and
/// writes no file of its performance data; the standard modules of `tools`'
/// library are read beside TLC's where it names one.
pub(crate) fn sany_command(
    tools: Tools<'_>,
    work: &Path,
    module: &str,
    memory: Memory,
    temporary: &Path,
) -> Command {
    let mut property = std::ffi::OsString::from("-Djava.io.tmpdir=");
    property.push(temporary);
    let mut command = Command::new(tools.java);
    command
        .current_dir(work)
        .arg("-XX:+UseSerialGC")
        .arg("-XX:-UsePerfData")
        .arg("-XX:ActiveProcessorCount=1")
        .arg(format!("-Xmx{}m", memory.heap_mb()))
        .arg(format!("-Xss{THREAD_STACK_MB}m"))
        .arg(property);
    if let Some(library) = tools.library {
        let mut property = std::ffi::OsString::from("-DTLA-Library=");
        property.push(library);
        command.arg(property);
    }
    command
        .arg("-cp")
        .arg(tools.jar)
        .arg(SANY_CLASS)
        .arg(format!("{module}.tla"));
    command
}

/// What is wrong with a module SANY read alone ([`parse`]), from the status
/// it ended with and what it printed: SANY's report where it refused the
/// module ([`sany_report`]), a parse error or a semantic error, whatever the
/// status; or, where it ended with another status than [`SANY_READ`] and
/// printed no report the judge reads (a module it could not find), its last
/// lines. Each line of either that says anything, after the other, or that it
/// printed nothing. None where SANY read the module, warnings and all.
pub fn parse_judged(status: i32, output: &str) -> Option<String> {
    let report = sany_report(output);
    if status == SANY_READ && report.is_none() {
        return None;
    }
    let said = report.unwrap_or_else(|| reported(output, REFUSAL_LINES));
    let said: Vec<&str> = said
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if said.is_empty() {
        return Some(format!(
            "SANY refused it, ending {status}, and printed nothing"
        ));
    }
    Some(format!(
        "SANY refused it, ending {status}: {}",
        said.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What SANY run alone printed of a module it could not parse, the
    /// regression of Values.tla that reached main on 2026-12-08: the module,
    /// its error and the residual stack trace, then its abort. It ended 255.
    const SANY_PARSE_ERROR_ALONE: &str = "****** SANY2 Version 2.1 created 24 February 2014

Parsing file /work/Values.tla
***Parse Error***

  Precedence conflict between ops \\lor in block line 201, col 52 to line 201, col 53 of module Values and \\land.

Residual stack trace follows:
Junction Item starting at line 201, column 9.
Definition starting at line 199, column 1.
Module body starting at line 3, column 1.


Fatal errors while parsing TLA+ spec in file Values.tla

tla2sany.semantic.AbortException
*** Abort messages: 1

In module Values

Could not parse module Values from file Values.tla
";

    /// What SANY run alone printed of a module whose semantics it refused, as
    /// a model that defines an operator twice: the module, its error, then a
    /// warning. It ended 0.
    const SANY_SEMANTIC_ERROR_ALONE: &str = "****** SANY2 Version 2.1 created 24 February 2014

Parsing file /work/Turnstile.tla
Parsing file /work/tmp-Turnstile/Naturals.tla
Semantic processing of module Naturals
Semantic processing of module Turnstile
Semantic errors:

*** Errors: 1

line 40, col 1 to line 40, col 7 of module Turnstile

Operator Refines already defined or declared.


*** Warnings: 1

line 40, col 1 to line 40, col 7 of module Turnstile

Multiple declarations or definitions for symbol Refines.
";

    /// What SANY run alone printed of a module that extends one it cannot
    /// find: no report of a parse or a semantic error, and its abort last.
    /// It ended 255.
    const SANY_NOT_FOUND_ALONE: &str = "****** SANY2 Version 2.1 created 24 February 2014

Parsing file /work/Lost.tla
File does not exist: /work/NoSuchModule.tla while looking in these directories: jar:file:/tla2tools.jar!/tla2sany/StandardModules/

Fatal errors while parsing TLA+ spec in file Lost.tla

tla2sany.semantic.AbortException
*** Abort messages: 1

Unknown location

Cannot find source file for module NoSuchModule imported in module Lost.
";

    /// What SANY run alone printed of a module it read.
    const SANY_READ_ALONE: &str = "****** SANY2 Version 2.1 created 24 February 2014

Parsing file /work/Good.tla
Parsing file /work/tmp-Good/Naturals.tla
Semantic processing of module Naturals
Semantic processing of module Good
";

    /// Turns red if a module SANY refuses is read as one it read: a parse
    /// error, after which it ends 255, or a semantic error, after which it
    /// ends 0 and only its report says so; or if a module it read, warnings
    /// and all, is refused.
    #[test]
    fn a_module_sany_read_alone_is_refused_by_its_report_whatever_its_status() {
        assert_eq!(
            parse_judged(255, SANY_PARSE_ERROR_ALONE).as_deref(),
            Some(
                "SANY refused it, ending 255: Parsing file /work/Values.tla; ***Parse Error***; \
                 Precedence conflict between ops \\lor in block line 201, col 52 to line 201, \
                 col 53 of module Values and \\land."
            )
        );
        assert_eq!(
            parse_judged(SANY_READ, SANY_SEMANTIC_ERROR_ALONE).as_deref(),
            Some(
                "SANY refused it, ending 0: Semantic processing of module Turnstile; \
                 Semantic errors:; *** Errors: 1; line 40, col 1 to line 40, col 7 of module \
                 Turnstile; Operator Refines already defined or declared."
            )
        );
        assert_eq!(parse_judged(SANY_READ, SANY_READ_ALONE), None);
        let warned = "Semantic processing of module X\n\
                      Semantic errors:\n\
                      \n\
                      *** Warnings: 1\n\
                      \n\
                      line 3, col 1 to line 3, col 9 of module X\n";
        assert_eq!(parse_judged(SANY_READ, warned), None);
    }

    /// Turns red if a module SANY ended on without a report of an error is
    /// read as one it read, or the refusal loses the message of its abort or
    /// says nothing where SANY printed nothing.
    #[test]
    fn a_module_sany_aborted_on_without_a_report_is_refused_by_its_last_lines() {
        assert_eq!(
            parse_judged(255, SANY_NOT_FOUND_ALONE).as_deref(),
            Some(
                "SANY refused it, ending 255: Unknown location; Cannot find source file for \
                 module NoSuchModule imported in module Lost."
            )
        );
        assert_eq!(
            parse_judged(ENDED_BY_SIGNAL, "").as_deref(),
            Some("SANY refused it, ending -1, and printed nothing")
        );
    }

    /// Turns red if SANY is run on another runtime than the pinned one, given
    /// the machine's temporary directory or one another module is given, left
    /// without the library a model that extends Apalache's modules reads, or
    /// handed another class or file than SANY's and the module's.
    #[test]
    fn sany_reads_one_module_on_the_pinned_runtime_in_a_directory_of_its_own() {
        let tools = Tools {
            java: Path::new("/opt/jre/bin/java"),
            jar: Path::new("tla2tools.jar"),
            library: Some(Path::new("/opt/apalache/modules")),
        };
        let work = Path::new("/work");
        let memory = Memory::of_total(MEMORY_FLOOR_MB);
        let arguments = |module: &str| -> Vec<String> {
            let temporary = sany_temporary(work, module);
            let built = sany_command(tools, work, module, memory, &temporary);
            assert_eq!(
                Path::new(built.get_program()),
                Path::new("/opt/jre/bin/java")
            );
            assert_eq!(built.get_current_dir(), Some(work));
            built
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let values = arguments("Values");
        let effects = arguments("Effects");
        for (args, module) in [(&values, "Values"), (&effects, "Effects")] {
            let class = args.iter().position(|arg| arg == SANY_CLASS);
            let temporary = format!("-Djava.io.tmpdir=/work/tmp-{module}");
            let property = args.iter().position(|arg| *arg == temporary);
            assert!(property.is_some() && property < class, "{args:?}");
            assert!(
                args.iter()
                    .any(|arg| arg == "-DTLA-Library=/opt/apalache/modules"),
                "{args:?}"
            );
            assert!(
                args.iter()
                    .any(|arg| arg == &format!("-Xss{THREAD_STACK_MB}m")),
                "{args:?}"
            );
            assert!(args.iter().any(|arg| arg == "-XX:-UsePerfData"), "{args:?}");
            let jar = args.iter().position(|arg| arg == "-cp").map(|at| at + 1);
            assert_eq!(
                jar.and_then(|at| args.get(at)).map(String::as_str),
                Some("tla2tools.jar"),
                "{args:?}"
            );
            assert_eq!(
                args.last().map(String::as_str),
                Some(format!("{module}.tla").as_str()),
                "{args:?}"
            );
        }
        assert_ne!(
            sany_temporary(work, "Values"),
            sany_temporary(work, "Effects")
        );
    }

    /// A run that ended in an evaluation error: the message, the expressions
    /// TLC was evaluating, then the behaviour that reached it, longer than
    /// the lines a report keeps.
    const EVALUATION_ERROR: &str = "Starting... (2026-12-02 18:27:21)
Computing initial states...
Error: TLC threw an unexpected exception.
This was probably caused by an error in the spec or model.
The exception was a java.lang.RuntimeException
: Attempted to apply function:
<<1, 2>>
to argument 3, which is not in the domain of the function.
The error occurred when TLC was evaluating the nested
expressions at the following positions:
0. Line 26, column 9 to line 29, column 22 in M
1. Line 103, column 31 to line 103, column 110 in Checked

Error: The behavior up to this point is:
State 1: <Initial predicate>
/\\ x = 1
/\\ y = 2
State 2: <Next line 9, col 1 to line 9, col 20 of module M>
/\\ x = 2
/\\ y = 3
67 states generated, 67 distinct states found, 67 states left on queue.
Finished in 01s at (2026-12-02 18:27:22)";

    /// Turns red if the report of a run that ended in an error of TLC's own
    /// is its last lines alone (the behaviour, which says nothing of the
    /// error), or the report of a run with no error gains anything.
    #[test]
    fn a_report_carries_the_error_tlc_named_above_its_last_lines() {
        let shown = reported(EVALUATION_ERROR, 4);
        for expected in [
            "Error: TLC threw an unexpected exception.",
            "to argument 3, which is not in the domain of the function.",
            "The error occurred when TLC was evaluating the nested",
            "1. Line 103, column 31 to line 103, column 110 in Checked",
            "Error: The behavior up to this point is:",
            "...\n/\\ x = 2\n/\\ y = 3\n67 states generated",
        ] {
            assert!(shown.contains(expected), "missing {expected:?} in\n{shown}");
        }
        assert!(!shown.contains("State 1:"), "{shown}");
        assert!(!shown.contains("Computing initial states"), "{shown}");
        let held = "Model checking completed. No error has been found.\n\
                    9 states generated, 5 distinct states found, 0 states left on queue.\n\
                    Finished in 00s";
        assert_eq!(
            reported(held, 2),
            "9 states generated, 5 distinct states found, 0 states left on queue.\nFinished in 00s"
        );
        let long = format!("Error: x\n{}\nend", "a\n".repeat(100));
        assert_eq!(reported(&long, 1).lines().count(), ERROR_BLOCK_LINES + 2);
    }

    /// A run whose module SANY could not parse: the file SANY was parsing,
    /// its error, the residual stack trace, then SANY's abort and TLC's.
    const PARSE_ERROR: &str = "TLC2 Version 2.18 of 20 March 2023 (rev: 3ea3222)
Running breadth-first search Model-Checking with fp 0 and seed 0 with 1 worker on 1 cores with 170MB heap and 86MB offheap memory [pid: 4242] (Linux 6.8.0 amd64, Eclipse Adoptium 21.0.5 x86_64, OffHeapDiskFPSet, DiskStateQueue).
Parsing file /tmp/tlc-1/XChecked.tla
Parsing file /tmp/tlc-1/X.tla
***Parse Error***
Encountered \"NoEvent\" at line 32, column 45 and token \"}\"

Residual stack trace follows:
Set enumeration starting at line 32, column 44.
IF THEN ELSE starting at line 32, column 12.
Definition starting at line 32, column 1.
Module body starting at line 3, column 1.


Fatal errors while parsing TLA+ spec in file X

tla2sany.semantic.AbortException
*** Abort messages: 1

In module X

Could not parse module X from file /tmp/tlc-1/X.tla


Error: Parsing or semantic analysis failed.
Finished in 00s at (2026-12-05 02:30:00)";

    /// A run whose module SANY parsed and refused in its semantics: the module
    /// SANY was processing, its errors, a warning, then TLC's lines.
    const SEMANTIC_ERROR: &str = "TLC2 Version 2.18 of 20 March 2023 (rev: 3ea3222)
Parsing file /tmp/tlc-2/X.tla
Parsing file /tmp/tlc-2/tmp/Naturals.tla
Semantic processing of module Naturals
Semantic processing of module X
Semantic errors:

*** Errors: 1

line 32, col 45 to line 32, col 51 of module X

Unknown operator: `NoEvent'.



*** Warnings: 1

line 3, col 1 to line 3, col 9 of module X

Multiply-defined symbol 'Init'.



Error: Parsing or semantic analysis failed.
Finished in 00s at (2026-12-05 02:30:00)";

    /// Turns red if SANY's report of a parse error loses the file it was
    /// parsing or the error, keeps the residual stack trace or the abort
    /// after it, or is not what a report of the run shows.
    #[test]
    fn sanys_report_of_a_parse_error_is_its_file_and_its_error() {
        let expected = "Parsing file /tmp/tlc-1/X.tla\n\
                        ***Parse Error***\n\
                        Encountered \"NoEvent\" at line 32, column 45 and token \"}\"";
        assert_eq!(sany_report(PARSE_ERROR).as_deref(), Some(expected));
        assert_eq!(reported(PARSE_ERROR, 25), expected);
    }

    /// Turns red if SANY's report of a semantic error loses the module it was
    /// processing, the count of its errors or an error's place or message,
    /// keeps the warnings after them or TLC's lines, or is not what a report
    /// of the run shows.
    #[test]
    fn sanys_report_of_a_semantic_error_is_its_module_and_its_errors() {
        let expected = "Semantic processing of module X\n\
                        Semantic errors:\n\
                        \n\
                        *** Errors: 1\n\
                        \n\
                        line 32, col 45 to line 32, col 51 of module X\n\
                        \n\
                        Unknown operator: `NoEvent'.";
        assert_eq!(sany_report(SEMANTIC_ERROR).as_deref(), Some(expected));
        assert_eq!(reported(SEMANTIC_ERROR, 25), expected);
    }

    /// Turns red if the one line of a run SANY refused loses the module, the
    /// place or the message of an error, keeps a blank line of the report, or
    /// says nothing where SANY printed no report.
    #[test]
    fn a_run_sany_refused_is_one_line_of_what_sany_said() {
        assert_eq!(
            sany_refusal(SEMANTIC_ERROR),
            "SANY refused a module, so TLC checked nothing: Semantic processing of module X; \
             Semantic errors:; *** Errors: 1; line 32, col 45 to line 32, col 51 of module X; \
             Unknown operator: `NoEvent'."
        );
        assert_eq!(
            sany_refusal(PARSE_ERROR),
            "SANY refused a module, so TLC checked nothing: Parsing file /tmp/tlc-1/X.tla; \
             ***Parse Error***; Encountered \"NoEvent\" at line 32, column 45 and token \"}\""
        );
        assert_eq!(
            sany_refusal("Error: Parsing or semantic analysis failed."),
            "SANY refused a module, so TLC checked nothing: it printed no report the judge reads"
        );
    }

    /// Turns red if a report of a run SANY refused nothing in is taken for
    /// SANY's (an evaluation error, a run that held, a report of warnings
    /// alone), so a report of it would lose TLC's own error and its last
    /// lines.
    #[test]
    fn a_run_sany_refused_nothing_in_has_no_report_of_sany() {
        assert_eq!(sany_report(EVALUATION_ERROR), None);
        let held = "Model checking completed. No error has been found.\n\
                    Finished in 00s";
        assert_eq!(sany_report(held), None);
        let warned = "Semantic processing of module X\n\
                      Semantic errors:\n\
                      \n\
                      *** Warnings: 1\n\
                      \n\
                      line 3, col 1 to line 3, col 9 of module X\n";
        assert_eq!(sany_report(warned), None);
        let shown = reported(EVALUATION_ERROR, 4);
        assert!(
            shown.contains("Error: TLC threw an unexpected exception."),
            "{shown}"
        );
    }

    #[test]
    fn the_workers_are_a_count_and_never_tlcs_auto() {
        assert_eq!(
            workers_spec("3"),
            Ok(NonZeroUsize::new(3).expect("3 is not 0"))
        );
        assert_eq!(workers_spec("auto"), Ok(available_workers()));
        for refused in ["0", "-1", "", "two", "1.5"] {
            assert!(workers_spec(refused).is_err(), "{refused:?}");
        }
    }

    /// Turns red if a count under the floor, or anything but a count and
    /// `auto`, is taken as the memory a judge is given.
    #[test]
    fn the_memory_is_a_count_of_megabytes_from_the_floor_or_auto() {
        assert_eq!(memory_spec("4096"), Ok(Memory::of_total(4096)));
        assert_eq!(memory_spec("512"), Ok(Memory::of_total(512)));
        let auto = memory_spec("auto").expect("auto never fails");
        assert!(
            auto.heap_mb() >= Memory::of_total(MEMORY_FLOOR_MB).heap_mb(),
            "{auto:?}"
        );
        for refused in ["0", "100", "511", "-1", "x", "", "1.5"] {
            assert!(memory_spec(refused).is_err(), "{refused:?}");
        }
        let under = memory_spec("100").expect_err("100 is under the floor");
        assert!(under.contains("512"), "{under}");
    }

    /// Turns red if the split moves: the overhead, the heap's two thirds of
    /// the rest, or a megabyte lost or given twice.
    #[test]
    fn a_total_is_split_into_the_heap_the_store_off_it_and_the_overhead() {
        let memory = Memory::of_total(4096);
        // The overhead is max(256, 4096 / 10) = 409, the rest 3687, its two
        // thirds 2458 and the last third 1229.
        assert_eq!((memory.heap_mb(), memory.direct_mb()), (2458, 1229));
        assert_eq!(memory.heap_mb() + memory.direct_mb() + 409, 4096);
        let floor = Memory::of_total(MEMORY_FLOOR_MB);
        // The overhead is its least, 256; the rest 256 is 170 and 86.
        assert_eq!((floor.heap_mb(), floor.direct_mb()), (170, 86));
        assert_eq!(floor.heap_mb() + floor.direct_mb() + 256, MEMORY_FLOOR_MB);
        assert_eq!(
            (memory.total_mb(), floor.total_mb()),
            (4096, MEMORY_FLOOR_MB)
        );
    }

    /// Turns red if a split for a virtual machine beside a solver does not
    /// give the heap a third of what the overhead leaves and the solver the
    /// rest, moves the overhead, or loses the total it is of.
    #[test]
    fn a_split_beside_a_solver_gives_the_solver_two_thirds_of_the_rest() {
        let memory = Memory::of_total(24576);
        // The overhead is 2457 and the rest 22119: 14746 and 7373 for TLC.
        assert_eq!((memory.heap_mb(), memory.direct_mb()), (14746, 7373));
        let beside = memory.solver_first();
        assert_eq!((beside.heap_mb(), beside.direct_mb()), (7373, 14746));
        assert_eq!(beside.heap_mb() + beside.direct_mb() + 2457, 24576);
        assert_eq!(beside.total_mb(), 24576);
        let floor = Memory::of_total(MEMORY_FLOOR_MB).solver_first();
        assert_eq!((floor.heap_mb(), floor.direct_mb()), (85, 171));
    }

    const MEMINFO: &str = "MemTotal:       32768000 kB\n\
                           MemFree:         1024000 kB\n\
                           MemAvailable:   16384000 kB\n";

    /// Turns red if `auto` reads past a cgroup's limit, takes a level that
    /// sets none for a limit, or does not fall back to the memory available.
    #[test]
    fn auto_is_the_smallest_cgroup_limit_or_else_the_memory_available() {
        // 16384000 kB available is 16000 megabytes.
        assert_eq!(allowed_megabytes(&[], Some(MEMINFO)), Some(16000));
        assert_eq!(
            allowed_megabytes(&["max\n", "2147483648\n"], Some(MEMINFO)),
            Some(2048)
        );
        assert_eq!(
            allowed_megabytes(&["max\n", "max\n"], Some(MEMINFO)),
            Some(16000)
        );
        assert_eq!(
            allowed_megabytes(&["8589934592\n", "4294967296\n", "max\n"], Some(MEMINFO)),
            Some(4096)
        );
        assert_eq!(
            allowed_megabytes(&["68719476736\n"], Some(MEMINFO)),
            Some(16000)
        );
        assert_eq!(allowed_megabytes(&["2147483648\n"], None), Some(2048));
        assert_eq!(allowed_megabytes(&["max\n"], None), None);
        assert_eq!(
            unified_cgroup("0::/system.slice/judge.service\n"),
            Some("/system.slice/judge.service")
        );
        assert_eq!(unified_cgroup("4:memory:/judge\n"), None);
    }

    /// Turns red if the virtual machine is left to size its heap or the
    /// memory off it by the machine it runs on.
    #[test]
    fn tlcs_virtual_machine_is_given_the_memory_the_judge_was() {
        let run = Run {
            tools: Tools {
                java: Path::new("/opt/jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources: Path::new("."),
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(4096),
            },
            write_graph: false,
        };
        let built = java_command(&run, Path::new("."));
        let args: Vec<String> = built
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|arg| arg == "-Xmx2458m"), "{args:?}");
        assert!(
            args.iter()
                .any(|arg| arg == "-XX:MaxDirectMemorySize=1229m"),
            "{args:?}"
        );
        let class_path = args.iter().position(|arg| arg == "-cp");
        let heap = args.iter().position(|arg| arg.starts_with("-Xmx"));
        assert!(heap < class_path, "{args:?}");
    }

    /// Turns red if a run that ran out of memory is read as an answer, whose
    /// status a judge would take for a verdict, or is reported as a tool
    /// that is missing, which a consumer may skip.
    #[test]
    fn a_run_that_ran_out_of_memory_is_no_answer() {
        use crate::forge::diagnostic::ToDiagnostics;

        let memory = Memory::of_total(4096);
        let liveness = "Checking temporal properties for the current state space\n\
                        Error: Java ran out of memory during liveness checking.\n";
        let refused = match answer(1, LIVENESS, liveness.to_string(), None, memory) {
            Err(refused) => refused,
            Ok(answered) => panic!("an answer of status {}", answered.status),
        };
        assert_eq!(refused.exit_code(), 15, "{refused:?}");
        match &refused {
            FormalError::OutOfMemory { tool, limit } => {
                assert_eq!(tool, "TLC");
                assert_eq!(
                    *limit,
                    MemoryLimit::Jvm {
                        heap_mb: 2458,
                        direct_mb: 1229
                    }
                );
            }
            other => panic!("not formal/tool-out-of-memory: {other:?}"),
        }
        let shown = refused.to_string();
        assert!(shown.contains("--memory"), "{shown}");
        let thrown = "Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space";
        assert!(matches!(
            answer(2, -1, thrown.to_string(), None, memory),
            Err(FormalError::OutOfMemory { .. })
        ));
        let held = answer(
            3,
            HOLDS,
            "Model checking completed. No error has been found.".to_string(),
            None,
            memory,
        )
        .expect("a run that ended is an answer");
        assert_eq!((held.run, held.status), (3, HOLDS));
    }

    #[test]
    fn tlc_and_its_virtual_machine_are_given_the_workers_the_judge_was() {
        let run = Run {
            tools: Tools {
                java: Path::new("/opt/jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources: Path::new("."),
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::new(2).expect("2 is not 0"),
                memory: Memory::of_total(4096),
            },
            write_graph: false,
        };
        let built = java_command(&run, Path::new("."));
        let args: Vec<String> = built
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let after = |flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|at| args.get(at + 1))
                .cloned()
        };
        assert_eq!(after("-workers").as_deref(), Some("2"), "{args:?}");
        assert!(
            args.iter().any(|arg| arg == "-XX:ActiveProcessorCount=2"),
            "{args:?}"
        );
        assert!(!args.iter().any(|arg| arg == "auto"), "{args:?}");
    }

    /// Turns red if a run leaves TLC to draw its fingerprint polynomial or
    /// its seed, and so the run it reports of a temporal violation.
    #[test]
    fn tlc_is_given_one_fingerprint_polynomial_and_one_seed() {
        let run = Run {
            tools: Tools {
                java: Path::new("/opt/jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources: Path::new("."),
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(MEMORY_FLOOR_MB),
            },
            write_graph: false,
        };
        let built = java_command(&run, Path::new("."));
        let args: Vec<String> = built
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let after = |flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|at| args.get(at + 1))
                .cloned()
        };
        assert_eq!(after("-fp").as_deref(), Some("0"), "{args:?}");
        assert_eq!(after("-seed").as_deref(), Some("0"), "{args:?}");
        // Turns red if a thread's stack is left to the virtual machine's
        // default, which a refinement of Appendix D overflows.
        assert!(
            args.iter()
                .any(|arg| arg == &format!("-Xss{THREAD_STACK_MB}m")),
            "{args:?}"
        );
    }

    #[test]
    fn tlc_runs_on_the_pinned_runtime_and_never_a_java_the_search_path_finds() {
        let run = Run {
            tools: Tools {
                java: Path::new("/opt/jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: Some(Path::new("/opt/apalache/modules")),
            },
            sources: Path::new("."),
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(MEMORY_FLOOR_MB),
            },
            write_graph: false,
        };
        let built = java_command(&run, Path::new("."));
        assert_eq!(
            Path::new(built.get_program()),
            Path::new("/opt/jre/bin/java")
        );
        let args: Vec<String> = built
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.iter()
                .any(|arg| arg == "-DTLA-Library=/opt/apalache/modules"),
            "{args:?}"
        );
        let jar = args.iter().position(|arg| arg == "-cp").map(|at| at + 1);
        assert_eq!(
            jar.and_then(|at| args.get(at)).map(String::as_str),
            Some("tla2tools.jar"),
            "{args:?}"
        );
    }

    /// Turns red if a run's virtual machine is left the machine's temporary
    /// directory, where TLC's parser copies the standard modules every run
    /// reads and deletes them as its run ends, or TLC writes its states
    /// outside the run's own directory, or two runs are given one of either.
    #[test]
    fn a_run_writes_only_inside_its_own_directory() {
        let run = Run {
            tools: Tools {
                java: Path::new("/opt/jre/bin/java"),
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources: Path::new("."),
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(MEMORY_FLOOR_MB),
            },
            write_graph: false,
        };
        let arguments = |work: &Path| -> Vec<String> {
            let built = java_command(&run, work);
            assert_eq!(built.get_current_dir(), Some(work));
            built
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let first = arguments(Path::new("/work/first"));
        let second = arguments(Path::new("/work/second"));
        for (args, work) in [(&first, "/work/first"), (&second, "/work/second")] {
            let temporary = format!("-Djava.io.tmpdir={work}/tmp");
            let property = args.iter().position(|arg| *arg == temporary);
            let class = args.iter().position(|arg| arg == "tlc2.TLC");
            assert!(
                property.is_some() && property < class,
                "the virtual machine is given its own temporary directory: {args:?}"
            );
            let metadir = args.iter().position(|arg| arg == "-metadir");
            assert!(metadir > class, "{args:?}");
            assert_eq!(
                metadir.and_then(|at| args.get(at + 1)).map(String::as_str),
                Some(format!("{work}/states").as_str()),
                "{args:?}"
            );
            assert!(args.iter().any(|arg| arg == "-XX:-UsePerfData"), "{args:?}");
        }
        assert_ne!(first, second, "two runs are given one directory");
    }

    #[test]
    fn the_last_count_of_distinct_states_is_read() {
        assert_eq!(distinct_states("7 distinct states found"), Some(7));
        assert_eq!(
            distinct_states("Progress: 3 distinct states found\n12 states generated, 9 distinct states found, 0 states left on queue."),
            Some(9)
        );
        assert_eq!(distinct_states("nothing"), None);
    }

    /// Turns red if the depth is read from anything but the line TLC prints
    /// after a complete search, if a report without it is given a depth, or
    /// if the digits of another count are taken for it.
    #[test]
    fn the_depth_of_the_complete_search_is_read() {
        let held = "Model checking completed. No error has been found.\n\
                    40 states generated, 17 distinct states found, 0 states left on queue.\n\
                    The depth of the complete state graph search is 9.\n\
                    The average outdegree of the complete state graph is 1 (minimum is 0, the maximum 3 and the 95th percentile is 2).\n\
                    Finished in 01s";
        assert_eq!(search_depth(held), Some(9));
        assert_eq!(
            search_depth("The depth of the complete state graph search is 1."),
            Some(1)
        );
        assert_eq!(
            search_depth(
                "The depth of the complete state graph search is 3.\n\
                 The depth of the complete state graph search is 12."
            ),
            Some(12)
        );
        assert_eq!(
            search_depth("40 states generated, 17 distinct states found, 0 states left on queue."),
            None
        );
        assert_eq!(
            search_depth("The depth of the complete state graph search is ."),
            None
        );
        assert_eq!(search_depth("nothing"), None);
        let answer = Answer {
            run: 1,
            status: HOLDS,
            output: held.to_string(),
            graph: None,
        };
        assert_eq!(
            (answer.distinct_states(), answer.search_depth()),
            (Some(17), Some(9))
        );
    }

    #[test]
    fn the_violated_invariants_are_read_in_order() {
        assert_eq!(
            violated_invariants("Error: Invariant Safe is violated."),
            vec!["Safe".to_string()]
        );
        assert_eq!(
            violated_invariants("Invariant Other is violated. Invariant Safe is violated."),
            vec!["Other", "Safe"]
        );
        assert!(violated_invariants("Invariant Safe holds").is_empty());
    }

    /// Turns red if a variable TLC names unassigned is not read, or one is
    /// read where TLC names no successor state it could not complete.
    #[test]
    fn the_unassigned_variables_are_read_in_order() {
        assert_eq!(
            unassigned_variables(
                "Error: Successor state is not completely specified by action Tx of the \
                 next-state relation. The following variable is not defined: state.\n\
                 Error: The behavior up to this point is:"
            ),
            Some(vec!["state".to_string()])
        );
        assert_eq!(
            unassigned_variables(
                "Error: Successor state is not completely specified by the next-state action. \
                 The following variables are not defined: state, world.\n"
            ),
            Some(vec!["state".to_string(), "world".to_string()])
        );
        assert_eq!(
            unassigned_variables("Model checking completed. No error has been found."),
            None
        );
    }

    /// Turns red if a state's line of the graph is read past its label's
    /// closing quote (into the tooltip of the whole state TLC writes after
    /// it), a quote or a backslash TLC escaped ends the label, a state the
    /// run starts in is not told from one it reaches, a line of a step, of
    /// the graph's head or of its levels is read as a state's, or a step is
    /// read otherwise than as the two fingerprints it joins.
    #[test]
    fn a_state_of_the_graph_is_its_label_up_to_the_quote_tlc_did_not_escape() {
        let started = DotState::of(
            r#"-12 [label="/\\ sce_holds_1 = TRUE\n/\\ sce_holds_2 = FALSE",style = filled]"#,
        )
        .expect("a state");
        assert_eq!(started.fingerprint, "-12");
        assert_eq!(
            started.label,
            r#"/\\ sce_holds_1 = TRUE\n/\\ sce_holds_2 = FALSE"#
        );
        assert!(started.initial());
        let reached = DotState::of(
            r#"34 [label="sce_holds = FALSE",tooltip="/\\ x = \"a\\\"b\"\n/\\ sce_holds = FALSE"];"#,
        )
        .expect("a state");
        assert_eq!(reached.fingerprint, "34");
        assert_eq!(reached.label, "sce_holds = FALSE");
        assert!(!reached.initial());
        let quoted = DotState::of(r#"5 [label="/\\ s = \"a\\\\\"\n/\\ x = 1",tooltip="t"];"#)
            .expect("a state");
        assert_eq!(quoted.label, r#"/\\ s = \"a\\\\\"\n/\\ x = 1"#);
        assert_eq!(dot_unescaped(quoted.label), "/\\ s = \"a\\\\\"\n/\\ x = 1");
        for line in [
            "1 -> 2;",
            "strict digraph DiskGraph {",
            "digraph DiskGraph {",
            "node [shape=box,style=rounded]",
            "{rank = same; 1;2;}",
            "}",
            r#"7 [label="no closing quote"#,
            r#"8 [label="ends in an escape\""#,
        ] {
            assert_eq!(DotState::of(line), None, "{line}");
        }
        assert_eq!(dot_step("-1 -> 22;"), Some(("-1", "22")));
        assert_eq!(
            dot_step(r#"1 -> 2 [label="Next",color="black",fontcolor="black"];"#),
            Some(("1", "2"))
        );
        assert_eq!(dot_step(r#"1 [label="x = 1"]"#), None);
        assert_eq!(dot_step("{rank = same; 1;2;}"), None);
        assert_eq!(dot_step("-> 2;"), None);
    }

    /// A run of `java` as TLC over the modules of `sources`, asked for its
    /// graph.
    #[cfg(target_os = "linux")]
    fn graph_run<'a>(java: &'a Path, sources: &'a Path) -> Run<'a> {
        Run {
            tools: Tools {
                java,
                jar: Path::new("tla2tools.jar"),
                library: None,
            },
            sources,
            module: "M",
            config_name: "M.cfg",
            config_text: "",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(4096),
            },
            write_graph: true,
        }
    }

    /// Turns red if the graph a run is asked for is written to the disk (the
    /// defect: TLC wrote it whole into a file of the run's directory, 21 GB
    /// of one consumer's in 16 minutes, read once TLC had ended), or if what
    /// TLC writes into it is not read whole and in its order, as lines or as
    /// the answer's text.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_graph_is_read_out_of_a_pipe_as_tlc_writes_it() {
        let tools = ending::tests::tool_dir();
        let java = ending::tests::fake_tlc(
            tools.path(),
            "if [ -p graph.dot ]; then echo 'the graph is a pipe'; fi\n\
             printf 'strict digraph DiskGraph {\\n1 [label=\"x = 1\"]\\n1 -> 1;\\n}' > graph.dot",
        );
        let sources = WorkDir::new("test-graph-sources").expect("a working directory");
        let asked = graph_run(&java, sources.path());
        let (answer, lines) = run_reading(&asked, |graph| {
            graph
                .lines()
                .collect::<Result<Vec<String>, _>>()
                .expect("text")
        })
        .expect("an answer");
        assert_eq!(answer.status, HOLDS, "{}", answer.output);
        assert!(
            answer.output.contains("the graph is a pipe"),
            "{}",
            answer.output
        );
        assert_eq!(
            lines,
            [
                "strict digraph DiskGraph {",
                "1 [label=\"x = 1\"]",
                "1 -> 1;",
                "}"
            ]
        );
        assert_eq!(
            run(&asked).expect("an answer").graph.as_deref(),
            Some("strict digraph DiskGraph {\n1 [label=\"x = 1\"]\n1 -> 1;\n}")
        );
    }

    /// Turns red if a run whose TLC ends before it opens the graph it was
    /// asked for (a virtual machine that does not start, a jar it does not
    /// find) leaves its reader waiting on the pipe for a writer that will not
    /// come, so the run never ends, gives the reader anything to read, or
    /// gives the answer a graph.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_run_that_writes_no_graph_gives_an_empty_one_and_ends() {
        let tools = ending::tests::tool_dir();
        let java = ending::tests::fake_tlc(tools.path(), "exit 1");
        let sources = WorkDir::new("test-graph-sources").expect("a working directory");
        let asked = graph_run(&java, sources.path());
        let (answer, read) = run_reading(&asked, |graph| {
            let mut text = String::new();
            std::io::Read::read_to_string(graph, &mut text).map(|_| text)
        })
        .expect("an answer");
        assert_eq!(answer.status, 1, "{}", answer.output);
        assert!(read.expect("text").is_empty());
        assert_eq!(run(&asked).expect("an answer").graph, None);
    }

    /// Turns red if what a reader of the graph leaves unread, where it
    /// returns early or panics, stays in the pipe: TLC, writing on, waits on
    /// it once it is full and the run never ends. The graph here is many
    /// times what a pipe holds; a reader's panic is the run's.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_reader_that_stops_early_leaves_tlc_to_end() {
        let tools = ending::tests::tool_dir();
        let java = ending::tests::fake_tlc(
            tools.path(),
            "seq 1 200000 > graph.dot\necho 'the graph is written'",
        );
        let sources = WorkDir::new("test-graph-sources").expect("a working directory");
        let asked = graph_run(&java, sources.path());
        let (answer, first) = run_reading(&asked, |graph| {
            let mut line = String::new();
            graph.read_line(&mut line).map(|_| line)
        })
        .expect("an answer");
        assert_eq!(first.expect("a line"), "1\n");
        assert_eq!(answer.status, HOLDS, "{}", answer.output);
        assert!(
            answer.output.contains("the graph is written"),
            "{}",
            answer.output
        );
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_reading(&asked, |_| -> usize {
                panic!("the reader of the graph fails")
            })
        }));
        assert!(panicked.is_err(), "the reader's panic is lost");
    }

    /// A dial that counts to 3 and stays there.
    const DIAL: &str = "---- MODULE Dial ----\nEXTENDS Naturals\nVARIABLE x\nvars == <<x>>\n\
                        Init == x = 0\nNext == x' = IF x < 3 THEN x + 1 ELSE 3\n====\n";

    /// docs/adr/0115, D15: the graph TLC writes into the pipe decides each
    /// check of a module as the graph TLC wrote whole into a file, read once
    /// it had ended, decides it. The module is the dial ([`DIAL`]): `x = 3`
    /// stays possible from every state and `x = 0` does not, `x <= 3` holds
    /// in every state and `x < 3` does not. The run of the pipe is given the
    /// carrying module's `ALIAS` (`models::with_alias`) and the run of the
    /// file is not, so its labels are the whole states. Turns red if a line of
    /// the graph is lost, added or moved on its way through the pipe, so a
    /// predicate is decided or a state counted otherwise than over the file. The gate formal-models runs it by name with `--ignored`,
    /// where the pinned tools are (`ignored_tests` in its registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn a_graph_read_out_of_the_pipe_decides_as_the_file_tlc_wrote_did() {
        use crate::formal::models::{
            carrying_module_each, decided_over_graph, labelled, Labelled, Over,
        };
        let admitted =
            Admitted::pinned(&toolchain::pinned(), false).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-graph-dial").expect("a working directory");
        std::fs::write(sources.path().join("Dial.tla"), DIAL).expect("the module is written");
        let predicates = ["x = 3", "x = 0", "x <= 3", "x < 3"];
        let over = [Over::Possible, Over::Possible, Over::Every, Over::Every];
        let carried = "DialPossible";
        let text = carrying_module_each(carried, "Dial", &predicates, ("Init", "Next", "vars"));
        let config = "SPECIFICATION PossibleSpec\n";
        let resources = Resources {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(2048),
        };
        let piped = decided_over_graph(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            config,
            resources,
            &over,
        )
        .expect("TLC runs")
        .expect("a graph is read");

        // The graph as TLC wrote it before it was given a pipe: whole, into a
        // file of the run's directory, read once TLC had ended.
        let work = WorkDir::new("test-graph-file").expect("a working directory");
        stage_modules(
            sources.path(),
            work.path(),
            &[
                (format!("{carried}.tla"), text.clone()),
                (format!("{carried}.cfg"), config.to_string()),
            ],
        )
        .expect("the modules are staged");
        std::fs::create_dir(work.path().join(TEMPORARY_DIR)).expect("a temporary directory");
        let config_name = format!("{carried}.cfg");
        let asked = Run {
            tools: admitted.tools(),
            sources: sources.path(),
            module: carried,
            config_name: &config_name,
            config_text: config,
            extra: &[],
            resources,
            write_graph: true,
        };
        let ran = java_command(&asked, work.path())
            .output()
            .expect("TLC runs");
        let output = String::from_utf8_lossy(&ran.stdout);
        assert_eq!(ran.status.code(), Some(HOLDS), "{output}");
        let written = work.path().join(GRAPH_FILE);
        assert!(
            std::fs::metadata(&written).expect("a graph").is_file(),
            "the graph is a file"
        );
        let variables: Vec<String> = (1..=predicates.len())
            .map(|n| format!("sce_holds_{n}"))
            .collect();
        let filed = labelled(
            BufReader::new(std::fs::File::open(&written).expect("a graph")),
            &variables,
            &over,
        )
        .expect("a graph is read");
        assert_eq!(
            filed,
            Labelled {
                states: 4,
                held: vec![true, false, true, false]
            }
        );
        assert_eq!(distinct_states(&output), Some(4), "{output}");
        assert_eq!(piped, filed.held);
    }

    /// The graph TLC writes of `carried` (the module `text`) under the
    /// configuration `config`, over the modules of `sources`, read whole; the
    /// run must hold.
    fn graph_whole(
        tools: Tools<'_>,
        sources: &Path,
        (carried, text): (&str, &str),
        config: &str,
        resources: Resources,
    ) -> String {
        let extra = [(format!("{carried}.tla"), text.to_string())];
        let config_name = format!("{carried}.cfg");
        let asked = Run {
            tools,
            sources,
            module: carried,
            config_name: &config_name,
            config_text: config,
            extra: &extra,
            resources,
            write_graph: true,
        };
        let (answer, graph) = run_reading(&asked, |graph| {
            let mut text = String::new();
            std::io::Read::read_to_string(graph, &mut text).map(|_| text)
        })
        .expect("TLC runs");
        assert_eq!(answer.status, HOLDS, "{}", answer.output);
        graph.expect("the graph is read")
    }

    /// docs/adr/0115, D15: the graph whose labels are the carrying module's
    /// `ALIAS`, the predicates its states carry and nothing of the model,
    /// decides each check as the graph whose labels are the whole states
    /// does, and is a graph of the same states. The module is the dial
    /// ([`DIAL`]), its checks those of the test above. Turns red if the alias
    /// leaves a predicate out of a label or puts a variable of the model in,
    /// if TLC writes other states under it (fewer, more, or other
    /// fingerprints), or if a check is decided otherwise over the labels it
    /// gives than over the whole states. The gate formal-models runs it by
    /// name with `--ignored`, where the pinned tools are (`ignored_tests` in
    /// its registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_graph_labelled_by_the_alias_decides_as_the_whole_states_did() {
        use crate::formal::models::{
            carrying_module_each, decided_over_graph, labelled, with_alias, Labelled, Over,
        };
        use std::collections::BTreeSet;
        let admitted =
            Admitted::pinned(&toolchain::pinned(), false).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-graph-alias").expect("a working directory");
        std::fs::write(sources.path().join("Dial.tla"), DIAL).expect("the module is written");
        let predicates = ["x = 3", "x = 0", "x <= 3", "x < 3"];
        let over = [Over::Possible, Over::Possible, Over::Every, Over::Every];
        let carried = "DialPossible";
        let text = carrying_module_each(carried, "Dial", &predicates, ("Init", "Next", "vars"));
        let config = "SPECIFICATION PossibleSpec\n";
        let resources = Resources {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(2048),
        };
        let variables: Vec<String> = (1..=predicates.len())
            .map(|n| format!("sce_holds_{n}"))
            .collect();
        let expected = Labelled {
            states: 4,
            held: vec![true, false, true, false],
        };

        let whole = graph_whole(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            config,
            resources,
        );
        let aliased = graph_whole(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            &with_alias(config),
            resources,
        );
        let states = |graph: &str| -> Vec<(String, String)> {
            graph
                .lines()
                .filter_map(DotState::of)
                .map(|state| (state.fingerprint.to_string(), dot_unescaped(state.label)))
                .collect()
        };
        let (whole_states, aliased_states) = (states(&whole), states(&aliased));
        let fingerprints = |states: &[(String, String)]| -> BTreeSet<String> {
            states
                .iter()
                .map(|(fingerprint, _)| fingerprint.clone())
                .collect()
        };
        assert_eq!(whole_states.len(), 4, "{whole}");
        assert_eq!(
            fingerprints(&whole_states),
            fingerprints(&aliased_states),
            "the alias names the same states: {aliased}"
        );
        for (_, label) in &whole_states {
            assert!(label.contains("x = "), "a whole state: {label}");
        }
        for (_, label) in &aliased_states {
            assert!(
                !label.contains("x = "),
                "the alias gives nothing of the model: {label}"
            );
            for variable in &variables {
                assert!(
                    label.contains(&format!("{variable} = ")),
                    "the alias gives {variable}: {label}"
                );
            }
        }
        assert_eq!(
            labelled(whole.as_bytes(), &variables, &over).expect("the whole states are read"),
            expected
        );
        assert_eq!(
            labelled(aliased.as_bytes(), &variables, &over).expect("the aliased states are read"),
            expected
        );
        let decided = decided_over_graph(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            config,
            resources,
            &over,
        )
        .expect("TLC runs")
        .expect("a graph is read");
        assert_eq!(decided, expected.held);
    }
}
