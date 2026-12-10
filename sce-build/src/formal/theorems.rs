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

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use super::document_model::SEMANTICS_MODULES;
use super::inductive::is_name;
use super::models::{files_with, listed, read, unknown_keys, Manifest, Model};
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
/// those over a set, the parts over one set together (docs/adr/0221, D1).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invariant {
    pub name: String,
    pub parts: Vec<Part>,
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
        ("the type invariant", theorem.type_invariant.name.as_str()),
        (
            "the assumptions module",
            theorem.assumptions.module.as_str(),
        ),
        ("the part taken out", theorem.without.as_str()),
    ];
    named.extend(
        theorem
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
    let parts: Vec<&str> = theorem.invariant.part_names();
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
        ("the type invariant", type_name, 0),
    ];
    definitions.extend(
        theorem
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
    if let Some(body) = library.body(&context, &theorem.invariant.name) {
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
    if !type_parts.is_empty() {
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
        .chain(theorem.type_invariant.cells())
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
        declared(&manifest, dir.path())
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
}
