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
//! A proof opens the definitions it names and no other, as TLAPS keeps hidden
//! every definition a proof does not name: an obligation holds what its step
//! asks for, and a definition no hint names never moves it past z3's budget.
//! An entry that declares `"opens": "reached"` (a flat module's, whose steps
//! no hint names) has each proof open besides what those definitions reach,
//! and cite by its lemmas each one it leaves closed ([`Opens`],
//! docs/adr/0179, "Amended 2026-12-14").
//!
//! - `<T>Constants`, for a theorem that rests on a Houdini record, extends
//!   the model and assumes the constants of the configuration the record is
//!   of, as one named fact every proof cites: the theorem is stated at them;
//! - `<T>Base` extends the model, the module of the constants where there is
//!   one, its assumptions and lemma modules and `TLAPS`, and nothing else;
//!   for a theorem that rests on a Houdini record it defines the type
//!   invariant as the conjunction of its parts the record holds, each a cell
//!   (docs/adr/0221, D2), and the invariant as it and the record's other
//!   candidates, the parts; and, for an entry that opens what its proofs
//!   reach, it states, as lemmas, each definition the proofs leave closed and
//!   cite in place of opening it ([`Definitions`]): a stage of an operator, a
//!   table, and a definition too long written out;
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

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::theorems::{groups, Action, CellHints, Hint, Library, Opens, Param, Part, Theorem};
use super::tla_lex::{self, Body, Lexeme, Token};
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

/// The count of words past which a proof leaves a definition closed: a
/// definition that, written out as tlapm writes it out before a back end runs
/// (each definition it reads that a proof opens written out where it is read,
/// each argument where its parameter stands, each name a `LET` defines where
/// it is read), has more words is cited by the lemma of its definition
/// (docs/adr/0179, "Amended 2026-12-07").
pub const WRITTEN_OUT: usize = 1000;

/// What a proof of a model opens and what it leaves closed, where its entry
/// declares that it opens what it reaches (docs/adr/0179, "Amended 2026-12-07"
/// and "Amended 2026-12-14"): the definitions of the model's module and of the
/// modules it extends, each with the definitions it reads, and the lemmas of
/// each definition a proof leaves closed. Such a proof opens every definition
/// the definitions it opens reach, but those it leaves closed, which are of
/// three kinds:
///
/// - a stage of an operator, a definition `<O>_<s>` of the model's module
///   that its definition `<O>` reads, as the flat writer lifts a stage of the
///   chain `<O>`'s `LET` builds into an operator ("What tlapm does with a
///   chain of stages"), cited by the lemma of its definition: a stage reads
///   the stage before it more than once, so a chain of them opened is written
///   out again as tlapm writes out a `LET`;
/// - a table, written out in the module and reading no variable: a set, a
///   tuple or a record written out, a set of records, and a function or an
///   operator by `CASE` on one key of a string or a number a row ([`Form`]).
///   It is cited by its shape, and by each row whose key what the proof reads
///   holds, so a proof reads the rows it reads and never the whole table; a set
///   of records, a type, has no rows and is cited by its definition;
/// - a definition written out in more than [`WRITTEN_OUT`] words, cited by the
///   lemma of its definition. Where a definition is that long for what it
///   reads, the definition it reads that shortens it most is closed first, so
///   what a proof opens is short and what it leaves closed is written out
///   once, in its lemma.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Definitions {
    /// Each definition, those of the model's module first, each module's in
    /// the order it defines them.
    order: Vec<String>,
    /// The definitions each definition reads.
    reads: BTreeMap<String, BTreeSet<String>>,
    /// The words of each definition.
    words: BTreeMap<String, Words>,
    /// The lemmas of each definition a proof leaves closed, in order.
    closed: BTreeMap<String, Vec<Lemma>>,
}

/// One lemma of a definition a proof leaves closed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lemma {
    name: String,
    text: String,
    /// Where a proof that reaches the definition cites it.
    key: Key,
    /// Whether its words are what a proof that cites it reads: a row's and a
    /// definition's are, and a set of records', a member of which is read by
    /// each field; the shape of a table, which names every key, is not.
    reading: bool,
    /// The definitions it reads.
    reads: BTreeSet<String>,
    /// Its words.
    words: Words,
}

/// Where a proof cites a lemma.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Key {
    /// Wherever the definition is reached.
    Always,
    /// Where each of these words is read: a name, a number, or a string as it
    /// is written.
    Words(Vec<String>),
    /// Where the row is read by its index: `<table>[<index>]`.
    Index(String, String),
}

/// The words a text reads, each name, number and string as it is written,
/// and each row of a table it reads by an index.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Words {
    words: BTreeSet<String>,
    indices: BTreeSet<(String, String)>,
}

impl Words {
    fn of(lexemes: &[Lexeme]) -> Self {
        let mut found = Self::default();
        for lexeme in lexemes {
            if let Some(word) = spelled(&lexeme.token) {
                found.words.insert(word.to_string());
            }
        }
        for window in lexemes.windows(4) {
            if let (Token::Word(table), Token::Symbol(open), Some(index), Token::Symbol(close)) = (
                &window[0].token,
                &window[1].token,
                spelled(&window[2].token),
                &window[3].token,
            ) {
                if open == "[" && close == "]" {
                    found.indices.insert((table.clone(), index.to_string()));
                }
            }
        }
        found
    }

    fn add(&mut self, other: &Words) {
        self.words.extend(other.words.iter().cloned());
        self.indices.extend(other.indices.iter().cloned());
    }

    fn hold(&self, key: &Key) -> bool {
        match key {
            Key::Always => true,
            Key::Words(words) => words.iter().all(|word| self.words.contains(word)),
            Key::Index(table, index) => self.indices.contains(&(table.clone(), index.clone())),
        }
    }
}

/// A name, a number or a string as it is written.
fn spelled(token: &Token) -> Option<&str> {
    match token {
        Token::Word(word) | Token::Text(word) => Some(word),
        _ => None,
    }
}

/// The definitions among `defined` that `lexemes` read, but `own`.
fn names_read(lexemes: &[Lexeme], defined: &BTreeSet<String>, own: &str) -> BTreeSet<String> {
    lexemes
        .iter()
        .filter_map(|lexeme| match &lexeme.token {
            Token::Word(word) if defined.contains(word) && word != own => Some(word.clone()),
            _ => None,
        })
        .collect()
}

impl Definitions {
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
        let mut variables: BTreeSet<String> = BTreeSet::new();
        let mut taken: BTreeSet<String> = BTreeSet::new();
        let mut booleans: BTreeSet<String> = BTreeSet::new();
        for (at, text) in modules.iter().enumerate() {
            let module = tla_lex::read(text);
            taken.extend(module.constants);
            taken.extend(module.variables.iter().cloned());
            variables.extend(module.variables);
            let typed = booleans_of(text);
            for body in tla_lex::bodies(text) {
                if bodies.iter().any(|known| known.name == body.name) {
                    continue;
                }
                if at == 0 {
                    model.insert(body.name.clone());
                }
                if typed.contains(&body.name) {
                    booleans.insert(body.name.clone());
                }
                bodies.push(body);
            }
        }
        let defined: BTreeSet<String> = bodies.iter().map(|body| body.name.clone()).collect();
        taken.extend(defined.iter().cloned());
        let lexed: BTreeMap<String, Vec<Lexeme>> = bodies
            .iter()
            .map(|body| (body.name.clone(), tla_lex::lex(&body.text)))
            .collect();
        let reads: BTreeMap<String, BTreeSet<String>> = lexed
            .iter()
            .map(|(name, lexemes)| (name.clone(), names_read(lexemes, &defined, name)))
            .collect();
        let state = state_level(&lexed, &reads, &variables);
        let stages: BTreeSet<&str> = bodies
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
            .map(|body| body.name.as_str())
            .collect();
        let forms: BTreeMap<&str, Form> = bodies
            .iter()
            .filter(|body| !stages.contains(body.name.as_str()) && !state.contains(&body.name))
            .filter_map(|body| Form::of(body).map(|form| (body.name.as_str(), form)))
            .collect();
        let order: Vec<String> = bodies.iter().map(|body| body.name.clone()).collect();
        let mut shut: BTreeSet<String> = stages
            .iter()
            .chain(forms.keys())
            .map(|name| name.to_string())
            .collect();
        let table: Bodies<'_> = bodies
            .iter()
            .map(|body| {
                let lexemes = lexed.get(&body.name).map_or(&[][..], Vec::as_slice);
                (body.name.clone(), (body.params.as_slice(), lexemes))
            })
            .collect();
        let too_long = long(&order, &table, &reads, &mut shut);
        let made = |owner: &str, (name, text, key, reading): Stated| {
            let lexemes = tla_lex::lex(&text);
            Lemma {
                name,
                reads: names_read(&lexemes, &defined, owner),
                words: Words::of(&lexemes),
                text,
                key,
                reading,
            }
        };
        let mut closed: BTreeMap<String, Vec<Lemma>> = BTreeMap::new();
        for body in &bodies {
            let name = body.name.as_str();
            let boolean = booleans.contains(name);
            let lemmas: Vec<Lemma> = if stages.contains(name) || too_long.contains(name) {
                let lemma_name = format!("{name}Def");
                let text = defining(&lemma_name, body, boolean);
                vec![made(name, (lemma_name, text, Key::Always, true))]
            } else if let Some(form) = forms.get(name) {
                form.lemmas(body, boolean, &taken)
                    .into_iter()
                    .map(|stated| made(name, stated))
                    .collect()
            } else {
                continue;
            };
            closed.insert(name.to_string(), lemmas);
        }
        let words = lexed
            .iter()
            .map(|(name, lexemes)| (name.clone(), Words::of(lexemes)))
            .collect();
        Self {
            order,
            reads,
            words,
            closed,
        }
    }

    /// What a proof that opens the definitions `opened` opens besides: the
    /// lemmas it cites, each definition's in the order [`Definitions::order`]
    /// holds the definitions, and each other definition it reaches, in that
    /// order. It reaches what the definitions it opens read, and what the
    /// lemmas it cites read; it cites, of each definition it reaches and
    /// leaves closed, each lemma whose key what it reads holds (the words of
    /// what it opens and of the lemmas it cites that read), until it reaches
    /// no more.
    fn opened(&self, opened: &[&str]) -> (Vec<&str>, Vec<&str>) {
        let mut reached: BTreeSet<&str> = opened.iter().copied().collect();
        let mut waiting: Vec<&str> = opened.to_vec();
        let mut read = Words::default();
        let mut cited: BTreeSet<&str> = BTreeSet::new();
        loop {
            while let Some(name) = waiting.pop() {
                if !opened.contains(&name) && self.closed.contains_key(name) {
                    continue;
                }
                if let Some(words) = self.words.get(name) {
                    read.add(words);
                }
                for next in self.reads.get(name).into_iter().flatten() {
                    if reached.insert(next.as_str()) {
                        waiting.push(next.as_str());
                    }
                }
            }
            let mut more = false;
            for name in &self.order {
                if !reached.contains(name.as_str()) || opened.contains(&name.as_str()) {
                    continue;
                }
                for lemma in self.closed.get(name).into_iter().flatten() {
                    if cited.contains(lemma.name.as_str()) || !read.hold(&lemma.key) {
                        continue;
                    }
                    cited.insert(lemma.name.as_str());
                    more = true;
                    if lemma.reading {
                        read.add(&lemma.words);
                    }
                    for next in &lemma.reads {
                        if reached.insert(next.as_str()) {
                            waiting.push(next.as_str());
                        }
                    }
                }
            }
            if !more {
                break;
            }
        }
        let lemmas = self
            .order
            .iter()
            .filter(|name| reached.contains(name.as_str()) && !opened.contains(&name.as_str()))
            .flat_map(|name| self.closed.get(name).into_iter().flatten())
            .filter(|lemma| cited.contains(lemma.name.as_str()))
            .map(|lemma| lemma.name.as_str())
            .collect();
        let definitions = self
            .order
            .iter()
            .map(String::as_str)
            .filter(|name| {
                reached.contains(name) && !self.closed.contains_key(*name) && !opened.contains(name)
            })
            .collect();
        (lemmas, definitions)
    }

    /// The text of each lemma named in `cited`, in the order the definitions
    /// are and each definition's lemmas are.
    fn texts(&self, cited: &BTreeSet<String>) -> Vec<&str> {
        self.order
            .iter()
            .flat_map(|name| self.closed.get(name).into_iter().flatten())
            .filter(|lemma| cited.contains(&lemma.name))
            .map(|lemma| lemma.text.as_str())
            .collect()
    }
}

/// The definitions of `text` whose type, as the line before each states it
/// for Apalache (`\* @type: Bool;`, `\* @type: (..) => Bool;`), is a truth
/// value: a lemma states such a definition by `<=>`.
fn booleans_of(text: &str) -> BTreeSet<String> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .windows(2)
        .filter_map(|pair| {
            let typed = pair[0]
                .trim()
                .strip_prefix("\\* @type:")?
                .trim()
                .strip_suffix(';')?
                .trim();
            if typed != "Bool" && !typed.ends_with("=> Bool") {
                return None;
            }
            let name: String = pair[1]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

/// The definitions that read a variable, by its name or through a definition
/// that does; no table is one of them.
fn state_level(
    lexed: &BTreeMap<String, Vec<Lexeme>>,
    reads: &BTreeMap<String, BTreeSet<String>>,
    variables: &BTreeSet<String>,
) -> BTreeSet<String> {
    let mut state: BTreeSet<String> = lexed
        .iter()
        .filter(|(_, lexemes)| reads_variable(lexemes, variables))
        .map(|(name, _)| name.clone())
        .collect();
    loop {
        let more: Vec<String> = reads
            .iter()
            .filter(|(name, read)| !state.contains(*name) && read.iter().any(|r| state.contains(r)))
            .map(|(name, _)| name.clone())
            .collect();
        if more.is_empty() {
            return state;
        }
        state.extend(more);
    }
}

/// Whether `lexemes` read one of `variables`: a variable's name that labels no
/// field (`r.v`, `[v |-> ..]`, `[v : ..]`).
fn reads_variable(lexemes: &[Lexeme], variables: &BTreeSet<String>) -> bool {
    let symbol = |at: Option<usize>, of: &str| {
        at.and_then(|at| lexemes.get(at))
            .is_some_and(|lexeme| matches!(&lexeme.token, Token::Symbol(s) if s == of))
    };
    lexemes.iter().enumerate().any(|(at, lexeme)| {
        matches!(&lexeme.token, Token::Word(word) if variables.contains(word))
            && !symbol(at.checked_sub(1), ".")
            && !symbol(Some(at + 1), "|")
            && !symbol(Some(at + 1), ":")
    })
}

/// The definitions written out in more than [`WRITTEN_OUT`] words, each with the
/// definitions `closed` holds left closed, and the definitions closed to keep
/// one shorter (each also added to `closed`). Each definition is weighed after
/// those it reads: where it is longer than the bound, the definition it reads
/// whose closing shortens it most is closed, until it is short enough or no
/// closing shortens it, and then it is closed itself if it is still longer.
fn long(
    order: &[String],
    table: &Bodies<'_>,
    reads: &BTreeMap<String, BTreeSet<String>>,
    closed: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let size = |name: &str, closed: &BTreeSet<String>| {
        let unit = table.get(name).map_or(0, |(params, _)| params.len());
        Writer {
            bodies: table,
            closed,
            memo: BTreeMap::new(),
        }
        .applied(name, vec![1; unit])
    };
    let mut long = BTreeSet::new();
    for name in postorder(order, reads) {
        if closed.contains(&name) {
            continue;
        }
        let mut written = size(&name, closed);
        while written > WRITTEN_OUT {
            let mut best: Option<(usize, String)> = None;
            for read in reads.get(&name).into_iter().flatten() {
                if closed.contains(read) {
                    continue;
                }
                closed.insert(read.clone());
                let shorter = size(&name, closed);
                closed.remove(read);
                if shorter < best.as_ref().map_or(written, |(at, _)| *at) {
                    best = Some((shorter, read.clone()));
                }
            }
            let Some((shorter, read)) = best else {
                break;
            };
            closed.insert(read.clone());
            long.insert(read);
            written = shorter;
        }
        if written > WRITTEN_OUT {
            closed.insert(name.clone());
            long.insert(name);
        }
    }
    long
}

/// Each definition of `order` after every definition it reads.
fn postorder(order: &[String], reads: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out: Vec<String> = Vec::new();
    for name in order {
        visit(name, reads, &mut seen, &mut out);
    }
    out
}

fn visit(
    name: &str,
    reads: &BTreeMap<String, BTreeSet<String>>,
    seen: &mut BTreeSet<String>,
    out: &mut Vec<String>,
) {
    if !seen.insert(name.to_string()) {
        return;
    }
    for read in reads.get(name).into_iter().flatten() {
        visit(read, reads, seen, out);
    }
    out.push(name.to_string());
}

/// Each definition by its name, with its parameters and its words.
type Bodies<'d> = BTreeMap<String, (&'d [String], &'d [Lexeme])>;

/// What a name a `LET` defines is written out to where it is read.
#[derive(Clone)]
enum Local<'t> {
    /// A name without parameters: its count of words.
    Words(usize),
    /// An operator: its parameters, its definition and the names defined
    /// where it is.
    Operator {
        params: Vec<String>,
        lexemes: &'t [Lexeme],
        scope: Scope<'t>,
    },
}

type Scope<'t> = BTreeMap<String, Local<'t>>;

/// The count of words of a definition written out as tlapm writes it out
/// before a back end runs: a definition `closed` holds is one word and its
/// arguments, any other is its definition with each argument where its
/// parameter stands, and a name a `LET` defines is its definition where it
/// is read.
struct Writer<'d> {
    bodies: &'d Bodies<'d>,
    closed: &'d BTreeSet<String>,
    /// The count of each definition applied to arguments of each count.
    memo: BTreeMap<(String, Vec<usize>), usize>,
}

impl<'d> Writer<'d> {
    /// The count of `name` applied to arguments of the counts `args`.
    fn applied(&mut self, name: &str, args: Vec<usize>) -> usize {
        let key = (name.to_string(), args);
        if let Some(count) = self.memo.get(&key) {
            return *count;
        }
        let bodies = self.bodies;
        let Some((params, lexemes)) = bodies.get(name).copied() else {
            return 1;
        };
        self.memo.insert(key.clone(), 1);
        let scope: Scope<'d> = params
            .iter()
            .zip(key.1.iter().copied().chain(std::iter::repeat(1)))
            .map(|(param, count)| (param.clone(), Local::Words(count)))
            .collect();
        let count = self.count(lexemes, &scope);
        self.memo.insert(key, count);
        count
    }

    /// The count of `lexemes` written out, with the names `scope` defines.
    fn count(&mut self, lexemes: &'d [Lexeme], scope: &Scope<'d>) -> usize {
        let bodies = self.bodies;
        let mut total = 0usize;
        let mut at = 0;
        while at < lexemes.len() {
            let Token::Word(word) = &lexemes[at].token else {
                total = total.saturating_add(1);
                at += 1;
                continue;
            };
            let applied = matches!(
                lexemes.get(at + 1).map(|lexeme| &lexeme.token),
                Some(Token::Symbol(s)) if s == "("
            );
            if word == "LET" {
                let (locals, after) = let_in(lexemes, at);
                let mut inner = scope.clone();
                for (name, params, range) in locals {
                    let local = if params.is_empty() {
                        Local::Words(self.count(&lexemes[range], &inner))
                    } else {
                        Local::Operator {
                            params,
                            lexemes: &lexemes[range],
                            scope: inner.clone(),
                        }
                    };
                    inner.insert(name, local);
                }
                return total
                    .saturating_add(1)
                    .saturating_add(self.count(&lexemes[after..], &inner));
            }
            if let Some(local) = scope.get(word) {
                match local {
                    Local::Words(count) => {
                        total = total.saturating_add(*count);
                        at += 1;
                    }
                    Local::Operator {
                        params,
                        lexemes: defined,
                        scope: outer,
                    } if applied => {
                        let (args, end) = arguments(lexemes, at + 1);
                        let mut bound = outer.clone();
                        for (param, arg) in params.iter().zip(args.iter().copied()) {
                            let count = self.count(arg, scope);
                            bound.insert(param.clone(), Local::Words(count));
                        }
                        total = total.saturating_add(self.count(defined, &bound));
                        at = end;
                    }
                    Local::Operator { .. } => {
                        total = total.saturating_add(1);
                        at += 1;
                    }
                }
                continue;
            }
            let Some((params, _)) = bodies.get(word.as_str()) else {
                total = total.saturating_add(1);
                at += 1;
                continue;
            };
            if applied && !params.is_empty() {
                let (args, end) = arguments(lexemes, at + 1);
                let counts: Vec<usize> = args
                    .iter()
                    .copied()
                    .map(|arg| self.count(arg, scope))
                    .collect();
                let count = if self.closed.contains(word) {
                    counts.iter().fold(1usize, |sum, count| {
                        sum.saturating_add(count.saturating_add(1))
                    })
                } else {
                    self.applied(word, counts)
                };
                total = total.saturating_add(count);
                at = end;
            } else {
                let count = if self.closed.contains(word) {
                    1
                } else {
                    self.applied(word, Vec::new())
                };
                total = total.saturating_add(count);
                at += 1;
            }
        }
        total
    }
}

/// The word at `at` of `lexemes`, where a name, a number or a keyword is.
fn word_at(lexemes: &[Lexeme], at: usize) -> Option<&str> {
    match lexemes.get(at).map(|lexeme| &lexeme.token) {
        Some(Token::Word(word)) => Some(word.as_str()),
        _ => None,
    }
}

/// The symbol at `at` of `lexemes`, where one is.
fn symbol_at(lexemes: &[Lexeme], at: usize) -> Option<&str> {
    match lexemes.get(at).map(|lexeme| &lexeme.token) {
        Some(Token::Symbol(symbol)) => Some(symbol.as_str()),
        _ => None,
    }
}

/// The names a `LET` defines, each with its parameters and where its
/// definition is.
type Locals = Vec<(String, Vec<String>, Range<usize>)>;

/// The definitions of the `LET` at `at`, and where the expression after its
/// `IN` begins.
fn let_in(lexemes: &[Lexeme], at: usize) -> (Locals, usize) {
    let mut nested = 0usize;
    let mut end = lexemes.len();
    for i in at + 1..lexemes.len() {
        match word_at(lexemes, i) {
            Some("LET") => nested += 1,
            Some("IN") if nested == 0 => {
                end = i;
                break;
            }
            Some("IN") => nested -= 1,
            _ => {}
        }
    }
    let mut heads: Vec<(usize, usize, String, Vec<String>)> = Vec::new();
    let mut nested = 0usize;
    let mut i = at + 1;
    while i < end {
        match word_at(lexemes, i) {
            Some("LET") => nested += 1,
            Some("IN") => nested = nested.saturating_sub(1),
            Some(name) if nested == 0 => {
                if symbol_at(lexemes, i + 1) == Some("==") {
                    heads.push((i, i + 2, name.to_string(), Vec::new()));
                    i += 2;
                    continue;
                }
                if symbol_at(lexemes, i + 1) == Some("(") {
                    let close = (i + 2..end)
                        .find(|j| symbol_at(lexemes, *j) == Some(")"))
                        .filter(|close| symbol_at(lexemes, close + 1) == Some("=="));
                    if let Some(close) = close {
                        let params = (i + 2..close)
                            .filter_map(|j| word_at(lexemes, j))
                            .map(str::to_string)
                            .collect();
                        heads.push((i, close + 2, name.to_string(), params));
                        i = close + 2;
                        continue;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    let locals = heads
        .iter()
        .enumerate()
        .map(|(k, (_, from, name, params))| {
            let to = heads.get(k + 1).map_or(end, |next| next.0);
            (name.clone(), params.clone(), *from..to.max(*from))
        })
        .collect();
    (locals, (end + 1).min(lexemes.len()))
}

/// The arguments of the application whose `(` is at `open`, and where it ends.
fn arguments(lexemes: &[Lexeme], open: usize) -> (Vec<&[Lexeme]>, usize) {
    let symbol = |i: usize| symbol_at(lexemes, i).unwrap_or_default();
    let mut depth = 0usize;
    let mut from = open + 1;
    let mut args: Vec<&[Lexeme]> = Vec::new();
    let mut at = open;
    while at < lexemes.len() {
        match symbol(at) {
            "(" | "[" | "{" => depth += 1,
            "<" if symbol(at + 1) == "<" => {
                depth += 1;
                at += 2;
                continue;
            }
            ">" if symbol(at + 1) == ">" => {
                depth = depth.saturating_sub(1);
                at += 2;
                continue;
            }
            ")" | "]" | "}" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    args.push(&lexemes[from.min(at)..at]);
                    return (args, at + 1);
                }
            }
            "," if depth == 1 => {
                args.push(&lexemes[from..at]);
                from = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    args.push(&lexemes[from.min(lexemes.len())..]);
    (args, lexemes.len())
}

/// A lemma as a table states it: its name, its text, its key, and whether
/// its words are what a proof that cites it reads.
type Stated = (String, String, Key, bool);

/// The form of a table a definition writes out, reading no variable: what a
/// proof that leaves it closed reads it by.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Form {
    /// `{e1, .., en}`, each member on its line.
    Set(Vec<Piece>),
    /// `<<r1, .., rn>>`: its rows.
    Tuple(Vec<Piece>),
    /// `[f1 |-> e1, ..]`: each field and its value.
    Record(Vec<(String, Piece)>),
    /// `[f1 : S1, ..]`, each set of values on one line: a type, which a
    /// proof reads whole and so cites by its definition.
    Records,
    /// `[x \in S |-> CASE x = k1 -> e1 [] ..]`, a function over the domain `S`
    /// whose rows do not read `x`, or `Op(.., x, ..) == CASE x = k1 -> e1 [] ..`:
    /// the name its key is, its domain, each row by its key (a string or a
    /// number), and the value of every other key.
    Table {
        by: String,
        domain: Option<Piece>,
        rows: Vec<(String, Piece)>,
        other: Option<Piece>,
    },
}

/// A part of a definition's text as a lemma writes it: on its one line, or
/// its lines where they stand in the module.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    text: String,
    lines: bool,
}

impl Piece {
    /// The whole definition of `body`, its lines where they stand.
    fn whole(body: &Body) -> Self {
        Self {
            text: body.text.clone(),
            lines: true,
        }
    }

    /// The part `range` of `text`, a definition's lines.
    fn of(text: &str, range: Range<usize>) -> Self {
        let range = trimmed(text, range);
        let slice = &text[range.clone()];
        if !slice.contains('\n') {
            return Self {
                text: slice.to_string(),
                lines: false,
            };
        }
        let column = text[..range.start]
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count());
        Self {
            text: format!("{}{slice}", " ".repeat(column)),
            lines: true,
        }
    }
}

/// `range` of `text` without the space around it.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let slice = &text[range.clone()];
    let start = range.start + (slice.len() - slice.trim_start().len());
    let end = range.end - (slice.len() - slice.trim_end().len());
    start..end.max(start)
}

/// The depth of brackets each byte of `text` stands at, and none in a string
/// or a comment: a bracket stands at the depth outside it, `<<` and `>>` are
/// brackets, and `[]` is none.
fn depths(text: &str) -> Vec<Option<usize>> {
    let bytes = text.as_bytes();
    let mut out = vec![None; bytes.len()];
    let mut depth = 0usize;
    let mut at = 0;
    while at < bytes.len() {
        let next = bytes.get(at + 1).copied();
        match bytes[at] {
            b'"' => {
                at += 1;
                while at < bytes.len() && bytes[at] != b'"' {
                    if bytes[at] == b'\\' {
                        at += 1;
                    }
                    at += 1;
                }
                at += 1;
            }
            b'\\' if next == Some(b'*') => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            b'(' if next == Some(b'*') => {
                let mut nested = 0usize;
                while at < bytes.len() {
                    if bytes[at] == b'(' && bytes.get(at + 1) == Some(&b'*') {
                        nested += 1;
                        at += 2;
                    } else if bytes[at] == b'*' && bytes.get(at + 1) == Some(&b')') {
                        nested = nested.saturating_sub(1);
                        at += 2;
                        if nested == 0 {
                            break;
                        }
                    } else {
                        at += 1;
                    }
                }
            }
            b'[' if next == Some(b']') => {
                out[at] = Some(depth);
                out[at + 1] = Some(depth);
                at += 2;
            }
            b'<' if next == Some(b'<') => {
                out[at] = Some(depth);
                out[at + 1] = Some(depth);
                depth += 1;
                at += 2;
            }
            b'>' if next == Some(b'>') => {
                depth = depth.saturating_sub(1);
                out[at] = Some(depth);
                out[at + 1] = Some(depth);
                at += 2;
            }
            b'(' | b'[' | b'{' => {
                out[at] = Some(depth);
                depth += 1;
                at += 1;
            }
            b')' | b']' | b'}' => {
                depth = depth.saturating_sub(1);
                out[at] = Some(depth);
                at += 1;
            }
            _ => {
                out[at] = Some(depth);
                at += 1;
            }
        }
    }
    out
}

/// The places in `range` of `text` where `sep` stands at `depth`; `->` is
/// not the end of `|->`.
fn at_depth(
    text: &str,
    depths: &[Option<usize>],
    range: Range<usize>,
    depth: usize,
    sep: &str,
) -> Vec<usize> {
    let bytes = text.as_bytes();
    range
        .filter(|at| {
            depths.get(*at) == Some(&Some(depth))
                && bytes[*at..].starts_with(sep.as_bytes())
                && !(sep == "->" && *at > 0 && bytes[*at - 1] == b'|')
        })
        .collect()
}

/// `range` of `text` cut at each place `sep` stands at `depth`.
fn cut(
    text: &str,
    depths: &[Option<usize>],
    range: Range<usize>,
    depth: usize,
    sep: &str,
) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut from = range.start;
    for at in at_depth(text, depths, range.clone(), depth, sep) {
        if at < from {
            continue;
        }
        parts.push(from..at);
        from = at + sep.len();
    }
    parts.push(from..range.end.max(from));
    parts
}

/// What `range` of `text` holds between `open` and `close`, where they
/// enclose all of it.
fn enclosed(
    text: &str,
    depths: &[Option<usize>],
    range: Range<usize>,
    open: &str,
    close: &str,
) -> Option<Range<usize>> {
    let range = trimmed(text, range);
    let bytes = &text.as_bytes()[range.clone()];
    if range.len() < open.len() + close.len()
        || !bytes.starts_with(open.as_bytes())
        || !bytes.ends_with(close.as_bytes())
    {
        return None;
    }
    let outer = depths.get(range.start).copied().flatten()?;
    let inner = range.start + open.len()..range.end - close.len();
    inner
        .clone()
        .all(|at| depths[at].is_none_or(|depth| depth > outer))
        .then_some(inner)
}

/// Whether `word` is a name.
fn is_name(word: &str) -> bool {
    word.chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
        && word.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// Whether `word` is a string or a number, as a key is written.
fn is_key(word: &str) -> bool {
    let quoted = word.len() >= 2
        && word.starts_with('"')
        && word.ends_with('"')
        && !word[1..word.len() - 1].contains('"');
    quoted || (!word.is_empty() && word.bytes().all(|b| b.is_ascii_digit()))
}

/// The words of `text` as a key is read by them.
fn words_of(text: &str) -> Vec<String> {
    tla_lex::lex(text)
        .iter()
        .filter_map(|lexeme| spelled(&lexeme.token).map(str::to_string))
        .collect()
}

impl Form {
    /// The form of the definition of `body`, where it is a table.
    fn of(body: &Body) -> Option<Self> {
        let text = body.text.as_str();
        let depths = depths(text);
        let whole = trimmed(text, 0..text.len());
        if !body.params.is_empty() {
            let (by, rows, other) = cases(text, &depths, whole, 0, &body.params)?;
            return Some(Self::Table {
                by,
                domain: None,
                rows,
                other,
            });
        }
        if let Some(inner) = enclosed(text, &depths, whole.clone(), "{", "}") {
            if !at_depth(text, &depths, inner.clone(), 1, ":").is_empty() {
                return None;
            }
            let members = items(text, &depths, inner)?;
            return members
                .iter()
                .all(|member| !member.lines)
                .then_some(Self::Set(members));
        }
        if let Some(inner) = enclosed(text, &depths, whole.clone(), "<<", ">>") {
            return items(text, &depths, inner).map(Self::Tuple);
        }
        let inner = enclosed(text, &depths, whole, "[", "]")?;
        if let Some(maps) = at_depth(text, &depths, inner.clone(), 1, "|->")
            .first()
            .copied()
        {
            if let Some((bound, set)) = text[inner.start..maps].split_once("\\in") {
                let by = bound.trim();
                let begins = inner.start + bound.len() + 3;
                let domain = Piece::of(text, begins..begins + set.len());
                if !is_name(by) || domain.lines || domain.text.is_empty() {
                    return None;
                }
                let keys = [by.to_string()];
                let (by, rows, other) = cases(text, &depths, maps + 3..inner.end, 1, &keys)?;
                let free = rows.iter().all(|(_, value)| {
                    !tla_lex::lex(&value.text)
                        .iter()
                        .any(|lexeme| matches!(&lexeme.token, Token::Word(word) if *word == by))
                });
                return free.then_some(Self::Table {
                    by,
                    domain: Some(domain),
                    rows,
                    other,
                });
            }
            return labelled(text, &depths, inner, "|->").map(Self::Record);
        }
        let fields = labelled(text, &depths, inner, ":")?;
        fields
            .iter()
            .all(|(_, set)| !set.lines)
            .then_some(Self::Records)
    }

    /// The lemmas of the table `body` defines, each by its name, its text, its
    /// key and whether its words are what a proof reads, each proved by the
    /// definition alone, what it reads left closed; `boolean` where its values
    /// are truth values, and `taken` the names a bound name must not be.
    fn lemmas(&self, body: &Body, boolean: bool, taken: &BTreeSet<String>) -> Vec<Stated> {
        let name = body.name.as_str();
        let by: &[&str] = &[name];
        let shape = format!("{name}Shape");
        let row = |at: usize| format!("{name}Row{}", at + 1);
        let equals = if boolean { "<=>" } else { "=" };
        match self {
            Self::Set(members) => {
                let listed: Vec<&str> = members.iter().map(|member| member.text.as_str()).collect();
                let mut out = vec![(
                    shape.clone(),
                    lemma(
                        &shape,
                        "",
                        &format!("{name} \\subseteq {{{}}}", listed.join(", ")),
                        by,
                    ),
                    Key::Always,
                    false,
                )];
                for (at, member) in members.iter().enumerate() {
                    out.push((
                        row(at),
                        lemma(&row(at), "", &format!("({}) \\in {name}", member.text), by),
                        Key::Words(words_of(&member.text)),
                        true,
                    ));
                }
                out
            }
            Self::Tuple(rows) => {
                let some = fresh(rows.len(), taken);
                let mut out = vec![(
                    shape.clone(),
                    lemma(
                        &shape,
                        "",
                        &format!("\\E {} : {name} = <<{}>>", some.join(", "), some.join(", ")),
                        by,
                    ),
                    Key::Always,
                    false,
                )];
                for (at, value) in rows.iter().enumerate() {
                    let index = (at + 1).to_string();
                    out.push((
                        row(at),
                        lemma(
                            &row(at),
                            "",
                            &related(&format!("{name}[{index}]"), "=", value),
                            by,
                        ),
                        Key::Index(name.to_string(), index),
                        true,
                    ));
                }
                out
            }
            Self::Record(fields) => {
                let some = fresh(fields.len(), taken);
                let own: Vec<String> = fields
                    .iter()
                    .zip(&some)
                    .map(|((field, _), value)| format!("{field} |-> {value}"))
                    .collect();
                let mut out = vec![(
                    shape.clone(),
                    lemma(
                        &shape,
                        "",
                        &format!("\\E {} : {name} = [{}]", some.join(", "), own.join(", ")),
                        by,
                    ),
                    Key::Always,
                    false,
                )];
                for (at, (field, value)) in fields.iter().enumerate() {
                    out.push((
                        row(at),
                        lemma(
                            &row(at),
                            "",
                            &related(&format!("{name}.{field}"), "=", value),
                            by,
                        ),
                        Key::Words(vec![field.clone()]),
                        true,
                    ));
                }
                out
            }
            Self::Records => {
                let defined = format!("{name}Def");
                let text = defining(&defined, body, boolean);
                vec![(defined, text, Key::Always, true)]
            }
            Self::Table {
                by: key,
                domain,
                rows,
                other,
            } => {
                let keys: Vec<&str> = rows.iter().map(|(written, _)| written.as_str()).collect();
                let keys = keys.join(", ");
                let others = format!("{name}Other");
                let mut out = Vec::new();
                match domain {
                    Some(domain) => {
                        out.push((
                            shape.clone(),
                            lemma(
                                &shape,
                                "",
                                &format!("DOMAIN {name} = ({})", domain.text),
                                by,
                            ),
                            Key::Always,
                            false,
                        ));
                        for (at, (row_key, value)) in rows.iter().enumerate() {
                            out.push((
                                row(at),
                                lemma(
                                    &row(at),
                                    "",
                                    &related(&format!("{name}[{row_key}]"), "=", value),
                                    by,
                                ),
                                Key::Words(vec![row_key.clone()]),
                                true,
                            ));
                        }
                        if let Some(other) = other {
                            out.push((
                                others.clone(),
                                lemma(
                                    &others,
                                    &format!("{key} \\in {}", domain.text),
                                    &format!(
                                        "{key} \\notin {{{keys}}} => {}",
                                        related(&format!("{name}[{key}]"), "=", other)
                                    ),
                                    by,
                                ),
                                Key::Always,
                                false,
                            ));
                        }
                    }
                    None => {
                        let params = body.params.join(", ");
                        let applied = format!("{name}({params})");
                        for (at, (row_key, value)) in rows.iter().enumerate() {
                            out.push((
                                row(at),
                                lemma(
                                    &row(at),
                                    &params,
                                    &format!(
                                        "{key} = {row_key} => {}",
                                        related(&applied, equals, value)
                                    ),
                                    by,
                                ),
                                Key::Words(vec![row_key.clone()]),
                                true,
                            ));
                        }
                        if let Some(other) = other {
                            out.push((
                                others.clone(),
                                lemma(
                                    &others,
                                    &params,
                                    &format!(
                                        "{key} \\notin {{{keys}}} => {}",
                                        related(&applied, equals, other)
                                    ),
                                    by,
                                ),
                                Key::Always,
                                false,
                            ));
                        }
                    }
                }
                out
            }
        }
    }
}

/// The items of `inner` of `text` that stand apart by commas, none empty.
fn items(text: &str, depths: &[Option<usize>], inner: Range<usize>) -> Option<Vec<Piece>> {
    if text[inner.clone()].trim().is_empty() {
        return Some(Vec::new());
    }
    cut(text, depths, inner, 1, ",")
        .into_iter()
        .map(|item| {
            let piece = Piece::of(text, item);
            (!piece.text.is_empty()).then_some(piece)
        })
        .collect()
}

/// The fields of `inner` of `text`, each a name, `sep` and its value.
fn labelled(
    text: &str,
    depths: &[Option<usize>],
    inner: Range<usize>,
    sep: &str,
) -> Option<Vec<(String, Piece)>> {
    cut(text, depths, inner, 1, ",")
        .into_iter()
        .map(|item| {
            let at = *at_depth(text, depths, item.clone(), 1, sep).first()?;
            let field = text[item.start..at].trim();
            let value = Piece::of(text, at + sep.len()..item.end);
            if !is_name(field) || value.text.is_empty() {
                return None;
            }
            Some((field.to_string(), value))
        })
        .collect()
}

/// A `CASE` read as a table: the name each guard holds equal to a key, each
/// row's key and value, and the value of `OTHER`.
type Cases = (String, Vec<(String, Piece)>, Option<Piece>);

/// The rows of the `CASE` that `range` of `text` is, at `depth`, where each
/// guard but `OTHER` is one of `keys`, the same one, equal to a string or a
/// number.
fn cases(
    text: &str,
    depths: &[Option<usize>],
    range: Range<usize>,
    depth: usize,
    keys: &[String],
) -> Option<Cases> {
    let range = trimmed(text, range);
    let written = &text[range.clone()];
    if !written
        .strip_prefix("CASE")
        .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    {
        return None;
    }
    let mut by: Option<String> = None;
    let mut rows: Vec<(String, Piece)> = Vec::new();
    let mut other: Option<Piece> = None;
    for arm in cut(text, depths, range.start + 4..range.end, depth, "[]") {
        let to = *at_depth(text, depths, arm.clone(), depth, "->").first()?;
        let guard = text[arm.start..to].trim();
        let value = Piece::of(text, to + 2..arm.end);
        if guard == "OTHER" {
            other = Some(value);
            continue;
        }
        let (name, key) = guard.split_once('=')?;
        let (name, key) = (name.trim(), key.trim());
        if !keys.iter().any(|k| k == name)
            || !is_key(key)
            || by.as_deref().is_some_and(|b| b != name)
        {
            return None;
        }
        by = Some(name.to_string());
        rows.push((key.to_string(), value));
    }
    Some((by?, rows, other))
}

/// `lhs op (value)`, the value on its line or its lines where they stand.
fn related(lhs: &str, op: &str, value: &Piece) -> String {
    if value.lines {
        format!("{lhs} {op} (\n{}\n        )", value.text)
    } else {
        format!("{lhs} {op} ({})", value.text)
    }
}

/// `count` names a lemma binds, `r1` to `r<count>` with `_` after the `r`
/// until none of them is among `taken`, the names the modules give.
fn fresh(count: usize, taken: &BTreeSet<String>) -> Vec<String> {
    let mut prefix = "r".to_string();
    while (1..=count).any(|at| taken.contains(&format!("{prefix}{at}"))) {
        prefix.push('_');
    }
    (1..=count).map(|at| format!("{prefix}{at}")).collect()
}

/// The lemma `name` that states `formula`, for every value of the names
/// `bound` binds where there are any, proved by the definitions `defs`.
fn lemma(name: &str, bound: &str, formula: &str, defs: &[&str]) -> String {
    let quantified = if bound.is_empty() {
        String::new()
    } else {
        format!("    \\A {bound} :\n")
    };
    format!(
        "LEMMA {name} ==\n{quantified}        {formula}\n  BY DEF {}\n",
        defs.join(", ")
    )
}

/// The lemma `name` that `body` is the definition of its operator, for
/// every value of its parameters, proved by that definition alone; by `<=>`
/// where it is a truth value. The definition's lines keep their columns, so
/// a list of bullets in it is read as it is in the module.
fn defining(name: &str, body: &Body, boolean: bool) -> String {
    let params = body.params.join(", ");
    let applied = if body.params.is_empty() {
        body.name.clone()
    } else {
        format!("{}({params})", body.name)
    };
    let equals = if boolean { "<=>" } else { "=" };
    lemma(
        name,
        &params,
        &related(&applied, equals, &Piece::whole(body)),
        &[body.name.as_str()],
    )
}

/// The skeleton of `theorem`, a theorem of the model `model` whose
/// variables, in the order the model declares them, are `variables`, and
/// whose definitions a proof opens and leaves closed as `definitions` holds.
pub fn print(
    model: &str,
    theorem: &Theorem,
    variables: &[String],
    definitions: &Definitions,
) -> Skeleton {
    Printer::new(model, theorem, variables, definitions, None).skeleton()
}

/// The skeleton of the run that takes `theorem.without` out of its
/// invariant: the invariant is `theorem.reduced_invariant()`, which the base
/// module defines, and the part has no cell.
pub fn print_without(
    model: &str,
    theorem: &Theorem,
    variables: &[String],
    definitions: &Definitions,
) -> Skeleton {
    Printer::new(
        model,
        theorem,
        variables,
        definitions,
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
    /// What a proof opens, and the lemmas of what it leaves closed.
    definitions: &'a Definitions,
    /// The lemmas the proofs printed so far cite, which the base states.
    cited: RefCell<BTreeSet<String>>,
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
        definitions: &'a Definitions,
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
            definitions,
            cited: RefCell::new(BTreeSet::new()),
            invariant,
            parts,
            without,
            configured: theorem
                .rests_on_houdini()
                .then(|| theorem.configured_fact()),
        }
    }

    /// The modules, the base printed last of all, as it states the lemmas
    /// the others cite.
    fn skeleton(&self) -> Skeleton {
        let theorem = self.theorem;
        let mut proofs = Vec::new();
        for action in &theorem.actions {
            proofs.push((theorem.step_module(&action.name), self.step(action)));
        }
        if theorem.refines.is_some() {
            for action in &theorem.actions {
                proofs.push((
                    theorem.refinement_module(&action.name),
                    self.refinement_step(action),
                ));
            }
        }
        proofs.push((theorem.module.clone(), self.top()));
        let mut modules = Vec::new();
        if theorem.rests_on_houdini() {
            modules.push((theorem.constants_module(), self.constants()));
        }
        modules.push((theorem.base_module(), self.base()));
        modules.extend(proofs);
        Skeleton { modules }
    }

    /// What a proof that opens `defs` opens besides and the lemmas it cites,
    /// each lemma kept for the base to state: nothing, where the theorem opens
    /// what its proofs name ([`Opens::Named`]), else what `defs` reach
    /// ([`Definitions::opened`]).
    fn opening(&self, defs: &[&str]) -> (Vec<&'a str>, Vec<&'a str>) {
        if self.theorem.opens == Opens::Named {
            return (Vec::new(), Vec::new());
        }
        let (lemmas, opened) = self.definitions.opened(defs);
        self.cited
            .borrow_mut()
            .extend(lemmas.iter().map(|lemma| lemma.to_string()));
        (lemmas, opened)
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
                    let (lemmas, opened) = self.opening(&defs);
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
                        let (lemmas, opened) = self.opening(&defs);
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
        let cited = self.cited.borrow();
        let lemmas = self.definitions.texts(&cited);
        if !lemmas.is_empty() {
            out.push_str(&format!(
                "\n\\* Each definition a proof leaves closed, by the lemmas that state it\n\
                 \\* (docs/adr/0179): a stage of an operator, a set of records and a\n\
                 \\* definition written out in more than {WRITTEN_OUT} words, by its definition;\n\
                 \\* a table written out in the module, by its shape and by each row a proof\n\
                 \\* reads by its key. A proof cites them in place of opening the definition.\n"
            ));
            for lemma in lemmas {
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
        let (lemmas, opened) = self.opening(&defs);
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
        let (lemmas, opened) = self.opening(&all);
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
        let skeleton = print("Mutex", &mutex(), &variables(), &Definitions::default());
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
        let skeleton = print("Mutex", &mutex(), &variables(), &Definitions::default());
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
        let skeleton = print_without("Mutex", &mutex(), &variables(), &Definitions::default());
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
        let skeleton = print("Mutex", &theorem, &variables(), &Definitions::default());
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
        let skeleton = print("Mutex", &theorem, &variables(), &Definitions::default());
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
        let skeleton = print(
            "Links",
            &links(),
            &links_variables(),
            &Definitions::default(),
        );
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
        let skeleton = print(
            "Links",
            &links(),
            &links_variables(),
            &Definitions::default(),
        );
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
        let skeleton = print_without(
            "Links",
            &links(),
            &links_variables(),
            &Definitions::default(),
        );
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
        let skeleton = print(
            "Links",
            &theorem,
            &links_variables(),
            &Definitions::default(),
        );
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
        let skeleton = print("Mutex", &mutex(), &variables(), &Definitions::default());
        for (name, text) in &skeleton.modules {
            assert!(!text.contains("SMTT"), "{name}: {text}");
        }
        let skeleton = print(
            "Links",
            &links(),
            &links_variables(),
            &Definitions::default(),
        );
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
            &Definitions::default(),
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
            &Definitions::default(),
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
    /// definition alone, and a proof of an entry that opens what it reaches
    /// opens every definition of the model and of what it extends that the
    /// definitions it opens reach, each stage by its lemma and never by its
    /// definition. Turns red if a stage's lemma is lost or states another
    /// definition, a cell leaves closed a definition its action or `Init`
    /// reaches (where tlapm finds the goal false), opens a stage by its
    /// definition, cites a lemma of a stage it does not reach or opens a
    /// definition it does not reach, a definition another one does not read is
    /// taken for a stage, or the entry's `"opens": "reached"` is not read.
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
            "obligations": 0,
            "opens": "reached"
        }))
        .expect("a theorem");
        let definitions = Definitions::read(&[FLAT, LIB]);
        let skeleton = print("Flat", &theorem, &["x".to_string()], &definitions);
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
        let without = print_without("Flat", &theorem, &["x".to_string()], &definitions);
        assert!(without
            .text("FlatProofBase")
            .is_some_and(|text| text.contains("LEMMA Microstep_x1Def ==")));
    }

    const TABLE: &str = "---- MODULE Table ----\n\
        EXTENDS Naturals, Sequences\n\
        VARIABLES x\n\
        Keys == {\"a\", \"b\"}\n\
        Row(k, v) == [key |-> k, val |-> v]\n\
        Rows == <<\n    Row(1, 10),\n    Row(2, 20)\n>>\n\
        Start == [at |-> 0, seen |-> {}]\n\
        Cell == [at : Nat, seen : SUBSET Keys]\n\
        Pick(k) ==\n    CASE k = \"a\" -> 1\n      [] k = \"b\" -> 2\n      [] OTHER -> 0\n\
        Init == x = Start.at\n\
        Step == x' = Pick(\"a\") + Rows[2].val /\\ x \\in 0..Len(Rows)\n\
        Hold == x' = x /\\ Start \\in Cell\n\
        ====\n";

    /// The theorem of a model with the actions `actions` and the one part
    /// `Positive`, whose proofs open what they reach.
    fn theorem_of(module: &str, actions: &[&str]) -> Theorem {
        let actions: Vec<serde_json::Value> =
            actions.iter().map(|name| json!({ "name": name })).collect();
        serde_json::from_value(json!({
            "module": module,
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "Inv", "parts": ["Positive"]},
            "type_invariant": "TypeOK",
            "actions": actions,
            "assumptions": {"module": "TableAssumptions", "facts": ["Assumptions"]},
            "implies": [],
            "without": "Positive",
            "obligations": 0,
            "opens": "reached"
        }))
        .expect("a theorem")
    }

    /// docs/adr/0179, "Amended 2026-12-07": a table written out in the module
    /// is never opened by a proof; the base states its shape and each of its
    /// rows as lemmas proved by its definition (a set of records, a type, by its
    /// definition), and a cell cites the shape of each table it reaches and each
    /// row whose key what it reads holds. Turns red if a cell opens a table (the
    /// whole table again in each obligation), cites a row it does not read or
    /// misses one it does, a lemma of a table states another row, shape or key,
    /// or a shape names its table on the right of its equation, where a back end
    /// that rewrites by its hypotheses rewrites the table without end.
    #[test]
    fn a_table_is_never_opened_and_a_proof_reads_the_rows_it_reads() {
        let theorem = theorem_of("TableProof", &["Step", "Hold"]);
        let definitions = Definitions::read(&[TABLE]);
        let skeleton = print("Table", &theorem, &["x".to_string()], &definitions);
        for (module, text) in &skeleton.modules {
            if module == "TableProofBase" {
                continue;
            }
            for line in text.lines() {
                let Some((_, opened)) = line.split_once(" DEF ") else {
                    continue;
                };
                for table in ["Keys", "Rows", "Start", "Cell", "Pick"] {
                    assert!(
                        !opened.split(", ").any(|name| name == table),
                        "{module} opens {table}: {line}"
                    );
                }
            }
        }
        let step = skeleton
            .text("TableProofStepStep")
            .expect("the step of Step");
        assert!(
            step.contains(
                "<1>1. TypeOK'\n  BY RowsShape, RowsRow2, PickRow1, PickOther DEF Step, TypeOK, Row\n"
            ),
            "{step}"
        );
        let hold = skeleton
            .text("TableProofStepHold")
            .expect("the step of Hold");
        assert!(
            hold.contains(
                "<1>1. TypeOK'\n  BY KeysShape, StartShape, StartRow1, StartRow2, CellDef DEF Hold, TypeOK\n"
            ),
            "{hold}"
        );
        let top = skeleton.text("TableProof").expect("the top module");
        assert!(
            top.contains("<1>1. TypeOK\n  BY StartShape, StartRow1 DEF Init, TypeOK\n"),
            "{top}"
        );
        let base = skeleton.text("TableProofBase").expect("the base");
        for lemma in [
            "LEMMA KeysShape ==\n        Keys \\subseteq {\"a\", \"b\"}\n  BY DEF Keys\n",
            "LEMMA RowsShape ==\n        \\E r1, r2 : Rows = <<r1, r2>>\n  BY DEF Rows\n",
            "LEMMA RowsRow2 ==\n        Rows[2] = (Row(2, 20))\n  BY DEF Rows\n",
            "LEMMA StartShape ==\n        \\E r1, r2 : Start = [at |-> r1, seen |-> r2]\n  BY DEF Start\n",
            "LEMMA StartRow1 ==\n        Start.at = (0)\n  BY DEF Start\n",
            "LEMMA StartRow2 ==\n        Start.seen = ({})\n  BY DEF Start\n",
            "LEMMA CellDef ==\n        Cell = (\n        [at : Nat, seen : SUBSET Keys]\n        )\n  BY DEF Cell\n",
            "LEMMA PickRow1 ==\n    \\A k :\n        k = \"a\" => Pick(k) = (1)\n  BY DEF Pick\n",
            "LEMMA PickOther ==\n    \\A k :\n        k \\notin {\"a\", \"b\"} => Pick(k) = (0)\n  BY DEF Pick\n",
        ] {
            assert!(base.contains(lemma), "{lemma} in\n{base}");
        }
        for uncited in ["KeysRow1", "RowsRow1", "PickRow2"] {
            assert!(!base.contains(uncited), "{uncited} in\n{base}");
        }
        for (table, shape) in [("Rows", "RowsShape"), ("Start", "StartShape")] {
            let stated = base
                .split(&format!("LEMMA {shape} ==\n"))
                .nth(1)
                .and_then(|rest| rest.lines().next())
                .expect("the shape");
            let (_, right) = stated.split_once(" = ").expect("an equation");
            assert!(!right.contains(table), "{stated}");
        }
    }

    const GROWN: &str = "---- MODULE Grown ----\n\
        EXTENDS Naturals\n\
        VARIABLES x\n\
        Leaf == 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 10\n\
        Twice(a) == a + a\n\
        Grown == Twice(Twice(Twice(Twice(Twice(Twice(Leaf))))))\n\
        Big == x' = Grown\n\
        ====\n";

    /// docs/adr/0179, "Amended 2026-12-07": a definition written out (each
    /// argument where its parameter stands) in more than `WRITTEN_OUT` words
    /// has the definition it reads that shortens it most closed, and cited by
    /// the lemma of its definition. `Grown` is 1279 words with `Twice` opened, 127
    /// with `Leaf` closed and 31 with `Twice` closed. Turns red if what a proof
    /// opens is weighed without its arguments, if the definition closed is not
    /// the one that shortens it most, or if a closed definition is opened.
    #[test]
    fn a_definition_written_out_past_the_bound_is_cited_by_its_lemma() {
        let theorem = theorem_of("GrownProof", &["Big"]);
        let definitions = Definitions::read(&[GROWN]);
        let skeleton = print("Grown", &theorem, &["x".to_string()], &definitions);
        let big = skeleton.text("GrownProofStepBig").expect("the step of Big");
        assert!(
            big.contains("<1>1. TypeOK'\n  BY TwiceDef DEF Big, TypeOK, Leaf, Grown\n"),
            "{big}"
        );
        let base = skeleton.text("GrownProofBase").expect("the base");
        assert!(
            base.contains(
                "LEMMA TwiceDef ==\n    \\A a :\n        Twice(a) = (\n            a + a\n        )\n  BY DEF Twice\n"
            ),
            "{base}"
        );
        assert!(
            !base.contains("GrownDef") && !base.contains("LeafDef"),
            "{base}"
        );
    }

    const SEAT: &str = "---- MODULE Seat ----\n\
        EXTENDS Naturals\n\
        CONSTANTS N\n\
        VARIABLES holder, side\n\
        Aggs == 1..N\n\
        Nobody == 0\n\
        Sides == {\"none\", \"held\"}\n\
        Init == holder = Nobody /\\ side = [a \\in Aggs |-> \"none\"]\n\
        Take(a) == holder = Nobody /\\ holder' = a /\\ side' = [side EXCEPT ![a] = \"held\"]\n\
        Next == \\E a \\in Aggs : Take(a)\n\
        TypeOK == holder \\in 0..N /\\ side \\in [Aggs -> Sides]\n\
        HeldIsHolder == \\A a \\in Aggs : side[a] = \"held\" => holder = a\n\
        OneHolder == \\A a, b \\in Aggs : side[a] = \"held\" /\\ side[b] = \"held\" => a = b\n\
        ====\n";

    const SEAT_OPENING: &str = "(* Generated by sce-codegen formal theorems from the theorem SeatProof of the\n   model Seat (docs/adr/0179, D2). Generated again, never edited:\n   a cell that needs more is given a lemma and a hint in the manifest. *)\n";

    /// A theorem of `Seat` whose entry names, as a person writes them, the
    /// definitions of its initial predicate, its stuttering step, its action
    /// and its property; `opens` is the entry's `opens`, where it has one.
    fn seat(opens: Option<&str>) -> Theorem {
        let mut declared = json!({
            "module": "SeatProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "SeatInductive", "parts": ["HeldIsHolder"]},
            "type_invariant": "TypeOK",
            "actions": [{"name": "Take", "params": [{"name": "a", "set": "Aggs"}]}],
            "assumptions": {"module": "SeatAssumptions", "facts": ["Assumptions"]},
            "implies": ["OneHolder"],
            "hints": {
                "init": {"defs": ["Aggs", "Nobody", "Sides"]},
                "stuttering": {"defs": ["Aggs", "Nobody", "Sides"]},
                "actions": {"Take": {"defs": ["Aggs", "Nobody", "Sides", "HeldIsHolder"]}},
                "implies": {"OneHolder": {"defs": ["Aggs"]}}
            },
            "without": "HeldIsHolder",
            "obligations": 0
        });
        if let Some(opens) = opens {
            declared["opens"] = json!(opens);
        }
        serde_json::from_value(declared).expect("a theorem")
    }

    /// docs/adr/0179, "Amended 2026-12-14": a proof opens what its step names
    /// (the action or `Init`, the part, the type invariant and the entry's
    /// hints) and nothing more, though the model's definitions are read, a
    /// table among them; the hints of `Init` and of the stuttering step are
    /// used by their proofs and reach no other. Turns red if a cell, `Init`'s,
    /// the stuttering step's or a property's proof opens a definition the
    /// entry does not name or cites a lemma of one, or the base states a lemma
    /// no proof of the entry asks for: each moves the obligation's context
    /// past what the entry declares, and with it past z3's budget.
    #[test]
    fn a_proof_opens_what_its_entry_names_and_nothing_it_reaches() {
        let definitions = Definitions::read(&[SEAT]);
        let variables = ["holder".to_string(), "side".to_string()];
        let skeleton = print("Seat", &seat(None), &variables, &definitions);
        let step = format!(
            "---- MODULE SeatProofStepTake ----\n{SEAT_OPENING}EXTENDS SeatProofBase\n\n\
             THEOREM StepTake == ASSUME SeatInductive, NEW a \\in Aggs, Take(a) PROVE SeatInductive'\n\
             <1> USE Assumptions DEF TypeOK, SeatInductive, Aggs, Nobody, Sides, HeldIsHolder\n\
             <1>1. TypeOK'\n  BY DEF Take, TypeOK\n\
             <1>2. HeldIsHolder'\n  BY DEF Take, HeldIsHolder, TypeOK\n\
             <1>3. QED\n  BY <1>1, <1>2 DEF SeatInductive\n\
             ====\n"
        );
        assert_eq!(skeleton.text("SeatProofStepTake"), Some(step.as_str()));
        let top = format!(
            "---- MODULE SeatProof ----\n{SEAT_OPENING}EXTENDS SeatProofStepTake\n\n\
             THEOREM InitInv == Init => SeatInductive\n\
             <1> SUFFICES ASSUME Init PROVE SeatInductive\n  OBVIOUS\n\
             <1> USE Assumptions DEF TypeOK, Aggs, Nobody, Sides\n\
             <1>1. TypeOK\n  BY DEF Init, TypeOK\n\
             <1>2. HeldIsHolder\n  BY DEF Init, HeldIsHolder, TypeOK\n\
             <1>3. QED\n  BY <1>1, <1>2 DEF SeatInductive\n\n\
             THEOREM StepInv == SeatInductive /\\ [Next]_vars => SeatInductive'\n\
             <1> SUFFICES ASSUME SeatInductive, [Next]_vars PROVE SeatInductive'\n  OBVIOUS\n\
             <1>1. ASSUME NEW a \\in Aggs, Take(a) PROVE SeatInductive'\n  BY <1>1, StepTake\n\
             <1>2. CASE UNCHANGED <<holder, side>>\n  \
             BY <1>2, Assumptions DEF SeatInductive, TypeOK, HeldIsHolder, Aggs, Nobody, Sides\n\
             <1>3. QED\n  BY <1>1, <1>2 DEF Next, vars\n\n\
             THEOREM InvImpliesOneHolder == SeatInductive => OneHolder\n  \
             BY Assumptions DEF SeatInductive, TypeOK, HeldIsHolder, OneHolder, Aggs\n\n\
             THEOREM SpecInv == Spec => []SeatInductive\n  BY InitInv, StepInv, PTL DEF Spec\n\n\
             THEOREM SpecOneHolder == Spec => []OneHolder\n  BY SpecInv, InvImpliesOneHolder, PTL\n\
             ====\n"
        );
        assert_eq!(skeleton.text("SeatProof"), Some(top.as_str()));
        let base = format!(
            "---- MODULE SeatProofBase ----\n{SEAT_OPENING}EXTENDS Seat, SeatAssumptions, TLAPS\n====\n"
        );
        assert_eq!(skeleton.text("SeatProofBase"), Some(base.as_str()));
    }
    /// docs/adr/0179, "Amended 2026-12-14": the entry of
    /// `a_proof_opens_what_its_entry_names_and_nothing_it_reaches` that
    /// declares `"opens": "reached"` has a cell open besides what its named
    /// definitions reach and cite the table it reaches by its lemmas, which
    /// the base states; its proofs of `Init` and of the stuttering step keep
    /// the hints they are given. Turns red if the declaration is not read, so
    /// a flat module's cells, which no hint names, lose what they reach.
    #[test]
    fn an_entry_that_opens_what_it_reaches_cites_the_tables_it_reaches() {
        let definitions = Definitions::read(&[SEAT]);
        let variables = ["holder".to_string(), "side".to_string()];
        let theorem = seat(Some("reached"));
        assert_eq!(theorem.opens, Opens::Reached);
        assert_eq!(seat(None).opens, Opens::Named);
        let skeleton = print("Seat", &theorem, &variables, &definitions);
        let step = skeleton
            .text("SeatProofStepTake")
            .expect("the step of Take");
        let typed = step
            .split("<1>1. TypeOK'\n  ")
            .nth(1)
            .and_then(|rest| rest.lines().next())
            .expect("the cell of the type invariant");
        assert!(typed.starts_with("BY SidesShape"), "{step}");
        assert!(typed.contains(" DEF Take, TypeOK, Aggs"), "{step}");
        let base = skeleton.text("SeatProofBase").expect("the base");
        assert!(base.contains("LEMMA SidesShape =="), "{base}");
        let top = skeleton.text("SeatProof").expect("the top module");
        assert!(
            top.contains("<1> USE Assumptions DEF TypeOK, Aggs, Nobody, Sides\n"),
            "{top}"
        );
    }

    /// A model of the shape of a token's limit: managers that hold a spend,
    /// counted by a set the model defines by a filter, and an invariant of
    /// two parts whose implications a lemma of the count proves.
    const TOKEN_LIMIT: &str = "---- MODULE TokenLimit ----\n\
        EXTENDS Naturals, FiniteSets\n\
        CONSTANTS NMgr, MaxLimit\n\
        VARIABLES mode, limit, spent, made\n\
        Mgrs == 1..NMgr\n\
        Modes == {\"idle\", \"spending\", \"acting\", \"giving_back\"}\n\
        Held(s) == s \\in {\"acting\", \"giving_back\"}\n\
        HeldBy(f) == {m \\in Mgrs : Held(f[m])}\n\
        Holding == HeldBy(mode)\n\
        Mode(m, to) == mode' = [mode EXCEPT ![m] = to]\n\
        Start(m) == mode[m] = \"idle\" /\\ Mode(m, \"spending\") /\\ UNCHANGED <<limit, spent, made>>\n\
        TypeOK == mode \\in [Mgrs -> Modes] /\\ limit \\in 0..MaxLimit /\\ made \\in 0..MaxLimit\n\
        Exact == spent = made + Cardinality(Holding)\n\
        Bounded == spent <= limit\n\
        LimitInductive == TypeOK /\\ Exact /\\ Bounded\n\
        MadeWithinLimit == made <= limit\n\
        NoneLost == Holding = {} => spent = made\n\
        ====\n";

    /// The definitions each implication of [`TOKEN_LIMIT`]'s theorem names.
    const HELD: [&str; 6] = ["Mgrs", "Modes", "Mode", "Held", "HeldBy", "Holding"];

    /// The theorem of [`TOKEN_LIMIT`] as its entry declares it: two lemma
    /// modules, and a hint of a fact and the definitions [`HELD`] for each
    /// property it implies; `opens` is the entry's `opens`, where it has one.
    fn token_limit(opens: Option<&str>) -> Theorem {
        let mut declared = json!({
            "module": "TokenLimitProof",
            "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "vars"},
            "invariant": {"name": "LimitInductive", "parts": ["Exact", "Bounded"]},
            "type_invariant": "TypeOK",
            "actions": [{"name": "Start", "params": [{"name": "m", "set": "Mgrs"}]}],
            "assumptions": {"module": "TokenLimitAssumptions", "facts": ["Assumptions"]},
            "lemmas": ["TokenLimitLemmas", "Counting"],
            "implies": ["MadeWithinLimit", "NoneLost"],
            "hints": {
                "implies": {
                    "MadeWithinLimit": {"facts": ["HeldCount"], "defs": HELD},
                    "NoneLost": {"facts": ["EmptyCount"], "defs": HELD}
                }
            },
            "without": "Exact",
            "obligations": 0
        });
        if let Some(opens) = opens {
            declared["opens"] = json!(opens);
        }
        serde_json::from_value(declared).expect("a theorem")
    }

    /// The theorem `InvImplies<property>` of the top module `top`, from its
    /// name to the end of its proof.
    fn implication<'t>(top: &'t str, property: &str) -> &'t str {
        let head = format!("THEOREM InvImplies{property} ==");
        let from = top.find(&head).expect("the implication");
        let rest = &top[from..];
        &rest[..rest.find("\n\n").unwrap_or(rest.len())]
    }

    /// docs/adr/0179, "Amended 2026-12-14": the proof of an implication
    /// carries the assumptions and its hint's facts, then the invariant, its
    /// type invariant and parts, the property and its hint's definitions, and
    /// nothing else; the base extends the model, the assumptions, the lemma
    /// modules the entry names and `TLAPS`, and no other. An entry whose hint
    /// names every definition its definitions reach gets the same implication
    /// under `"opens": "reached"`, so for it no rule of opening moves the
    /// obligation: what moves its outcome is the bound of z3's work. Turns red
    /// if an implication opens or cites what its entry does not name, loses a
    /// fact or a definition its hint names, or the base extends a module the
    /// entry does not declare.
    #[test]
    fn an_implication_carries_its_hint_and_the_invariant_and_nothing_more() {
        let definitions = Definitions::read(&[TOKEN_LIMIT]);
        let variables: Vec<String> = ["mode", "limit", "spent", "made"]
            .iter()
            .map(|name| name.to_string())
            .collect();
        let named = print("TokenLimit", &token_limit(None), &variables, &definitions);
        let top = named.text("TokenLimitProof").expect("the top module");
        assert_eq!(
            implication(top, "MadeWithinLimit"),
            "THEOREM InvImpliesMadeWithinLimit == LimitInductive => MadeWithinLimit\n  \
             BY Assumptions, HeldCount DEF LimitInductive, TypeOK, Exact, Bounded, \
             MadeWithinLimit, Mgrs, Modes, Mode, Held, HeldBy, Holding",
            "{top}"
        );
        assert_eq!(
            implication(top, "NoneLost"),
            "THEOREM InvImpliesNoneLost == LimitInductive => NoneLost\n  \
             BY Assumptions, EmptyCount DEF LimitInductive, TypeOK, Exact, Bounded, NoneLost, \
             Mgrs, Modes, Mode, Held, HeldBy, Holding",
            "{top}"
        );
        assert!(
            top.contains("\nEXTENDS TokenLimitProofStepStart\n"),
            "{top}"
        );
        let base = "---- MODULE TokenLimitProofBase ----\n\
             (* Generated by sce-codegen formal theorems from the theorem TokenLimitProof of the\n   \
             model TokenLimit (docs/adr/0179, D2). Generated again, never edited:\n   \
             a cell that needs more is given a lemma and a hint in the manifest. *)\n\
             EXTENDS TokenLimit, TokenLimitAssumptions, TokenLimitLemmas, Counting, TLAPS\n\
             ====\n";
        assert_eq!(named.text("TokenLimitProofBase"), Some(base));
        let reached = print(
            "TokenLimit",
            &token_limit(Some("reached")),
            &variables,
            &definitions,
        );
        let reached_top = reached.text("TokenLimitProof").expect("the top module");
        for property in ["MadeWithinLimit", "NoneLost"] {
            assert_eq!(
                implication(reached_top, property),
                implication(top, property),
                "{reached_top}"
            );
        }
    }
}
