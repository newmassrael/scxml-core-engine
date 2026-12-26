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
//!
//! A part of the invariant may range over a set, and the type invariant may be
//! declared by its parts (docs/adr/0221, D1 and D2); the definitions of both
//! are held to the conjunction the declaration reads, word for word
//! ([`tla_lex`] reads the words, and no formula is parsed). A theorem may
//! declare the bound of z3's work on every obligation of its skeleton
//! (docs/adr/0221, D3), in the spelling of the pinned tlapm.
//!
//! A theorem may rest on a Houdini record of its model (docs/adr/0156, D9;
//! docs/adr/0179, "Amended 2026-12-06: a theorem rests on Houdini's
//! record"): its invariant is then the largest inductive subset the manifest
//! records for that entry, read here ([`resolve`]) and never copied, the
//! candidates its type invariant names as its parts the type invariant's
//! parts and the rest the invariant's. Such a theorem is of the module the
//! entry's candidates are of, its actions are the entry's, and it is stated
//! at the constants of the entry's configuration, which the skeleton assumes
//! in a module of its own: the record is of those constants, and a part taken
//! out there is a protocol the record does not speak of.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::document_model::semantics_read_by;
use super::houdini::Houdini;
use super::inductive::is_name;
use super::iteration::Reader;
use super::models::{
    constants_config, files_with, listed, read, unknown_keys, Manifest, Model, Records,
};
use super::tla_lex::{self, Module, Token};
use super::tlaps::{RLIMIT_MAX, RLIMIT_UNIT};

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
    "budget",
    "opens",
    "owed",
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
    pub type_invariant: TypeInvariant,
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
    /// The bound of z3's work on every obligation of the skeleton; the
    /// judge's default where none is declared (docs/adr/0217, D2).
    #[serde(default)]
    pub budget: Option<Budget>,
    /// What each proof of the skeleton opens: what it names, unless the entry
    /// declares that it opens what that reaches (docs/adr/0179, "Amended
    /// 2026-12-14").
    #[serde(default)]
    pub opens: Opens,
    /// What proving the theorem waits on, where it is written and has never
    /// been proved whole: an open obligation, which the judge reports and
    /// reads with SANY and does not prove unless `--only` names it, and
    /// which records no count of obligations until a run proves it whole
    /// (docs/adr/0179, "Amended 2026-12-14: a theorem written and never
    /// proved is owed").
    #[serde(default)]
    pub owed: Option<String>,
    /// The constants of the configuration a theorem that rests on a Houdini
    /// record is stated at, each a name and the value the configuration gives
    /// it, in its order: read by [`resolve`], never by the manifest.
    #[serde(skip)]
    pub configured: Vec<(String, String)>,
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

/// An invariant, `TypeOK /\ C1 /\ .. /\ Cn /\ \A x \in S : P1(x) /\ .. /\
/// Pm(x)`, by its name and its parts: those of no argument first, then
/// those over a set, the parts over one set together (docs/adr/0221, D1); or
/// the subset a Houdini entry of the model records, by the entry's
/// configuration, whose candidates the type invariant names as its parts are
/// the type invariant's parts and whose others are the invariant's.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invariant {
    pub name: String,
    /// The parts, in order: stated, or read from the record the invariant
    /// rests on ([`resolve`]).
    #[serde(default)]
    pub parts: Vec<Part>,
    /// The configuration of the model's Houdini entry whose recorded subset
    /// the invariant is.
    #[serde(default)]
    pub houdini: Option<String>,
}

impl Invariant {
    /// The name of each part, in order.
    pub fn part_names(&self) -> Vec<&str> {
        self.parts.iter().map(|part| part.name.as_str()).collect()
    }
}

/// A part of an invariant: a name of no argument, a conjunct of the
/// invariant; or a name of one argument over a set, `P`, whose conjunct is
/// `P(x)` for every `x` of the set (docs/adr/0221, D1). Declared as the
/// name, or as `{"name": "P", "over": {"name": "j", "set": "S"}}`, where `j`
/// names the element each cell of the part is proved at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub over: Option<Param>,
}

/// A part over a set, as a manifest declares it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartOver {
    name: String,
    over: Param,
}

impl<'de> Deserialize<'de> for Part {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::String(name) => Ok(Part { name, over: None }),
            declared => {
                let PartOver { name, over } = serde_json::from_value(declared).map_err(|e| {
                    <D::Error as serde::de::Error>::custom(format!(
                        "a part is a name, or {{\"name\", \"over\": {{\"name\", \"set\"}}}}: {e}"
                    ))
                })?;
                Ok(Part {
                    name,
                    over: Some(over),
                })
            }
        }
    }
}

/// The parts over one set: the set and the element its first part names, and
/// the name of each part, in order.
pub type Group<'p> = (&'p Param, Vec<&'p str>);

/// The parts of `parts` over a set, grouped by the set, each group where its
/// first part stands and its parts in their order.
pub fn groups<'p>(parts: impl IntoIterator<Item = &'p Part>) -> Vec<Group<'p>> {
    let mut found: Vec<Group<'p>> = Vec::new();
    for part in parts {
        let Some(over) = &part.over else {
            continue;
        };
        match found.iter().position(|(first, _)| first.set == over.set) {
            Some(at) => found[at].1.push(part.name.as_str()),
            None => found.push((over, vec![part.name.as_str()])),
        }
    }
    found
}

/// The type invariant, the first conjunct of the invariant: by its name, or
/// by its name and the parts it is the conjunction of, `TypeOK == TV1 /\ ..
/// /\ TVn`, each a cell of its own (docs/adr/0221, D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInvariant {
    pub name: String,
    /// Its parts, in order; none where it is declared by its name.
    pub parts: Vec<String>,
}

/// A type invariant by its parts, as a manifest declares it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TypeParts {
    name: String,
    parts: Vec<String>,
}

impl<'de> Deserialize<'de> for TypeInvariant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let refused = |why: String| {
            <D::Error as serde::de::Error>::custom(format!(
                "a type invariant is a name, or {{\"name\", \"parts\"}} of at least one part: {why}"
            ))
        };
        match Value::deserialize(deserializer)? {
            Value::String(name) => Ok(TypeInvariant {
                name,
                parts: Vec::new(),
            }),
            declared => {
                let TypeParts { name, parts } =
                    serde_json::from_value(declared).map_err(|e| refused(e.to_string()))?;
                if parts.is_empty() {
                    return Err(refused(format!("{name} names none")));
                }
                Ok(TypeInvariant { name, parts })
            }
        }
    }
}

impl TypeInvariant {
    /// The cells of the type invariant: its parts, or itself where it has
    /// none.
    pub fn cells(&self) -> Vec<&str> {
        if self.parts.is_empty() {
            vec![self.name.as_str()]
        } else {
            self.parts.iter().map(String::as_str).collect()
        }
    }

    /// Every definition a leaf is given of it: its name, then its parts.
    pub fn definitions(&self) -> Vec<&str> {
        std::iter::once(self.name.as_str())
            .chain(self.parts.iter().map(String::as_str))
            .collect()
    }
}

/// The bound of z3's work a theorem declares for every obligation of its
/// skeleton, as the pinned tlapm spells it in `SMTT("rN")`: N units of
/// [`RLIMIT_UNIT`] (docs/adr/0221, D3).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub smt: String,
}

impl Budget {
    /// The units `smt` declares, where it is `r` and a count from 1 whose
    /// resource units z3 counts to, written with no leading zero.
    pub fn units(&self) -> Option<u64> {
        let digits = self.smt.strip_prefix('r')?;
        if digits.is_empty()
            || digits.starts_with('0')
            || !digits.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let units: u64 = digits.parse().ok()?;
        (units.checked_mul(RLIMIT_UNIT)? <= RLIMIT_MAX).then_some(units)
    }
}

/// What each proof of a theorem's skeleton opens (docs/adr/0179, "Amended
/// 2026-12-14"). TLAPS keeps every definition hidden that a proof does not
/// name after `DEF`, so what a proof names is all its obligation holds of the
/// modules; a proof that opens more carries more, and an obligation within
/// z3's budget can be moved past it by a definition no step asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Opens {
    /// The definitions its step names and no other: the action or the initial
    /// predicate, the part, the type invariant, and the definitions the
    /// entry's hints name for it.
    #[default]
    Named,
    /// Those, and every definition of the model's module and of the modules
    /// it extends that they reach, each one a proof leaves closed (a stage, a
    /// table, a definition too long written out) cited by its lemmas, which
    /// the base states ([`super::tlaps_skeleton::Definitions`]): for a model
    /// a person does not write, a flat module, whose steps no hint names.
    Reached,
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

/// A parameter of an action, or the element a part over a set is proved at:
/// its name, and the set, an expression of the model, it ranges over.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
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
    /// Whether the invariant is a Houdini record, which the skeleton defines
    /// with its type invariant.
    pub fn rests_on_houdini(&self) -> bool {
        self.invariant.houdini.is_some()
    }

    /// The module of the skeleton that assumes the constants of the
    /// configuration a theorem resting on a Houdini record is stated at.
    pub fn constants_module(&self) -> String {
        format!("{}Constants", self.module)
    }

    /// The assumption that module states, which every proof cites.
    pub fn configured_fact(&self) -> String {
        format!("{}Configured", self.module)
    }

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

    /// Every module of the skeleton: the module of the constants, where the
    /// theorem rests on a Houdini record, the base, and the top one last.
    pub fn generated_modules(&self) -> Vec<String> {
        let mut modules = Vec::new();
        if self.rests_on_houdini() {
            modules.push(self.constants_module());
        }
        modules.push(self.base_module());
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

    /// Every name the skeleton gives a theorem or an assumption.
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
        if self.rests_on_houdini() {
            names.push(self.configured_fact());
        }
        names
    }

    /// The invariant with the part `without` names taken out, which the
    /// base module of the run that takes it out defines.
    pub fn reduced_invariant(&self) -> String {
        format!("{}Without{}", self.invariant.name, self.without)
    }

    /// The invariant as its declaration reads it, on one line: the type
    /// invariant, each part of no argument, and for each set the quantifier
    /// over its parts at the element the first of them names.
    pub fn declared_invariant(&self) -> String {
        let mut conjuncts = vec![self.type_invariant.name.clone()];
        conjuncts.extend(
            self.invariant
                .parts
                .iter()
                .filter(|part| part.over.is_none())
                .map(|part| part.name.clone()),
        );
        for (over, parts) in groups(&self.invariant.parts) {
            let at: Vec<String> = parts
                .iter()
                .map(|part| format!("{part}({})", over.name))
                .collect();
            conjuncts.push(format!(
                "\\A {} \\in {} : {}",
                over.name,
                over.set,
                at.join(" /\\ ")
            ));
        }
        conjuncts.join(" /\\ ")
    }

    /// The modules of the theorem a person writes: its assumptions and its
    /// lemmas.
    pub fn written_modules(&self) -> Vec<String> {
        let mut modules = vec![self.assumptions.module.clone()];
        modules.extend(self.lemmas.iter().cloned());
        modules
    }

    /// Whether the theorem is owed: written, and never proved whole.
    pub fn is_owed(&self) -> bool {
        self.owed.is_some()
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
/// beside the manifest, the judge's own modules of the semantics as tlapm
/// reads them, and the modules of a skeleton once it is printed.
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub texts: BTreeMap<String, String>,
    pub read: BTreeMap<String, Module>,
    /// The modules beside the manifest, which a person writes.
    pub beside: BTreeSet<String>,
}

impl Library {
    /// The modules of `formal` and of the semantics, the semantics as tlapm
    /// reads it (`document_model::semantics_read_by`).
    pub fn of(formal: &Path) -> Self {
        let mut library = Self::default();
        for (module, text) in semantics_read_by(Reader::Prover) {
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

    /// The modules of `formal` and of the semantics, with each module a
    /// models manifest imports (docs/adr/0220), by its file and its text as
    /// [`super::imports::Imported::files`] gives them: held with its text and
    /// not beside the manifest.
    pub fn importing(formal: &Path, imported: &[(String, String)]) -> Self {
        let mut library = Self::of(formal);
        for (file, text) in imported {
            if let Some(name) = file.strip_suffix(".tla") {
                library.add(name, text);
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

    /// The words of the definition of `name` in the first of `modules` that
    /// defines it.
    pub(crate) fn body(&self, modules: &[String], name: &str) -> Option<&[Token]> {
        modules
            .iter()
            .filter_map(|module| self.read.get(module))
            .find_map(|module| module.bodies.get(name))
            .map(Vec::as_slice)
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
/// `ASSUMPTION` of one that is not the theorem's assumptions module, nor,
/// for a theorem resting on a Houdini record, the skeleton's module of the
/// constants its configuration gives. The judge's own modules of the
/// semantics are read as any other: what a proof rests on is named in one
/// place, whoever wrote it. `library` holds the skeleton.
pub fn taken_on_trust(theorem: &Theorem, library: &Library) -> Vec<String> {
    let mut found = Vec::new();
    let constants = theorem
        .rests_on_houdini()
        .then(|| theorem.constants_module());
    for name in tla_lex::closure(&theorem.module, &library.read) {
        let module = &library.read[&name];
        for trusted in &module.omissions {
            found.push(format!("{name}.tla:{}: {}", trusted.line, trusted.word));
        }
        if name != theorem.assumptions.module && constants.as_ref() != Some(&name) {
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

/// The standard module of Apalache's that tlapm cannot read: the tuple
/// binders of its definitions stop tlapm before a proof (docs/adr/0179,
/// "Amended 2026-12-06: the proof side reads core TLA+"). The semantics reads
/// its folds through `Iteration`, whose text for tlapm reads it not.
const UNPROVABLE_MODULE: &str = "Apalache";

/// The word that declares an operator recursive, which tlapm cannot read: the
/// pinned tlapm ends with `Expr.Anon: Recursive` on every module that reads a
/// module holding one (docs/adr/0179, "Amended 2026-12-06: the proof side
/// reads core TLA+"). A recursion tlapm reads is a function defined by
/// recursion, as the folds of `Iteration` are in the text tlapm reads.
const UNPROVABLE_WORD: &str = "RECURSIVE";

/// The line of the first word of `text` that declares an operator recursive,
/// its comments and its strings left out; none where it declares none.
fn declared_recursion(text: &str) -> Option<usize> {
    tla_lex::lex(text)
        .into_iter()
        .find(
            |lexeme| matches!(&lexeme.token, tla_lex::Token::Word(word) if word == UNPROVABLE_WORD),
        )
        .map(|lexeme| lexeme.line)
}

/// A theorem as the judge proves it: the module it is of, and the theorem
/// with what rests on a Houdini record read from the record.
#[derive(Debug, Clone)]
pub struct Resolved {
    /// The module the theorem is of, which its skeleton's base extends.
    pub of: String,
    pub theorem: Theorem,
}

/// The one Houdini entry of `model` at `config`, which a theorem rests on.
pub fn houdini_of<'m>(model: &'m Model, config: &str) -> Result<&'m Houdini, String> {
    let mut at = model.houdini.iter().filter(|entry| entry.config == config);
    match (at.next(), at.next()) {
        (Some(entry), None) => Ok(entry),
        (None, _) => Err(format!(
            "rests on the Houdini entry at {config}, which {} declares none of",
            model.module
        )),
        (Some(_), Some(_)) => Err(format!(
            "rests on the Houdini entry at {config}, which {} declares more than once",
            model.module
        )),
    }
}

/// `theorem` of `model` as it is proved, the modules beside the manifest in
/// `formal`: as it is stated, and of the model's module, where it rests on no
/// Houdini record; else of the module the entry's candidates are of, the
/// parts of its type invariant the candidates of the subset the entry
/// records that the type invariant names, the parts of its invariant the
/// rest of the subset, each in the subset's order, and stated at the
/// constants of the entry's configuration. A record that is not there is no
/// invariant, nor one that types no variable, and a constant whose value is
/// no expression is nothing a proof can assume.
pub fn resolve(model: &Model, theorem: &Theorem, formal: &Path) -> Result<Resolved, String> {
    let Some(config) = theorem.invariant.houdini.as_deref() else {
        return Ok(Resolved {
            of: model.module.clone(),
            theorem: theorem.clone(),
        });
    };
    let entry = houdini_of(model, config)?;
    let Some(subset) = &entry.subset else {
        return Err(format!(
            "rests on the subset Houdini finds at {config}, which the manifest records none \
             of: run formal models --record and read the diff"
        ));
    };
    let typed = &theorem.type_invariant.parts;
    let mut resolved = theorem.clone();
    resolved.type_invariant.parts = subset
        .iter()
        .filter(|candidate| typed.contains(candidate))
        .cloned()
        .collect();
    if resolved.type_invariant.parts.is_empty() {
        return Err(format!(
            "rests on the subset Houdini records at {config}, which holds no part of the type \
             invariant {}: a variable it does not type is typed by nothing the proof reads",
            theorem.type_invariant.name
        ));
    }
    resolved.invariant.parts = subset
        .iter()
        .filter(|candidate| !typed.contains(candidate))
        .map(|candidate| Part {
            name: candidate.clone(),
            over: None,
        })
        .collect();
    resolved.configured = configured(&read(&formal.join(config)))
        .map_err(|problem| format!("{config}: {problem}"))?;
    Ok(Resolved {
        of: entry.module_of(model).to_string(),
        theorem: resolved,
    })
}

/// The constants the CONSTANTS of a configuration give, each its name and its
/// value, in the configuration's order; or why one is no value a proof can
/// assume: an operator put in place of a constant, or a model value of
/// TLC's, which names nothing of the module.
pub fn configured(config_text: &str) -> Result<Vec<(String, String)>, String> {
    let mut found = Vec::new();
    for line in constants_config(config_text).lines() {
        let line = line
            .strip_prefix("CONSTANTS")
            .or_else(|| line.strip_prefix("CONSTANT"))
            .unwrap_or(line)
            .trim();
        if line.is_empty() {
            continue;
        }
        if line.contains("<-") {
            return Err(format!(
                "puts {line} in place of a constant, which is no value a proof can assume"
            ));
        }
        let Some((name, value)) = line.split_once('=') else {
            return Err(format!(
                "gives {line:?}, which is no constant and its value"
            ));
        };
        let (name, value) = (name.trim(), value.trim());
        if !is_name(name) || value.is_empty() {
            return Err(format!(
                "gives {line:?}, which is no constant and its value"
            ));
        }
        if let Some(word) = model_value(value) {
            return Err(format!(
                "gives {name} the model value {word}, which names nothing a proof can assume"
            ));
        }
        found.push((name.to_string(), value.to_string()));
    }
    Ok(found)
}

/// The first word of `value`, outside its strings, that TLC reads as a model
/// value: a name but `TRUE` and `FALSE`.
fn model_value(value: &str) -> Option<String> {
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut escaped = false;
            for inner in chars.by_ref() {
                if escaped {
                    escaped = false;
                } else if inner == '\\' {
                    escaped = true;
                } else if inner == '"' {
                    break;
                }
            }
        } else if c.is_ascii_alphanumeric() || c == '_' {
            let mut word = String::from(c);
            while let Some(&next) = chars.peek() {
                if !(next.is_ascii_alphanumeric() || next == '_') {
                    break;
                }
                word.push(next);
                chars.next();
            }
            let number = word.chars().all(|d| d.is_ascii_digit());
            if !number && word != "TRUE" && word != "FALSE" {
                return Some(word);
            }
        }
    }
    None
}

/// The lemma modules the theorems of `manifest` declare, each once. A lemma
/// module is written in the proof language over the library of the TLAPS that
/// proves it (`TLAPS`, `NaturalsInduction`), and no run of TLC reads it: the
/// judge of theorems reads it with that library (docs/adr/0179, D2).
pub fn lemma_modules(manifest: &Manifest) -> BTreeSet<String> {
    manifest
        .models
        .iter()
        .flat_map(|model| &model.theorems)
        .flat_map(|theorem| theorem.lemmas.iter().cloned())
        .collect()
}

/// What is wrong with the theorems of `manifest`, each as one line. The
/// count of obligations is not read here: the judge of models reads no proof,
/// and the judge of theorems asks for it ([`super::tlaps`]). The subset of a
/// Houdini entry a theorem rests on is read where `records` reads it: a
/// judgement that writes it holds nothing to the one it replaces.
pub fn declared(manifest: &Manifest, formal: &Path, records: Records) -> Vec<String> {
    let library = Library::of(formal);
    let mut problems = Vec::new();
    let mut generated: BTreeMap<String, String> = BTreeMap::new();
    for model in &manifest.models {
        for theorem in &model.theorems {
            problems.extend(declared_one(model, theorem, &library, formal, records));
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

/// What is wrong with the order of a theorem's parts (docs/adr/0221, D1), each
/// as one line: a part of no argument after a part over a set, the parts over
/// one set apart, or naming its element otherwise, and an element an action
/// names a parameter, which a cell's `NEW` would declare twice.
fn grouping_problems(theorem: &Theorem) -> Vec<String> {
    let mut problems = Vec::new();
    let mut runs: Vec<(&str, &str)> = Vec::new();
    for part in &theorem.invariant.parts {
        let Some(over) = &part.over else {
            if let Some((set, _)) = runs.last() {
                problems.push(format!(
                    "the part {} takes no argument and follows a part over {set}: the parts over \
                     a set come after every part of no argument",
                    part.name
                ));
            }
            continue;
        };
        match runs.last().copied() {
            Some((set, element)) if set == over.set => {
                if element != over.name {
                    problems.push(format!(
                        "the part {} names the element of {} {}, and the part before it {element}: \
                         the parts over one set name its element once",
                        part.name, over.set, over.name
                    ));
                }
            }
            _ if runs.iter().any(|(set, _)| *set == over.set) => problems.push(format!(
                "the part {} is over {}, and is not beside the other parts over it",
                part.name, over.set
            )),
            _ => runs.push((over.set.as_str(), over.name.as_str())),
        }
    }
    for (set, element) in &runs {
        for action in &theorem.actions {
            if action.params.iter().any(|param| param.name == *element) {
                problems.push(format!(
                    "the parts over {set} name their element {element}, which the action {} names \
                     a parameter: a cell declares its element NEW beside the action's",
                    action.name
                ));
            }
        }
    }
    problems
}

/// A word a definition holds where a declaration reads it: a word of TLA+,
/// or the element of the group of parts over a set at that index, which may
/// be any name, the same throughout its group.
enum Wanted {
    Word(Token),
    Element(usize),
}

/// The words of a theorem's invariant as its declaration reads it, as
/// [`conjoined_words`] reads them: the type invariant, each part of no
/// argument, then for each set `\A x \in S : P1(x) /\ .. /\ Pm(x)`.
fn invariant_words(theorem: &Theorem) -> Vec<Wanted> {
    let word = |name: &str| Wanted::Word(Token::Word(name.to_string()));
    let mut wanted = vec![word(&theorem.type_invariant.name)];
    wanted.extend(
        theorem
            .invariant
            .parts
            .iter()
            .filter(|part| part.over.is_none())
            .map(|part| word(&part.name)),
    );
    for (at, (over, parts)) in groups(&theorem.invariant.parts).into_iter().enumerate() {
        wanted.push(Wanted::Word(Token::Backslash("\\A".to_string())));
        wanted.push(Wanted::Element(at));
        wanted.push(Wanted::Word(Token::Backslash("\\in".to_string())));
        let set: Vec<Token> = tla_lex::lex(&over.set)
            .into_iter()
            .map(|lexeme| lexeme.token)
            .collect();
        wanted.extend(conjoined_words(&set).into_iter().map(Wanted::Word));
        wanted.push(Wanted::Word(Token::Symbol(":".to_string())));
        for part in parts {
            wanted.push(word(part));
            wanted.push(Wanted::Element(at));
        }
    }
    wanted
}

/// The words of a formula read as a conjunction: each `/\` and `\land` and
/// each parenthesis left out, and `\forall` read as `\A`, so a conjunction
/// on one line, as a list of bullets or in parentheses reads as the same
/// words. A bullet written against the word after it (`/\TypeOK`) is read
/// as TLA+ reads it, the bullet and then the word.
fn conjoined_words(words: &[Token]) -> Vec<Token> {
    let mut read = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match (&words[at], words.get(at + 1)) {
            (Token::Symbol(slash), Some(Token::Symbol(back))) if slash == "/" && back == "\\" => {
                at += 2;
            }
            (Token::Symbol(slash), Some(Token::Backslash(joined))) if slash == "/" => {
                read.push(Token::Word(joined[1..].to_string()));
                at += 2;
            }
            (Token::Backslash(and), _) if and == "\\land" => at += 1,
            (Token::Backslash(all), _) if all == "\\forall" => {
                read.push(Token::Backslash("\\A".to_string()));
                at += 1;
            }
            (Token::Symbol(bracket), _) if bracket == "(" || bracket == ")" => at += 1,
            (token, _) => {
                read.push(token.clone());
                at += 1;
            }
        }
    }
    read
}

/// Whether `body`, the words of a definition, read as [`conjoined_words`]
/// reads them, are the words `wanted`.
fn holds_words(body: &[Token], wanted: &[Wanted]) -> bool {
    let read = conjoined_words(body);
    if read.len() != wanted.len() {
        return false;
    }
    let mut elements: BTreeMap<usize, &str> = BTreeMap::new();
    read.iter()
        .zip(wanted)
        .all(|(word, want)| match (word, want) {
            (_, Wanted::Word(token)) => word == token,
            (Token::Word(name), Wanted::Element(group)) => {
                *elements.entry(*group).or_insert(name.as_str()) == name.as_str()
            }
            _ => false,
        })
}

/// The names a theorem cites by, which are a name of the model or one read
/// through an instance (`P!Init`).
fn is_cited_name(text: &str) -> bool {
    !text.is_empty() && text.split('!').all(is_name)
}

/// What is wrong with one theorem of `model`, each as one line, the modules beside
/// the manifest in `formal`.
fn declared_one(
    model: &Model,
    theorem: &Theorem,
    library: &Library,
    formal: &Path,
    records: Records,
) -> Vec<String> {
    let mut problems = Vec::new();
    let mut say = |problem: String| problems.push(format!("{}: {problem}", theorem.module));
    let unknown = unknown_keys(&theorem.other, THEOREM_KEYS);
    if !unknown.is_empty() {
        say(format!(
            "unknown keys {}",
            listed(&unknown.into_iter().collect())
        ));
    }
    // The Houdini record the invariant rests on, where it rests on one, and
    // the theorem as it is proved: its parts read from that record.
    let entry = match theorem.invariant.houdini.as_deref() {
        None => None,
        Some(config) => match houdini_of(model, config) {
            Ok(entry) => Some(entry),
            Err(problem) => {
                say(problem);
                None
            }
        },
    };
    let resolved = resolve(model, theorem, formal);
    let stated: &Theorem = match &resolved {
        Ok(resolved) => &resolved.theorem,
        Err(problem) => {
            // A record absent is what a judgement that writes it writes.
            let written = records == Records::Written && entry.is_some_and(|e| e.subset.is_none());
            if entry.is_some() && !written {
                say(problem.clone());
            }
            theorem
        }
    };
    let of: &str = entry.map_or(model.module.as_str(), |entry| entry.module_of(model));
    // The parts are known where they are stated, and where the record they
    // are read from is there.
    let parts_known = !theorem.rests_on_houdini() || resolved.is_ok();
    match entry {
        Some(entry) => {
            let config = &entry.config;
            if !theorem.invariant.parts.is_empty() {
                say(format!(
                    "states the parts {} and rests on the subset Houdini records at {config}, \
                     which are its parts",
                    listed(
                        &theorem
                            .invariant
                            .part_names()
                            .into_iter()
                            .map(str::to_string)
                            .collect()
                    )
                ));
            }
            if theorem.type_invariant.parts.is_empty() {
                say(format!(
                    "declares the type invariant {} by its name and rests on the Houdini entry \
                     at {config}: its parts are the candidates that give the variables their \
                     types (docs/adr/0221, D2)",
                    theorem.type_invariant.name
                ));
            }
            for typed in &theorem.type_invariant.parts {
                if !entry.candidates.contains(typed) {
                    say(format!(
                        "names {typed} a part of the type invariant, which is no candidate of \
                         the Houdini entry at {config}"
                    ));
                }
            }
            if !same_actions(&theorem.actions, &entry.actions) {
                say(format!(
                    "declares other actions than the Houdini entry at {config} it rests on: the \
                     case split of its proof is the obligations of the subset, one an action"
                ));
            }
            if !entry
                .needed
                .iter()
                .any(|run| run.without == theorem.without)
            {
                say(format!(
                    "takes out {}, which no run of the Houdini entry at {config} takes out: a \
                     part is shown to hold the proof up by the candidate the run without it \
                     loses (docs/adr/0115, D5)",
                    theorem.without
                ));
            }
            if let (Records::Read, Some(subset)) = (records, &entry.subset) {
                for property in &theorem.implies {
                    if entry.candidates.contains(property) && !subset.contains(property) {
                        say(format!(
                            "implies {property}, a candidate the subset recorded at {config} \
                             does not hold: a candidate the subset implies is in it, so this \
                             one is not implied"
                        ));
                    }
                }
            }
        }
        None if theorem.invariant.houdini.is_none() && theorem.invariant.parts.is_empty() => {
            say(format!(
                "states no part of {} and rests on no Houdini record",
                theorem.invariant.name
            ));
        }
        None => {}
    }
    let spec = &theorem.spec;
    let mut named: Vec<(&str, &str)> = vec![
        ("the module", theorem.module.as_str()),
        ("the specification", spec.name.as_str()),
        ("the initial predicate", spec.init.as_str()),
        ("the next-state relation", spec.next.as_str()),
        ("the tuple of variables", spec.vars.as_str()),
        ("the invariant", theorem.invariant.name.as_str()),
        ("the type invariant", theorem.type_invariant.name.as_str()),
        (
            "the assumptions module",
            theorem.assumptions.module.as_str(),
        ),
        ("the part taken out", theorem.without.as_str()),
    ];
    named.extend(
        stated
            .invariant
            .part_names()
            .into_iter()
            .map(|p| ("a part", p)),
    );
    named.extend(
        theorem
            .type_invariant
            .parts
            .iter()
            .map(|p| ("a part of the type invariant", p.as_str())),
    );
    named.extend(
        theorem
            .invariant
            .parts
            .iter()
            .filter_map(|p| p.over.as_ref())
            .map(|over| ("the element of a part", over.name.as_str())),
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
    let parts: Vec<&str> = stated.invariant.part_names();
    let type_parts: Vec<&str> = theorem
        .type_invariant
        .parts
        .iter()
        .map(String::as_str)
        .collect();
    for (what, repeated) in [
        ("parts", twice(parts.clone())),
        ("parts of the type invariant", twice(type_parts.clone())),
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
    let type_name = theorem.type_invariant.name.as_str();
    if parts.contains(&type_name) {
        say(format!(
            "{type_name} is the type invariant and a part; it is the first conjunct, before the parts"
        ));
    }
    if type_parts.contains(&type_name) {
        say(format!(
            "{type_name} is the type invariant and one of its own parts"
        ));
    }
    for part in type_parts.iter().filter(|part| parts.contains(*part)) {
        say(format!(
            "{part} is a part of the type invariant {type_name} and a part of {}",
            theorem.invariant.name
        ));
    }
    for problem in grouping_problems(theorem) {
        say(problem);
    }
    if let Some(budget) = &theorem.budget {
        if budget.units().is_none() {
            say(format!(
                "declares the budget {:?} of z3's work, which is no \"rN\" of N from 1 to {} \
                 (docs/adr/0221, D3)",
                budget.smt,
                RLIMIT_MAX / RLIMIT_UNIT
            ));
        }
    }
    if parts_known && !parts.contains(&theorem.without.as_str()) {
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
    if !library.read.contains_key(of) {
        // The judge of models names a declared module with no text, and the
        // judge of Houdini an entry's module with none.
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
    let mut starts = vec![of.to_string()];
    starts.extend(theorem.written_modules());
    let context = library.reads(&starts);
    for module in &context {
        let reads_unprovable = library.read.get(module).is_some_and(|read| {
            read.extends
                .iter()
                .chain(&read.instances)
                .any(|named| named == UNPROVABLE_MODULE)
        });
        if reads_unprovable {
            say(format!(
                "{module} reads Apalache's module {UNPROVABLE_MODULE}, which tlapm cannot read: \
                 a module a theorem reads takes no operator of it, and a fold of the \
                 semantics is read through Iteration"
            ));
        }
        if let Some(line) = library
            .texts
            .get(module)
            .map(String::as_str)
            .and_then(declared_recursion)
        {
            say(format!(
                "{module}.tla:{line} declares an operator {UNPROVABLE_WORD}, which tlapm cannot \
                 read: a module a theorem reads defines a recursion as a function defined by \
                 recursion, as the folds of Iteration are"
            ));
        }
    }
    let mut definitions: Vec<(&str, &str, usize)> = vec![
        ("the specification", spec.name.as_str(), 0),
        ("the initial predicate", spec.init.as_str(), 0),
        ("the next-state relation", spec.next.as_str(), 0),
        ("the tuple of variables", spec.vars.as_str(), 0),
    ];
    // The invariant and the type invariant of a theorem that rests on a
    // Houdini record are the skeleton's, defined from the record.
    if !theorem.rests_on_houdini() {
        definitions.extend([
            ("the invariant", theorem.invariant.name.as_str(), 0),
            ("the type invariant", type_name, 0),
        ]);
    }
    definitions.extend(
        stated
            .invariant
            .parts
            .iter()
            .map(|p| ("the part", p.name.as_str(), usize::from(p.over.is_some()))),
    );
    definitions.extend(
        type_parts
            .iter()
            .map(|p| ("the part of the type invariant", *p, 0)),
    );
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
    // docs/adr/0221, D1 and D2: the invariant and a type invariant by its
    // parts are defined as the conjunctions their declarations read.
    // A theorem that rests on a Houdini record defines both in its skeleton,
    // from the record, and the model defines neither.
    let defined_by_model = !theorem.rests_on_houdini();
    if let Some(body) = library
        .body(&context, &theorem.invariant.name)
        .filter(|_| defined_by_model)
    {
        if !holds_words(body, &invariant_words(theorem)) {
            say(format!(
                "the invariant {} is defined otherwise than its declaration reads it, {}: the \
                 type invariant, each part of no argument, then one quantifier over each set's \
                 parts, in the order declared (docs/adr/0221, D1)",
                theorem.invariant.name,
                theorem.declared_invariant()
            ));
        }
    }
    if defined_by_model && !type_parts.is_empty() {
        if let Some(body) = library.body(&context, type_name) {
            let wanted: Vec<Wanted> = type_parts
                .iter()
                .map(|part| Wanted::Word(Token::Word(part.to_string())))
                .collect();
            if !holds_words(body, &wanted) {
                say(format!(
                    "the type invariant {type_name} is defined otherwise than as the conjunction \
                     of its parts, {} (docs/adr/0221, D2)",
                    type_parts.join(" /\\ ")
                ));
            }
        }
    }
    let elements: BTreeSet<&str> = theorem
        .invariant
        .parts
        .iter()
        .filter_map(|part| part.over.as_ref())
        .map(|over| over.name.as_str())
        .collect();
    for element in elements {
        let declared_there = context
            .iter()
            .filter_map(|module| library.read.get(module))
            .any(|module| {
                module.definitions.contains_key(element)
                    || module.variables.iter().any(|v| v == element)
                    || module.constants.iter().any(|c| c == element)
            });
        if declared_there {
            say(format!(
                "a part over a set names its element {element}, which a module the theorem \
                 reads declares or defines"
            ));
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
        .chain(stated.type_invariant.cells())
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
    if parts_known {
        for cell_hints in std::iter::once(&theorem.hints.init).chain(theorem.hints.actions.values())
        {
            stray.extend(
                cell_hints
                    .parts
                    .keys()
                    .filter(|p| !cells.contains(p.as_str()))
                    .map(|p| format!("the part {p}")),
            );
        }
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
    if theorem.rests_on_houdini() {
        taken.insert(theorem.invariant.name.clone());
        taken.insert(theorem.type_invariant.name.clone());
    }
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
    // docs/adr/0179, "Amended 2026-12-14": an owed theorem names what proving
    // it waits on, and a count is recorded only of a theorem a run proved
    // whole, which is owed no more.
    if let Some(owed) = &theorem.owed {
        if owed.trim().is_empty() {
            say("is owed and names nothing it waits on".to_string());
        }
        if let Some(count) = theorem.recorded_obligations() {
            say(format!(
                "is owed and records {count} obligation(s): a count is recorded only of a \
                 theorem a run proved whole, which is owed no more"
            ));
        }
    }
    problems
}

/// Whether `stated` are the actions of `entry`: the same names, in the same
/// order, each with the same parameters over the same sets.
fn same_actions(stated: &[Action], entry: &[Action]) -> bool {
    stated.len() == entry.len()
        && stated.iter().zip(entry).all(|(mine, theirs)| {
            mine.name == theirs.name
                && mine.params.len() == theirs.params.len()
                && mine
                    .params
                    .iter()
                    .zip(&theirs.params)
                    .all(|(p, q)| p.name == q.name && p.set == q.set)
        })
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
        declared(&manifest(vec![theorem]), dir.path(), Records::Read)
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

    /// Turns red if the lemma modules of a manifest's theorems are not each
    /// named once, or a theorem's assumptions module is named among them.
    #[test]
    fn the_lemma_modules_are_those_the_theorems_declare() {
        let mut first = theorem();
        first["lemmas"] = json!(["MutexLemmas", "OrderLemmas"]);
        let mut second = theorem();
        second["module"] = json!("MutexProofAgain");
        second["lemmas"] = json!(["MutexLemmas"]);
        assert_eq!(
            lemma_modules(&manifest(vec![first, second])),
            BTreeSet::from(["MutexLemmas".to_string(), "OrderLemmas".to_string()])
        );
        assert_eq!(lemma_modules(&manifest(vec![theorem()])), BTreeSet::new());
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
        let found = declared(
            &manifest(vec![theorem(), theorem()]),
            dir.path(),
            Records::Read,
        );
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

    /// tlapm cannot read Apalache's module Apalache, and the semantics reads
    /// its folds through Iteration, whose text for tlapm does not read it.
    /// Turns red if a theorem whose model reads Apalache through a module it
    /// extends is let through to tlapm, or one whose model reads the folds of
    /// the semantics is refused for it.
    #[test]
    fn a_theorem_whose_model_reads_apalache_is_refused() {
        let dir = formal(&MUTEX.replacen("EXTENDS Naturals", "EXTENDS Naturals, Typed", 1));
        std::fs::write(
            dir.path().join("Typed.tla"),
            "---- MODULE Typed ----\nLOCAL INSTANCE Apalache\n====\n",
        )
        .expect("written");
        let refused = "MutexProof: Typed reads Apalache's module Apalache, which tlapm cannot \
                       read: a module a theorem reads takes no operator of it, and a fold of the \
                       semantics is read through Iteration";
        let found = problems(&dir, theorem());
        assert!(found.contains(&refused.to_string()), "{found:#?}");
        let dir = formal(&MUTEX.replacen("EXTENDS Naturals", "EXTENDS Naturals, Values", 1));
        let found = problems(&dir, theorem());
        assert!(
            !found
                .iter()
                .any(|problem| problem.contains("reads Apalache's module")),
            "{found:#?}"
        );
    }

    /// The pinned tlapm cannot read an operator declared `RECURSIVE`, and the
    /// semantics, as tlapm reads it, declares none. Turns red if a theorem whose
    /// model reads one through a module it extends is let through to tlapm, a
    /// comment that names the word is taken for one, or one whose model reads
    /// the folds of the semantics is refused for it.
    #[test]
    fn a_theorem_whose_model_reads_a_recursive_operator_is_refused() {
        let dir = formal(&MUTEX.replacen("EXTENDS Naturals", "EXTENDS Naturals, Summed", 1));
        std::fs::write(
            dir.path().join("Summed.tla"),
            "---- MODULE Summed ----\nEXTENDS Naturals\n\\* RECURSIVE in a comment is none\n\
             RECURSIVE Sum(_)\nSum(n) == IF n = 0 THEN 0 ELSE n + Sum(n - 1)\n====\n",
        )
        .expect("written");
        let refused = "MutexProof: Summed.tla:4 declares an operator RECURSIVE, which tlapm \
                       cannot read: a module a theorem reads defines a recursion as a function \
                       defined by recursion, as the folds of Iteration are";
        let found = problems(&dir, theorem());
        assert!(found.contains(&refused.to_string()), "{found:#?}");
        let dir = formal(&MUTEX.replacen("EXTENDS Naturals", "EXTENDS Naturals, Values", 1));
        let found = problems(&dir, theorem());
        assert!(
            !found.iter().any(|problem| problem.contains("RECURSIVE")),
            "{found:#?}"
        );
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

    const LINKS: &str = "---- MODULE Links ----\n\
        EXTENDS Naturals\n\
        CONSTANTS Links, Cap\n\
        VARIABLES state, sent, busy\n\
        vars == <<state, sent, busy>>\n\
        TState == state \\in [Links -> {\"closed\", \"open\"}]\n\
        TSent == sent \\in [Links -> 0..Cap]\n\
        TypeOK == TState /\\ TSent\n\
        Init == state = [k \\in Links |-> \"closed\"] /\\ sent = [k \\in Links |-> 0] /\\ busy = {}\n\
        Close(l) == state' = [state EXCEPT ![l] = \"closed\"] /\\ UNCHANGED <<sent, busy>>\n\
        Next == \\E l \\in Links : Close(l)\n\
        Spec == Init /\\ [][Next]_vars\n\
        Busy == busy = {k \\in Links : state[k] = \"open\"}\n\
        Quiet(k) == state[k] = \"closed\" => sent[k] = 0\n\
        Member(k) == k \\in busy => state[k] = \"open\"\n\
        Inv == /\\ TypeOK\n       /\\ Busy\n       /\\ \\A k \\in Links : Quiet(k) /\\ Member(k)\n\
        Silent == \\A k \\in Links : Quiet(k)\n\
        ====\n";
    const LINKS_ASSUMPTIONS: &str = "---- MODULE LinksAssumptions ----\n\
        EXTENDS Links\n\
        ASSUME Assumptions == Cap \\in Nat\n\
        ====\n";

    fn links(text: &str) -> WorkDir {
        let dir = WorkDir::new("test-theorems-links").expect("a working directory");
        std::fs::write(dir.path().join("Links.tla"), text).expect("written");
        std::fs::write(dir.path().join("LinksAssumptions.tla"), LINKS_ASSUMPTIONS)
            .expect("written");
        dir
    }

    fn links_theorem() -> Value {
        json!({
            "module": "LinksProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "parts": [
                "Busy",
                {"name": "Quiet", "over": {"name": "j", "set": "Links"}},
                {"name": "Member", "over": {"name": "j", "set": "Links"}}
            ]},
            "type_invariant": {"name": "TypeOK", "parts": ["TState", "TSent"]},
            "actions": [{"name": "Close", "params": [{"name": "l", "set": "Links"}]}],
            "assumptions": {"module": "LinksAssumptions", "facts": ["Assumptions"]},
            "implies": ["Silent"],
            "without": "Quiet",
            "budget": {"smt": "r5"},
            "obligations": 0
        })
    }

    fn links_problems(dir: &WorkDir, theorem: Value) -> Vec<String> {
        let manifest: Manifest = serde_json::from_value(json!({"v": 1, "models": [
            {"module": "Links", "runs": [], "theorems": [theorem]}
        ]}))
        .expect("a manifest");
        declared(&manifest, dir.path(), Records::Read)
    }

    /// Turns red if a theorem whose invariant has parts over a set, whose type
    /// invariant is declared by its parts and which declares a budget, each as
    /// its model defines it, is refused, or is read otherwise than declared.
    #[test]
    fn a_theorem_by_parts_over_a_set_and_of_its_type_invariant_is_declared() {
        let dir = links(LINKS);
        assert_eq!(links_problems(&dir, links_theorem()), Vec::<String>::new());
        let theorem: Theorem = serde_json::from_value(links_theorem()).expect("a theorem");
        assert_eq!(
            theorem.declared_invariant(),
            "TypeOK /\\ Busy /\\ \\A j \\in Links : Quiet(j) /\\ Member(j)"
        );
        assert_eq!(theorem.type_invariant.cells(), ["TState", "TSent"]);
        assert_eq!(
            theorem.type_invariant.definitions(),
            ["TypeOK", "TState", "TSent"]
        );
        assert_eq!(theorem.budget.as_ref().and_then(Budget::units), Some(5));
        let mut unknown = links_theorem();
        unknown["invariant"]["parts"][1]["over"] = json!({"name": "j", "sets": "Links"});
        assert!(serde_json::from_value::<Theorem>(unknown).is_err());
        let mut no_parts = links_theorem();
        no_parts["type_invariant"]["parts"] = json!([]);
        assert!(serde_json::from_value::<Theorem>(no_parts).is_err());
    }

    /// docs/adr/0179, "Amended 2026-12-14": a theorem's proofs open what they
    /// name unless its entry declares `"opens": "reached"`. Turns red if an
    /// entry that declares either word is refused, one that declares none is
    /// read as opening what its proofs reach, or another word is let through.
    #[test]
    fn a_theorem_opens_what_it_names_unless_its_entry_declares_reached() {
        let dir = links(LINKS);
        let read = |opens: Option<&str>| {
            let mut declared = links_theorem();
            if let Some(opens) = opens {
                declared["opens"] = json!(opens);
            }
            let opened = serde_json::from_value::<Theorem>(declared.clone())
                .map(|theorem| theorem.opens)
                .ok();
            (links_problems(&dir, declared), opened)
        };
        let none = Vec::<String>::new();
        assert_eq!(read(None), (none.clone(), Some(Opens::Named)));
        assert_eq!(read(Some("named")), (none.clone(), Some(Opens::Named)));
        assert_eq!(read(Some("reached")), (none, Some(Opens::Reached)));
        let mut other = links_theorem();
        other["opens"] = json!("everything");
        assert!(serde_json::from_value::<Theorem>(other).is_err());
    }

    /// Turns red if an owed theorem is not read as owed, one that names
    /// nothing it waits on or records a count of obligations is let through,
    /// or an owed theorem that records none is refused (docs/adr/0179,
    /// "Amended 2026-12-14: a theorem written and never proved is owed").
    #[test]
    fn an_owed_theorem_names_what_it_waits_on_and_records_no_count() {
        let dir = formal(MUTEX);
        let owed = |reason: &str, count: u64| {
            let mut declared = theorem();
            declared["owed"] = json!(reason);
            declared["obligations"] = json!(count);
            declared
        };
        let read: Theorem = serde_json::from_value(owed("its steps", 0)).expect("a theorem");
        assert!(read.is_owed());
        assert_eq!(read.owed.as_deref(), Some("its steps"));
        assert!(!serde_json::from_value::<Theorem>(theorem())
            .expect("a theorem")
            .is_owed());
        assert_eq!(problems(&dir, owed("its steps", 0)), Vec::<String>::new());
        assert_eq!(
            problems(&dir, owed(" ", 0)),
            ["MutexProof: is owed and names nothing it waits on"]
        );
        assert_eq!(
            problems(&dir, owed("its steps", 12)),
            [
                "MutexProof: is owed and records 12 obligation(s): a count is recorded only of \
              a theorem a run proved whole, which is owed no more"
            ]
        );
    }

    /// Turns red if an invariant or a type invariant whose definition is not
    /// the conjunction its declaration reads is let through to tlapm, or one
    /// that is, laid out another way, is refused.
    #[test]
    fn an_invariant_is_defined_as_the_conjunction_its_declaration_reads() {
        let group = "/\\ \\A k \\in Links : Quiet(k) /\\ Member(k)";
        let refusal = "LinksProof: the invariant Inv is defined otherwise than its declaration \
                       reads it, TypeOK /\\ Busy /\\ \\A j \\in Links : Quiet(j) /\\ Member(j)";
        for (written, refused) in [
            ("/\\ (\\A x \\in Links : (Quiet(x) /\\ Member(x)))", false),
            (
                "/\\ \\A k \\in Links : /\\ Quiet(k)\n                       /\\ Member(k)",
                false,
            ),
            ("/\\ \\A k \\in Links : Member(k) /\\ Quiet(k)", true),
            (
                "/\\ \\A k \\in Links : Quiet(k) /\\ Member(k) /\\ Busy",
                true,
            ),
            ("/\\ \\A k \\in Links : Quiet(k) /\\ Member(l)", true),
            ("/\\ \\A k \\in Links : LinkInv(k)", true),
        ] {
            let dir = links(&LINKS.replacen(group, written, 1));
            let found = links_problems(&dir, links_theorem());
            assert_eq!(
                found.iter().any(|p| p.starts_with(refusal)),
                refused,
                "{written}: {found:#?}"
            );
        }
        let dir = links(&LINKS.replacen("TypeOK == TState /\\ TSent", "TypeOK == TState", 1));
        assert!(links_problems(&dir, links_theorem()).contains(
            &"LinksProof: the type invariant TypeOK is defined otherwise than as the \
              conjunction of its parts, TState /\\ TSent (docs/adr/0221, D2)"
                .to_string()
        ));
        let dir = formal(&MUTEX.replacen(
            "Inv == TypeOK /\\ Owner /\\ LockHeld",
            "Inv == TypeOK /\\ LockHeld /\\ Owner",
            1,
        ));
        assert!(problems(&dir, theorem()).iter().any(|p| p.starts_with(
            "MutexProof: the invariant Inv is defined otherwise than its declaration reads it, \
             TypeOK /\\ Owner /\\ LockHeld:"
        )));
    }

    /// Turns red if a part over a set is let through out of its place, naming
    /// its element otherwise than the part before it, or by a name an action's
    /// parameter or the model already has; if a part of no argument is
    /// declared over a set or the other way round; or if a part of the type
    /// invariant is a part of the invariant too, or a hint is given to a type
    /// invariant that has no cell of its own.
    #[test]
    fn the_parts_over_a_set_come_last_together_naming_their_element_once() {
        let dir = links(LINKS);
        let refused = |edit: &dyn Fn(&mut Value), expected: &str| {
            let mut theorem = links_theorem();
            edit(&mut theorem);
            let found = links_problems(&dir, theorem);
            assert!(
                found.iter().any(|p| p.starts_with(expected)),
                "{expected}\n{found:#?}"
            );
        };
        refused(
            &|t| {
                t["invariant"]["parts"] = json!([
                    {"name": "Quiet", "over": {"name": "j", "set": "Links"}},
                    "Busy",
                    {"name": "Member", "over": {"name": "j", "set": "Links"}}
                ])
            },
            "LinksProof: the part Busy takes no argument and follows a part over Links: the \
             parts over a set come after every part of no argument",
        );
        refused(
            &|t| t["invariant"]["parts"][2]["over"]["name"] = json!("i"),
            "LinksProof: the part Member names the element of Links i, and the part before it \
             j: the parts over one set name its element once",
        );
        refused(
            &|t| {
                t["invariant"]["parts"][1]["over"]["name"] = json!("l");
                t["invariant"]["parts"][2]["over"]["name"] = json!("l");
            },
            "LinksProof: the parts over Links name their element l, which the action Close \
             names a parameter",
        );
        refused(
            &|t| {
                t["invariant"]["parts"][1]["over"]["name"] = json!("Cap");
                t["invariant"]["parts"][2]["over"]["name"] = json!("Cap");
            },
            "LinksProof: a part over a set names its element Cap, which a module the theorem \
             reads declares or defines",
        );
        refused(
            &|t| t["invariant"]["parts"][1] = json!("Quiet"),
            "LinksProof: the part Quiet is given 0 argument(s), and is defined with 1",
        );
        refused(
            &|t| {
                t["invariant"]["parts"][0] =
                    json!({"name": "Busy", "over": {"name": "j", "set": "Links"}})
            },
            "LinksProof: the part Busy is given 1 argument(s), and is defined with 0",
        );
        refused(
            &|t| t["type_invariant"]["parts"] = json!(["TState", "Busy"]),
            "LinksProof: Busy is a part of the type invariant TypeOK and a part of Inv",
        );
        refused(
            &|t| t["hints"] = json!({"actions": {"Close": {"parts": {"TypeOK": {}}}}}),
            "LinksProof: gives hints to the part TypeOK, which it does not declare",
        );
    }

    /// Turns red if a budget z3 would not be given as declared is let
    /// through: no `r`, no count, a count of none or past what z3 counts.
    #[test]
    fn a_budget_is_a_count_of_z3s_units_as_tlapm_spells_it() {
        let units = |smt: &str| {
            Budget {
                smt: smt.to_string(),
            }
            .units()
        };
        assert_eq!(units("r5"), Some(5));
        assert_eq!(units("r1431"), Some(1431));
        for refused in ["r0", "r05", "5", "r", "r1432", "R5", "r5.5", "r-1"] {
            assert_eq!(units(refused), None, "{refused}");
        }
        let dir = links(LINKS);
        let mut zero = links_theorem();
        zero["budget"] = json!({"smt": "r0"});
        assert!(links_problems(&dir, zero).contains(
            &"LinksProof: declares the budget \"r0\" of z3's work, which is no \"rN\" of N from 1 \
              to 1431 (docs/adr/0221, D3)"
                .to_string()
        ));
    }

    const COUNTER: &str = "---- MODULE Counter ----\n\
        EXTENDS Integers\n\
        CONSTANTS Bounded\n\
        VARIABLES x\n\
        vars == <<x>>\n\
        Init == x = 0\n\
        Up == x' = IF Bounded THEN 0 ELSE x + 1\n\
        Next == Up\n\
        Spec == Init /\\ [][Next]_vars\n\
        Typed == x \\in Int\n\
        AtLeastZero == x >= 0\n\
        AtMostThree == x <= 3\n\
        ====\n";
    const COUNTER_CONFIG: &str = "SPECIFICATION Spec\n\
        CONSTANTS\n    Bounded = TRUE \\* the counter is held at zero\n\
        INVARIANTS\n    AtLeastZero\n";

    /// A directory with a model whose Houdini entry is at Counter.cfg, and the
    /// module of what a theorem of it assumes.
    fn counter_formal() -> WorkDir {
        let dir = WorkDir::new("test-theorems").expect("a working directory");
        std::fs::write(dir.path().join("Counter.tla"), COUNTER).expect("written");
        std::fs::write(dir.path().join("Counter.cfg"), COUNTER_CONFIG).expect("written");
        std::fs::write(
            dir.path().join("CounterAssumptions.tla"),
            "---- MODULE CounterAssumptions ----\nEXTENDS Counter\n\
             ASSUME Assumptions == Bounded \\in BOOLEAN\n====\n",
        )
        .expect("written");
        dir
    }

    /// The Houdini entry at Counter.cfg, with the subset recorded where one
    /// is given.
    fn houdini_entry(subset: Option<&[&str]>) -> Value {
        let mut entry = json!({
            "config": "Counter.cfg",
            "actions": [{"name": "Up"}],
            "candidates": ["Typed", "AtLeastZero", "AtMostThree"],
            "needed": [{"without": "AtLeastZero"}]
        });
        if let Some(subset) = subset {
            entry["subset"] = json!(subset);
        }
        entry
    }

    fn counter_theorem() -> Value {
        json!({
            "module": "CounterProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "houdini": "Counter.cfg"},
            "type_invariant": {"name": "TypeOK", "parts": ["Typed"]},
            "actions": [{"name": "Up"}],
            "assumptions": {"module": "CounterAssumptions", "facts": ["Assumptions"]},
            "implies": ["AtLeastZero"],
            "without": "AtLeastZero",
            "obligations": 0
        })
    }

    fn counter_manifest(entry: Value, theorem: Value) -> Manifest {
        serde_json::from_value(json!({"v": 1, "models": [
            {"module": "Counter", "runs": [], "houdini": [entry], "theorems": [theorem]}
        ]}))
        .expect("a manifest")
    }

    const RECORDED: &[&str] = &["Typed", "AtLeastZero"];

    /// Turns red if a theorem that rests on a recorded subset is refused, or
    /// is not proved as the record gives it: the candidates named as types the
    /// type invariant, the rest of the subset the parts, in the record's
    /// order, stated at the constants of the record's configuration.
    #[test]
    fn a_theorem_on_a_recorded_subset_is_declared_and_proved_as_the_record_gives_it() {
        let dir = counter_formal();
        let manifest = counter_manifest(houdini_entry(Some(RECORDED)), counter_theorem());
        assert_eq!(
            declared(&manifest, dir.path(), Records::Read),
            Vec::<String>::new()
        );
        let model = &manifest.models[0];
        let resolved = resolve(model, &model.theorems[0], dir.path()).expect("resolved");
        assert_eq!(resolved.of, "Counter");
        assert_eq!(resolved.theorem.type_invariant.parts, ["Typed"]);
        assert_eq!(resolved.theorem.invariant.part_names(), ["AtLeastZero"]);
        assert_eq!(
            resolved.theorem.configured,
            [("Bounded".to_string(), "TRUE".to_string())]
        );
        assert_eq!(
            resolved.theorem.generated_modules()[0],
            "CounterProofConstants"
        );
        assert!(resolved
            .theorem
            .theorem_names()
            .contains(&"CounterProofConfigured".to_string()));
    }

    /// Turns red if a theorem may rest on a subset the manifest does not
    /// record, so that what tlapm proves is no record the judge of models
    /// holds to the fixed point, or on an entry the model does not have.
    #[test]
    fn a_theorem_on_an_unrecorded_subset_is_refused() {
        let dir = counter_formal();
        let manifest = counter_manifest(houdini_entry(None), counter_theorem());
        let unrecorded = "CounterProof: rests on the subset Houdini finds at Counter.cfg, which \
                          the manifest records none of: run formal models --record and read the \
                          diff";
        assert!(
            declared(&manifest, dir.path(), Records::Read).contains(&unrecorded.to_string()),
            "{:#?}",
            declared(&manifest, dir.path(), Records::Read)
        );
        assert!(
            !declared(&manifest, dir.path(), Records::Written).contains(&unrecorded.to_string()),
            "a judgement that writes the subset asks for none recorded"
        );
        let model = &manifest.models[0];
        assert_eq!(
            resolve(model, &model.theorems[0], dir.path())
                .map(|resolved| resolved.of)
                .map_err(|problem| format!("CounterProof: {problem}")),
            Err(unrecorded.to_string())
        );

        let mut elsewhere = counter_theorem();
        elsewhere["invariant"]["houdini"] = json!("Other.cfg");
        let manifest = counter_manifest(houdini_entry(Some(RECORDED)), elsewhere);
        assert!(declared(&manifest, dir.path(), Records::Read).contains(
            &"CounterProof: rests on the Houdini entry at Other.cfg, which Counter declares none of"
                .to_string()
        ));
    }

    /// Turns red if a theorem's parts follow a copy and not the record: a
    /// record moved to another fixed point moves the parts with it, and a
    /// property the record no longer holds is refused as implied.
    #[test]
    fn a_theorem_follows_the_record_and_a_candidate_the_record_lost_is_not_implied() {
        let dir = counter_formal();
        let moved = counter_manifest(
            houdini_entry(Some(&["Typed", "AtLeastZero", "AtMostThree"][..])),
            counter_theorem(),
        );
        let model = &moved.models[0];
        let resolved = resolve(model, &model.theorems[0], dir.path()).expect("resolved");
        assert_eq!(
            resolved.theorem.invariant.part_names(),
            ["AtLeastZero", "AtMostThree"]
        );

        let mut lost = counter_theorem();
        lost["implies"] = json!(["AtMostThree"]);
        let found = declared(
            &counter_manifest(houdini_entry(Some(RECORDED)), lost),
            dir.path(),
            Records::Read,
        );
        assert!(
            found.contains(
                &"CounterProof: implies AtMostThree, a candidate the subset recorded at \
                  Counter.cfg does not hold: a candidate the subset implies is in it, so this \
                  one is not implied"
                    .to_string()
            ),
            "{found:#?}"
        );
    }

    /// Turns red if a theorem on a Houdini record may state its own parts,
    /// name a type that is no candidate, split its proof by other actions than
    /// the record's obligations, or take out a part no run of the record shows
    /// to be needed.
    #[test]
    fn a_theorem_on_a_record_states_nothing_the_record_decides() {
        let dir = counter_formal();
        let entry = || houdini_entry(Some(RECORDED));
        let mut parts = counter_theorem();
        parts["invariant"]["parts"] = json!(["AtLeastZero"]);
        let mut typed = counter_theorem();
        typed["type_invariant"]["parts"] = json!(["Typed", "Natural"]);
        let mut acts = counter_theorem();
        acts["actions"] = json!([{"name": "Up"}, {"name": "Init"}]);
        let mut out = counter_theorem();
        out["without"] = json!("Typed");
        for (theorem, expected) in [
            (
                parts,
                "CounterProof: states the parts ['AtLeastZero'] and rests on the subset Houdini \
                 records at Counter.cfg, which are its parts",
            ),
            (
                typed,
                "CounterProof: names Natural a part of the type invariant, which is no \
                 candidate of the Houdini entry at Counter.cfg",
            ),
            (
                acts,
                "CounterProof: declares other actions than the Houdini entry at Counter.cfg it \
                 rests on: the case split of its proof is the obligations of the subset, one an \
                 action",
            ),
            (
                out,
                "CounterProof: takes out Typed, which no run of the Houdini entry at Counter.cfg \
                 takes out: a part is shown to hold the proof up by the candidate the run \
                 without it loses (docs/adr/0115, D5)",
            ),
        ] {
            let found = declared(
                &counter_manifest(entry(), theorem),
                dir.path(),
                Records::Read,
            );
            assert!(
                found.contains(&expected.to_string()),
                "{expected}\n{found:#?}"
            );
        }
    }

    /// Turns red if a theorem that rests on no Houdini record may state no
    /// part at all.
    #[test]
    fn a_theorem_on_no_record_states_its_parts() {
        let dir = formal(MUTEX);
        let mut bare = theorem();
        bare["invariant"]["parts"] = json!([]);
        assert!(problems(&dir, bare).contains(
            &"MutexProof: states no part of Inv and rests on no Houdini record".to_string()
        ));
    }

    /// Turns red if a theorem on a Houdini record may declare its type
    /// invariant by its name alone, so that nothing says which candidates of
    /// the subset type the variables, or rest on a subset that holds none of
    /// the parts it names.
    #[test]
    fn a_theorem_on_a_record_types_its_variables_by_candidates_the_subset_holds() {
        let dir = counter_formal();
        let mut named = counter_theorem();
        named["type_invariant"] = json!("TypeOK");
        let found = declared(
            &counter_manifest(houdini_entry(Some(RECORDED)), named),
            dir.path(),
            Records::Read,
        );
        assert!(
            found.contains(
                &"CounterProof: declares the type invariant TypeOK by its name and rests on the \
                  Houdini entry at Counter.cfg: its parts are the candidates that give the \
                  variables their types (docs/adr/0221, D2)"
                    .to_string()
            ),
            "{found:#?}"
        );
        let untyped =
            counter_manifest(houdini_entry(Some(&["AtLeastZero"][..])), counter_theorem());
        let model = &untyped.models[0];
        assert_eq!(
            resolve(model, &model.theorems[0], dir.path()).map(|resolved| resolved.of),
            Err(
                "rests on the subset Houdini records at Counter.cfg, which holds no part of the \
                 type invariant TypeOK: a variable it does not type is typed by nothing the proof \
                 reads"
                    .to_string()
            )
        );
    }

    /// Turns red if a constant a proof cannot assume is read as one: an
    /// operator put in its place, or a model value of TLC's; or if a string,
    /// a number or a truth value is not read as the value it is.
    #[test]
    fn the_constants_a_theorem_is_stated_at_are_values_of_the_module() {
        assert_eq!(
            configured(
                "SPECIFICATION Spec\nCONSTANTS\n    Root = \"scxml\"\n    Outside = {}\n    \
                 Limit = -1\n    Held = FALSE \\* a comment\nINVARIANTS\n    Safe\n"
            ),
            Ok(vec![
                ("Root".to_string(), "\"scxml\"".to_string()),
                ("Outside".to_string(), "{}".to_string()),
                ("Limit".to_string(), "-1".to_string()),
                ("Held".to_string(), "FALSE".to_string()),
            ])
        );
        assert_eq!(
            configured("CONSTANTS Size = 2\n"),
            Ok(vec![("Size".to_string(), "2".to_string())])
        );
        assert_eq!(
            configured("CONSTANTS\n    Procs = {p1, p2}\n"),
            Err(
                "gives Procs the model value p1, which names nothing a proof can assume"
                    .to_string()
            )
        );
        assert_eq!(
            configured("CONSTANTS\n    Max <- MaxOf\n"),
            Err(
                "puts Max <- MaxOf in place of a constant, which is no value a proof can assume"
                    .to_string()
            )
        );
    }
}
