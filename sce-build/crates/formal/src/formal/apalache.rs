// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of Apalache (docs/adr/0115, D3; docs/adr/0146, D4): a
//! module, the parameters of a configuration, a predicate to start from, an
//! invariant and a number of steps. Apalache checks symbolically every
//! execution of at most that many steps from every state the predicate allows,
//! with every parameter fixed (Konnov, Kukovec and Tran, OOPSLA 2019). Every
//! level that runs Apalache runs it here, and its answer is read here.
//!
//! Apalache reads no file of its own but the ones a run names: its JSON
//! configuration is an empty one written for the run (`--config-file`), so a
//! file in the home or the working directory changes no verdict, and its
//! outputs go to the run's directory.
//!
//! Apalache types the value a TLC configuration gives a constant by the value
//! alone, and an empty set or an empty sequence has no type of its elements
//! there, so it cannot be the value of a constant the module types. Such a
//! constant is given as the predicate over the constants Apalache starts from
//! (`--cinit`), written in a module that extends the one checked, where the
//! constant's own type types the value.
//!
//! A constant the configuration gives by a definition of the module
//! (`Kind <- DocKind`) is given in that predicate too, as `Kind = DocKind`:
//! Apalache writes a definition out wherever it is used, and a constant is
//! read by its name. A definition may read any constant, and the predicate
//! may read only what it assigns itself, so where a configuration gives a
//! definition the predicate assigns every constant whose value holds no model
//! value. A model value is named by no module, so a constant whose value holds
//! one is given by the configuration as TLC reads it, and a configuration
//! that gives one beside a definition is refused by name, as is a value that
//! holds one and that the configuration cannot type.
//!
//! It runs on the pinned Java runtime (docs/adr/0146, D3). The release's
//! launcher, `bin/apalache-mc`, runs the `java` its search path finds first and
//! reads no `JAVA_HOME`, so a run's search path is led by the pinned runtime's
//! `bin`, and `JAVA_HOME` names the same runtime for anything that looks there.
//!
//! Its virtual machine is sized by the judge, as TLC's is (`super::tlc`): its
//! heap is the heap of the memory the judge was given ([`Memory`]), handed to
//! the launcher as `JVM_ARGS=-Xmx<heap>m`. The launcher gives the heap 4096
//! megabytes of its own only where `JVM_ARGS` names none, and that heap,
//! whatever the judge was given, is what the symbolic runs of
//! `docs/formal/traces.json` ran out of on a run given 24 GB. The rest of the
//! total, which TLC keeps off its heap, is left to the solver: Z3 runs in
//! Apalache's process, outside the heap. A level whose solver holds the larger
//! part, as a symbolic run's does (`super::symbolic`), gives the run the same
//! total split so ([`Memory::solver_first`]). The launcher puts `JVM_ARGS` and
//! `JVM_GC_ARGS` on the virtual machine's command line, so neither is
//! inherited: a heap named in either from outside would replace the judge's.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;
use std::time::Instant;

use regex::Regex;

use super::iteration::Reader;
use super::signals;
use super::tlc::Memory;
use super::{ending, progress, stage_modules, FormalError, MemoryLimit, WorkDir};

/// Apalache's exit status for a run that found no violation.
pub const HOLDS: i32 = 0;
/// Apalache's exit status for a violation of any kind (it reports every one as
/// TLC reports a violated invariant). Any status but these two is a run that
/// did not judge: 75 a specification it could not evaluate, 120 a type error,
/// 150 a parse error, 255 any other.
pub const VIOLATED: i32 = 12;
/// Apalache's exit status for a module its type checker (Snowcat) refused:
/// every run of the module, whatever it checks, ends with it before it
/// judges anything.
pub const TYPE_ERROR: i32 = 120;
/// The status this runner gives a run a signal ended, which has none of
/// Apalache's: it judged nothing.
pub const ENDED_BY_SIGNAL: i32 = -1;

/// What one run of Apalache answered.
#[derive(Debug, Clone)]
pub struct Answer {
    /// Apalache's exit status, or [`ENDED_BY_SIGNAL`].
    pub status: i32,
    /// The signal that ended the run, where one did.
    pub signal: Option<i32>,
    /// What Apalache printed, its standard output then its standard error.
    pub output: String,
    /// The memory the run was given: the heap of its virtual machine, of a
    /// total whose rest was left to its solver.
    pub given: Memory,
}

impl Answer {
    /// How a run that judged nothing ended, as a failure names it: the status
    /// it ended with, or the signal that ended it and the memory it was
    /// given, so that a run the kernel ended for the memory it took is told
    /// from one that failed of itself, and by what it had.
    pub fn ending(&self) -> String {
        match self.signal {
            Some(signal) => format!(
                "it ended on {}, given a heap of {} megabytes of a total of {}, the rest \
                 left to its solver",
                signals::named(signal),
                self.given.heap_mb(),
                self.given.total_mb()
            ),
            None => format!("it ended with status {}", self.status),
        }
    }
}

/// What every run of a judge is given: `tool`, the pinned Apalache's
/// program, and `java_home`, the home of the pinned Java runtime it runs on.
#[derive(Debug, Clone, Copy)]
pub struct Tools<'a> {
    pub tool: &'a Path,
    pub java_home: &'a Path,
}

/// One run: the modules of `sources` (every `.tla` there), the semantics the
/// judge carries (`super::stage_modules`) and `extra` written beside them, `module` read with the CONSTANTS of `constants` (a TLC
/// configuration that holds nothing else), and `invariants` checked in every
/// state of every execution of at most `length` steps of `next` from a state
/// that satisfies `init`, by `tools`, with the `memory` the judge was given,
/// a transition of a step that cannot be taken kept or left out as
/// `disabled` says.
pub struct Run<'a> {
    pub tools: Tools<'a>,
    pub memory: Memory,
    pub sources: &'a Path,
    pub extra: &'a [(String, String)],
    pub module: &'a str,
    pub constants: &'a str,
    pub init: &'a str,
    pub next: &'a str,
    pub invariants: &'a [String],
    pub length: u32,
    pub disabled: Disabled,
}

/// What a run does with a transition of a step that cannot be taken from the
/// state the step is taken from (`--discard-disabled`).
///
/// Apalache checks the invariants of a step on the successor of each
/// transition apart, before it joins the transitions into the state the next
/// step starts from (its invariant mode `before`): every invariant is asked
/// of every transition it keeps, at every step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Disabled {
    /// Every transition of every step stays in the one formula, and the
    /// solver chooses among them where a state is asked about
    /// (`--discard-disabled=false`): no transition is asked alone whether it
    /// can be taken, and one that cannot is asked every invariant and joined
    /// into the next state as one that can. A check of one step from every
    /// value of a type (`super::inductive`, `super::houdini`), where every
    /// transition may be taken, keeps them so.
    Kept,
    /// Each transition of a step is asked first whether it can be taken, and
    /// one that cannot is left out (`--discard-disabled=true`): it is asked
    /// no invariant and is not joined into the next state. Where every state
    /// is given, as a witness gives it, each such query is the step relation
    /// at two known states, and a state is asked about in a formula that
    /// holds the transitions taken alone; kept, the transitions of every step
    /// are chosen together in the last query, whose cost grows with the
    /// number of them to the power of the steps. A search from the initial
    /// states of a run TLC searched (`super::symbolic`) reaches few states at
    /// each step, from which most transitions cannot be taken, and leaves
    /// them out so.
    Discarded,
}

/// The name of the configuration of a run, in its directory.
const CONFIG_FILE: &str = "run.cfg";

/// The name of the empty JSON configuration a run gives Apalache in place of
/// the ones of the home and of the working directory.
const SETTINGS_FILE: &str = "apalache.json";

/// The predicate over the constants a run starts from, where it has one.
const CONSTANTS_PREDICATE: &str = "ConstInit";

/// What the name of the module that states [`CONSTANTS_PREDICATE`] adds to
/// the name of the module it extends.
const CONSTANTS_MODULE_SUFFIX: &str = "_Constants";

/// An assignment of a configuration's CONSTANTS, its name and its value.
static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\w+)\s*=\s*(.+)$").expect("a valid expression"));

/// A constant a configuration's CONSTANTS give by a definition of the module,
/// its name and the definition's.
static DEFINED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\w+)\s*<-\s*(\w+)$").expect("a valid expression"));

/// `value` as a TLC configuration writes it, each of its strings written as
/// ` 0 `: what is written outside the strings, where a string is neither a
/// name nor a brace.
fn outside_strings(value: &str) -> String {
    let mut bare = String::with_capacity(value.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in value.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
                bare.push_str(" 0 ");
            }
        } else if c == '"' {
            in_string = true;
        } else {
            bare.push(c);
        }
    }
    bare
}

/// Whether `value`, as a TLC configuration writes it, holds an empty set or
/// an empty sequence outside its strings: a value Apalache cannot type from
/// the configuration, since nothing there types its elements.
fn leaves_type_open(value: &str) -> bool {
    let bare: String = outside_strings(value)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    bare.contains("{}") || bare.contains("<<>>")
}

/// Whether `value`, as a TLC configuration writes it, holds a model value: a
/// name outside its strings other than TRUE and FALSE, which the
/// configuration reads as a value of its own and no module can name.
fn holds_model_value(value: &str) -> bool {
    outside_strings(value)
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|word| {
            word.starts_with(|c: char| c.is_alphabetic() || c == '_')
                && word != "TRUE"
                && word != "FALSE"
        })
}

/// The text of group `at` of `found`, a group of [`ASSIGNMENT`] or of
/// [`DEFINED`], each of which takes part in every match.
fn group<'h>(found: &regex::Captures<'h>, at: usize) -> &'h str {
    found.get(at).map_or("", |matched| matched.as_str())
}

/// One line of a CONSTANTS section, as a run reads it.
enum Given<'a> {
    /// `name = value`, a value the configuration writes.
    Value(&'a str, &'a str),
    /// `name <- definition`, a definition of the module.
    Definition(&'a str, &'a str),
    /// Anything else, kept as it is written.
    Other,
}

/// The CONSTANTS section `constants` split in two: the section Apalache is
/// given with the configuration, and each constant it is given in the
/// predicate it starts from, as `name = value`. That predicate takes each
/// constant given by a definition, as `name = definition`; where there is
/// one, it takes every constant whose value holds no model value
/// (`holds_model_value`), since a definition may read any constant and the
/// predicate reads only what it assigns; and where there is none, it takes
/// each value Apalache cannot type from the configuration
/// (`leaves_type_open`). Refused, by the names of the constants: a value
/// that holds a model value beside a definition, which the predicate may
/// read and cannot assign, and a value that holds a model value and that the
/// configuration cannot type, which neither can give.
fn split_constants(constants: &str) -> Result<(String, Vec<String>), String> {
    let lines: Vec<(&str, bool, Given<'_>)> = constants
        .lines()
        .map(|line| {
            let code = line.split("\\*").next().unwrap_or("").trim();
            let (head, rest) = match code
                .strip_prefix("CONSTANTS")
                .or_else(|| code.strip_prefix("CONSTANT"))
            {
                Some(rest) => (true, rest.trim()),
                None => (false, code),
            };
            let given = if let Some(assigned) = ASSIGNMENT.captures(rest) {
                Given::Value(group(&assigned, 1), group(&assigned, 2).trim())
            } else if let Some(defined) = DEFINED.captures(rest) {
                Given::Definition(group(&defined, 1), group(&defined, 2))
            } else {
                Given::Other
            };
            (line, head, given)
        })
        .collect();
    let definitions: Vec<&str> = lines
        .iter()
        .filter_map(|(_, _, given)| match given {
            Given::Definition(name, _) => Some(*name),
            _ => None,
        })
        .collect();
    let mut kept = Vec::new();
    let mut moved = Vec::new();
    let mut read_unassigned = Vec::new();
    let mut untyped = Vec::new();
    for (line, head, given) in &lines {
        let assignment = match given {
            Given::Definition(name, definition) => Some(format!("{name} = {definition}")),
            Given::Value(name, value) => {
                let (model, open) = (holds_model_value(value), leaves_type_open(value));
                if model && open {
                    untyped.push(*name);
                }
                if model && !definitions.is_empty() {
                    read_unassigned.push(*name);
                }
                let moves = if definitions.is_empty() { open } else { !model };
                moves.then(|| format!("{name} = {value}"))
            }
            Given::Other => None,
        };
        match assignment {
            Some(assignment) => {
                if *head {
                    kept.push("CONSTANTS".to_string());
                }
                moved.push(assignment);
            }
            None => kept.push(line.to_string()),
        }
    }
    let mut problems = Vec::new();
    if !read_unassigned.is_empty() {
        problems.push(format!(
            "the configuration gives {} by a definition, which Apalache is given in the \
             predicate it starts from ({CONSTANTS_PREDICATE}) and which may read any \
             constant, and gives {} a value that holds a model value, which no module can \
             name and so the predicate cannot assign: give each a value of no model value",
            definitions.join(", "),
            read_unassigned.join(", ")
        ));
    }
    if !untyped.is_empty() {
        problems.push(format!(
            "the configuration gives {} a value that holds a model value, which no module \
             can name, and an empty set or sequence, which Apalache cannot type from the \
             configuration",
            untyped.join(", ")
        ));
    }
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    // A section left with its head alone gives nothing, and is no section.
    let gives = kept.iter().any(|line| {
        let code = line.split("\\*").next().unwrap_or("").trim();
        !code.is_empty() && code != "CONSTANTS" && code != "CONSTANT"
    });
    if !gives {
        return Ok((String::new(), moved));
    }
    let mut section = kept.join("\n");
    section.push('\n');
    Ok((section, moved))
}

/// The module that extends `module` with [`CONSTANTS_PREDICATE`], the
/// conjunction of `assignments`: its name and its text.
fn constants_module(module: &str, assignments: &[String]) -> (String, String) {
    let name = format!("{module}{CONSTANTS_MODULE_SUFFIX}");
    let conjuncts: Vec<String> = assignments
        .iter()
        .map(|assignment| format!("    /\\ {assignment}"))
        .collect();
    let text = format!(
        "---- MODULE {name} ----\n\
         \\* The constants of {module} a configuration cannot give Apalache a typed\n\
         \\* value, given as the predicate it starts from: written for one run and\n\
         \\* not kept.\n\
         EXTENDS {module}\n\
         \n\
         {CONSTANTS_PREDICATE} ==\n\
         {}\n\
         ====\n",
        conjuncts.join("\n")
    );
    (name, text)
}

/// The TLC configuration of a run: the predicate `init` it starts from, its
/// step `next` and the CONSTANTS section `constants` Apalache is given by
/// it. Apalache reads the behaviour from the configuration it is given and
/// refuses one that names none (a status of 255), so the configuration names
/// both, and nothing else names them.
fn config(init: &str, next: &str, constants: &str) -> String {
    format!("INIT {init}\nNEXT {next}\n{constants}")
}

/// The argument `--<name>=<value>` for a path.
fn setting(name: &str, value: &Path) -> OsString {
    let mut argument = OsString::from(format!("--{name}="));
    argument.push(value);
    argument
}

/// The search path of a run: the `bin` of the runtime at `java_home` first, so
/// that the launcher's `java` is the pinned one, then `inherited`, for the shell
/// and the tools the launcher runs (`bash`, `dirname`, `readlink`, `mktemp`).
fn search_path(java_home: &Path, inherited: Option<&OsStr>) -> Result<OsString, FormalError> {
    let first = java_home.join("bin");
    let rest = inherited.into_iter().flat_map(std::env::split_paths);
    std::env::join_paths(std::iter::once(first).chain(rest)).map_err(|e| {
        FormalError::ToolUnavailable {
            tool: "Java".to_string(),
            detail: format!(
                "the pinned runtime at {} cannot lead a search path: {e}",
                java_home.display()
            ),
        }
    })
}

/// The launcher of `tools`, given `memory`, in the directory `work` a run
/// was staged in, with the search path `search`, and no command of
/// Apalache's yet. `APALACHE_JAR` is taken out of what the run inherits: the
/// launcher runs the jar it names in place of the release's own. `JVM_ARGS`
/// is the heap of the run's [`Memory`], never what the run inherits, and
/// `JVM_GC_ARGS` is taken out, so the launcher's collector is the release's
/// own and no heap but the judge's reaches the virtual machine.
fn launcher(tools: Tools<'_>, memory: Memory, work: &Path, search: &OsStr) -> Command {
    let mut command = Command::new(tools.tool);
    command
        .current_dir(work)
        .env("TMPDIR", work)
        .env("JAVA_HOME", tools.java_home)
        .env("PATH", search)
        .env("JVM_ARGS", format!("-Xmx{}m", memory.heap_mb()))
        .env_remove("JVM_GC_ARGS")
        .env_remove("APALACHE_JAR");
    command
}

/// What a run checks once it is staged ([`written_beside`]).
pub(crate) struct Staged {
    /// The module Apalache is given: the run's own, or the one that extends it
    /// with the predicate over its constants.
    module: String,
    /// Whether it starts from that predicate ([`CONSTANTS_PREDICATE`]).
    starts_from_constants: bool,
}

/// What `run` checks, and the files the judge writes beside the modules of
/// its sources for it, `extra` first: what [`run`] stages, and what the runs a
/// lane keeps are keyed by (`super::kept_runs`).
pub(crate) fn written_beside(
    run: &Run<'_>,
) -> Result<(Staged, Vec<(String, String)>), FormalError> {
    let (constants, moved) =
        split_constants(run.constants).map_err(|problem| FormalError::Declaration {
            manifest: format!("the configuration of {}", run.module),
            problems: vec![problem],
        })?;
    let mut extra = run.extra.to_vec();
    let starts_from_constants = !moved.is_empty();
    let module = if starts_from_constants {
        let (name, text) = constants_module(run.module, &moved);
        extra.push((format!("{name}.tla"), text));
        name
    } else {
        run.module.to_string()
    };
    extra.push((
        CONFIG_FILE.to_string(),
        config(run.init, run.next, &constants),
    ));
    extra.push((SETTINGS_FILE.to_string(), "{}\n".to_string()));
    Ok((
        Staged {
            module,
            starts_from_constants,
        },
        extra,
    ))
}

/// The command of `run`, checking what `staged` says, in the directory
/// `work` it was staged in, with the search path `search`, by the
/// [`launcher`] of its tools.
pub(crate) fn command(run: &Run<'_>, staged: &Staged, work: &Path, search: &OsStr) -> Command {
    let mut command = launcher(run.tools, run.memory, work, search);
    command
        .arg("check")
        .arg(setting("config-file", &work.join(SETTINGS_FILE)))
        .arg(setting("config", &work.join(CONFIG_FILE)));
    if staged.starts_from_constants {
        command.arg(format!("--cinit={CONSTANTS_PREDICATE}"));
    }
    command
        .arg(format!("--inv={}", run.invariants.join(",")))
        .arg(format!("--length={}", run.length))
        .arg(format!(
            "--discard-disabled={}",
            run.disabled == Disabled::Discarded
        ))
        .arg("--no-deadlock")
        .arg(setting("out-dir", &work.join("out")))
        .arg(format!("{}.tla", staged.module));
    command
}

/// Whether what a run printed says the Java runtime could not load Apalache:
/// a class built for a later release than the runtime's. Such a run judged
/// nothing, and is the runtime's failure, not the model's.
fn runtime_refused(output: &str) -> bool {
    output.contains("UnsupportedClassVersionError")
}

/// Whether a run ended for want of what it was given rather than with an
/// answer of its own: a signal ended it, as the kernel ends a process that
/// takes more memory than it may. It judged nothing, and a run given more may
/// judge. A run whose heap ran out is no answer at all ([`run`]).
pub fn exhausted(answer: &Answer) -> bool {
    answer.status == ENDED_BY_SIGNAL
}

/// Whether what a run printed says its virtual machine ran out of heap:
/// Apalache's own report of it, which it prints in place of the virtual
/// machine's error before it ends with the status of any error (255), or that
/// error where Apalache did not catch it.
fn ran_out_of_memory(output: &str) -> bool {
    output.contains("Ran out of heap memory") || output.contains("java.lang.OutOfMemoryError")
}

/// Run Apalache as `run` says, in a directory of its own. A run whose heap
/// ran out ended before its search did, so it is no answer, whatever its
/// status: it is refused as [`FormalError::OutOfMemory`], as TLC's is.
///
/// Deadlock is not checked (`--no-deadlock`): a state
/// with no step is no counterexample to an invariant, and a state the start
/// predicate allows that no execution reaches may have none.
pub fn run(run: &Run<'_>) -> Result<Answer, FormalError> {
    let (staged, beside) = written_beside(run)?;
    let work = WorkDir::new("apalache")?;
    stage_modules(run.sources, work.path(), &beside, Reader::Checker)?;
    let search = search_path(run.tools.java_home, std::env::var_os("PATH").as_deref())?;
    let number = progress::apalache_started(&staged.module, run.invariants, run.length);
    let started = Instant::now();
    let answer = answered(
        run.tools,
        run.memory,
        &mut command(run, &staged, work.path(), &search),
    )?;
    progress::apalache_ended(number, answer.status, started.elapsed());
    Ok(answer)
}

/// What `command`, a command of the launcher of `tools` given `memory`,
/// answered. A run whose heap ran out ended before its work did, so it is no
/// answer, whatever its status: it is refused as [`FormalError::OutOfMemory`],
/// as TLC's is; and one the Java runtime could not load Apalache in judged
/// nothing, and is refused as the runtime's failure.
fn answered(
    tools: Tools<'_>,
    memory: Memory,
    command: &mut Command,
) -> Result<Answer, FormalError> {
    let ran =
        ending::output(command, &|_line: &str| {}).map_err(|e| FormalError::ToolUnavailable {
            tool: "Apalache".to_string(),
            detail: format!("cannot run {}: {e}", tools.tool.display()),
        })?;
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    if runtime_refused(&output) {
        return Err(FormalError::ToolUnavailable {
            tool: "Java".to_string(),
            detail: format!(
                "the runtime at {} cannot load {}: UnsupportedClassVersionError, \
                 so the run judged nothing",
                tools.java_home.display(),
                tools.tool.display()
            ),
        });
    }
    if ran_out_of_memory(&output) {
        return Err(FormalError::OutOfMemory {
            tool: "Apalache".to_string(),
            limit: MemoryLimit::Heap {
                heap_mb: memory.heap_mb(),
            },
        });
    }
    Ok(Answer {
        status: ran.status.code().unwrap_or(ENDED_BY_SIGNAL),
        signal: signals::of(ran.status),
        output,
        given: memory,
    })
}

/// The command that types `module` with Apalache's type checker alone
/// (`typecheck`), by the [`launcher`] of `tools` given `memory`, in the
/// directory `work` it was staged in, with the search path `search`: no
/// configuration, no invariant and no length, since no behaviour is searched.
fn typecheck_command(
    tools: Tools<'_>,
    memory: Memory,
    module: &str,
    work: &Path,
    search: &OsStr,
) -> Command {
    let mut command = launcher(tools, memory, work, search);
    command
        .arg("typecheck")
        .arg(setting("config-file", &work.join(SETTINGS_FILE)))
        .arg(setting("out-dir", &work.join("out")))
        .arg(format!("{module}.tla"));
    command
}

/// Type `module` with Apalache's type checker (Snowcat) alone, as every run of
/// Apalache types it before it judges anything (its first pass after the
/// parser), and search nothing: the modules of `sources` (every `.tla`
/// there), the semantics the judge carries and `extra`, staged in a
/// directory of its own as [`run`] stages them, read by `tools` with
/// `memory`. A module the type checker refuses is one every run of it ends
/// with [`TYPE_ERROR`] for, whatever the run checks, and typing it takes
/// seconds where a symbolic run takes minutes to hours, so the judgement of
/// the modules before landing types the modules the runs of Apalache check
/// (`super::models::Units::Parse`). The answer is judged by
/// [`typecheck_judged`].
pub fn typecheck(
    tools: Tools<'_>,
    memory: Memory,
    sources: &Path,
    extra: &[(String, String)],
    module: &str,
) -> Result<Answer, FormalError> {
    let work = WorkDir::new("snowcat")?;
    let mut staged = extra.to_vec();
    staged.push((SETTINGS_FILE.to_string(), "{}\n".to_string()));
    stage_modules(sources, work.path(), &staged, Reader::Checker)?;
    let search = search_path(tools.java_home, std::env::var_os("PATH").as_deref())?;
    answered(
        tools,
        memory,
        &mut typecheck_command(tools, memory, module, work.path(), &search),
    )
}

/// The lines of what Apalache printed that say where its type checker
/// refused a module and why: each opens with the place it names in a
/// module, `[Values.tla:54:35-54:69]: ...`.
static TYPE_ERROR_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[[A-Za-z_][A-Za-z0-9_]*\.tla:[0-9][^\]]*\]:").expect("a valid expression")
});

/// Why an answer of [`typecheck`] is no module typed, or None where the type
/// checker typed it (a status of 0): the lines that say where and why it
/// refused it, each without the time Apalache prints after it, or, where it
/// printed none, how it ended.
pub fn typecheck_judged(answer: &Answer) -> Option<String> {
    if answer.status == HOLDS {
        return None;
    }
    let said: Vec<String> = answer
        .output
        .lines()
        .filter_map(|line| {
            let found = TYPE_ERROR_LINE.find(line)?;
            let said = line[found.start()..].trim_end();
            // The level and the time of the log Apalache ends each line with.
            let said = said
                .rsplit_once(" E@")
                .map_or(said, |(before, _)| before.trim_end());
            Some(said.to_string())
        })
        .collect();
    if said.is_empty() {
        return Some(format!(
            "Apalache did not type it: {}, and named no place in a module",
            answer.ending()
        ));
    }
    Some(format!(
        "Apalache's type checker refused it, {}: {}",
        answer.ending(),
        said.join("; ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run staged to check `module`, from the predicate over its constants
    /// where `starts_from_constants`.
    fn checking(module: &str, starts_from_constants: bool) -> Staged {
        Staged {
            module: module.to_string(),
            starts_from_constants,
        }
    }

    /// Turns red if a run a signal ended is read as an answer of its own, or a
    /// run that judged is read as one a signal ended.
    #[test]
    fn a_run_that_ran_out_of_what_it_was_given_is_exhausted() {
        let answer = |status: i32, output: &str| Answer {
            status,
            signal: None,
            output: output.to_string(),
            given: Memory::of_total(4096),
        };
        assert!(exhausted(&answer(ENDED_BY_SIGNAL, "")));
        assert!(!exhausted(&answer(VIOLATED, "State 2: ...")));
        assert!(!exhausted(&answer(HOLDS, "The outcome is: NoError")));
        assert!(!exhausted(&answer(120, "Typing input error")));
    }

    /// Turns red if a run a signal ended is not told by the signal and by the
    /// heap and the total it was given, or a run that exited is told by
    /// anything but its status.
    #[test]
    fn a_run_that_judged_nothing_tells_how_it_ended() {
        let killed = Answer {
            status: ENDED_BY_SIGNAL,
            signal: Some(signals::SIGKILL),
            output: String::new(),
            given: Memory::of_total(16384).solver_first(),
        };
        let told = killed.ending();
        assert!(
            told.starts_with("it ended on signal 9 (SIGKILL: "),
            "{told}"
        );
        // The overhead of 16384 is 1638, and a third of the 14746 it leaves
        // is the heap.
        assert!(
            told.ends_with(
                "given a heap of 4915 megabytes of a total of 16384, the rest left to its solver"
            ),
            "{told}"
        );
        let exited = Answer {
            status: 255,
            signal: None,
            output: "EXITCODE: ERROR (255)".to_string(),
            given: Memory::of_total(16384),
        };
        assert_eq!(exited.ending(), "it ended with status 255");
    }

    /// Apalache 0.63 catches its virtual machine's `OutOfMemoryError`, prints
    /// its own report and ends with status 255, the status of any error.
    /// Turns red if that report, or the error where it is not caught, is read
    /// as anything but a heap that ran out, or a run that judged, or one that
    /// failed otherwise, is read as one.
    #[test]
    fn a_heap_that_ran_out_is_told_from_an_answer() {
        assert!(ran_out_of_memory(
            "Ran out of heap memory (max JVM memory: 3774873600)               E@11:46:28.585\n\
             Ran out of heap memory: Java heap space                           E@11:46:28.586\n\
             EXITCODE: ERROR (255)"
        ));
        assert!(ran_out_of_memory(
            "Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space"
        ));
        assert!(!ran_out_of_memory(
            "State 7: state invariant 0 violated.\nEXITCODE: ERROR (12)"
        ));
        assert!(!ran_out_of_memory(
            "Typing input error\nEXITCODE: ERROR (120)"
        ));
    }

    #[test]
    fn a_runs_configuration_names_its_start_and_step_before_its_parameters() {
        let run = Run {
            tools: Tools {
                tool: Path::new("apalache-mc"),
                java_home: Path::new("/opt/jre"),
            },
            memory: Memory::of_total(4096),
            sources: Path::new("."),
            extra: &[],
            module: "M",
            constants: "CONSTANTS\n    N = 2\n",
            init: "Start",
            next: "Step",
            invariants: &[],
            length: 1,
            disabled: Disabled::Kept,
        };
        let (constants, moved) = split_constants(run.constants).expect("no model value");
        assert!(moved.is_empty());
        assert_eq!(
            config(run.init, run.next, &constants),
            "INIT Start\nNEXT Step\nCONSTANTS\n    N = 2\n"
        );
    }

    /// Where no constant is given by a definition, a value with an empty set
    /// or an empty sequence is given as the predicate Apalache starts from,
    /// and every other value by the configuration, a model value among them.
    /// Turns red if `Outside = {}` stays in the configuration, where Apalache
    /// types it `Set(a)` and refuses it, if a value is moved for braces in a
    /// string or for a set of strings, or if a section whose every assignment
    /// moved keeps its head alone.
    #[test]
    fn a_value_the_configuration_cannot_type_is_given_as_the_starting_predicate() {
        let (constants, moved) = split_constants(
            "CONSTANTS\nRoot = \"{}\"\nOutside = {}\nMaxOutside = 0\nNone = << >>\n\
             Hosts = {h1, h2}\nNested = {{}, {1}} \\* sets\n",
        )
        .expect("no definition is given");
        assert_eq!(
            constants,
            "CONSTANTS\nRoot = \"{}\"\nMaxOutside = 0\nHosts = {h1, h2}\n"
        );
        assert_eq!(
            moved,
            ["Outside = {}", "None = << >>", "Nested = {{}, {1}}"]
        );
        let (constants, moved) =
            split_constants("CONSTANT Outside = {}\n").expect("typed by cinit");
        assert_eq!(constants, "");
        assert_eq!(moved, ["Outside = {}"]);
        assert_eq!(split_constants(""), Ok((String::new(), Vec::new())));
        assert!(!leaves_type_open("\"<<>>\\\"{}\""));
        assert!(!leaves_type_open("{\"x\"}"));
        assert!(leaves_type_open("<<1, <<>>>>"));
    }

    /// Where a configuration gives a constant by a definition, the predicate
    /// Apalache starts from takes it as an equation, and with it every
    /// constant whose value holds no model value, typed by the configuration
    /// or not. Turns red if a definition stays in the configuration, where
    /// Apalache writes it out at every use, if a constant a definition may
    /// read (`Root`) stays there, or if a value Apalache can type moves where
    /// no definition is given.
    #[test]
    fn a_definition_takes_every_constant_it_may_read_into_the_starting_predicate() {
        let (constants, moved) = split_constants(
            "CONSTANTS\n    Root = \"scxml\"\n    Kind <- DocKind\n    Outside = {}\n    \
             MaxOutside = 0\n    ExitOrder = TRUE \\* a part\n",
        )
        .expect("nothing the predicate reads holds a model value");
        assert_eq!(constants, "");
        assert_eq!(
            moved,
            [
                "Root = \"scxml\"",
                "Kind = DocKind",
                "Outside = {}",
                "MaxOutside = 0",
                "ExitOrder = TRUE"
            ]
        );
        let (constants, moved) =
            split_constants("CONSTANTS\n    Root = r\n    Capacity = 3\n").expect("no definition");
        assert_eq!(constants, "CONSTANTS\n    Root = r\n    Capacity = 3\n");
        assert!(moved.is_empty(), "{moved:?}");
    }

    /// Turns red if a configuration that gives a definition beside a model
    /// value, which the predicate may read and cannot assign, or a model value
    /// Apalache cannot type, is run rather than refused by the names of its
    /// constants, or if a string or a boolean is read as a model value.
    #[test]
    fn a_model_value_the_predicate_cannot_assign_is_refused_by_name() {
        let refused =
            split_constants("CONSTANTS\nKind <- DocKind\nRoot = r\nHosts = {h1}\nN = 2\n")
                .expect_err("Root and Hosts hold model values");
        assert!(refused.contains("gives Kind by a definition"), "{refused}");
        assert!(
            refused.contains("gives Root, Hosts a value that holds a model value"),
            "{refused}"
        );
        let refused =
            split_constants("CONSTANTS\nPairs = <<{}, h1>>\n").expect_err("an untyped model value");
        assert!(
            refused.contains("gives Pairs a value that holds a model value"),
            "{refused}"
        );
        assert!(holds_model_value("{p1, p3}"));
        assert!(holds_model_value("_x"));
        assert!(!holds_model_value("\"r\""));
        assert!(!holds_model_value("<<TRUE, FALSE, -1, 20>>"));
        assert!(!holds_model_value("\"a \\\" b\""));
    }

    /// Turns red if a run whose configuration is refused reaches Apalache, or
    /// is refused otherwise than as a declaration of the configuration of the
    /// module it checks.
    #[test]
    fn a_run_whose_predicate_would_read_a_model_value_is_refused_before_it_runs() {
        let refused = run(&Run {
            tools: Tools {
                tool: Path::new("/nonexistent/apalache-mc"),
                java_home: Path::new("/nonexistent/jre"),
            },
            memory: Memory::of_total(4096),
            sources: Path::new("/nonexistent"),
            extra: &[],
            module: "M",
            constants: "CONSTANTS\n    Kind <- DocKind\n    Root = r\n",
            init: "Init",
            next: "Next",
            invariants: &[],
            length: 1,
            disabled: Disabled::Kept,
        });
        match refused {
            Err(FormalError::Declaration { manifest, problems }) => {
                assert_eq!(manifest, "the configuration of M");
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(problems[0].contains("gives Root a value"), "{problems:?}");
            }
            other => panic!("expected the configuration refused, got {other:?}"),
        }
    }

    /// Turns red if the predicate is not the conjunction of what moved, or its
    /// module does not extend the one checked.
    #[test]
    fn the_starting_predicate_extends_the_module_checked() {
        let (name, text) = constants_module(
            "M_Outside",
            &["Outside = {}".to_string(), "N = <<>>".to_string()],
        );
        assert_eq!(name, "M_Outside_Constants");
        assert!(
            text.starts_with("---- MODULE M_Outside_Constants ----\n"),
            "{text}"
        );
        assert!(text.contains("\nEXTENDS M_Outside\n"), "{text}");
        assert!(
            text.contains("\nConstInit ==\n    /\\ Outside = {}\n    /\\ N = <<>>\n====\n"),
            "{text}"
        );
    }

    /// Turns red if the launcher's `java` is not the pinned runtime's, its
    /// `JAVA_HOME` names another, a jar or a collector named from outside
    /// reaches it, or its heap (`JVM_ARGS`) is not the heap of the memory the
    /// judge gave the run, alone: a `JVM_ARGS` the run inherited and kept, or
    /// none, which leaves the launcher its own 4096 megabytes; or if a run
    /// that keeps a transition that cannot be taken is told to discard it,
    /// or one that discards it to keep it.
    #[test]
    fn the_launcher_finds_the_pinned_runtime_first_and_is_told_its_home() {
        let run = Run {
            tools: Tools {
                tool: Path::new("/opt/apalache/bin/apalache"),
                java_home: Path::new("/opt/jre"),
            },
            memory: Memory::of_total(4096),
            sources: Path::new("."),
            extra: &[],
            module: "M",
            constants: "",
            init: "Init",
            next: "Next",
            invariants: &["Safe".to_string()],
            length: 1,
            disabled: Disabled::Kept,
        };
        let inherited = std::env::join_paths(["/usr/bin", "/bin"]).expect("a search path");
        let search =
            search_path(run.tools.java_home, Some(inherited.as_os_str())).expect("a search path");
        let built = command(&run, &checking("M", false), Path::new("/work"), &search);
        let env = |name: &str| {
            built
                .get_envs()
                .find(|(key, _)| *key == OsStr::new(name))
                .map(|(_, value)| value.map(OsStr::to_os_string))
        };
        assert_eq!(env("JAVA_HOME"), Some(Some(OsString::from("/opt/jre"))));
        let path = env("PATH")
            .flatten()
            .expect("the run is given a search path");
        let found: Vec<_> = std::env::split_paths(&path).collect();
        assert_eq!(
            found,
            ["/opt/jre/bin", "/usr/bin", "/bin"].map(std::path::PathBuf::from),
            "the pinned runtime's bin leads, and the rest is what the judge was given"
        );
        assert_eq!(
            env("APALACHE_JAR"),
            Some(None),
            "a jar named from outside is not run in place of the release's"
        );
        // A variable the command sets replaces the one the run inherits, so the
        // heap is the judge's whatever the judge's own environment holds.
        assert_eq!(
            env("JVM_ARGS"),
            Some(Some(OsString::from("-Xmx2458m"))),
            "the heap of 4096 megabytes split, and nothing inherited beside it"
        );
        assert_eq!(
            env("JVM_GC_ARGS"),
            Some(None),
            "arguments named from outside do not reach the virtual machine"
        );
        let larger = Run {
            memory: Memory::of_total(24576),
            ..run
        };
        let sized = command(&larger, &checking("M", false), Path::new("/work"), &search);
        assert_eq!(
            sized
                .get_envs()
                .find(|(key, _)| *key == OsStr::new("JVM_ARGS"))
                .and_then(|(_, value)| value),
            Some(OsStr::new("-Xmx14746m")),
            "the heap follows the memory the run is given"
        );
        assert_eq!(
            Path::new(built.get_program()),
            Path::new("/opt/apalache/bin/apalache")
        );
        let args = |built: &Command| -> Vec<String> {
            built
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let plain = args(&built);
        assert!(
            !plain.iter().any(|arg| arg.starts_with("--cinit")),
            "{plain:?}"
        );
        assert_eq!(plain.last().map(String::as_str), Some("M.tla"));
        assert!(
            plain.iter().any(|arg| arg == "--discard-disabled=false"),
            "{plain:?}"
        );
        let discarding = Run {
            disabled: Disabled::Discarded,
            ..larger
        };
        let pruned = args(&command(
            &discarding,
            &checking("M", false),
            Path::new("/work"),
            &search,
        ));
        assert!(
            pruned.iter().any(|arg| arg == "--discard-disabled=true"),
            "{pruned:?}"
        );
        let started = args(&command(
            &run,
            &checking("M_Constants", true),
            Path::new("/work"),
            &search,
        ));
        assert!(
            started.iter().any(|arg| arg == "--cinit=ConstInit"),
            "{started:?}"
        );
        assert_eq!(started.last().map(String::as_str), Some("M_Constants.tla"));
    }

    /// Turns red if a module is typed with anything of a run's search beside
    /// the type checker (a configuration, an invariant, a length), with
    /// another launcher than a run's (its runtime, its heap), or not as
    /// `typecheck` of the module named.
    #[test]
    fn a_module_is_typed_alone_by_the_launcher_a_run_is_made_by() {
        let tools = Tools {
            tool: Path::new("/opt/apalache/bin/apalache"),
            java_home: Path::new("/opt/jre"),
        };
        let memory = Memory::of_total(4096);
        let inherited = std::env::join_paths(["/usr/bin", "/bin"]).expect("a search path");
        let search =
            search_path(tools.java_home, Some(inherited.as_os_str())).expect("a search path");
        let typed = typecheck_command(tools, memory, "M", Path::new("/work"), &search);
        let args: Vec<String> = typed
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "typecheck",
                "--config-file=/work/apalache.json",
                "--out-dir=/work/out",
                "M.tla"
            ]
        );
        let env = |built: &Command, name: &str| {
            built
                .get_envs()
                .find(|(key, _)| *key == OsStr::new(name))
                .map(|(_, value)| value.map(OsStr::to_os_string))
        };
        let run = Run {
            tools,
            memory,
            sources: Path::new("."),
            extra: &[],
            module: "M",
            constants: "",
            init: "Init",
            next: "Next",
            invariants: &["Safe".to_string()],
            length: 1,
            disabled: Disabled::Kept,
        };
        let checked = command(&run, &checking("M", false), Path::new("/work"), &search);
        for name in [
            "JAVA_HOME",
            "PATH",
            "JVM_ARGS",
            "JVM_GC_ARGS",
            "APALACHE_JAR",
            "TMPDIR",
        ] {
            assert_eq!(env(&typed, name), env(&checked, name), "{name}");
        }
        assert_eq!(
            env(&typed, "JVM_ARGS"),
            Some(Some(OsString::from("-Xmx2458m")))
        );
        assert_eq!(typed.get_program(), checked.get_program());
        assert_eq!(typed.get_current_dir(), Some(Path::new("/work")));
    }

    /// The answer of an Apalache whose type checker refused a step of a fold
    /// it could not type, as it printed it (`Values.tla`'s strict folds as
    /// they were written with a `LAMBDA`, Apalache 0.63.0), and of one that
    /// typed the module.
    fn typecheck_answer(status: i32) -> Answer {
        let output = if status == HOLDS {
            "PASS #1: TypeCheckerSnowcat                                       I@20:24:26.414\n\
             Type checker [OK]                                                 I@20:24:29.012\n\
             EXITCODE: OK\n"
        } else {
            "PASS #1: TypeCheckerSnowcat                                       I@20:24:26.414\n\
             [Values.tla:54:37-54:71]: Cannot apply strictHeld to the argument \"value\" in \
             strictHeld[\"value\"]. E@20:24:28.526\n\
             [Values.tla:54:39-54:43]: Annotation required. Found 2 matching operator \
             signatures ((Str, a3097) => (Str -> a3097)) or ((Str, a3097) => { value: a3097, \
             a3098 }) for arguments Str and a3085 E@20:24:28.713\n\
             [Values.tla:53:14-54:72]: Error when computing the type of LAMBDA E@20:24:28.908\n\
             Type checker [FAILED]                                             I@20:24:29.012\n\
             EXITCODE: ERROR (120)\n"
        };
        Answer {
            status,
            signal: None,
            output: output.to_string(),
            given: Memory::of_total(1024),
        }
    }

    /// Turns red if a module the type checker typed is read as refused, if
    /// one it refused is read as typed, or if the refusal is told without the
    /// place and the reason Apalache named, or with the time it printed after
    /// each.
    #[test]
    fn a_module_the_type_checker_refused_is_told_by_where_and_why() {
        assert_eq!(typecheck_judged(&typecheck_answer(HOLDS)), None);
        let why = typecheck_judged(&typecheck_answer(TYPE_ERROR)).expect("refused");
        assert!(
            why.starts_with("Apalache's type checker refused it, it ended with status 120: "),
            "{why}"
        );
        assert!(
            why.contains("[Values.tla:54:39-54:43]: Annotation required."),
            "{why}"
        );
        assert!(
            why.contains("Error when computing the type of LAMBDA"),
            "{why}"
        );
        assert!(!why.contains("E@"), "{why}");
        assert!(!why.contains("PASS #1"), "{why}");
        let unnamed = Answer {
            status: 255,
            signal: None,
            output: "EXITCODE: ERROR (255)\n".to_string(),
            given: Memory::of_total(1024),
        };
        let why = typecheck_judged(&unnamed).expect("not typed");
        assert!(why.contains("it ended with status 255"), "{why}");
    }

    #[test]
    fn a_runtime_too_old_for_the_jar_is_told_from_a_verdict() {
        assert!(runtime_refused(
            "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: \
             at/forsyte/apalache/tla/Tool has been compiled by a more recent version"
        ));
        assert!(!runtime_refused(
            "State 1: Check the trace in: out/violation.tla\nEXITCODE: ERROR (12)"
        ));
    }
}
