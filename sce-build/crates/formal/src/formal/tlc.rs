// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of TLC (docs/adr/0146, D4): a module, a configuration, the
//! workers and memory the judge was given and, when asked, the state graph TLC
//! writes. Every level that runs TLC runs it here, and its answer is read
//! here: the exit status, the count of distinct states, the depth of its
//! search, the invariant it names violated, and the graph.
//!
//! Every run is made in TLC's tool mode (`-tool`), in which TLC frames each
//! message it prints with the message's code and class ([`messages`]), and
//! the answer is read of the exit status and of those codes, never of the
//! words, which a release of TLC may change (docs/adr/0217, D5): a message of
//! a code whose words fit no form the pinned commit gives it ([`Message::params`])
//! is no reading, never another one. Where no message of TLC's carries a code,
//! SANY's report of a module it refused and the virtual machine's
//! `OutOfMemoryError`, the words are read, and each reader says so
//! ([`sany_report`], `ran_out_of_memory`; docs/adr/0217, D6).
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
//! The state graph a run is asked for ([`Graph`]) never reaches the disk.
//! TLC writes it into a pipe in the run's directory, and the judge reads it as
//! it is written ([`graph_read_as_written`]): 21 GB of one consumer's in 16
//! minutes. It is written in one of two forms. The graph of whole states
//! ([`Graph::Whole`], `-dump dot`) is the pinned TLC's
//! `tlc2.util.DotStateWriter` of its 1.8 line, which writes a line for every
//! step, and each state once ([`DotState`]): its label, the state as the
//! configuration's `ALIAS` gives it, and, but for a state the run starts in, a
//! tooltip of the whole state, every variable as TLC prints it; a reader of the
//! states' values reads it. The graph a judgement of predicates reads, the
//! fingerprints, the steps and the predicates the states carry, is the labelled
//! graph ([`Graph::Labelled`]), written by the judge's own writer
//! ([`LabelledGraph`]; docs/adr/0115, D15, "Written by the judge's writer"):
//! the dot writer pretty-prints each new state twice while it holds the one
//! lock every worker writes under, and fifteen of twenty-nine workers of one
//! consumer's run waited on that lock. An `ALIAS` would not make that line
//! smaller (the tooltip is written whatever the alias), and a `VIEW` is the
//! state's fingerprint too, so a graph of fewer values would be a graph of
//! fewer states.
//!
//! Every fold of the semantics is Apalache's `ApaFoldSeqLeft` or `Repeat` in
//! the text TLC reads (`super::iteration::CHECKED`), and Apalache.tla defines
//! both by recursion, which TLC evaluates on the Java stack, a level for each
//! element or count, `ApaFoldSeqLeft` copying the rest of its sequence at each.
//! A walk over a payload of a protocol's bound, a request of 4095 bytes or a
//! bulk message of 262140, cannot be judged so, whatever stack TLC is given. A
//! run that reads Apalache's modules has TLC fold them by the judge's loops
//! instead ([`FOLDS_SOURCE`]), each an override of TLC's, a Java method TLC
//! evaluates in place of an operator's definition, as the community modules
//! evaluate their folds: the judge compiles them in the run's directory, as it
//! compiles its writer, and names them as the index of TLC's overrides. docs/formal/IterationLaws.tla
//! holds the folds TLC so reads to the ones tlapm reads.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::num::{NonZeroU64, NonZeroUsize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use super::iteration::Reader;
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
    /// What TLC printed, its standard output then its standard error, its
    /// messages framed as its tool mode frames them ([`messages`]; [`plain`]
    /// shows it as a person reads it).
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

/// The codes of the messages of the pinned TLC this judge reads, as
/// `tlc2.output.EC` of its commit (932d35ec2b9f) numbers them. In its tool
/// mode (`-tool`, which every run is given) TLC frames each message it prints
/// with its code and its class ([`messages`]), and a verdict is read of the
/// code, never of the wording, which a release may change (TLC 1.8 says
/// "Action property X is violated." where 1.7.4 said otherwise) (docs/adr/0217,
/// D5).
pub mod code {
    /// Java ran out of memory while TLC searched.
    pub const SYSTEM_OUT_OF_MEMORY: u32 = 1001;
    /// Java ran out of memory computing the initial states.
    pub const SYSTEM_OUT_OF_MEMORY_TOO_MANY_INIT: u32 = 1002;
    /// Java ran out of memory checking liveness.
    pub const SYSTEM_OUT_OF_MEMORY_LIVENESS: u32 = 1003;
    /// An invariant an initial state violates: its name, then the state.
    pub const INVARIANT_VIOLATED_INITIAL: u32 = 2107;
    /// A property an initial state violates: its name, then the state.
    pub const PROPERTY_VIOLATED_INITIAL: u32 = 2108;
    /// A successor state an action leaves with a variable of no value.
    pub const STATE_NOT_COMPLETELY_SPECIFIED_NEXT: u32 = 2109;
    /// An invariant a behaviour violates: its name.
    pub const INVARIANT_VIOLATED_BEHAVIOR: u32 = 2110;
    /// An action property a behaviour violates: its name.
    pub const ACTION_PROPERTY_VIOLATED_BEHAVIOR: u32 = 2112;
    /// A deadlock reached.
    pub const DEADLOCK_REACHED: u32 = 2114;
    /// Temporal properties a behaviour violates: their names, where TLC
    /// gives them.
    pub const TEMPORAL_PROPERTY_VIOLATED: u32 = 2116;
    /// What opens the behaviour that shows a violation.
    pub const BEHAVIOR_UP_TO_THIS_POINT: u32 = 2121;
    /// The state a behaviour's cycle returns to: its number, then the action.
    pub const BACK_TO_STATE: u32 = 2122;
    /// How long a run took and when it ended: `Finished in`.
    pub const FINISHED: u32 = 2186;
    /// How long the check of the temporal properties took and when it ended:
    /// `Finished checking temporal properties in`.
    pub const CHECKING_TEMPORAL_PROPS_END: u32 = 2267;
    /// A search that found no error.
    pub const SUCCESS: u32 = 2193;
    /// The depth of a complete search.
    pub const SEARCH_DEPTH: u32 = 2194;
    /// The counts of states at the end of a search.
    pub const STATS: u32 = 2199;
    /// The counts of states as a search goes.
    pub const PROGRESS_STATS: u32 = 2200;
    /// The counts of states at the end of a depth-first search.
    pub const STATS_DFID: u32 = 2204;
    /// A state of a behaviour with no action: its number, then the state.
    pub const STATE_PRINT1: u32 = 2216;
    /// A state of a behaviour: its number, the action that reached it, then
    /// the state.
    pub const STATE_PRINT2: u32 = 2217;
    /// A behaviour that stutters for ever after the state numbered.
    pub const STATE_PRINT3: u32 = 2218;
}

/// The class of a message that says what TLC did (`tlc2.output.MP.NONE`),
/// which TLC opens with nothing outside its tool mode.
pub const CLASS_NONE: u8 = 0;
/// The class of a message that is an error (`MP.ERROR`), which TLC opens
/// with `Error: ` outside its tool mode.
pub const CLASS_ERROR: u8 = 1;
/// The class of a message that is a bug of TLC (`MP.TLCBUG`).
pub const CLASS_TLC_BUG: u8 = 2;
/// The class of a message that is a warning (`MP.WARNING`).
pub const CLASS_WARNING: u8 = 3;
/// The class of a message that is a state of a behaviour (`MP.STATE`).
pub const CLASS_STATE: u8 = 4;

/// What opens and closes each message TLC prints in its tool mode
/// (`MP.DELIM`, `MP.STARTMSG`, `MP.ENDMSG`): `@!@!@STARTMSG <code>:<class>
/// @!@!@`, the message, and `@!@!@ENDMSG <code> @!@!@`, each on a line of its
/// own.
const DELIM: &str = "@!@!@";
const STARTMSG: &str = "@!@!@STARTMSG ";
const ENDMSG: &str = "@!@!@ENDMSG ";

/// One message TLC printed in its tool mode: its code (`tlc2.output.EC`),
/// its class, and its text, the lines between its frames.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub code: u32,
    pub class: u8,
    pub body: String,
}

/// The templates of the pinned TLC's messages this judge reads the
/// parameters of (`tlc2.output.MP`, `getMessage0`), each a message's text
/// with `%n%` where TLC puts a parameter, numbered as this judge reads it; a
/// message of a code is read by the first of its templates it fits. TLC
/// writes the moment of a line of progress into the template itself, which
/// is read here as a parameter of its own, `%9%`, and the form of an
/// incomplete successor state that names no action numbers its variables as
/// the form that names one does.
const TEMPLATES: &[(u32, &str)] = &[
    (
        code::STATS,
        "%1% states generated, %2% distinct states found, %3% states left on queue.",
    ),
    (
        code::STATS_DFID,
        "%1% states generated, %2% distinct states found.",
    ),
    (
        code::PROGRESS_STATS,
        "Progress(%1%) at %9%: %2% states generated, %3% distinct states found, %4% states left \
         on queue.",
    ),
    (
        code::PROGRESS_STATS,
        "Progress(%1%) at %9%: %2% states generated (%5% s/min), %3% distinct states found (%6% \
         ds/min), %4% states left on queue.",
    ),
    (
        code::SEARCH_DEPTH,
        "The depth of the complete state graph search is %1%.",
    ),
    (
        code::INVARIANT_VIOLATED_BEHAVIOR,
        "Invariant %1% is violated.",
    ),
    (
        code::INVARIANT_VIOLATED_INITIAL,
        "Invariant %1% is violated by the initial state:\n%2%",
    ),
    (
        code::ACTION_PROPERTY_VIOLATED_BEHAVIOR,
        "Action property %1% is violated.",
    ),
    (
        code::PROPERTY_VIOLATED_INITIAL,
        "Property %1% is violated by the initial state:\n%2%",
    ),
    (
        code::TEMPORAL_PROPERTY_VIOLATED,
        "Temporal property %1% was violated.",
    ),
    (
        code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT,
        "Successor state is not completely specified by action %1% of the next-state relation. \
         The following variable%2% not defined: %3%.",
    ),
    (
        code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT,
        "Successor state is not completely specified by the next-state action. The following \
         variable%2% not defined: %3%.",
    ),
    (
        code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT,
        "Successor state is not completely specified by the next-state action.",
    ),
    (code::STATE_PRINT2, "%1%: %2%\n%3%"),
    (code::STATE_PRINT2, "%1%: %2%"),
    (code::STATE_PRINT1, "%1%:\n%2%"),
    (code::STATE_PRINT1, "%1%:"),
    (code::STATE_PRINT3, "%1%: Stuttering"),
    (code::BACK_TO_STATE, "%1%: Back to state: %2%"),
    (code::BACK_TO_STATE, "%1%: Back to state"),
];

impl Message {
    /// The parameters TLC filled the message's template with, by their
    /// number; None where the message fits no template of its code, which
    /// gives no reading, never another one.
    pub fn params(&self) -> Option<BTreeMap<usize, String>> {
        TEMPLATES
            .iter()
            .filter(|(code, _)| *code == self.code)
            .find_map(|(_, template)| filled(template, &self.body))
    }

    /// The parameter numbered `n` ([`Self::params`]).
    pub fn param(&self, n: usize) -> Option<String> {
        self.params()?.remove(&n)
    }

    /// The message as TLC prints it outside its tool mode: its text opened by
    /// what its class opens it with, and the cycle's return as TLC words it
    /// there (`Back to state N: ..`).
    fn plain(&self) -> String {
        if self.code == code::BACK_TO_STATE {
            if let Some(number) = self.param(1) {
                return match self.param(2) {
                    Some(action) => format!("Back to state {number}: {action}"),
                    None => format!("Back to state {number}"),
                };
            }
        }
        let opening = match self.class {
            CLASS_ERROR => "Error: ",
            CLASS_TLC_BUG => "TLC Bug: ",
            CLASS_WARNING => "Warning: ",
            CLASS_STATE => "State ",
            _ => "",
        };
        format!("{opening}{}", self.body)
    }
}

/// A piece of a template ([`TEMPLATES`]): text TLC prints as it is, or the
/// parameter of a number.
enum Piece<'a> {
    Text(&'a str),
    Parameter(usize),
}

/// The pieces of `template`, in order; None where a parameter's number is
/// no number.
fn pieces(template: &str) -> Option<Vec<Piece<'_>>> {
    let mut pieces = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('%') {
        let after = &rest[open + 1..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && after[digits..].starts_with('%') {
            if open > 0 {
                pieces.push(Piece::Text(&rest[..open]));
            }
            pieces.push(Piece::Parameter(after[..digits].parse().ok()?));
            rest = &after[digits + 1..];
        } else {
            pieces.push(Piece::Text(&rest[..=open]));
            rest = after;
        }
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest));
    }
    Some(pieces)
}

/// The parameters `body` fills `template` with, by their number, where it
/// fits it: each text of the template in its place, each parameter what lies
/// between them, up to the next text's first place, and the last parameter
/// the rest. A newline TLC ends a message with is no part of either.
fn filled(template: &str, body: &str) -> Option<BTreeMap<usize, String>> {
    let pieces = pieces(template.trim_end_matches('\n'))?;
    let body = body.trim_end_matches('\n');
    let mut at = 0;
    let mut found = BTreeMap::new();
    for (place, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Text(text) => {
                if !body[at..].starts_with(text) {
                    return None;
                }
                at += text.len();
            }
            Piece::Parameter(number) => {
                let end = match pieces.get(place + 1) {
                    Some(Piece::Text(text)) => at + body[at..].find(text)?,
                    Some(Piece::Parameter(_)) => return None,
                    None => body.len(),
                };
                found.insert(*number, body[at..end].to_string());
                at = end;
            }
        }
    }
    (at == body.len()).then_some(found)
}

/// The code and the class a line that opens a message names, where it is
/// one.
fn opened(line: &str) -> Option<(u32, u8)> {
    let (code, class) = line
        .trim()
        .strip_prefix(STARTMSG)?
        .strip_suffix(DELIM)?
        .trim()
        .split_once(':')?;
    Some((code.parse().ok()?, class.parse().ok()?))
}

/// The code a line that closes a message names, where it is one.
fn closed(line: &str) -> Option<u32> {
    line.trim()
        .strip_prefix(ENDMSG)?
        .strip_suffix(DELIM)?
        .trim()
        .parse()
        .ok()
}

/// The lines of `output`, each frame that opens or closes a message on a
/// line of its own: TLC begins a message on a new line, but a print of
/// another thread, or of Java, may have left the line open.
fn lines_of(output: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    for line in output.lines() {
        let mut rest = line;
        while let Some(at) = [STARTMSG, ENDMSG]
            .iter()
            .filter_map(|frame| {
                rest.match_indices(frame)
                    .map(|(at, _)| at)
                    .find(|at| *at > 0)
            })
            .min()
        {
            lines.push(&rest[..at]);
            rest = &rest[at..];
        }
        lines.push(rest);
    }
    lines
}

/// The messages TLC printed in its tool mode, in the order it began them. A
/// message opened inside another is a message of its own, whose lines are
/// its own; a line outside every message is none, and so is a message never
/// closed, or one opened inside another that closed first.
pub fn messages(output: &str) -> Vec<Message> {
    let mut found: Vec<Option<Message>> = Vec::new();
    // The messages open, outermost first: each one's place and its lines.
    let mut open: Vec<(usize, Vec<&str>)> = Vec::new();
    for line in lines_of(output) {
        if let Some((code, class)) = opened(line) {
            open.push((found.len(), Vec::new()));
            found.push(Some(Message {
                code,
                class,
                body: String::new(),
            }));
            continue;
        }
        let closing = closed(line).and_then(|code| {
            open.iter().rposition(|(place, _)| {
                found[*place]
                    .as_ref()
                    .is_some_and(|message| message.code == code)
            })
        });
        if let Some(at) = closing {
            for (place, _) in open.drain(at + 1..) {
                found[place] = None;
            }
            let (place, lines) = open.pop().expect("the message closed is open");
            if let Some(message) = found[place].as_mut() {
                message.body = lines.join("\n");
            }
            continue;
        }
        if let Some((_, lines)) = open.last_mut() {
            lines.push(line);
        }
    }
    for (place, _) in open {
        found[place] = None;
    }
    found.into_iter().flatten().collect()
}

/// What TLC printed in its tool mode as it prints it outside that mode, each
/// message opened by its class ([`Message::plain`]) and its frames gone: the
/// form a report shows a person, and the form SANY's report, which carries no
/// code, is read in ([`sany_report`]). A message never closed is shown as
/// its lines; a text with no message is itself.
pub fn plain(output: &str) -> String {
    plain_leaving_out(output, &[])
}

/// The plain form of `output` ([`plain`]) without each message of a code
/// among `left_out`, and what it holds.
pub fn plain_leaving_out(output: &str, left_out: &[u32]) -> String {
    if !output.contains(STARTMSG) {
        return output.to_string();
    }
    let mut shown: Vec<String> = Vec::new();
    // The messages open, outermost first: each one's code, class and lines.
    let mut open: Vec<(u32, u8, Vec<String>)> = Vec::new();
    for line in lines_of(output) {
        if let Some((code, class)) = opened(line) {
            open.push((code, class, Vec::new()));
            continue;
        }
        let closing =
            closed(line).and_then(|code| open.iter().rposition(|(began, ..)| *began == code));
        let text = match closing {
            Some(at) => {
                let inner: Vec<String> = open
                    .drain(at + 1..)
                    .flat_map(|(_, _, lines)| lines)
                    .collect();
                let (code, class, mut lines) = open.pop().expect("the message closed is open");
                if left_out.contains(&code) {
                    continue;
                }
                lines.extend(inner);
                Message {
                    code,
                    class,
                    body: lines.join("\n"),
                }
                .plain()
            }
            None => line.to_string(),
        };
        match open.last_mut() {
            Some((_, _, lines)) => lines.push(text),
            None => shown.push(text),
        }
    }
    shown.extend(open.into_iter().flat_map(|(_, _, lines)| lines));
    let mut text = shown.join("\n");
    if output.ends_with('\n') {
        text.push('\n');
    }
    text
}

/// A count TLC printed, its digits grouped by commas or not.
fn count_of(text: &str) -> Option<u64> {
    text.trim().replace(',', "").parse().ok()
}

/// The last count of distinct states TLC reported: of its counts at the end
/// of a search (`STATS`, `STATS_DFID`) or as it goes (`PROGRESS_STATS`).
pub fn distinct_states(output: &str) -> Option<u64> {
    messages(output)
        .iter()
        .rev()
        .filter(|m| {
            matches!(
                m.code,
                code::STATS | code::STATS_DFID | code::PROGRESS_STATS
            )
        })
        .find_map(|m| {
            let at = if m.code == code::PROGRESS_STATS { 3 } else { 2 };
            count_of(&m.param(at)?)
        })
}

/// The last depth of a complete search TLC reported (`SEARCH_DEPTH`),
/// which it reports after a search that explored every reachable state. TLC
/// numbers an initial state 1 and a state first reached by a step from a
/// state of depth n with n + 1, so every reachable state is the last of a
/// behaviour from an initial state of at most N - 1 steps.
pub fn search_depth(output: &str) -> Option<u64> {
    messages(output)
        .iter()
        .rev()
        .filter(|m| m.code == code::SEARCH_DEPTH)
        .find_map(|m| count_of(&m.param(1)?))
}

/// The invariants TLC reported violated, by a behaviour or by an initial
/// state, in order.
pub fn violated_invariants(output: &str) -> Vec<String> {
    messages(output)
        .iter()
        .filter(|m| {
            matches!(
                m.code,
                code::INVARIANT_VIOLATED_BEHAVIOR | code::INVARIANT_VIOLATED_INITIAL
            )
        })
        .filter_map(|m| m.param(1))
        .map(|name| name.trim().to_string())
        .collect()
}

/// The first violation TLC reported of an invariant, a property or a
/// deadlock, as it words it, to show; None where it reported none.
pub fn violation(output: &str) -> Option<String> {
    messages(output)
        .iter()
        .find(|m| {
            matches!(
                m.code,
                code::INVARIANT_VIOLATED_BEHAVIOR
                    | code::INVARIANT_VIOLATED_INITIAL
                    | code::ACTION_PROPERTY_VIOLATED_BEHAVIOR
                    | code::PROPERTY_VIOLATED_INITIAL
                    | code::TEMPORAL_PROPERTY_VIOLATED
                    | code::DEADLOCK_REACHED
            )
        })
        .map(|m| m.body.lines().next().unwrap_or_default().trim().to_string())
}

/// The variables TLC named unassigned where an action left a successor state
/// with no value for them (`STATE_NOT_COMPLETELY_SPECIFIED_NEXT`), in its
/// order, none where it named none; None where it reported no such state, or
/// a message of that code that fits no template of it.
pub fn unassigned_variables(output: &str) -> Option<Vec<String>> {
    let message = messages(output)
        .into_iter()
        .find(|m| m.code == code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT)?;
    let params = message.params()?;
    Some(
        params
            .get(&3)
            .map(String::as_str)
            .unwrap_or_default()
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
/// them each block above those lines that names an error
/// ([`opens_error_block`]). TLC names an error there (what it could not
/// evaluate, and the expressions it was evaluating when it could not, their
/// places in the modules) and prints the behaviour that reached it after, so
/// the last lines of a run that ended in an error of its own (an evaluation
/// error, 75; a failure of the tool, 255) are that behaviour, and say nothing
/// of the error.
pub fn reported(output: &str, count: usize) -> String {
    if let Some(refused) = sany_report(output) {
        return refused;
    }
    let output = plain(output);
    let lines: Vec<&str> = output.lines().collect();
    let tail = lines.len().saturating_sub(count);
    let mut shown: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < tail {
        if !opens_error_block(lines[at]) {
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

/// Whether `line` opens a block that names an error of TLC's: one TLC opens
/// with `Error:`, or the message of an evaluation error, `Attempted to ...`
/// (after a colon where TLC prints it below the exception it was raised as),
/// which TLC prints without `Error:` where the message is of no class, the
/// places it was evaluating after it.
fn opens_error_block(line: &str) -> bool {
    line.starts_with("Error:")
        || line
            .trim_start_matches([':', ' '])
            .starts_with("Attempted to ")
}

/// Whether `line` begins what follows a block that names an error
/// ([`opens_error_block`]): the next block TLC opened with `Error:`, a state
/// of the behaviour it prints, or the counts and the time it ends with.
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
    // SANY prints no message of TLC's, so no code says what it refused: its
    // report is read as it words it, in the plain form (docs/adr/0217, D6).
    let output = plain(output);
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

    /// The total divided among `parts` virtual machines run at once, each
    /// part split as [`Memory::of_total`] splits a total, and never under
    /// [`MEMORY_FLOOR_MB`].
    pub fn divided(self, parts: NonZeroUsize) -> Self {
        let parts = u64::try_from(parts.get()).unwrap_or(u64::MAX);
        Self::of_total((self.total_mb / parts).max(MEMORY_FLOOR_MB))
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

impl Resources {
    /// What each of `at_once` runs made at the same time is given of these
    /// resources: an equal share of the processors, one at least, and an
    /// equal share of the memory, split as [`Memory::of_total`] splits it
    /// and never under [`MEMORY_FLOOR_MB`]. The resources are divided among
    /// the runs, never given to each, so the runs together use no more than
    /// the judge was given (where a share is not under the floor). This is
    /// the one place a share is computed: TLC's `-workers`, the processors
    /// its virtual machine sees and its `-Xmx` are read from what it gives.
    pub fn shared(self, at_once: NonZeroUsize) -> Self {
        let at_once = at_once.get();
        if at_once == 1 {
            return self;
        }
        let workers = NonZeroUsize::new(self.workers.get() / at_once).unwrap_or(NonZeroUsize::MIN);
        let share = self.memory.total_mb() / at_once as u64;
        Self {
            workers,
            memory: Memory::of_total(share.max(MEMORY_FLOOR_MB)),
        }
    }

    /// The same memory and one worker, whose search takes the states in the
    /// one order the fingerprints and the seed fix.
    pub fn by_one_worker(self) -> Self {
        Self {
            workers: NonZeroUsize::MIN,
            ..self
        }
    }

    /// One worker and the least memory a virtual machine is given: what the
    /// arguments of a run are written with where they name it and no run is
    /// made (`super::kept_runs`).
    pub(crate) fn least() -> Self {
        Self {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(MEMORY_FLOOR_MB),
        }
    }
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

    /// TLC as the program `java` stands for it, which a test wrote.
    #[cfg(all(test, unix))]
    pub(crate) fn as_the_program(java: PathBuf) -> Self {
        Self {
            java_home: PathBuf::from("/nonexistent"),
            java,
            jar: PathBuf::from("tla2tools.jar"),
            library: None,
        }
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
    pub graph: Graph,
}

impl Run<'_> {
    /// The files the judge writes beside the modules of `sources` for this
    /// run: `extra`, then the configuration.
    fn written_beside(&self) -> Vec<(String, String)> {
        let mut staged = self.extra.to_vec();
        staged.push((self.config_name.to_string(), self.config_text.to_string()));
        staged
    }

    /// Every file the run is staged with, by the name it is staged under,
    /// with its bytes ([`super::staged_files`]): what [`run_reading`]
    /// writes into the run's directory, and what the store of runs keys it
    /// by (`super::run_store`).
    pub(crate) fn staged_files(
        &self,
    ) -> Result<BTreeMap<std::ffi::OsString, Vec<u8>>, FormalError> {
        super::staged_files(self.sources, &self.written_beside(), Reader::Checker)
    }
}

/// The state graph a run asks TLC to write as it searches, into a pipe the
/// judge reads ([`run_reading`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Graph {
    /// No graph.
    Unasked,
    /// Every state whole and every step, as TLC's own writer of the graph in
    /// GraphViz's form writes them (`-dump dot`, [`DotState`], [`dot_step`]),
    /// for a reader of the states' values.
    Whole,
    /// The fingerprint of every state, whether each of the named variables, a
    /// Boolean in every state, holds there, and every step, as the judge's
    /// writer writes them ([`LabelledGraph`]): the graph a judgement of the
    /// predicates a module carries reads (docs/adr/0115, D15).
    Labelled(Vec<String>),
}

impl Graph {
    /// The name TLC is told to write the graph into, in the run's directory:
    /// a pipe the judge reads ([`graph_read_as_written`]); none where no
    /// graph is asked.
    fn file(&self) -> Option<&'static str> {
        match self {
            Graph::Unasked => None,
            Graph::Whole => Some(WHOLE_GRAPH_FILE),
            Graph::Labelled(_) => Some(LABELLED_GRAPH_FILE),
        }
    }
}

/// Run TLC as `run` says, in a directory of its own. A run whose virtual
/// machine ran out of memory judged nothing, and is no answer but
/// `formal/tool-out-of-memory` (`answer`). The graph it was asked to write
/// (`Run::graph`) is its answer's, whole: none where TLC wrote none, or
/// wrote what is not text, as the labelled graph is not.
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
/// write (`Run::graph`) as TLC writes it, on a thread of its own while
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
    stage_modules(
        run.sources,
        work.path(),
        &run.written_beside(),
        Reader::Checker,
    )?;
    let temporary = work.path().join(TEMPORARY_DIR);
    std::fs::create_dir(&temporary).map_err(|e| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!("cannot create {}: {e}", temporary.display()),
    })?;
    let classes = judges_classes(run);
    if !classes.is_empty() {
        compile_classes(run, work.path(), &classes)?;
    }
    let mut command = java_command(run, work.path())?;
    // Each run is shown as it starts, and what TLC says of how far its
    // search has gone as it says it (`super::progress`).
    let number = progress::tlc_started(run.module, run.config_name);
    let started = Instant::now();
    let mut tool = || {
        ending::output(&mut command, &|line: &str| {
            progress::tlc_printed(number, line)
        })
    };
    let (ran, read) = match run.graph.file() {
        Some(file) => {
            let graph = work.path().join(file);
            graph_read_as_written(&graph, tool, read).map_err(|e| FormalError::ToolUnavailable {
                tool: "a working directory".to_string(),
                detail: format!(
                    "cannot make the pipe TLC writes its graph into, {}: {e}",
                    graph.display()
                ),
            })?
        }
        None => (tool(), read(&mut std::io::empty())),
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
    let status = ran.status.code().unwrap_or(ENDED_BY_SIGNAL);
    progress::tlc_ended(number, status, started.elapsed());
    let answer = answer(number, status, output, None, run.resources.memory)?;
    Ok((answer, read))
}

/// The name TLC is told to write the graph of whole states into
/// ([`Graph::Whole`]), in the run's directory.
const WHOLE_GRAPH_FILE: &str = "graph.dot";

/// The name the judge's writer is told to write the labelled graph into
/// ([`Graph::Labelled`]), in the run's directory.
const LABELLED_GRAPH_FILE: &str = "graph.labelled";

/// The source of the judge's writer of the labelled graph, the class TLC
/// loads by `-dump class,` ([`LABELLED_GRAPH_CLASS`]).
const LABELLED_GRAPH_SOURCE: &str = include_str!("tlc/LabelledGraph.java");

/// The class of the judge's writer of the labelled graph, by its package.
const LABELLED_GRAPH_CLASS: &str = "sce.formal.LabelledGraph";

/// The name the writer's source is written as in the run's directory; Java
/// names the file of a public class by the class.
const WRITER_SOURCE: &str = "LabelledGraph.java";

/// The source of the judge's folds for TLC, the class a run that reads
/// Apalache's modules names as the index of TLC's overrides
/// ([`OVERRIDES_PROPERTY`]): Apalache's `ApaFoldSeqLeft` and `Repeat`, the
/// folds the module `Iteration` folds through in the text TLC reads
/// (`super::iteration::CHECKED`), each a loop over what it folds, where
/// Apalache.tla defines each by a recursion TLC evaluates on its stack, a
/// level for each element or count.
const FOLDS_SOURCE: &str = include_str!("tlc/Folds.java");

/// The class of the judge's folds, by its package.
const FOLDS_CLASS: &str = "sce.formal.Folds";

/// The name the folds' source is written as in the run's directory.
const FOLDS_SOURCE_FILE: &str = "Folds.java";

/// The system property TLC reads the indexes of its overrides from
/// (`tlc2.tool.impl.SpecProcessor`): each a class that names the classes
/// whose methods replace the definitions of operators written in TLA+.
const OVERRIDES_PROPERTY: &str = "tlc2.overrides.TLCOverrides";

/// The directory inside a run's own the judge's classes are compiled into,
/// on the run's class path ([`class_path`]).
const CLASSES_DIR: &str = "classes";

/// The system property that names the file the writer writes the graph into,
/// `FILE_PROPERTY` of [`LABELLED_GRAPH_SOURCE`].
const GRAPH_FILE_PROPERTY: &str = "sce.formal.graph";

/// The system property that names the variables the writer labels each state
/// by, comma-separated in their order, `LABELS_PROPERTY` of
/// [`LABELLED_GRAPH_SOURCE`].
const LABELS_PROPERTY: &str = "sce.formal.labels";

/// The first four bytes of a labelled graph, `MAGIC` of
/// [`LABELLED_GRAPH_SOURCE`].
const LABELLED_MAGIC: [u8; 4] = *b"SCEG";

/// The byte that opens the record of a state in a labelled graph, `STATE` of
/// [`LABELLED_GRAPH_SOURCE`].
const LABELLED_STATE: u8 = 1;

/// The byte that opens the record of a step in a labelled graph, `STEP` of
/// [`LABELLED_GRAPH_SOURCE`].
const LABELLED_STEP: u8 = 2;

/// A record of the labelled graph ([`LabelledGraph`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Record<'a> {
    /// A state, written once: its fingerprint, as the steps name it, and its
    /// labels.
    State {
        fingerprint: i64,
        labels: Labels<'a>,
    },
    /// A step: the fingerprints of the state it leaves and of the state it
    /// reaches.
    Step { from: i64, to: i64 },
}

/// The labels of a state of the labelled graph, one bit for each, in the
/// order the run named them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Labels<'a>(&'a [u8]);

impl Labels<'_> {
    /// Whether the label numbered `label`, from 0, holds: the bit
    /// `label % 8` of the byte `label / 8`.
    pub fn holds(&self, label: usize) -> bool {
        self.0
            .get(label / 8)
            .is_some_and(|byte| (byte >> (label % 8)) & 1 == 1)
    }
}

/// The reader of the graph the judge's writer writes of a run
/// ([`Graph::Labelled`], [`LABELLED_GRAPH_SOURCE`]): a header, the four
/// bytes [`LABELLED_MAGIC`] and the count of labels as a 32-bit integer,
/// then a record for each state and each step ([`Record`]), in the order the
/// workers of TLC wrote them, every number big-endian. A state's record is
/// [`LABELLED_STATE`], its fingerprint as a 64-bit integer and its labels,
/// as many bytes as the count needs; a step's is [`LABELLED_STEP`] and the
/// two fingerprints. A graph TLC never opened is empty, with no header and no
/// record.
pub struct LabelledGraph<R> {
    graph: R,
    labels: Vec<u8>,
}

impl<R: BufRead> LabelledGraph<R> {
    /// The reader of `graph`, whose states carry `labels` labels: its
    /// header, where it has one, must say as many.
    pub fn new(mut graph: R, labels: usize) -> Result<Self, String> {
        let empty = loop {
            match graph.fill_buf() {
                Ok(buffer) => break buffer.is_empty(),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(unread(e)),
            }
        };
        if !empty {
            let mut header = [0u8; 8];
            std::io::Read::read_exact(&mut graph, &mut header).map_err(unread)?;
            if header[..4] != LABELLED_MAGIC {
                return Err(format!(
                    "the graph TLC wrote does not open as the judge's writer opens one: {:02x?}",
                    &header[..4]
                ));
            }
            let written = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
            if usize::try_from(written).ok() != Some(labels) {
                return Err(format!(
                    "the graph TLC wrote labels its states by {written} variables, and the run \
                     named {labels}"
                ));
            }
        }
        Ok(Self {
            graph,
            labels: vec![0; labels.div_ceil(8)],
        })
    }

    /// The next record of the graph, or none at its end.
    pub fn next_record(&mut self) -> Result<Option<Record<'_>>, String> {
        let mut tag = [0u8; 1];
        loop {
            match std::io::Read::read(&mut self.graph, &mut tag) {
                Ok(0) => return Ok(None),
                Ok(_) => break,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(unread(e)),
            }
        }
        match tag[0] {
            LABELLED_STATE => {
                let fingerprint = self.number()?;
                std::io::Read::read_exact(&mut self.graph, &mut self.labels).map_err(unread)?;
                Ok(Some(Record::State {
                    fingerprint,
                    labels: Labels(&self.labels),
                }))
            }
            LABELLED_STEP => {
                let from = self.number()?;
                let to = self.number()?;
                Ok(Some(Record::Step { from, to }))
            }
            other => Err(format!(
                "the graph TLC wrote holds a record the judge's writer does not write ({other})"
            )),
        }
    }

    /// A fingerprint: a 64-bit integer, big-endian.
    fn number(&mut self) -> Result<i64, String> {
        let mut bytes = [0u8; 8];
        std::io::Read::read_exact(&mut self.graph, &mut bytes).map_err(unread)?;
        Ok(i64::from_be_bytes(bytes))
    }
}

/// Why the graph TLC wrote could not be read on: a graph that ends inside a
/// record is one TLC did not write whole.
fn unread(e: std::io::Error) -> String {
    format!("the graph TLC wrote is not read: {e}")
}

/// The judge's classes `run` loads, each the name its source is written as
/// in the run's directory and the source: the writer of the labelled graph
/// where the run asks for that graph ([`Graph::Labelled`]), and the folds
/// ([`FOLDS_SOURCE`]) where it reads Apalache's modules ([`Tools::library`]),
/// whose folds they replace. A run that does neither compiles none.
pub(crate) fn judges_classes(run: &Run<'_>) -> Vec<(&'static str, &'static str)> {
    let mut classes = Vec::new();
    if let Graph::Labelled(_) = run.graph {
        classes.push((WRITER_SOURCE, LABELLED_GRAPH_SOURCE));
    }
    if folds_by_the_judge(run) {
        classes.push((FOLDS_SOURCE_FILE, FOLDS_SOURCE));
    }
    classes
}

/// Whether TLC folds `run`'s folds by the judge's ([`FOLDS_SOURCE`]): where
/// the run reads Apalache's modules, whose `ApaFoldSeqLeft` and `Repeat`
/// every fold of the semantics is (`super::iteration::CHECKED`). A fold
/// TLC evaluates by Apalache.tla's definition is a recursion on its stack a
/// level deep for each element or count: a walk over a payload of a few
/// thousand bytes spent the stack of TLC's threads ([`THREAD_STACK_MB`]),
/// and `ApaFoldSeqLeft` copies the rest of its sequence at every level, the
/// square of its length in all.
fn folds_by_the_judge(run: &Run<'_>) -> bool {
    run.tools.library.is_some()
}

/// Compile the judge's `classes` ([`judges_classes`]) in the run's directory
/// `work`, by the pinned JDK's `javac` against the pinned TLC, into
/// [`CLASSES_DIR`], where the run's class path finds them. They are compiled
/// for each run that loads them, as the semantics' modules are written into
/// each run's directory (`super::stage_modules`): each is the judge's,
/// written by the source the judge carries, so the graph is always of the
/// form the judge's reader reads ([`LabelledGraph`]), the folds are the ones
/// docs/formal/IterationLaws.tla holds to the folds tlapm reads, and no
/// installation of TLC holds a class of another release.
fn compile_classes(
    run: &Run<'_>,
    work: &Path,
    classes: &[(&str, &str)],
) -> Result<(), FormalError> {
    let made = |e: std::io::Error| FormalError::ToolUnavailable {
        tool: "a working directory".to_string(),
        detail: format!(
            "cannot write the judge's classes for TLC into {}: {e}",
            work.display()
        ),
    };
    std::fs::create_dir(work.join(CLASSES_DIR)).map_err(made)?;
    for (file, source) in classes {
        std::fs::write(work.join(file), source).map_err(made)?;
    }
    let files: Vec<&str> = classes.iter().map(|(file, _)| *file).collect();
    let mut command = javac_command(run, work, &files);
    let javac = javac_program(run.tools.java);
    let compiled =
        ending::output(&mut command, &|_: &str| {}).map_err(|e| FormalError::ToolUnavailable {
            tool: "javac".to_string(),
            detail: format!("cannot run the pinned JDK's {}: {e}", javac.display()),
        })?;
    if compiled.status.success() {
        return Ok(());
    }
    Err(FormalError::ToolUnavailable {
        tool: "javac".to_string(),
        detail: format!(
            "the pinned JDK's {} did not compile the judge's classes ({}) against {} ({}):\n{}{}",
            javac.display(),
            files.join(", "),
            run.tools.jar.display(),
            compiled.status,
            String::from_utf8_lossy(&compiled.stdout),
            String::from_utf8_lossy(&compiled.stderr)
        ),
    })
}

/// The program `javac` of the Java runtime whose `java` is `java`: the
/// pinned runtime is a JDK (`super::toolchain`, the JDK whose `javac` TLC is
/// built by), and its `javac` is beside its `java`.
fn javac_program(java: &Path) -> PathBuf {
    java.with_file_name("javac")
}

/// The command that compiles the sources `files` of the judge's classes in
/// the run's directory `work` ([`compile_classes`]). Its virtual machine is
/// sized from the run's resources, as TLC's is ([`java_command`]), and runs
/// before TLC's,
/// never beside it; it keeps out of the machine's `/tmp` as TLC's does.
/// `-proc:none` keeps javac from running a processor of annotations it
/// would find on the class path.
fn javac_command(run: &Run<'_>, work: &Path, files: &[&str]) -> Command {
    let memory = run.resources.memory;
    let mut temporary = std::ffi::OsString::from("-J-Djava.io.tmpdir=");
    temporary.push(work.join(TEMPORARY_DIR));
    let mut command = Command::new(javac_program(run.tools.java));
    command
        .current_dir(work)
        .arg("-J-XX:+UseSerialGC")
        .arg("-J-XX:-UsePerfData")
        .arg(format!(
            "-J-XX:ActiveProcessorCount={}",
            run.resources.workers
        ))
        .arg(format!("-J-Xmx{}m", memory.heap_mb()))
        .arg(temporary)
        .args(["-proc:none", "-nowarn", "-encoding", "UTF-8"])
        .arg("-cp")
        .arg(run.tools.jar)
        .args(["-d", CLASSES_DIR])
        .args(files);
    command
}

/// The class path of `run`: TLC's jar, and, where the run loads a class of
/// the judge's ([`judges_classes`]), the directory they are compiled into,
/// named from the run's directory, where the virtual machine runs. A path
/// that holds the separator of a class path is refused, where Java would
/// read it as two.
fn class_path(run: &Run<'_>) -> Result<std::ffi::OsString, FormalError> {
    let mut entries = vec![run.tools.jar];
    if !judges_classes(run).is_empty() {
        entries.push(Path::new(CLASSES_DIR));
    }
    std::env::join_paths(entries).map_err(|e| FormalError::ToolUnavailable {
        tool: "TLC".to_string(),
        detail: format!(
            "cannot name {} on a class path: {e}",
            run.tools.jar.display()
        ),
    })
}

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
        let reading = crate::stack::spawn_scoped(scope, move || {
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
/// report of it, by its code, or the virtual machine's `OutOfMemoryError`
/// where it was thrown past TLC's handler, which prints no message of TLC and
/// so has no code: there the name of the error is read (docs/adr/0217, D6).
fn ran_out_of_memory(output: &str) -> bool {
    messages(output).iter().any(|m| {
        matches!(
            m.code,
            code::SYSTEM_OUT_OF_MEMORY
                | code::SYSTEM_OUT_OF_MEMORY_TOO_MANY_INIT
                | code::SYSTEM_OUT_OF_MEMORY_LIVENESS
        )
    }) || output.contains("java.lang.OutOfMemoryError")
}

/// The command of `run`, in the directory `work` it was staged in.
///
/// `-tool` asks for TLC's tool mode, in which each message it prints carries
/// its code, which the answer is read by ([`messages`]).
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
/// The graph of whole states is TLC's `-dump dot`; the labelled graph is
/// `-dump class,` of the judge's writer, on the class path ([`class_path`]),
/// told the file and the labels by the system properties it reads.
/// A run that reads Apalache's modules names the judge's folds, on the class
/// path too, as the index of TLC's overrides ([`OVERRIDES_PROPERTY`]), so
/// TLC folds each fold of the semantics by a loop and not by Apalache.tla's
/// recursion ([`folds_by_the_judge`]).
/// A run whose configuration names a temporal property ([`checks_liveness`])
/// is given `-lncheck final`, which defers TLC's liveness checking to the
/// end of model checking: the pinned TLC reads it into `TLCGlobals.lnCheck`,
/// and `LiveCheck` then skips the checks it otherwise makes periodically
/// while the search runs, each over the part of the graph found so far
/// ("Checking temporal properties for the current state space"), and makes
/// only the check of the whole graph at the end, which it makes in either
/// case ("... for the complete state space"). A cycle of the partial graph
/// is a cycle of the whole, so the verdict is the same either way; a
/// violation is reported once the search of the states is complete
/// (docs/adr/0115, D15, "What a search keeps").
pub(crate) fn java_command(run: &Run<'_>, work: &Path) -> Result<Command, FormalError> {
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
    if folds_by_the_judge(run) {
        command.arg(format!("-D{OVERRIDES_PROPERTY}={FOLDS_CLASS}"));
    }
    if let Graph::Labelled(labels) = &run.graph {
        command
            .arg(format!("-D{GRAPH_FILE_PROPERTY}={LABELLED_GRAPH_FILE}"))
            .arg(format!("-D{LABELS_PROPERTY}={}", labels.join(",")));
    }
    command
        .arg("-cp")
        .arg(class_path(run)?)
        .arg("tlc2.TLC")
        .arg("-tool")
        .args(["-workers", workers.as_str()])
        .args(["-fp", FINGERPRINT_POLYNOMIAL.to_string().as_str()])
        .args(["-seed", SEED.to_string().as_str()])
        .arg("-metadir")
        .arg(work.join(META_DIR));
    if checks_liveness(run.config_text) {
        command.args(["-lncheck", "final"]);
    }
    match run.graph {
        Graph::Unasked => {}
        Graph::Whole => {
            command.args(["-dump", "dot", WHOLE_GRAPH_FILE]);
        }
        Graph::Labelled(_) => {
            command
                .arg("-dump")
                .arg(format!("class,{LABELLED_GRAPH_CLASS}"));
        }
    }
    command
        .args(["-config", run.config_name])
        .arg(format!("{}.tla", run.module));
    Ok(command)
}

/// Whether the configuration `config` names a temporal property, which TLC
/// checks by its liveness checker: a line of it that begins with the keyword
/// `PROPERTY` or `PROPERTIES`.
fn checks_liveness(config: &str) -> bool {
    config.lines().any(|line| {
        matches!(
            line.split_whitespace().next(),
            Some("PROPERTY" | "PROPERTIES")
        )
    })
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

/// What the pinned TLC prints in its tool mode, built for the tests of the
/// judges that read it: each message framed with its code and its class, its
/// text as `tlc2.output.MP` words it.
#[cfg(test)]
pub(crate) mod said {
    use super::{code, CLASS_ERROR, CLASS_NONE, CLASS_STATE, DELIM, ENDMSG, STARTMSG};

    /// The message of `code` and `class` whose text is `body`, framed.
    pub(crate) fn message(code: u32, class: u8, body: &str) -> String {
        format!("{STARTMSG}{code}:{class} {DELIM}\n{body}\n{ENDMSG}{code} {DELIM}\n")
    }

    /// The counts of states at the end of a search.
    pub(crate) fn stats(generated: u64, distinct: u64, left: u64) -> String {
        message(
            code::STATS,
            CLASS_NONE,
            &format!(
                "{generated} states generated, {distinct} distinct states found, {left} states \
                 left on queue."
            ),
        )
    }

    /// A search that found no error, and its counts.
    pub(crate) fn held(generated: u64, distinct: u64) -> String {
        format!(
            "{}{}",
            message(
                code::SUCCESS,
                CLASS_NONE,
                "Model checking completed. No error has been found.\n  Estimates of the \
                 probability that TLC did not check all reachable states\n  because two distinct \
                 states had the same fingerprint:\n  calculated (optimistic):  val = 0.0"
            ),
            stats(generated, distinct, 0)
        )
    }

    /// The depth of a complete search.
    pub(crate) fn depth(depth: u64) -> String {
        message(
            code::SEARCH_DEPTH,
            CLASS_NONE,
            &format!("The depth of the complete state graph search is {depth}."),
        )
    }

    /// An invariant a behaviour violates.
    pub(crate) fn invariant_violated(name: &str) -> String {
        message(
            code::INVARIANT_VIOLATED_BEHAVIOR,
            CLASS_ERROR,
            &format!("Invariant {name} is violated."),
        )
    }

    /// An invariant the initial state `state` violates.
    pub(crate) fn invariant_violated_initially(name: &str, state: &str) -> String {
        message(
            code::INVARIANT_VIOLATED_INITIAL,
            CLASS_ERROR,
            &format!("Invariant {name} is violated by the initial state:\n{state}"),
        )
    }

    /// An action property a behaviour violates.
    pub(crate) fn action_property_violated(name: &str) -> String {
        message(
            code::ACTION_PROPERTY_VIOLATED_BEHAVIOR,
            CLASS_ERROR,
            &format!("Action property {name} is violated."),
        )
    }

    /// Temporal properties a behaviour violates, which TLC does not name.
    pub(crate) fn temporal_violated() -> String {
        message(
            code::TEMPORAL_PROPERTY_VIOLATED,
            CLASS_ERROR,
            "Temporal properties were violated.\n",
        )
    }

    /// What opens the behaviour of a violation.
    pub(crate) fn behaviour_follows() -> String {
        message(
            code::BEHAVIOR_UP_TO_THIS_POINT,
            CLASS_ERROR,
            "The behavior up to this point is:",
        )
    }

    /// The state numbered `number`, reached as `header` says (`<Initial
    /// predicate>` for the first), its variables the `/\ name = value`
    /// lines `variables`.
    pub(crate) fn state(number: usize, header: &str, variables: &str) -> String {
        message(
            code::STATE_PRINT2,
            CLASS_STATE,
            &format!("{number}: {header}\n{variables}\n"),
        )
    }

    /// The behaviour stuttering for ever after the state numbered `number`.
    pub(crate) fn stuttering(number: usize) -> String {
        message(
            code::STATE_PRINT3,
            CLASS_STATE,
            &format!("{number}: Stuttering"),
        )
    }

    /// A cycle back to the state numbered `number`, closed by `header`.
    pub(crate) fn back_to(number: usize, header: &str) -> String {
        message(
            code::BACK_TO_STATE,
            CLASS_STATE,
            &format!("{number}: Back to state: {header}\n"),
        )
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    /// A run whose evaluation error TLC printed as a message of no class: its
    /// `Attempted to ...` line, what it could not evaluate and the places it
    /// was evaluating, with no `Error:` line above them, then the behaviour.
    const UNOPENED_EVALUATION_ERROR: &str = "Computing initial states...
Attempted to check equality of string \"\" with non-string:
<<>>
The error occurred when TLC was evaluating the nested
expressions at the following positions:
0. Line 71, column 5 to line 74, column 20 in X
State 1: <Initial predicate>
/\\ told = <<>>
State 2: <Next line 9, col 1 to line 9, col 20 of module X>
/\\ told = <<114>>
Finished in 01s at (2026-12-11 10:00:01)";

    /// docs/adr/0214, the amendment of 2026-12-11: a report carries the
    /// message of an evaluation error TLC printed without `Error:` above its
    /// last lines, through the places TLC was evaluating, as it carries a
    /// block TLC opened with `Error:`. Turns red if `opens_error_block`
    /// reads `Error:` alone, or a block of it runs into the behaviour.
    #[test]
    fn a_report_carries_an_evaluation_error_tlc_printed_without_error() {
        assert_eq!(
            reported(UNOPENED_EVALUATION_ERROR, 2),
            "Attempted to check equality of string \"\" with non-string:\n\
             <<>>\n\
             The error occurred when TLC was evaluating the nested\n\
             expressions at the following positions:\n\
             0. Line 71, column 5 to line 74, column 20 in X\n\
             ...\n\
             /\\ told = <<114>>\n\
             Finished in 01s at (2026-12-11 10:00:01)"
        );
        assert!(opens_error_block(": Attempted to apply function:"));
        assert!(!opens_error_block("/\\ note = \"Attempted to\""));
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

    /// Turns red if a total divided among virtual machines run at once gives
    /// any of them more than its part, is not split again as one total is,
    /// or gives one less than the floor.
    #[test]
    fn a_total_divided_among_machines_at_once_is_split_for_each() {
        let parts = |count: usize| NonZeroUsize::new(count).expect("at least one");
        let total = Memory::of_total(8192);
        assert_eq!(total.divided(parts(1)), total);
        assert_eq!(total.divided(parts(2)), Memory::of_total(4096));
        assert_eq!(total.divided(parts(3)), Memory::of_total(2730));
        assert_eq!(
            total.divided(parts(64)),
            Memory::of_total(MEMORY_FLOOR_MB),
            "never under the floor"
        );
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

    /// docs/adr/0115, D15, "What a search keeps": a run whose configuration
    /// names a temporal property, as a run of each progress check of the
    /// judge does, checks it once, over the whole graph (`-lncheck final`,
    /// an option of TLC after its class), and a run that names none, as the
    /// run of the safe specification and of the graph of the states do, is
    /// given no such option. Turns red if a run of a temporal property is
    /// left to check it again and again while it searches, or the option is
    /// given the virtual machine or a run with nothing to check by it.
    #[test]
    fn a_temporal_property_is_checked_once_over_the_whole_graph() {
        let args_of = |config_text: &str| -> Vec<String> {
            let run = Run {
                tools: Tools {
                    java: Path::new("/opt/jre/bin/java"),
                    jar: Path::new("tla2tools.jar"),
                    library: None,
                },
                sources: Path::new("."),
                module: "M",
                config_name: "M.cfg",
                config_text,
                extra: &[],
                resources: Resources {
                    workers: NonZeroUsize::MIN,
                    memory: Memory::of_total(4096),
                },
                graph: Graph::Unasked,
            };
            java_command(&run, Path::new("."))
                .expect("a command")
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        for live in [
            "SPECIFICATION PLiveSpec\nINVARIANT\n    NoOverflow\nPROPERTY\n    MacrostepsEnd\n\
             CHECK_DEADLOCK FALSE\n",
            "SPECIFICATION Spec\nPROPERTIES Refines Live\n",
        ] {
            let args = args_of(live);
            let at = args.iter().position(|arg| arg == "-lncheck");
            assert_eq!(
                at.and_then(|at| args.get(at + 1)).map(String::as_str),
                Some("final"),
                "{args:?}"
            );
            let class = args.iter().position(|arg| arg == "tlc2.TLC");
            let config = args.iter().position(|arg| arg == "-config");
            assert!(class < at && at < config, "{args:?}");
        }
        for safe in [
            "SPECIFICATION PSpec\nINVARIANTS\n    Guarantee1\n    NoOverflow\n\
             CHECK_DEADLOCK FALSE\n",
            "SPECIFICATION PossibleSpec\nINVARIANT\n    NoOverflow\nCHECK_DEADLOCK FALSE\n",
            "",
        ] {
            let args = args_of(safe);
            assert!(!args.iter().any(|arg| arg == "-lncheck"), "{args:?}");
        }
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
            graph: Graph::Unasked,
        };
        let built = java_command(&run, Path::new(".")).expect("a command");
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

    /// docs/adr/0115, D15, "Searches made at once": turns red if the runs
    /// made at once are each given the whole of what the judge was given in
    /// place of a share of it, if a share of the processors or of the memory
    /// is not the one TLC's virtual machine is started with (`-workers`, the
    /// processors it sees, `-Xmx`), if one run at a time is given less than
    /// the whole, or if a share falls under a processor or the memory floor.
    #[test]
    fn runs_made_at_once_divide_the_processors_and_the_memory() {
        let given = Resources {
            workers: NonZeroUsize::new(24).expect("24 is not 0"),
            memory: Memory::of_total(8192),
        };
        let two = NonZeroUsize::new(2).expect("2 is not 0");
        assert_eq!(given.shared(NonZeroUsize::MIN), given);
        let share = given.shared(two);
        assert_eq!(share.workers.get(), 12);
        assert_eq!(share.memory, Memory::of_total(4096));
        assert!(2 * share.memory.total_mb() <= given.memory.total_mb());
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
            resources: share,
            graph: Graph::Unasked,
        };
        let args: Vec<String> = java_command(&run, Path::new("."))
            .expect("a command")
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().any(|arg| arg == "-Xmx2458m"), "{args:?}");
        assert!(
            args.iter().any(|arg| arg == "-XX:ActiveProcessorCount=12"),
            "{args:?}"
        );
        let workers = args.iter().position(|arg| arg == "-workers");
        assert_eq!(
            workers.and_then(|at| args.get(at + 1)).map(String::as_str),
            Some("12"),
            "{args:?}"
        );
        let many = given.shared(NonZeroUsize::new(64).expect("64 is not 0"));
        assert_eq!(many.workers, NonZeroUsize::MIN);
        assert_eq!(many.memory, Memory::of_total(MEMORY_FLOOR_MB));
    }

    /// Turns red if a run of TLC is not asked for its tool mode, the one in
    /// which every message it prints carries its code ([`messages`]), or is
    /// asked for it as an option of the virtual machine.
    #[test]
    fn tlc_is_run_in_its_tool_mode() {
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
            graph: Graph::Unasked,
        };
        let built = java_command(&run, Path::new(".")).expect("a command");
        let args: Vec<String> = built
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let class = args.iter().position(|arg| arg == "tlc2.TLC");
        let tool = args.iter().position(|arg| arg == "-tool");
        assert!(tool.is_some() && class < tool, "{args:?}");
    }

    /// Turns red if a run that ran out of memory is read as an answer, whose
    /// status a judge would take for a verdict, or is reported as a tool
    /// that is missing, which a consumer may skip.
    #[test]
    fn a_run_that_ran_out_of_memory_is_no_answer() {
        use crate::forge::diagnostic::ToDiagnostics;

        let memory = Memory::of_total(4096);
        let liveness = format!(
            "Checking temporal properties for the current state space\n{}",
            said::message(
                code::SYSTEM_OUT_OF_MEMORY_LIVENESS,
                CLASS_ERROR,
                "Java ran out of memory during liveness checking.  Running Java with a larger \
                 memory\nallocation pool (heap) may fix this."
            )
        );
        let refused = match answer(1, LIVENESS, liveness, None, memory) {
            Err(refused) => refused,
            Ok(answered) => panic!("an answer of status {}", answered.status),
        };
        assert_eq!(refused.exit_code(), 16, "{refused:?}");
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
        let held = answer(3, HOLDS, said::held(9, 5), None, memory)
            .expect("a run that ended is an answer");
        assert_eq!((held.run, held.status), (3, HOLDS));
        // The code decides, not the words: TLC's own report of memory it ran
        // out of, under any wording, is no answer, and its words outside a
        // message of that code are none.
        let reworded = said::message(code::SYSTEM_OUT_OF_MEMORY, CLASS_ERROR, "Heap exhausted.");
        assert!(matches!(
            answer(4, -1, reworded, None, memory),
            Err(FormalError::OutOfMemory { .. })
        ));
        let quoted = said::message(
            code::INVARIANT_VIOLATED_BEHAVIOR,
            CLASS_ERROR,
            "Invariant Java ran out of memory is violated.",
        );
        assert!(answer(5, SAFETY, quoted, None, memory).is_ok());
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
            graph: Graph::Unasked,
        };
        let built = java_command(&run, Path::new(".")).expect("a command");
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
            graph: Graph::Unasked,
        };
        let built = java_command(&run, Path::new(".")).expect("a command");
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
            graph: Graph::Unasked,
        };
        let built = java_command(&run, Path::new(".")).expect("a command");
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
        // The jar first, then the judge's folds a run that reads Apalache's
        // modules loads ([`folds_by_the_judge`]).
        let path = std::env::join_paths(["tla2tools.jar", "classes"]).expect("a path");
        let jar = args.iter().position(|arg| arg == "-cp").map(|at| at + 1);
        assert_eq!(
            jar.and_then(|at| args.get(at)).cloned(),
            Some(path.to_string_lossy().into_owned()),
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
            graph: Graph::Unasked,
        };
        let arguments = |work: &Path| -> Vec<String> {
            let built = java_command(&run, work).expect("a command");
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

    /// Turns red if a count is read of another message than TLC's counts of
    /// states, of words outside a message, of other than the last count, or
    /// of digits grouped by commas as anything but their number.
    #[test]
    fn the_last_count_of_distinct_states_is_read() {
        let progress = said::message(
            code::PROGRESS_STATS,
            CLASS_NONE,
            "Progress(2) at 2026-12-10 02:00:00: 12 states generated (720 s/min), 3 distinct \
             states found (180 ds/min), 1 states left on queue.",
        );
        assert_eq!(distinct_states(&progress), Some(3));
        assert_eq!(
            distinct_states(&format!("{progress}{}", said::stats(12, 9, 0))),
            Some(9)
        );
        assert_eq!(
            distinct_states(&said::stats(1_234_567, 1_000_000, 0).replace("1000000", "1,000,000")),
            Some(1_000_000)
        );
        let depth_first = said::message(
            code::STATS_DFID,
            CLASS_NONE,
            "40 states generated, 17 distinct states found.",
        );
        assert_eq!(distinct_states(&depth_first), Some(17));
        assert_eq!(
            distinct_states(
                "12 states generated, 9 distinct states found, 0 states left on queue."
            ),
            None,
            "words outside a message are no count"
        );
        assert_eq!(
            distinct_states(&said::message(code::STATS, CLASS_NONE, "9 distinct states")),
            None,
            "a message of the code in no form of it is no count"
        );
        assert_eq!(distinct_states("nothing"), None);
    }

    /// Turns red if the depth is read from anything but the line TLC prints
    /// after a complete search, if a report without it is given a depth, or
    /// if the digits of another count are taken for it.
    #[test]
    fn the_depth_of_the_complete_search_is_read() {
        let held = format!(
            "{}{}{}Finished in 01s\n",
            said::held(40, 17),
            said::depth(9),
            said::message(
                2268,
                CLASS_NONE,
                "The average outdegree of the complete state graph is 1 (minimum is 0, the \
                 maximum 3 and the 95th percentile is 2)."
            )
        );
        assert_eq!(search_depth(&held), Some(9));
        assert_eq!(search_depth(&said::depth(1)), Some(1));
        assert_eq!(
            search_depth(&format!("{}{}", said::depth(3), said::depth(12))),
            Some(12)
        );
        assert_eq!(search_depth(&said::stats(40, 17, 0)), None);
        assert_eq!(
            search_depth(&said::message(
                code::SEARCH_DEPTH,
                CLASS_NONE,
                "The depth of the complete state graph search is ."
            )),
            None
        );
        assert_eq!(
            search_depth("The depth of the complete state graph search is 9."),
            None,
            "words outside a message are no depth"
        );
        assert_eq!(search_depth("nothing"), None);
        let answer = Answer {
            run: 1,
            status: HOLDS,
            output: held,
            graph: None,
        };
        assert_eq!(
            (answer.distinct_states(), answer.search_depth()),
            (Some(17), Some(9))
        );
    }

    /// Turns red if an invariant is read of words outside a message of a
    /// violated invariant, of another code's message, or of a message of the
    /// code that fits no form of it; or one TLC names is lost or reordered.
    #[test]
    fn the_violated_invariants_are_read_in_order() {
        assert_eq!(
            violated_invariants(&said::invariant_violated("Safe")),
            vec!["Safe".to_string()]
        );
        assert_eq!(
            violated_invariants(&format!(
                "{}{}",
                said::invariant_violated_initially("Other", "/\\ x = 0\n"),
                said::invariant_violated("Safe")
            )),
            vec!["Other", "Safe"]
        );
        assert!(violated_invariants("Error: Invariant Safe is violated.").is_empty());
        assert!(violated_invariants(&said::action_property_violated("Safe")).is_empty());
        assert!(violated_invariants(&said::message(
            code::INVARIANT_VIOLATED_BEHAVIOR,
            CLASS_ERROR,
            "The invariant Safe was broken."
        ))
        .is_empty());
    }

    /// TLC 1.8 words a violated action property otherwise than 1.7.4 did;
    /// the violation is read by its code whatever the words. Turns red if a
    /// violation is read of words outside a message, or the message of a
    /// violation is not read as one.
    #[test]
    fn a_violation_is_read_by_its_code_and_not_its_words() {
        let reworded = said::message(
            code::ACTION_PROPERTY_VIOLATED_BEHAVIOR,
            CLASS_ERROR,
            "Action property line 3, col 1 to line 3, col 20 of module M is violated.",
        );
        assert_eq!(
            violation(&reworded).as_deref(),
            Some("Action property line 3, col 1 to line 3, col 20 of module M is violated.")
        );
        assert_eq!(
            violation(&format!(
                "{}{}",
                said::stats(3, 2, 0),
                said::temporal_violated()
            ))
            .as_deref(),
            Some("Temporal properties were violated.")
        );
        assert_eq!(
            violation("Error: Temporal properties were violated.\nError: Invariant S is violated."),
            None
        );
        assert_eq!(violation(&said::held(4, 4)), None);
    }

    /// Turns red if a message is lost where TLC left a line open before it,
    /// a message opened inside another takes the other's lines or loses its
    /// own, or a message never closed is read.
    #[test]
    fn the_messages_are_read_by_their_frames() {
        let inner = said::message(code::STATE_PRINT3, CLASS_STATE, "2: Stuttering");
        let nested = format!(
            "{STARTMSG}{}:{CLASS_ERROR} {DELIM}\nTemporal properties were violated.\n{inner}{ENDMSG}{} {DELIM}\n",
            code::TEMPORAL_PROPERTY_VIOLATED,
            code::TEMPORAL_PROPERTY_VIOLATED
        );
        let read = messages(&format!("Progress: half a line{nested}"));
        assert_eq!(
            read,
            vec![
                Message {
                    code: code::TEMPORAL_PROPERTY_VIOLATED,
                    class: CLASS_ERROR,
                    body: "Temporal properties were violated.".to_string(),
                },
                Message {
                    code: code::STATE_PRINT3,
                    class: CLASS_STATE,
                    body: "2: Stuttering".to_string(),
                },
            ]
        );
        let unclosed = format!(
            "{STARTMSG}{}:{CLASS_ERROR} {DELIM}\nInvariant Safe is violated.\n",
            code::INVARIANT_VIOLATED_BEHAVIOR
        );
        assert!(messages(&unclosed).is_empty());
        assert!(violated_invariants(&unclosed).is_empty());
    }

    /// Turns red if the plain form of TLC's output loses a line outside the
    /// messages, opens a message otherwise than its class opens it outside
    /// the tool mode, keeps a frame, or words a cycle's return otherwise than
    /// TLC does outside that mode; or if a report of a violation read in the
    /// tool mode shows less of it than one read of the plain form.
    #[test]
    fn the_plain_form_is_what_tlc_prints_outside_its_tool_mode() {
        let output = format!(
            "Starting...\n{}{}{}{}{}",
            said::invariant_violated("Safe"),
            said::behaviour_follows(),
            said::state(1, "<Initial predicate>", "/\\ x = 0"),
            said::back_to(1, "<Next line 3, col 1 to line 3, col 9 of module M>"),
            said::stats(3, 2, 0)
        );
        assert_eq!(
            plain(&output),
            "Starting...\n\
             Error: Invariant Safe is violated.\n\
             Error: The behavior up to this point is:\n\
             State 1: <Initial predicate>\n/\\ x = 0\n\n\
             Back to state 1: <Next line 3, col 1 to line 3, col 9 of module M>\n\
             3 states generated, 2 distinct states found, 0 states left on queue.\n"
        );
        assert_eq!(plain("no message\n"), "no message\n");
        let shown = reported(&output, 2);
        assert!(
            shown.contains("Error: Invariant Safe is violated."),
            "{shown}"
        );
        assert!(!shown.contains(DELIM), "{shown}");
    }

    /// Turns red if the plain form asked without some messages keeps one of
    /// them, or anything they hold, or loses a line besides them; or if the
    /// plain form asked without none differs from the plain form.
    #[test]
    fn the_plain_form_leaves_out_the_messages_asked() {
        let output = format!(
            "{}{}{}{}{}",
            said::invariant_violated("Safe"),
            said::state(1, "<Initial predicate>", "/\\ x = 0"),
            said::message(
                code::PROGRESS_STATS,
                CLASS_NONE,
                "Progress(1) at 2026-12-15 10:00:00: 2 states generated (120 s/min), 1 distinct \
                 states found (60 ds/min), 0 states left on queue."
            ),
            said::stats(2, 1, 0),
            said::message(
                code::FINISHED,
                CLASS_NONE,
                "Finished in 1000ms at (2026-12-15 10:00:01)"
            )
        );
        assert_eq!(
            plain_leaving_out(&output, &[code::PROGRESS_STATS, code::FINISHED]),
            "Error: Invariant Safe is violated.\n\
             State 1: <Initial predicate>\n/\\ x = 0\n\n\
             2 states generated, 1 distinct states found, 0 states left on queue.\n"
        );
        assert_eq!(plain_leaving_out(&output, &[]), plain(&output));
        assert!(plain(&output).contains("Progress(1) at"), "{output}");
        assert!(plain(&output).contains("Finished in"), "{output}");
    }

    /// Turns red if a variable TLC names unassigned is not read, or one is
    /// read where TLC names no successor state it could not complete.
    #[test]
    fn the_unassigned_variables_are_read_in_order() {
        let unspecified = |body: &str| {
            said::message(code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT, CLASS_ERROR, body)
        };
        assert_eq!(
            unassigned_variables(&format!(
                "{}{}",
                unspecified(
                    "Successor state is not completely specified by action Tx of the next-state \
                     relation. The following variable is not defined: state.\n"
                ),
                said::behaviour_follows()
            )),
            Some(vec!["state".to_string()])
        );
        assert_eq!(
            unassigned_variables(&unspecified(
                "Successor state is not completely specified by the next-state action. The \
                 following variables are not defined: state, world.\n"
            )),
            Some(vec!["state".to_string(), "world".to_string()])
        );
        assert_eq!(
            unassigned_variables(&unspecified(
                "Successor state is not completely specified by the next-state action.\n"
            )),
            Some(Vec::new())
        );
        assert_eq!(
            unassigned_variables(&unspecified("A successor state lacks state.")),
            None,
            "a message of the code in no form of it names nothing"
        );
        assert_eq!(
            unassigned_variables(
                "Error: Successor state is not completely specified by the next-state action. \
                 The following variable is not defined: state.\n"
            ),
            None,
            "words outside a message name nothing"
        );
        assert_eq!(unassigned_variables(&said::held(4, 4)), None);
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

    /// The bytes the judge's writer writes of a graph whose states carry
    /// `labels` labels ([`LABELLED_GRAPH_SOURCE`]): each of `states`, its
    /// fingerprint and whether each label holds, then each of `steps`.
    pub(crate) fn labelled_bytes(
        labels: usize,
        states: &[(i64, &[bool])],
        steps: &[(i64, i64)],
    ) -> Vec<u8> {
        let mut bytes = LABELLED_MAGIC.to_vec();
        bytes.extend_from_slice(&u32::try_from(labels).expect("a count").to_be_bytes());
        for (fingerprint, held) in states {
            assert_eq!(held.len(), labels, "a label for each");
            bytes.push(LABELLED_STATE);
            bytes.extend_from_slice(&fingerprint.to_be_bytes());
            let mut packed = vec![0u8; labels.div_ceil(8)];
            for (k, holds) in held.iter().enumerate() {
                if *holds {
                    packed[k / 8] |= 1 << (k % 8);
                }
            }
            bytes.extend_from_slice(&packed);
        }
        for (from, to) in steps {
            bytes.push(LABELLED_STEP);
            bytes.extend_from_slice(&from.to_be_bytes());
            bytes.extend_from_slice(&to.to_be_bytes());
        }
        bytes
    }

    /// docs/adr/0115, D15, "Written by the judge's writer": the reader of the
    /// labelled graph reads each record as the writer writes it. Turns red if
    /// the bytes of a record move (the tenth label is the lowest bit of the
    /// second byte), a label is read off another bit, a fingerprint off other
    /// bytes or in another order, a step's two states the other way round, if
    /// a graph TLC never opened is not read as empty, or if a graph that does
    /// not open as the writer's, that names another count of labels, that
    /// holds a record of no kind or that ends inside a record is read at all.
    #[test]
    fn a_labelled_graph_is_read_as_the_judges_writer_writes_it() {
        let mut held = [false; 10];
        held[0] = true;
        held[9] = true;
        let written: [&[u8]; 5] = [
            b"SCEG",
            &[0, 0, 0, 10],
            &[1, 0, 0, 0, 0, 0, 0, 0, 1, 0b0000_0001, 0b0000_0010],
            &[2, 0, 0, 0, 0, 0, 0, 0, 1],
            &(-2i64).to_be_bytes(),
        ];
        assert_eq!(
            labelled_bytes(10, &[(1, held.as_slice())], &[(1, -2)]),
            written.concat()
        );

        let bytes = labelled_bytes(
            10,
            &[(-2, held.as_slice()), (i64::MAX, [true; 10].as_slice())],
            &[(-2, i64::MAX)],
        );
        let mut graph = LabelledGraph::new(bytes.as_slice(), 10).expect("a graph");
        let Some(Record::State {
            fingerprint,
            labels,
        }) = graph.next_record().expect("a record")
        else {
            panic!("a state first")
        };
        assert_eq!(fingerprint, -2);
        assert_eq!((0..10).map(|k| labels.holds(k)).collect::<Vec<_>>(), held);
        let Some(Record::State {
            fingerprint,
            labels,
        }) = graph.next_record().expect("a record")
        else {
            panic!("a state second")
        };
        assert_eq!(fingerprint, i64::MAX);
        assert!((0..10).all(|k| labels.holds(k)));
        assert_eq!(
            graph.next_record().expect("a record"),
            Some(Record::Step {
                from: -2,
                to: i64::MAX
            })
        );
        assert_eq!(graph.next_record().expect("the end"), None);

        let mut empty = LabelledGraph::new(&b""[..], 3).expect("an empty graph");
        assert_eq!(empty.next_record().expect("the end"), None);
        assert!(
            LabelledGraph::new(&b"SCE"[..], 3).is_err(),
            "a header cut short"
        );
        assert!(
            LabelledGraph::new(&b"GECS\0\0\0\x03"[..], 3).is_err(),
            "another form"
        );
        let three = labelled_bytes(3, &[(5, [true, false, true].as_slice())], &[]);
        assert!(
            LabelledGraph::new(three.as_slice(), 4).is_err(),
            "another count"
        );
        let cut = &three[..three.len() - 1];
        let mut graph = LabelledGraph::new(cut, 3).expect("a header");
        assert!(graph.next_record().is_err(), "a record cut short");
        let mut unknown = labelled_bytes(3, &[], &[]);
        unknown.push(9);
        let mut graph = LabelledGraph::new(unknown.as_slice(), 3).expect("a header");
        assert!(graph.next_record().is_err(), "a record of no kind");
    }

    /// Turns red if the judge's writer and its reader name the graph's form
    /// otherwise: its first bytes, the bytes that open a record, the system
    /// properties that name the file and the labels, or the class TLC is told
    /// to load and the file it is compiled from, each written once on either
    /// side.
    #[test]
    fn the_judges_writer_writes_the_form_its_reader_reads() {
        let magic = u32::from_be_bytes(LABELLED_MAGIC);
        for declared in [
            format!("static final int MAGIC = 0x{magic:08X};"),
            format!("static final byte STATE = {LABELLED_STATE};"),
            format!("static final byte STEP = {LABELLED_STEP};"),
            format!("static final String FILE_PROPERTY = \"{GRAPH_FILE_PROPERTY}\";"),
            format!("static final String LABELS_PROPERTY = \"{LABELS_PROPERTY}\";"),
        ] {
            assert!(LABELLED_GRAPH_SOURCE.contains(&declared), "{declared}");
        }
        let (package, class) = LABELLED_GRAPH_CLASS
            .rsplit_once('.')
            .expect("a class in a package");
        assert!(LABELLED_GRAPH_SOURCE.contains(&format!("\npackage {package};\n")));
        assert!(LABELLED_GRAPH_SOURCE.contains(&format!(
            "\npublic final class {class} implements IStateWriter {{\n"
        )));
        assert_eq!(WRITER_SOURCE, format!("{class}.java"));
    }

    /// The judge's folds replace the two folds the text TLC reads folds
    /// through (`crate::formal::iteration::CHECKED`), Apalache's
    /// `ApaFoldSeqLeft` and `Repeat`, each by the name and the module
    /// Apalache.tla defines it in and with its three arguments, and the class
    /// TLC is told to load as the index of its overrides is the one the source
    /// declares, an index of TLC's. Turns red if the source names another
    /// operator, module or class than the judge loads, if a fold of
    /// `Iteration` is no longer one of the two, or if an override is made to
    /// warn, which has TLC print a message on every run and warn of a module
    /// a run that reads no Apalache lacks.
    #[test]
    fn the_judges_folds_replace_the_folds_tlc_reads_by_their_names() {
        let (package, class) = FOLDS_CLASS.rsplit_once('.').expect("a class in a package");
        assert!(FOLDS_SOURCE.contains(&format!("\npackage {package};\n")));
        assert!(FOLDS_SOURCE.contains(&format!(
            "\npublic final class {class} implements ITLCOverrides {{\n"
        )));
        assert_eq!(FOLDS_SOURCE_FILE, format!("{class}.java"));
        assert!(FOLDS_SOURCE.contains("static final String MODULE = \"Apalache\";"));
        for (operator, method) in [
            (
                "ApaFoldSeqLeft",
                "public static Value foldSeqLeft(final OpValue op, final Value start, \
                 final Value seq) {",
            ),
            (
                "Repeat",
                "public static Value repeat(final OpValue op, final Value count, \
                 final Value start) {",
            ),
        ] {
            let annotated = format!(
                "@TLAPlusOperator(identifier = \"{operator}\", module = MODULE, warn = false)\n    \
                 {method}"
            );
            assert!(FOLDS_SOURCE.contains(&annotated), "{annotated}");
            assert!(
                crate::formal::iteration::CHECKED.contains(&format!("== {operator}(")),
                "Iteration folds through {operator}"
            );
        }
        assert_eq!(FOLDS_SOURCE.matches("@TLAPlusOperator(").count(), 2);
    }

    /// A run of a module `M` with `library` and `graph`, made of nothing.
    fn library_run(library: Option<&'static Path>, graph: Graph) -> Run<'static> {
        Run {
            tools: Tools {
                java: Path::new("/opt/jdk/bin/java"),
                jar: Path::new("/opt/tlc/tla2tools.jar"),
                library,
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
            graph,
        }
    }

    /// The names of the sources of the judge's classes `run` compiles.
    fn compiled_sources(run: &Run<'_>) -> Vec<&'static str> {
        judges_classes(run).iter().map(|(file, _)| *file).collect()
    }

    /// A run that reads Apalache's modules has TLC fold by the judge's folds:
    /// they are compiled for it, beside the writer where it asks for the
    /// labelled graph, they are on its class path, and TLC is told, before its
    /// class, to load them as the index of its overrides; a run that reads no
    /// Apalache compiles none and names none. Turns red if a run that reads
    /// Apalache's folds leaves them to Apalache.tla's recursion
    /// (`folds_by_the_judge`), which a walk of a few thousand bytes spent
    /// TLC's stack on, the folds are left off the class path, or the property
    /// is given after TLC's class, where the virtual machine hands it to TLC
    /// as an argument.
    #[test]
    fn a_run_that_reads_apalache_has_tlc_fold_by_the_judges_folds() {
        let apalache = Some(Path::new("/opt/apalache/modules"));
        let arguments = |command: &Command| -> Vec<String> {
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let work = Path::new("/work");
        let property = format!("-D{OVERRIDES_PROPERTY}={FOLDS_CLASS}");
        assert_eq!(property, "-Dtlc2.overrides.TLCOverrides=sce.formal.Folds");

        let folded = library_run(apalache, Graph::Unasked);
        assert_eq!(compiled_sources(&folded), [FOLDS_SOURCE_FILE]);
        let args = arguments(&java_command(&folded, work).expect("a command"));
        let at = |wanted: &str| args.iter().position(|arg| arg == wanted);
        let class = at("tlc2.TLC").expect("TLC's class");
        assert!(
            at(property.as_str()).is_some_and(|given| given < class),
            "{args:?}"
        );
        let path = std::env::join_paths(["/opt/tlc/tla2tools.jar", "classes"]).expect("a path");
        assert_eq!(
            at("-cp").map(|cp| args[cp + 1].clone()),
            Some(path.to_string_lossy().into_owned()),
            "{args:?}"
        );
        let compile = arguments(&javac_command(&folded, work, &compiled_sources(&folded)));
        assert_eq!(
            compile[compile.len() - 3..],
            ["-d", "classes", "Folds.java"],
            "{compile:?}"
        );

        let labelled = library_run(apalache, Graph::Labelled(vec!["sce_holds_1".to_string()]));
        assert_eq!(
            compiled_sources(&labelled),
            [WRITER_SOURCE, FOLDS_SOURCE_FILE]
        );
        let args = arguments(&java_command(&labelled, work).expect("a command"));
        assert!(args.contains(&property), "{args:?}");

        for unread in [
            library_run(None, Graph::Unasked),
            library_run(None, Graph::Whole),
        ] {
            assert_eq!(compiled_sources(&unread), Vec::<&str>::new());
            let args = arguments(&java_command(&unread, work).expect("a command"));
            assert!(
                !args.iter().any(|arg| arg.contains(OVERRIDES_PROPERTY)),
                "{args:?}"
            );
            let cp = args
                .iter()
                .position(|arg| arg == "-cp")
                .expect("a class path");
            assert_eq!(args[cp + 1], "/opt/tlc/tla2tools.jar", "{args:?}");
        }
    }

    /// A module that folds a sequence of 262140 elements, the bound of a
    /// protocol's bulk message, by each fold of the semantics (Values.tla's
    /// `FoldSeqLeftStrict` and `RepeatStrict`), each step holding where every
    /// element or count before it came in order.
    const DEEP_FOLDS: &str = "---- MODULE DeepFolds ----\n\
                              EXTENDS Integers, Sequences, Values\n\
                              VARIABLE folded\n\
                              Long == [i \\in 1..262140 |-> i]\n\
                              InOrder(n, e) == IF e = n + 1 THEN n + 1 ELSE -1\n\
                              Init == folded = <<FoldSeqLeftStrict(InOrder, 0, Long), \
                              RepeatStrict(InOrder, 262140, 0)>>\n\
                              Next == UNCHANGED folded\n\
                              Folded == folded = <<262140, 262140>>\n====\n";

    /// The pinned TLC, run as every run that reads Apalache's modules is,
    /// folds a sequence as long as a protocol's bulk message, 262140 elements,
    /// by each fold of the semantics, in order, and holds the module's
    /// invariant of one state. Turns red if TLC evaluates the folds by
    /// Apalache.tla's recursion again (`folds_by_the_judge`), whose stack a
    /// fold of a few thousand passes spent (TLC then answers 255 and judges
    /// nothing), if the judge's folds skip or reorder an element or a count,
    /// or if they are not compiled or not loaded. The gate formal-models runs
    /// it by name with `--ignored`, where the pinned tools are
    /// (`ignored_tests` in its registry entry).
    #[test]
    #[ignore = "needs the pinned Java, TLC and Apalache's modules: sce-codegen formal install"]
    fn a_fold_of_a_protocols_length_is_judged_by_tlc() {
        let admitted =
            Admitted::pinned(&toolchain::pinned(), true).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-deep-folds").expect("a working directory");
        std::fs::write(sources.path().join("DeepFolds.tla"), DEEP_FOLDS)
            .expect("the module is written");
        let ran = run(&Run {
            tools: admitted.tools(),
            sources: sources.path(),
            module: "DeepFolds",
            config_name: "DeepFolds.cfg",
            config_text: "CONSTANTS\n    CutToTLC = TRUE\n    BoundInBytes = TRUE\n\
                          INIT Init\nNEXT Next\nINVARIANT Folded\n",
            extra: &[],
            resources: Resources {
                workers: NonZeroUsize::MIN,
                memory: Memory::of_total(4096),
            },
            graph: Graph::Unasked,
        })
        .expect("TLC answers");
        assert_eq!(ran.status, HOLDS, "{}", ran.output);
        assert_eq!(ran.distinct_states(), Some(1), "{}", ran.output);
    }

    /// docs/adr/0115, D15, "Written by the judge's writer": a run asked for
    /// the labelled graph has TLC load the judge's writer, compiled into the
    /// run's directory by the javac beside the pinned `java` against the
    /// pinned TLC, and tells the writer the file and the labels; a run asked
    /// for the graph of whole states has TLC's own writer; a run asked for
    /// none, no writer. Turns red if the labelled graph is asked of TLC's dot
    /// writer, the writer is left off the class path or the properties are
    /// given after TLC's class (where the virtual machine reads them as TLC's
    /// arguments), the labels are named out of their order, or javac is run
    /// otherwise than the pinned JDK's, in the run's directory, with its
    /// memory and its temporary directory the run's.
    #[test]
    fn a_labelled_run_has_tlc_load_the_judges_writer() {
        let run = |graph: Graph| Run {
            tools: Tools {
                java: Path::new("/opt/jdk/bin/java"),
                jar: Path::new("/opt/tlc/tla2tools.jar"),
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
            graph,
        };
        let arguments = |command: &Command| -> Vec<String> {
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let work = Path::new("/work");
        let labelled = run(Graph::Labelled(vec![
            "sce_holds_1".to_string(),
            "sce_holds_2".to_string(),
        ]));
        let args = arguments(&java_command(&labelled, work).expect("a command"));
        let at = |wanted: &str| {
            args.iter()
                .position(|arg| arg == wanted)
                .unwrap_or_else(|| panic!("{wanted} in {args:?}"))
        };
        let class = at("tlc2.TLC");
        assert!(at("-Dsce.formal.graph=graph.labelled") < class, "{args:?}");
        assert!(
            at("-Dsce.formal.labels=sce_holds_1,sce_holds_2") < class,
            "{args:?}"
        );
        let path = std::env::join_paths(["/opt/tlc/tla2tools.jar", "classes"]).expect("a path");
        assert_eq!(args[at("-cp") + 1], path.to_string_lossy(), "{args:?}");
        assert_eq!(args[at("-dump") + 1], "class,sce.formal.LabelledGraph");
        assert_eq!(args.iter().filter(|arg| *arg == "-dump").count(), 1);
        assert!(!args.iter().any(|arg| arg == "dot"), "{args:?}");

        let whole = arguments(&java_command(&run(Graph::Whole), work).expect("a command"));
        let dump = whole.iter().position(|arg| arg == "-dump").expect("a dump");
        assert_eq!(whole[dump + 1..dump + 3], ["dot", "graph.dot"]);
        let cp = whole
            .iter()
            .position(|arg| arg == "-cp")
            .expect("a class path");
        assert_eq!(whole[cp + 1], "/opt/tlc/tla2tools.jar");
        assert!(
            !whole.iter().any(|arg| arg.starts_with("-Dsce.formal.")),
            "{whole:?}"
        );
        let unasked = arguments(&java_command(&run(Graph::Unasked), work).expect("a command"));
        assert!(!unasked.iter().any(|arg| arg == "-dump"), "{unasked:?}");
        assert_eq!(Graph::Unasked.file(), None);

        let files: Vec<&str> = judges_classes(&labelled)
            .iter()
            .map(|(file, _)| *file)
            .collect();
        assert_eq!(files, [WRITER_SOURCE]);
        let compile = javac_command(&labelled, work, &files);
        assert_eq!(
            Path::new(compile.get_program()),
            Path::new("/opt/jdk/bin/javac")
        );
        assert_eq!(compile.get_current_dir(), Some(work));
        let args = arguments(&compile);
        for wanted in [
            format!("-J-Xmx{}m", labelled.resources.memory.heap_mb()),
            "-J-Djava.io.tmpdir=/work/tmp".to_string(),
            "-J-XX:-UsePerfData".to_string(),
            "-proc:none".to_string(),
        ] {
            assert!(args.contains(&wanted), "{wanted} in {args:?}");
        }
        assert_eq!(
            args[args.len() - 5..],
            [
                "-cp",
                "/opt/tlc/tla2tools.jar",
                "-d",
                "classes",
                "LabelledGraph.java"
            ]
        );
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
            graph: Graph::Whole,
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

    /// A counter of two variables that counts `x` to 3 and stays there:
    /// `Small` holds of every state, `Tiny` not of the third, and the action
    /// property `Twice` not of the first step.
    const CODES: &str = "---- MODULE Codes ----\nEXTENDS Naturals\nVARIABLES x, y\n\
                         vars == <<x, y>>\nInit == x = 0 /\\ y = 0\n\
                         Next == x' = (IF x < 3 THEN x + 1 ELSE 3) /\\ y' = y\n\
                         Spec == Init /\\ [][Next]_vars\nSmall == x <= 3\nTiny == x < 2\n\
                         Twice == [][x' = x + 2]_vars\n====\n";

    /// docs/adr/0217, D5: the pinned TLC, run as every run is, is read by
    /// the codes of its messages: the counts and the depth of a search that
    /// holds, the invariant a run violates and the behaviour that violates
    /// it, and an action property violated, which TLC 1.8 words otherwise
    /// than 1.7.4 did. Turns red if the pinned TLC is not run in its tool
    /// mode, prints a message this judge reads under another code or in
    /// another form than its template, or the plain form keeps a frame. The
    /// gate formal-models runs it by name with `--ignored`, where the pinned
    /// tools are (`ignored_tests` in its registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_pinned_tlc_is_read_by_the_codes_of_its_messages() {
        let admitted =
            Admitted::pinned(&toolchain::pinned(), false).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-codes").expect("a working directory");
        std::fs::write(sources.path().join("Codes.tla"), CODES).expect("the module is written");
        let resources = Resources {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(2048),
        };
        let ran = |config: &str| {
            run(&Run {
                tools: admitted.tools(),
                sources: sources.path(),
                module: "Codes",
                config_name: "Codes.cfg",
                config_text: config,
                extra: &[],
                resources,
                graph: Graph::Unasked,
            })
            .expect("TLC answers")
        };
        let held = ran("INIT Init\nNEXT Next\nINVARIANT Small\n");
        assert_eq!(held.status, HOLDS, "{}", held.output);
        assert_eq!(
            (held.distinct_states(), held.search_depth()),
            (Some(4), Some(4)),
            "{}",
            held.output
        );
        let broken = ran("INIT Init\nNEXT Next\nINVARIANT Tiny\n");
        assert_eq!(broken.status, SAFETY, "{}", broken.output);
        assert_eq!(
            violated_invariants(&broken.output),
            ["Tiny"],
            "{}",
            broken.output
        );
        let behaviour = crate::formal::behaviour::read(&broken.output).expect("a behaviour");
        assert_eq!(behaviour.states.len(), 3, "{}", broken.output);
        assert_eq!(behaviour.states[0].action, None);
        assert_eq!(behaviour.states[2].action.as_deref(), Some("Next"));
        assert_eq!(
            behaviour.states[2].variables.get("x").map(String::as_str),
            Some("2")
        );
        let action = ran("SPECIFICATION Spec\nPROPERTY Twice\n");
        assert_eq!(action.status, LIVENESS, "{}", action.output);
        assert!(
            messages(&action.output)
                .iter()
                .any(|m| m.code == code::ACTION_PROPERTY_VIOLATED_BEHAVIOR),
            "{}",
            action.output
        );
        assert!(violation(&action.output).is_some(), "{}", action.output);
        assert!(!plain(&action.output).contains(DELIM), "{}", action.output);
    }

    /// A dial that counts to 3 and stays there.
    const DIAL: &str = "---- MODULE Dial ----\nEXTENDS Naturals\nVARIABLE x\nvars == <<x>>\n\
                        Init == x = 0\nNext == x' = IF x < 3 THEN x + 1 ELSE 3\n====\n";

    /// Checks of the dial's states, each an operator of the module the
    /// carrying module extends: `x = 3` stays possible from every state and
    /// `x = 0` does not, `x <= 3` holds in every state and `x < 3` does not.
    const DIAL_CHECKS: &str = "---- MODULE DialChecks ----\nEXTENDS Dial\n\
                               AtThree == x = 3\nAtZero == x = 0\nAtMostThree == x <= 3\n\
                               BelowThree == x < 3\n====\n";

    /// The names of [`DIAL_CHECKS`]'s checks, what each says of `x`, and
    /// what the graph of the dial is to decide of each.
    const DIAL_PREDICATES: [&str; 4] = ["AtThree", "AtZero", "AtMostThree", "BelowThree"];

    /// The dial and its checks, written into `sources`; the variables the
    /// carrying module gives a value, read off them.
    fn dial_sources(sources: &Path) -> Vec<String> {
        std::fs::write(sources.join("Dial.tla"), DIAL).expect("the module is written");
        std::fs::write(sources.join("DialChecks.tla"), DIAL_CHECKS)
            .expect("the checks are written");
        let variables = crate::formal::models::staged_variables("DialChecks", sources, &[]);
        assert_eq!(variables, ["x"]);
        variables
    }

    /// A grid of two counters, each step moving one of them on round a ring of
    /// four: sixteen states, each with two successors.
    const GRID: &str = "---- MODULE Grid ----\nEXTENDS Naturals\nVARIABLES x, y\n\
                        vars == <<x, y>>\nInit == x = 0 /\\ y = 0\n\
                        Next == \\/ x' = (x + 1) % 4 /\\ y' = y\n\
                        \x20       \\/ y' = (y + 1) % 4 /\\ x' = x\n====\n";

    /// Checks of the grid's states, ten so that the labels of a state take
    /// two bytes of the labelled graph: `x` at each value, `y` at each, the
    /// origin and the diagonal.
    const GRID_CHECKS: &str = "---- MODULE GridChecks ----\nEXTENDS Grid\n\
                               X0 == x = 0\nX1 == x = 1\nX2 == x = 2\nX3 == x = 3\n\
                               Y0 == y = 0\nY1 == y = 1\nY2 == y = 2\nY3 == y = 3\n\
                               Origin == x = 0 /\\ y = 0\nDiagonal == x = y\n====\n";

    /// The names of [`GRID_CHECKS`]'s checks, in the order the carrying
    /// module numbers them.
    const GRID_PREDICATES: [&str; 10] = [
        "X0", "X1", "X2", "X3", "Y0", "Y1", "Y2", "Y3", "Origin", "Diagonal",
    ];

    /// Whether each of [`GRID_PREDICATES`] holds where the grid's counters
    /// are `x` and `y`.
    fn grid_held(x: i64, y: i64) -> Vec<bool> {
        let mut held: Vec<bool> = (0..4)
            .map(|v| x == v)
            .chain((0..4).map(|v| y == v))
            .collect();
        held.extend([x == 0 && y == 0, x == y]);
        held
    }

    /// The states of a graph, each by its fingerprint with its labels, and its
    /// steps, sorted.
    type GraphRead = (BTreeMap<i64, Vec<bool>>, Vec<(i64, i64)>);

    /// docs/adr/0115, D15, "Written by the judge's writer": the labelled graph
    /// the judge's writer writes through the pipe is the graph TLC's own
    /// writer writes whole of the same module, state for state, label for
    /// label and step for step, and decides what the run of it decides. The
    /// module carries the grid's ten checks ([`GRID_CHECKS`]), so a state's
    /// labels take two bytes, and TLC runs four workers, so the writer is
    /// handed states by several at once. Turns red if the writer is not
    /// compiled or not loaded, writes a state twice or leaves one out, writes
    /// a step of its own or loses one, writes a label off another variable or
    /// another bit than the reader reads it from, or if a state that carries
    /// no label is read as one. The gate formal-models runs it by name with
    /// `--ignored`, where the pinned tools are (`ignored_tests` in its
    /// registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_labelled_graph_is_the_graph_tlc_writes_whole() {
        use crate::formal::models::{
            carrying_module_each, labelled_over, staged_variables, Carrying, Over,
        };
        let admitted =
            Admitted::pinned(&toolchain::pinned(), false).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-graph-grid").expect("a working directory");
        std::fs::write(sources.path().join("Grid.tla"), GRID).expect("the module is written");
        std::fs::write(sources.path().join("GridChecks.tla"), GRID_CHECKS)
            .expect("the checks are written");
        let variables = staged_variables("GridChecks", sources.path(), &[]);
        assert_eq!(variables, ["x", "y"]);
        let carried = "GridPossible";
        let text = carrying_module_each(
            carried,
            "GridChecks",
            &variables,
            &GRID_PREDICATES,
            ("Init", "Next", "vars"),
        );
        let config = "SPECIFICATION PossibleSpec\n";
        let resources = Resources {
            workers: NonZeroUsize::new(4).expect("four workers"),
            memory: Memory::of_total(2048),
        };
        let labels: Vec<String> = (1..=GRID_PREDICATES.len())
            .map(|n| format!("sce_holds_{n}"))
            .collect();

        // The graph TLC's own writer writes, every state whole.
        let whole = graph_whole(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            config,
            resources,
        );
        let readers: Vec<regex::Regex> = labels
            .iter()
            .map(|label| {
                regex::Regex::new(&format!(r"\b{label} = (TRUE|FALSE)\b"))
                    .expect("a valid expression")
            })
            .collect();
        let value_of = |label: &str, name: &str| -> i64 {
            regex::Regex::new(&format!(r"\b{name} = (-?[0-9]+)"))
                .expect("a valid expression")
                .captures(label)
                .and_then(|found| found[1].parse().ok())
                .unwrap_or_else(|| panic!("a state of the grid: {label}"))
        };
        let mut whole_read: GraphRead = (BTreeMap::new(), Vec::new());
        for line in whole.lines() {
            if let Some((from, to)) = dot_step(line) {
                let number = |id: &str| -> i64 { id.parse().expect("a fingerprint") };
                whole_read.1.push((number(from), number(to)));
            } else if let Some(state) = DotState::of(line) {
                let label = dot_unescaped(state.label);
                let held: Vec<bool> = readers
                    .iter()
                    .map(|reader| {
                        &reader
                            .captures(&label)
                            .unwrap_or_else(|| panic!("a label of each check: {label}"))[1]
                            == "TRUE"
                    })
                    .collect();
                assert_eq!(
                    held,
                    grid_held(value_of(&label, "x"), value_of(&label, "y")),
                    "each label is its check of the state: {label}"
                );
                let fingerprint: i64 = state.fingerprint.parse().expect("a fingerprint");
                assert!(
                    whole_read.0.insert(fingerprint, held).is_none(),
                    "a state written twice: {label}"
                );
            }
        }
        whole_read.1.sort_unstable();
        assert_eq!(
            (whole_read.0.len(), whole_read.1.len()),
            (16, 32),
            "{whole}"
        );

        // The graph the judge's writer writes of the same module.
        let extra = [(format!("{carried}.tla"), text.clone())];
        let config_name = format!("{carried}.cfg");
        let asked = Run {
            tools: admitted.tools(),
            sources: sources.path(),
            module: carried,
            config_name: &config_name,
            config_text: config,
            extra: &extra,
            resources,
            graph: Graph::Labelled(labels.clone()),
        };
        let (answer, labelled_read) = run_reading(&asked, |graph| -> Result<GraphRead, String> {
            let mut graph = LabelledGraph::new(graph, GRID_PREDICATES.len())?;
            let mut read: GraphRead = (BTreeMap::new(), Vec::new());
            while let Some(record) = graph.next_record()? {
                match record {
                    Record::Step { from, to } => read.1.push((from, to)),
                    Record::State {
                        fingerprint,
                        labels,
                    } => {
                        let held: Vec<bool> = (0..GRID_PREDICATES.len())
                            .map(|k| labels.holds(k))
                            .collect();
                        if read.0.insert(fingerprint, held).is_some() {
                            return Err(format!("the state {fingerprint} is written twice"));
                        }
                    }
                }
            }
            read.1.sort_unstable();
            Ok(read)
        })
        .expect("TLC runs");
        assert_eq!(answer.status, HOLDS, "{}", answer.output);
        assert_eq!(answer.distinct_states(), Some(16), "{}", answer.output);
        assert_eq!(
            labelled_read.expect("the labelled graph is read"),
            whole_read
        );

        // What the one graph decides, and a module whose states carry no label.
        let over: Vec<Over> = GRID_PREDICATES
            .iter()
            .map(|name| match *name {
                "Origin" | "X3" => Over::Possible,
                _ => Over::Every,
            })
            .collect();
        let asked: Vec<(String, Over)> = labels.iter().cloned().zip(over.iter().copied()).collect();
        let read = labelled_over(
            None,
            &Carrying {
                tools: admitted.tools(),
                sources: sources.path(),
                carried: (carried, text.as_str()),
                beside: &[],
                config_text: config,
                resources,
            },
            &asked,
        )
        .expect("TLC runs")
        .expect("a graph is read");
        assert_eq!(read.states, 16);
        let mut expected = vec![false; GRID_PREDICATES.len()];
        expected[3] = true;
        expected[8] = true;
        assert_eq!(read.held, expected);
        let unlabelled = labelled_over(
            None,
            &Carrying {
                tools: admitted.tools(),
                sources: sources.path(),
                carried: (
                    "GridAlone",
                    "---- MODULE GridAlone ----\nEXTENDS GridChecks\n\
                     AloneSpec == Init /\\ [][Next]_vars\n====\n",
                ),
                beside: &[],
                config_text: "SPECIFICATION AloneSpec\n",
                resources,
            },
            &asked,
        )
        .expect("TLC runs");
        assert!(
            unlabelled.is_err(),
            "a state that carries no label is read as one: {unlabelled:?}"
        );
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
            graph: Graph::Whole,
        };
        let (answer, graph) = run_reading(&asked, |graph| {
            let mut text = String::new();
            std::io::Read::read_to_string(graph, &mut text).map(|_| text)
        })
        .expect("TLC runs");
        assert_eq!(answer.status, HOLDS, "{}", answer.output);
        graph.expect("the graph is read")
    }

    /// docs/adr/0115, D15, "Labelled by the step": the carrying module's
    /// graph is the graph of the specification it extends, each state
    /// labelled by variables of its own with whether each predicate holds
    /// there. The module is the dial's checks ([`DIAL_CHECKS`]). The run of
    /// the dial alone writes its states and steps; the run of the carrying
    /// module writes as many states, one for each of the dial's, the same
    /// steps between them, and each label gives a predicate the value it has
    /// of the state's `x`. Turns red if a carried variable splits a state of
    /// the dial in two (a label that is not a function of the state's
    /// values, as one read off the state before would be), if a label gives
    /// a predicate another value than the state's, or if a check is decided
    /// otherwise than the states say. The gate formal-models runs it by name
    /// with `--ignored`, where the pinned tools are (`ignored_tests` in its
    /// registry entry).
    #[test]
    #[ignore = "needs the pinned Java and TLC: sce-codegen formal install"]
    fn the_graph_labelled_by_the_step_is_the_graph_of_the_module() {
        use crate::formal::models::{carrying_module_each, decided_over_graph, Carrying, Over};
        use std::collections::BTreeSet;
        let admitted =
            Admitted::pinned(&toolchain::pinned(), false).expect("the pinned TLC is installed");
        let sources = WorkDir::new("test-graph-step").expect("a working directory");
        let variables = dial_sources(sources.path());
        let of_x: [fn(i64) -> bool; 4] = [|x| x == 3, |x| x == 0, |x| x <= 3, |x| x < 3];
        let over = [Over::Possible, Over::Possible, Over::Every, Over::Every];
        let carried = "DialPossible";
        let text = carrying_module_each(
            carried,
            "DialChecks",
            &variables,
            &DIAL_PREDICATES,
            ("Init", "Next", "vars"),
        );
        let resources = Resources {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(2048),
        };
        let labels: Vec<String> = (1..=DIAL_PREDICATES.len())
            .map(|n| format!("sce_holds_{n}"))
            .collect();
        let expected = [true, false, true, false];

        let alone = graph_whole(
            admitted.tools(),
            sources.path(),
            (
                "DialAlone",
                "---- MODULE DialAlone ----\nEXTENDS DialChecks\n\
                 AloneSpec == Init /\\ [][Next]_vars\n====\n",
            ),
            "SPECIFICATION AloneSpec\n",
            resources,
        );
        let labelled_graph = graph_whole(
            admitted.tools(),
            sources.path(),
            (carried, text.as_str()),
            "SPECIFICATION PossibleSpec\n",
            resources,
        );
        let value_of_x = regex::Regex::new(r"\bx = (-?[0-9]+)").expect("a valid expression");
        // Each state of a graph by its fingerprint, as the value of `x` and
        // its whole label.
        let states = |graph: &str| -> BTreeMap<String, (i64, String)> {
            graph
                .lines()
                .filter_map(DotState::of)
                .map(|state| {
                    let label = dot_unescaped(state.label);
                    let x = value_of_x
                        .captures(&label)
                        .and_then(|found| found[1].parse().ok())
                        .unwrap_or_else(|| panic!("a state of the dial: {label}"));
                    (state.fingerprint.to_string(), (x, label))
                })
                .collect()
        };
        // Each step of a graph, as the values of `x` it goes between.
        let steps =
            |graph: &str, states: &BTreeMap<String, (i64, String)>| -> BTreeSet<(i64, i64)> {
                graph
                    .lines()
                    .filter_map(dot_step)
                    .map(|(from, to)| (states[from].0, states[to].0))
                    .collect()
            };
        let (alone_states, labelled_states) = (states(&alone), states(&labelled_graph));
        assert_eq!(alone_states.len(), 4, "{alone}");
        assert_eq!(
            labelled_states.len(),
            4,
            "one state of the module for each: {labelled_graph}"
        );
        let values = |states: &BTreeMap<String, (i64, String)>| -> BTreeSet<i64> {
            states.values().map(|(x, _)| *x).collect()
        };
        assert_eq!(
            values(&alone_states),
            values(&labelled_states),
            "{labelled_graph}"
        );
        assert_eq!(
            steps(&alone, &alone_states),
            steps(&labelled_graph, &labelled_states),
            "{labelled_graph}"
        );
        for (_, label) in alone_states.values() {
            assert!(
                !label.contains("sce_holds"),
                "a state of the dial alone: {label}"
            );
        }
        for (x, label) in labelled_states.values() {
            for (variable, holds) in labels.iter().zip(of_x) {
                let value = if holds(*x) { "TRUE" } else { "FALSE" };
                assert!(
                    label.contains(&format!("{variable} = {value}")),
                    "the label gives {variable} = {value} where x = {x}: {label}"
                );
            }
        }
        let decided = decided_over_graph(
            None,
            &Carrying {
                tools: admitted.tools(),
                sources: sources.path(),
                carried: (carried, text.as_str()),
                beside: &[],
                config_text: "SPECIFICATION PossibleSpec\n",
                resources,
            },
            &over,
        )
        .expect("TLC runs")
        .expect("a graph is read");
        assert_eq!(decided, expected);
    }

    /// docs/adr/0115, D15, "Labelled by the step": over a model of
    /// docs/formal, the graph of the module that carries what must stay
    /// possible holds as many states as the manifest records its run found,
    /// and decides what is possible as the manifest says each run answers.
    /// The model is EventJournal, whose run `EventJournal_live.cfg` holds
    /// with `CaughtUp` possible and `EventJournal_possible_without_release.cfg`
    /// finds it not. Turns red if a carried variable splits a state of the
    /// model (a label that reads a value of the state before), if the
    /// variables the labels are given are not the model's, or if what is
    /// possible is decided otherwise than the manifest's verdicts. The gate
    /// formal-models runs it by name with `--ignored`, where the pinned
    /// tools are (`ignored_tests` in its registry entry).
    #[test]
    #[ignore = "needs the pinned Java, TLC and Apalache's modules: sce-codegen formal install"]
    fn a_model_of_the_manifest_keeps_its_states_and_its_verdicts_under_its_labels() {
        use crate::formal::models::{
            labelled_over, parse, possible_config, possible_module, staged_variables, Carrying,
            Over,
        };
        let formal = Path::new(crate::PACKAGE_DIR).join("../docs/formal");
        let manifest = parse(
            &std::fs::read_to_string(formal.join("models.json")).expect("the models manifest"),
        )
        .expect("a models manifest");
        let model = manifest
            .models
            .iter()
            .find(|model| model.module == "EventJournal")
            .expect("the model EventJournal");
        let admitted =
            Admitted::pinned(&toolchain::pinned(), true).expect("the pinned TLC is installed");
        let resources = Resources {
            workers: NonZeroUsize::MIN,
            memory: Memory::of_total(4096),
        };
        let variables = staged_variables(&model.module, &formal, &[]);
        assert_eq!(
            variables,
            [
                "fence", "hold", "mem", "st", "log", "open", "nextpos", "clock", "pend", "cursor",
                "applied", "staged", "asked", "crashes"
            ],
            "the variables of the model, as its tuple names them"
        );
        let carried = format!("{}Possible", model.module);
        let mut judged = Vec::new();
        for run in model.runs.iter().filter(|run| run.possible.is_some()) {
            let predicate = run.possible.as_deref().unwrap_or_default();
            let text = possible_module(&model.module, &variables, predicate);
            let config =
                std::fs::read_to_string(formal.join(&run.config)).expect("the run's configuration");
            let read = labelled_over(
                None,
                &Carrying {
                    tools: admitted.tools(),
                    sources: &formal,
                    carried: (carried.as_str(), text.as_str()),
                    beside: &[],
                    config_text: &possible_config(&config),
                    resources,
                },
                &[("sce_holds".to_string(), Over::Possible)],
            )
            .expect("TLC runs")
            .unwrap_or_else(|why| panic!("{}: no graph is read: {why}", run.config));
            assert_eq!(
                read.held,
                [run.expect == "holds"],
                "{}: {predicate} is possible as the manifest says",
                run.config
            );
            if let Some(states) = run.recorded_states() {
                assert_eq!(
                    read.states, states,
                    "{}: the states its run found",
                    run.config
                );
            }
            judged.push((run.config.as_str(), run.recorded_states().is_some()));
        }
        assert_eq!(
            judged,
            [
                ("EventJournal_live.cfg", true),
                ("EventJournal_possible_without_release.cfg", false)
            ]
        );
    }
}
