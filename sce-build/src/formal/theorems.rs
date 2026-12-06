// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The theorems a models manifest declares (docs/adr/0179, D3), and what the
//! judge refuses of them before tlapm runs (D4).
//!
//! A theorem is declared beside the model it is of: the names of its
//! specification, its invariant as a type invariant and named parts, the
//! actions of `Next` with their parameters, the module of its assumptions,
//! its lemma modules, the properties the invariant implies, the promise it
//! refines, the hints that close a cell, the part a run takes out to show the
//! proof can fail, and the count of obligations tlapm proved. The judge reads
//! none of these from the text of a formula ([`super::tla_lex`] reads words):
//! it holds each name to a definition with the arguments the manifest gives
//! it, and tlapm proves the declaration in the case split the skeleton states
//! ([`super::tlaps_skeleton`]).
//!
//! Every name the skeleton gives a module or a theorem is a function of the
//! declaration, here, so the printer, the runner and the judge of what a
//! commit changes read one spelling of it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::document_model::SEMANTICS_MODULES;
use super::inductive::is_name;
use super::models::{files_with, listed, read, unknown_keys, Manifest, Model};
use super::tla_lex::{self, Module};

const THEOREM_KEYS: &[&str] = &[
    "module",
    "spec",
    "invariant",
    "type_invariant",
    "actions",
    "assumptions",
    "lemmas",
    "implies",
    "refines",
    "hints",
    "without",
    "obligations",
];

/// One theorem of a model: its invariant holds of every behaviour of its
/// specification, for every size, and implies each property it names; and,
/// where it refines a promise, every behaviour is one of the promise's.
#[derive(Debug, Clone, Deserialize)]
pub struct Theorem {
    /// The name of the skeleton's top module, which prefixes every module the
    /// skeleton holds.
    pub module: String,
    pub spec: Spec,
    pub invariant: Invariant,
    /// The type invariant, the first conjunct of the invariant, which every
    /// leaf is given among its definitions.
    pub type_invariant: String,
    /// The actions whose disjunction `Next` is, in its order.
    pub actions: Vec<Action>,
    pub assumptions: Assumptions,
    /// The modules of the lemmas a hint cites.
    #[serde(default)]
    pub lemmas: Vec<String>,
    /// The properties the invariant is proved to imply.
    #[serde(default)]
    pub implies: Vec<String>,
    #[serde(default)]
    pub refines: Option<Refinement>,
    #[serde(default)]
    pub hints: Hints,
    /// The part of the invariant a run takes out, which must leave an
    /// obligation unproved (D4).
    pub without: String,
    /// The obligations tlapm proved, recorded as a count of distinct states is.
    #[serde(default)]
    pub obligations: Option<Value>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

/// The names of a specification's parts.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// The specification, `Init /\ [][Next]_vars` and its fairness.
    pub name: String,
    pub init: String,
    pub next: String,
    /// The tuple of every variable.
    pub vars: String,
}

/// An invariant, `TypeOK /\ C1 /\ .. /\ Cn`, by its name and its parts.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invariant {
    pub name: String,
    pub parts: Vec<String>,
}

/// An action of `Next` and the sets its parameters range over, as `Next`
/// quantifies them.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<Param>,
}

/// A parameter of an action: its name, and the set, an expression of the
/// model, it ranges over.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Param {
    pub name: String,
    pub set: String,
}

/// The one module whose `ASSUME`s a proof may rest on, and the facts of it
/// every step cites.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assumptions {
    pub module: String,
    #[serde(default)]
    pub facts: Vec<String>,
}

/// The promise a specification refines, under the refinement mapping a
/// definition `P == INSTANCE M WITH ..` of the model states: the names of
/// the promise's parts in `M`. Its invariant is the theorem's: a refinement
/// that needs more states it as parts of the one invariant.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refinement {
    pub instance: String,
    /// The promise's safety specification, `Init /\ [][Next]_vars`.
    pub spec: String,
    pub init: String,
    pub next: String,
    pub vars: String,
}

/// What a proof cites beyond its default: facts (theorems and assumptions, by
/// name) and definitions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    #[serde(default)]
    pub facts: Vec<String>,
    #[serde(default)]
    pub defs: Vec<String>,
}

impl Hint {
    fn is_empty(&self) -> bool {
        self.facts.is_empty() && self.defs.is_empty()
    }
}

/// The hints of a proof by cells: those of the whole proof, and those of the
/// cell of each part, the type invariant's among them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CellHints {
    #[serde(default)]
    pub facts: Vec<String>,
    #[serde(default)]
    pub defs: Vec<String>,
    #[serde(default)]
    pub parts: BTreeMap<String, Hint>,
}

/// The hints of a refinement's proofs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RefinementHints {
    #[serde(default)]
    pub init: Hint,
    #[serde(default)]
    pub stuttering: Hint,
    #[serde(default)]
    pub actions: BTreeMap<String, Hint>,
}

impl RefinementHints {
    fn is_empty(&self) -> bool {
        self.init.is_empty() && self.stuttering.is_empty() && self.actions.is_empty()
    }
}

/// Every hint of a theorem, by the proof it is given to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hints {
    #[serde(default)]
    pub init: CellHints,
    #[serde(default)]
    pub stuttering: Hint,
    #[serde(default)]
    pub actions: BTreeMap<String, CellHints>,
    #[serde(default)]
    pub implies: BTreeMap<String, Hint>,
    #[serde(default)]
    pub refinement: RefinementHints,
}

impl Theorem {
    /// The module every other module of the skeleton extends.
    pub fn base_module(&self) -> String {
        format!("{}Base", self.module)
    }

    /// The module of the theorem that `action` keeps the invariant.
    pub fn step_module(&self, action: &str) -> String {
        format!("{}Step{action}", self.module)
    }

    /// The module of the theorem that a step of `action` is one of the
    /// promise's.
    pub fn refinement_module(&self, action: &str) -> String {
        format!("{}RefStep{action}", self.module)
    }

    /// Every module of the skeleton, the top one last.
    pub fn generated_modules(&self) -> Vec<String> {
        let mut modules = vec![self.base_module()];
        modules.extend(self.actions.iter().map(|a| self.step_module(&a.name)));
        if self.refines.is_some() {
            modules.extend(self.actions.iter().map(|a| self.refinement_module(&a.name)));
        }
        modules.push(self.module.clone());
        modules
    }

    /// The theorem that `action` keeps the invariant.
    pub fn step_theorem(action: &str) -> String {
        format!("Step{action}")
    }

    /// The theorem that a step of `action` is one of the promise's.
    pub fn refinement_theorem(action: &str) -> String {
        format!("RefStep{action}")
    }

    /// The theorem that the invariant implies `property`.
    pub fn implies_theorem(property: &str) -> String {
        format!("InvImplies{property}")
    }

    /// The theorem that every behaviour of the specification satisfies
    /// `property` always.
    pub fn always_theorem(property: &str) -> String {
        format!("Spec{property}")
    }

    /// Every name the skeleton gives a theorem.
    pub fn theorem_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .actions
            .iter()
            .map(|a| Self::step_theorem(&a.name))
            .collect();
        names.extend(["InitInv", "StepInv", "SpecInv"].map(str::to_string));
        for property in &self.implies {
            names.push(Self::implies_theorem(property));
            names.push(Self::always_theorem(property));
        }
        if self.refines.is_some() {
            names.extend(
                self.actions
                    .iter()
                    .map(|a| Self::refinement_theorem(&a.name)),
            );
            names.extend(["InitRef", "StepRef", "Refinement"].map(str::to_string));
        }
        names
    }

    /// The invariant with the part `without` names taken out, which the
    /// base module of the run that takes it out defines.
    pub fn reduced_invariant(&self) -> String {
        format!("{}Without{}", self.invariant.name, self.without)
    }

    /// The modules of the theorem a person writes: its assumptions and its
    /// lemmas.
    pub fn written_modules(&self) -> Vec<String> {
        let mut modules = vec![self.assumptions.module.clone()];
        modules.extend(self.lemmas.iter().cloned());
        modules
    }

    /// The count of obligations the manifest records, where it records one
    /// of at least one: none is no record.
    pub fn recorded_obligations(&self) -> Option<u64> {
        self.obligations
            .as_ref()
            .and_then(Value::as_u64)
            .filter(|count| *count > 0)
    }
}

/// The modules a theorem may read whose text the judge holds: each `.tla`
/// beside the manifest, the judge's own modules of the semantics, and the
/// modules of a skeleton once it is printed.
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub texts: BTreeMap<String, String>,
    pub read: BTreeMap<String, Module>,
    /// The modules beside the manifest, which a person writes.
    pub beside: BTreeSet<String>,
}

impl Library {
    /// The modules of `formal` and of the semantics.
    pub fn of(formal: &Path) -> Self {
        let mut library = Self::default();
        for (module, text) in SEMANTICS_MODULES {
            library.add(module, text);
        }
        for path in files_with(formal, "tla") {
            if let Some(stem) = path.file_stem() {
                let name = stem.to_string_lossy().into_owned();
                library.add(&name, &read(&path));
                library.beside.insert(name);
            }
        }
        library
    }

    /// Hold `text` as the module `name`.
    pub fn add(&mut self, name: &str, text: &str) {
        self.texts.insert(name.to_string(), text.to_string());
        self.read.insert(name.to_string(), tla_lex::read(text));
    }

    /// The modules `starts` read, each once, in the order they are reached.
    pub fn reads(&self, starts: &[String]) -> Vec<String> {
        let mut reached: Vec<String> = Vec::new();
        for start in starts {
            for name in tla_lex::closure(start, &self.read) {
                if !reached.contains(&name) {
                    reached.push(name);
                }
            }
        }
        reached
    }

    /// The definition of `name` in the first of `modules` that defines it.
    pub(crate) fn definition(
        &self,
        modules: &[String],
        name: &str,
    ) -> Option<&tla_lex::Definition> {
        modules
            .iter()
            .filter_map(|module| self.read.get(module))
            .find_map(|module| module.definitions.get(name))
    }

    /// The variables `model` declares, with those of every module it
    /// extends, each module's after those of the modules it extends.
    pub fn variables_of(&self, model: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut visited = BTreeSet::new();
        self.collect_variables(model, &mut visited, &mut found);
        found
    }

    fn collect_variables(
        &self,
        name: &str,
        visited: &mut BTreeSet<String>,
        found: &mut Vec<String>,
    ) {
        if !visited.insert(name.to_string()) {
            return;
        }
        let Some(module) = self.read.get(name) else {
            return;
        };
        for extended in &module.extends {
            self.collect_variables(extended, visited, found);
        }
        for variable in &module.variables {
            if !found.contains(variable) {
                found.push(variable.clone());
            }
        }
    }
}

/// What a theorem's modules take on trust (docs/adr/0179, D4), each as one
/// line naming the file and the line: every `OMITTED` and `AXIOM` of every
/// module the skeleton's top module reads, and every `ASSUME` and
/// `ASSUMPTION` of one that is not the theorem's assumptions module. The
/// judge's own modules of the semantics are read as any other: what a proof
/// rests on is named in one place, whoever wrote it. `library` holds the
/// skeleton.
pub fn taken_on_trust(theorem: &Theorem, library: &Library) -> Vec<String> {
    let mut found = Vec::new();
    for name in tla_lex::closure(&theorem.module, &library.read) {
        let module = &library.read[&name];
        for trusted in &module.omissions {
            found.push(format!("{name}.tla:{}: {}", trusted.line, trusted.word));
        }
        if name != theorem.assumptions.module {
            for trusted in &module.assumptions {
                found.push(format!(
                    "{name}.tla:{}: {} outside the assumptions module {}",
                    trusted.line, trusted.word, theorem.assumptions.module
                ));
            }
        }
    }
    found
}

/// The modules the theorems of `manifest` declare as written by a person:
/// each one's assumptions and lemmas, which a manifest declares by naming
/// them.
pub fn declared_modules(manifest: &Manifest) -> BTreeSet<String> {
    manifest
        .models
        .iter()
        .flat_map(|model| &model.theorems)
        .flat_map(Theorem::written_modules)
        .collect()
}

/// What is wrong with the theorems of `manifest`, each as one line. The
/// count of obligations is not read here: the judge of models reads no proof,
/// and the judge of theorems asks for it ([`super::tlaps`]).
pub fn declared(manifest: &Manifest, formal: &Path) -> Vec<String> {
    let library = Library::of(formal);
    let mut problems = Vec::new();
    let mut generated: BTreeMap<String, String> = BTreeMap::new();
    for model in &manifest.models {
        for theorem in &model.theorems {
            problems.extend(declared_one(model, theorem, &library));
            for module in theorem.generated_modules() {
                if let Some(other) = generated.insert(module.clone(), theorem.module.clone()) {
                    problems.push(format!(
                        "{}: generates the module {module}, which {other} generates too",
                        theorem.module
                    ));
                }
            }
        }
    }
    problems
}

/// The names a theorem cites by, which are a name of the model or one read
/// through an instance (`P!Init`).
fn is_cited_name(text: &str) -> bool {
    !text.is_empty() && text.split('!').all(is_name)
}

/// What is wrong with one theorem of `model`, each as one line.
fn declared_one(model: &Model, theorem: &Theorem, library: &Library) -> Vec<String> {
    let mut problems = Vec::new();
    let mut say = |problem: String| problems.push(format!("{}: {problem}", theorem.module));
    let unknown = unknown_keys(&theorem.other, THEOREM_KEYS);
    if !unknown.is_empty() {
        say(format!(
            "unknown keys {}",
            listed(&unknown.into_iter().collect())
        ));
    }
    let spec = &theorem.spec;
    let mut named: Vec<(&str, &str)> = vec![
        ("the module", theorem.module.as_str()),
        ("the specification", spec.name.as_str()),
        ("the initial predicate", spec.init.as_str()),
        ("the next-state relation", spec.next.as_str()),
        ("the tuple of variables", spec.vars.as_str()),
        ("the invariant", theorem.invariant.name.as_str()),
        ("the type invariant", theorem.type_invariant.as_str()),
        (
            "the assumptions module",
            theorem.assumptions.module.as_str(),
        ),
        ("the part taken out", theorem.without.as_str()),
    ];
    named.extend(
        theorem
            .invariant
            .parts
            .iter()
            .map(|p| ("a part", p.as_str())),
    );
    named.extend(theorem.implies.iter().map(|p| ("a property", p.as_str())));
    named.extend(
        theorem
            .lemmas
            .iter()
            .map(|l| ("a lemma module", l.as_str())),
    );
    named.extend(
        theorem
            .actions
            .iter()
            .map(|a| ("an action", a.name.as_str())),
    );
    for action in &theorem.actions {
        named.extend(
            action
                .params
                .iter()
                .map(|p| ("a parameter", p.name.as_str())),
        );
    }
    if let Some(refines) = &theorem.refines {
        named.extend([
            ("the instance", refines.instance.as_str()),
            ("the promise", refines.spec.as_str()),
            ("the promise's initial predicate", refines.init.as_str()),
            ("the promise's next-state relation", refines.next.as_str()),
            ("the promise's tuple of variables", refines.vars.as_str()),
        ]);
    }
    for (what, name) in &named {
        if !is_name(name) {
            say(format!("{what} {name:?} is no name of TLA+"));
        }
    }
    for fact in &theorem.assumptions.facts {
        if !is_name(fact) {
            say(format!("the assumption {fact:?} is no name of TLA+"));
        }
    }
    for cited in all_hints(&theorem.hints).flat_map(|(facts, defs)| facts.iter().chain(defs)) {
        if !is_cited_name(cited) {
            say(format!("a hint cites {cited:?}, which is no name"));
        }
    }
    let twice = |names: Vec<&str>| -> BTreeSet<String> {
        names
            .iter()
            .filter(|n| names.iter().filter(|m| m == n).count() > 1)
            .map(|n| n.to_string())
            .collect()
    };
    let parts: Vec<&str> = theorem.invariant.parts.iter().map(String::as_str).collect();
    for (what, repeated) in [
        ("parts", twice(parts.clone())),
        (
            "actions",
            twice(theorem.actions.iter().map(|a| a.name.as_str()).collect()),
        ),
        (
            "properties",
            twice(theorem.implies.iter().map(String::as_str).collect()),
        ),
    ] {
        if !repeated.is_empty() {
            say(format!("names {what} twice: {}", listed(&repeated)));
        }
    }
    if parts.contains(&theorem.type_invariant.as_str()) {
        say(format!(
            "{} is the type invariant and a part; it is the first conjunct, before the parts",
            theorem.type_invariant
        ));
    }
    if !parts.contains(&theorem.without.as_str()) {
        say(format!(
            "takes out {}, which is no part of {}",
            theorem.without, theorem.invariant.name
        ));
    }
    if theorem.actions.is_empty() {
        say(format!("declares no action of {}", spec.next));
    }
    for module in theorem.generated_modules() {
        if library.read.contains_key(&module) {
            say(format!(
                "generates the module {module}, and a module of that name is beside the \
                 manifest or is the judge's"
            ));
        }
    }
    if !library.read.contains_key(&model.module) {
        // The judge of models names a declared module with no text.
        return problems;
    }
    for written in theorem.written_modules() {
        if !library.beside.contains(&written) {
            say(format!("{written}: no {written}.tla beside the manifest"));
        }
    }
    if let Some(assumptions) = library.read.get(&theorem.assumptions.module) {
        for fact in &theorem.assumptions.facts {
            if !assumptions.facts.contains(fact) {
                say(format!(
                    "{} states no fact named {fact}",
                    theorem.assumptions.module
                ));
            }
        }
    }
    let mut starts = vec![model.module.clone()];
    starts.extend(theorem.written_modules());
    let context = library.reads(&starts);
    let mut definitions: Vec<(&str, &str, usize)> = vec![
        ("the specification", spec.name.as_str(), 0),
        ("the initial predicate", spec.init.as_str(), 0),
        ("the next-state relation", spec.next.as_str(), 0),
        ("the tuple of variables", spec.vars.as_str(), 0),
        ("the invariant", theorem.invariant.name.as_str(), 0),
        ("the type invariant", theorem.type_invariant.as_str(), 0),
    ];
    definitions.extend(parts.iter().map(|p| ("the part", *p, 0)));
    definitions.extend(
        theorem
            .implies
            .iter()
            .map(|p| ("the property", p.as_str(), 0)),
    );
    definitions.extend(
        theorem
            .actions
            .iter()
            .map(|a| ("the action", a.name.as_str(), a.params.len())),
    );
    for (what, name, arity) in definitions {
        match library.definition(&context, name) {
            None => say(format!(
                "{what} {name} is defined by no module the theorem reads"
            )),
            Some(defined) if defined.arity != arity => say(format!(
                "{what} {name} is given {arity} argument(s), and is defined with {} (line {})",
                defined.arity, defined.line
            )),
            Some(_) => {}
        }
    }
    if let Some(refines) = &theorem.refines {
        let instantiated = context
            .iter()
            .filter_map(|module| library.read.get(module))
            .find_map(|module| module.instantiated.get(&refines.instance));
        match instantiated {
            None => say(format!(
                "refines through {}, which is no definition by INSTANCE of a module it reads",
                refines.instance
            )),
            Some(promise) => {
                let promised = library.reads(std::slice::from_ref(promise));
                for (what, name) in [
                    ("the promise", &refines.spec),
                    ("the promise's initial predicate", &refines.init),
                    ("the promise's next-state relation", &refines.next),
                    ("the promise's tuple of variables", &refines.vars),
                ] {
                    match library.definition(&promised, name) {
                        None => say(format!(
                            "{what} {name} is defined by no module {promise} reads"
                        )),
                        Some(defined) if defined.arity != 0 => say(format!(
                            "{what} {name} takes no argument, and is defined with {}",
                            defined.arity
                        )),
                        Some(_) => {}
                    }
                }
            }
        }
    } else if !theorem.hints.refinement.is_empty() {
        say("gives hints to a refinement it does not declare".to_string());
    }
    let actions: BTreeSet<&str> = theorem.actions.iter().map(|a| a.name.as_str()).collect();
    let cells: BTreeSet<&str> = parts
        .iter()
        .copied()
        .chain([theorem.type_invariant.as_str()])
        .collect();
    let implies: BTreeSet<&str> = theorem.implies.iter().map(String::as_str).collect();
    let mut stray: Vec<String> = Vec::new();
    stray.extend(
        theorem
            .hints
            .actions
            .keys()
            .chain(theorem.hints.refinement.actions.keys())
            .filter(|a| !actions.contains(a.as_str()))
            .map(|a| format!("the action {a}")),
    );
    for cell_hints in std::iter::once(&theorem.hints.init).chain(theorem.hints.actions.values()) {
        stray.extend(
            cell_hints
                .parts
                .keys()
                .filter(|p| !cells.contains(p.as_str()))
                .map(|p| format!("the part {p}")),
        );
    }
    stray.extend(
        theorem
            .hints
            .implies
            .keys()
            .filter(|p| !implies.contains(p.as_str()))
            .map(|p| format!("the property {p}")),
    );
    for name in stray {
        say(format!("gives hints to {name}, which it does not declare"));
    }
    let mut taken: BTreeSet<String> = theorem.theorem_names().into_iter().collect();
    taken.insert(theorem.reduced_invariant());
    for name in &taken {
        let defined = context
            .iter()
            .filter_map(|m| library.read.get(m))
            .any(|m| m.definitions.contains_key(name) || m.facts.contains(name));
        if defined {
            say(format!(
                "the skeleton names a theorem or a definition {name}, which a module it reads \
                 defines"
            ));
        }
    }
    if let Some(count) = &theorem.obligations {
        if count.as_u64().is_none() {
            say(format!(
                "records its obligations as {count}, which is no count"
            ));
        }
    }
    problems
}

/// Every hint of `hints`, as its facts and its definitions.
fn all_hints(hints: &Hints) -> impl Iterator<Item = (&Vec<String>, &Vec<String>)> {
    let cells = std::iter::once(&hints.init)
        .chain(hints.actions.values())
        .flat_map(|cell| {
            std::iter::once((&cell.facts, &cell.defs))
                .chain(cell.parts.values().map(|h| (&h.facts, &h.defs)))
        });
    let single = std::iter::once(&hints.stuttering)
        .chain(hints.implies.values())
        .chain([&hints.refinement.init, &hints.refinement.stuttering])
        .chain(hints.refinement.actions.values())
        .map(|h| (&h.facts, &h.defs));
    cells.chain(single)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;
    use serde_json::json;

    const MUTEX: &str = "---- MODULE Mutex ----\n\
        EXTENDS Naturals\n\
        CONSTANTS Procs, Free, Guarded\n\
        VARIABLES pc, lock\n\
        vars == <<pc, lock>>\n\
        TypeOK == pc \\in [Procs -> {\"idle\", \"crit\"}]\n\
        Init == lock = Free\n\
        Acquire(p) == lock' = p /\\ UNCHANGED pc\n\
        Release(p) == lock' = Free /\\ UNCHANGED pc\n\
        Next == \\E p \\in Procs : Acquire(p) \\/ Release(p)\n\
        Spec == Init /\\ [][Next]_vars\n\
        Owner == TRUE\n\
        LockHeld == TRUE\n\
        Inv == TypeOK /\\ Owner /\\ LockHeld\n\
        Exclusion == TRUE\n\
        ====\n";
    const ASSUMPTIONS: &str = "---- MODULE MutexAssumptions ----\n\
        EXTENDS Mutex\n\
        ASSUME Assumptions == Free \\notin Procs\n\
        ====\n";

    fn formal(mutex: &str) -> WorkDir {
        let dir = WorkDir::new("test-theorems").expect("a working directory");
        std::fs::write(dir.path().join("Mutex.tla"), mutex).expect("written");
        std::fs::write(dir.path().join("MutexAssumptions.tla"), ASSUMPTIONS).expect("written");
        dir
    }

    fn theorem() -> Value {
        json!({
            "module": "MutexProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "parts": ["Owner", "LockHeld"]},
            "type_invariant": "TypeOK",
            "actions": [
                {"name": "Acquire", "params": [{"name": "p", "set": "Procs"}]},
                {"name": "Release", "params": [{"name": "p", "set": "Procs"}]}
            ],
            "assumptions": {"module": "MutexAssumptions", "facts": ["Assumptions"]},
            "implies": ["Exclusion"],
            "without": "Owner",
            "obligations": 0
        })
    }

    fn manifest(theorems: Vec<Value>) -> Manifest {
        serde_json::from_value(json!({"v": 1, "models": [
            {"module": "Mutex", "runs": [], "theorems": theorems}
        ]}))
        .expect("a manifest")
    }

    fn problems(dir: &WorkDir, theorem: Value) -> Vec<String> {
        declared(&manifest(vec![theorem]), dir.path())
    }

    #[test]
    fn a_theorem_of_defined_names_is_declared() {
        let dir = formal(MUTEX);
        assert_eq!(problems(&dir, theorem()), Vec::<String>::new());
        assert_eq!(
            declared_modules(&manifest(vec![theorem()])),
            BTreeSet::from(["MutexAssumptions".to_string()])
        );
    }

    /// Turns red if an action or a part the model does not define, or an
    /// action given another number of arguments than it takes, is let
    /// through to tlapm.
    #[test]
    fn an_action_or_a_part_the_model_does_not_define_is_refused() {
        let dir = formal(MUTEX);
        let mut grab = theorem();
        grab["actions"][0]["name"] = json!("Grab");
        assert!(problems(&dir, grab).contains(
            &"MutexProof: the action Grab is defined by no module the theorem reads".to_string()
        ));
        let mut owners = theorem();
        owners["invariant"]["parts"][1] = json!("Owners");
        assert!(problems(&dir, owners).contains(
            &"MutexProof: the part Owners is defined by no module the theorem reads".to_string()
        ));
        let mut bare = theorem();
        bare["actions"][0]["params"] = json!([]);
        assert!(problems(&dir, bare).contains(
            &"MutexProof: the action Acquire is given 0 argument(s), and is defined with 1 (line 8)"
                .to_string()
        ));
    }

    /// Turns red if the part a run takes out, or a hint, names what the
    /// theorem does not declare and is let through.
    #[test]
    fn the_part_taken_out_and_the_hints_name_what_the_theorem_declares() {
        let dir = formal(MUTEX);
        let mut nobody = theorem();
        nobody["without"] = json!("Nobody");
        assert!(problems(&dir, nobody)
            .contains(&"MutexProof: takes out Nobody, which is no part of Inv".to_string()));
        let mut stray = theorem();
        stray["hints"] = json!({"actions": {"Grab": {}}, "init": {"parts": {"Nobody": {}}}});
        let found = problems(&dir, stray);
        assert!(found.contains(
            &"MutexProof: gives hints to the action Grab, which it does not declare".to_string()
        ));
        assert!(found.contains(
            &"MutexProof: gives hints to the part Nobody, which it does not declare".to_string()
        ));
    }

    /// Turns red if a name the skeleton gives a module or a theorem may be one
    /// a person's module already has, so that tlapm would read another.
    #[test]
    fn a_name_the_skeleton_generates_is_its_own() {
        let dir = formal(&MUTEX.replacen("====\n", "InitInv == TRUE\n====\n", 1));
        std::fs::write(
            dir.path().join("MutexProofBase.tla"),
            "---- MODULE MutexProofBase ----\n====\n",
        )
        .expect("written");
        let found = declared(&manifest(vec![theorem(), theorem()]), dir.path());
        for expected in [
            "MutexProof: the skeleton names a theorem or a definition InitInv, which a module it \
             reads defines",
            "MutexProof: generates the module MutexProofBase, and a module of that name is \
             beside the manifest or is the judge's",
            "MutexProof: generates the module MutexProof, which MutexProof generates too",
        ] {
            assert!(
                found.contains(&expected.to_string()),
                "{expected}\n{found:#?}"
            );
        }
    }

    #[test]
    fn the_assumptions_are_a_module_beside_the_manifest_and_its_facts() {
        let dir = formal(MUTEX);
        let mut fact = theorem();
        fact["assumptions"]["facts"] = json!(["Nothing"]);
        assert!(problems(&dir, fact)
            .contains(&"MutexProof: MutexAssumptions states no fact named Nothing".to_string()));
        let mut absent = theorem();
        absent["assumptions"]["module"] = json!("Absent");
        assert!(problems(&dir, absent)
            .contains(&"MutexProof: Absent: no Absent.tla beside the manifest".to_string()));
    }

    /// Turns red if an omission in a lemma, or an assumption outside the
    /// assumptions module, is not found in a module the skeleton reads, or the
    /// assumptions module's own is.
    #[test]
    fn what_a_proof_takes_on_trust_is_found_in_every_module_it_reads() {
        let dir = formal(&MUTEX.replacen("====\n", "ASSUME Procs # {}\n====\n", 1));
        let mut library = Library::of(dir.path());
        library.add(
            "MutexLemmas",
            "---- MODULE MutexLemmas ----\nEXTENDS Mutex\nTHEOREM L1 == TRUE\nPROOF OMITTED\n====\n",
        );
        library.add(
            "MutexProof",
            "---- MODULE MutexProof ----\nEXTENDS Mutex, MutexAssumptions, MutexLemmas\n====\n",
        );
        let mut stated: Theorem = serde_json::from_value(theorem()).expect("a theorem");
        stated.lemmas = vec!["MutexLemmas".to_string()];
        assert_eq!(
            taken_on_trust(&stated, &library),
            [
                "Mutex.tla:16: ASSUME outside the assumptions module MutexAssumptions",
                "MutexLemmas.tla:4: OMITTED"
            ]
        );
    }

    #[test]
    fn the_variables_of_a_model_are_those_of_what_it_extends_first() {
        let mut library = Library::default();
        library.add("Base", "---- MODULE Base ----\nVARIABLES a\n====\n");
        library.add(
            "M",
            "---- MODULE M ----\nEXTENDS Base, Naturals\nVARIABLE b\n====\n",
        );
        assert_eq!(library.variables_of("M"), ["a", "b"]);
    }
}
