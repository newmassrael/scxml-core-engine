// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bound each parameter that states none is handed by its callers
//! (docs/adr/0169, D9 and the amendment of 2026-12-17): `sce-codegen
//! param-bounds`.
//!
//! A parameter of a text, a byte string, a list, a map or a set states the most
//! its argument holds (D2.4), and the reader refuses one that states none
//! (`algorithm/param-unbounded`), at the first it meets. A census reads a set of
//! documents with that refusal deferred ([`deferred`]): each such parameter is
//! read as the view of any bound it was before the rule, and listed. What a
//! call hands it is read where the cost of the call is read
//! ([`crate::forge::cost_term`]): the length of each argument as a term of the
//! caller's bounds, at every call of an algorithm's body and of a statechart's
//! content. So the bound a call is held to once the parameter states one, the
//! length of its argument at most the parameter's, is read by the same rules
//! the cost of the call is.
//!
//! **The bound proposed** for a parameter is the least upper bound of the
//! lengths its calls hand it, the least bound every call fits. An argument that
//! is itself a parameter of its caller stating no bound hands what that
//! parameter is proposed, so the proposals are the least fixed point of the
//! calls, computed by Kleene iteration from no bound (Kildall 1973; Cousot and
//! Cousot 1977). The documents a set imports form no cycle, so the iteration
//! ends within one round more than there are parameters. A parameter no call
//! of the set reaches is listed with no proposal: a host calls it, and a person
//! chooses what the host hands it (D9). A call that hands a value of no bound
//! leaves its parameter with none, naming the length.
//!
//! The census proposes and writes nothing: a parameter is bounded by its
//! author, and the reader then holds every call to what was written.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::forge::cost_term::{self, Shape};
use crate::forge::error::{ForgeError, Located};
use crate::forge::import_source::{imported, ImportFailure, Imported};
use crate::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use crate::forge::term::{Atom, Term};
use crate::forge::value_type::{Bound, WrittenType};
use crate::parser::escape_xml_attribute;

thread_local! {
    /// Whether the thread reads a parameter that states no bound as a view of
    /// any bound ([`deferred`]).
    static DEFERRING: Cell<bool> = const { Cell::new(false) };
    /// The calls handed to the census while it observes a body or a machine
    /// ([`observed`]), `None` while it observes none.
    static HANDED: RefCell<Option<Vec<Handed>>> = const { RefCell::new(None) };
    /// How many reads of an imported document's cost the thread is inside
    /// ([`apart`]).
    static APART: Cell<usize> = const { Cell::new(0) };
}

/// The deferral of `algorithm/param-unbounded` on a thread, until the guard
/// is dropped.
struct Deferring {
    before: bool,
}

impl Drop for Deferring {
    fn drop(&mut self) {
        DEFERRING.with(|deferring| deferring.set(self.before));
    }
}

/// Read what the thread parses with `algorithm/param-unbounded` deferred,
/// until the guard is dropped.
fn deferring() -> Deferring {
    Deferring {
        before: DEFERRING.with(|deferring| deferring.replace(true)),
    }
}

/// Whether the reader of a parameter that states no bound reads it as a view
/// of any bound rather than refusing it: only inside a census. Read as an
/// input of the generation (docs/adr/0189, D1), recorded in the recordings open
/// on the thread ([`crate::query::Read::ParamBoundsDeferred`]), so a parse made
/// under a census is never given again to a read that refuses.
pub(crate) fn deferred() -> bool {
    let deferred = deferred_now();
    crate::query::record_with(|| crate::query::Read::ParamBoundsDeferred { deferred });
    deferred
}

/// [`deferred`], read without recording anything: how a kept fact's read of
/// it is verified.
pub(crate) fn deferred_now() -> bool {
    DEFERRING.with(Cell::get)
}

/// The read of an imported document's cost, until the guard is dropped: the
/// calls its body makes are its own document's, and are not handed to a
/// census of its importer's.
pub(crate) struct Apart;

impl Drop for Apart {
    fn drop(&mut self) {
        APART.with(|depth| depth.set(depth.get().saturating_sub(1)));
    }
}

/// Read an imported document's cost apart from any census open
/// ([`Apart`]).
pub(crate) fn apart() -> Apart {
    APART.with(|depth| depth.set(depth.get() + 1));
    Apart
}

/// One argument a call hands a parameter of the algorithm imported under
/// `alias`, as the census observes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Handed {
    alias: String,
    param: String,
    argument: String,
    length: Option<Term>,
}

/// Hand the census open on the thread each argument of a call of the
/// algorithm imported under `alias`, whose parameters are `params`: each
/// written as `written` writes it, of the value `arguments` says. Nothing where
/// no census observes, or where the call is made by the body of an imported
/// document ([`apart`]).
pub(crate) fn hand(alias: &str, params: &[String], written: &[String], arguments: &[Shape]) {
    if APART.with(Cell::get) > 0 {
        return;
    }
    HANDED.with(|handed| {
        let mut handed = handed.borrow_mut();
        let Some(handed) = handed.as_mut() else {
            return;
        };
        for ((param, argument), shape) in params.iter().zip(written).zip(arguments) {
            let call = Handed {
                alias: alias.to_string(),
                param: param.clone(),
                argument: argument.clone(),
                length: cost_term::length(shape).cloned(),
            };
            if !handed.contains(&call) {
                handed.push(call);
            }
        }
    });
}

/// What `body` returns, beside each argument it hands a call ([`hand`]).
fn observed<T>(body: impl FnOnce() -> T) -> (T, Vec<Handed>) {
    let before = HANDED.with(|handed| handed.replace(Some(Vec::new())));
    let value = body();
    let handed = HANDED
        .with(|handed| handed.replace(before))
        .unwrap_or_default();
    (value, handed)
}

/// What a census of a set of documents found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Census {
    /// Each parameter that states no bound, of every algorithm the set holds
    /// or imports, by its document and its place in the signature.
    pub parameters: Vec<Unstated>,
    /// Each document the set names or reaches that could not be read, with
    /// why: a call it makes is not among the calls of a parameter.
    pub unread: Vec<Unread>,
}

/// A parameter that states no bound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unstated {
    /// The document of its algorithm.
    pub document: PathBuf,
    /// Its algorithm's name.
    pub algorithm: String,
    /// Its name.
    pub param: String,
    /// Its type as written, which states no outermost bound.
    pub written: String,
    /// Each call of the set that hands it a value.
    pub calls: Vec<Call>,
    /// The bound the calls make the least it may state.
    pub proposal: Proposal,
}

/// A call that hands a parameter a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Call {
    /// The document that makes the call.
    pub caller: PathBuf,
    /// The argument as the call writes it.
    pub argument: String,
    /// Its length, a term of the caller's bounds; empty where no length of it
    /// is read.
    pub length: String,
    /// What the length is at most.
    pub reading: Reading,
}

/// What the length a call hands is at most.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Reading {
    /// At most `value`, the number the limit `limit` names where one does.
    AtMost { value: u32, limit: Option<String> },
    /// The length of the parameters `on` of the caller, which state no bound
    /// and which no call bounds.
    Waits { on: String },
    /// No bound, for the reason `because` gives.
    Unbounded { because: String },
}

/// The bound a parameter may state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Proposal {
    /// `written`, its type with the least bound every call fits, `value`,
    /// spelled by the limit `limit` where every call that hands that most
    /// names it.
    Bound {
        written: String,
        value: u32,
        limit: Option<String>,
    },
    /// None: a call hands a value of no bound, as `because` says.
    Unbounded { because: String },
    /// None yet: each call hands a parameter of its caller that states no
    /// bound, which no call bounds.
    Waits,
    /// None: no call of the set hands it a value. A host calls it, or a
    /// document the census did not read.
    NoCaller,
}

/// A document that could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unread {
    /// The document, as it was named or as an import names it.
    pub document: PathBuf,
    /// Why it could not be read.
    pub why: String,
}

/// The census of the documents `paths` name, and of every algorithm they
/// import: a directory names each `.scxml` document under it, at any depth.
/// `include_dirs` resolve the fragments a document includes by name, as for
/// `generate`. Each parameter that states no bound is listed with the calls of
/// the set that hand it a value and the least bound they all fit.
pub fn census(paths: &[PathBuf], include_dirs: &[PathBuf]) -> Census {
    let _deferring = deferring();
    let mut reader = Reader::new(include_dirs);
    for path in paths {
        let mut documents = Vec::new();
        match documents_in(path, &mut documents) {
            Ok(()) => {
                for document in &documents {
                    reader.named(document);
                }
            }
            Err(error) => reader.unread(path, error.to_string()),
        }
    }
    reader.solved()
}

/// Each document `path` names into `out`: the file itself, or each `.scxml`
/// file under the directory, at any depth, in the order of their paths.
fn documents_in(path: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !path.is_dir() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries = std::fs::read_dir(path)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<Vec<PathBuf>>>()?;
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            documents_in(&entry, out)?;
        } else if entry
            .extension()
            .is_some_and(|extension| extension == "scxml")
        {
            out.push(entry);
        }
    }
    Ok(())
}

/// A parameter by the one spelling of its document's path and its name.
type Key = (PathBuf, String);

/// A parameter that states no bound, with the calls that hand it a value.
struct Node {
    document: PathBuf,
    index: usize,
    algorithm: String,
    param: String,
    ty: WrittenType,
    hands: Vec<Hand>,
}

/// A call that hands a parameter a value.
#[derive(Clone, PartialEq, Eq)]
struct Hand {
    /// The one spelling of the caller's path.
    caller: PathBuf,
    /// The caller's path as it was named or imported.
    shown: PathBuf,
    argument: String,
    length: Option<Term>,
}

/// What a parameter is proposed so far.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Value {
    /// No call read hands it a length.
    Unknown,
    /// At most `value`, spelled by `limit` where it is one.
    AtMost { value: u32, limit: Option<String> },
    /// No bound, for the reason given.
    Unbounded(String),
}

/// The reading of a set of documents.
struct Reader<'i> {
    include_dirs: &'i [PathBuf],
    /// The one spelling of each document read.
    read: BTreeSet<PathBuf>,
    nodes: BTreeMap<Key, Node>,
    handed: Vec<(Key, Hand)>,
    unread: Vec<Unread>,
}

impl<'i> Reader<'i> {
    fn new(include_dirs: &'i [PathBuf]) -> Self {
        Self {
            include_dirs,
            read: BTreeSet::new(),
            nodes: BTreeMap::new(),
            handed: Vec::new(),
            unread: Vec::new(),
        }
    }

    fn unread(&mut self, document: &Path, why: String) {
        let unread = Unread {
            document: document.to_path_buf(),
            why,
        };
        if !self.unread.contains(&unread) {
            self.unread.push(unread);
        }
    }

    /// Read the document named at `path`: an algorithm's parameters and its
    /// calls, a statechart's calls.
    fn named(&mut self, path: &Path) {
        let key = one_spelling(path);
        if !self.read.insert(key.clone()) {
            return;
        }
        let Some(text_path) = path.to_str() else {
            return self.unread(path, "its path is not UTF-8 text".to_string());
        };
        let content = match crate::confine::read_to_string(path) {
            Ok(content) => content,
            Err(error) => return self.unread(path, error.to_string()),
        };
        let base = path.parent().unwrap_or_else(|| Path::new("."));
        match crate::document_source::classify_document(&content) {
            crate::pipeline::Pipeline::Forge => {
                let expanded = match crate::parser::expand_preprocessors(
                    &content,
                    text_path,
                    Some(base),
                    self.include_dirs,
                ) {
                    Ok((expanded, _, _)) => expanded,
                    Err(refusal) => return self.unread(path, refusal_text(&refusal)),
                };
                let label = crate::document_source::DocumentLabel::for_input_path(text_path);
                match crate::forge::parser::parse_forge_with_imports(&expanded, label) {
                    Ok(Some(parsed)) => self.forge(path, key, base, &parsed),
                    Ok(None) => {}
                    Err(refusal) => self.unread(path, refusal_text(&refusal)),
                }
            }
            crate::pipeline::Pipeline::Scxml => {
                let parsed = crate::parser::SCXMLParser::new()
                    .with_include_dirs(self.include_dirs.to_vec())
                    .parse_file(text_path);
                match parsed {
                    Ok(model) => {
                        let (_, handed) =
                            observed(|| crate::macrostep_cost::MacrostepCost::of(&model, base));
                        self.calls(&key, path, base, &model.forge_imports, handed);
                    }
                    Err(refusal) => self.unread(path, refusal_text(&refusal)),
                }
            }
        }
    }

    /// Read `parsed`, the document at `path` whose one spelling is `key` and
    /// whose imports are resolved against `base`: an algorithm's parameters
    /// that state no bound, and the calls its body makes. A document of any
    /// other kind calls nothing this census reads.
    fn forge(&mut self, path: &Path, key: PathBuf, base: &Path, parsed: &ParsedForge) {
        let ForgeDocument::Algorithm(algorithm) = &parsed.document else {
            return;
        };
        for (index, param) in algorithm.signature.params.iter().enumerate() {
            if param.bound.is_none() && param.sce_type.outermost_bounded().is_some() {
                self.nodes.insert(
                    (key.clone(), param.name.clone()),
                    Node {
                        document: path.to_path_buf(),
                        index,
                        algorithm: algorithm.name.clone(),
                        param: param.name.clone(),
                        ty: param.sce_type.clone(),
                        hands: Vec::new(),
                    },
                );
            }
        }
        let known = cost_term::imports_cost(&parsed.imports, base);
        let (_, handed) = observed(|| cost_term::algorithm_cost(algorithm, &known));
        self.calls(&key, path, base, &parsed.imports, handed);
    }

    /// Keep each argument of `handed`, the calls the document at `path` makes,
    /// as a call of the parameter it is handed to, the callee found by the
    /// import of its alias among `imports`, resolved against `base`; and read
    /// each algorithm a call reaches that is not read yet. An instance of a
    /// generic states every bound its arguments give it, and is no callee of
    /// a parameter that states none.
    fn calls(
        &mut self,
        caller: &Path,
        path: &Path,
        base: &Path,
        imports: &[ForgeImport],
        handed: Vec<Handed>,
    ) {
        for call in handed {
            let Some(import) = imports
                .iter()
                .find(|import| import.kind == ForgeKind::Algorithm && import.alias == call.alias)
            else {
                continue;
            };
            let Imported { source, parsed } = match imported(base, import) {
                Ok(imported) => imported,
                Err(failure) => {
                    self.unread(Path::new(&import.src), failure_text(failure));
                    continue;
                }
            };
            let Some(parsed) = parsed.filter(|_| source.instance.is_none()) else {
                continue;
            };
            let callee = one_spelling(&source.path);
            self.handed.push((
                (callee.clone(), call.param),
                Hand {
                    caller: caller.to_path_buf(),
                    shown: path.to_path_buf(),
                    argument: call.argument,
                    length: call.length,
                },
            ));
            if self.read.insert(callee.clone()) {
                let callee_base = source.path.parent().unwrap_or(base).to_path_buf();
                self.forge(&source.path, callee, &callee_base, &parsed);
            }
        }
    }

    /// Each parameter with the calls of it and what they make it, and each
    /// document not read.
    fn solved(mut self) -> Census {
        for (key, hand) in std::mem::take(&mut self.handed) {
            if let Some(node) = self.nodes.get_mut(&key) {
                if !node.hands.contains(&hand) {
                    node.hands.push(hand);
                }
            }
        }
        let mut values: BTreeMap<Key, Value> = self
            .nodes
            .keys()
            .map(|key| (key.clone(), Value::Unknown))
            .collect();
        // Kleene iteration from no bound: each round reads every call at the
        // values of the round before. Every value only rises, and over calls
        // that form no cycle each settles within one round more than the
        // longest chain of parameters handed to parameters.
        for _ in 0..=self.nodes.len() {
            let next: BTreeMap<Key, Value> = self
                .nodes
                .iter()
                .map(|(key, node)| (key.clone(), joined(node, &values)))
                .collect();
            if next == values {
                break;
            }
            values = next;
        }
        let mut listed: Vec<(&Path, usize, Unstated)> = self
            .nodes
            .iter()
            .map(|(key, node)| {
                let listed = unstated(node, values.get(key), &values);
                (node.document.as_path(), node.index, listed)
            })
            .collect();
        listed.sort_by_key(|listed| (listed.0, listed.1));
        let parameters = listed.into_iter().map(|(_, _, listed)| listed).collect();
        Census {
            parameters,
            unread: self.unread,
        }
    }
}

/// The parameter `node`, whose value is `value`, as the census lists it.
fn unstated(node: &Node, value: Option<&Value>, values: &BTreeMap<Key, Value>) -> Unstated {
    let calls: Vec<Call> = node
        .hands
        .iter()
        .map(|hand| Call {
            caller: hand.shown.clone(),
            argument: hand.argument.clone(),
            length: hand
                .length
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            reading: read(hand, values),
        })
        .collect();
    let proposal = match value {
        Some(Value::AtMost { value, limit }) => {
            let bound = match limit {
                Some(name) => Bound::named(name, *value),
                None => Bound::of(*value),
            };
            Proposal::Bound {
                written: node
                    .ty
                    .clone()
                    .with_outer_bound(bound.clone())
                    .map_or_else(|_| format!("{}{bound}", node.ty), |ty| ty.to_string()),
                value: *value,
                limit: limit.clone(),
            }
        }
        Some(Value::Unbounded(because)) => Proposal::Unbounded {
            because: because.clone(),
        },
        Some(Value::Unknown) | None if calls.is_empty() => Proposal::NoCaller,
        Some(Value::Unknown) | None => Proposal::Waits,
    };
    Unstated {
        document: node.document.clone(),
        algorithm: node.algorithm.clone(),
        param: node.param.clone(),
        written: node.ty.to_string(),
        calls,
        proposal,
    }
}

/// What `node` is made by its calls, each read at `values`: no bound where one
/// hands a value of none, else the most any hands, else nothing known.
fn joined(node: &Node, values: &BTreeMap<Key, Value>) -> Value {
    let readings: Vec<Reading> = node.hands.iter().map(|hand| read(hand, values)).collect();
    for (hand, reading) in node.hands.iter().zip(&readings) {
        if let Reading::Unbounded { because } = reading {
            return Value::Unbounded(format!(
                "{} hands `{}`, and {because}",
                hand.shown.display(),
                hand.argument
            ));
        }
    }
    let most = readings
        .iter()
        .filter_map(|reading| match reading {
            Reading::AtMost { value, .. } => Some(*value),
            _ => None,
        })
        .max();
    let Some(most) = most else {
        return Value::Unknown;
    };
    // The limit that names the most, where every call that hands it names
    // the same one: a build that moves the limit moves the bound with it.
    let names: BTreeSet<Option<&String>> = readings
        .iter()
        .filter_map(|reading| match reading {
            Reading::AtMost { value, limit } if *value == most => Some(limit.as_ref()),
            _ => None,
        })
        .collect();
    let limit = match names.into_iter().collect::<Vec<_>>().as_slice() {
        [Some(name)] => Some((*name).clone()),
        _ => None,
    };
    Value::AtMost { value: most, limit }
}

/// What the length `hand` hands is at most, with each parameter of its caller
/// that states no bound at its value in `values`.
fn read(hand: &Hand, values: &BTreeMap<Key, Value>) -> Reading {
    let Some(term) = &hand.length else {
        return Reading::Unbounded {
            because: "no length of it is read".to_string(),
        };
    };
    let own = |atom: &Atom| -> Option<Key> {
        match atom {
            Atom::Size {
                of,
                bound: None,
                over: None,
                ..
            } => {
                let key = (hand.caller.clone(), of.clone());
                values.contains_key(&key).then_some(key)
            }
            _ => None,
        }
    };
    let env = |atom: &Atom| -> Option<u128> {
        match own(atom) {
            Some(key) => match values.get(&key) {
                Some(Value::AtMost { value, .. }) => Some(u128::from(*value)),
                _ => None,
            },
            None => atom.at_build(),
        }
    };
    if let Some(value) = term.value(&env) {
        return match u32::try_from(value) {
            Ok(value) => Reading::AtMost {
                value,
                limit: limit_of(term, values, &own),
            },
            Err(_) => Reading::Unbounded {
                because: format!(
                    "it may hold {value}, past {}, the largest bound a type holds",
                    u32::MAX
                ),
            },
        };
    }
    let mut waits = Vec::new();
    for atom in term.atoms() {
        match own(atom) {
            Some(key) => match values.get(&key) {
                Some(Value::Unbounded(why)) => {
                    return Reading::Unbounded {
                        because: format!(
                            "it is the length of `{}`, a parameter of its caller that \
                             states no bound and has none: {why}",
                            key.1
                        ),
                    };
                }
                Some(Value::AtMost { .. }) => {}
                Some(Value::Unknown) | None => waits.push(key.1),
            },
            None if atom.at_build().is_none() => {
                return Reading::Unbounded {
                    because: format!("`{atom}` has no bound the build knows"),
                };
            }
            None => {}
        }
    }
    Reading::Waits {
        on: waits.join(", "),
    }
}

/// The limit `term` is, where it is one limit and nothing else: a named limit,
/// a length its declaration bounds by a limit, or a parameter of the caller
/// whose value a limit names (`own` says which atom is one).
fn limit_of(
    term: &Term,
    values: &BTreeMap<Key, Value>,
    own: &dyn Fn(&Atom) -> Option<Key>,
) -> Option<String> {
    let (constant, atoms) = term.linear()?;
    let [(atom, 1)] = atoms.as_slice() else {
        return None;
    };
    if constant != 0 {
        return None;
    }
    let atom: &Atom = atom;
    if let Some(key) = own(atom) {
        return match values.get(&key) {
            Some(Value::AtMost { limit, .. }) => limit.clone(),
            _ => None,
        };
    }
    match atom {
        Atom::Limit { name, .. }
        | Atom::Size {
            limit: Some(name),
            bound: Some(_),
            ..
        } => Some(name.clone()),
        _ => None,
    }
}

/// The one spelling of `path` (`crate::confine::canonicalize`), or `path`
/// itself where it has none.
fn one_spelling(path: &Path) -> PathBuf {
    crate::confine::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A refusal as the census lists it: its row, where it has one, and its words.
fn refusal_text(refusal: &Located<ForgeError>) -> String {
    match refusal.location.line {
        Some(line) => format!("{}:{line}: {}", refusal.location.file, refusal.error),
        None => refusal.error.to_string(),
    }
}

/// Why an imported document could not be read, as the census lists it.
fn failure_text(failure: ImportFailure) -> String {
    match failure {
        ImportFailure::Unread(error) => error.to_string(),
        ImportFailure::Refused(refusal) => refusal_text(&refusal),
    }
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtMost {
                value,
                limit: Some(limit),
            } => write!(f, "at most {limit}={value}"),
            Self::AtMost { value, limit: None } => write!(f, "at most {value}"),
            Self::Waits { on } => write!(
                f,
                "the length of `{on}`, a parameter of its caller that states no bound, which \
                 no call bounds"
            ),
            Self::Unbounded { because } => write!(f, "no bound: {because}"),
        }
    }
}

impl fmt::Display for Census {
    /// One paragraph per parameter: where it is, what it may state and why,
    /// and each call of it; then each document not read.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "parameters that state no bound (docs/adr/0169, D2.4), each with the bound the \
             calls of the documents read hand it (D9): {}",
            self.parameters.len()
        )?;
        for unstated in &self.parameters {
            writeln!(
                f,
                "{}: algorithm '{}', <sce:param name=\"{}\" type=\"{}\">",
                unstated.document.display(),
                unstated.algorithm,
                escape_xml_attribute(&unstated.param),
                escape_xml_attribute(&unstated.written)
            )?;
            match &unstated.proposal {
                Proposal::Bound { written, .. } => writeln!(
                    f,
                    "  type=\"{}\": the least bound every call below fits",
                    escape_xml_attribute(written)
                )?,
                Proposal::Unbounded { because } => writeln!(f, "  no bound: {because}")?,
                Proposal::Waits => writeln!(
                    f,
                    "  no bound yet: each call hands a parameter of its caller that states \
                     none, which no call bounds"
                )?,
                Proposal::NoCaller => writeln!(
                    f,
                    "  no call among the documents read: write the most a host hands it"
                )?,
            }
            for call in &unstated.calls {
                writeln!(
                    f,
                    "    {}: `{}`, {}",
                    call.caller.display(),
                    call.argument,
                    call.reading
                )?;
            }
        }
        for unread in &self.unread {
            writeln!(f, "not read: {}: {}", unread.document.display(), unread.why)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call from `caller.scxml` handing `argument` of `length`.
    fn hand(argument: &str, length: Option<Term>) -> Hand {
        Hand {
            caller: PathBuf::from("caller.scxml"),
            shown: PathBuf::from("caller.scxml"),
            argument: argument.to_string(),
            length,
        }
    }

    /// A parameter `s` of a text with the calls `hands`.
    fn node(hands: Vec<Hand>) -> Node {
        Node {
            document: PathBuf::from("callee.scxml"),
            index: 0,
            algorithm: "callee".to_string(),
            param: "s".to_string(),
            ty: WrittenType::Text { max: None },
            hands,
        }
    }

    /// A call that hands a length of no bound leaves its parameter with none,
    /// whatever the other calls hand, naming the length. Red where the join
    /// takes the most of the calls that have a bound and passes over the one
    /// that has none.
    #[test]
    fn a_call_that_hands_a_length_of_no_bound_leaves_its_parameter_with_none() {
        let joined_text = Term::atom(Atom::unbounded("a text joined"));
        let node = node(vec![
            hand("name", Some(Term::constant(8))),
            hand("name + rest", Some(joined_text)),
        ]);
        match joined(&node, &BTreeMap::new()) {
            Value::Unbounded(why) => assert!(
                why.contains("caller.scxml hands `name + rest`")
                    && why.contains("`|a text joined|` has no bound the build knows"),
                "{why}"
            ),
            other => panic!("no bound, got {other:?}"),
        }
    }

    /// A length past the largest bound a type holds is no bound, and a call
    /// whose argument's length is not read hands none either.
    #[test]
    fn a_length_past_any_bound_or_not_read_is_no_bound() {
        let past = hand("big", Some(Term::constant(u128::from(u32::MAX) + 1)));
        match read(&past, &BTreeMap::new()) {
            Reading::Unbounded { because } => {
                assert!(because.contains("past 4294967295"), "{because}");
            }
            other => panic!("no bound, got {other:?}"),
        }
        match read(&hand("unknown", None), &BTreeMap::new()) {
            Reading::Unbounded { because } => {
                assert_eq!(because, "no length of it is read");
            }
            other => panic!("no bound, got {other:?}"),
        }
    }

    /// A call that hands on a parameter of its caller that has no bound hands
    /// none, naming that parameter; one whose parameter is bounded hands its
    /// value, plus what the call adds.
    #[test]
    fn a_parameter_handed_on_hands_what_it_is_proposed() {
        let own = (PathBuf::from("caller.scxml"), "p".to_string());
        let handed_on = hand(
            "p + 'x'",
            Some(Term::atom(Atom::unbounded("p")).plus(&Term::constant(1))),
        );
        let mut values = BTreeMap::new();
        values.insert(
            own.clone(),
            Value::Unbounded("no call bounds it".to_string()),
        );
        match read(&handed_on, &values) {
            Reading::Unbounded { because } => assert!(
                because.contains("it is the length of `p`")
                    && because.contains("no call bounds it"),
                "{because}"
            ),
            other => panic!("no bound, got {other:?}"),
        }
        values.insert(
            own,
            Value::AtMost {
                value: 16,
                limit: None,
            },
        );
        assert_eq!(
            read(&handed_on, &values),
            Reading::AtMost {
                value: 17,
                limit: None
            }
        );
    }

    /// The most is spelled by its limit only where every call that hands it
    /// names the same limit: two limits of one number name neither, and a
    /// smaller number beside the limit does not unname it.
    #[test]
    fn the_most_is_named_by_its_limit_only_where_every_call_that_hands_it_names_it() {
        let named = |name: &str, value: u64| hand(name, Some(Term::bound(Some(name), value)));
        let two = node(vec![named("title", 24), named("label", 24)]);
        assert_eq!(
            joined(&two, &BTreeMap::new()),
            Value::AtMost {
                value: 24,
                limit: None
            }
        );
        let one = node(vec![
            named("title", 24),
            hand("short", Some(Term::constant(8))),
        ]);
        assert_eq!(
            joined(&one, &BTreeMap::new()),
            Value::AtMost {
                value: 24,
                limit: Some("title".to_string())
            }
        );
    }
}
