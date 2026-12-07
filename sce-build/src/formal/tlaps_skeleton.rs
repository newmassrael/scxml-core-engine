// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The skeleton of a theorem's proof (docs/adr/0179, D2): the modules tlapm
//! checks, printed from the theorem's declaration ([`super::theorems`]) and
//! never edited.
//!
//! The proof is the textbook's. An invariant `Inv == TypeOK /\ C1 /\ .. /\ Cn`
//! is proved by induction over steps (the rule INV1 of TLA; Lamport, The
//! Temporal Logic of Actions, TOPLAS 1994): `Init => Inv` part by part,
//! `Inv /\ [Next]_vars => Inv'` by the case split of `Next` into its actions
//! and the stuttering step, and `Spec => []Inv` by the rule `PTL`; each
//! property `P` the invariant implies is then `Spec => []P`. A refinement is
//! proved by a step simulation under the mapping the model's instance states
//! (Abadi and Lamport, The Existence of Refinement Mappings, 1991): the
//! initial state is one of the promise's, and each step is a step of the
//! promise or leaves its variables as they were.
//!
//! The step goal is split by the actions and the parts (Chaudhuri, Doligez,
//! Lamport and Merz, IJCAR 2010): one module per action, so each is checked by
//! a tlapm process of its own in bounded memory, and in it one step per part,
//! a cell a back end discharges with the definitions of the action, the part
//! and the type invariant, and the hints the manifest gives the cell. The
//! case split is stated, never assumed: `QED BY .. DEF Next` is an obligation,
//! so actions that are not `Next` prove nothing.
//!
//! - `<T>Constants`, for a theorem that rests on a Houdini record, extends
//!   the model and assumes the constants of the configuration the record is
//!   of, as one named fact every proof cites: the theorem is stated at them;
//! - `<T>Base` extends the model, the module of the constants where there is
//!   one, its assumptions and lemma modules and `TLAPS`, and nothing else;
//!   for a theorem that rests on a Houdini record it defines the type
//!   invariant as the conjunction of its parts the record holds, each a cell
//!   (docs/adr/0221, D2), and the invariant as it and the record's other
//!   candidates, the parts; and it states the definition of each stage of an
//!   operator of the model as a lemma ([`Stages`]), which every proof that
//!   opens the operator cites in place of opening the stage;
//! - `<T>Step<A>` holds the theorem `Step<A>` that the action `A` keeps the
//!   invariant;
//! - `<T>RefStep<A>`, for a refinement, the theorem `RefStep<A>` that a step
//!   of `A` is a step of the promise or leaves its variables;
//! - `<T>` extends every other and proves `InitInv`, `StepInv`,
//!   `InvImplies<P>`, `SpecInv` and `Spec<P>`, and for a refinement
//!   `InitRef`, `StepRef` and `Refinement`.
//!
//! The run that shows the proof can fail (D4) is printed by
//! [`print_without`]: the same modules over the invariant with one part taken
//! out, which the base module defines as a list of bullets, and no cell of
//! that part.
//!
//! A part over a set (docs/adr/0221, D1) is proved at a new element of the
//! set, `ASSUME NEW j \in S PROVE P(j)'`, from its group of parts at that
//! element and at every element before the step, and the quantifier is
//! assembled from the cells of its group; a type invariant declared by its
//! parts has a cell for each (D2); a declared budget is used by every module
//! the skeleton writes, in tlapm's own spelling (D3).

use std::collections::{BTreeMap, BTreeSet};

use super::theorems::{groups, Action, CellHints, Hint, Library, Param, Part, Theorem};
use super::tla_lex::{self, Body, Token};
use super::tla_print::{bullets, unchanged, Junction};

/// The modules of a skeleton, each by its name and its text: the module of
/// the constants where there is one, the base, and the top module last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skeleton {
    pub modules: Vec<(String, String)>,
}

impl Skeleton {
    /// Each module as the file tlapm reads it from: its name and its text.
    pub fn files(&self) -> Vec<(String, String)> {
        self.modules
            .iter()
            .map(|(name, text)| (format!("{name}.tla"), text.clone()))
            .collect()
    }

    /// The text of the module `name`.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.modules
            .iter()
            .find(|(module, _)| module == name)
            .map(|(_, text)| text.as_str())
    }
}

/// What a proof of a model opens (docs/adr/0179, "Amended 2026-12-07"): the
/// definitions of the model's module and of the modules it extends, each with
/// the definitions it reads; and the stages of the model's operators, each
/// definition `<O>_<s>` of the model's module that its definition `<O>`
/// reads, as the flat writer lifts a stage of the chain `<O>`'s `LET` builds
/// into an operator (docs/adr/0179, "What tlapm does with a chain of
/// stages"), each with the lemma that states its definition. A proof opens
/// every definition the definitions it opens reach, and each stage it reaches
/// by its lemma alone: a stage reads the stage before it more than once, so a
/// chain of them opened is written out again as tlapm writes out a `LET`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stages {
    /// Each stage in the order the module defines them: its name, the name
    /// of its lemma, and the lemma.
    lemmas: Vec<(String, String, String)>,
    /// Each definition, those of the model's module first, each module's in
    /// the order it defines them.
    order: Vec<String>,
    /// The definitions each definition reads.
    reads: BTreeMap<String, BTreeSet<String>>,
}

impl Stages {
    /// What a proof of `model` opens, of the modules of `library` it
    /// extends and that extends, each once.
    pub fn of(library: &Library, model: &str) -> Self {
        let mut names: Vec<&str> = Vec::new();
        let mut waiting: Vec<&str> = vec![model];
        while let Some(name) = waiting.pop() {
            if names.contains(&name) {
                continue;
            }
            let Some(module) = library.read.get(name) else {
                continue;
            };
            names.push(name);
            waiting.extend(module.extends.iter().rev().map(String::as_str));
        }
        let texts: Vec<&str> = names
            .iter()
            .filter_map(|name| library.texts.get(*name))
            .map(String::as_str)
            .collect();
        Self::read(&texts)
    }

    /// What a proof opens of the modules whose texts are `modules`: the
    /// model's module first, then the modules it extends. A name two modules
    /// define is the first's.
    pub fn read(modules: &[&str]) -> Self {
        let mut bodies: Vec<Body> = Vec::new();
        let mut model: BTreeSet<String> = BTreeSet::new();
        for (at, text) in modules.iter().enumerate() {
            for body in tla_lex::bodies(text) {
                if bodies.iter().any(|known| known.name == body.name) {
                    continue;
                }
                if at == 0 {
                    model.insert(body.name.clone());
                }
                bodies.push(body);
            }
        }
        let defined: BTreeSet<&str> = bodies.iter().map(|body| body.name.as_str()).collect();
        let reads: BTreeMap<String, BTreeSet<String>> = bodies
            .iter()
            .map(|body| {
                let read = tla_lex::lex(&body.text)
                    .into_iter()
                    .filter_map(|lexeme| match lexeme.token {
                        Token::Word(word) if defined.contains(word.as_str()) => Some(word),
                        _ => None,
                    })
                    .filter(|word| *word != body.name)
                    .collect();
                (body.name.clone(), read)
            })
            .collect();
        let lemmas = bodies
            .iter()
            .filter(|body| model.contains(&body.name))
            .filter(|body| {
                body.name.split_once('_').is_some_and(|(owner, _)| {
                    model.contains(owner)
                        && reads
                            .get(owner)
                            .is_some_and(|read| read.contains(&body.name))
                })
            })
            .map(|body| {
                let name = format!("{}Def", body.name);
                let lemma = defining(&name, body);
                (body.name.clone(), name, lemma)
            })
            .collect();
        let order = bodies.into_iter().map(|body| body.name).collect();
        Self {
            lemmas,
            order,
            reads,
        }
    }

    /// What a proof that opens the definitions `opened` opens besides: the
    /// lemma of each stage they reach, in the order the module defines the
    /// stages, and each other definition they reach, in the order
    /// [`Stages::order`] holds them.
    fn opened(&self, opened: &[&str]) -> (Vec<&str>, Vec<&str>) {
        let mut seen: BTreeSet<&str> = opened.iter().copied().collect();
        let mut waiting: Vec<&str> = opened.to_vec();
        while let Some(name) = waiting.pop() {
            let Some(read) = self.reads.get(name) else {
                continue;
            };
            for next in read {
                if seen.insert(next.as_str()) {
                    waiting.push(next.as_str());
                }
            }
        }
        let stages: BTreeSet<&str> = self
            .lemmas
            .iter()
            .map(|(stage, _, _)| stage.as_str())
            .collect();
        let lemmas = self
            .lemmas
            .iter()
            .filter(|(stage, _, _)| seen.contains(stage.as_str()))
            .map(|(_, name, _)| name.as_str())
            .collect();
        let definitions = self
            .order
            .iter()
            .map(String::as_str)
            .filter(|name| seen.contains(name) && !stages.contains(name) && !opened.contains(name))
            .collect();
        (lemmas, definitions)
    }
}

/// The lemma `name` that `body` is the definition of its operator, for
/// every value of its parameters, proved by that definition alone. The
/// definition's lines keep their columns, so a list of bullets in it is read
/// as it is in the module.
fn defining(name: &str, body: &Body) -> String {
    let (bound, applied) = if body.params.is_empty() {
        (String::new(), body.name.clone())
    } else {
        let params = body.params.join(", ");
        (
            format!("    \\A {params} :\n"),
            format!("{}({params})", body.name),
        )
    };
    format!(
        "LEMMA {name} ==\n{bound}        {applied} = (\n{}\n        )\n  BY DEF {}\n",
        body.text, body.name
    )
}

/// The skeleton of `theorem`, a theorem of the model `model` whose
/// variables, in the order the model declares them, are `variables`, and
/// whose module's operators have the stages `stages`.
pub fn print(model: &str, theorem: &Theorem, variables: &[String], stages: &Stages) -> Skeleton {
    Printer::new(model, theorem, variables, stages, None).skeleton()
}

/// The skeleton of the run that takes `theorem.without` out of its
/// invariant: the invariant is `theorem.reduced_invariant()`, which the base
/// module defines, and the part has no cell.
pub fn print_without(
    model: &str,
    theorem: &Theorem,
    variables: &[String],
    stages: &Stages,
) -> Skeleton {
    Printer::new(
        model,
        theorem,
        variables,
        stages,
        Some(theorem.without.as_str()),
    )
    .skeleton()
}

/// The words of a proof's `BY` (or `USE`): its facts, then `DEF` and its
/// definitions, each once in the order first given; `OBVIOUS` where a
/// `BY` cites nothing.
fn cited(verb: &str, facts: &[&str], defs: &[&str]) -> String {
    let facts = once_each(facts);
    let defs = once_each(defs);
    match (facts.is_empty(), defs.is_empty()) {
        (true, true) if verb == "BY" => "OBVIOUS".to_string(),
        (true, true) => verb.to_string(),
        (false, true) => format!("{verb} {}", facts.join(", ")),
        (true, false) => format!("{verb} DEF {}", defs.join(", ")),
        (false, false) => format!("{verb} {} DEF {}", facts.join(", "), defs.join(", ")),
    }
}

fn once_each<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let mut kept: Vec<&str> = Vec::new();
    for name in names {
        if !kept.contains(name) {
            kept.push(name);
        }
    }
    kept
}

fn strs(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// `name == /\ item ..`, a definition as a list of bullets, and a line's end.
fn defined_as(name: &str, items: &[&str]) -> String {
    let head = format!("{name} == ");
    let items: Vec<String> = items.iter().map(|item| item.to_string()).collect();
    format!(
        "{head}{}\n",
        bullets(Junction::And, &items, head.chars().count())
    )
}

/// The labels `<1>1` to `<1>n`, as a step cites them.
fn labels(count: usize) -> Vec<String> {
    (1..=count).map(|at| format!("<1>{at}")).collect()
}

/// The `USE` of a declared budget (docs/adr/0221, D3): z3 bounded by it, then
/// Zenon, the judge's default methods in their order
/// ([`super::tlaps::DEFAULT_METHODS`]), so the budget bounds z3 and moves no
/// method. A method a `USE` names is the method of every obligation after it
/// in place of the default.
fn budget_use(smt: &str) -> String {
    format!("USE SMTT(\"{smt}\"), Zenon\n")
}

/// Each of `parts` at the element `over` names.
fn applied(over: &Param, parts: &[&str]) -> Vec<String> {
    parts
        .iter()
        .map(|part| format!("{part}({})", over.name))
        .collect()
}

/// `items` conjoined, the first line at `column`: the item itself where it
/// is one, else a list of bullets there.
fn conjunction(items: &[String], column: usize) -> String {
    match items {
        [one] => one.clone(),
        _ => bullets(Junction::And, items, column),
    }
}

/// The parts `parts` over the set `over` names, `\A j \in S : P1(j) /\ ..`,
/// its first line at `column`.
fn group(over: &Param, parts: &[&str], column: usize) -> String {
    let head = format!("\\A {} \\in {} : ", over.name, over.set);
    let at = column + head.chars().count();
    format!("{head}{}", conjunction(&applied(over, parts), at))
}

/// One cell of a proof by cells, or the cells of the parts over one set.
enum Cell<'a> {
    /// A part of no argument, the type invariant or a part of it, proved of
    /// the state a step or the initial predicate reaches.
    One(&'a str),
    /// The parts over one set, each proved at a new element of it, and the
    /// quantifier assembled from them.
    Over {
        over: &'a Param,
        parts: Vec<&'a str>,
    },
}

struct Printer<'a> {
    model: &'a str,
    theorem: &'a Theorem,
    variables: &'a [String],
    /// The stages of the model's operators, each opened by its lemma.
    stages: &'a Stages,
    /// The invariant the proof is of: the theorem's, or the one with a part
    /// taken out.
    invariant: String,
    /// The parts of that invariant, in order.
    parts: Vec<&'a Part>,
    /// The part taken out, when one is.
    without: Option<&'a str>,
    /// The fact the module of the constants states, for a theorem that rests
    /// on a Houdini record.
    configured: Option<String>,
}

impl<'a> Printer<'a> {
    fn new(
        model: &'a str,
        theorem: &'a Theorem,
        variables: &'a [String],
        stages: &'a Stages,
        without: Option<&'a str>,
    ) -> Self {
        let parts: Vec<&Part> = theorem
            .invariant
            .parts
            .iter()
            .filter(|part| Some(part.name.as_str()) != without)
            .collect();
        let invariant = match without {
            Some(_) => theorem.reduced_invariant(),
            None => theorem.invariant.name.clone(),
        };
        Self {
            model,
            theorem,
            variables,
            stages,
            invariant,
            parts,
            without,
            configured: theorem
                .rests_on_houdini()
                .then(|| theorem.configured_fact()),
        }
    }

    fn skeleton(&self) -> Skeleton {
        let theorem = self.theorem;
        let mut modules = Vec::new();
        if theorem.rests_on_houdini() {
            modules.push((theorem.constants_module(), self.constants()));
        }
        modules.push((theorem.base_module(), self.base()));
        for action in &theorem.actions {
            modules.push((theorem.step_module(&action.name), self.step(action)));
        }
        if theorem.refines.is_some() {
            for action in &theorem.actions {
                modules.push((
                    theorem.refinement_module(&action.name),
                    self.refinement_step(action),
                ));
            }
        }
        modules.push((theorem.module.clone(), self.top()));
        Skeleton { modules }
    }

    fn open(&self, name: &str, extends: &[String]) -> String {
        let what = match self.without {
            Some(part) => format!(
                "\n   with the part {part} taken out of {}, a run that must leave an\n   obligation unproved (D4)",
                self.theorem.invariant.name
            ),
            None => String::new(),
        };
        let budget = self
            .theorem
            .budget
            .as_ref()
            .map(|budget| budget_use(&budget.smt))
            .unwrap_or_default();
        format!(
            "---- MODULE {name} ----\n\
             (* Generated by sce-codegen formal theorems from the theorem {} of the\n   \
             model {} (docs/adr/0179, D2){what}. Generated again, never edited:\n   \
             a cell that needs more is given a lemma and a hint in the manifest. *)\n\
             EXTENDS {}\n{budget}",
            self.theorem.module,
            self.model,
            extends.join(", ")
        )
    }

    /// The facts every proof cites: the constants of the configuration a
    /// Houdini record is of, and the assumptions the theorem names.
    fn assumed(&self) -> Vec<&str> {
        let mut facts: Vec<&str> = self.configured.as_deref().into_iter().collect();
        facts.extend(strs(&self.theorem.assumptions.facts));
        facts
    }

    /// The module of the constants of the configuration a theorem that rests
    /// on a Houdini record is stated at, each as the configuration gives it.
    fn constants(&self) -> String {
        let theorem = self.theorem;
        let mut out = self.open(&theorem.constants_module(), &[self.model.to_string()]);
        let config = theorem.invariant.houdini.as_deref().unwrap_or_default();
        out.push_str(&format!(
            "\n\\* The constants of {config}, at which the Houdini record the invariant\n\
             \\* rests on is judged: the theorem is stated at them.\n"
        ));
        let items: Vec<String> = theorem
            .configured
            .iter()
            .map(|(name, value)| format!("{name} = {value}"))
            .collect();
        let head = format!("ASSUME {} == ", theorem.configured_fact());
        out.push_str(&head);
        out.push_str(&bullets(Junction::And, &items, head.chars().count()));
        out.push_str("\n====\n");
        out
    }

    /// The cells of a proof by cells: the type invariant or each of its
    /// parts, each part of no argument, then the parts over each set.
    fn cells(&self) -> Vec<Cell<'a>> {
        let theorem: &'a Theorem = self.theorem;
        let mut cells: Vec<Cell<'a>> = theorem
            .type_invariant
            .cells()
            .into_iter()
            .map(Cell::One)
            .collect();
        cells.extend(
            self.parts
                .iter()
                .copied()
                .filter(|part| part.over.is_none())
                .map(|part| Cell::One(part.name.as_str())),
        );
        cells.extend(
            groups(self.parts.iter().copied())
                .into_iter()
                .map(|(over, parts)| Cell::Over { over, parts }),
        );
        cells
    }

    /// The conjuncts of the invariant, as the items of a list of bullets,
    /// each line after an item's first indented from where the item starts:
    /// the type invariant, each part of no argument, then the quantifier over
    /// the parts of each set.
    fn conjuncts(&self) -> Vec<String> {
        let mut items = vec![self.theorem.type_invariant.name.clone()];
        items.extend(
            self.parts
                .iter()
                .filter(|part| part.over.is_none())
                .map(|part| part.name.clone()),
        );
        items.extend(
            groups(self.parts.iter().copied())
                .into_iter()
                .map(|(over, parts)| group(over, &parts, 0)),
        );
        items
    }

    /// The definitions every leaf is given of the type invariant.
    fn typed(&self) -> Vec<&str> {
        self.theorem.type_invariant.definitions()
    }

    /// The steps of a proof by cells of the invariant, of the state a step of
    /// the action `first` reaches where `step`, else of the state the initial
    /// predicate `first` gives: a step for each cell, proved by the
    /// definitions of `first`, of its part and of the type invariant and the
    /// cell's hint, then `QED` by each and the invariant's definition. The
    /// parts over a set are each proved at a new element of it; in a step from
    /// their group before it, at that element and at every element, which a
    /// step of its own states; and their quantifier is assembled from them.
    fn by_cells(&self, first: &str, step: bool, hints: &CellHints) -> String {
        let ty = self.theorem.type_invariant.name.as_str();
        let prime = if step { "'" } else { "" };
        let mut out = String::new();
        let mut count = 0usize;
        let mut next = || {
            count += 1;
            format!("<1>{count}")
        };
        let mut assembled: Vec<String> = Vec::new();
        for cell in self.cells() {
            match cell {
                Cell::One(name) => {
                    let label = next();
                    let hint = hints.parts.get(name).cloned().unwrap_or_default();
                    let mut defs = vec![first, name, ty];
                    defs.extend(strs(&hint.defs));
                    let (lemmas, opened) = self.stages.opened(&defs);
                    let mut facts = strs(&hint.facts);
                    facts.extend(lemmas);
                    defs.extend(opened);
                    out.push_str(&format!(
                        "{label}. {name}{prime}\n  {}\n",
                        cited("BY", &facts, &defs)
                    ));
                    assembled.push(label);
                }
                Cell::Over { over, parts } => {
                    let every = step.then(|| {
                        let label = next();
                        let column = label.chars().count() + 2;
                        out.push_str(&format!(
                            "{label}. {}\n  OBVIOUS\n",
                            group(over, &parts, column)
                        ));
                        label
                    });
                    let mut proved: Vec<String> = Vec::new();
                    for part in &parts {
                        let label = next();
                        let hint = hints.parts.get(*part).cloned().unwrap_or_default();
                        let mut defs = vec![first, *part, ty];
                        defs.extend(strs(&hint.defs));
                        let (lemmas, opened) = self.stages.opened(&defs);
                        defs.extend(opened);
                        out.push_str(&format!(
                            "{label}. ASSUME NEW {} \\in {} PROVE {part}({}){prime}\n",
                            over.name, over.set, over.name
                        ));
                        match &every {
                            Some(every) => {
                                let at = "  <2>1. ".chars().count();
                                out.push_str(&format!(
                                    "  <2>1. {}\n    BY {every}, {label}\n",
                                    conjunction(&applied(over, &parts), at)
                                ));
                                let mut facts = vec![every.as_str(), label.as_str(), "<2>1"];
                                facts.extend(strs(&hint.facts));
                                facts.extend(lemmas.iter().copied());
                                out.push_str(&format!(
                                    "  <2>2. QED\n    {}\n",
                                    cited("BY", &facts, &defs)
                                ));
                            }
                            None => {
                                let mut facts = vec![label.as_str()];
                                facts.extend(strs(&hint.facts));
                                facts.extend(lemmas.iter().copied());
                                out.push_str(&format!("  {}\n", cited("BY", &facts, &defs)));
                            }
                        }
                        proved.push(label);
                    }
                    let label = next();
                    let column = label.chars().count() + 2;
                    let formula = if step {
                        format!("({}){prime}", group(over, &parts, column + 1))
                    } else {
                        group(over, &parts, column)
                    };
                    out.push_str(&format!("{label}. {formula}\n  BY {}\n", proved.join(", ")));
                    assembled.push(label);
                }
            }
        }
        out.push_str(&format!(
            "{}. QED\n  BY {} DEF {}\n",
            next(),
            assembled.join(", "),
            self.invariant
        ));
        out
    }

    fn base(&self) -> String {
        let theorem = self.theorem;
        let mut extends = vec![self.model.to_string()];
        if theorem.rests_on_houdini() {
            extends.push(theorem.constants_module());
        }
        extends.extend(theorem.written_modules());
        extends.push("TLAPS".to_string());
        let mut out = self.open(&theorem.base_module(), &extends);
        if let Some(config) = &theorem.invariant.houdini {
            out.push_str(&format!(
                "\n\\* The subset Houdini records at {config}: the parts of the type\n\
                 \\* invariant, then the invariant's.\n"
            ));
            let type_invariant = &theorem.type_invariant;
            out.push_str(&defined_as(
                &type_invariant.name,
                &strs(&type_invariant.parts),
            ));
            let mut whole = vec![type_invariant.name.as_str()];
            whole.extend(theorem.invariant.part_names());
            out.push_str(&defined_as(&theorem.invariant.name, &whole));
        }
        if self.without.is_some() {
            let head = format!("{} == ", self.invariant);
            out.push('\n');
            out.push_str(&head);
            out.push_str(&bullets(
                Junction::And,
                &self.conjuncts(),
                head.chars().count(),
            ));
            out.push('\n');
        }
        if !self.stages.lemmas.is_empty() {
            out.push_str(
                "\n\\* Each stage of an operator of the model, as the lemma that states its\n\
                 \\* definition: a proof that opens the operator cites the lemma of each\n\
                 \\* stage it reaches, and opens one stage at a time (docs/adr/0179).\n",
            );
            for (_, _, lemma) in &self.stages.lemmas {
                out.push('\n');
                out.push_str(lemma);
            }
        }
        out.push_str("====\n");
        out
    }

    /// The hypotheses of a step of `action`: a new constant for each
    /// parameter, in the set it ranges over, and the action of them.
    fn hypotheses(action: &Action) -> (Vec<String>, String) {
        let news: Vec<String> = action
            .params
            .iter()
            .map(|p| format!("NEW {} \\in {}", p.name, p.set))
            .collect();
        let names: Vec<&str> = action.params.iter().map(|p| p.name.as_str()).collect();
        let applied = if names.is_empty() {
            action.name.clone()
        } else {
            format!("{}({})", action.name, names.join(", "))
        };
        (news, applied)
    }

    /// `ASSUME <before>, NEW .., A(..) PROVE <goal>`.
    fn assume_step(before: &[&str], action: &Action, goal: &str) -> String {
        let (news, applied) = Self::hypotheses(action);
        let mut all: Vec<String> = before.iter().map(|b| b.to_string()).collect();
        all.extend(news);
        all.push(applied);
        format!("ASSUME {} PROVE {goal}", all.join(", "))
    }

    /// One step of a case split by the actions: an `ASSUME` for an action
    /// with parameters, a `CASE` for one without, proved by the step's own
    /// hypotheses and the action's theorem.
    ///
    /// The proof of a named step does not see that step's `ASSUME` or `CASE`
    /// until it cites the step by its name (TLAPS 1.6 keeps the hypotheses of a
    /// named step hidden in its own proof), so every step of the split cites
    /// its label first.
    fn case_of(label: &str, action: &Action, goal: &str, by: &str) -> String {
        if action.params.is_empty() {
            format!("{label}. CASE {}\n  BY {label}, {by}\n", action.name)
        } else {
            format!(
                "{label}. {}\n  BY {label}, {by}\n",
                Self::assume_step(&[], action, goal)
            )
        }
    }

    fn step(&self, action: &Action) -> String {
        let theorem = self.theorem;
        let inv = self.invariant.as_str();
        let empty = CellHints::default();
        let hints = theorem.hints.actions.get(&action.name).unwrap_or(&empty);
        let mut out = self.open(&theorem.step_module(&action.name), &[theorem.base_module()]);
        out.push_str(&format!(
            "\nTHEOREM {} == {}\n",
            Theorem::step_theorem(&action.name),
            Self::assume_step(&[inv], action, &format!("{inv}'"))
        ));
        let mut facts = self.assumed();
        facts.extend(strs(&hints.facts));
        let mut defs = self.typed();
        defs.push(inv);
        defs.extend(strs(&hints.defs));
        out.push_str(&format!("<1> {}\n", cited("USE", &facts, &defs)));
        out.push_str(&self.by_cells(&action.name, true, hints));
        out.push_str("====\n");
        out
    }

    fn refinement_step(&self, action: &Action) -> String {
        let theorem = self.theorem;
        let Some(refines) = &theorem.refines else {
            return String::new();
        };
        let inv = self.invariant.as_str();
        let promise_next = format!("{}!{}", refines.instance, refines.next);
        let promise_vars = format!("{}!{}", refines.instance, refines.vars);
        let goal = format!("[{promise_next}]_{promise_vars}");
        let hint = theorem
            .hints
            .refinement
            .actions
            .get(&action.name)
            .cloned()
            .unwrap_or_default();
        let mut out = self.open(
            &theorem.refinement_module(&action.name),
            &[theorem.base_module()],
        );
        out.push_str(&format!(
            "\nTHEOREM {} == {}\n",
            Theorem::refinement_theorem(&action.name),
            Self::assume_step(&[inv], action, &goal)
        ));
        let mut used = self.typed();
        used.push(inv);
        out.push_str(&format!("<1> {}\n", cited("USE", &self.assumed(), &used)));
        let mut defs = vec![
            action.name.as_str(),
            promise_next.as_str(),
            promise_vars.as_str(),
        ];
        defs.extend(strs(&hint.defs));
        let (lemmas, opened) = self.stages.opened(&defs);
        let mut facts = strs(&hint.facts);
        facts.extend(lemmas);
        defs.extend(opened);
        out.push_str(&format!("<1>1. QED\n  {}\n", cited("BY", &facts, &defs)));
        out.push_str("====\n");
        out
    }

    /// A proof by a hint over the defaults: `BY` the assumptions and the
    /// hint's facts, `DEF` `defs` and the hint's definitions.
    fn by_hint(&self, hint: &Hint, defs: &[&str]) -> String {
        let (facts, defs) = self.hinted(hint, defs);
        cited("BY", &facts, &defs)
    }

    /// The facts and the definitions of [`Self::by_hint`]'s proof.
    fn hinted<'h>(&'h self, hint: &'h Hint, defs: &[&'h str]) -> (Vec<&'h str>, Vec<&'h str>) {
        let mut facts = self.assumed();
        facts.extend(strs(&hint.facts));
        let mut all = defs.to_vec();
        all.extend(strs(&hint.defs));
        let (lemmas, opened) = self.stages.opened(&all);
        facts.extend(lemmas);
        all.extend(opened);
        (facts, all)
    }

    fn top(&self) -> String {
        let theorem = self.theorem;
        let spec = &theorem.spec;
        let inv = self.invariant.as_str();
        let mut extends: Vec<String> = theorem
            .actions
            .iter()
            .map(|a| theorem.step_module(&a.name))
            .collect();
        if theorem.refines.is_some() {
            extends.extend(
                theorem
                    .actions
                    .iter()
                    .map(|a| theorem.refinement_module(&a.name)),
            );
        }
        let mut out = self.open(&theorem.module, &extends);
        let stutter = unchanged(self.variables);
        let mut every_part = vec![inv];
        every_part.extend(self.typed());
        every_part.extend(self.parts.iter().map(|part| part.name.as_str()));

        // Init => Inv, part by part.
        let init_hints = &theorem.hints.init;
        out.push_str(&format!(
            "\nTHEOREM InitInv == {} => {inv}\n<1> SUFFICES ASSUME {} PROVE {inv}\n  OBVIOUS\n",
            spec.init, spec.init
        ));
        let mut facts = self.assumed();
        facts.extend(strs(&init_hints.facts));
        let mut defs = self.typed();
        defs.extend(strs(&init_hints.defs));
        out.push_str(&format!("<1> {}\n", cited("USE", &facts, &defs)));
        out.push_str(&self.by_cells(&spec.init, false, init_hints));

        // Inv /\ [Next]_vars => Inv', by the actions and the stuttering step.
        let step_goal = format!("{inv}'");
        out.push_str(&format!(
            "\nTHEOREM StepInv == {inv} /\\ [{next}]_{vars} => {inv}'\n\
             <1> SUFFICES ASSUME {inv}, [{next}]_{vars} PROVE {inv}'\n  OBVIOUS\n",
            next = spec.next,
            vars = spec.vars
        ));
        out.push_str(&self.split(
            &step_goal,
            &stutter,
            Theorem::step_theorem,
            self.hinted(&theorem.hints.stuttering, &every_part),
        ));

        // Inv => P, for each property.
        for property in &theorem.implies {
            let hint = theorem
                .hints
                .implies
                .get(property)
                .cloned()
                .unwrap_or_default();
            let mut defs = every_part.clone();
            defs.push(property);
            out.push_str(&format!(
                "\nTHEOREM {} == {inv} => {property}\n  {}\n",
                Theorem::implies_theorem(property),
                self.by_hint(&hint, &defs)
            ));
        }

        // Spec => []Inv, and Spec => []P, by PTL.
        out.push_str(&format!(
            "\nTHEOREM SpecInv == {} => []{inv}\n  BY InitInv, StepInv, PTL DEF {}\n",
            spec.name, spec.name
        ));
        for property in &theorem.implies {
            out.push_str(&format!(
                "\nTHEOREM {} == {} => []{property}\n  BY SpecInv, {}, PTL\n",
                Theorem::always_theorem(property),
                spec.name,
                Theorem::implies_theorem(property)
            ));
        }

        if let Some(refines) = &theorem.refines {
            let instance = &refines.instance;
            let promise_init = format!("{instance}!{}", refines.init);
            let promise_next = format!("{instance}!{}", refines.next);
            let promise_vars = format!("{instance}!{}", refines.vars);
            let promise_spec = format!("{instance}!{}", refines.spec);
            let goal = format!("[{promise_next}]_{promise_vars}");
            let hints = &theorem.hints.refinement;
            out.push_str(&format!(
                "\nTHEOREM InitRef == {} => {promise_init}\n  {}\n",
                spec.init,
                self.by_hint(&hints.init, &[spec.init.as_str(), promise_init.as_str()])
            ));
            out.push_str(&format!(
                "\nTHEOREM StepRef == {inv} /\\ [{next}]_{vars} => {goal}\n\
                 <1> SUFFICES ASSUME {inv}, [{next}]_{vars} PROVE {goal}\n  OBVIOUS\n",
                next = spec.next,
                vars = spec.vars
            ));
            out.push_str(&self.split(
                &goal,
                &stutter,
                Theorem::refinement_theorem,
                self.hinted(&hints.stuttering, &[promise_vars.as_str()]),
            ));
            out.push_str(&format!(
                "\nTHEOREM Refinement == {} => {promise_spec}\n  BY SpecInv, InitRef, StepRef, PTL DEF {}, {promise_spec}\n",
                spec.name, spec.name
            ));
        }
        out.push_str("====\n");
        out
    }

    /// The case split of `[Next]_vars` toward `goal`: one step per action,
    /// proved by its theorem (`theorem_of` names it), the stuttering step
    /// `stutter` proved by its own hypothesis and the facts and definitions
    /// `stuttering`, and `QED` by the definitions of `Next` and `vars`.
    fn split(
        &self,
        goal: &str,
        stutter: &str,
        theorem_of: fn(&str) -> String,
        stuttering: (Vec<&str>, Vec<&str>),
    ) -> String {
        let spec = &self.theorem.spec;
        let mut out = String::new();
        let actions = &self.theorem.actions;
        for (at, action) in actions.iter().enumerate() {
            out.push_str(&Self::case_of(
                &format!("<1>{}", at + 1),
                action,
                goal,
                &theorem_of(&action.name),
            ));
        }
        let cases = actions.len() + 1;
        let label = format!("<1>{cases}");
        let (facts, defs) = stuttering;
        let mut cites = vec![label.as_str()];
        cites.extend(facts);
        out.push_str(&format!(
            "{label}. CASE {stutter}\n  {}\n",
            cited("BY", &cites, &defs)
        ));
        out.push_str(&format!(
            "<1>{}. QED\n  BY {} DEF {}, {}\n",
            cases + 1,
            labels(cases).join(", "),
            spec.next,
            spec.vars
        ));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mutex() -> Theorem {
        serde_json::from_value(json!({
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
        }))
        .expect("a theorem")
    }

    fn variables() -> Vec<String> {
        vec!["pc".to_string(), "lock".to_string()]
    }

    const OPENING: &str = "(* Generated by sce-codegen formal theorems from the theorem MutexProof of the\n   model Mutex (docs/adr/0179, D2). Generated again, never edited:\n   a cell that needs more is given a lemma and a hint in the manifest. *)\n";

    /// Turns red if a step module loses a cell, a cell loses the definitions
    /// of its action, its part or the type invariant, or the module extends
    /// more than the base.
    #[test]
    fn a_step_module_proves_each_part_of_the_invariant_kept_by_its_action() {
        let skeleton = print("Mutex", &mutex(), &variables(), &Stages::default());
        let names: Vec<&str> = skeleton.modules.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "MutexProofBase",
                "MutexProofStepAcquire",
                "MutexProofStepRelease",
                "MutexProof"
            ]
        );
        let expected = format!(
            "---- MODULE MutexProofStepAcquire ----\n{OPENING}EXTENDS MutexProofBase\n\n\
             THEOREM StepAcquire == ASSUME Inv, NEW p \\in Procs, Acquire(p) PROVE Inv'\n\
             <1> USE Assumptions DEF TypeOK, Inv\n\
             <1>1. TypeOK'\n  BY DEF Acquire, TypeOK\n\
             <1>2. Owner'\n  BY DEF Acquire, Owner, TypeOK\n\
             <1>3. LockHeld'\n  BY DEF Acquire, LockHeld, TypeOK\n\
             <1>4. QED\n  BY <1>1, <1>2, <1>3 DEF Inv\n\
             ====\n"
        );
        assert_eq!(
            skeleton.text("MutexProofStepAcquire"),
            Some(expected.as_str())
        );
        let base = format!(
            "---- MODULE MutexProofBase ----\n{OPENING}EXTENDS Mutex, MutexAssumptions, TLAPS\n====\n"
        );
        assert_eq!(skeleton.text("MutexProofBase"), Some(base.as_str()));
    }

    /// Turns red if the top module assumes the case split instead of stating
    /// it, leaves out the stuttering step, or proves a property without the
    /// invariant and PTL.
    #[test]
    fn the_top_module_proves_the_induction_by_the_case_split_of_next() {
        let skeleton = print("Mutex", &mutex(), &variables(), &Stages::default());
        let expected = format!(
            "---- MODULE MutexProof ----\n{OPENING}\
             EXTENDS MutexProofStepAcquire, MutexProofStepRelease\n\n\
             THEOREM InitInv == Init => Inv\n\
             <1> SUFFICES ASSUME Init PROVE Inv\n  OBVIOUS\n\
             <1> USE Assumptions DEF TypeOK\n\
             <1>1. TypeOK\n  BY DEF Init, TypeOK\n\
             <1>2. Owner\n  BY DEF Init, Owner, TypeOK\n\
             <1>3. LockHeld\n  BY DEF Init, LockHeld, TypeOK\n\
             <1>4. QED\n  BY <1>1, <1>2, <1>3 DEF Inv\n\n\
             THEOREM StepInv == Inv /\\ [Next]_vars => Inv'\n\
             <1> SUFFICES ASSUME Inv, [Next]_vars PROVE Inv'\n  OBVIOUS\n\
             <1>1. ASSUME NEW p \\in Procs, Acquire(p) PROVE Inv'\n  BY <1>1, StepAcquire\n\
             <1>2. ASSUME NEW p \\in Procs, Release(p) PROVE Inv'\n  BY <1>2, StepRelease\n\
             <1>3. CASE UNCHANGED <<pc, lock>>\n  BY <1>3, Assumptions DEF Inv, TypeOK, Owner, LockHeld\n\
             <1>4. QED\n  BY <1>1, <1>2, <1>3 DEF Next, vars\n\n\
             THEOREM InvImpliesExclusion == Inv => Exclusion\n  \
             BY Assumptions DEF Inv, TypeOK, Owner, LockHeld, Exclusion\n\n\
             THEOREM SpecInv == Spec => []Inv\n  BY InitInv, StepInv, PTL DEF Spec\n\n\
             THEOREM SpecExclusion == Spec => []Exclusion\n  BY SpecInv, InvImpliesExclusion, PTL\n\
             ====\n"
        );
        assert_eq!(skeleton.text("MutexProof"), Some(expected.as_str()));
    }

    /// Turns red if the run that takes a part out keeps a cell of that part,
    /// proves the theorem's own invariant, or prints the reduced invariant
    /// with its bullets out of line.
    #[test]
    fn the_run_without_a_part_proves_the_invariant_that_lacks_it() {
        let skeleton = print_without("Mutex", &mutex(), &variables(), &Stages::default());
        let base = skeleton.text("MutexProofBase").expect("a base");
        assert!(
            base.ends_with(
                "\nInvWithoutOwner == /\\ TypeOK\n                   /\\ LockHeld\n====\n"
            ),
            "{base}"
        );
        let step = skeleton.text("MutexProofStepRelease").expect("a step");
        assert!(step.contains(
            "ASSUME InvWithoutOwner, NEW p \\in Procs, Release(p) PROVE InvWithoutOwner'"
        ));
        assert!(
            !step.contains(". Owner'"),
            "no cell of the part taken out: {step}"
        );
        assert!(
            step.contains("<1>3. QED\n  BY <1>1, <1>2 DEF InvWithoutOwner\n"),
            "{step}"
        );
        let top = skeleton.text("MutexProof").expect("a top");
        assert!(top.contains("THEOREM InvImpliesExclusion == InvWithoutOwner => Exclusion"));
        assert!(
            !top.contains(" Inv "),
            "the theorem's invariant is not the one proved: {top}"
        );
    }

    /// Turns red if a refinement is printed without a module per action, or
    /// its step is not a step of the promise under the mapping, or an action
    /// without parameters is split by an ASSUME of nothing.
    #[test]
    fn a_refinement_is_proved_by_a_step_simulation_per_action() {
        let mut theorem = mutex();
        theorem.refines = Some(
            serde_json::from_value(json!({
                "instance": "P", "spec": "Spec", "init": "Init", "next": "Next", "vars": "vars"
            }))
            .expect("a refinement"),
        );
        theorem
            .actions
            .push(serde_json::from_value(json!({"name": "Tick"})).expect("an action"));
        let skeleton = print("Mutex", &theorem, &variables(), &Stages::default());
        let names: Vec<&str> = skeleton.modules.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "MutexProofBase",
                "MutexProofStepAcquire",
                "MutexProofStepRelease",
                "MutexProofStepTick",
                "MutexProofRefStepAcquire",
                "MutexProofRefStepRelease",
                "MutexProofRefStepTick",
                "MutexProof"
            ]
        );
        let step = skeleton.text("MutexProofRefStepAcquire").expect("a step");
        assert!(step.contains(
            "THEOREM RefStepAcquire == ASSUME Inv, NEW p \\in Procs, Acquire(p) PROVE [P!Next]_P!vars\n\
             <1> USE Assumptions DEF TypeOK, Inv\n\
             <1>1. QED\n  BY DEF Acquire, P!Next, P!vars\n"
        ), "{step}");
        let top = skeleton.text("MutexProof").expect("a top");
        assert!(
            top.contains("<1>3. CASE Tick\n  BY <1>3, StepTick\n"),
            "{top}"
        );
        assert!(
            top.contains("<1>3. CASE Tick\n  BY <1>3, RefStepTick\n"),
            "{top}"
        );
        assert!(
            top.contains("<1>4. CASE UNCHANGED <<pc, lock>>\n  BY <1>4, Assumptions DEF P!vars\n"),
            "{top}"
        );
        assert!(top.contains(
            "THEOREM Refinement == Spec => P!Spec\n  BY SpecInv, InitRef, StepRef, PTL DEF Spec, P!Spec\n"
        ));
        assert!(
            top.contains("THEOREM InitRef == Init => P!Init\n  BY Assumptions DEF Init, P!Init\n")
        );
    }

    /// Turns red if a hint is dropped from the cell it is given to, or given
    /// to another.
    #[test]
    fn a_hint_reaches_the_cell_it_is_given_to() {
        let mut theorem = mutex();
        theorem.hints = serde_json::from_value(json!({
            "actions": {"Release": {"facts": ["L0"], "parts": {"Owner": {"facts": ["L1"], "defs": ["Helper"]}}}},
            "implies": {"Exclusion": {"facts": ["L2"]}}
        }))
        .expect("hints");
        let skeleton = print("Mutex", &theorem, &variables(), &Stages::default());
        let release = skeleton.text("MutexProofStepRelease").expect("a step");
        assert!(
            release.contains("<1> USE Assumptions, L0 DEF TypeOK, Inv\n"),
            "{release}"
        );
        assert!(
            release.contains("<1>2. Owner'\n  BY L1 DEF Release, Owner, TypeOK, Helper\n"),
            "{release}"
        );
        assert!(
            release.contains("<1>3. LockHeld'\n  BY DEF Release, LockHeld, TypeOK\n"),
            "{release}"
        );
        let acquire = skeleton.text("MutexProofStepAcquire").expect("a step");
        assert!(!acquire.contains("L1"), "{acquire}");
        let top = skeleton.text("MutexProof").expect("a top");
        assert!(top.contains("BY Assumptions, L2 DEF Inv, TypeOK, Owner, LockHeld, Exclusion\n"));
    }

    fn links() -> Theorem {
        serde_json::from_value(json!({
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
        }))
        .expect("a theorem")
    }

    fn links_variables() -> Vec<String> {
        ["state", "sent", "busy"].map(String::from).to_vec()
    }

    const LINKS_OPENING: &str = "(* Generated by sce-codegen formal theorems from the theorem LinksProof of the\n   model Links (docs/adr/0179, D2). Generated again, never edited:\n   a cell that needs more is given a lemma and a hint in the manifest. *)\n";

    /// Turns red if a part over a set is proved otherwise than at a new
    /// element of it from its group before the step, a cell of a part of the
    /// type invariant is lost or loses the type invariant's definition, the
    /// quantifier is not assembled from the cells of its group, or the
    /// declared budget is not the first thing a module uses.
    #[test]
    fn a_part_over_a_set_is_proved_at_a_new_element_of_it() {
        let skeleton = print("Links", &links(), &links_variables(), &Stages::default());
        let expected = format!(
            "---- MODULE LinksProofStepClose ----\n{LINKS_OPENING}EXTENDS LinksProofBase\n\
             USE SMTT(\"r5\"), Zenon\n\n\
             THEOREM StepClose == ASSUME Inv, NEW l \\in Links, Close(l) PROVE Inv'\n\
             <1> USE Assumptions DEF TypeOK, TState, TSent, Inv\n\
             <1>1. TState'\n  BY DEF Close, TState, TypeOK\n\
             <1>2. TSent'\n  BY DEF Close, TSent, TypeOK\n\
             <1>3. Busy'\n  BY DEF Close, Busy, TypeOK\n\
             <1>4. \\A j \\in Links : /\\ Quiet(j)\n                       /\\ Member(j)\n  OBVIOUS\n\
             <1>5. ASSUME NEW j \\in Links PROVE Quiet(j)'\n\
             \x20 <2>1. /\\ Quiet(j)\n        /\\ Member(j)\n    BY <1>4, <1>5\n\
             \x20 <2>2. QED\n    BY <1>4, <1>5, <2>1 DEF Close, Quiet, TypeOK\n\
             <1>6. ASSUME NEW j \\in Links PROVE Member(j)'\n\
             \x20 <2>1. /\\ Quiet(j)\n        /\\ Member(j)\n    BY <1>4, <1>6\n\
             \x20 <2>2. QED\n    BY <1>4, <1>6, <2>1 DEF Close, Member, TypeOK\n\
             <1>7. (\\A j \\in Links : /\\ Quiet(j)\n                        /\\ Member(j))'\n  BY <1>5, <1>6\n\
             <1>8. QED\n  BY <1>1, <1>2, <1>3, <1>7 DEF Inv\n\
             ====\n"
        );
        assert_eq!(
            skeleton.text("LinksProofStepClose"),
            Some(expected.as_str())
        );
        let base = format!(
            "---- MODULE LinksProofBase ----\n{LINKS_OPENING}\
             EXTENDS Links, LinksAssumptions, TLAPS\nUSE SMTT(\"r5\"), Zenon\n====\n"
        );
        assert_eq!(skeleton.text("LinksProofBase"), Some(base.as_str()));
    }

    /// Turns red if the top module proves a part over a set at the initial
    /// state otherwise than at a new element of it, assembles its quantifier
    /// otherwise than from those cells, or leaves out a definition of the
    /// type invariant or a part where the invariant is unfolded.
    #[test]
    fn the_top_module_proves_each_part_over_a_set_at_the_initial_state() {
        let skeleton = print("Links", &links(), &links_variables(), &Stages::default());
        let expected = format!(
            "---- MODULE LinksProof ----\n{LINKS_OPENING}\
             EXTENDS LinksProofStepClose\nUSE SMTT(\"r5\"), Zenon\n\n\
             THEOREM InitInv == Init => Inv\n\
             <1> SUFFICES ASSUME Init PROVE Inv\n  OBVIOUS\n\
             <1> USE Assumptions DEF TypeOK, TState, TSent\n\
             <1>1. TState\n  BY DEF Init, TState, TypeOK\n\
             <1>2. TSent\n  BY DEF Init, TSent, TypeOK\n\
             <1>3. Busy\n  BY DEF Init, Busy, TypeOK\n\
             <1>4. ASSUME NEW j \\in Links PROVE Quiet(j)\n  BY <1>4 DEF Init, Quiet, TypeOK\n\
             <1>5. ASSUME NEW j \\in Links PROVE Member(j)\n  BY <1>5 DEF Init, Member, TypeOK\n\
             <1>6. \\A j \\in Links : /\\ Quiet(j)\n                       /\\ Member(j)\n  BY <1>4, <1>5\n\
             <1>7. QED\n  BY <1>1, <1>2, <1>3, <1>6 DEF Inv\n\n\
             THEOREM StepInv == Inv /\\ [Next]_vars => Inv'\n\
             <1> SUFFICES ASSUME Inv, [Next]_vars PROVE Inv'\n  OBVIOUS\n\
             <1>1. ASSUME NEW l \\in Links, Close(l) PROVE Inv'\n  BY <1>1, StepClose\n\
             <1>2. CASE UNCHANGED <<state, sent, busy>>\n  \
             BY <1>2, Assumptions DEF Inv, TypeOK, TState, TSent, Busy, Quiet, Member\n\
             <1>3. QED\n  BY <1>1, <1>2 DEF Next, vars\n\n\
             THEOREM InvImpliesSilent == Inv => Silent\n  \
             BY Assumptions DEF Inv, TypeOK, TState, TSent, Busy, Quiet, Member, Silent\n\n\
             THEOREM SpecInv == Spec => []Inv\n  BY InitInv, StepInv, PTL DEF Spec\n\n\
             THEOREM SpecSilent == Spec => []Silent\n  BY SpecInv, InvImpliesSilent, PTL\n\
             ====\n"
        );
        assert_eq!(skeleton.text("LinksProof"), Some(expected.as_str()));
    }

    /// Turns red if the run that takes out a part over a set keeps its cell,
    /// or leaves its group's quantifier out of the invariant that lacks it.
    #[test]
    fn the_run_without_a_part_over_a_set_keeps_the_rest_of_its_group() {
        let skeleton = print_without("Links", &links(), &links_variables(), &Stages::default());
        let base = skeleton.text("LinksProofBase").expect("a base");
        assert!(
            base.ends_with(
                "USE SMTT(\"r5\"), Zenon\n\nInvWithoutQuiet == /\\ TypeOK\n                   \
                 /\\ Busy\n                   /\\ \\A j \\in Links : Member(j)\n====\n"
            ),
            "{base}"
        );
        let step = skeleton.text("LinksProofStepClose").expect("a step");
        assert!(
            !step.contains("Quiet("),
            "no cell of the part taken out: {step}"
        );
        assert!(
            step.contains(
                "<1>4. \\A j \\in Links : Member(j)\n  OBVIOUS\n\
                 <1>5. ASSUME NEW j \\in Links PROVE Member(j)'\n\
                 \x20 <2>1. Member(j)\n    BY <1>4, <1>5\n\
                 \x20 <2>2. QED\n    BY <1>4, <1>5, <2>1 DEF Close, Member, TypeOK\n\
                 <1>6. (\\A j \\in Links : Member(j))'\n  BY <1>5\n\
                 <1>7. QED\n  BY <1>1, <1>2, <1>3, <1>6 DEF InvWithoutQuiet\n"
            ),
            "{step}"
        );
    }

    /// Turns red if a hint given to a part over a set, or to a part of the
    /// type invariant, does not reach that part's cell, or reaches another.
    #[test]
    fn a_hint_reaches_the_cell_of_a_part_over_a_set_by_its_name() {
        let mut theorem = links();
        theorem.hints = serde_json::from_value(json!({
            "init": {"parts": {"Member": {"facts": ["L2"]}}},
            "actions": {"Close": {"parts": {
                "Quiet": {"facts": ["L1"], "defs": ["Helper"]},
                "TSent": {"defs": ["Bound"]}
            }}}
        }))
        .expect("hints");
        let skeleton = print("Links", &theorem, &links_variables(), &Stages::default());
        let close = skeleton.text("LinksProofStepClose").expect("a step");
        assert!(
            close.contains(
                "<2>2. QED\n    BY <1>4, <1>5, <2>1, L1 DEF Close, Quiet, TypeOK, Helper\n"
            ),
            "{close}"
        );
        assert!(
            close.contains("<2>2. QED\n    BY <1>4, <1>6, <2>1 DEF Close, Member, TypeOK\n"),
            "{close}"
        );
        assert!(
            close.contains("<1>2. TSent'\n  BY DEF Close, TSent, TypeOK, Bound\n"),
            "{close}"
        );
        assert!(
            close.contains("<1>1. TState'\n  BY DEF Close, TState, TypeOK\n"),
            "{close}"
        );
        let top = skeleton.text("LinksProof").expect("a top");
        assert!(
            top.contains("<1>5. ASSUME NEW j \\in Links PROVE Member(j)\n  BY <1>5, L2 DEF Init, Member, TypeOK\n"),
            "{top}"
        );
        assert!(
            top.contains(
                "<1>4. ASSUME NEW j \\in Links PROVE Quiet(j)\n  BY <1>4 DEF Init, Quiet, TypeOK\n"
            ),
            "{top}"
        );
    }

    /// Turns red if a declared budget moves a method or changes their order:
    /// it bounds z3 and leaves the methods the judge gives an obligation
    /// that names none, in their order; or if a theorem that declares none
    /// is printed a budget.
    #[test]
    fn a_budget_bounds_z3_and_keeps_the_default_methods_in_their_order() {
        let used = budget_use("r5");
        assert_eq!(used, "USE SMTT(\"r5\"), Zenon\n");
        let methods: Vec<&str> = super::super::tlaps::DEFAULT_METHODS.split(',').collect();
        assert_eq!(methods, ["smt", "zenon"]);
        let skeleton = print("Mutex", &mutex(), &variables(), &Stages::default());
        for (name, text) in &skeleton.modules {
            assert!(!text.contains("SMTT"), "{name}: {text}");
        }
        let skeleton = print("Links", &links(), &links_variables(), &Stages::default());
        for (name, text) in &skeleton.modules {
            assert!(
                text.contains("\nUSE SMTT(\"r5\"), Zenon\n"),
                "{name}: {text}"
            );
        }
    }

    /// A theorem that rests on a Houdini record, as `theorems::resolve` gives
    /// it: the parts of its type invariant and of its invariant as the record
    /// holds them, and the constants of the record's configuration.
    fn counter() -> Theorem {
        let mut theorem: Theorem = serde_json::from_value(json!({
            "module": "CounterProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "houdini": "Counter.cfg"},
            "type_invariant": {"name": "TypeOK", "parts": ["Typed"]},
            "actions": [{"name": "Up"}, {"name": "Reset"}],
            "assumptions": {"module": "CounterAssumptions", "facts": ["Assumptions"]},
            "implies": ["YAtMostThree"],
            "without": "Same",
            "obligations": 0
        }))
        .expect("a theorem");
        theorem.invariant.parts = ["Same", "XAtLeastZero"]
            .map(|name| Part {
                name: name.to_string(),
                over: None,
            })
            .to_vec();
        theorem.configured = vec![
            ("Bounded".to_string(), "TRUE".to_string()),
            ("Limit".to_string(), "3".to_string()),
        ];
        theorem
    }

    const COUNTER_OPENING: &str = "(* Generated by sce-codegen formal theorems from the theorem CounterProof of the\n   model Counter (docs/adr/0179, D2). Generated again, never edited:\n   a cell that needs more is given a lemma and a hint in the manifest. *)\n";

    /// Turns red if a theorem that rests on a Houdini record is printed
    /// without the module that assumes the constants of the record's
    /// configuration, the base does not define the type invariant and the
    /// invariant from the record, or a proof does not cite the constants.
    #[test]
    fn a_theorem_on_a_houdini_record_defines_its_invariant_and_assumes_the_constants() {
        let skeleton = print(
            "Counter",
            &counter(),
            &["x".to_string(), "y".to_string()],
            &Stages::default(),
        );
        let names: Vec<&str> = skeleton.modules.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(
            names,
            [
                "CounterProofConstants",
                "CounterProofBase",
                "CounterProofStepUp",
                "CounterProofStepReset",
                "CounterProof"
            ]
        );
        let pad = " ".repeat("ASSUME CounterProofConfigured == ".len());
        let constants = format!(
            "---- MODULE CounterProofConstants ----\n{COUNTER_OPENING}EXTENDS Counter\n\n\
             \\* The constants of Counter.cfg, at which the Houdini record the invariant\n\
             \\* rests on is judged: the theorem is stated at them.\n\
             ASSUME CounterProofConfigured == /\\ Bounded = TRUE\n{pad}/\\ Limit = 3\n\
             ====\n"
        );
        assert_eq!(
            skeleton.text("CounterProofConstants"),
            Some(constants.as_str())
        );
        let base = format!(
            "---- MODULE CounterProofBase ----\n{COUNTER_OPENING}\
             EXTENDS Counter, CounterProofConstants, CounterAssumptions, TLAPS\n\n\
             \\* The subset Houdini records at Counter.cfg: the parts of the type\n\
             \\* invariant, then the invariant's.\n\
             TypeOK == /\\ Typed\n\
             Inv == /\\ TypeOK\n       /\\ Same\n       /\\ XAtLeastZero\n\
             ====\n"
        );
        assert_eq!(skeleton.text("CounterProofBase"), Some(base.as_str()));
        let step = skeleton.text("CounterProofStepUp").expect("a step");
        assert!(
            step.contains(
                "<1> USE CounterProofConfigured, Assumptions DEF TypeOK, Typed, Inv\n\
                 <1>1. Typed'\n  BY DEF Up, Typed, TypeOK\n\
                 <1>2. Same'\n  BY DEF Up, Same, TypeOK\n"
            ),
            "{step}"
        );
        let top = skeleton.text("CounterProof").expect("a top");
        assert!(
            top.contains("<1>2. Same\n  BY DEF Init, Same, TypeOK\n"),
            "{top}"
        );
        assert!(
            top.contains(
                "THEOREM InvImpliesYAtMostThree == Inv => YAtMostThree\n  \
                 BY CounterProofConfigured, Assumptions \
                 DEF Inv, TypeOK, Typed, Same, XAtLeastZero, YAtMostThree\n"
            ),
            "{top}"
        );
    }

    /// Turns red if the run that takes a part out of a Houdini record's
    /// invariant keeps that part in the invariant it proves, or loses the
    /// type invariant the record defines.
    #[test]
    fn the_run_without_a_part_of_a_houdini_record_keeps_its_types() {
        let skeleton = print_without(
            "Counter",
            &counter(),
            &["x".to_string(), "y".to_string()],
            &Stages::default(),
        );
        let base = skeleton.text("CounterProofBase").expect("a base");
        assert!(
            base.ends_with(
                "\nInv == /\\ TypeOK\n       /\\ Same\n       /\\ XAtLeastZero\n\n\
                 InvWithoutSame == /\\ TypeOK\n                  /\\ XAtLeastZero\n====\n"
            ),
            "{base}"
        );
        let step = skeleton.text("CounterProofStepReset").expect("a step");
        assert!(!step.contains(". Same'"), "{step}");
        assert!(
            step.contains("<1>1. Typed'\n  BY DEF Reset, Typed, TypeOK\n"),
            "{step}"
        );
    }

    const FLAT: &str = "---- MODULE Flat ----\n\
        EXTENDS Naturals, Lib\n\
        VARIABLES x\n\
        \\* The stage ms_x1 of Microstep.\n\
        Microstep_x1(c, m) ==\n    IF c THEN Succ(m) ELSE m\n\n\
        Microstep(m) ==\n    LET ms_x1 == Microstep_x1(m > 0, m)\n    IN  ms_x1\n\n\
        Other_x == 1\n\n\
        Zero == 0\n\n\
        Init == x = Zero\n\
        Grow == x' = Microstep(x) + Other_x\n\
        Shrink == x' = x\n\
        ====\n";

    const LIB: &str = "---- MODULE Lib ----\nSucc(n) == n + 1\n\nUnread == 2\n====\n";

    /// docs/adr/0179, "Amended 2026-12-07": the base states the definition of
    /// each stage of an operator of the model as a lemma proved by that
    /// definition alone, and a proof opens every definition of the model and
    /// of what it extends that the definitions it opens reach, each stage by
    /// its lemma and never by its definition. Turns red if a stage's lemma is
    /// lost or states another definition, a cell leaves closed a definition
    /// its action or `Init` reaches (where tlapm finds the goal false), opens
    /// a stage by its definition, cites a lemma of a stage it does not reach
    /// or opens a definition it does not reach, or a definition another one
    /// does not read is taken for a stage.
    #[test]
    fn a_proof_opens_what_it_reaches_and_each_stage_by_its_lemma() {
        let theorem: Theorem = serde_json::from_value(json!({
            "module": "FlatProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "parts": ["Positive"]},
            "type_invariant": "TypeOK",
            "actions": [{"name": "Grow"}, {"name": "Shrink"}],
            "assumptions": {"module": "FlatAssumptions", "facts": ["Assumptions"]},
            "implies": ["Exclusion"],
            "without": "Positive",
            "obligations": 0
        }))
        .expect("a theorem");
        let stages = Stages::read(&[FLAT, LIB]);
        let skeleton = print("Flat", &theorem, &["x".to_string()], &stages);
        let base = skeleton.text("FlatProofBase").expect("the base");
        assert!(
            base.ends_with(
                "\nLEMMA Microstep_x1Def ==\n    \\A c, m :\n        Microstep_x1(c, m) = (\n    \
                 IF c THEN Succ(m) ELSE m\n        )\n  BY DEF Microstep_x1\n====\n"
            ),
            "{base}"
        );
        assert!(!base.contains("Other_xDef"), "{base}");
        let grow = skeleton
            .text("FlatProofStepGrow")
            .expect("the step of Grow");
        for cell in [
            "<1>1. TypeOK'\n  BY Microstep_x1Def DEF Grow, TypeOK, Microstep, Other_x, Succ\n",
            "<1>2. Positive'\n  BY Microstep_x1Def DEF Grow, Positive, TypeOK, Microstep, Other_x, Succ\n",
        ] {
            assert!(grow.contains(cell), "{cell} in\n{grow}");
        }
        let shrink = skeleton
            .text("FlatProofStepShrink")
            .expect("the step of Shrink");
        assert!(
            shrink.contains("<1>1. TypeOK'\n  BY DEF Shrink, TypeOK\n"),
            "{shrink}"
        );
        let top = skeleton.text("FlatProof").expect("the top module");
        assert!(
            top.contains("<1>1. TypeOK\n  BY DEF Init, TypeOK, Zero\n"),
            "{top}"
        );
        for closed in ["Microstep_x1Def", "Unread", "Microstep_x1,"] {
            assert!(!top.contains(closed), "{closed} in\n{top}");
        }
        let without = print_without("Flat", &theorem, &["x".to_string()], &stages);
        assert!(without
            .text("FlatProofBase")
            .is_some_and(|text| text.contains("LEMMA Microstep_x1Def ==")));
    }
}
