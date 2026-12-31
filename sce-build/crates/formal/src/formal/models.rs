// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of a models manifest (docs/adr/0115, D5 and D9; docs/adr/0146, D1):
//! every TLA+ model beside the manifest checked by TLC as the manifest declares.
//!
//! A run holds, finds the violation it names, or finds the action it names
//! incomplete, and each is a verdict:
//!
//! - A run that HOLDS explores every reachable state of its configuration and
//!   must explore exactly the number of distinct states the manifest records. A
//!   model whose behaviour shrank (a guard that became false, a variable that no
//!   longer moves) still reports "no error", so the count is what says the model
//!   is the one that was judged. A run a symbolic run names records the depth of
//!   its search too, searched by one worker, which bounds the executions
//!   Apalache checks ([`symbolic`], [`run_resources`]).
//! - A run that VIOLATES takes one part of the protocol out, and TLC must find a
//!   violation of the invariant it names, and of no other. A model that cannot
//!   fail shows nothing, and one that fails for another reason shows something
//!   else than it says.
//! - A run that is INCOMPLETE checks its module changed by the mutant it names,
//!   and TLC must refuse to explore it, naming the variable an action leaves
//!   with no value (docs/adr/0170, the amendment that states the frame, item
//!   6): a contract module's `UNCHANGED` of a field its frame does not list,
//!   taken out, shows that the module holds every such field.
//! - A module with a PROMISE refines another the manifest declares (ADR 0115,
//!   D1 and D2; docs/adr/0211, D14): an ABSTRACT module, which has no run and
//!   is read whole by a person, or a model with runs of its own, which may
//!   refine a third. Its holding configurations check the refinement, of the
//!   refined model with no part of it taken out, and each run that takes a
//!   part out says whether the promise is broken without it: where it is, TLC
//!   must find a violation of it too, and where it is not, the run says why the
//!   part is there.
//! - A module states its PROGRESS, the temporal properties that hold under its
//!   fairness, or says why it has none, and each has a run that fails without
//!   what it stands on. What must stay POSSIBLE is a state predicate p with
//!   `AG EF p`: from every reachable state a state where p holds can be reached
//!   (ADR 0115, D9). TLA+ cannot say it, so the judge decides it over the whole
//!   graph TLC writes.
//! - A module may state INDUCTIVE invariants, each proving properties its
//!   holding runs check for every length of execution at a configuration's
//!   parameters, and each with a run that shows it can fail ([`inductive`],
//!   ADR 0115, D3). Apalache judges them; a model that extends the standard
//!   module `Apalache` is read by TLC with the pinned Apalache's.
//! - A module may state THEOREMS, each an invariant proved by TLAPS for every
//!   size on a skeleton the judge generates ([`theorems`], ADR 0179). This
//!   judge holds their declaration to the modules beside the manifest; the
//!   judge of theorems (`sce-codegen formal theorems`) runs tlapm.
//! - A module may name CANDIDATE invariants, of which Houdini finds the largest
//!   inductive subset at a configuration's parameters, which the manifest
//!   records and the judge holds the record to; each entry names a run with a
//!   candidate taken out that takes another with it ([`houdini`],
//!   docs/adr/0156, D9). Apalache decides each obligation.
//!
//! The manifest is complete in both directions: every configuration and module
//! beside it is declared, every PART of a model (a constant whose value switches
//! a piece of the protocol) has a run that takes it out, and everything a
//! holding run checks has a run that shows it can fail.
//!
//! In shards (ADR 0120, D3), `--shard k/N` checks the k-th of N parts of the runs,
//! spread by their recorded weight ([`shard_runs`]); every part checks the
//! manifest whole, and the parts are every run once. A judgement may take one
//! kind of unit alone ([`Units`]): the runs and the inductive runs, or the
//! symbolic runs, whose cost is the solver's at their bound and follows no count
//! the manifest records, so a lane judges them apart (docs/adr/0156, D17).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::BufRead;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::apalache;
use super::document_model::SEMANTICS_MODULES;
use super::houdini;
use super::imports::{self, Imported};
use super::inductive::{self, Inductive};
use super::iteration::Reader;
use super::kept_runs::{self, KeptRuns};
use super::run_store::{self, RunStore};
use super::shards;
use super::symbolic;
use super::theorems::{self, Theorem};
use super::tla_lex;
use super::tlaps::Jobs;
use super::tlc;
use super::toolchain;
use super::units::{self, Place, Sources, Unit, UnitReads};
use super::{stage_modules, FormalError, WorkDir};

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-models.v1.schema.json` repeats.
pub const MODELS_SCHEMA_STATUS: &str = "pre-release";

const MODULE_KEYS: &[&str] = &[
    "module",
    "decision",
    "parts",
    "runs",
    "promise",
    "refines",
    "abstract",
    "progress",
    "no_progress",
    "possible",
    "inductive",
    "theorems",
    "symbolic",
    "houdini",
];
const RUN_KEYS: &[&str] = &[
    "config",
    "expect",
    "invariant",
    "property",
    "possible",
    "without",
    "against",
    "states",
    "depth",
    "promise",
    "why",
    "outside",
    "mutant",
    "unassigned",
    // The obligations a holding run discharges, read by `super::discharges`.
    "discharges",
];
/// The keys of the mutant of an incomplete run, each a text.
const MODULE_MUTANT_KEYS: &[&str] = &["breaks", "from", "to"];
/// A variable's name, as an incomplete run names the one left unassigned.
static VARIABLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*$").expect("a valid expression"));

/// A models manifest, as `schemas/sce-formal-models.v1.schema.json` describes it. A key
/// the judge does not know is kept in `other` and refused by [`declared`], with
/// every other problem, rather than failing the read.
#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    /// The version of the format; this judge reads 1.
    #[serde(default)]
    pub v: Option<Value>,
    #[serde(default)]
    pub models: Vec<Model>,
    /// The modules this manifest takes from others, each judged by the
    /// manifest it is taken from (docs/adr/0220; [`imports`]).
    #[serde(default)]
    pub imports: Vec<imports::Import>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One module and its runs.
#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub module: String,
    #[serde(default)]
    pub decision: Option<String>,
    #[serde(default)]
    pub parts: BTreeMap<String, String>,
    #[serde(default)]
    pub runs: Vec<RunDecl>,
    #[serde(default)]
    pub promise: Option<String>,
    #[serde(default)]
    pub refines: Option<String>,
    #[serde(default, rename = "abstract")]
    pub is_abstract: bool,
    #[serde(default)]
    pub progress: Vec<String>,
    #[serde(default)]
    pub no_progress: Option<String>,
    #[serde(default)]
    pub possible: Vec<String>,
    /// The inductive invariants of the model, each judged by Apalache for every
    /// length of execution (docs/adr/0115, D3; [`inductive`]).
    #[serde(default)]
    pub inductive: Vec<Inductive>,
    /// The theorems of the model, each proved by TLAPS for every size on the
    /// skeleton the judge generates (docs/adr/0179, D3; [`theorems`]).
    #[serde(default)]
    pub theorems: Vec<Theorem>,
    /// The holding runs whose invariants Apalache checks too, each by its
    /// configuration, over as many steps as the depth of the run's search,
    /// less one, of the model's module or of the module and the configuration
    /// named in its place (docs/adr/0156, D17; [`symbolic`]).
    #[serde(default)]
    pub symbolic: Vec<symbolic::Symbolic>,
    /// The candidate invariants of the model, of which Houdini finds the
    /// largest inductive subset, recorded here, which holds for every length
    /// at the size its configuration names (docs/adr/0156, D9; [`houdini`]).
    #[serde(default)]
    pub houdini: Vec<houdini::Houdini>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// One configuration and what TLC must answer of it.
#[derive(Debug, Clone, Deserialize)]
pub struct RunDecl {
    pub config: String,
    pub expect: String,
    #[serde(default)]
    pub invariant: Option<String>,
    #[serde(default)]
    pub property: Option<String>,
    #[serde(default)]
    pub possible: Option<String>,
    #[serde(default)]
    pub without: Option<String>,
    #[serde(default)]
    pub against: Option<String>,
    #[serde(default)]
    pub states: Option<Value>,
    /// The depth of the complete search of a holding run a symbolic run names,
    /// as TLC reports it of a search by one worker: an initial state is at
    /// depth 1, so every reachable state is reached in at most this many steps
    /// less one. No other run records one.
    #[serde(default)]
    pub depth: Option<Value>,
    #[serde(default)]
    pub promise: Option<String>,
    #[serde(default)]
    pub why: Option<String>,
    /// The events that may come from outside a generated document's model,
    /// each as the document spells its name, which the judge gives the model
    /// as `Outside` in place of the configuration (`super::outside`).
    #[serde(default)]
    pub outside: Option<Vec<String>>,
    /// The change of the model's module an incomplete run checks in its
    /// place, `{breaks, from, to}`: the text `from`, once in the module, made
    /// `to`. No other run names one.
    #[serde(default)]
    pub mutant: Option<Value>,
    /// The variable an incomplete run's action leaves with no value, which
    /// TLC must name. No other run names one.
    #[serde(default)]
    pub unassigned: Option<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

impl RunDecl {
    pub(crate) fn holds(&self) -> bool {
        self.expect == "holds"
    }

    fn violates(&self) -> bool {
        self.expect == "violates"
    }

    /// Whether the run changes its module so that an action leaves a variable
    /// unassigned, which TLC must refuse to explore (docs/adr/0170, the
    /// amendment that states the frame, item 6): the `UNCHANGED` of a field
    /// its frame does not list, taken out of a contract module.
    fn incomplete(&self) -> bool {
        self.expect == "incomplete"
    }

    /// What the mutant of an incomplete run breaks, its text, and what the
    /// text is changed to; None where the run names none, or one that is not
    /// an object of those three texts.
    fn module_mutant(&self) -> Option<(&str, &str, &str)> {
        let mutant = self.mutant.as_ref()?.as_object()?;
        if mutant.len() != MODULE_MUTANT_KEYS.len() {
            return None;
        }
        let text = |key: &str| mutant.get(key).and_then(Value::as_str);
        Some((text("breaks")?, text("from")?, text("to")?))
    }

    /// The distinct states a holding run records, when it records a count.
    pub(crate) fn recorded_states(&self) -> Option<u64> {
        self.states.as_ref().and_then(Value::as_u64)
    }

    /// The depth of the search a holding run records, when it records one.
    pub(crate) fn recorded_depth(&self) -> Option<u64> {
        self.depth.as_ref().and_then(Value::as_u64)
    }
}

/// Read a manifest's text. A text that is no manifest is one problem of the
/// declaration.
pub fn parse(text: &str) -> Result<Manifest, String> {
    serde_json::from_str(text).map_err(|e| format!("not a models manifest: {e}"))
}

static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(CONSTANTS?|INIT|NEXT|INVARIANTS?|PROPERT(?:Y|IES)|SPECIFICATION|CHECK_DEADLOCK|SYMMETRY|VIEW|(?:ACTION_)?CONSTRAINTS?|ALIAS|POSTCONDITION)\b")
        .expect("a valid expression")
});
static REDUCES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(SYMMETRY|VIEW|(?:ACTION_)?CONSTRAINTS?)\b").expect("a valid expression")
});
static ASSIGNMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\w+)\s*=\s*(.+)$").expect("a valid expression"));
static PROPERTIES_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^PROPERT(Y|IES)\b").expect("a valid expression"));
static INVARIANTS_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^INVARIANTS?\b").expect("a valid expression"));
static CHECKS_HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(INVARIANTS?|PROPERT(Y|IES))\b").expect("a valid expression"));
static UPPER_START: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z]").expect("a valid expression"));
/// What leaves a step of a proof out, or takes a formula as true.
static TRUSTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(OMITTED|AXIOM)\b").expect("a valid expression"));
static BLOCK_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\(\*.*?\*\)").expect("a valid expression"));

/// A line of a configuration without its comment, trimmed.
fn code_of(line: &str) -> &str {
    line.split("\\*").next().unwrap_or("").trim()
}

pub(crate) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

/// The `Name = value` assignments of a configuration's CONSTANTS section.
pub fn constants_of(text: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut inside = false;
    for line in text.lines().map(code_of) {
        if SECTION.is_match(line) {
            inside = line.starts_with("CONSTANT");
            continue;
        }
        if inside {
            if let Some(assigned) = ASSIGNMENT.captures(line) {
                found.insert(assigned[1].to_string(), assigned[2].trim().to_string());
            }
        }
    }
    found
}

/// The names listed under a section whose head `head` matches.
fn listed_under(text: &str, head: &Regex) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut inside = false;
    for line in text.lines().map(code_of) {
        if head.is_match(line) {
            inside = true;
            found.extend(line.split_whitespace().skip(1).map(str::to_string));
        } else if SECTION.is_match(line) {
            inside = false;
        } else if inside && !line.is_empty() {
            found.extend(line.split_whitespace().map(str::to_string));
        }
    }
    found
}

/// The names listed under a configuration's PROPERTIES.
pub fn properties_of(text: &str) -> BTreeSet<String> {
    listed_under(text, &PROPERTIES_HEAD)
}

/// The names listed under a configuration's INVARIANTS.
pub fn invariants_of(text: &str) -> BTreeSet<String> {
    listed_under(text, &INVARIANTS_HEAD)
}

/// The invariants the holding runs of `model` check, each configuration
/// read beside the manifest in `formal`.
pub(crate) fn checked_by_holding_runs(model: &Model, formal: &Path) -> BTreeSet<String> {
    model
        .runs
        .iter()
        .filter(|run| run.holds())
        .filter(|run| formal.join(&run.config).is_file())
        .flat_map(|run| invariants_of(&read(&formal.join(&run.config))))
        .collect()
}

/// The sections of a configuration that take states away from what TLC explores.
pub fn reductions_of(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(code_of)
        .filter_map(|line| REDUCES.captures(line).map(|found| found[1].to_string()))
        .collect()
}

/// The lines of a module, its comments left out, that take something on trust.
pub fn taken_on_trust(name: &str, text: &str) -> Vec<String> {
    let blanked = BLOCK_COMMENT.replace_all(text, |found: &regex::Captures<'_>| {
        "\n".repeat(found[0].matches('\n').count())
    });
    blanked
        .lines()
        .enumerate()
        .filter(|(_, line)| TRUSTED.is_match(line.split("\\*").next().unwrap_or("")))
        .map(|(at, line)| format!("{name}:{}: taken on trust: {}", at + 1, line.trim()))
        .collect()
}

/// `config_text` with its INVARIANTS and PROPERTIES replaced by the promise,
/// or by the one property a violating run names among several
/// ([`property_alone`]).
pub fn promise_only(config_text: &str, promise: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    for line in config_text.lines() {
        if CHECKS_HEAD.is_match(line) {
            skipping = true;
            continue;
        }
        if skipping && UPPER_START.is_match(line) {
            skipping = false;
        }
        if !skipping {
            kept.push(line);
        }
    }
    let promised = format!("    {promise}");
    kept.extend(["PROPERTIES", promised.as_str(), ""]);
    kept.join("\n")
}

/// The variable of a module of [`possible_module`] that says whether its
/// predicate holds.
const HOLDS: &str = "sce_holds";

/// The operator of a module of [`carrying`] that is the module it extends
/// with a value given each of that module's variables:
/// `PossibleAt(v_1, ..., v_k)!P` is `P` in the state whose variables have
/// the values `v_1`, ..., `v_k`.
const AT: &str = "PossibleAt";

/// The parameter of [`AT`] numbered `number`, from 1, that a variable of
/// the module is given.
fn at_parameter(number: usize) -> String {
    format!("sce_at_{number}")
}

/// The identifier the next-state action of a module of [`carrying`] binds
/// the next value of the variable numbered `number`, from 1, to: bound, it
/// is of a constant's level, so [`AT`] may be given it where it may be given
/// no primed variable (docs/adr/0115, D15, "Labelled by the step").
fn next_value(number: usize) -> String {
    format!("sce_next_{number}")
}

/// The variable of a module of [`carrying_module_each`] that says whether
/// the predicate numbered `number`, from 1, holds.
fn holds_variable(number: usize) -> String {
    format!("{HOLDS}_{number}")
}

/// The variables of `module` as a run reads them: those it declares and
/// those of every module it extends, read out of `modules` (each a module's
/// name and its text) and the semantics' modules. A module of [`carrying`]
/// gives each a value.
pub fn variables_of<'t>(
    module: &str,
    modules: impl IntoIterator<Item = (&'t str, &'t str)>,
) -> Vec<String> {
    let mut library = theorems::Library::default();
    for (name, text) in SEMANTICS_MODULES {
        library.add(name, text);
    }
    for (name, text) in modules {
        library.add(name, text);
    }
    library.variables_of(module)
}

/// The variables of `module` among the modules of `sources`, those of
/// `beside` (each a file's name and its text, which a run writes over the
/// sources' own) and the semantics', as [`variables_of`] reads them.
pub(crate) fn staged_variables(
    module: &str,
    sources: &Path,
    beside: &[(String, String)],
) -> Vec<String> {
    let mut library = theorems::Library::of(sources);
    for (file, text) in beside {
        if let Some(name) = file.strip_suffix(".tla") {
            library.add(name, text);
        }
    }
    library.variables_of(module)
}

/// A module whose states carry whether `predicate` holds, the name of an
/// operator of `module` with no argument, in a variable ([`carrying`]).
/// `variables` are `module`'s ([`variables_of`]). A module whose
/// specification is `Init`, `Next` and `vars` is what this reads.
pub fn possible_module(module: &str, variables: &[String], predicate: &str) -> String {
    carrying(
        &format!("{module}Possible"),
        module,
        variables,
        &[(HOLDS.to_string(), predicate)],
        ("Init", "Next", "vars"),
    )
}

/// A module named `name` whose states carry whether each of `predicates`
/// holds, each the name of an operator of `module` with no argument, over
/// `module`, whose variables are `variables` ([`variables_of`]) and whose
/// specification is the initial predicate, the next-state action and the
/// tuple of variables `spec` names: a module of a document's properties
/// (`super::properties`) carries its own beside the semantics'. The predicate
/// numbered n from 1 is carried by the variable `sce_holds_n` ([`carrying`]),
/// a function of the others, so the graph is the module's however many there
/// are, and whether each holds in every state, or `AG EF` of it, is decided
/// over the one graph ([`decided_over_graph`]).
pub fn carrying_module_each(
    name: &str,
    module: &str,
    variables: &[String],
    predicates: &[&str],
    spec: (&str, &str, &str),
) -> String {
    let carried: Vec<(String, &str)> = predicates
        .iter()
        .enumerate()
        .map(|(at, predicate)| (holds_variable(at + 1), *predicate))
        .collect();
    carrying(name, module, variables, &carried, spec)
}

/// The module named `name` that extends `module`, whose variables are
/// `variables`, and states its specification, which `(init, next, vars)`
/// names, with a variable of its own for each predicate of `carried`, by
/// the name beside it, which holds whether the predicate holds in the state
/// (docs/adr/0115, D15, "Labelled by the step"). The graph TLC writes of it
/// labels each state with them, and is `module`'s: each carried variable is
/// the predicate of the others, so a state of the module is one state here.
///
/// A predicate is evaluated over the values of the state it labels, and
/// never under a prime. [`AT`] instantiates `module` with each of its
/// variables given a parameter, and the initial predicate gives a carried
/// variable `PossibleAt(v_1, ..., v_k)!P`. The next-state action binds the
/// next value of each variable, `\E n_1 \in {v_1'}, ..., n_k \in {v_k'}`, and
/// gives it `PossibleAt(n_1, ..., n_k)!P`: a prime applies to a variable
/// alone, and an instance's parameter that stands for a variable is given
/// no primed expression, which SANY refuses (an instantiation substitutes a
/// variable by an expression of at most the level of a state), where a bound
/// identifier is of a constant's level ([`next_value`]). TLC
/// binds what an operator is given and what a `LET` defines without
/// evaluating it, and keeps the value once it is evaluated only where the
/// next state of the evaluation is not absent; it evaluates the operand of a
/// prime with no next state, so a predicate primed whole, `(P)'`, evaluates
/// each such definition again at each reading, and one that reads the
/// semantics costs a power of how deep they nest. The predicate of the next
/// values is evaluated in the step, with its next state, so TLC keeps what it
/// evaluates; and by every worker as it computes the step, where an `ALIAS`
/// is evaluated as TLC writes the state into the graph, one state at a time.
fn carrying(
    name: &str,
    module: &str,
    variables: &[String],
    carried: &[(String, &str)],
    (init, next, vars): (&str, &str, &str),
) -> String {
    let parameters: Vec<String> = (1..=variables.len()).map(at_parameter).collect();
    let instance = if variables.is_empty() {
        format!("{AT} == INSTANCE {module}")
    } else {
        let substitutions: Vec<String> = variables
            .iter()
            .zip(&parameters)
            .map(|(variable, parameter)| format!("{variable} <- {parameter}"))
            .collect();
        format!(
            "{AT}({}) == INSTANCE {module} WITH {}",
            parameters.join(", "),
            substitutions.join(", ")
        )
    };
    let now = if variables.is_empty() {
        AT.to_string()
    } else {
        format!("{AT}({})", variables.join(", "))
    };
    let holds: Vec<&str> = carried
        .iter()
        .map(|(variable, _)| variable.as_str())
        .collect();
    let mut text = format!(
        "---- MODULE {name} ----\nEXTENDS {module}\nVARIABLES {}\n{instance}\n\
         PossibleInit ==\n    /\\ {init}\n",
        holds.join(", ")
    );
    for (variable, predicate) in carried {
        text.push_str(&format!("    /\\ {variable} = {now}!{predicate}\n"));
    }
    text.push_str(&format!("PossibleNext ==\n    /\\ {next}\n"));
    if variables.is_empty() {
        for (variable, predicate) in carried {
            text.push_str(&format!("    /\\ {variable}' = {AT}!{predicate}\n"));
        }
    } else {
        let bound: Vec<String> = (1..=variables.len()).map(next_value).collect();
        let binding: Vec<String> = variables
            .iter()
            .zip(&bound)
            .map(|(variable, value)| format!("{value} \\in {{{variable}'}}"))
            .collect();
        text.push_str(&format!("    /\\ \\E {} :\n", binding.join(", ")));
        let after = format!("{AT}({})", bound.join(", "));
        for (variable, predicate) in carried {
            text.push_str(&format!("        /\\ {variable}' = {after}!{predicate}\n"));
        }
    }
    text.push_str(&format!(
        "PossibleSpec == PossibleInit /\\ [][PossibleNext]_<<{vars}, {}>>\n====\n",
        holds.join(", ")
    ));
    text
}

/// `config_text` with the specification that carries a predicate, and nothing to check.
pub fn possible_config(config_text: &str) -> String {
    let mut kept = vec!["SPECIFICATION PossibleSpec"];
    let mut skipping = false;
    for line in config_text.lines() {
        if SECTION.is_match(line) {
            skipping = !(line.starts_with("CONSTANT") || line.starts_with("CHECK_DEADLOCK"));
        }
        if !skipping {
            kept.push(line);
        }
    }
    kept.push("");
    kept.join("\n")
}

/// `config_text` with its CONSTANTS alone, comments left out: the parameters a
/// symbolic check is fixed at, read by Apalache as TLC reads them.
pub fn constants_config(config_text: &str) -> String {
    let mut kept = Vec::new();
    let mut inside = false;
    for line in config_text.lines().map(code_of) {
        if SECTION.is_match(line) {
            inside = line.starts_with("CONSTANT");
        }
        if inside && !line.is_empty() {
            kept.push(line);
        }
    }
    kept.push("");
    kept.join("\n")
}

/// The parts of a model that a configuration takes out: each whose constant it
/// does not give the value that keeps the part in.
pub(crate) fn parts_taken_out(model: &Model, config_text: &str) -> BTreeSet<String> {
    let held = constants_of(config_text);
    model
        .parts
        .iter()
        .filter(|(part, whole)| held.get(*part) != Some(*whole))
        .map(|(part, _)| part.clone())
        .collect()
}

static EXTENDS_APALACHE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:EXTENDS\s+(?:\w+\s*,\s*)*|INSTANCE\s+)(?:Apalache|Variants)\b")
        .expect("a valid expression")
});

/// Whether a module, its comments left out, extends or instantiates a
/// standard module of Apalache's (`toolchain::APALACHE_LIBRARY`), which TLC
/// does not hold and is given from the pinned Apalache.
pub fn extends_apalache(text: &str) -> bool {
    let blanked = BLOCK_COMMENT.replace_all(text, " ");
    let code: Vec<&str> = blanked
        .lines()
        .map(|line| line.split("\\*").next().unwrap_or(""))
        .collect();
    EXTENDS_APALACHE.is_match(&code.join("\n"))
}

/// Whether a module of the semantics a judge stages into every run extends a
/// standard module of Apalache's. The folds of the semantics, as TLC reads
/// them, instantiate `Apalache` (`iteration::CHECKED`), and the value
/// modules extend `Variants` (docs/adr/0156, D17), so every run that stages
/// them is given the pinned Apalache's.
pub fn semantics_extend_apalache() -> bool {
    SEMANTICS_MODULES
        .iter()
        .any(|(_, text)| extends_apalache(text))
}

/// Whether a module a run over the directory `formal` reads extends a
/// standard module of Apalache's: one of the semantics the judge stages into
/// every run (`semantics_extend_apalache`), or a module of `formal`. Then
/// every TLC run there is given the pinned Apalache's.
pub fn modules_extend_apalache(formal: &Path) -> bool {
    semantics_extend_apalache()
        || files_with(formal, "tla")
            .iter()
            .any(|module| extends_apalache(&read(module)))
}

/// A state graph: each state with whether its predicate holds, and the steps.
pub type Graph = (BTreeMap<String, bool>, Vec<(String, String)>);

/// The reader of the value a state TLC wrote into its graph gives the
/// variable `variable`, which carries a predicate; `sce_holds_1` is not read
/// inside `sce_holds_10`.
fn value_reader(variable: &str) -> Regex {
    Regex::new(&format!(r"\b{} = (TRUE|FALSE)\b", regex::escape(variable)))
        .expect("a valid expression")
}

/// The states of a graph TLC wrote, each with whether its predicate holds, and
/// its steps.
pub fn graph_of(dot: &str) -> Result<Graph, String> {
    let reader = value_reader(HOLDS);
    let mut holds = BTreeMap::new();
    let mut steps = Vec::new();
    for line in dot.lines() {
        if let Some((from, to)) = tlc::dot_step(line) {
            steps.push((from.to_string(), to.to_string()));
            continue;
        }
        if let Some(state) = tlc::DotState::of(line) {
            let Some(value) = reader.captures(state.label) else {
                return Err(unsaid(line));
            };
            holds.insert(state.fingerprint.to_string(), &value[1] == "TRUE");
        }
    }
    Ok((holds, steps))
}

/// Why a state of a graph is not read: its line, shown, does not say whether
/// a predicate holds.
fn unsaid(line: &str) -> String {
    let shown: String = line.chars().take(120).collect();
    format!("a state that does not say whether its predicate holds: {shown}")
}

/// What a graph TLC wrote says of the predicates its states carry, as the
/// store of runs keeps it (`super::run_store`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Labelled {
    /// The states it holds, each written once.
    pub states: u64,
    /// Whether each predicate holds as it was asked, in their order.
    pub held: Vec<bool>,
}

/// What the labelled graph TLC wrote of a run ([`tlc::Graph::Labelled`]),
/// read from `graph` a record at a time ([`tlc::LabelledGraph`]), says of the
/// predicate each label of its states carries, as `over` asks of each, in
/// their order (docs/adr/0115, D15, "One search for many checks").
///
/// A state's record is read and let go: of a predicate asked of every state
/// nothing is kept but whether a state broke it so far, so it is read in
/// memory that does not grow with the graph. Only `AG EF` needs the graph's
/// shape, so where it is asked the steps are kept, each as the numbers of
/// the two states it joins, and each state as one bit for each predicate
/// asked so, never its values; where it is asked of none, no step is kept.
pub fn labelled(graph: impl BufRead, over: &[Over]) -> Result<Labelled, String> {
    let mut graph = tlc::LabelledGraph::new(graph, over.len())?;
    // The place of each predicate asked `AG EF` among those that are.
    let mut asked_possible = 0;
    let possible: Vec<Option<usize>> = over
        .iter()
        .map(|over| {
            matches!(over, Over::Possible | Over::PossibleFrom(_)).then(|| {
                asked_possible += 1;
                asked_possible - 1
            })
        })
        .collect();
    // The place of each predicate another is asked `AG EF` from among
    // those that are.
    if let Some(beyond) = over.iter().find_map(|asked| match asked {
        Over::PossibleFrom(from) if *from >= over.len() => Some(*from),
        _ => None,
    }) {
        return Err(format!(
            "a predicate is asked from the one at place {beyond}, and {} are carried",
            over.len()
        ));
    }
    let mut asked_from = 0;
    let preconditions: Vec<Option<usize>> = (0..over.len())
        .map(|n| {
            over.contains(&Over::PossibleFrom(n)).then(|| {
                asked_from += 1;
                asked_from - 1
            })
        })
        .collect();
    let shaped = asked_possible > 0;
    let mut everywhere = vec![true; over.len()];
    let mut places: HashMap<i64, u32> = HashMap::new();
    let mut written = Bits::default();
    let mut holds: Vec<Bits> = (0..asked_possible).map(|_| Bits::default()).collect();
    let mut given: Vec<Bits> = (0..asked_from).map(|_| Bits::default()).collect();
    let mut steps: Vec<(u32, u32)> = Vec::new();
    let mut states = 0u64;
    while let Some(record) = graph.next_record()? {
        match record {
            tlc::Record::Step { from, to } => {
                if shaped {
                    let origin = place(&mut places, from)?;
                    let target = place(&mut places, to)?;
                    steps.push((origin, target));
                }
            }
            tlc::Record::State {
                fingerprint,
                labels,
            } => {
                states += 1;
                let at = if shaped {
                    let at = place(&mut places, fingerprint)?;
                    written.set(at);
                    Some(at)
                } else {
                    None
                };
                for (n, possible) in possible.iter().enumerate() {
                    let held = labels.holds(n);
                    if !held {
                        everywhere[n] = false;
                    }
                    if let (true, Some(at), Some(k)) = (held, at, *possible) {
                        holds[k].set(at);
                    }
                    if let (true, Some(at), Some(k)) = (held, at, preconditions[n]) {
                        given[k].set(at);
                    }
                }
            }
        }
    }
    let before = shaped.then(|| Before::of(places.len(), steps));
    let held = possible
        .iter()
        .enumerate()
        .map(|(n, possible)| match (possible, &before) {
            (Some(k), Some(before)) => {
                let from = match over[n] {
                    Over::PossibleFrom(from) => preconditions[from].map(|k| &given[k]),
                    Over::Every | Over::Possible => None,
                };
                before.always_possible(&written, from, &holds[*k])
            }
            _ => everywhere[n],
        })
        .collect();
    Ok(Labelled { states, held })
}

/// The number a state of the fingerprint `id` is read by, the next where it
/// is new to `places`.
fn place(places: &mut HashMap<i64, u32>, id: i64) -> Result<u32, String> {
    let next = u32::try_from(places.len())
        .map_err(|_| "a graph of more states than a step can name is not read".to_string())?;
    Ok(*places.entry(id).or_insert(next))
}

/// A set of states, by their numbers: one bit each.
#[derive(Debug, Default)]
struct Bits(Vec<u64>);

impl Bits {
    fn set(&mut self, at: u32) {
        let word = at as usize / 64;
        if self.0.len() <= word {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1u64 << (at % 64);
    }

    fn get(&self, at: u32) -> bool {
        self.0
            .get(at as usize / 64)
            .is_some_and(|word| (word >> (at % 64)) & 1 == 1)
    }
}

/// The steps of a graph by the state each reaches: the states before each,
/// for the backward closure `AG EF` is decided by.
struct Before {
    /// Where the states before each start in `origins`, and where the last
    /// one's end.
    starts: Vec<usize>,
    origins: Vec<u32>,
}

impl Before {
    /// The steps `steps` of a graph of `count` states, by the state each
    /// reaches.
    fn of(count: usize, steps: Vec<(u32, u32)>) -> Self {
        let mut starts = vec![0usize; count + 1];
        for (_, target) in &steps {
            starts[*target as usize + 1] += 1;
        }
        for at in 1..starts.len() {
            starts[at] += starts[at - 1];
        }
        let mut next = starts.clone();
        let mut origins = vec![0u32; steps.len()];
        for (origin, target) in steps {
            let slot = &mut next[target as usize];
            origins[*slot] = origin;
            *slot += 1;
        }
        Self { starts, origins }
    }

    /// `AG EF` of the predicate that holds in the states of `holds`, over the
    /// states of `written`, the graph's own: every one is in the backward
    /// closure of those where it holds, and there is one. Where it is asked
    /// from the states of `from`, `AG (from => EF cond)`: every one of
    /// those is (docs/adr/0115, D9, the amendment of 2026-12-11).
    fn always_possible(&self, written: &Bits, from: Option<&Bits>, holds: &Bits) -> bool {
        let count = self.starts.len() - 1;
        let mut seen = Bits::default();
        let mut reach = Vec::new();
        let mut any = false;
        for at in (0..count).map(|at| at as u32) {
            if written.get(at) {
                any = true;
                if holds.get(at) {
                    seen.set(at);
                    reach.push(at);
                }
            }
        }
        while let Some(at) = reach.pop() {
            let at = at as usize;
            for &origin in &self.origins[self.starts[at]..self.starts[at + 1]] {
                if !seen.get(origin) {
                    seen.set(origin);
                    reach.push(origin);
                }
            }
        }
        let asked = |at: u32| written.get(at) && from.is_none_or(|from| from.get(at));
        any && (0..count)
            .map(|at| at as u32)
            .all(|at| !asked(at) || seen.get(at))
    }
}

/// `AG EF` of the predicate: every state is in the backward closure of those
/// that hold it.
pub fn always_possible(holds: &BTreeMap<String, bool>, steps: &[(String, String)]) -> bool {
    let mut before: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (origin, target) in steps {
        before
            .entry(target.as_str())
            .or_default()
            .push(origin.as_str());
    }
    let mut reach: Vec<&str> = holds
        .iter()
        .filter(|(_, held)| **held)
        .map(|(state, _)| state.as_str())
        .collect();
    let mut seen: BTreeSet<&str> = reach.iter().copied().collect();
    while let Some(state) = reach.pop() {
        for origin in before.get(state).into_iter().flatten() {
            if seen.insert(origin) {
                reach.push(origin);
            }
        }
    }
    !holds.is_empty() && holds.keys().all(|state| seen.contains(state.as_str()))
}

/// What a holding run checks and no run shows can fail.
///
/// A check that nothing can break says nothing, however true it is (an
/// always-true invariant passes every model). Each part taken out shows what it
/// breaks, so a name nothing breaks is one no part of the protocol stands
/// behind: it is given a run that does, or it is taken out of the module.
pub fn unshown(model: &Model, formal: &Path) -> Vec<String> {
    let present: Vec<&RunDecl> = model
        .runs
        .iter()
        .filter(|run| formal.join(&run.config).is_file())
        .collect();
    let mut checked = BTreeSet::new();
    for run in present.iter().filter(|run| run.holds()) {
        let text = read(&formal.join(&run.config));
        checked.extend(invariants_of(&text));
        checked.extend(properties_of(&text));
    }
    let mut shown: BTreeSet<String> = present
        .iter()
        .flat_map(|run| [&run.invariant, &run.property, &run.possible])
        .flatten()
        .cloned()
        .collect();
    if present
        .iter()
        .any(|run| run.promise.as_deref() == Some("broken"))
    {
        if let Some(promise) = &model.promise {
            shown.insert(promise.clone());
        }
    }
    checked.difference(&shown).cloned().collect()
}

pub(crate) fn unknown_keys(other: &BTreeMap<String, Value>, known: &[&str]) -> Vec<String> {
    other
        .keys()
        .filter(|key| !known.contains(&key.as_str()))
        .cloned()
        .collect()
}

pub(crate) fn listed(names: &BTreeSet<String>) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
    format!("[{}]", quoted.join(", "))
}

/// The models `model` refines, nearest first: the one it names, the one that
/// one names, and so on, to a model that refines nothing or names a module the
/// manifest neither declares nor imports (docs/adr/0211, D14). A module
/// imported is its declaration by the manifest it is taken from
/// (docs/adr/0220, D2). It stops before a model it has passed, `model` among
/// them, so a circle of refinements ends; the last model of a circle through
/// `model` is the one that names it.
fn refined_by<'a>(
    manifest: &'a Manifest,
    imported: &'a Imported,
    model: &'a Model,
) -> Vec<&'a Model> {
    let mut chain: Vec<&Model> = Vec::new();
    let mut at = model;
    while let Some(next) = at.refines.as_deref().and_then(|refines| {
        manifest
            .models
            .iter()
            .find(|m| m.module == refines)
            .or_else(|| imported.declaration(refines))
    }) {
        if next.module == model.module || chain.iter().any(|m| m.module == next.module) {
            break;
        }
        chain.push(next);
        at = next;
    }
    chain
}

/// What a judgement does with what the manifest records: the distinct
/// states and the depth of each holding run's search, and the subsets of
/// each Houdini entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Records {
    /// Holds each to what the judge finds: one the manifest does not record
    /// is a problem of the declaration.
    Read,
    /// Writes each anew (`--record`): one absent or no longer the judge's is
    /// what the judgement writes, and no problem of the declaration, which is
    /// still refused, before any run, for anything else.
    Written,
}

/// What is wrong with the declaration itself, each as one line: that of the
/// manifest beside the modules in `formal`, which imports `imported`, as
/// [`imports::resolve`] resolved them (nothing where it imports nothing),
/// the records held to as `records` says.
pub fn declared(
    manifest: &Manifest,
    formal: &Path,
    imported: &Imported,
    records: Records,
) -> Vec<String> {
    let mut problems = Vec::new();
    if manifest.v != Some(Value::from(1)) {
        let given = manifest
            .v
            .as_ref()
            .map_or("none".to_string(), Value::to_string);
        problems.push(format!(
            "the manifest is of version {given}, and this judge reads version 1 (\"v\": 1)"
        ));
    }
    for key in manifest.other.keys() {
        problems.push(format!(
            "the manifest names {key:?}, which it does not declare: a tool is pinned by the judge (docs/adr/0146, D3)"
        ));
    }
    let mut configs: Vec<String> = Vec::new();
    // The configurations an inductive or a symbolic run names, beside the
    // runs of TLC's: each declared by being named.
    let mut named_configs: BTreeSet<String> = BTreeSet::new();
    let modules: Vec<&str> = manifest
        .models
        .iter()
        .flat_map(|model| std::iter::once(model.module.as_str()).chain(symbolic::modules(model)))
        .collect();
    problems.extend(super::semantics_problems(formal));
    let mut on_disk_modules: Vec<PathBuf> = files_with(formal, "tla");
    on_disk_modules.sort();
    for module in &on_disk_modules {
        let name = module
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        problems.extend(taken_on_trust(&name, &read(module)));
    }
    for model in &manifest.models {
        let name = &model.module;
        let unknown = unknown_keys(&model.other, MODULE_KEYS);
        if !unknown.is_empty() {
            problems.push(format!(
                "{name}: unknown keys {}",
                listed(&unknown.into_iter().collect())
            ));
        }
        let mut taken_out: BTreeSet<String> = BTreeSet::new();
        if model.is_abstract {
            if !model.runs.is_empty() {
                problems.push(format!(
                    "{name}: an abstract module is run by what refines it, not by itself"
                ));
            }
            if !manifest
                .models
                .iter()
                .any(|m| m.refines.as_deref() == Some(name))
            {
                problems.push(format!("{name}: an abstract module nothing refines"));
            }
            if !model.inductive.is_empty()
                || !model.theorems.is_empty()
                || !model.houdini.is_empty()
            {
                problems.push(format!(
                    "{name}: an abstract module has no step to prove an invariant of; what refines it has"
                ));
            }
            // A refinement is shown by a run that checks it, and an abstract
            // module has none: one that refines another is a model with runs.
            if model.refines.is_some() {
                problems.push(format!(
                    "{name}: an abstract module has no run that checks what it refines"
                ));
            }
        } else if !model.runs.iter().any(RunDecl::holds) {
            problems.push(format!("{name}: no run says the whole protocol holds"));
        }
        problems.extend(inductive::declared(model, formal));
        problems.extend(symbolic::declared(model, formal, records));
        let module_text = super::outside::module_text(formal, name);
        named_configs.extend(inductive::configs(model).map(str::to_string));
        named_configs.extend(symbolic::configs(model).map(str::to_string));
        named_configs.extend(houdini::configs(model).map(str::to_string));
        if model.promise.is_some() != model.refines.is_some() {
            problems.push(format!(
                "{name}: a promise and what it refines are declared together"
            ));
        }
        // docs/adr/0211, D14: what a model refines is a module the manifest
        // declares, abstract or with runs of its own, or one it imports
        // (docs/adr/0220, D2), and never the model itself, in one step or
        // through others.
        let refined = refined_by(manifest, imported, model);
        if let Some(refines) = &model.refines {
            if !manifest.models.iter().any(|m| &m.module == refines)
                && imported.declaration(refines).is_none()
            {
                problems.push(format!(
                    "{name}: refines {refines}, which the manifest does not declare or import"
                ));
            }
            let last = refined.last().copied().unwrap_or(model);
            if last.refines.as_deref() == Some(name.as_str()) {
                let through: Vec<&str> = refined
                    .iter()
                    .map(|m| m.module.as_str())
                    .chain(std::iter::once(name.as_str()))
                    .collect();
                problems.push(format!(
                    "{name}: refines {}: a module is not what it refines",
                    through.join(", which refines ")
                ));
            }
        }
        for run in &model.runs {
            let config = &run.config;
            configs.push(config.clone());
            // docs/adr/0156, D17: a depth is read only as the bound of a
            // symbolic run, and TLC searches only the run one names by one
            // worker, the one search whose depth is exact.
            if run.depth.is_some() && !symbolic::names_run(model, config) {
                problems.push(format!(
                    "{config}: records the depth of its search, which no symbolic run reads"
                ));
            }
            let stray = unknown_keys(&run.other, RUN_KEYS);
            if !stray.is_empty() {
                problems.push(format!(
                    "{config}: unknown keys {}",
                    listed(&stray.into_iter().collect())
                ));
            }
            let path = formal.join(config);
            if !path.is_file() {
                problems.push(format!("{config}: declared, and no such file"));
                continue;
            }
            let text = read(&path);
            if let Some(outside) = &run.outside {
                let found =
                    super::outside::problems(outside, name, module_text.as_deref(), config, &text);
                problems.extend(
                    found
                        .into_iter()
                        .map(|problem| format!("{config}: {problem}")),
                );
            }
            let properties = properties_of(&text);
            // A behaviour cut off by a constraint ends in stuttering, where the
            // fairness it would have met is false, so a temporal property holds
            // of it for nothing (Lamport, Specifying Systems, 14.3.5).
            let reductions = reductions_of(&text);
            if !properties.is_empty() && !reductions.is_empty() {
                problems.push(format!(
                    "{config}: checks a temporal property under {}",
                    listed(&reductions)
                ));
            }
            let off = parts_taken_out(model, &text);
            if run.holds() {
                if !off.is_empty() {
                    problems.push(format!("{config}: holds, with {} taken out", listed(&off)));
                }
                // The promise a holding run checks is of the refined model
                // whole. A constant named as a part of that model is the
                // part, as it is to a module that extends the model or
                // instantiates it with no substitution for the constant.
                let given = constants_of(&text);
                for target in &refined {
                    let less: BTreeSet<String> = target
                        .parts
                        .iter()
                        .filter(|(part, whole)| {
                            !off.contains(*part)
                                && given.get(*part).is_some_and(|value| value != *whole)
                        })
                        .map(|(part, _)| part.clone())
                        .collect();
                    if !less.is_empty() {
                        problems.push(format!(
                            "{config}: holds, with {} taken out of {}, which {name} refines",
                            listed(&less),
                            target.module
                        ));
                    }
                }
                if records == Records::Read && run.recorded_states().is_none() {
                    problems.push(format!(
                        "{config}: a run that holds records its distinct states"
                    ));
                }
                if let Some(promise) = &model.promise {
                    if !properties.contains(promise) {
                        problems.push(format!("{config}: holds, and does not check {promise}"));
                    }
                }
            } else if run.violates() {
                let named = [&run.invariant, &run.property, &run.possible]
                    .iter()
                    .filter(|key| key.is_some())
                    .count();
                if named != 1 {
                    problems.push(format!("{config}: a violation names its invariant, its property or what is not possible"));
                }
                // TLC does not name the temporal property it found violated: one
                // checked beside others is judged again alone
                // ([`property_alone`], docs/adr/0211, D4), so it is among them.
                if let Some(property) = &run.property {
                    if !properties.contains(property) {
                        problems.push(format!(
                            "{config}: violates {property}, and does not check it"
                        ));
                    }
                }
                if run.without.is_some() == run.against.is_some() {
                    problems.push(format!(
                        "{config}: says either what part it takes out or what it goes against"
                    ));
                }
                if let Some(without) = &run.without {
                    taken_out.insert(without.clone());
                    // docs/adr/0115, D15: where the environment waits for the
                    // machine to settle, an event from outside never comes
                    // during a macrostep, which hides what taking run to
                    // completion out breaks.
                    if without == "RunToCompletion"
                        && constants_of(&text)
                            .get("ArriveSettled")
                            .is_some_and(|value| value == "TRUE")
                    {
                        problems.push(format!(
                            "{config}: takes out RunToCompletion with ArriveSettled TRUE, \
                             where no event from outside comes during a macrostep: judge it \
                             with events arriving at any moment"
                        ));
                    }
                    if off != BTreeSet::from([without.clone()]) {
                        let what = if off.is_empty() {
                            "nothing".to_string()
                        } else {
                            listed(&off)
                        };
                        problems.push(format!(
                            "{config}: says it takes out {without}, and takes out {what}"
                        ));
                    }
                } else if !off.is_empty() {
                    problems.push(format!(
                        "{config}: takes out {} without saying so",
                        listed(&off)
                    ));
                }
                if model.promise.is_some() {
                    match run.promise.as_deref() {
                        Some("broken") => {}
                        Some("kept") => {
                            if run.why.as_deref().is_none_or(str::is_empty) {
                                problems.push(format!(
                                    "{config}: the promise is kept without the part, and the run says why it is there"
                                ));
                            }
                        }
                        _ => problems.push(format!(
                            "{config}: says whether the promise is broken or kept"
                        )),
                    }
                }
            } else if run.incomplete() {
                let module = formal.join(format!("{name}.tla"));
                problems.extend(incomplete_problems(run, &module, &off));
            } else {
                problems.push(format!(
                    "{config}: expect is 'holds', 'violates' or 'incomplete', not '{}'",
                    run.expect
                ));
            }
            if !run.incomplete() && (run.mutant.is_some() || run.unassigned.is_some()) {
                problems.push(format!(
                    "{config}: names a mutant or a variable left unassigned, which only an \
                     incomplete run names"
                ));
            }
        }
        for check in unshown(model, formal) {
            problems.push(format!(
                "{name}: checks {check}, and no run shows that it can fail"
            ));
        }
        let present: Vec<&RunDecl> = model
            .runs
            .iter()
            .filter(|run| formal.join(&run.config).is_file())
            .collect();
        let states_progress = !model.progress.is_empty();
        let says_none = model
            .no_progress
            .as_deref()
            .is_some_and(|why| !why.is_empty());
        if !model.is_abstract && states_progress == says_none {
            problems.push(format!(
                "{name}: states its progress, or says why it has none"
            ));
        }
        for possible in &model.possible {
            if !present
                .iter()
                .any(|r| r.holds() && r.possible.as_ref() == Some(possible))
            {
                problems.push(format!("{name}: no run says {possible} always possible"));
            }
            if !present
                .iter()
                .any(|r| r.violates() && r.possible.as_ref() == Some(possible))
            {
                problems.push(format!("{name}: no run shows {possible} lost"));
            }
        }
        let checked_possible: BTreeSet<&String> =
            present.iter().filter_map(|r| r.possible.as_ref()).collect();
        for stray in checked_possible {
            if !model.possible.contains(stray) {
                problems.push(format!(
                    "{name}: {stray} is checked and not declared possible"
                ));
            }
        }
        for progress in &model.progress {
            if !present.iter().any(|r| {
                r.holds() && properties_of(&read(&formal.join(&r.config))).contains(progress)
            }) {
                problems.push(format!("{name}: no run says {progress} holds"));
            }
            if !present
                .iter()
                .any(|r| r.violates() && r.property.as_ref() == Some(progress))
            {
                problems.push(format!("{name}: no run shows {progress} fail"));
            }
        }
        for part in model.parts.keys() {
            if !taken_out.contains(part) {
                problems.push(format!("{name}: no run takes out {part}"));
            }
        }
    }
    let declared_configs: BTreeSet<&str> = configs
        .iter()
        .chain(&named_configs)
        .map(String::as_str)
        .collect();
    let on_disk_configs: BTreeSet<String> = files_with(formal, "cfg")
        .iter()
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect();
    for missing in &on_disk_configs {
        if !declared_configs.contains(missing.as_str()) {
            problems.push(format!(
                "{missing}: a configuration the manifest does not declare"
            ));
        }
    }
    let twice: BTreeSet<&String> = configs
        .iter()
        .filter(|c| configs.iter().filter(|d| d == c).count() > 1)
        .collect();
    for config in twice {
        problems.push(format!("{config}: declared twice"));
    }
    let on_disk_stems: BTreeSet<String> = on_disk_modules
        .iter()
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();
    problems.extend(theorems::declared(manifest, formal, records));
    problems.extend(houdini::declared(manifest, formal, records));
    let declared_modules: BTreeSet<&str> = modules.iter().copied().collect();
    // The assumptions and the lemmas of a theorem are declared by the theorem
    // that names them; a module of its skeleton is generated, never beside the
    // manifest (`theorems::declared`).
    let proof_modules = theorems::declared_modules(manifest);
    // A module of the semantics is the judge's, which it stages into every
    // run: the manifest may declare it (as what a model refines), and need
    // not (`document_model::SEMANTICS_MODULES`).
    let semantics: BTreeSet<&str> = SEMANTICS_MODULES.iter().map(|(name, _)| *name).collect();
    // A module a declared module reads, by EXTENDS or INSTANCE, is declared
    // by it, since every run of that module reads it: the assumptions module
    // a generated flat module extends among them (docs/adr/0156, D4).
    let on_disk_texts: BTreeMap<String, tla_lex::Module> = on_disk_modules
        .iter()
        .filter_map(|path| {
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            Some((stem, tla_lex::read(&read(path))))
        })
        .collect();
    let read_by_declared: BTreeSet<String> = declared_modules
        .iter()
        .flat_map(|module| tla_lex::closure(module, &on_disk_texts))
        .collect();
    problems.extend(imports::declared(
        manifest,
        imported,
        &on_disk_texts,
        records,
    ));
    for stem in &on_disk_stems {
        if !declared_modules.contains(stem.as_str())
            && !read_by_declared.contains(stem)
            && !semantics.contains(stem.as_str())
            && !proof_modules.contains(stem)
        {
            problems.push(format!(
                "{stem}.tla: a module the manifest does not declare"
            ));
        }
    }
    for module in &declared_modules {
        if !on_disk_stems.contains(*module) && !semantics.contains(module) {
            problems.push(format!("{module}: a declared module with no .tla"));
        }
    }
    problems
}

pub(crate) fn files_with(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == extension))
        .collect();
    found.sort();
    found
}

/// What is wrong with the declaration of `run`, an incomplete run of the
/// module at `module` whose configuration takes `off` out: it names its
/// mutant, whose text is once in the module and which changes it, and the
/// variable TLC must find unassigned; it checks nothing else, and takes no
/// part out, so the one thing TLC can answer of it is the action it cannot
/// explore.
fn incomplete_problems(run: &RunDecl, module: &Path, off: &BTreeSet<String>) -> Vec<String> {
    let config = &run.config;
    let mut problems = Vec::new();
    let named: Vec<&str> = [
        ("invariant", run.invariant.is_some()),
        ("property", run.property.is_some()),
        ("possible", run.possible.is_some()),
        ("without", run.without.is_some()),
        ("against", run.against.is_some()),
        ("states", run.states.is_some()),
        ("promise", run.promise.is_some()),
        ("why", run.why.is_some()),
        ("outside", run.outside.is_some()),
    ]
    .into_iter()
    .filter_map(|(key, given)| given.then_some(key))
    .collect();
    if !named.is_empty() {
        problems.push(format!(
            "{config}: an incomplete run checks nothing but the action it cannot explore, \
             and names {}",
            named.join(", ")
        ));
    }
    if !off.is_empty() {
        problems.push(format!(
            "{config}: is incomplete, with {} taken out",
            listed(off)
        ));
    }
    if !run
        .unassigned
        .as_deref()
        .is_some_and(|v| VARIABLE.is_match(v))
    {
        problems.push(format!(
            "{config}: an incomplete run names the variable TLC must find unassigned"
        ));
    }
    let Some((breaks, from, to)) = run.module_mutant() else {
        problems.push(format!(
            "{config}: an incomplete run names its mutant, the texts breaks, from and to"
        ));
        return problems;
    };
    if breaks.is_empty() {
        problems.push(format!("{config}: its mutant does not say what it breaks"));
    }
    let times = read(module).matches(from).count();
    if from.is_empty() || times != 1 {
        problems.push(format!(
            "{config}: mutant \"{breaks}\": its text is there {times} times in {}",
            module.display()
        ));
    }
    if from == to {
        problems.push(format!("{config}: mutant \"{breaks}\": changes nothing"));
    }
    problems
}

/// The module an incomplete run of `model` checks in place of the one beside
/// the manifest in `formal`, by the name it is staged under; none for any
/// other run, which checks the module as it is.
fn mutated_module(model: &Model, run: &RunDecl, formal: &Path) -> Vec<(String, String)> {
    let Some((_, from, to)) = run.module_mutant().filter(|_| run.incomplete()) else {
        return Vec::new();
    };
    let name = format!("{}.tla", model.module);
    let text = read(&formal.join(&name)).replacen(from, to, 1);
    vec![(name, text)]
}

/// What is wrong with TLC's answer to `run`, or None where it is as declared.
/// A run SANY refused a module of checked nothing, whatever it declares, and
/// says what SANY said (docs/adr/0211, D5).
pub fn judged(run: &RunDecl, status: i32, output: &str) -> Option<String> {
    if status == tlc::SANY_REFUSED {
        return Some(tlc::sany_refusal(output));
    }
    if run.incomplete() {
        let wanted = run.unassigned.as_deref().unwrap_or_default();
        return match tlc::unassigned_variables(output) {
            _ if status == tlc::HOLDS => Some(format!(
                "expected an action that leaves {wanted} unassigned, and TLC answered {status}"
            )),
            None => Some(format!(
                "expected an action that leaves {wanted} unassigned, and TLC answered {status} \
                 and named no successor state it could not complete"
            )),
            Some(found) if !found.iter().any(|name| name == wanted) => Some(format!(
                "expected an action that leaves {wanted} unassigned, and TLC found {found:?}"
            )),
            Some(_) => None,
        };
    }
    if run.holds() {
        if status != tlc::HOLDS {
            let named = tlc::violation(output).unwrap_or_else(|| "no violation named".to_string());
            return Some(format!(
                "expected no violation, and TLC answered {status} ({named})"
            ));
        }
        let Some(count) = tlc::distinct_states(output) else {
            return Some("TLC reported no state count".to_string());
        };
        let recorded = run.recorded_states();
        if recorded != Some(count) {
            let recorded = run
                .states
                .as_ref()
                .map_or("none".to_string(), Value::to_string);
            return Some(format!(
                "{count} distinct states, and the manifest records {recorded}"
            ));
        }
        return None;
    }
    if status != tlc::SAFETY && status != tlc::LIVENESS {
        return Some(format!("expected a violation, and TLC answered {status}"));
    }
    if let Some(property) = &run.property {
        return (status != tlc::LIVENESS)
            .then(|| format!("expected a violation of {property}, and TLC answered {status}"));
    }
    let violated = tlc::violated_invariants(output);
    let expected = run.invariant.clone().unwrap_or_default();
    if violated != [expected.clone()] {
        let found = if violated.is_empty() {
            "no invariant".to_string()
        } else {
            format!("{violated:?}")
        };
        return Some(format!(
            "expected a violation of {expected}, and TLC found {found}"
        ));
    }
    None
}

/// The property a violating run names, where the configuration whose text is
/// `config_text` checks another property beside it (docs/adr/0211, D4). TLC
/// reports a violated action property by the place of its formula and a
/// violated temporal property by no name, so the run as written says only
/// that some property is violated; the same configuration with that property
/// alone ([`promise_only`]) says which. None where the run names no
/// property, or its configuration checks no other: the status of a violated
/// property is then that one's, whatever invariants stand beside it, and the
/// first run is the judgement.
pub fn property_alone<'a>(run: &'a RunDecl, config_text: &str) -> Option<&'a str> {
    let property = run.property.as_deref().filter(|_| run.violates())?;
    (properties_of(config_text).len() > 1).then_some(property)
}

/// What is wrong with TLC's answer to `property` checked alone
/// ([`property_alone`]), or None where it is a violation: of a temporal or an
/// action property, or of safety where the property is broken at a conjunct
/// that asks a state predicate always to hold, which TLC checks as an
/// invariant and names as one.
pub fn property_judged(property: &str, status: i32) -> Option<String> {
    match status {
        tlc::LIVENESS | tlc::SAFETY => None,
        tlc::HOLDS => Some(format!(
            "expected a violation of {property}, and checked alone TLC answered {status}: the \
             violation is of another property the configuration checks"
        )),
        _ => Some(format!(
            "expected a violation of {property}, and checked alone TLC answered {status}"
        )),
    }
}

/// What is wrong with the depth TLC's search of `run`, a holding run a
/// symbolic run names, reached, or None where it is the depth the manifest
/// records. The depth bounds the executions Apalache checks, so it is judged
/// as exactly as the count of states.
pub fn depth_judged(run: &RunDecl, output: &str) -> Option<String> {
    let Some(depth) = tlc::search_depth(output) else {
        return Some("TLC reported no depth of its search".to_string());
    };
    if run.recorded_depth() == Some(depth) {
        return None;
    }
    let recorded = run
        .depth
        .as_ref()
        .map_or("none".to_string(), Value::to_string);
    Some(format!(
        "a search of depth {depth}, and the manifest records {recorded}"
    ))
}

/// The processors and memory TLC is given for `run` of `model`: the
/// judge's, except that a run a symbolic run names is searched by one worker.
/// Its depth is a completeness threshold that the symbolic bound rests on, and
/// only a one-worker breadth-first search reports the eccentricity of the
/// initial states: with more, a state may be reached first along a longer
/// path, so the depth TLC reports is only an upper bound, and moves from run
/// to run with the workers a judge is given.
pub fn run_resources(model: &Model, run: &RunDecl, given: tlc::Resources) -> tlc::Resources {
    if symbolic::names_run(model, &run.config) {
        tlc::Resources {
            workers: NonZeroUsize::MIN,
            ..given
        }
    } else {
        given
    }
}

/// What is wrong with TLC's answer to the promise of a run that takes a part
/// out or goes against what the promise assumes. The run checks the promise
/// alone ([`promise_only`]), so a violation TLC answers is the promise's: of
/// a temporal property, or of safety where the promise is broken at a
/// conjunct that asks a state predicate always to hold (`[]Agrees` of a
/// document's `Refines`, docs/adr/0156, D17), which TLC checks as an
/// invariant and names as one.
pub fn promise_judged(run: &RunDecl, status: i32) -> Option<String> {
    match run.promise.as_deref() {
        Some("broken") if status != tlc::LIVENESS && status != tlc::SAFETY => Some(format!(
            "the promise is said to be broken, and TLC answered {status}"
        )),
        Some("kept") if status != tlc::HOLDS => Some(format!(
            "the promise is said to be kept, and TLC answered {status}"
        )),
        _ => None,
    }
}

/// What is wrong with whether the predicate of `run` is always possible.
pub fn possible_judged(run: &RunDecl, possible: bool) -> Option<String> {
    if possible == run.holds() {
        return None;
    }
    let predicate = run.possible.as_deref().unwrap_or("");
    Some(format!(
        "{predicate} is {} possible",
        if possible { "always" } else { "not always" }
    ))
}

/// A unit of a judgement as the shards and the report name it: its model's
/// module, and the run's configuration or the unit's name
/// ([`inductive::unit_name`], [`symbolic::unit_name`]).
pub type UnitName = (String, String);

/// Which units of a manifest a judgement takes.
///
/// A symbolic run (docs/adr/0156, D17) costs what the SMT solver takes at its
/// bound, which follows neither the count of states nor the depth its run
/// records: measured 2026-12-04 on a build machine, one core each, the TLC
/// search of each run a symbolic run names took about a second, and Apalache
/// at the bound about 95 minutes for `W3CTest388Flat` (8 steps) and under one
/// for `ExitMomentFlat` (2 steps). So a lane judges the symbolic runs apart
/// from the others, each part with a ceiling of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    /// Every unit: the runs, the inductive runs and the symbolic runs.
    All,
    /// The runs TLC searches and the inductive runs Apalache checks.
    Runs,
    /// The symbolic runs alone, each bounded by the depth its run records in
    /// the manifest, since no search of this judgement measures one.
    Symbolic,
    /// No run: every module a run over the manifest's directory reads, read
    /// by SANY alone (`parse_modules`), and no lemma module of a theorem,
    /// which the judge of theorems reads; then every module a run of Apalache
    /// checks, typed by Apalache's type checker alone (`type_modules`). A
    /// module SANY refuses is one every run that reads it answers
    /// [`tlc::SANY_REFUSED`] for, and one the type checker refuses one every
    /// run of Apalache answers [`apalache::TYPE_ERROR`] for; reading them all
    /// takes seconds where the runs take minutes, so a push judges it where
    /// only hosted CI judges the runs.
    Parse,
}

impl Units {
    /// Whether the judgement takes the runs and the inductive runs.
    pub fn takes_runs(self) -> bool {
        matches!(self, Units::All | Units::Runs)
    }

    /// Whether the judgement takes the symbolic runs.
    pub fn takes_symbolic(self) -> bool {
        matches!(self, Units::All | Units::Symbolic)
    }
}

/// The units a judgement takes, in the order of [`units::units_of`]:
/// those of `all`, every unit of the kinds it takes, that the part `shard`
/// (`(k, N)`) holds, where it names one, of the module `only` names, where
/// it names one, and named by `named` (`--unit`), where it names any. Each
/// name `named` holds must be that of one of `all` or of `declaration`, the
/// unit of the declaration, which every judgement judges and which so takes
/// no unit.
fn taken_units<'u>(
    all: &'u [Unit],
    (shard, only): (Option<(usize, usize)>, Option<&str>),
    named: &[String],
    declaration: &str,
) -> Result<Vec<&'u Unit>, String> {
    let mut taken: Vec<&Unit> = match shard {
        None => all.iter().collect(),
        Some((index, count)) => {
            let weighed = all
                .iter()
                .enumerate()
                .map(|(at, unit)| (unit.weight, unit.shown(), at))
                .collect();
            let mut part = shards::part(shards::plan(weighed, count)?, (index, count))?;
            part.sort_unstable();
            part.into_iter().map(|at| &all[at]).collect()
        }
    };
    if let Some(only) = only {
        taken.retain(|unit| unit.name.0 == only);
    }
    if !named.is_empty() {
        let unknown: Vec<&str> = named
            .iter()
            .map(String::as_str)
            .filter(|name| *name != declaration && !all.iter().any(|unit| unit.shown() == *name))
            .collect();
        if !unknown.is_empty() {
            return Err(format!(
                "--unit {}: no unit this judgement takes is named so; formal models --list \
                 names each",
                unknown.join(", ")
            ));
        }
        taken.retain(|unit| named.iter().any(|name| *name == unit.shown()));
    }
    Ok(taken)
}

/// The units of `units` each of `count` shards takes, as (module, unit)
/// pairs ([`UnitName`]).
///
/// The units are spread by [`shards::plan`], the rule `scripts/lib/ctest_shards.py`
/// spreads the lanes' units by, so ADR 0120's plan of this lane did not move
/// with the judge. A holding run weighs the
/// distinct states its configuration records, in thousands, once more for each
/// second pass over the same states (a promise, a graph for what must stay
/// possible); a run that violates stops at its first violation and weighs one.
/// Measured on job 138489726305 (2026-11-24): a holding run's time followed its
/// count, Principals.cfg 248 s for 8.7 million states and its promise, and
/// BroadcastLog_r1.cfg 116 s for 15.4 million states alone. A run of an
/// inductive invariant (docs/adr/0115, D3) is a unit named
/// [`inductive::unit_name`] and weighs one per obligation Apalache checks of it:
/// its time is the solver's and follows no count the manifest records, and no
/// run has yet measured it against TLC's. A symbolic run (docs/adr/0156, D17)
/// is a unit named [`symbolic::unit_name`] and weighs one, for the same reason;
/// a Houdini entry (docs/adr/0156, D9) is a unit named [`houdini::unit_name`]
/// and weighs one per obligation of a round of every candidate, for itself and
/// for each run without a candidate ([`houdini::Houdini::weight`]);
/// the plan of the symbolic runs alone (`Units::Symbolic`) is then one part per
/// run where there are as many parts as runs.
///
/// The plan is of the units `units` takes alone, so the parts of one kind
/// hold no unit of the other, and the parts of `Units::Runs` and those of
/// `Units::Symbolic` are every unit of `Units::All` once between them.
pub fn shard_runs(
    manifest: &Manifest,
    count: usize,
    units: Units,
) -> Result<Vec<Vec<UnitName>>, String> {
    let weighed = units::units_of(manifest, units)
        .into_iter()
        .map(|unit| (unit.weight, unit.shown(), unit.name))
        .collect();
    shards::plan(weighed, count)
}

/// Where the lines of a judge's report go: one line per run and per problem on
/// `out`, and on `detail` what TLC printed of a run that is not as declared
/// and what else shows a long judgement as it goes.
pub struct Report<'a> {
    pub out: &'a mut dyn FnMut(&str),
    pub detail: &'a mut dyn FnMut(&str),
}

/// The form a judge's caller asked failures in (`SCE_ERROR_CONTRACT.md`
/// §10): lines a person reads, or diagnostic records alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportForm {
    /// The lines of the report, every one of them, as lines.
    Human,
    /// The diagnostic record of a failure alone on the standard error, which
    /// carries what the report would have said of it.
    Records,
}

/// Run `judge` with a report whose lines leave the process as
/// `SCE_ERROR_CONTRACT.md` §10.2 has them, for every judge of `formal`
/// alike: what the judge says on `out` is its answer, which is valid only
/// where it passed, so it is kept until the judgement ends and written to
/// `stdout` on a pass; on a failure `stdout` is left empty, and those lines
/// go to `stderr` in the human form and nowhere in the form of records, whose
/// record carries what they said. What the judge says on `detail` goes to
/// `stderr` at once in the human form, so a long run is seen as it goes, and
/// nowhere in the form of records, where `stderr` carries records alone.
pub fn reported<T, E>(
    form: ReportForm,
    stdout: &mut dyn FnMut(&str),
    stderr: &mut dyn FnMut(&str),
    judge: impl FnOnce(&mut Report<'_>) -> Result<T, E>,
) -> Result<T, E> {
    let mut kept: Vec<String> = Vec::new();
    let judged = {
        let mut held = |line: &str| kept.push(line.to_string());
        let mut detail = |line: &str| {
            if form == ReportForm::Human {
                stderr(line);
            }
        };
        judge(&mut Report {
            out: &mut held,
            detail: &mut detail,
        })
    };
    let passed = judged.is_ok();
    for line in &kept {
        match (passed, form) {
            (true, _) => stdout(line),
            (false, ReportForm::Human) => stderr(line),
            (false, ReportForm::Records) => {}
        }
    }
    judged
}

/// How to check a manifest.
pub struct Options<'a> {
    pub only: Option<&'a str>,
    pub shard: Option<(usize, usize)>,
    /// The units judged, each by its name as `formal models --list` prints
    /// it (`--unit`, docs/adr/0226); every unit where it names none.
    pub named: &'a [String],
    /// Which units the judgement takes, and of which a shard is a part. A
    /// record is of TLC's searches, so it is asked with the runs.
    pub units: Units,
    /// The processors and memory the judge was given: each run of TLC is
    /// given them all, and each run of Apalache the memory, one run after
    /// another, so no more are ever busy at once; but for the checks of a
    /// round of Houdini, `jobs` of which are made at once, each given its
    /// part of the memory ([`houdini::Budget`]).
    pub resources: tlc::Resources,
    /// The checks of a round of Houdini made at once.
    pub jobs: Jobs,
    /// Write what the judgement measured into the manifest: the distinct
    /// states and the depth of each holding run's search, and the largest
    /// inductive subset of each Houdini entry and of each of its runs without
    /// a candidate ([`houdini::record_subsets`]). Every other problem of the
    /// declaration is refused as it is without it ([`Records::Written`]).
    pub record: bool,
    /// The runs a lane keeps (docs/adr/0250): each run of TLC that asks for no
    /// graph and each run of Apalache is read of them where one before it
    /// answered, and made or named as missing where none did ([`KeptRuns`]).
    /// None makes every run.
    pub kept: Option<&'a KeptRuns>,
}

/// What a report shows of what Apalache printed for a run that is not as
/// declared: the report of the SANY Apalache parses its modules with, where
/// SANY refused one ([`tlc::sany_report`]), or else its last `count` lines.
fn apalache_reported(output: &str, count: usize) -> String {
    tlc::sany_report(output).unwrap_or_else(|| {
        let lines: Vec<&str> = output.lines().collect();
        lines[lines.len().saturating_sub(count)..].join("\n")
    })
}

/// Whether `AG EF predicate` holds of `module` in `config`, the modules
/// `beside` written beside the sources.
fn run_possible(
    tools: tlc::Tools<'_>,
    formal: &Path,
    (module, beside): (&str, &[(String, String)]),
    config_text: &str,
    predicate: &str,
    resources: tlc::Resources,
) -> Result<Result<bool, String>, FormalError> {
    let carried = format!("{module}Possible");
    let variables = staged_variables(module, formal, beside);
    possible_over(
        tools,
        formal,
        (
            carried.as_str(),
            possible_module(module, &variables, predicate).as_str(),
        ),
        beside,
        &possible_config(config_text),
        resources,
    )
}

/// Decide `AG EF` of the predicate the module `carried` (its name and text)
/// carries, over the whole graph TLC writes of it under `config_text`, the
/// modules of `sources` and `beside` with it: `Ok(Ok(holds))`, or
/// `Ok(Err(why))` where TLC wrote no graph that can be read.
pub(crate) fn possible_over(
    tools: tlc::Tools<'_>,
    sources: &Path,
    carried: (&str, &str),
    beside: &[(String, String)],
    config_text: &str,
    resources: tlc::Resources,
) -> Result<Result<bool, String>, FormalError> {
    let read = labelled_over(
        None,
        &Carrying {
            tools,
            sources,
            carried,
            beside,
            config_text,
            resources,
        },
        &[(HOLDS.to_string(), Over::Possible)],
    )?;
    Ok(read.map(|read| read.held[0]))
}

/// What a run over the graph of every reachable state decides of a
/// predicate a module carries (docs/adr/0115, D15, "One search for many
/// checks"). Neither needs a behaviour that breaks it, so the one graph
/// decides each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Over {
    /// That it holds in every reachable state: an invariant.
    Every,
    /// That from every reachable state a state where it holds can be
    /// reached: `AG EF` (docs/adr/0115, D9).
    Possible,
    /// That from every reachable state where the predicate at this place
    /// among those asked holds, a state where it holds can be reached:
    /// `AG (from => EF cond)` (docs/adr/0115, D9, the amendment of
    /// 2026-12-11).
    PossibleFrom(usize),
}

/// One run of TLC over a module that carries predicates, for the graph that
/// decides them ([`labelled_over`]): the pinned tools, the modules of
/// `sources`, the module that carries them by its name and its text, the
/// files written beside it, over a module of `sources` of the same name, the
/// configuration and what the run is given.
#[derive(Clone, Copy)]
pub(crate) struct Carrying<'a> {
    pub(crate) tools: tlc::Tools<'a>,
    pub(crate) sources: &'a Path,
    pub(crate) carried: (&'a str, &'a str),
    pub(crate) beside: &'a [(String, String)],
    pub(crate) config_text: &'a str,
    pub(crate) resources: tlc::Resources,
}

/// Decide each of the predicates the module `run` carries
/// ([`carrying_module_each`]), in their order, as `over` asks of each, over
/// the one graph TLC writes of it, as [`possible_over`] decides one:
/// `Ok(Ok(each))`, or `Ok(Err(why))` where TLC wrote no graph that can be
/// read. The run is read from `stored`, the store of runs, where it is given
/// and holds it ([`labelled_over`]).
pub(crate) fn decided_over_graph(
    stored: Option<&RunStore>,
    run: &Carrying<'_>,
    over: &[Over],
) -> Result<Result<Vec<bool>, String>, FormalError> {
    let asked: Vec<(String, Over)> = over
        .iter()
        .enumerate()
        .map(|(at, over)| (holds_variable(at + 1), *over))
        .collect();
    let read = labelled_over(stored, run, &asked)?;
    Ok(read.map(|read| read.held))
}

/// What the whole graph TLC writes of the module `run` carries says of the
/// predicate each of `asked` names the variable of, as it asks: the
/// labelled graph, each state labelled by those variables, written by the
/// judge's writer ([`tlc::Graph::Labelled`]) and read a record at a time
/// ([`labelled`]) out of the pipe TLC writes it into, while TLC writes it
/// ([`tlc::run_reading`]): the states it holds, each once, and what each
/// predicate is found; or why no graph was read. The run and what was read
/// of it are read from `stored`, the store of runs, where it is given and
/// holds them, and kept there where the graph was read whole
/// ([`super::run_store`]): the key holds what each predicate is asked.
pub(crate) fn labelled_over(
    stored: Option<&RunStore>,
    run: &Carrying<'_>,
    asked: &[(String, Over)],
) -> Result<Result<Labelled, String>, FormalError> {
    let (carried, text) = run.carried;
    let mut extra = vec![(format!("{carried}.tla"), text.to_string())];
    extra.extend_from_slice(run.beside);
    let labels: Vec<String> = asked.iter().map(|(variable, _)| variable.clone()).collect();
    let over: Vec<Over> = asked.iter().map(|(_, over)| *over).collect();
    let tlc_run = tlc::Run {
        tools: run.tools,
        sources: run.sources,
        module: carried,
        config_name: &format!("{carried}.cfg"),
        config_text: run.config_text,
        extra: &extra,
        resources: run.resources,
        graph: tlc::Graph::Labelled(labels),
    };
    let (answer, read) = run_store::recalled(
        stored,
        &tlc_run,
        &format!("labelled {over:?}"),
        || tlc::run_reading(&tlc_run, |graph| labelled(graph, &over)),
        |answer, read| unread(answer, read).is_none(),
    )?;
    Ok(match unread(&answer, &read) {
        Some(why) => Err(why),
        None => read,
    })
}

/// Why what was read of the graph a run wrote, `answer` its answer, is not
/// the graph whole; none where it is.
fn unread(answer: &tlc::Answer, read: &Result<Labelled, String>) -> Option<String> {
    // What was read is of a graph TLC wrote whole only where its search ended
    // with no violation; else the graph ends where TLC stopped.
    if answer.status != tlc::HOLDS {
        return Some(unwritten(answer));
    }
    let read = match read {
        Ok(read) => read,
        Err(why) => return Some(why.clone()),
    };
    let count = answer.distinct_states();
    if count != Some(read.states) {
        let found = count.map_or("no".to_string(), |n| n.to_string());
        return Some(format!(
            "TLC found {found} states and wrote {}",
            read.states
        ));
    }
    None
}

/// Why a run asked for its graph wrote none to read: TLC's status, and
/// SANY's report of the module it refused, or else the end of what it
/// printed.
fn unwritten(answer: &tlc::Answer) -> String {
    let shown = tlc::sany_report(&answer.output).unwrap_or_else(|| {
        tlc::plain(&answer.output)
            .chars()
            .rev()
            .take(1500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    });
    format!(
        "TLC answered {} where it was to write the graph:\n{shown}",
        answer.status
    )
}

/// What SANY said of the modules a judgement reads, each read alone and no
/// run made ([`parse_modules`], [`read_roots`]): how many it read, and each
/// one it refused, named with why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub read: usize,
    pub refused: Vec<String>,
}

impl Parsed {
    /// Why the modules of the judgement of `document` are not all read, as
    /// the diagnostic the judge leaves through (`formal/verdict`), or None
    /// where SANY read each.
    pub fn failure(&self, document: &str) -> Option<FormalError> {
        (!self.refused.is_empty()).then(|| FormalError::Verdict {
            manifest: document.to_string(),
            runs: self.read,
            failures: self.refused.clone(),
        })
    }
}

/// A module SANY reads alone as a run of TLC reads it ([`read_roots`]):
/// `module`, the root the run names, among the modules of `sources` (each
/// `.tla` there), the semantics the judge carries and `beside`, each file
/// staged for that run alone by its name and its text, as
/// [`stage_modules`] stages a run. `shown` is what its line names it by.
pub(crate) struct ParseRoot<'a> {
    pub(crate) sources: &'a Path,
    pub(crate) module: String,
    pub(crate) beside: Vec<(String, String)>,
    pub(crate) shown: String,
}

/// Read each of `roots` with SANY alone ([`tlc::parse`]), and make no run:
/// each in a directory of its own, staged as its run's is, in a process of
/// its own, as many at once as the judge was given workers, each given an
/// equal share of its memory. Each one's line goes to `report`.
pub(crate) fn read_roots(
    tools: tlc::Tools<'_>,
    roots: &[ParseRoot<'_>],
    resources: tlc::Resources,
    report: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let at_once = readers(resources, roots.len());
    let memory = memory_share(resources, at_once);
    let answers = read_at_once(roots, at_once, |root| {
        let work = WorkDir::new("sany")?;
        stage_modules(root.sources, work.path(), &root.beside, Reader::Checker)?;
        tlc::parse(tools, work.path(), &root.module, memory)
    });
    let shown: Vec<String> = roots.iter().map(|root| root.shown.clone()).collect();
    judged_reads(&shown, answers, report)
}

/// Read every module a run over `formal` reads with SANY alone ([`tlc::parse`]),
/// and make no run: the modules of `formal` and the semantics the judge
/// carries, staged as every run stages them ([`stage_modules`]) with the
/// modules the manifest imports, `imported`, each in a process of its own, as
/// many at once as the judge was given workers, each given an equal share of
/// its memory. A module imported is read by the judgement of the manifest it
/// is taken from (docs/adr/0220, D2), and here only as a module of this one
/// reads it; a lemma module of a theorem, one of `lemmas`, is read by the
/// judge of theorems ([`read_alone`]). Each module's line goes to `report`;
/// a module SANY refuses is a failure of the judgement of `manifest`.
fn parse_modules(
    (formal, imported): (&Path, &[(String, String)]),
    manifest: &str,
    lemmas: &BTreeSet<String>,
    tools: tlc::Tools<'_>,
    resources: tlc::Resources,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let work = WorkDir::new("sany")?;
    stage_modules(formal, work.path(), imported, Reader::Checker)?;
    let modules = read_alone(&files_with(work.path(), "tla"), imported, lemmas);
    let at_once = readers(resources, modules.len());
    let memory = memory_share(resources, at_once);
    let answers = read_at_once(&modules, at_once, |module| {
        tlc::parse(tools, work.path(), module, memory)
    });
    let shown: Vec<String> = modules
        .iter()
        .map(|module| format!("{module}.tla"))
        .collect();
    if let Some(failure) = judged_reads(&shown, answers, report)?.failure(manifest) {
        return Err(failure);
    }
    (report.out)("SANY reads every module");
    Ok(())
}

/// The modules a run of Apalache over `manifest` checks, by their names: the
/// module of each symbolic run (its model's, or the one it names), the module
/// of each model with an inductive invariant, and the module of each Houdini
/// entry. Apalache types each before it judges anything, so a module its type
/// checker refuses is one every such run ends with [`apalache::TYPE_ERROR`]
/// for (`type_modules`).
pub(crate) fn apalache_modules(manifest: &Manifest) -> BTreeSet<String> {
    let mut modules = BTreeSet::new();
    for model in &manifest.models {
        for symbolic_run in &model.symbolic {
            modules.insert(symbolic_run.module(model).to_string());
        }
        if !model.inductive.is_empty() {
            modules.insert(model.module.clone());
        }
        for entry in &model.houdini {
            modules.insert(entry.module_of(model).to_string());
        }
    }
    modules
}

/// Type every module a run of Apalache over `formal` checks
/// ([`apalache_modules`] of `manifest`) with Apalache's type checker alone
/// ([`apalache::typecheck`]), and make no run: each staged as [`parse_modules`]
/// stages the modules, with the modules the manifest imports, `imported`,
/// each in a process of its own, as many at once as the judge was given
/// workers, each given an equal share of its memory, by the Apalache `pin`
/// pins on the Java runtime at `java_home`. Each module's line goes to
/// `report`; a module the type checker refuses is a failure of the judgement
/// of `manifest`. SANY reads a module Apalache's type checker refuses: the
/// symbolic runs of docs/formal/models.json ended with
/// [`apalache::TYPE_ERROR`] on every run after 2026-12-11, in a lane judged
/// only after landing, of modules SANY read (docs/adr/0115, D15, "Labelled by
/// the alias"). A manifest no run of Apalache reads admits no Apalache.
fn type_modules(
    manifest: &Manifest,
    (formal, imported): (&Path, &[(String, String)]),
    shown: &str,
    (pin, java_home): (&toolchain::ApalachePin, &Path),
    resources: tlc::Resources,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let modules: Vec<String> = apalache_modules(manifest).into_iter().collect();
    if modules.is_empty() {
        return Ok(());
    }
    let tool = toolchain::admitted_apalache(pin)?;
    let tools = apalache::Tools {
        tool: &tool,
        java_home,
    };
    let at_once = readers(resources, modules.len());
    let memory = memory_share(resources, at_once);
    let answers = read_at_once(&modules, at_once, |module| {
        apalache::typecheck(tools, memory, formal, imported, module)
    });
    let mut refused = Vec::new();
    for (module, answer) in modules.iter().zip(answers) {
        let answer = answer?;
        match apalache::typecheck_judged(&answer) {
            None => (report.out)(&format!("ok   {module}.tla: Apalache types it")),
            Some(why) => {
                (report.out)(&format!("FAIL {module}.tla: {why}"));
                (report.detail)(&apalache_reported(&answer.output, 25));
                refused.push(format!("{module}.tla: {why}"));
            }
        }
    }
    if !refused.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown.to_string(),
            runs: modules.len(),
            failures: refused,
        });
    }
    (report.out)("Apalache types every module a run of it checks");
    Ok(())
}

/// The modules a reading by SANY alone reads among `staged`, the modules
/// staged for it, by their names: each but a module the manifest imports,
/// which the judgement of the manifest it is taken from reads (docs/adr/0220,
/// D2), and a lemma module of a theorem, one of `lemmas`. No run of TLC reads
/// a lemma module: it is written in the proof language over the library of the
/// TLAPS that proves it (`TLAPS`, `NaturalsInduction`), which the SANY of TLC
/// does not hold, and the judge of theorems reads it with that library, every
/// obligation of it proved (docs/adr/0179, D2 and D4).
fn read_alone(
    staged: &[PathBuf],
    imported: &[(String, String)],
    lemmas: &BTreeSet<String>,
) -> Vec<String> {
    staged
        .iter()
        .filter(|path| {
            path.file_name()
                .is_none_or(|name| !imported.iter().any(|(file, _)| name == file.as_str()))
        })
        .filter_map(|path| path.file_stem())
        .map(|stem| stem.to_string_lossy().into_owned())
        .filter(|module| !lemmas.contains(module))
        .collect()
}

/// How many virtual machines of SANY read `count` modules at once with
/// `resources`: one for each worker the judge was given, never more than
/// there are modules, and one at least.
fn readers(resources: tlc::Resources, count: usize) -> usize {
    resources.workers.get().min(count).max(1)
}

/// What each of `at_once` virtual machines of SANY is given of
/// `resources`' memory: an equal share, never less than the floor a virtual
/// machine is given ([`tlc::Resources::shared`]).
fn memory_share(resources: tlc::Resources, at_once: usize) -> tlc::Memory {
    let at_once = NonZeroUsize::new(at_once).unwrap_or(NonZeroUsize::MIN);
    resources.shared(at_once).memory
}

/// Each of `answers`, SANY's of the module the line of `shown` at its place
/// names, judged from its report ([`tlc::parse_judged`]): each one's line
/// goes to `report`, with the report SANY printed of one it refused.
pub(crate) fn judged_reads(
    shown: &[String],
    answers: Vec<Result<tlc::Answer, FormalError>>,
    report: &mut Report<'_>,
) -> Result<Parsed, FormalError> {
    let mut parsed = Parsed {
        read: shown.len(),
        refused: Vec::new(),
    };
    for (shown, answer) in shown.iter().zip(answers) {
        let answer = answer?;
        match tlc::parse_judged(answer.status, &answer.output) {
            None => (report.out)(&format!("ok   {shown}: SANY reads it")),
            Some(why) => {
                (report.out)(&format!("FAIL {shown}: {why}"));
                (report.detail)(&tlc::reported(&answer.output, 25));
                parsed.refused.push(format!("{shown}: {why}"));
            }
        }
    }
    Ok(parsed)
}

/// `read` of each of `items`, `at_once` of them at a time, the answers in
/// the order of `items`.
pub(crate) fn read_at_once<I: Sync, T: Send>(
    items: &[I],
    at_once: usize,
    read: impl Fn(&I) -> T + Sync,
) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let answered: Mutex<BTreeMap<usize, T>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..at_once {
            crate::stack::spawn_scoped(scope, || loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(at) else {
                    break;
                };
                let answer = read(item);
                answered
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(at, answer);
            });
        }
    });
    answered
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .into_values()
        .collect()
}

/// A models manifest as every judgement of it reads it first: its text, that
/// text as JSON and as a manifest, the directory its paths are read from, and
/// what it imports, resolved (docs/adr/0220).
pub(crate) struct Opened {
    pub(crate) text: String,
    pub(crate) value: Value,
    pub(crate) manifest: Manifest,
    pub(crate) formal: PathBuf,
    pub(crate) imported: Imported,
}

/// Read the manifest at `manifest_path` ([`Opened`]): a text that cannot be
/// read or is no manifest is a problem of the declaration, and an import is
/// refused by name ([`imports::resolve`]), each line sent to `report`,
/// before anything of the manifest's own is judged.
pub(crate) fn opened(manifest_path: &Path, report: &mut Report<'_>) -> Result<Opened, FormalError> {
    let shown = manifest_path.display().to_string();
    let refused = |problem: String| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    };
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| refused(format!("cannot be read: {e}")))?;
    let manifest = parse(&text).map_err(refused)?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| refused(format!("not a models manifest: {e}")))?;
    let formal = manifest_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let imported = imports::resolve(manifest_path, &manifest, report)?;
    Ok(Opened {
        text,
        value,
        manifest,
        formal,
        imported,
    })
}

/// Check every model `manifest_path` declares, the models beside it, as it declares
/// them. Each run's line goes to `report` as it is judged.
pub fn check(
    manifest_path: &Path,
    options: &Options<'_>,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let shown = manifest_path.display().to_string();
    // docs/adr/0220: what the manifest imports is read, and refused by name,
    // before anything of its own is judged; what it records of them stands
    // only over what they are now, unless it is being recorded again.
    let Opened {
        text,
        manifest,
        formal,
        imported,
        ..
    } = opened(manifest_path, report)?;
    let formal = formal.as_path();
    if !options.record {
        imported.unchanged(&shown, report)?;
    }
    // A judgement that records refuses every problem of the declaration but
    // the records it writes, as one that reads them does, before any run.
    let records = if options.record {
        Records::Written
    } else {
        Records::Read
    };
    let problems = declared(&manifest, formal, &imported, records);
    if !problems.is_empty() {
        for problem in &problems {
            (report.out)(&format!("FAIL {problem}"));
        }
        return Err(FormalError::Declaration {
            manifest: shown,
            problems,
        });
    }
    let all = units::units_of(&manifest, options.units);
    let declaration = units::shown(&units::declaration_name(manifest_path));
    let taken = taken_units(
        &all,
        (options.shard, options.only),
        options.named,
        &declaration,
    )
    .map_err(|problem| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    })?;
    if let Some((index, count)) = options.shard {
        (report.out)(&format!("shard {index} of {count}, {} run(s)", taken.len()));
    }
    // What the judgement assumes of each module it imports, said before
    // anything is judged over it (docs/adr/0220, D2).
    for assumption in imported.assumptions() {
        (report.out)(&assumption);
    }
    if options.units == Units::Parse {
        // TLC holds no module `Apalache`; a model that extends it is read
        // with the pinned Apalache's, the one module both tools read.
        let pins = toolchain::pinned();
        let admitted = tlc::Admitted::pinned(
            &pins,
            modules_extend_apalache(formal) || imported.extends_apalache(),
        )?;
        let imported_files = imported.files();
        parse_modules(
            (formal, &imported_files),
            &shown,
            &theorems::lemma_modules(&manifest),
            admitted.tools(),
            options.resources,
            report,
        )?;
        return type_modules(
            &manifest,
            (formal, &imported_files),
            &shown,
            (&pins.apalache, admitted.java_home()),
            options.resources,
            report,
        );
    }
    // A judgement that takes no unit judges the declaration alone, and
    // admits no tool.
    let outcome = if taken.is_empty() {
        Judged::default()
    } else {
        let sources = Sources::read(formal, &imported);
        judge_units(&manifest, &taken, &sources, options, report)?
    };
    if options.record {
        let written = record_counts(&text, &outcome.recorded)
            .and_then(|counted| houdini::record_subsets(&counted, &outcome.subsets))
            .and_then(|subsets| imports::record_digests(&subsets, &imported.digests()))
            .map_err(|problem| FormalError::Declaration {
                manifest: shown.clone(),
                problems: vec![problem],
            })?;
        std::fs::write(manifest_path, written).map_err(|e| FormalError::ToolUnavailable {
            tool: "the manifest's file".to_string(),
            detail: format!("cannot write {shown}: {e}"),
        })?;
    }
    if !outcome.failures.is_empty() {
        return Err(FormalError::Verdict {
            manifest: shown,
            runs: outcome.runs,
            failures: outcome.failures,
        });
    }
    if outcome.missing > 0 {
        (report.out)(&format!(
            "{} unit(s) ask for a run that is to be made; every other is as declared",
            outcome.missing
        ));
        return Ok(());
    }
    (report.out)("every model is as declared");
    Ok(())
}

/// What a judgement of units found: each failure, by its line, how many
/// units it judged, and what it measured to record.
#[derive(Default)]
struct Judged {
    failures: Vec<String>,
    runs: usize,
    /// How many units ask for a run that is to be made, which a judgement
    /// that plans judges nothing of ([`Options::kept`]).
    missing: usize,
    recorded: Vec<(String, Measured)>,
    subsets: Vec<houdini::Recorded>,
}

/// Judge each of `taken`, units of `manifest`, in its order, as `options`
/// says, each run's line sent to `report` as it is judged.
///
/// Each unit is judged over a directory of its own, staged with what it
/// reads and nothing else (docs/adr/0226; [`UnitReads::stage`]), the account
/// `formal models --list` prints and keys it by, so no run reads what its
/// key leaves out: its modules, those its imports bring among them, and its
/// configurations. The pinned tools are admitted once, TLC given Apalache's
/// standard modules where a unit taken reads one ([`UnitReads::apalache`]).
fn judge_units(
    manifest: &Manifest,
    taken: &[&Unit],
    sources: &Sources,
    options: &Options<'_>,
    report: &mut Report<'_>,
) -> Result<Judged, FormalError> {
    let accounts: Vec<UnitReads<'_>> = taken.iter().map(|unit| sources.reads(unit)).collect();
    let pins = toolchain::pinned();
    // TLC holds no module `Apalache`; a model that extends it is read with the
    // pinned Apalache's, the one module both tools read.
    let admitted = tlc::Admitted::pinned(&pins, accounts.iter().any(UnitReads::apalache))?;
    let judging = Judging {
        manifest,
        options,
        admitted: &admitted,
        apalache: &pins.apalache,
        runs: taken
            .iter()
            .filter(|unit| unit.place.kind() == units::Kind::Run)
            .count(),
    };
    judging.all(taken, &accounts, report)
}

/// What the judgement of each unit of a manifest is given.
struct Judging<'a> {
    manifest: &'a Manifest,
    options: &'a Options<'a>,
    admitted: &'a tlc::Admitted,
    apalache: &'a toolchain::ApalachePin,
    /// The runs of TLC this judgement makes, which each run's line counts
    /// among.
    runs: usize,
}

/// How far a judgement of units has gone.
#[derive(Default)]
struct Going {
    outcome: Judged,
    runs_started: usize,
    /// The pinned Apalache, once a unit asked for it.
    apalache: Option<PathBuf>,
}

impl Judging<'_> {
    /// Judge each of `taken`, whose accounts are `accounts`, in its order.
    ///
    /// A judgement given the runs a lane keeps ([`Options::kept`]) goes on past
    /// a unit it could not judge: one that asks for a run it is to name and
    /// not to make is left as missing, and one whose tool ended with no answer
    /// is told and leaves the others judged, since a lane that stopped there
    /// would stop there again each time and never reach the units behind it.
    /// The judgement then ends as the first of those did, where nothing it did
    /// judge is a failure.
    fn all(
        &self,
        taken: &[&Unit],
        accounts: &[UnitReads<'_>],
        report: &mut Report<'_>,
    ) -> Result<Judged, FormalError> {
        let mut going = Going::default();
        let mut unjudged: Option<FormalError> = None;
        for (unit, account) in taken.iter().zip(accounts) {
            let Some(kept) = self.options.kept else {
                self.unit(unit, account, &mut going, report)?;
                continue;
            };
            let shown = unit.shown();
            let judged_before = going.outcome.runs;
            kept.enter(&shown);
            let ended = self.unit(unit, account, &mut going, report);
            for line in kept.said() {
                (report.out)(&line);
            }
            for why in kept.contradicted() {
                (report.out)(&format!("FAIL {why}"));
                going.outcome.failures.push(why);
            }
            match ended {
                Ok(()) => kept.leave()?,
                Err(_) if kept.is_missing() => {
                    kept.leave()?;
                    going.outcome.runs = judged_before;
                    (report.out)(&format!("{shown}: a run it asks for is to be made"));
                    going.outcome.missing += 1;
                }
                Err(err) => {
                    (report.out)(&format!("{shown}: not judged: {err}"));
                    unjudged.get_or_insert(err);
                }
            }
        }
        match unjudged {
            Some(err) if going.outcome.failures.is_empty() => Err(err),
            _ => Ok(going.outcome),
        }
    }

    /// Judge `unit`, over what `account` says it reads, into `going`.
    fn unit(
        &self,
        unit: &Unit,
        account: &UnitReads<'_>,
        going: &mut Going,
        report: &mut Report<'_>,
    ) -> Result<(), FormalError> {
        let options = self.options;
        let tools = self.admitted.tools();
        let model = &self.manifest.models[unit.model];
        let shown = &unit.name.1;
        let stage = WorkDir::new("unit")?;
        account.stage(stage.path())?;
        let formal = stage.path();
        match unit.place {
            Place::Run(at) => {
                let run = &model.runs[at];
                going.outcome.runs += 1;
                going.runs_started += 1;
                let _step =
                    super::progress::step(format!("run {} of {}", going.runs_started, self.runs));
                let read_config = read(&formal.join(&run.config));
                // The events from outside the run states are given the model
                // by a module that extends it, which every run of this
                // configuration then checks (`super::outside`).
                let staged = run.outside.as_deref().map(|outside| {
                    super::outside::stage(&model.module, &run.config, &read_config, outside)
                });
                // An incomplete run checks its module changed by its mutant,
                // staged over the one the unit reads.
                let mutated = mutated_module(model, run, formal);
                let (checked, beside, config_text) = match &staged {
                    Some(staged) => (
                        staged.module.as_str(),
                        std::slice::from_ref(&staged.file),
                        staged.config.clone(),
                    ),
                    None => (model.module.as_str(), mutated.as_slice(), read_config),
                };
                let tlc_run = |config: &str, resources: tlc::Resources| {
                    let asked = tlc::Run {
                        tools,
                        sources: formal,
                        module: checked,
                        config_name: &run.config,
                        config_text: config,
                        extra: beside,
                        resources,
                        graph: tlc::Graph::Unasked,
                    };
                    kept_runs::tlc_run(options.kept, &asked)
                };
                // A run that is to find a violation finds one that is a
                // function of what it reads by one worker alone, and only such
                // an answer is kept (docs/adr/0250, D2).
                let to_violation = match options.kept {
                    Some(_) => options.resources.by_one_worker(),
                    None => options.resources,
                };
                let given = if run.holds() || run.possible.is_some() {
                    options.resources
                } else {
                    to_violation
                };
                // The depth of a run a symbolic run names bounds that run's
                // executions, and is read of this search alone.
                let bounds = run.holds() && symbolic::names_run(model, &run.config);
                let answer = tlc_run(&config_text, run_resources(model, run, given))?;
                let mut output = answer.output.clone();
                if options.record && run.holds() && answer.status == tlc::HOLDS {
                    if let Some(states) = answer.distinct_states() {
                        let depth = if bounds { answer.search_depth() } else { None };
                        going
                            .outcome
                            .recorded
                            .push((run.config.clone(), Measured { states, depth }));
                    }
                }
                let mut wrong = if run.violates() && run.possible.is_some() {
                    None
                } else {
                    judged(run, answer.status, &answer.output)
                };
                if wrong.is_none() && bounds {
                    wrong = depth_judged(run, &answer.output);
                }
                if wrong.is_none() {
                    if let Some(predicate) = &run.possible {
                        wrong = match run_possible(
                            tools,
                            formal,
                            (checked, beside),
                            &config_text,
                            predicate,
                            options.resources,
                        )? {
                            Ok(possible) => possible_judged(run, possible),
                            Err(problem) => Some(problem),
                        };
                    }
                }
                if wrong.is_none() {
                    if let Some(property) = property_alone(run, &config_text) {
                        let alone = tlc_run(&promise_only(&config_text, property), to_violation)?;
                        output = alone.output.clone();
                        wrong = if alone.status == tlc::SANY_REFUSED {
                            Some(tlc::sany_refusal(&alone.output))
                        } else {
                            property_judged(property, alone.status)
                        };
                    }
                }
                if wrong.is_none() && run.promise.is_some() {
                    if let Some(promise) = &model.promise {
                        let given = match run.promise.as_deref() {
                            Some("broken") => to_violation,
                            _ => options.resources,
                        };
                        let promised = tlc_run(&promise_only(&config_text, promise), given)?;
                        output = promised.output.clone();
                        wrong = promise_judged(run, promised.status);
                    }
                }
                match &wrong {
                    None => (report.out)(&format!("ok   {}: {}", run.config, run.expect)),
                    Some(why) => {
                        (report.out)(&format!("FAIL {}: {why}", run.config));
                        (report.detail)(&tlc::reported(&output, 25));
                        going
                            .outcome
                            .failures
                            .push(format!("{}: {why}", run.config));
                    }
                }
            }
            Place::Inductive(stated_at, at) => {
                let _step = super::progress::step(shown.clone());
                let stated = &model.inductive[stated_at];
                let run = &stated.runs[at];
                going.outcome.runs += 1;
                let tool = apalache_found(&mut going.apalache, self.apalache)?;
                let apalache_tools = apalache::Tools {
                    tool: &tool,
                    java_home: self.admitted.java_home(),
                };
                let memory = options.resources.memory;
                match inductive::check_run(
                    (apalache_tools, options.kept),
                    memory,
                    formal,
                    model,
                    stated,
                    run,
                )? {
                    None => (report.out)(&format!("ok   {shown}: {}", run.expect)),
                    Some((why, output)) => {
                        (report.out)(&format!("FAIL {shown}: {why}"));
                        (report.detail)(&apalache_reported(&output, 25));
                        going.outcome.failures.push(format!("{shown}: {why}"));
                    }
                }
            }
            Place::Houdini(at) => {
                let _step = super::progress::step(shown.clone());
                let entry = &model.houdini[at];
                let module = entry.module_of(model);
                going.outcome.runs += 1;
                let tool = apalache_found(&mut going.apalache, self.apalache)?;
                let budget = houdini::Budget::within(options.jobs, options.resources);
                // The variables of the module, those of a module it imports
                // among them (staged beside it, docs/adr/0220), each started
                // from any value of its type.
                let variables = theorems::Library::of(formal).variables_of(module);
                let checker = houdini::ApalacheChecker {
                    tools: apalache::Tools {
                        tool: &tool,
                        java_home: self.admitted.java_home(),
                    },
                    kept: options.kept,
                    memory: budget.memory,
                    formal,
                    module,
                    start: houdini::Start::of(entry, &variables),
                    actions: &entry.actions,
                    constants: constants_config(&read(&formal.join(&entry.config))),
                };
                let found = houdini::run(entry, &checker, budget.jobs)?;
                if options.record {
                    going
                        .outcome
                        .subsets
                        .push(houdini::Recorded::of(unit.model, at, &found));
                }
                let wrong = houdini::judged(entry, &found, options.record);
                if wrong.is_empty() {
                    (report.out)(&format!(
                        "ok   {shown}: {}",
                        houdini::summary(entry, &found)
                    ));
                    for (line, counterexample) in houdini::properties_told(entry, &found) {
                        (report.out)(&line);
                        if let Some(counterexample) = counterexample {
                            (report.detail)(&apalache_reported(&counterexample, 25));
                        }
                    }
                } else {
                    for why in &wrong {
                        (report.out)(&format!("FAIL {shown}: {why}"));
                        going.outcome.failures.push(format!("{shown}: {why}"));
                    }
                    if let Some(output) = houdini::unjudged_output(&found) {
                        (report.detail)(&apalache_reported(output, 25));
                    }
                }
            }
            Place::Symbolic(at) => {
                let _step = super::progress::step(shown.clone());
                let symbolic_run = &model.symbolic[at];
                let Some(run) = model
                    .runs
                    .iter()
                    .find(|run| run.config == symbolic_run.run())
                else {
                    return Ok(());
                };
                going.outcome.runs += 1;
                let Some(length) = symbolic_length(run, &going.outcome.recorded) else {
                    let why = "the run records no depth of its search to bound the executions";
                    (report.out)(&format!("FAIL {shown}: {why}"));
                    going.outcome.failures.push(format!("{shown}: {why}"));
                    return Ok(());
                };
                let tool = apalache_found(&mut going.apalache, self.apalache)?;
                let apalache_tools = apalache::Tools {
                    tool: &tool,
                    java_home: self.admitted.java_home(),
                };
                let memory = options.resources.memory;
                match symbolic::check_run(
                    (apalache_tools, options.kept),
                    memory,
                    formal,
                    model,
                    symbolic_run,
                    run,
                    length,
                )? {
                    None => (report.out)(&format!(
                        "ok   {shown}: holds within {length} steps, as TLC finds"
                    )),
                    Some((why, output)) => {
                        (report.out)(&format!("FAIL {shown}: {why}"));
                        (report.detail)(&apalache_reported(&output, 25));
                        going.outcome.failures.push(format!("{shown}: {why}"));
                    }
                }
            }
        }
        Ok(())
    }
}

/// The pinned Apalache, found once and kept in `found` for the runs after.
fn apalache_found(
    found: &mut Option<PathBuf>,
    pin: &toolchain::ApalachePin,
) -> Result<PathBuf, FormalError> {
    if let Some(tool) = found {
        return Ok(tool.clone());
    }
    let tool = toolchain::admitted_apalache(pin)?;
    *found = Some(tool.clone());
    Ok(tool)
}

/// The steps Apalache searches a symbolic run of `run` to: the depth of the
/// run's search less one ([`symbolic::length_of`]), the depth this judgement
/// recorded of it where it recorded one, which is the one the run now has, else
/// the one the manifest records. None where neither is, which the judge
/// refuses and never guesses. A judgement of the symbolic runs alone
/// (`Units::Symbolic`) searches no run of TLC, so it reads the manifest's.
fn symbolic_length(run: &RunDecl, recorded: &[(String, Measured)]) -> Option<u32> {
    recorded
        .iter()
        .find(|(config, _)| *config == run.config)
        .and_then(|(_, measured)| measured.depth)
        .or_else(|| run.recorded_depth())
        .and_then(symbolic::length_of)
}

/// What TLC's complete search of a holding run measured, which `--record`
/// writes into the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measured {
    /// The distinct states it found.
    pub states: u64,
    /// The depth of the search, of a run a symbolic run names alone.
    pub depth: Option<u64>,
}

/// `text` with the distinct states of each named holding run, and the depth of
/// its search where it measured one, set to what TLC measured, and nothing else
/// of it moved: each is replaced where the run records it, the count written
/// after its `"expect": "holds"` and the depth after its count where it
/// records none.
/// What is written is read back and must be the manifest with those measures.
pub fn record_counts(text: &str, counts: &[(String, Measured)]) -> Result<String, String> {
    let mut written = text.to_string();
    let mut expected: Value =
        serde_json::from_str(text).map_err(|e| format!("not a models manifest: {e}"))?;
    for (config, measured) in counts {
        set_run_measured(&mut expected, config, *measured);
        // A configuration may be named by a run and by an inductive run; the
        // count is the run's, and the one place whose edit leaves exactly that
        // manifest is where it goes.
        let key = format!("\"config\": \"{config}\"");
        let places: Vec<usize> = written.match_indices(&key).map(|(at, _)| at).collect();
        if places.is_empty() {
            return Err(format!("{config}: named nowhere in the manifest's text"));
        }
        let fitting: Vec<String> = places
            .iter()
            .filter_map(|at| with_measured(&written, *at, *measured).ok())
            .filter(|edited| {
                serde_json::from_str::<Value>(edited).is_ok_and(|read| read == expected)
            })
            .collect();
        written = match <[String; 1]>::try_from(fitting) {
            Ok([edited]) => edited,
            Err(fitting) => {
                return Err(format!(
                    "{config}: {} places of its {} in the manifest's text take its count",
                    fitting.len(),
                    places.len()
                ))
            }
        };
    }
    Ok(written)
}

/// `manifest` with the distinct states of every holding run of `config`, and
/// the depth where one was measured, set to `measured`.
fn set_run_measured(manifest: &mut Value, config: &str, measured: Measured) {
    let runs = manifest["models"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .flat_map(|model| model["runs"].as_array_mut().into_iter().flatten());
    for run in runs {
        if run["config"] == config {
            run["states"] = Value::from(measured.states);
            if let Some(depth) = measured.depth {
                run["depth"] = Value::from(depth);
            }
        }
    }
}

/// `text` with the count of the run object whose `"config"` key is at byte
/// `at`, and its depth where one was measured, set to `measured`: the count
/// written after its `"expect": "holds"`, and the depth after the count, where
/// it records none.
fn with_measured(text: &str, at: usize, measured: Measured) -> Result<String, String> {
    let counted = with_field(text, at, "states", measured.states, "\"expect\": \"holds\"")?;
    match measured.depth {
        Some(depth) => with_field(&counted, at, "depth", depth, "\"states\": "),
        None => Ok(counted),
    }
}

/// `text` with the field `key` of the run object whose `"config"` key is at
/// byte `at` set to `value`: replaced where it records one, and written on a
/// line of its own after the field `after` begins, and the digits after it,
/// where it records none.
fn with_field(text: &str, at: usize, key: &str, value: u64, after: &str) -> Result<String, String> {
    let mut written = text.to_string();
    let end = written[at..]
        .find('}')
        .map(|end| at + end)
        .ok_or_else(|| "its run does not close".to_string())?;
    let object = &written[at..end];
    let field = format!("\"{key}\": ");
    if let Some(found) = object.find(&field) {
        let digits_at = at + found + field.len();
        let digits = written[digits_at..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        written.replace_range(digits_at..digits_at + digits, &value.to_string());
    } else {
        let anchor = object
            .find(after)
            .ok_or_else(|| format!("{key} is written only after {after}"))?;
        let anchor_at = at + anchor;
        let line_start = written[..anchor_at].rfind('\n').map_or(0, |n| n + 1);
        let indent = written[line_start..anchor_at].to_string();
        let anchor_end = anchor_at + after.len();
        let digits = written[anchor_end..]
            .chars()
            .take_while(char::is_ascii_digit)
            .count();
        written.insert_str(anchor_end + digits, &format!(",\n{indent}{field}{value}"));
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::tlc::said;
    use crate::formal::tlc::tests::labelled_bytes;
    use serde_json::json;

    /// The checks that judge a model are judged here, with no TLC.
    struct Fixture {
        dir: crate::formal::WorkDir,
    }

    impl Fixture {
        fn new() -> Self {
            let fixture = Self {
                dir: crate::formal::WorkDir::new("test-models").expect("a working directory"),
            };
            fixture.put("M.tla", "");
            fixture.write("M.cfg", &[("Part", "TRUE")]);
            fixture.write("M_without_part.cfg", &[("Part", "FALSE")]);
            fixture
        }

        fn formal(&self) -> &Path {
            self.dir.path()
        }

        fn put(&self, name: &str, text: &str) {
            std::fs::write(self.formal().join(name), text).expect("written");
        }

        fn append(&self, name: &str, text: &str) {
            let before = read(&self.formal().join(name));
            self.put(name, &format!("{before}{text}"));
        }

        fn write(&self, name: &str, constants: &[(&str, &str)]) {
            let body: Vec<String> = constants
                .iter()
                .map(|(k, v)| format!("    {k} = {v}"))
                .collect();
            self.put(
                name,
                &format!(
                    "SPECIFICATION Spec\nCONSTANTS\n{}\nINVARIANTS\n    Safe\n",
                    body.join("\n")
                ),
            );
        }

        fn manifest(&self) -> Value {
            json!({"v": 1, "models": [{
                "module": "M", "parts": {"Part": "TRUE"}, "no_progress": "a model of one step",
                "runs": [
                    {"config": "M.cfg", "expect": "holds", "states": 7},
                    {"config": "M_without_part.cfg", "expect": "violates", "invariant": "Safe", "without": "Part"},
                ],
            }]})
        }

        fn declared(&self, manifest: &Value) -> Vec<String> {
            self.declared_importing(manifest, &Imported::default())
        }

        fn declared_importing(&self, manifest: &Value, imported: &Imported) -> Vec<String> {
            self.declared_as(manifest, imported, Records::Read)
        }

        fn declared_as(
            &self,
            manifest: &Value,
            imported: &Imported,
            records: Records,
        ) -> Vec<String> {
            declared(
                &serde_json::from_value(manifest.clone()).expect("a manifest"),
                self.formal(),
                imported,
                records,
            )
        }

        fn finds(&self, manifest: &Value, needle: &str) -> bool {
            self.declared(manifest)
                .iter()
                .any(|problem| problem.contains(needle))
        }

        fn promising(&self) -> Value {
            let mut manifest = self.manifest();
            manifest["models"][0]["promise"] = json!("Refines");
            manifest["models"][0]["refines"] = json!("S");
            manifest["models"]
                .as_array_mut()
                .expect("models")
                .push(json!({"module": "S", "abstract": true, "runs": []}));
            self.put("S.tla", "");
            self.append("M.cfg", "PROPERTIES\n    Refines\n");
            manifest["models"][0]["runs"][1]["promise"] = json!("broken");
            manifest
        }

        /// A model of one part and two runs, as M is, its files written
        /// beside the manifest.
        fn model(&self, module: &str) -> Value {
            self.put(&format!("{module}.tla"), "");
            self.write(&format!("{module}.cfg"), &[("Gate", "TRUE")]);
            self.write(&format!("{module}_without_gate.cfg"), &[("Gate", "FALSE")]);
            json!({
                "module": module, "parts": {"Gate": "TRUE"}, "no_progress": "a model of one step",
                "runs": [
                    {"config": format!("{module}.cfg"), "expect": "holds", "states": 7},
                    {
                        "config": format!("{module}_without_gate.cfg"), "expect": "violates",
                        "invariant": "Safe", "without": "Gate",
                    },
                ],
            })
        }

        /// The promising manifest with S a model with runs of its own, as
        /// [`Fixture::model`] writes one, in place of the abstract module.
        fn refining_a_model(&self) -> Value {
            let mut manifest = self.promising();
            manifest["models"][1] = self.model("S");
            manifest
        }

        /// The model at `index` of `manifest`, as [`Fixture::model`] wrote
        /// it, made to refine `refines`: its holding run checks the promise
        /// and its other run breaks it.
        fn refine(&self, manifest: &mut Value, index: usize, refines: &str) {
            let model = &mut manifest["models"][index];
            let config = model["runs"][0]["config"]
                .as_str()
                .expect("a configuration")
                .to_string();
            model["promise"] = json!("Refines");
            model["refines"] = json!(refines);
            model["runs"][1]["promise"] = json!("broken");
            self.append(&config, "PROPERTIES\n    Refines\n");
        }

        fn progressing(&self) -> Value {
            let mut manifest = self.manifest();
            manifest["models"][0]["progress"] = json!(["Ends"]);
            manifest["models"][0]
                .as_object_mut()
                .expect("model")
                .remove("no_progress");
            self.append("M.cfg", "PROPERTIES\n    Ends\n");
            self.put(
                "M_unfair.cfg",
                "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\nPROPERTIES\n    Ends\n",
            );
            manifest["models"][0]["runs"].as_array_mut().expect("runs").push(
                json!({"config": "M_unfair.cfg", "expect": "violates", "property": "Ends", "against": "fairness"}),
            );
            manifest
        }
    }

    fn run(value: Value) -> RunDecl {
        serde_json::from_value(value).expect("a run")
    }

    /// The declaration of this repository's own models, read as a judgement
    /// reads it before its first run, with no tool of a judge: every problem
    /// of it is said at once, where a run of the models is minutes away and is
    /// refused for the first commit that has one. Turns red if
    /// docs/formal/models.json, a module or a configuration beside it says
    /// what the judge refuses.
    // judged-after-derivation: regen-trees
    #[test]
    fn this_repositorys_models_are_declared_as_the_judge_reads_them() {
        let manifest = Path::new(crate::PACKAGE_DIR).join("../docs/formal/models.json");
        let mut said = Vec::new();
        let opened = opened(
            &manifest,
            &mut Report {
                out: &mut |line| said.push(line.to_string()),
                detail: &mut |_| {},
            },
        );
        let opened = opened.unwrap_or_else(|error| panic!("{error}\n{}", said.join("\n")));
        let problems = declared(
            &opened.manifest,
            &opened.formal,
            &opened.imported,
            Records::Read,
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// A lane that keeps its runs (docs/adr/0250), over the fixture's manifest
    /// and a program in TLC's place that answers each configuration from a
    /// file and says each time it was started.
    #[cfg(unix)]
    struct Lane {
        fixture: Fixture,
        manifest: Value,
        /// The program, what it answers and what it was started with.
        tool: crate::formal::WorkDir,
        kept: crate::formal::WorkDir,
    }

    #[cfg(unix)]
    impl Lane {
        const HOLDING: &'static str = "M.cfg";
        const VIOLATING: &'static str = "M_without_part.cfg";

        fn new() -> Self {
            use std::os::unix::fs::PermissionsExt;
            let fixture = Fixture::new();
            let lane = Self {
                manifest: fixture.manifest(),
                fixture,
                tool: crate::formal::WorkDir::new("test-lane-tool").expect("a directory"),
                kept: crate::formal::WorkDir::new("test-lane-kept").expect("a directory"),
            };
            let at = lane.tool.path().display();
            let program = lane.program();
            std::fs::write(
                &program,
                format!(
                    "#!/bin/sh\necho \"$*\" >>'{at}/started'\n\
                     while [ $# -gt 1 ]; do [ \"$1\" = -config ] && config=$2; shift; done\n\
                     cat \"{at}/$config\"\nexit \"$(cat \"{at}/$config.status\")\"\n"
                ),
            )
            .expect("written");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755))
                .expect("made executable");
            lane.answers(Self::HOLDING, tlc::HOLDS, &said::held(9, 7));
            lane.answers(
                Self::VIOLATING,
                tlc::SAFETY,
                &said::invariant_violated("Safe"),
            );
            lane
        }

        fn program(&self) -> PathBuf {
            self.tool.path().join("java")
        }

        /// What the program answers `config` with from here on.
        fn answers(&self, config: &str, status: i32, output: &str) {
            let at = self.tool.path();
            std::fs::write(at.join(config), output).expect("written");
            std::fs::write(at.join(format!("{config}.status")), status.to_string())
                .expect("written");
        }

        /// The arguments of each start of the program.
        fn started(&self) -> Vec<String> {
            read(&self.tool.path().join("started"))
                .lines()
                .map(str::to_string)
                .collect()
        }

        /// A judgement of every unit by the runs kept: it plans, or, at the
        /// run `run` of the lane, makes what is missing; and what it said.
        fn judge(&self, run: Option<&str>) -> (Result<Judged, FormalError>, String) {
            let made_at = run.map(|run| {
                kept_runs::made_at_spec(&format!("{run},0123456789abcdef,2026-12-27"))
                    .expect("a run of the lane")
            });
            let kept = KeptRuns::at(self.kept.path(), made_at).expect("the runs kept");
            let options = Options {
                only: None,
                shard: None,
                named: &[],
                units: Units::Runs,
                resources: tlc::Resources {
                    workers: NonZeroUsize::new(4).expect("4 is not 0"),
                    memory: tlc::Memory::of_total(4096),
                },
                jobs: Jobs::Count(NonZeroUsize::MIN),
                record: false,
                kept: Some(&kept),
            };
            let manifest: Manifest =
                serde_json::from_value(self.manifest.clone()).expect("a manifest");
            let units = units::units_of(&manifest, Units::Runs);
            let taken: Vec<&Unit> = units.iter().collect();
            let sources = Sources::read(self.fixture.formal(), &Imported::default());
            let accounts: Vec<UnitReads<'_>> =
                taken.iter().map(|unit| sources.reads(unit)).collect();
            let admitted = tlc::Admitted::as_the_program(self.program());
            let pins = toolchain::pinned();
            let judging = Judging {
                manifest: &manifest,
                options: &options,
                admitted: &admitted,
                apalache: &pins.apalache,
                runs: taken.len(),
            };
            let mut lines = Vec::new();
            let judged = judging.all(
                &taken,
                &accounts,
                &mut Report {
                    out: &mut |line| lines.push(line.to_string()),
                    detail: &mut |_| {},
                },
            );
            (judged, lines.join("\n"))
        }

        /// What a judgement left in its list `list`.
        fn list(&self, list: &str) -> String {
            read(&self.kept.path().join(list))
        }

        /// Move what a part made to `place`, the store or the runs a plan has
        /// made again.
        fn join(&self, place: &str) -> usize {
            let into = self.kept.path().join(place);
            std::fs::create_dir_all(&into).expect("a directory");
            let records = files_with(&self.kept.path().join("made"), "json");
            for record in &records {
                std::fs::copy(record, into.join(record.file_name().expect("a name")))
                    .expect("copied");
            }
            records.len()
        }
    }

    /// Turns red if a judgement that plans starts a checker or names no unit
    /// it lacks a run of; if one that makes them does not keep them; if the
    /// next one makes one again, or reads one without the run of the lane it
    /// is from; if a run that is to violate is made by more than one worker,
    /// or one that is to hold by one; or if a module that moved leaves its runs
    /// answered.
    #[cfg(unix)]
    #[test]
    fn a_run_is_made_once_for_what_it_reads_and_read_with_the_run_it_is_from() {
        let lane = Lane::new();
        let missing = "- M/M.cfg\n- M/M_without_part.cfg\n";
        let (plan, said) = lane.judge(None);
        let plan = plan.expect("a plan");
        assert_eq!((plan.missing, plan.runs), (2, 0), "{said}");
        assert!(plan.failures.is_empty(), "{said}");
        assert_eq!(lane.list("plan/missing"), missing);
        assert_eq!(lane.list("plan/read"), "");
        assert_eq!(lane.started(), Vec::<String>::new());

        let (part, said) = lane.judge(Some("7"));
        let part = part.expect("a part");
        assert_eq!((part.missing, part.runs), (0, 2), "{said}");
        assert!(part.failures.is_empty(), "{said}");
        assert_eq!(lane.list("made/judged"), missing);
        assert_eq!(lane.list("made/named"), lane.list("plan/named"));
        let started = lane.started();
        assert_eq!(started.len(), 2, "{started:?}");
        assert!(started[0].contains("-workers 4 "), "{started:?}");
        assert!(started[1].contains("-workers 1 "), "{started:?}");
        assert_eq!(lane.join("store"), 2);

        let (next, said) = lane.judge(None);
        let next = next.expect("a judgement");
        assert_eq!((next.missing, next.runs), (0, 2), "{said}");
        assert!(next.failures.is_empty(), "{said}");
        for from in [
            "M/M.cfg: module M, configuration M.cfg: read, it was made at run 7, 0123456789, \
             2026-12-27",
            "M/M_without_part.cfg: module M, configuration M_without_part.cfg: read, it was made \
             at run 7, 0123456789, 2026-12-27",
        ] {
            assert!(said.lines().any(|line| line == from), "{said}");
        }
        assert_eq!(lane.list("plan/read"), lane.list("plan/named"));
        assert_eq!(lane.started().len(), 2, "a checker was started");

        lane.fixture.append("M.tla", "\\* moved\n");
        let (moved, said) = lane.judge(None);
        assert_eq!(moved.expect("a plan").missing, 2, "{said}");
    }

    /// Turns red if a kept output is taken for its verdict: the judge of the
    /// day asks another count of states and another invariant of runs it does
    /// not make, and must find both wrong.
    #[cfg(unix)]
    #[test]
    fn a_kept_output_is_judged_by_the_judge_of_the_day() {
        let mut lane = Lane::new();
        lane.judge(Some("7")).0.expect("a part");
        lane.join("store");
        lane.manifest["models"][0]["runs"][0]["states"] = json!(8);
        lane.manifest["models"][0]["runs"][1]["invariant"] = json!("Other");
        let (judged, said) = lane.judge(None);
        assert_eq!(
            judged.expect("a judgement").failures,
            [
                "M.cfg: 7 distinct states, and the manifest records 8",
                "M_without_part.cfg: expected a violation of Other, and TLC found [\"Safe\"]",
            ],
            "{said}"
        );
        assert_eq!(lane.started().len(), 2, "a checker was started");
    }

    /// Turns red if a run the plan has made again is read of its record, or if
    /// one that answers otherwise is not a failure that names both answers, or
    /// leaves no word for the join to drop the store by.
    #[cfg(unix)]
    #[test]
    fn a_run_made_again_is_held_to_its_record() {
        let mut lane = Lane::new();
        lane.judge(Some("7")).0.expect("a part");
        lane.join("store");
        lane.join("plan/again");
        let (same, said) = lane.judge(Some("8"));
        assert!(same.expect("a part").failures.is_empty(), "{said}");
        assert_eq!(lane.started().len(), 4, "both are made again");
        assert_eq!(lane.list("made/unsound.json"), "");

        lane.answers(Lane::HOLDING, tlc::HOLDS, &said::held(9, 8));
        lane.manifest["models"][0]["runs"][0]["states"] = json!(8);
        let (other, said) = lane.judge(Some("9"));
        let failures = other.expect("a part").failures;
        assert_eq!(failures.len(), 1, "{said}");
        assert!(
            failures[0].contains("run 7, 2026-12-27 ended with 0 and said \"7 distinct states\"")
                && failures[0].contains("run 9 ended with 0 and said \"8 distinct states\""),
            "{failures:?}"
        );
        assert!(lane.list("made/unsound.json").contains("8 distinct states"));
    }

    /// Turns red if a run that ended with no answer keeps the units behind it
    /// from being judged, is kept, or lets the judgement pass.
    #[cfg(unix)]
    #[test]
    fn a_run_that_ends_with_no_answer_leaves_the_ones_behind_it_judged() {
        let lane = Lane::new();
        lane.answers(Lane::HOLDING, 1, "java.lang.OutOfMemoryError\n");
        let (judged, said) = lane.judge(Some("7"));
        assert!(
            matches!(judged, Err(FormalError::OutOfMemory { .. })),
            "{said}"
        );
        assert!(said.contains("M/M.cfg: not judged: "), "{said}");
        assert!(said.contains("ok   M_without_part.cfg: violates"), "{said}");
        assert_eq!(lane.list("made/judged"), "- M/M_without_part.cfg\n");
        assert_eq!(lane.join("store"), 1);
    }

    /// A judgement that writes the records (`--record`) answers a run that
    /// records no count, and nothing else. Turns red if such a judgement
    /// refuses the record it writes, or lets through a problem no record
    /// answers, or one that reads the records lets an absent count through.
    #[test]
    fn a_judgement_that_writes_the_records_refuses_every_other_problem() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["runs"][0]
            .as_object_mut()
            .expect("a run")
            .remove("states");
        assert_eq!(
            f.declared_as(&manifest, &Imported::default(), Records::Read),
            ["M.cfg: a run that holds records its distinct states"]
        );
        assert_eq!(
            f.declared_as(&manifest, &Imported::default(), Records::Written),
            Vec::<String>::new()
        );
        manifest["models"][0]["stray"] = json!(1);
        assert_eq!(
            f.declared_as(&manifest, &Imported::default(), Records::Written),
            ["M: unknown keys ['stray']"]
        );
    }

    /// A module of the semantics (`document_model::SEMANTICS_MODULES`) is the
    /// judge's, staged into every run, so it needs no declaration beside the
    /// manifest; any other module still does. Turns red if the semantics must
    /// be declared, or the exemption reaches a module that is not of it.
    #[test]
    fn a_module_of_the_semantics_needs_no_declaration() {
        let f = Fixture::new();
        for (module, text) in SEMANTICS_MODULES {
            f.put(&format!("{module}.tla"), text);
        }
        assert_eq!(f.declared(&f.manifest()), Vec::<String>::new());
        f.put("Stray.tla", "");
        assert_eq!(
            f.declared(&f.manifest()),
            ["Stray.tla: a module the manifest does not declare"]
        );
    }

    /// A run of a generated model may state its events from outside, each one
    /// the model knows, in place of the configuration. Turns red if `outside`
    /// is not read, a name the model does not know or a configuration that
    /// gives Outside too passes, or a known name is refused.
    #[test]
    fn a_run_states_events_from_outside_the_model_knows() {
        let f = Fixture::new();
        f.put(
            "M.tla",
            "---- MODULE M ----\nDocTransitions == <<\n    Transition(\"a\", {<<\"go\">>}, NoCond, <<\"b\">>, NoContent)\n>>\nDocEventTags == {\"Ev_\", \"Ev_go\"}\n====\n",
        );
        let mut manifest = f.manifest();
        manifest["models"][0]["runs"][0]["outside"] = json!(["go"]);
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        manifest["models"][0]["runs"][0]["outside"] = json!(["nope"]);
        assert_eq!(
            f.declared(&manifest),
            [
                "M.cfg: the event \"nope\" from outside is no event M knows: no transition of it \
              is selected by it"
            ]
        );
        manifest["models"][0]["runs"][0]["outside"] = json!(["go"]);
        f.write("M.cfg", &[("Part", "TRUE"), ("Outside", "{}")]);
        assert!(f.finds(&manifest, "M.cfg: M.cfg gives Outside"));
    }

    /// The judge supplies the semantics to every run, so a manifest may
    /// declare a module of it as what a model refines with no copy beside it,
    /// and a copy there must be the judge's. Turns red if a consumer must
    /// carry a copy, or one that differs passes.
    #[test]
    fn the_semantics_is_the_judges_and_a_copy_must_be_it() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["promise"] = json!("Refines");
        manifest["models"][0]["refines"] = json!("AppendixD");
        manifest["models"][0]["runs"][1]["promise"] = json!("broken");
        manifest["models"]
            .as_array_mut()
            .expect("models")
            .push(json!({"module": "AppendixD", "abstract": true, "runs": []}));
        f.append("M.cfg", "PROPERTIES\n    Refines\n");
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        f.put("AppendixD.tla", "---- MODULE AppendixD ----\n====\n");
        assert_eq!(
            f.declared(&manifest),
            [
                "AppendixD.tla is not the semantics this judge carries; remove it, the judge \
              supplies it"
            ]
        );
    }

    /// The fixture's manifest with an inductive invariant of Safe, which holds
    /// at M.cfg and whose step fails without the part.
    fn inductive_manifest(f: &Fixture) -> Value {
        let mut manifest = f.manifest();
        manifest["models"][0]["inductive"] = json!([{
            "invariant": "Ind", "implies": ["Safe"],
            "runs": [
                {"config": "M.cfg", "expect": "holds"},
                {"config": "M_without_part.cfg", "expect": "violates", "obligation": "step", "without": "Part"},
            ],
        }]);
        manifest
    }

    #[test]
    fn an_inductive_invariant_that_holds_and_can_fail_is_clean() {
        let f = Fixture::new();
        assert_eq!(f.declared(&inductive_manifest(&f)), Vec::<String>::new());
    }

    #[test]
    fn an_inductive_invariant_no_run_shows_to_fail_is_found() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["runs"]
            .as_array_mut()
            .expect("runs")
            .pop();
        assert!(f.finds(&manifest, "M: inductive Ind: no run shows that it can fail"));
    }

    #[test]
    fn an_inductive_invariant_no_run_holds_is_found() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["runs"]
            .as_array_mut()
            .expect("runs")
            .remove(0);
        assert!(f.finds(&manifest, "M: inductive Ind: no run says it holds"));
    }

    #[test]
    fn an_inductive_invariant_of_a_theorem_no_holding_run_checks_is_found() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["implies"] = json!(["Other"]);
        assert!(f.finds(&manifest, "implies Other, which no holding run of M checks"));
        manifest["models"][0]["inductive"][0]["implies"] = json!([]);
        assert!(f.finds(&manifest, "implies nothing"));
    }

    #[test]
    fn an_inductive_violation_must_name_its_obligation_and_its_part() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["runs"][1]["obligation"] = json!("induction");
        assert!(f.finds(&manifest, "names the obligation that fails"));
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["runs"][1]
            .as_object_mut()
            .expect("run")
            .remove("without");
        assert!(f.finds(&manifest, "says either what part it takes out"));
        assert!(f.finds(&manifest, "takes out ['Part'] without saying so"));
    }

    #[test]
    fn an_inductive_run_that_holds_with_a_part_out_is_found() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["runs"][0]["config"] = json!("M_without_part.cfg");
        assert!(f.finds(
            &manifest,
            "M_without_part.cfg [Ind]: holds, with ['Part'] taken out"
        ));
        assert!(f.finds(&manifest, "M_without_part.cfg [Ind]: declared twice"));
    }

    #[test]
    fn an_unknown_key_or_name_of_an_inductive_invariant_is_found() {
        let f = Fixture::new();
        let mut manifest = inductive_manifest(&f);
        manifest["models"][0]["inductive"][0]["owner"] = json!("x");
        manifest["models"][0]["inductive"][0]["runs"][0]["note"] = json!("x");
        manifest["models"][0]["inductive"][0]["types"] = json!("Typed, Other");
        assert!(f.finds(&manifest, "M: inductive Ind: unknown keys ['owner']"));
        assert!(f.finds(&manifest, "M.cfg [Ind]: unknown keys ['note']"));
        assert!(f.finds(&manifest, "is no name of an operator"));
    }

    #[test]
    fn a_configuration_only_an_inductive_run_names_is_declared() {
        let f = Fixture::new();
        f.write("M_symbolic.cfg", &[("Part", "TRUE")]);
        let mut manifest = inductive_manifest(&f);
        assert!(f.finds(
            &manifest,
            "M_symbolic.cfg: a configuration the manifest does not declare"
        ));
        manifest["models"][0]["inductive"][0]["runs"][0]["config"] = json!("M_symbolic.cfg");
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    /// A module and a configuration a symbolic run names in place of a run's
    /// are declared by being named (docs/adr/0156, D17). Turns red if either
    /// is found undeclared once named, or passes unnamed.
    #[test]
    fn a_module_and_a_configuration_a_symbolic_run_names_are_declared() {
        let f = Fixture::new();
        f.put("MFlat.tla", "");
        f.write("MFlat.cfg", &[("Part", "TRUE")]);
        let mut manifest = f.manifest();
        assert!(f.finds(
            &manifest,
            "MFlat.cfg: a configuration the manifest does not declare"
        ));
        assert!(f.finds(
            &manifest,
            "MFlat.tla: a module the manifest does not declare"
        ));
        manifest["models"][0]["symbolic"] =
            json!([{"run": "M.cfg", "module": "MFlat", "config": "MFlat.cfg"}]);
        // The run a symbolic run names records the depth that bounds it.
        manifest["models"][0]["runs"][0]["depth"] = json!(4);
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    /// A module a declared module reads, by EXTENDS or INSTANCE, is declared
    /// by it: the assumptions module a generated flat module extends needs
    /// no entry of its own (docs/adr/0156, D4), and a module nothing declared
    /// reads still does. Turns red if a module read by a declared one is
    /// found undeclared, or a module no declared one reads passes.
    #[test]
    fn a_module_a_declared_module_reads_is_declared() {
        let f = Fixture::new();
        f.put("M.tla", "---- MODULE M ----\nEXTENDS MAssumptions\n====\n");
        f.put(
            "MAssumptions.tla",
            "---- MODULE MAssumptions ----\nEXTENDS Naturals\nCONSTANT Part\nASSUME Part \\in BOOLEAN\n====\n",
        );
        assert_eq!(f.declared(&f.manifest()), Vec::<String>::new());
        f.put(
            "Stray.tla",
            "---- MODULE Stray ----\nEXTENDS MAssumptions\n====\n",
        );
        assert_eq!(
            f.declared(&f.manifest()),
            ["Stray.tla: a module the manifest does not declare"]
        );
    }

    #[test]
    fn an_abstract_module_with_an_inductive_invariant_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][1]["inductive"] = json!([]);
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        manifest["models"][1]["inductive"] =
            json!([{"invariant": "Ind", "implies": [], "runs": []}]);
        assert!(f.finds(&manifest, "S: an abstract module has no step"));
    }

    /// Turns red if a section of the configuration other than its CONSTANTS,
    /// a start or a step among them, is kept for Apalache, which is given its
    /// start and step by the run alone.
    #[test]
    fn a_symbolic_check_is_fixed_at_the_constants_alone() {
        let text = "\\* a comment\nSPECIFICATION Spec\nCONSTANTS\n    A = 1 \\* the size\n    B = {p1, p2}\n\nINVARIANTS\n    Safe\nCHECK_DEADLOCK FALSE\n";
        assert_eq!(constants_config(text), "CONSTANTS\nA = 1\nB = {p1, p2}\n");
        let stepped = "CONSTANTS\n    A = 1\nINIT TraceInit\nNEXT TraceNext\nALIAS Shown\n";
        assert_eq!(constants_config(stepped), "CONSTANTS\nA = 1\n");
    }

    #[test]
    fn a_module_that_extends_apalache_is_found_and_a_comment_is_not() {
        assert!(extends_apalache(
            "EXTENDS Naturals,\n    Sequences, Apalache\n"
        ));
        assert!(extends_apalache("LOCAL INSTANCE Apalache\n"));
        assert!(!extends_apalache(
            "EXTENDS Naturals\n\\* EXTENDS Apalache\n(* EXTENDS Apalache *)\n"
        ));
        assert!(!extends_apalache("EXTENDS ApalacheLike\n"));
        assert!(extends_apalache("EXTENDS Integers, Variants\n"));
    }

    /// The semantics a run stages read Apalache's values, so a run over a
    /// directory whose own modules extend nothing of Apalache's is given them
    /// too. Turns red if the semantics are left out of the question.
    #[test]
    fn a_run_over_the_semantics_is_given_apalaches_modules() {
        let empty = crate::formal::WorkDir::new("no-modules").expect("a directory");
        assert!(modules_extend_apalache(empty.path()));
    }

    #[test]
    fn a_whole_declaration_is_clean() {
        let f = Fixture::new();
        assert_eq!(f.declared(&f.manifest()), Vec::<String>::new());
    }

    #[test]
    fn a_manifest_of_another_version_is_refused() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["v"] = json!(2);
        assert!(f.finds(&manifest, "of version 2"));
        manifest.as_object_mut().expect("manifest").remove("v");
        assert!(f.finds(&manifest, "of version none"));
    }

    #[test]
    fn a_tool_named_in_the_manifest_is_refused() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["tlc"] = json!({"version": "1.7.4"});
        assert!(f.finds(&manifest, "pinned by the judge"));
    }

    #[test]
    fn what_is_taken_on_trust_is_found() {
        let f = Fixture::new();
        for line in ["<1>1. OMITTED", "AXIOM Good == TRUE"] {
            f.put(
                "M.tla",
                &format!("(* no\nOMITTED step *)\n\\* AXIOM none\n{line}\n"),
            );
            let found: Vec<String> = f
                .declared(&f.manifest())
                .into_iter()
                .filter(|p| p.contains("taken on trust"))
                .collect();
            assert_eq!(found.len(), 1, "{line}");
            assert!(found[0].contains("M.tla:4"), "{found:?}");
        }
    }

    #[test]
    fn a_check_no_run_shows_to_fail_is_found() {
        let f = Fixture::new();
        f.append("M.cfg", "    Always\n");
        assert!(f.finds(&f.manifest(), "checks Always, and no run shows"));
    }

    #[test]
    fn a_property_no_run_shows_to_fail_is_found() {
        let f = Fixture::new();
        f.append("M.cfg", "PROPERTIES\n    Lives\n");
        assert!(f.finds(&f.manifest(), "checks Lives, and no run shows"));
    }

    #[test]
    fn a_configuration_nobody_declared_is_found() {
        let f = Fixture::new();
        f.write("M_stray.cfg", &[("Part", "TRUE")]);
        assert!(f.finds(&f.manifest(), "does not declare"));
    }

    #[test]
    fn a_module_nobody_declared_is_found() {
        let f = Fixture::new();
        f.put("N.tla", "");
        assert!(f.finds(&f.manifest(), "N.tla"));
    }

    #[test]
    fn a_declared_configuration_that_is_not_there_is_found() {
        let f = Fixture::new();
        std::fs::remove_file(f.formal().join("M.cfg")).expect("removed");
        assert!(f.finds(&f.manifest(), "no such file"));
    }

    #[test]
    fn a_part_no_run_takes_out_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["parts"]["Other"] = json!("TRUE");
        assert!(f.finds(&manifest, "no run takes out Other"));
    }

    #[test]
    fn a_run_that_takes_out_nothing_is_found() {
        let f = Fixture::new();
        f.write("M_without_part.cfg", &[("Part", "TRUE")]);
        assert!(f.finds(&f.manifest(), "takes out nothing"));
    }

    #[test]
    fn a_holding_run_with_a_part_out_is_found() {
        let f = Fixture::new();
        f.write("M.cfg", &[("Part", "FALSE")]);
        assert!(f.finds(&f.manifest(), "holds, with"));
    }

    #[test]
    fn a_holding_run_without_a_count_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["runs"][0]
            .as_object_mut()
            .expect("run")
            .remove("states");
        assert!(f.finds(&manifest, "records its distinct states"));
    }

    /// docs/adr/0156, D17: a depth is recorded of a run a symbolic run names,
    /// and of no other. Turns red if a depth on a run no symbolic run reads
    /// passes, holding or violating; or a run a symbolic run names passes
    /// without one; or a whole one does not.
    #[test]
    fn a_depth_is_recorded_only_where_a_symbolic_run_reads_it() {
        let f = Fixture::new();
        assert_eq!(f.declared(&f.manifest()), Vec::<String>::new());
        let unread = "records the depth of its search, which no symbolic run reads";
        let mut manifest = f.manifest();
        manifest["models"][0]["runs"][0]["depth"] = json!(4);
        manifest["models"][0]["runs"][1]["depth"] = json!(2);
        let found = f.declared(&manifest);
        for config in ["M.cfg", "M_without_part.cfg"] {
            assert!(
                found.contains(&format!("{config}: {unread}")),
                "{config}: {found:?}"
            );
        }
        manifest["models"][0]["runs"][1]
            .as_object_mut()
            .expect("run")
            .remove("depth");
        manifest["models"][0]["symbolic"] = json!(["M.cfg"]);
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        manifest["models"][0]["runs"][0]
            .as_object_mut()
            .expect("run")
            .remove("depth");
        assert!(
            f.finds(
                &manifest,
                "M: M.cfg [symbolic]: the run records no depth of its search"
            ),
            "{:?}",
            f.declared(&manifest)
        );
    }

    #[test]
    fn an_unknown_key_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["owner"] = json!("someone");
        manifest["models"][0]["runs"][0]["note"] = json!("x");
        assert!(f.finds(&manifest, "M: unknown keys ['owner']"));
        assert!(f.finds(&manifest, "M.cfg: unknown keys ['note']"));
    }

    #[test]
    fn a_state_space_that_moved_is_found() {
        let holding = run(json!({"config": "M.cfg", "expect": "holds", "states": 7}));
        assert_eq!(judged(&holding, 0, &said::held(9, 7)), None);
        assert!(judged(&holding, 0, &said::held(9, 6)).is_some());
        assert!(judged(&holding, 0, "nothing").is_some());
        assert!(
            judged(
                &holding,
                0,
                "9 states generated, 7 distinct states found, 0 states left on queue."
            )
            .is_some(),
            "a count outside a message of TLC's counts is none"
        );
        let broken = format!(
            "{}{}",
            said::invariant_violated("Safe"),
            said::stats(9, 7, 0)
        );
        assert!(judged(&holding, 12, &broken).is_some());
    }

    /// Turns red if a search of another depth than the one recorded, or a
    /// report with no depth, or a run that records none, passes as the search
    /// a symbolic run's bound rests on, though its count of states did not
    /// move; or the depth recorded is refused.
    #[test]
    fn a_search_whose_depth_moved_is_found() {
        let holding = run(json!({"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4}));
        let searched = |depth: u64| format!("{}{}", said::held(9, 7), said::depth(depth));
        assert_eq!(depth_judged(&holding, &searched(4)), None);
        assert_eq!(
            depth_judged(&holding, &searched(5)).as_deref(),
            Some("a search of depth 5, and the manifest records 4")
        );
        assert_eq!(
            depth_judged(&holding, &said::held(9, 7)).as_deref(),
            Some("TLC reported no depth of its search")
        );
        let unrecorded = run(json!({"config": "M.cfg", "expect": "holds", "states": 7}));
        assert_eq!(
            depth_judged(&unrecorded, &searched(5)).as_deref(),
            Some("a search of depth 5, and the manifest records none")
        );
    }

    /// Turns red if the run whose depth bounds a symbolic run is searched by
    /// the judge's workers, whose search reports a depth that is only an upper
    /// bound and moves with them, or another run loses the judge's count.
    #[test]
    fn a_run_whose_depth_bounds_a_symbolic_run_is_searched_by_one_worker() {
        let model: Model = serde_json::from_value(json!({"module": "M", "symbolic": ["M.cfg"],
            "runs": [
                {"config": "M.cfg", "expect": "holds", "states": 7, "depth": 4},
                {"config": "N.cfg", "expect": "holds", "states": 7}]}))
        .expect("a model");
        let given = tlc::Resources {
            workers: NonZeroUsize::new(4).expect("4 is not 0"),
            memory: tlc::Memory::of_total(4096),
        };
        let arguments = |run: &RunDecl| -> Vec<String> {
            let staged = tlc::Run {
                tools: tlc::Tools {
                    java: Path::new("/opt/jre/bin/java"),
                    jar: Path::new("tla2tools.jar"),
                    library: None,
                },
                sources: Path::new("."),
                module: "M",
                config_name: &run.config,
                config_text: "",
                extra: &[],
                resources: run_resources(&model, run, given),
                graph: tlc::Graph::Unasked,
            };
            tlc::java_command(&staged, Path::new("."))
                .expect("a command")
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let after = |args: &[String], flag: &str| {
            args.iter()
                .position(|arg| arg == flag)
                .and_then(|at| args.get(at + 1))
                .cloned()
        };
        let bounding = arguments(&model.runs[0]);
        assert_eq!(
            after(&bounding, "-workers").as_deref(),
            Some("1"),
            "{bounding:?}"
        );
        assert!(
            bounding
                .iter()
                .any(|arg| arg == "-XX:ActiveProcessorCount=1"),
            "{bounding:?}"
        );
        let other = arguments(&model.runs[1]);
        assert_eq!(after(&other, "-workers").as_deref(), Some("4"), "{other:?}");
        assert!(
            other.iter().any(|arg| arg == "-XX:ActiveProcessorCount=4"),
            "{other:?}"
        );
        assert_eq!(
            run_resources(&model, &model.runs[0], given).memory,
            given.memory
        );
    }

    #[test]
    fn an_abstract_module_nothing_refines_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        f.put("S.tla", "");
        manifest["models"]
            .as_array_mut()
            .expect("models")
            .push(json!({"module": "S", "abstract": true, "runs": []}));
        assert!(f.finds(&manifest, "nothing refines"));
    }

    /// Turns red if what a model refines need not be a module of the manifest.
    #[test]
    fn a_promise_that_refines_no_declared_module_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][0]["refines"] = json!("Nobody");
        assert!(f.finds(
            &manifest,
            "M: refines Nobody, which the manifest does not declare or import"
        ));
    }

    /// An import of `module`, as [`imports::resolve`] gives it: one model
    /// with the part `Bound`, its text brought (docs/adr/0220).
    fn imported_model(module: &str) -> Imported {
        Imported {
            imports: vec![imports::Resolved {
                manifest: "../service/models.json".to_string(),
                models: vec![serde_json::from_value(
                    json!({"module": module, "parts": {"Bound": "TRUE"}}),
                )
                .expect("a model")],
                files: BTreeMap::from([(
                    format!("{module}.tla"),
                    imports::Source {
                        path: PathBuf::from(format!("../service/{module}.tla")),
                        text: format!("---- MODULE {module} ----\n====\n"),
                    },
                )]),
                manifests: Vec::new(),
                digest: "a".repeat(64),
                recorded: Some("a".repeat(64)),
            }],
        }
    }

    /// The fixture's manifest with M promising to refine `Svc`, a module
    /// it imports: its holding run checks the promise and its other run
    /// breaks it.
    fn refining_an_import(f: &Fixture) -> Value {
        let mut manifest = f.manifest();
        manifest["models"][0]["promise"] = json!("Refines");
        manifest["models"][0]["refines"] = json!("Svc");
        manifest["models"][0]["runs"][1]["promise"] = json!("broken");
        manifest["imports"] = json!([{
            "manifest": "../service/models.json", "modules": ["Svc"], "sha256": "a".repeat(64),
        }]);
        f.append("M.cfg", "PROPERTIES\n    Refines\n");
        manifest
    }

    /// docs/adr/0220, D2: what a model refines may be a module the manifest
    /// imports. Turns red if the judge asks that it be declared beside the
    /// manifest, or takes it where it is not imported.
    #[test]
    fn a_promise_that_refines_an_imported_module_is_clean() {
        let f = Fixture::new();
        let manifest = refining_an_import(&f);
        assert_eq!(
            f.declared_importing(&manifest, &imported_model("Svc")),
            Vec::<String>::new()
        );
        assert!(f.finds(
            &manifest,
            "M: refines Svc, which the manifest does not declare or import"
        ));
    }

    /// docs/adr/0211, D14, over an import (docs/adr/0220, D2): a holding run
    /// gives no part of an imported model it refines another value than the
    /// one its own manifest keeps it in by. Turns red if the parts of an
    /// imported model are not read.
    #[test]
    fn a_holding_run_that_takes_a_part_out_of_an_imported_model_is_found() {
        let f = Fixture::new();
        f.write("M.cfg", &[("Part", "TRUE"), ("Bound", "FALSE")]);
        let manifest = refining_an_import(&f);
        let found = f.declared_importing(&manifest, &imported_model("Svc"));
        assert_eq!(
            found,
            ["M.cfg: holds, with ['Bound'] taken out of Svc, which M refines"]
        );
    }

    /// docs/adr/0211, D14: what is refined may be a model with runs of its
    /// own. Turns red if the judge asks that it be abstract.
    #[test]
    fn a_promise_that_refines_a_model_with_runs_of_its_own_is_clean() {
        let f = Fixture::new();
        let manifest = f.refining_a_model();
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    /// M refines S, which has runs of its own and refines the abstract T.
    /// Turns red if a model that is refined may not refine.
    #[test]
    fn a_chain_of_refinements_is_clean() {
        let f = Fixture::new();
        let mut manifest = f.refining_a_model();
        f.refine(&mut manifest, 1, "T");
        f.put("T.tla", "");
        manifest["models"]
            .as_array_mut()
            .expect("models")
            .push(json!({"module": "T", "abstract": true, "runs": []}));
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    /// Turns red if the walk along what a model refines does not end at a
    /// circle, or a circle is not named from each model on it.
    #[test]
    fn a_circle_of_refinements_is_found_from_each_model_on_it() {
        let f = Fixture::new();
        let mut manifest = f.refining_a_model();
        f.refine(&mut manifest, 1, "M");
        let found = f.declared(&manifest);
        for circle in [
            "M: refines S, which refines M: a module is not what it refines",
            "S: refines M, which refines S: a module is not what it refines",
        ] {
            assert!(found.iter().any(|problem| problem == circle), "{found:?}");
        }
    }

    #[test]
    fn a_model_that_refines_itself_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][0]["refines"] = json!("M");
        assert!(f.finds(&manifest, "M: refines M: a module is not what it refines"));
    }

    /// A model that only leads into a circle is not on it: the models of the
    /// circle say so, once each. Turns red if the walk does not end there.
    #[test]
    fn a_model_that_leads_into_a_circle_is_not_on_it() {
        let f = Fixture::new();
        let mut manifest = f.refining_a_model();
        f.refine(&mut manifest, 1, "T");
        manifest["models"]
            .as_array_mut()
            .expect("models")
            .push(f.model("T"));
        f.refine(&mut manifest, 2, "S");
        let found = f.declared(&manifest);
        let circles: Vec<&String> = found
            .iter()
            .filter(|problem| problem.contains("is not what it refines"))
            .collect();
        assert_eq!(
            circles,
            [
                "S: refines T, which refines S: a module is not what it refines",
                "T: refines S, which refines T: a module is not what it refines",
            ]
        );
    }

    /// Turns red if an abstract module may have a run now that what is
    /// refined may.
    #[test]
    fn an_abstract_module_with_a_run_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        f.write("S.cfg", &[("Part", "TRUE")]);
        manifest["models"][1]["runs"] =
            json!([{"config": "S.cfg", "expect": "holds", "states": 7}]);
        assert!(f.finds(
            &manifest,
            "S: an abstract module is run by what refines it, not by itself"
        ));
    }

    /// Turns red if a refinement no run checks is taken as declared.
    #[test]
    fn an_abstract_module_that_refines_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][1]["promise"] = json!("Refines");
        manifest["models"][1]["refines"] = json!("T");
        f.put("T.tla", "");
        manifest["models"]
            .as_array_mut()
            .expect("models")
            .push(json!({"module": "T", "abstract": true, "runs": []}));
        assert!(f.finds(
            &manifest,
            "S: an abstract module has no run that checks what it refines"
        ));
    }

    /// A holding run checks the promise of the refined model whole: one that
    /// gives a part of that model another value refines less than it says,
    /// next to it or further along the chain. Turns red if the parts of what
    /// is refined are not read.
    #[test]
    fn a_holding_run_that_takes_a_part_out_of_what_it_refines_is_found() {
        let f = Fixture::new();
        let manifest = f.refining_a_model();
        f.write("M.cfg", &[("Part", "TRUE"), ("Gate", "TRUE")]);
        f.append("M.cfg", "PROPERTIES\n    Refines\n");
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        f.write("M.cfg", &[("Part", "TRUE"), ("Gate", "FALSE")]);
        f.append("M.cfg", "PROPERTIES\n    Refines\n");
        assert_eq!(
            f.declared(&manifest),
            ["M.cfg: holds, with ['Gate'] taken out of S, which M refines"]
        );

        let mut chain = f.refining_a_model();
        f.refine(&mut chain, 1, "T");
        chain["models"]
            .as_array_mut()
            .expect("models")
            .push(f.model("T"));
        chain["models"][2]["parts"] = json!({"Latch": "TRUE"});
        chain["models"][2]["runs"][1]["without"] = json!("Latch");
        f.write("T.cfg", &[("Latch", "TRUE")]);
        f.write("T_without_gate.cfg", &[("Latch", "FALSE")]);
        f.write("S.cfg", &[("Gate", "TRUE"), ("Latch", "TRUE")]);
        f.append("S.cfg", "PROPERTIES\n    Refines\n");
        f.write("M.cfg", &[("Part", "TRUE"), ("Latch", "FALSE")]);
        f.append("M.cfg", "PROPERTIES\n    Refines\n");
        assert_eq!(
            f.declared(&chain),
            ["M.cfg: holds, with ['Latch'] taken out of T, which M refines"]
        );
    }

    #[test]
    fn a_promise_that_is_checked_and_broken_is_clean() {
        let f = Fixture::new();
        let manifest = f.promising();
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    #[test]
    fn a_holding_run_that_does_not_check_the_promise_is_found() {
        let f = Fixture::new();
        let manifest = f.promising();
        f.write("M.cfg", &[("Part", "TRUE")]);
        assert!(f.finds(&manifest, "does not check Refines"));
    }

    #[test]
    fn a_part_taken_out_that_says_nothing_of_the_promise_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][0]["runs"][1]
            .as_object_mut()
            .expect("run")
            .remove("promise");
        assert!(f.finds(&manifest, "broken or kept"));
    }

    #[test]
    fn a_kept_promise_without_a_reason_is_found() {
        let f = Fixture::new();
        let mut manifest = f.promising();
        manifest["models"][0]["runs"][1]["promise"] = json!("kept");
        assert!(f.finds(&manifest, "says why"));
    }

    #[test]
    fn a_progress_that_holds_and_can_fail_is_clean() {
        let f = Fixture::new();
        let manifest = f.progressing();
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
    }

    #[test]
    fn a_progress_that_never_fails_is_found() {
        let f = Fixture::new();
        let mut manifest = f.progressing();
        manifest["models"][0]["runs"]
            .as_array_mut()
            .expect("runs")
            .pop();
        std::fs::remove_file(f.formal().join("M_unfair.cfg")).expect("removed");
        assert!(f.finds(&manifest, "shows Ends fail"));
    }

    #[test]
    fn a_progress_no_run_checks_is_found() {
        let f = Fixture::new();
        let manifest = f.progressing();
        f.write("M.cfg", &[("Part", "TRUE")]);
        assert!(f.finds(&manifest, "says Ends holds"));
    }

    #[test]
    fn a_temporal_property_under_a_constraint_is_found() {
        for section in ["CONSTRAINT", "ACTION_CONSTRAINT", "SYMMETRY", "VIEW"] {
            let f = Fixture::new();
            let manifest = f.progressing();
            f.append("M.cfg", &format!("{section} Small\n"));
            assert!(f.finds(&manifest, "under"), "{section}");
        }
    }

    /// A run may violate one property of several its configuration checks
    /// (docs/adr/0211, D4), and names one it checks. Turns red if a second
    /// property beside the one named is refused, or a property the
    /// configuration does not check passes.
    #[test]
    fn a_violated_property_is_one_its_configuration_checks() {
        let f = Fixture::new();
        let mut manifest = f.progressing();
        f.append("M_unfair.cfg", "    Other\n");
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        manifest["models"][0]["runs"][2]["property"] = json!("Elsewhere");
        assert!(f.finds(
            &manifest,
            "M_unfair.cfg: violates Elsewhere, and does not check it"
        ));
    }

    /// A property a violating run names is judged again alone where its
    /// configuration checks another property beside it, and by its one run
    /// where it checks no other. Turns red if a property among several is
    /// judged by the first run alone, if the only property of a
    /// configuration is run twice, an invariant beside it or none, or if a
    /// run that names an invariant or holds is.
    #[test]
    fn a_property_among_several_is_checked_alone() {
        let violating = run(json!({"config": "c", "expect": "violates", "property": "Ends"}));
        let only = "SPECIFICATION Spec\nPROPERTIES\n    Ends\n";
        let several = "SPECIFICATION Spec\nPROPERTIES\n    Ends\n    Other\n";
        let beside = "SPECIFICATION Spec\nINVARIANTS\n    Safe\nPROPERTIES\n    Ends\n";
        assert_eq!(property_alone(&violating, only), None);
        assert_eq!(property_alone(&violating, several), Some("Ends"));
        assert_eq!(property_alone(&violating, beside), None);
        let invariant = run(json!({"config": "c", "expect": "violates", "invariant": "Safe"}));
        assert_eq!(property_alone(&invariant, several), None);
        let holding = run(json!({"config": "c", "expect": "holds", "states": 7}));
        assert_eq!(property_alone(&holding, several), None);
    }

    /// Checked alone, the property a run names must be violated: a run that
    /// holds says the violation the configuration found is another
    /// property's. Turns red if a property that holds alone passes, a
    /// violation of either kind is refused, or a run that judged nothing
    /// passes.
    #[test]
    fn a_property_checked_alone_must_be_violated() {
        assert_eq!(property_judged("Ends", 13), None);
        assert_eq!(property_judged("Ends", 12), None);
        let held = property_judged("Ends", 0).expect("a property that holds is not violated");
        assert_eq!(
            held,
            "expected a violation of Ends, and checked alone TLC answered 0: the violation is \
             of another property the configuration checks"
        );
        assert_eq!(
            property_judged("Ends", 255).as_deref(),
            Some("expected a violation of Ends, and checked alone TLC answered 255")
        );
    }

    /// A run SANY refused a module of says what SANY said, whatever the run
    /// declares (docs/adr/0211, D5). Turns red if a holding, a violating or
    /// an incomplete run SANY refused is reported by its status alone.
    #[test]
    fn a_run_sany_refused_says_what_sany_said() {
        let output = "Semantic processing of module M\nSemantic errors:\n\n*** Errors: 1\n\n\
                      line 3, col 1 to line 3, col 9 of module M\n\nUnknown operator: `Nope'.\n\n\
                      Starting...\n";
        let said = "SANY refused a module, so TLC checked nothing: Semantic processing of module \
                    M; Semantic errors:; *** Errors: 1; line 3, col 1 to line 3, col 9 of module \
                    M; Unknown operator: `Nope'.";
        for declared in [
            json!({"config": "c", "expect": "holds", "states": 7}),
            json!({"config": "c", "expect": "violates", "invariant": "Safe"}),
            json!({"config": "c", "expect": "violates", "property": "Ends"}),
            json!({
                "config": "c", "expect": "incomplete", "unassigned": "state",
                "mutant": {"breaks": "b", "from": "f", "to": ""}
            }),
        ] {
            assert_eq!(
                judged(&run(declared), tlc::SANY_REFUSED, output).as_deref(),
                Some(said)
            );
        }
    }

    #[test]
    fn a_model_that_states_no_progress_and_gives_no_reason_is_found() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]
            .as_object_mut()
            .expect("model")
            .remove("no_progress");
        assert!(f.finds(&manifest, "why it has none"));
    }

    #[test]
    fn what_is_possible_is_shown_and_can_be_lost() {
        let f = Fixture::new();
        let mut manifest = f.manifest();
        manifest["models"][0]["possible"] = json!(["Reset"]);
        let found = f.declared(&manifest);
        assert!(
            found.iter().any(|p| p.contains("always possible"))
                && found.iter().any(|p| p.contains("lost"))
        );
        manifest["models"][0]["runs"][0]["possible"] = json!("Reset");
        f.write("M_lost.cfg", &[("Part", "FALSE")]);
        manifest["models"][0]["runs"].as_array_mut().expect("runs").push(
            json!({"config": "M_lost.cfg", "expect": "violates", "possible": "Reset", "without": "Part"}),
        );
        assert_eq!(f.declared(&manifest), Vec::<String>::new());
        manifest["models"][0]["runs"][0]["possible"] = json!("Other");
        assert!(f.finds(&manifest, "not declared possible"));
    }

    #[test]
    fn a_graph_is_read_and_its_possibility_decided() {
        let dot = "strict digraph {\n1 [label=\"/\\\\ x = 1\\n/\\\\ sce_holds = FALSE\",style = filled]\n\
                   1 -> 2 [label=\"\",color=\"black\"];\n-2 [label=\"sce_holds = FALSE\"];\n2 [label=\"sce_holds = TRUE\"];\n\
                   1 -> -2 [label=\"\"];\n";
        let (holds, steps) = graph_of(dot).expect("a graph");
        let expected: BTreeMap<String, bool> = [("1", false), ("-2", false), ("2", true)]
            .into_iter()
            .map(|(s, h)| (s.to_string(), h))
            .collect();
        assert_eq!(holds, expected);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(steps, vec![pair("1", "2"), pair("1", "-2")]);
        assert!(!always_possible(&holds, &steps));
        let mut back = steps.clone();
        back.push(pair("-2", "1"));
        assert!(always_possible(&holds, &back));
        let alone: BTreeMap<String, bool> = [("1".to_string(), false)].into_iter().collect();
        assert!(!always_possible(&alone, &[pair("1", "1")]));
        assert!(!always_possible(&BTreeMap::new(), &[]));
        assert!(graph_of("1 [label=\"x = 1\"];").is_err());
    }

    /// Turns red if a module that carries several predicates is written
    /// otherwise than one variable of its own for each, numbered in their
    /// order and given the predicate of the module's variables, if a state's
    /// predicates are read out of order, or if a graph whose states carry
    /// another count of labels than the predicates asked is read.
    #[test]
    fn several_predicates_are_carried_and_read_over_one_graph() {
        let variables = ["a".to_string(), "b".to_string()];
        let module =
            carrying_module_each("MPossible", "M", &variables, &["P", "Q"], ("I", "N", "v"));
        assert_eq!(
            module,
            "---- MODULE MPossible ----\nEXTENDS M\n\
             VARIABLES sce_holds_1, sce_holds_2\n\
             PossibleAt(sce_at_1, sce_at_2) == INSTANCE M WITH a <- sce_at_1, b <- sce_at_2\n\
             PossibleInit ==\n    /\\ I\n\
             \x20   /\\ sce_holds_1 = PossibleAt(a, b)!P\n\
             \x20   /\\ sce_holds_2 = PossibleAt(a, b)!Q\n\
             PossibleNext ==\n    /\\ N\n\
             \x20   /\\ \\E sce_next_1 \\in {a'}, sce_next_2 \\in {b'} :\n\
             \x20       /\\ sce_holds_1' = PossibleAt(sce_next_1, sce_next_2)!P\n\
             \x20       /\\ sce_holds_2' = PossibleAt(sce_next_1, sce_next_2)!Q\n\
             PossibleSpec == PossibleInit /\\ [][PossibleNext]_<<v, sce_holds_1, sce_holds_2>>\n\
             ====\n"
        );
        assert_eq!(
            possible_module("M", &variables[..1], "P"),
            "---- MODULE MPossible ----\nEXTENDS M\n\
             VARIABLES sce_holds\n\
             PossibleAt(sce_at_1) == INSTANCE M WITH a <- sce_at_1\n\
             PossibleInit ==\n    /\\ Init\n    /\\ sce_holds = PossibleAt(a)!P\n\
             PossibleNext ==\n    /\\ Next\n    /\\ \\E sce_next_1 \\in {a'} :\n\
             \x20       /\\ sce_holds' = PossibleAt(sce_next_1)!P\n\
             PossibleSpec == PossibleInit /\\ [][PossibleNext]_<<vars, sce_holds>>\n====\n"
        );
        let two = labelled_bytes(
            2,
            &[(1, [false, true].as_slice()), (2, [true, false].as_slice())],
            &[(1, 2), (2, 1)],
        );
        let read = labelled(two.as_slice(), &[Over::Every, Over::Every]).expect("a graph");
        assert_eq!(
            read,
            Labelled {
                states: 2,
                held: vec![false, false]
            }
        );
        let read = labelled(two.as_slice(), &[Over::Possible, Over::Possible]).expect("a graph");
        assert_eq!(read.held, [true, true]);
        let why = labelled(two.as_slice(), &[Over::Every]).expect_err("refused");
        assert!(why.contains("by 2 variables"), "{why}");
    }

    /// docs/adr/0115, D15, "Labelled by the step": the module the graph is
    /// written of labels each state by variables of its own, each the
    /// predicate of the state's values: no `ALIAS` labels it, a prime
    /// applies to a variable alone, so no predicate is evaluated under one,
    /// where TLC keeps no value it evaluates, and the initial predicate and
    /// the next-state action give each label the same operator of the
    /// variables, of their values in the state and of their values in the
    /// next, these bound first, since SANY refuses an instance's parameter
    /// that stands for a variable a primed expression. Turns red if
    /// `carrying` names an alias, primes a predicate or an operator (`(P)'`,
    /// `PossibleAt(...)'`), gives `PossibleAt` a primed argument, leaves a
    /// variable of the module out of the instance or out of the values a
    /// label is given, so that a label reads a value of the state before, or
    /// gives a label anything but its predicate.
    #[test]
    fn a_carrying_module_labels_a_state_by_its_values_and_primes_variables_alone() {
        let variables: Vec<String> = ["queue", "phase", "x1"]
            .iter()
            .map(|v| v.to_string())
            .collect();
        let predicates = ["HeldFirst", "HeldSecond"];
        let written = [
            carrying_module_each("MPossible", "M", &variables, &predicates, ("I", "N", "v")),
            possible_module("M", &variables, predicates[0]),
        ];
        let labels = [
            vec!["sce_holds_1".to_string(), "sce_holds_2".to_string()],
            vec!["sce_holds".to_string()],
        ];
        let primed = Regex::new(r"([A-Za-z0-9_]*)(\)?)'").expect("a valid expression");
        let arguments = Regex::new(r"PossibleAt\(([^)]*)\)").expect("a valid expression");
        for (module, labels) in written.iter().zip(&labels) {
            assert!(!module.contains("ALIAS"), "an alias in\n{module}");
            for found in primed.captures_iter(module) {
                let name = &found[1];
                assert!(
                    found[2].is_empty()
                        && (variables.iter().any(|v| v == name)
                            || labels.iter().any(|l| l == name)),
                    "a prime of what is no variable: {}'\n{module}",
                    &found[0]
                );
            }
            let instance = "\nPossibleAt(sce_at_1, sce_at_2, sce_at_3) == INSTANCE M WITH \
                            queue <- sce_at_1, phase <- sce_at_2, x1 <- sce_at_3\n";
            assert!(module.contains(instance), "{instance} in\n{module}");
            for (label, predicate) in labels.iter().zip(predicates) {
                let given: Vec<&str> = module
                    .lines()
                    .filter(|line| {
                        line.contains(&format!(" {label} ="))
                            || line.contains(&format!(" {label}' ="))
                    })
                    .collect();
                assert_eq!(
                    given,
                    [
                        format!("    /\\ {label} = PossibleAt(queue, phase, x1)!{predicate}"),
                        format!(
                            "        /\\ {label}' = \
                             PossibleAt(sce_next_1, sce_next_2, sce_next_3)!{predicate}"
                        ),
                    ],
                    "{module}"
                );
            }
            let binding = "\n    /\\ \\E sce_next_1 \\in {queue'}, sce_next_2 \\in {phase'}, \
                           sce_next_3 \\in {x1'} :\n";
            assert!(module.contains(binding), "{binding} in\n{module}");
            for found in arguments.captures_iter(module) {
                assert!(
                    !found[1].contains('\''),
                    "a primed argument of the instance: {}\n{module}",
                    &found[0]
                );
            }
            for line in module.lines() {
                if line.contains("Held") {
                    assert!(
                        line.contains(")!Held"),
                        "a predicate but by the instance: {line}"
                    );
                }
            }
        }
        assert!(
            written[0].contains("VARIABLES sce_holds_1, sce_holds_2\n"),
            "{}",
            written[0]
        );
    }

    /// Turns red if the variables a carrying module gives a value are not
    /// every variable of the module and of each module it extends, from the
    /// modules given and the semantics', or are those of a module it
    /// instantiates, which are its instance's and not the state's.
    #[test]
    fn the_variables_a_label_reads_are_the_module_and_all_it_extends() {
        let base = "---- MODULE Base ----\nVARIABLES a,\n    \\* the second\n    b\n====\n";
        let other = "---- MODULE Other ----\nVARIABLE z\n====\n";
        let top = "---- MODULE Top ----\nEXTENDS Base, Effects\nVARIABLE c\n\
                   O == INSTANCE Other WITH z <- c\n====\n";
        assert_eq!(
            variables_of("Top", [("Base", base), ("Other", other), ("Top", top)]),
            ["a", "b", "c"]
        );
        let staged = crate::formal::WorkDir::new("test-staged-variables").expect("a directory");
        std::fs::write(staged.path().join("Base.tla"), base).expect("written");
        assert_eq!(
            staged_variables(
                "Top",
                staged.path(),
                &[("Top.tla".to_string(), top.to_string())]
            ),
            ["a", "b", "c"]
        );
    }

    /// Turns red if a state's line is read past its label, where TLC writes
    /// the whole state after it as the node's tooltip: a predicate the label
    /// does not say is read from the tooltip, or a value of the tooltip is
    /// taken for the label's. A label is the state as TLC prints it: one
    /// variable as `sce_holds = v`.
    #[test]
    fn a_state_is_read_by_its_label_and_never_by_the_whole_state_after_it() {
        let one = "digraph DiskGraph {\nnode [shape=box,style=rounded]\n\
                   1 [label=\"sce_holds = FALSE\",style = filled]\n\
                   1 -> 2;\n\
                   2 [label=\"sce_holds = TRUE\",tooltip=\"/\\\\ x = \\\"a\\\"\\n/\\\\ sce_holds = FALSE\"];\n\
                   2 -> 1;\n{rank = same; 1;}\n{rank = same; 2;}\n}\n";
        let (holds, steps) = graph_of(one).expect("a graph");
        let expected: BTreeMap<String, bool> = [("1".to_string(), false), ("2".to_string(), true)]
            .into_iter()
            .collect();
        assert_eq!(holds, expected);
        assert!(always_possible(&holds, &steps));
        assert!(graph_of("1 [label=\"x = 1\",tooltip=\"sce_holds = TRUE\"];").is_err());
    }

    /// The labelled graph of three states ([`tlc::Graph::Labelled`]): the
    /// states `1`, `-2` and `3`, the predicates of each as `held` gives
    /// them, and the steps `steps`, each written after the states.
    fn three_states(held: &[[bool; 3]; 3], steps: &[(i64, i64)]) -> Vec<u8> {
        let states: Vec<(i64, &[bool])> = [1, -2, 3]
            .into_iter()
            .zip(held.iter().map(|held| held.as_slice()))
            .collect();
        labelled_bytes(3, &states, steps)
    }

    /// docs/adr/0115, D15, "One search for many checks": turns red if a
    /// predicate asked of every state is said to hold where one state breaks
    /// it, or not where every state holds it, if `AG EF` is read of a
    /// predicate asked of every state or the other way round, if a step that
    /// comes before the states it joins is read otherwise than one after them
    /// (the writer's records come in the order TLC's workers hand them over),
    /// or if a record is read otherwise across the reader's buffer than
    /// within it.
    #[test]
    fn each_predicate_is_decided_over_the_graph_as_it_is_asked() {
        use std::io::BufReader;
        let held = [
            [true, false, true],
            [true, true, false],
            [true, false, false],
        ];
        let round = three_states(&held, &[(1, -2), (-2, 3), (3, 1)]);
        let read = labelled(
            round.as_slice(),
            &[Over::Every, Over::Every, Over::Possible],
        )
        .expect("a graph");
        let expected = Labelled {
            states: 3,
            held: vec![true, false, true],
        };
        assert_eq!(read, expected);
        let narrow = labelled(
            BufReader::with_capacity(3, round.as_slice()),
            &[Over::Every, Over::Every, Over::Possible],
        )
        .expect("a graph");
        assert_eq!(narrow, expected);
        let one_way = three_states(&held, &[(1, -2), (-2, 3)]);
        let read = labelled(
            one_way.as_slice(),
            &[Over::Possible, Over::Possible, Over::Possible],
        )
        .expect("a graph");
        assert_eq!(read.held, [true, false, false]);
        let steps_first = [
            labelled_bytes(3, &[], &[(1, -2), (-2, 3)]),
            three_states(&held, &[])[8..].to_vec(),
        ]
        .concat();
        let read = labelled(
            steps_first.as_slice(),
            &[Over::Possible, Over::Possible, Over::Possible],
        )
        .expect("a graph");
        assert_eq!(read.states, 3);
        assert_eq!(read.held, [true, false, false]);
    }

    /// docs/adr/0115, D9, the amendment of 2026-12-11: `AG (from => EF cond)`
    /// asks only the states where `from` holds to reach one where `cond`
    /// does. The second predicate holds in `-2` alone, the last state `3`
    /// reaches none where it holds, and the first predicate holds in `1` and
    /// `-2`, the third in `3`. Turns red if the states a possibility is asked
    /// from are not read of the predicate it names, if every state is asked
    /// whatever `from` says, or if a place no predicate is at is let pass.
    #[test]
    fn a_possibility_is_asked_only_from_the_states_its_condition_names() {
        let held = [
            [true, false, false],
            [true, true, false],
            [false, false, true],
        ];
        let one_way = three_states(&held, &[(1, -2), (-2, 3)]);
        let asked = |over: &[Over]| labelled(one_way.as_slice(), over).expect("a graph").held;
        assert_eq!(
            asked(&[Over::Every, Over::PossibleFrom(0), Over::Every]),
            [false, true, false]
        );
        assert_eq!(
            asked(&[Over::Every, Over::PossibleFrom(2), Over::Every]),
            [false, false, false]
        );
        assert_eq!(
            asked(&[Over::Every, Over::Possible, Over::Every]),
            [false, false, false]
        );
        assert!(labelled(
            one_way.as_slice(),
            &[Over::Every, Over::PossibleFrom(3), Over::Every]
        )
        .is_err());
    }

    #[test]
    fn a_possibility_judged_against_what_it_says() {
        let holding = run(json!({"config": "c", "expect": "holds", "possible": "P"}));
        let violating = run(json!({"config": "c", "expect": "violates", "possible": "P"}));
        assert_eq!(possible_judged(&holding, true), None);
        assert!(possible_judged(&holding, false).is_some());
        assert_eq!(possible_judged(&violating, false), None);
        assert!(possible_judged(&violating, true).is_some());
    }

    #[test]
    fn a_possible_configuration_keeps_its_constants_alone() {
        let text = "SPECIFICATION Spec\nCHECK_DEADLOCK FALSE\nCONSTANTS\n    A = 1\nINVARIANTS\n    Safe\nPROPERTIES\n    Ends\n";
        assert_eq!(
            possible_config(text),
            "SPECIFICATION PossibleSpec\nCHECK_DEADLOCK FALSE\nCONSTANTS\n    A = 1\n"
        );
    }

    #[test]
    fn a_property_judged_by_its_own_status() {
        let violating = run(json!({"config": "c", "expect": "violates", "property": "Ends"}));
        assert_eq!(judged(&violating, 13, &said::temporal_violated()), None);
        assert_eq!(
            judged(&violating, 13, &said::action_property_violated("Ends")),
            None
        );
        assert!(judged(&violating, 12, &said::invariant_violated("Safe")).is_some());
        assert!(judged(&violating, 0, &said::held(9, 7)).is_some());
    }

    /// A run declared to hold that TLC found violated names the violation as
    /// TLC's message of it says, whatever its wording (TLC 1.8 words an
    /// action property otherwise than 1.7.4). Turns red if the violation is
    /// named of words outside a message, or a message of a violation is not
    /// named.
    #[test]
    fn a_holding_run_found_violated_names_the_message_of_the_violation() {
        let holding = run(json!({"config": "M.cfg", "expect": "holds", "states": 7}));
        let reworded =
            said::action_property_violated("line 4, col 1 to line 4, col 30 of module M");
        assert_eq!(
            judged(&holding, tlc::LIVENESS, &reworded).as_deref(),
            Some(
                "expected no violation, and TLC answered 13 (Action property line 4, col 1 to \
                 line 4, col 30 of module M is violated.)"
            )
        );
        assert_eq!(
            judged(&holding, tlc::LIVENESS, &said::temporal_violated()).as_deref(),
            Some("expected no violation, and TLC answered 13 (Temporal properties were violated.)")
        );
        assert_eq!(
            judged(&holding, tlc::SAFETY, "Error: Invariant Safe is violated.").as_deref(),
            Some("expected no violation, and TLC answered 12 (no violation named)")
        );
    }

    /// Turns red if a promise said broken is judged otherwise than by a
    /// violation TLC answers, of a temporal property or of a conjunct it
    /// checks as an invariant, or one said kept by a run that holds.
    #[test]
    fn a_promise_judged_against_what_it_says() {
        let broken = run(json!({"config": "c", "expect": "violates", "promise": "broken"}));
        let kept = run(json!({"config": "c", "expect": "violates", "promise": "kept"}));
        assert_eq!(promise_judged(&broken, 13), None);
        assert_eq!(promise_judged(&broken, 12), None);
        assert!(promise_judged(&broken, 0).is_some());
        assert!(promise_judged(&broken, 255).is_some());
        assert_eq!(promise_judged(&kept, 0), None);
        assert!(promise_judged(&kept, 13).is_some());
    }

    #[test]
    fn a_promise_only_configuration_keeps_its_constants() {
        let text = "SPECIFICATION Spec\nCONSTANTS\n    A = 1\nINVARIANTS\n    Safe\nPROPERTIES\n    Ends\n";
        assert_eq!(
            promise_only(text, "Refines"),
            "SPECIFICATION Spec\nCONSTANTS\n    A = 1\nPROPERTIES\n    Refines\n"
        );
    }

    #[test]
    fn a_violation_of_another_invariant_is_found() {
        let violating = run(json!({"config": "c", "expect": "violates", "invariant": "Safe"}));
        assert_eq!(
            judged(&violating, 12, &said::invariant_violated("Safe")),
            None
        );
        assert!(judged(&violating, 12, &said::invariant_violated("Other")).is_some());
        assert!(judged(&violating, 12, "Error: Invariant Safe is violated.").is_some());
        assert!(judged(&violating, 0, &said::held(9, 7)).is_some());
        assert!(judged(&violating, tlc::SANY_REFUSED, "parse error").is_some());
    }

    /// Turns red if an incomplete run is judged by another answer than an
    /// action TLC names leaving its variable unassigned: a run that holds, one
    /// that names another variable, or one that names none.
    #[test]
    fn an_incomplete_run_is_judged_by_the_variable_left_unassigned() {
        let incomplete = run(json!({
            "config": "c", "expect": "incomplete", "unassigned": "state",
            "mutant": {"breaks": "b", "from": "f", "to": ""}
        }));
        let unspecified = said::message(
            tlc::code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT,
            tlc::CLASS_ERROR,
            "Successor state is not completely specified by action Tx of the next-state \
             relation. The following variable is not defined: state.\n",
        );
        assert_eq!(judged(&incomplete, 75, &unspecified), None);
        assert!(judged(&incomplete, 0, &said::held(9, 8)).is_some());
        assert!(judged(&incomplete, 0, &unspecified).is_some());
        assert!(judged(&incomplete, 75, &unspecified.replace("state.", "world.")).is_some());
        assert!(judged(&incomplete, tlc::SANY_REFUSED, "parse error").is_some());
    }

    /// Turns red if an incomplete run is admitted with no mutant, a mutant
    /// whose text is not once in the module, no variable, or a check beside
    /// the action it cannot explore, or if another run names a mutant.
    #[test]
    fn an_incomplete_run_names_its_mutant_and_the_variable_it_leaves() {
        let f = Fixture::new();
        f.put(
            "M.tla",
            "Step ==\n    /\\ x' = x + 1\n    /\\ UNCHANGED y\n",
        );
        f.put(
            "M_without_frame.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    Part = TRUE\n",
        );
        let with = |incomplete: Value| {
            let mut manifest = f.manifest();
            manifest["models"][0]["runs"]
                .as_array_mut()
                .expect("runs")
                .push(incomplete);
            f.declared(&manifest)
        };
        let whole = json!({
            "config": "M_without_frame.cfg", "expect": "incomplete", "unassigned": "y",
            "mutant": {"breaks": "y is left with no value", "from": "    /\\ UNCHANGED y\n", "to": ""}
        });
        assert_eq!(with(whole.clone()), Vec::<String>::new(), "the control");
        let mut unnamed = whole.clone();
        unnamed.as_object_mut().expect("a run").remove("unassigned");
        assert_eq!(
            with(unnamed),
            ["M_without_frame.cfg: an incomplete run names the variable TLC must find unassigned"]
        );
        let mut absent = whole.clone();
        absent["mutant"]["from"] = json!("UNCHANGED z");
        assert_eq!(
            with(absent),
            [format!(
                "M_without_frame.cfg: mutant \"y is left with no value\": its text is there 0 \
                 times in {}",
                f.formal().join("M.tla").display()
            )]
        );
        let mut loose = whole.clone();
        loose["mutant"]["file"] = json!("M.tla");
        assert_eq!(
            with(loose),
            ["M_without_frame.cfg: an incomplete run names its mutant, the texts breaks, from and to"]
        );
        let mut checking = whole.clone();
        checking["invariant"] = json!("Safe");
        assert_eq!(
            with(checking),
            [
                "M_without_frame.cfg: an incomplete run checks nothing but the action it cannot \
              explore, and names invariant"
            ]
        );
        f.put(
            "M_without_frame.cfg",
            "SPECIFICATION Spec\nCONSTANTS\n    Part = FALSE\n",
        );
        assert_eq!(
            with(whole),
            ["M_without_frame.cfg: is incomplete, with ['Part'] taken out"]
        );
        let mut manifest = f.manifest();
        manifest["models"][0]["runs"][1]["unassigned"] = json!("y");
        assert!(f.finds(&manifest, "which only an incomplete run names"));
    }

    /// Turns red if what Apalache printed where the SANY it parses with
    /// refused a module is shown by its last lines in place of SANY's report,
    /// or what it printed otherwise loses its last lines.
    #[test]
    fn apalaches_output_is_shown_by_sanys_report_where_sany_refused() {
        let refused = "Parsing file /tmp/apalache-1/X.tla\n\
                       ***Parse Error***\n\
                       Encountered \"NoEvent\" at line 32, column 45 and token \"}\"\n\
                       \n\
                       Residual stack trace follows:\n\
                       Definition starting at line 32, column 1.\n";
        assert_eq!(
            apalache_reported(refused, 2),
            "Parsing file /tmp/apalache-1/X.tla\n\
             ***Parse Error***\n\
             Encountered \"NoEvent\" at line 32, column 45 and token \"}\""
        );
        assert_eq!(apalache_reported("one\ntwo\nthree\nfour", 2), "three\nfour");
    }

    #[test]
    fn the_shards_are_every_run_once() {
        let manifest: Manifest = serde_json::from_value(json!({"models": [
            {"module": "A", "runs": [
                {"config": "A.cfg", "expect": "holds", "states": 9000, "promise": "kept"},
                {"config": "A_without.cfg", "expect": "violates", "invariant": "Safe"}]},
            {"module": "B", "runs": [
                {"config": "B.cfg", "expect": "holds", "states": 4000},
                {"config": "B_live.cfg", "expect": "holds", "states": 3000},
                {"config": "B_without.cfg", "expect": "violates", "invariant": "Safe"}],
             "inductive": [{"invariant": "Ind", "implies": ["Safe"], "runs": [
                {"config": "B.cfg", "expect": "holds"},
                {"config": "B_without.cfg", "expect": "violates", "obligation": "step"}]}],
             "symbolic": ["B.cfg", {"run": "B_live.cfg", "module": "BFlat", "config": "BFlat.cfg"}]},
        ]}))
        .expect("a manifest");
        let mut every: Vec<(String, String)> = manifest
            .models
            .iter()
            .flat_map(|m| m.runs.iter().map(|r| (m.module.clone(), r.config.clone())))
            .chain(manifest.models.iter().flat_map(|m| {
                m.inductive.iter().flat_map(|i| {
                    i.runs.iter().map(|r| {
                        (
                            m.module.clone(),
                            inductive::unit_name(&i.invariant, &r.config),
                        )
                    })
                })
            }))
            .chain(manifest.models.iter().flat_map(|m| {
                m.symbolic
                    .iter()
                    .map(|symbolic_run| (m.module.clone(), symbolic_run.unit()))
            }))
            .collect();
        assert_eq!(
            every.len(),
            9,
            "a run of TLC and each run of Apalache at one configuration are units of their own"
        );
        every.sort();
        for count in [1, 2, 3, 6] {
            let parts = shard_runs(&manifest, count, Units::All).expect("a plan");
            assert_eq!(parts.len(), count);
            let mut all: Vec<(String, String)> = parts.iter().flatten().cloned().collect();
            all.sort();
            assert_eq!(all, every, "{count}");
            assert_eq!(
                parts,
                shard_runs(&manifest, count, Units::All).expect("a plan"),
                "the same manifest, another plan"
            );
        }
        // A.cfg weighs its 9000 states twice, more than the rest together.
        let plan = shard_runs(&manifest, 2, Units::All).expect("a plan");
        let heaviest = plan
            .iter()
            .find(|part| part.contains(&("A".to_string(), "A.cfg".to_string())))
            .expect("placed");
        assert_eq!(heaviest, &vec![("A".to_string(), "A.cfg".to_string())]);
        assert!(shard_runs(&manifest, 0, Units::All).is_err());
    }

    /// The names of the units a judgement of `units` of `manifest` takes, of
    /// the part `shard` holds where it names one ([`taken_units`]).
    fn taken_names(
        manifest: &Manifest,
        units: Units,
        shard: Option<(usize, usize)>,
    ) -> Result<BTreeSet<UnitName>, String> {
        let all = units::units_of(manifest, units);
        taken_units(&all, (shard, None), &[], "models.json/declaration")
            .map(|taken| taken.into_iter().map(|unit| unit.name.clone()).collect())
    }

    /// A manifest with a run, an inductive run and a symbolic run of each kind
    /// the judge knows, the symbolic runs of two models.
    fn manifest_of_every_kind() -> Manifest {
        serde_json::from_value(json!({"models": [
            {"module": "A", "runs": [
                {"config": "A.cfg", "expect": "holds", "states": 9000, "depth": 4},
                {"config": "A_without.cfg", "expect": "violates", "invariant": "Safe"}],
             "symbolic": ["A.cfg"]},
            {"module": "B", "runs": [
                {"config": "B.cfg", "expect": "holds", "states": 4000},
                {"config": "B_live.cfg", "expect": "holds", "states": 3000, "depth": 6},
                {"config": "B_without.cfg", "expect": "violates", "invariant": "Safe"}],
             "inductive": [{"invariant": "Ind", "implies": ["Safe"], "runs": [
                {"config": "B.cfg", "expect": "holds"},
                {"config": "B_without.cfg", "expect": "violates", "obligation": "step"}]}],
             "symbolic": [{"run": "B_live.cfg", "module": "BFlat", "config": "BFlat.cfg"}]},
        ]}))
        .expect("a manifest")
    }

    /// docs/adr/0156, D17: the symbolic runs are judged apart from the rest.
    /// Turns red if a part of the runs (`--units runs`) holds a symbolic run,
    /// a part of the symbolic runs holds anything else, a part of either kind
    /// misses a unit of it or holds one twice, or the two kinds together are
    /// not every unit of a whole judgement once.
    #[test]
    fn the_parts_of_each_kind_hold_its_units_once_and_none_of_the_other() {
        let manifest = manifest_of_every_kind();
        let symbolic: BTreeSet<UnitName> = [
            ("A".to_string(), symbolic::unit_name("A.cfg")),
            ("B".to_string(), symbolic::unit_name("BFlat.cfg")),
        ]
        .into_iter()
        .collect();
        let all = taken_names(&manifest, Units::All, None).expect("the units");
        assert_eq!(all.len(), 9, "five runs, two inductive runs, two symbolic");
        assert!(symbolic.is_subset(&all));
        let runs: BTreeSet<UnitName> = all.difference(&symbolic).cloned().collect();
        for (units, expected) in [(Units::Runs, &runs), (Units::Symbolic, &symbolic)] {
            assert_eq!(
                &taken_names(&manifest, units, None).expect("the units"),
                expected,
                "{units:?}"
            );
            for count in [1, 2, 3] {
                let parts = shard_runs(&manifest, count, units).expect("a plan");
                assert_eq!(parts.len(), count);
                let held: Vec<UnitName> = parts.iter().flatten().cloned().collect();
                let once: BTreeSet<UnitName> = held.iter().cloned().collect();
                assert_eq!(held.len(), once.len(), "{units:?} {count}: a unit twice");
                assert_eq!(&once, expected, "{units:?} {count}");
                for index in 1..=count {
                    let part = taken_names(&manifest, units, Some((index, count))).expect("a part");
                    assert_eq!(
                        part,
                        parts[index - 1].iter().cloned().collect::<BTreeSet<_>>(),
                        "{units:?}"
                    );
                }
            }
        }
        let mut both: Vec<UnitName> = [Units::Runs, Units::Symbolic]
            .into_iter()
            .flat_map(|units| shard_runs(&manifest, 2, units).expect("a plan"))
            .flatten()
            .collect();
        both.sort();
        assert_eq!(both, all.into_iter().collect::<Vec<_>>());
        // As many parts as symbolic runs: one each.
        let one_each = shard_runs(&manifest, 2, Units::Symbolic).expect("a plan");
        assert!(one_each.iter().all(|part| part.len() == 1), "{one_each:?}");
        assert!(taken_names(&manifest, Units::Symbolic, Some((3, 2))).is_err());
        assert!(taken_names(&manifest, Units::Symbolic, Some((0, 2))).is_err());
    }

    /// docs/adr/0226: `--unit` judges the units it names, by their names as
    /// `--list` prints them, and no other; the declaration alone takes no
    /// unit, and a name no unit of the judgement has is refused, so a lane
    /// that asks for a unit gone from the manifest is told and not passed.
    /// Turns red if a unit named is not taken, one not named is, the order
    /// the judge judges in moves, the declaration is refused or takes a unit,
    /// or a name of no unit taken is let through.
    #[test]
    fn a_judgement_of_named_units_takes_those_alone() {
        let manifest = manifest_of_every_kind();
        let all = units::units_of(&manifest, Units::All);
        let declaration = "models.json/declaration";
        let taking = |names: &[&str], units: &[Unit]| -> Result<Vec<String>, String> {
            let named: Vec<String> = names.iter().map(|name| name.to_string()).collect();
            taken_units(units, (None, None), &named, declaration)
                .map(|taken| taken.into_iter().map(Unit::shown).collect())
        };
        let inductive = units::shown(&("B".to_string(), inductive::unit_name("Ind", "B.cfg")));
        let symbolic = units::shown(&("A".to_string(), symbolic::unit_name("A.cfg")));
        assert_eq!(
            taking(&[symbolic.as_str(), "B/B.cfg", inductive.as_str()], &all),
            Ok(vec![
                symbolic.clone(),
                "B/B.cfg".to_string(),
                inductive.clone()
            ]),
            "each unit named, in the order the judge judges them"
        );
        assert_eq!(
            taking(&["A/A.cfg", declaration], &all),
            Ok(vec!["A/A.cfg".to_string()])
        );
        assert_eq!(taking(&[declaration], &all), Ok(Vec::new()));
        assert_eq!(taking(&[], &all).map(|taken| taken.len()), Ok(all.len()));
        let refused = taking(&["A/A.cfg", "A/Gone.cfg"], &all).expect_err("a unit of no name");
        assert!(refused.contains("A/Gone.cfg"), "{refused}");
        let runs = units::units_of(&manifest, Units::Runs);
        assert!(
            taking(&[symbolic.as_str()], &runs).is_err(),
            "a symbolic run is no unit of a judgement of the runs"
        );
    }

    /// docs/adr/0156, D17: a symbolic run judged alone reads the depth its run
    /// records, since that judgement searches no run of TLC; one judged with
    /// its run reads the depth this judgement recorded where it recorded one.
    /// Turns red if a run that records no depth is given a length (a guessed
    /// bound) when nothing was recorded, the length is not the depth less one,
    /// or a depth just recorded loses to the one the manifest held.
    #[test]
    fn a_symbolic_run_judged_alone_reads_its_runs_recorded_depth() {
        let manifest = manifest_of_every_kind();
        let alone = taken_names(&manifest, Units::Symbolic, None).expect("the units");
        assert!(
            manifest
                .models
                .iter()
                .flat_map(|m| m.runs.iter().map(|r| (m.module.clone(), r.config.clone())))
                .all(|unit| !alone.contains(&unit)),
            "a judgement of the symbolic runs alone searches a run of TLC"
        );
        let recorded = run(json!({"config": "M.cfg", "expect": "holds", "states": 9, "depth": 9}));
        let unrecorded = run(json!({"config": "M.cfg", "expect": "holds", "states": 9}));
        assert_eq!(symbolic_length(&recorded, &[]), Some(8));
        assert_eq!(symbolic_length(&unrecorded, &[]), None);
        let measured_now = [("M.cfg".to_string(), measured(9, Some(5)))];
        assert_eq!(symbolic_length(&recorded, &measured_now), Some(4));
        assert_eq!(symbolic_length(&unrecorded, &measured_now), Some(4));
        let of_another = [("Other.cfg".to_string(), measured(9, Some(5)))];
        assert_eq!(symbolic_length(&unrecorded, &of_another), None);
    }

    fn measured(states: u64, depth: Option<u64>) -> Measured {
        Measured { states, depth }
    }

    /// Turns red if a count or a depth is not written where it belongs (in
    /// place of the one recorded, or on a line of its own after the
    /// `"expect"` or the count it follows), a depth is written of a run that
    /// measured none, or anything else of the text moves.
    #[test]
    fn a_count_is_recorded_and_nothing_else_moves() {
        let text = "{\n  \"models\": [\n    {\n      \"module\": \"M\",\n      \"runs\": [\n        {\n          \"config\": \"M.cfg\",\n          \"expect\": \"holds\",\n          \"states\": 7,\n          \"depth\": 3\n        },\n        {\n          \"config\": \"M_new.cfg\",\n          \"expect\": \"holds\"\n        }\n      ]\n    }\n  ]\n}\n";
        let written = record_counts(
            text,
            &[
                ("M.cfg".to_string(), measured(9, Some(4))),
                ("M_new.cfg".to_string(), measured(4, None)),
            ],
        )
        .expect("recorded");
        assert!(
            written.contains("\"states\": 9,\n          \"depth\": 4\n"),
            "{written}"
        );
        assert!(
            written.contains("\"expect\": \"holds\",\n          \"states\": 4\n"),
            "{written}"
        );
        assert_eq!(
            written
                .replace("\"states\": 9", "\"states\": 7")
                .replace("\"depth\": 4", "\"depth\": 3")
                .replace(",\n          \"states\": 4", ""),
            text
        );
        assert!(record_counts(text, &[("Nowhere.cfg".to_string(), measured(1, None))]).is_err());
    }

    /// Turns red if a run that records its count and no depth (a manifest
    /// written before the depth was recorded) is not given the depth after
    /// its count, or the count goes to the inductive run of the same
    /// configuration.
    #[test]
    fn a_count_goes_to_the_run_of_a_configuration_an_inductive_run_names_too() {
        let text = "{\n  \"models\": [\n    {\n      \"module\": \"M\",\n      \"runs\": [\n        {\n          \"config\": \"M.cfg\",\n          \"expect\": \"holds\",\n          \"states\": 7\n        }\n      ],\n      \"inductive\": [\n        {\n          \"invariant\": \"Inv\",\n          \"runs\": [\n            {\n              \"config\": \"M.cfg\",\n              \"expect\": \"holds\"\n            }\n          ]\n        }\n      ]\n    }\n  ]\n}\n";
        let written =
            record_counts(text, &[("M.cfg".to_string(), measured(9, Some(5)))]).expect("recorded");
        assert_eq!(
            written,
            text.replace("\"states\": 7", "\"states\": 9,\n          \"depth\": 5")
        );
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: Value = serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-models.v1.schema.json"
        ))
        .expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            Value::from(MODELS_SCHEMA_STATUS)
        );
    }

    /// docs/adr/0115, D15: run to completion taken out is judged where events
    /// arrive at any moment. Turns red if a run that takes it out under the
    /// environment that waits is let through, or one with arrivals at any
    /// moment refused.
    #[test]
    fn run_to_completion_is_taken_out_only_where_events_arrive_anytime() {
        let f = Fixture::new();
        f.write(
            "M.cfg",
            &[("RunToCompletion", "TRUE"), ("ArriveSettled", "TRUE")],
        );
        f.write(
            "M_without_part.cfg",
            &[("RunToCompletion", "FALSE"), ("ArriveSettled", "TRUE")],
        );
        let mut manifest = f.manifest();
        manifest["models"][0]["parts"] = json!({"RunToCompletion": "TRUE"});
        manifest["models"][0]["runs"][1]["without"] = json!("RunToCompletion");
        let needle = "M_without_part.cfg: takes out RunToCompletion with ArriveSettled TRUE";
        assert!(f.finds(&manifest, needle), "{:?}", f.declared(&manifest));
        f.write(
            "M_without_part.cfg",
            &[("RunToCompletion", "FALSE"), ("ArriveSettled", "FALSE")],
        );
        assert!(!f.finds(&manifest, needle), "{:?}", f.declared(&manifest));
    }

    /// Where each line of a judge's report went, by the stream.
    fn streams(form: ReportForm, passes: bool) -> (Vec<String>, Vec<String>) {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let judged = reported(
            form,
            &mut |line: &str| stdout.push(line.to_string()),
            &mut |line: &str| stderr.push(line.to_string()),
            |report| {
                (report.out)("ok   a run");
                (report.detail)("what the tool printed");
                (report.out)("FAIL a run");
                if passes {
                    Ok(())
                } else {
                    Err("refused")
                }
            },
        );
        assert_eq!(judged.is_ok(), passes);
        (stdout, stderr)
    }

    /// Turns red if a judge's answer reaches stdout on a failure, if a
    /// failure in the form of records leaves anything but its record on
    /// stderr, or if a pass loses its answer or a person loses what the
    /// tool printed.
    #[test]
    fn a_report_leaves_stdout_empty_on_a_failure_and_records_alone_on_stderr() {
        let lines = |all: &[&str]| all.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(
            streams(ReportForm::Human, true),
            (
                lines(&["ok   a run", "FAIL a run"]),
                lines(&["what the tool printed"])
            )
        );
        assert_eq!(
            streams(ReportForm::Human, false),
            (
                Vec::new(),
                lines(&["what the tool printed", "ok   a run", "FAIL a run"])
            )
        );
        assert_eq!(
            streams(ReportForm::Records, true),
            (lines(&["ok   a run", "FAIL a run"]), Vec::new())
        );
        assert_eq!(
            streams(ReportForm::Records, false),
            (Vec::new(), Vec::new())
        );
    }

    /// Turns red if a judgement of the modules alone takes a run, an
    /// inductive run or a symbolic run, which a push cannot pay for.
    #[test]
    fn a_judgement_of_the_modules_takes_no_run() {
        assert!(!Units::Parse.takes_runs());
        assert!(!Units::Parse.takes_symbolic());
    }

    /// Turns red if the judgement of the modules types a module no run of
    /// Apalache checks, or leaves out one a run of it checks: a symbolic
    /// run's (its model's, or the one it names), the model of an inductive
    /// invariant, and a Houdini entry's (the one it names, else its model's).
    #[test]
    fn the_modules_typed_are_those_a_run_of_apalache_checks() {
        let mut manifest = manifest_of_every_kind();
        let more: Manifest = serde_json::from_value(json!({"models": [
            {"module": "C", "runs": [{"config": "C.cfg", "expect": "holds", "states": 3}],
             "houdini": [{"config": "C.cfg"}]},
            {"module": "D", "runs": [{"config": "D.cfg", "expect": "holds", "states": 3}],
             "houdini": [{"module": "DFlat", "config": "DFlat.cfg"}]},
            {"module": "E", "runs": [{"config": "E.cfg", "expect": "holds", "states": 3}]},
        ]}))
        .expect("a manifest");
        manifest.models.extend(more.models);
        let typed: Vec<String> = apalache_modules(&manifest).into_iter().collect();
        assert_eq!(typed, ["A", "B", "BFlat", "C", "DFlat"]);
    }

    /// Turns red if a reading by SANY alone reads a lemma module of a theorem,
    /// which extends the library of TLAPS the SANY of TLC does not hold, or a
    /// module the manifest imports, or leaves out a module a run reads, the
    /// assumptions module of a theorem among them.
    #[test]
    fn a_reading_by_sany_alone_leaves_out_the_lemma_modules_and_the_imported() {
        let staged: Vec<PathBuf> = [
            "Model.tla",
            "ModelAssumptions.tla",
            "ModelLemmas.tla",
            "Service.tla",
        ]
        .iter()
        .map(|name| Path::new("work").join(name))
        .collect();
        let imported = [("Service.tla".to_string(), String::new())];
        let lemmas = BTreeSet::from(["ModelLemmas".to_string()]);
        assert_eq!(
            read_alone(&staged, &imported, &lemmas),
            ["Model", "ModelAssumptions"]
        );
        assert_eq!(
            read_alone(&staged, &[], &BTreeSet::new()),
            ["Model", "ModelAssumptions", "ModelLemmas", "Service"]
        );
    }

    /// Turns red if a module read at once with others is left unread, read
    /// twice, or its answer is given in the place of another module's, with
    /// fewer readers than modules, as many, and more.
    #[test]
    fn modules_read_at_once_answer_each_once_in_their_order() {
        let modules: Vec<String> = ["Values", "Effects", "Checked", "Clock", "Map"]
            .iter()
            .map(|module| module.to_string())
            .collect();
        let reads = AtomicUsize::new(0);
        for at_once in [1, 2, modules.len(), modules.len() + 3] {
            reads.store(0, Ordering::Relaxed);
            let answers = read_at_once(&modules, at_once, |module| {
                reads.fetch_add(1, Ordering::Relaxed);
                format!("{module}.tla")
            });
            let expected: Vec<String> = modules
                .iter()
                .map(|module| format!("{module}.tla"))
                .collect();
            assert_eq!(answers, expected, "{at_once} at once");
            assert_eq!(
                reads.load(Ordering::Relaxed),
                modules.len(),
                "{at_once} at once"
            );
        }
        let none: &[String] = &[];
        assert!(read_at_once(none, 4, |module| module.to_string()).is_empty());
    }
}
