// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A document's model over Appendix D (docs/adr/0115, D7): the module
//! `sce-codegen model` writes, which extends the document's flat module
//! (`super::document_flat`), derives what Appendix D reads beside the tables,
//! and instantiates `docs/formal/AppendixD.tla` with the tables, each constant
//! of the semantics given by a definition of the document's own (docs/adr/0156,
//! D17). The flat module extends the words a document's tables are written in
//! (`docs/formal/DocumentTables.tla`) and the values its blocks compute with
//! (`docs/formal/Effects.tla`), writes the tables, and is Appendix D evaluated
//! over them ahead of the checker; the module checks each of its steps against
//! Appendix D's.
//!
//! An event is a variant of Variants.tla: its tag is its name written as an
//! identifier (`event_tag`) and its value the data it carries, `UNIT` where
//! it carries none, as every event of the documents translated here does. The
//! module's table of names (`DocEventName`) gives the tokens of each event's
//! name, which Appendix D's `NameMatch` reads.
//!
//! The tables are the ones the generated code is printed from
//! ([`DocumentTables::of`]), in the code's numbering: row `r` of
//! `DocTransitions` is the transition the code numbers `r - 1`, so a run that
//! tells its transitions by number is read against the model with no table
//! between them (D8). Each condition and each block of executable content is
//! written as the operator Appendix D takes it as (`Guard`, `Execute`), over
//! a finite domain: the integers and the booleans a document's `<data>` start
//! as.
//!
//! What has no translation into that domain is refused by name, every such
//! construct of the document at once, and the document then has no model:
//! never a model of part of it (D7). The constructs translated, and the ones
//! refused, are the closed list [`Construct`] names.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::document_tables::{DocumentTables, StateKind, TargetRef, TransitionOrigin};
use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{BinOp, Expr, ExprKind, LogicalOp, UnaryOp};
use crate::event_descriptor::EventDescriptor;
use crate::forge::error::{ForgeError, Located, SourceLocation};
use crate::model::{Action, Datamodel, SCXMLModel, Variable};
use crate::parser::SCXMLParser;

use super::document_flat;
use super::FormalError;

/// The module every document's model instantiates: Appendix D, once.
pub const SEMANTICS: &str = "AppendixD";

/// The modules every document's flat module extends, which its module
/// extends in turn before it instantiates [`SEMANTICS`]: the words its tables
/// are written in, and the values its blocks compute with, which extends the
/// rest of the value modules.
pub const EXTENDED: [&str; 2] = ["DocumentTables", "Effects"];

/// The modules of the semantics, each by its name and its text, compiled in:
/// the semantics the models this module writes extend is the generator's, so
/// a judge that runs one stages the modules it was written against, wherever
/// it runs. Appendix D first, then the words of the tables and the value
/// modules in the order each extends the one before (docs/adr/0156, D17).
pub const SEMANTICS_MODULES: [(&str, &str); 6] = [
    (SEMANTICS, checkout_file!("docs/formal/AppendixD.tla")),
    (
        "DocumentTables",
        checkout_file!("docs/formal/DocumentTables.tla"),
    ),
    ("Values", checkout_file!("docs/formal/Values.tla")),
    ("Checked", checkout_file!("docs/formal/Checked.tla")),
    ("Map", checkout_file!("docs/formal/Map.tla")),
    ("Effects", checkout_file!("docs/formal/Effects.tla")),
];

/// The parts of Appendix D, each a constant a model of the semantics takes
/// out by giving it FALSE, and each TRUE in the recommendation: a document's
/// module declares them, and its configuration gives them.
pub const PARTS: [&str; 11] = [
    "ExitOrder",
    "EntryOrder",
    "RemoveConflicts",
    "EnterAncestors",
    "FillParallel",
    "RecordHistory",
    "DeepHistory",
    "DoneCompound",
    "DoneParallel",
    "RunToCompletion",
    "ExitOneByOne",
];

/// The parts of the value modules (Values.tla, Checked.tla, Map.tla,
/// Effects.tla), each TRUE in what they formalise: the value modules declare
/// them, and a document's configuration gives them.
pub const VALUE_PARTS: [&str; 6] = [
    "BoundInBytes",
    "AdditionChecked",
    "TruncatedQuotient",
    "PutInPlace",
    "WalkInPutOrder",
    "FailureEndsBlock",
];

/// The constant of the value modules that withholds a step computing a value
/// TLC cannot hold (Checked.tla's `Beyond`): TRUE in every run of TLC.
pub const CUT_TO_TLC: &str = "CutToTLC";

/// The prefix of the tag of every event's variant: the tag of the event of
/// no name (`NoEvent`) is the prefix alone.
pub const EVENT_TAG: &str = "Ev_";

/// The prefix of the tag of every call's variant (docs/adr/0156, D17).
pub const CALL_TAG: &str = "Call_";

/// The value of a variant that carries none, Variants.tla's `UNIT`, as TLC
/// prints it.
pub const UNIT_VALUE: &str = "U_OF_UNIT";

/// The prefix of the definitions a document's own module gives the constants
/// of [`SEMANTICS`] by (`DocStates` for `States`).
pub const DOCUMENT_PREFIX: &str = "Doc";

/// The modules a document's model may not be named as: the semantics, and the
/// standard modules TLC and Apalache find before any module beside it.
pub(super) const TAKEN_MODULE_NAMES: [&str; 13] = [
    SEMANTICS,
    "DocumentTables",
    "Values",
    "Checked",
    "Map",
    "Effects",
    "Apalache",
    "Variants",
    "Naturals",
    "Integers",
    "Sequences",
    "FiniteSets",
    "TLC",
];

/// The words TLA+ keeps, which no name of a module or a field may be.
const TLA_WORDS: [&str; 52] = [
    "ACTION",
    "ASSUME",
    "ASSUMPTION",
    "AXIOM",
    "BOOLEAN",
    "BY",
    "CASE",
    "CHOOSE",
    "CONSTANT",
    "CONSTANTS",
    "COROLLARY",
    "DEF",
    "DEFINE",
    "DEFS",
    "DOMAIN",
    "ELSE",
    "ENABLED",
    "EXCEPT",
    "EXTENDS",
    "FALSE",
    "HAVE",
    "HIDE",
    "IF",
    "IN",
    "INSTANCE",
    "LAMBDA",
    "LEMMA",
    "LET",
    "LOCAL",
    "MODULE",
    "NEW",
    "OBVIOUS",
    "OMITTED",
    "ONLY",
    "OTHER",
    "PICK",
    "PROOF",
    "PROPOSITION",
    "PROVE",
    "QED",
    "RECURSIVE",
    "STATE",
    "STRING",
    "SUBSET",
    "SUFFICES",
    "TAKE",
    "TEMPORAL",
    "THEN",
    "THEOREM",
    "TRUE",
    "UNCHANGED",
    "UNION",
];

/// The `<history>` children of each state, by the state's number in the tables:
/// where each is written in the document (row and column), and its id.
type HistoriesByState = BTreeMap<u16, Vec<((u32, u32), String)>>;

/// What [`write`] is asked for beside the document.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// The module's name; the machine's name when none is given.
    pub module: Option<&'a str>,
    /// Write the verdict the W3C corpus judges a test by as two properties of
    /// the module: `NeverFails`, the session never ends in the top-level
    /// final state `fail`, and `Passes`, it ends in `pass`.
    pub w3c_verdict: bool,
    /// The names of the events the environment may give beside those the
    /// document writes (an exploration's events from outside, docs/adr/0115,
    /// D15), which the module's table of names holds too: `NameMatch` reads
    /// an event's name there.
    pub events: &'a [String],
    /// The slots the flat module holds each queue in, where fewer than the
    /// document's capacity of it: the cutoff its runs are judged at
    /// (docs/adr/0156, D17).
    pub slots: Slots,
}

/// The slots a document's flat module holds its queues in, each where it is
/// given; a queue given none is held in as many slots as its capacity. A
/// record of slots is as wide as its type, which a symbolic run pays for
/// whatever capacity a run chooses, so a document whose runs are judged at a
/// cutoff below its capacities is written with no more slots than the
/// cutoff (docs/adr/0156, D17).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Slots {
    /// The external queue's, which the internal queue takes too.
    pub events: Option<usize>,
    /// The delayed sends'.
    pub delayed: Option<usize>,
}

/// A document's model: the module's name, its text, the text of its flat
/// module, which the module extends, and the tables and operators the text
/// gives Appendix D, as values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentModel {
    pub module: String,
    pub text: String,
    /// Appendix D evaluated over the document's tables ahead of the checker
    /// (docs/adr/0156, D17): the module Apalache reads, whose every step the
    /// document's module checks is AppendixD.tla's (`Refines`).
    pub flat: String,
    pub tables: ModelTables,
}

/// What the name of a document's flat module adds to its module's name.
pub const FLAT_SUFFIX: &str = "Flat";

impl DocumentModel {
    /// The name of the flat module, which the module extends.
    pub fn flat_module(&self) -> String {
        format!("{}{FLAT_SUFFIX}", self.module)
    }
}

/// A construct with no translation into the model, by kind. The list is
/// closed: what is not refused here is translated, and a construct the
/// generator meets that it neither translates nor names is refused as an
/// action or an expression it has no translation for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Construct {
    /// A data model whose expressions have no translation here (`sce-static`).
    Datamodel(&'static str),
    /// `binding="late"`: the model binds every `<data>` when it starts.
    LateBinding,
    /// Feature conditions (ADR 0057) read with no selection of features: a
    /// model is of one variant. `model` is the feature model's name and
    /// `mentioned` the features the conditions name.
    FeatureConditions {
        model: String,
        mentioned: Vec<String>,
    },
    /// A test component (docs/SCE_TEST_PROFILE.md), whose profile the model
    /// does not run.
    TestComponent,
    /// An `<invoke>`: the model runs one session.
    Invoke,
    /// A `<donedata>`: the model's events carry names and no data.
    DoneData,
    /// An `<sce:on-sample>` block.
    OnSample,
    /// An id declared by two `<data>`, of the root's `<datamodel>` and a
    /// state's or of two states': the model binds every `<data>` of every
    /// `<datamodel>` in document order, each a field of the one datamodel
    /// (docs/adr/0156, D17).
    StateDatamodel(String),
    /// A `float32` or `float64` value or operation: neither checker holds a
    /// binary floating number (docs/adr/0156, D17).
    Real,
    /// A decimal (docs/adr/0162), which its own step translates.
    Decimal,
    /// A variable that holds the value of a view (docs/adr/0151), which its
    /// own step translates.
    View(String),
    /// A host-run `<invoke>` whose completion data the exploration does not
    /// name (docs/adr/0156, D17): its completion arrives with no value the
    /// model could give it.
    HostAnswer(String),
    /// A state id holding a `.`: Appendix D names a done event by the id as
    /// one token, and a descriptor of it would be split into several.
    DottedStateId(String),
    /// A text a TLA+ string cannot hold: a character outside printable ASCII.
    Unspellable(String),
    /// A name that is no TLA+ identifier, or is a word TLA+ keeps, or names a
    /// module the model cannot be.
    Name(String),
    /// The tables of the document could not be built.
    Tables(String),
    /// A `<data>` the model cannot start: `why` says what it lacks.
    Data(&'static str),
    /// An element of executable content with no translation, by its type.
    Action(String),
    /// A `<send>` with a part the model has no translation for.
    Send(&'static str),
    /// An `<assign>` whose location names no `<data>` of the document.
    AssignLocation(String),
    /// An expression outside the integers and booleans, or one that reads
    /// what the model does not hold.
    Expression { text: String, why: String },
    /// An event name or descriptor with an empty token.
    EventName(String),
    /// The W3C verdict asked of a document with no top-level final state of
    /// this id.
    W3cVerdict(&'static str),
    /// A `<send>` of an observer, which is read by nothing but the properties
    /// and sends nothing (docs/adr/0115, D15).
    ObserverSend,
    /// An `<sce:action>` of an observer, which no host is constructed with: it
    /// is read by nothing but the properties and calls nothing.
    ObserverCall,
    /// A variable that holds a value of a member of an inductive document, by
    /// its id (docs/adr/0164, D11): the model holds such a value in its
    /// canonical preorder form, which no translation writes yet.
    Inductive(String),
    /// A text codec, a `<sce:print>` (docs/adr/0163, D15; docs/adr/0185, D9):
    /// the model holds no string, so no translation writes the text it makes.
    TextCodec,
}

impl fmt::Display for Construct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Construct::Datamodel(name) => {
                write!(
                    f,
                    "the data model `{name}`, whose expressions have no translation"
                )
            }
            Construct::LateBinding => {
                f.write_str("late binding, where the model binds every <data> when it starts")
            }
            Construct::FeatureConditions { model, mentioned } => {
                write!(
                    f,
                    "feature conditions over the feature model `{model}` (ADR 0057)"
                )?;
                if !mentioned.is_empty() {
                    let named: Vec<String> =
                        mentioned.iter().map(|name| format!("`{name}`")).collect();
                    write!(f, ", naming {}", named.join(", "))?;
                }
                f.write_str(
                    ": a model is of one variant, and no selection of features names it \
                     (`--features`, or the `features` of an exploration or a manifest)",
                )
            }
            Construct::TestComponent => {
                f.write_str("a test component, whose profile the model does not run")
            }
            Construct::Invoke => f.write_str("an <invoke>: the model runs one session"),
            Construct::DoneData => f.write_str("a <donedata>: the model's events carry no data"),
            Construct::OnSample => f.write_str("an <sce:on-sample> block"),
            Construct::StateDatamodel(id) => write!(
                f,
                "the id `{id}` is declared by two <data>, and the model binds every <data> of \
                 every <datamodel> as a field of one datamodel"
            ),
            Construct::Real => f.write_str(
                "a float32 or float64 value or operation: neither checker holds a binary \
                 floating number (docs/adr/0156, D17)",
            ),
            Construct::Decimal => f.write_str(
                "a decimal, which no translation writes before docs/adr/0162's own step",
            ),
            Construct::View(id) => write!(
                f,
                "`{id}` holds the value of a view, which no translation writes before \
                 docs/adr/0151's own step"
            ),
            Construct::HostAnswer(id) => write!(
                f,
                "the host-run <invoke> `{id}` completes with data the exploration does not \
                 name (docs/adr/0156, D17)"
            ),
            Construct::DottedStateId(id) => write!(
                f,
                "the state id `{id}` holds a `.`, and Appendix D names a done event by the id \
                 as one token"
            ),
            Construct::Unspellable(text) => {
                write!(f, "`{text}` holds a character a TLA+ string cannot")
            }
            Construct::Name(name) => write!(
                f,
                "`{name}` is no TLA+ identifier, is a word TLA+ keeps, or names a module the \
                 model cannot be"
            ),
            Construct::Tables(why) => write!(f, "the tables: {why}"),
            Construct::Data(why) => write!(f, "a <data> with {why}"),
            Construct::Action(element) => write!(f, "<{element}>, which has no translation"),
            Construct::Send(part) => write!(f, "a <send> with {part}"),
            Construct::AssignLocation(location) => write!(
                f,
                "<assign location=\"{location}\">, which names no <data> of the document"
            ),
            Construct::Expression { text, why } => write!(f, "`{text}`: {why}"),
            Construct::EventName(name) => write!(f, "the event `{name}` has an empty token"),
            Construct::W3cVerdict(id) => write!(
                f,
                "the W3C verdict, and the document has no top-level <final id=\"{id}\">"
            ),
            Construct::ObserverSend => f.write_str(
                "a <send>, and an observer sends nothing: it is read by the properties alone",
            ),
            Construct::ObserverCall => f.write_str(
                "an <sce:action>, and an observer calls no host: it is read by the properties \
                 alone",
            ),
            Construct::TextCodec => f.write_str(
                "a <sce:print>, a text codec: the model holds no string, so no translation \
                 writes the text it makes (docs/adr/0163, D15)",
            ),
            Construct::Inductive(id) => write!(
                f,
                "`{id}` holds a value of a member of an inductive document, a tree the model \
                 holds in its canonical preorder form, which no translation writes yet \
                 (docs/adr/0164, D11)"
            ),
        }
    }
}

/// One construct refused, and where it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub place: String,
    pub construct: Construct,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.construct)
    }
}

/// The statechart at `path`, analysed as the generator receives it, so its
/// tables are the ones its code is printed from: where `features` is given,
/// the variant of the document they select (ADR 0057 §6), read through the
/// projection `generate --features` reads, which holds the selection to the
/// document's feature model; where it is not, the document as written, whose
/// feature conditions [`write`] refuses by name. Every judge that writes a
/// document's model reads the document here, and `sce-codegen model` too.
pub fn read_document(
    path: &str,
    features: Option<&[String]>,
) -> Result<SCXMLModel, Located<ForgeError>> {
    let parser = SCXMLParser::new();
    let mut parser = match features {
        Some(features) => parser.with_features(features.to_vec()),
        None => parser,
    };
    let mut model = parser.parse_file(path)?;
    crate::analyzer::analyze(&mut model, path);
    Ok(model)
}

/// The model of `model`, read from `document` (the path the module names as
/// its source), or every construct of it that has no translation.
pub fn write(
    model: &SCXMLModel,
    document: &str,
    options: Options<'_>,
) -> Result<DocumentModel, FormalError> {
    write_with_facts(model, document, options).map(|(written, _)| written)
}

/// What a module beside a document's own reads of the document by name
/// (docs/adr/0115, D15): its states and its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Facts {
    /// The id of every state, in the order the tables number them; a
    /// `<history>` is no state a configuration holds, and is not among them.
    pub(super) states: Vec<String>,
    /// Each `<data>`'s id and type, in document order.
    pub(super) data: Vec<(String, Ty)>,
    /// Each row of the transitions, in the tables' order: a written
    /// transition by its source state's id and its position among that
    /// state's own transitions, as a run trace names a transition it took
    /// (docs/adr/0089); `None` for an initial or a default transition, which
    /// no microstep takes on an event or on none.
    pub(super) rows: Vec<Option<(String, u32)>>,
    /// The name of every event of the module's table of names, the event of
    /// no name among them (the empty name).
    pub(super) events: Vec<String>,
}

impl Facts {
    fn of(writer: &Writer<'_>) -> Self {
        let tables = writer.tables;
        Self {
            states: tables.states.iter().map(|row| row.id.clone()).collect(),
            data: writer.variables.clone(),
            rows: tables
                .transitions
                .iter()
                .map(|row| match (row.origin, row.source) {
                    (TransitionOrigin::Written { index_in_source }, Some(state)) => Some((
                        tables.states[usize::from(state)].id.clone(),
                        u32::from(index_in_source),
                    )),
                    _ => None,
                })
                .collect(),
            events: writer.events.iter().cloned().collect(),
        }
    }
}

/// [`write`], and the [`Facts`] of the document a module beside the model
/// reads it by.
pub(super) fn write_with_facts(
    model: &SCXMLModel,
    document: &str,
    options: Options<'_>,
) -> Result<(DocumentModel, Facts), FormalError> {
    let refused = |refusals: Vec<Refusal>| FormalError::NoTranslation {
        document: document.to_string(),
        refusals: refusals.iter().map(Refusal::to_string).collect(),
    };
    let tables = DocumentTables::of(model).map_err(|why| {
        refused(vec![Refusal {
            place: "the document".to_string(),
            construct: Construct::Tables(why.to_string()),
        }])
    })?;
    let mut writer = Writer::new(model, &tables, Role::Machine, DOCUMENT_PREFIX);
    let module = options.module.unwrap_or(&model.name);
    writer.module_name(module);
    for name in options.events {
        writer.named_event("the events the environment gives", name);
    }
    let (text, flat) = writer.module(module, document, options.w3c_verdict, options.slots);
    if writer.refusals.is_empty() {
        let facts = Facts::of(&writer);
        Ok((
            DocumentModel {
                module: module.to_string(),
                text,
                flat,
                tables: std::mem::take(&mut writer.values),
            },
            facts,
        ))
    } else {
        Err(refused(writer.refusals))
    }
}

/// An observer's tables (docs/adr/0115, D15), as a module that carries it
/// beside a machine writes them.
#[derive(Debug, Clone)]
pub(super) struct ObserverTables {
    /// The definitions, each named `prefix` and the constant of
    /// [`SEMANTICS`] it gives.
    pub(super) text: String,
    pub(super) facts: Facts,
    /// Whether a condition or a block of it needs the integers below zero.
    pub(super) integers: bool,
}

/// The tables of the observer `model` under `prefix`, or every construct of
/// it with no translation. An observer is a statechart as a machine is and is
/// translated by the same rules, but for one: it is read by nothing but the
/// properties, so it sends nothing, and a `<send>` of it is refused. It takes
/// each event the machine takes, so its table of names holds `taken`, the
/// names of the machine's, beside its own.
pub(super) fn observer_tables(
    model: &SCXMLModel,
    prefix: &str,
    taken: &[String],
) -> Result<ObserverTables, Vec<Refusal>> {
    let tables = DocumentTables::of(model).map_err(|why| {
        vec![Refusal {
            place: "the document".to_string(),
            construct: Construct::Tables(why.to_string()),
        }]
    })?;
    let mut writer = Writer::new(model, &tables, Role::Observer, prefix);
    writer.events.extend(taken.iter().cloned());
    writer.whole_document();
    writer.state_ids();
    let data0 = writer.data();
    let tables = writer.tables(prefix, &data0);
    if writer.refusals.is_empty() {
        Ok(ObserverTables {
            text: format!("{}{}", tables.written, tables.derived),
            facts: Facts::of(&writer),
            integers: writer.integers,
        })
    } else {
        Err(writer.refusals)
    }
}

/// What a document is translated as: a machine, or an observer of one, which
/// sends nothing (docs/adr/0115, D15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Machine,
    Observer,
}

/// The type of a value of the model's data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ty {
    Int,
    Bool,
    /// An event, the variant of its name: what a property compares
    /// `_event.name` with (docs/adr/0115, D15). No `<data>` holds one.
    Name,
}

impl Ty {
    /// The type of a value of this type, as Apalache's type system (Snowcat)
    /// writes it.
    fn snowcat(self) -> &'static str {
        match self {
            Ty::Int => "Int",
            Ty::Bool => "Bool",
            Ty::Name => "$event",
        }
    }

    pub(super) fn word(self) -> &'static str {
        match self {
            Ty::Int => "an integer",
            Ty::Bool => "a boolean",
            Ty::Name => "an event name",
        }
    }
}

/// A comparison of two values of one type, or of two integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Comparison {
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
}

impl Comparison {
    fn tla(self) -> &'static str {
        match self {
            Comparison::Equal => "=",
            Comparison::NotEqual => "#",
            Comparison::Less => "<",
            Comparison::Greater => ">",
            Comparison::LessOrEqual => "<=",
            Comparison::GreaterOrEqual => ">=",
        }
    }
}

/// An operation of two integers that gives an integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Arithmetic {
    Add,
    Subtract,
    Multiply,
}

impl Arithmetic {
    fn tla(self) -> &'static str {
        match self {
            Arithmetic::Add => "+",
            Arithmetic::Subtract => "-",
            Arithmetic::Multiply => "*",
        }
    }
}

/// An expression translated into the model's domain, the integers and the
/// booleans and the names of events, over what it reads (`V`) as the scope
/// of its translation ([`Scope`]) gives it. It is the one translation of an
/// expression: of a document's condition, `<assign>` and `<data>` value,
/// which read the document's `<data>` by name ([`DataScope`]); the module
/// prints that as TLA+, and the document's second encoding
/// (`super::document_jani`, docs/adr/0119, D2) prints it as JANI. A
/// property's condition reads an observation, each reading of it written as
/// TLA+ by its scope (`super::properties`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term<V = String> {
    /// A literal integer, at most `LARGEST_INTEGER`.
    Int(u64),
    Bool(bool),
    /// What the expression reads by a name, a call or a member, as its
    /// scope gives it: of a document, the value of one of its `<data>`.
    Var(V),
    Not(Box<Term<V>>),
    Negate(Box<Term<V>>),
    Compare(Comparison, Box<Term<V>>, Box<Term<V>>),
    Arithmetic(Arithmetic, Box<Term<V>>, Box<Term<V>>),
    And(Box<Term<V>>, Box<Term<V>>),
    Or(Box<Term<V>>, Box<Term<V>>),
}

impl<V> Term<V> {
    /// The term as TLA+, each value it reads written by `var`.
    fn tla_over(&self, var: &dyn Fn(&V) -> Tla) -> Tla {
        let compound = |text: String| Tla {
            text,
            binding: Binding::Compound,
        };
        match self {
            Term::Int(value) => Tla::atom(value.to_string()),
            Term::Bool(value) => Tla::atom(String::from(if *value { "TRUE" } else { "FALSE" })),
            Term::Var(read) => var(read),
            Term::Not(term) => compound(format!("~{}", term.tla_over(var).operand())),
            Term::Negate(term) => compound(format!("-{}", term.tla_over(var).operand())),
            Term::Compare(op, left, right) => compound(format!(
                "{} {} {}",
                left.tla_over(var).operand(),
                op.tla(),
                right.tla_over(var).operand()
            )),
            Term::Arithmetic(op, left, right) => compound(format!(
                "{} {} {}",
                left.tla_over(var).operand(),
                op.tla(),
                right.tla_over(var).operand()
            )),
            Term::And(left, right) => Tla {
                text: format!(
                    "{} /\\ {}",
                    left.tla_over(var).operand(),
                    right.tla_over(var).operand()
                ),
                binding: Binding::Junction,
            },
            Term::Or(left, right) => Tla {
                text: format!(
                    "{} \\/ {}",
                    left.tla_over(var).operand(),
                    right.tla_over(var).operand()
                ),
                binding: Binding::Junction,
            },
        }
    }
}

impl Term {
    /// The term with each `<data>` it reads replaced by the term `value`
    /// gives that name, and kept where `value` gives none.
    pub fn substitute(&self, value: &dyn Fn(&str) -> Option<Term>) -> Term {
        let inner = |term: &Term| Box::new(term.substitute(value));
        match self {
            Term::Int(_) | Term::Bool(_) => self.clone(),
            Term::Var(name) => value(name).unwrap_or_else(|| self.clone()),
            Term::Not(term) => Term::Not(inner(term)),
            Term::Negate(term) => Term::Negate(inner(term)),
            Term::Compare(op, left, right) => Term::Compare(*op, inner(left), inner(right)),
            Term::Arithmetic(op, left, right) => Term::Arithmetic(*op, inner(left), inner(right)),
            Term::And(left, right) => Term::And(inner(left), inner(right)),
            Term::Or(left, right) => Term::Or(inner(left), inner(right)),
        }
    }

    /// The term as TLA+, each `<data>` read as a field of the datamodel named
    /// `data`.
    fn tla(&self, data: &str) -> Tla {
        self.tla_over(&|name: &String| Tla::atom(format!("{data}.{name}")))
    }
}

impl Term<Tla> {
    /// The term as TLA+, each value it reads as its scope wrote it.
    pub(super) fn written(&self) -> Tla {
        self.tla_over(&|read: &Tla| read.clone())
    }
}

/// A translated expression and its type.
#[derive(Debug, Clone)]
pub(super) struct Typed<V = String> {
    pub(super) term: Term<V>,
    pub(super) ty: Ty,
}

impl<V> Typed<V> {
    pub(super) fn new(term: Term<V>, ty: Ty) -> Self {
        Self { term, ty }
    }
}

/// How a translated expression binds: an atom stands as an operand, a
/// compound one is parenthesised there, and a junction is parenthesised also
/// where it stands alone as the value of a `CASE` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    Atom,
    Compound,
    Junction,
}

/// A term, or a reading of one, as TLA+ text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tla {
    pub(super) text: String,
    pub(super) binding: Binding,
}

impl Tla {
    pub(super) fn atom(text: String) -> Self {
        Self {
            text,
            binding: Binding::Atom,
        }
    }

    /// As the operand of an operator.
    pub(super) fn operand(&self) -> String {
        match self.binding {
            Binding::Atom => self.text.clone(),
            Binding::Compound | Binding::Junction => format!("({})", self.text),
        }
    }

    /// As the value of a `CASE` arm or of a definition.
    pub(super) fn alone(&self) -> String {
        match self.binding {
            Binding::Atom | Binding::Compound => self.text.clone(),
            Binding::Junction => format!("({})", self.text),
        }
    }
}

/// The kind of a state, as Appendix D's `Kind` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A `<state>`, atomic or compound.
    State,
    Parallel,
    Final,
    History,
}

/// What a row of the transition table is, as Appendix D's constructors name
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RowKind {
    /// A `<transition>` the document writes (`Transition`,
    /// `InternalTransition`).
    Transition,
    /// The `<initial>` transition of a compound state, or of the document
    /// (`Initial`).
    Initial,
    /// The default transition of a `<history>` (`HistoryDefault`).
    Default,
}

/// One row of `DocTransitions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The source's id; `None` is the `<scxml>` element (`Root`).
    pub source: Option<String>,
    pub kind: RowKind,
    /// The descriptors of its `event` attribute, each as the sequence of
    /// tokens `NameMatch` reads: `["*"]` for one that matches every event.
    pub events: Vec<Vec<String>>,
    /// The key of its condition among the tables' `guards`, or none.
    pub cond: Option<String>,
    /// Its targets, ids of states and of `<history>` elements, in order.
    pub targets: Vec<String>,
    /// `type="internal"`.
    pub internal: bool,
    /// The name of its block among the tables' `blocks`, or none.
    pub content: Option<String>,
}

/// One call of the host an `<sce:action>` makes, as Appendix D's `Effect`
/// holds it (`Variant("Call_<name>", UNIT)`, docs/adr/0156, D17): the
/// operation by its name. A call with arguments is refused until D17's
/// `sce-static` step translates them ([`HOST_ARGUMENT`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub name: String,
}

/// Why an argument of a host call that would translate is refused: its
/// translation is ADR 0156 D17's `sce-static` step, the one data model whose
/// documents may write such an argument.
const HOST_ARGUMENT: &str =
    "an argument of a host call, translated with ADR 0156 D17's sce-static step";

/// Why an input (`sce:direction="in"`, docs/adr/0172, D1) is refused, at its
/// `<data>` and at every read of it: the model chooses its value anew as each
/// turn opens (D6), and an input is declared only in a `sce-static` document,
/// whose values ADR 0156 D17's step translates. The model refuses that
/// document whole and names the input beside it, so no refusal of its own (no
/// `Construct` variant) is needed.
const INPUT: &str = "a value of the host's, which the model chooses anew as each turn opens \
     (docs/adr/0172, D6) after ADR 0156 D17's sce-static step";

/// Why a read of the turn's instant, `_x.now_ms` (docs/adr/0172, D3), is
/// refused in a `sce-static` document, the one data model that declares it:
/// as [`INPUT`], the model chooses it as each turn opens, never below the
/// last (D6).
const INSTANT: &str = "the turn's instant, which the model chooses as each turn opens, never \
     below the last (docs/adr/0172, D6), after ADR 0156 D17's sce-static step";

/// What a block of executable content does, as Appendix D's `Effect` holds
/// it: the datamodel after it, the events it makes, each event the sequence
/// of its name's tokens, and the calls of the host it makes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Effect {
    /// Each `<assign>` in order: the `<data>` it writes and its value, which
    /// reads the datamodel the one before it left.
    pub assigns: Vec<(String, Term)>,
    /// What each `<raise>` puts on the internal queue, in order.
    pub raised: Vec<Vec<String>>,
    /// What each `<send>` without a delay puts on the external queue.
    pub sent: Vec<Vec<String>>,
    /// What each `<send>` with a delay makes, due later.
    pub later: Vec<Vec<String>>,
    /// Each `<sce:action>` in order: the call it makes. A call changes no
    /// value and puts nothing on a queue, so the second encoding
    /// (`super::document_jani`) writes nothing of it.
    pub calls: Vec<Call>,
}

/// The tables and operators a document's module gives Appendix D's constants,
/// as values: the module is printed from them, and the document's second
/// encoding is generated from the same (docs/adr/0119, D2), so the two read
/// one translation of the document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelTables {
    /// `DocOrder`: every state and `<history>` once, in document order.
    pub order: Vec<String>,
    /// `DocKind`, of every id of `order`.
    pub kinds: BTreeMap<String, Kind>,
    /// `DocParent`, of every id of `order`: `None` is the `<scxml>` element.
    pub parents: BTreeMap<String, Option<String>>,
    /// The `<history>` elements `DocHistoryType` makes deep.
    pub deep: BTreeSet<String>,
    /// `DocTransitions`: row `r` of the module is `rows[r - 1]`.
    pub rows: Vec<Row>,
    /// `DocOnEntry` and `DocOnExit`: each state with a block, by its name.
    pub on_entry: BTreeMap<String, String>,
    pub on_exit: BTreeMap<String, String>,
    /// `DocData0`: each `<data>`, its type and the value it starts as.
    pub data: Vec<(String, Ty, Term)>,
    /// `DocGuard`: each condition by its key.
    pub guards: BTreeMap<String, Term>,
    /// `DocExecute`: each block by its name.
    pub blocks: BTreeMap<String, Effect>,
    /// The name of every event of `DocEventName`, the event of no name (the
    /// empty name) among them, in the order of the names.
    pub events: Vec<String>,
    /// The most events each queue of the flat module holds.
    pub capacities: Capacities,
}

/// The most events a queue of a document holds (docs/adr/0156, D17),
/// whether the document declares it, and the slots its flat module holds the
/// queue in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueBound {
    pub most: usize,
    /// The document declares it; else it is the runtime's capacity of the
    /// queue where a document declares none.
    pub declared: bool,
    /// The slots of the queue's record, as many as `most` unless fewer are
    /// asked ([`Slots`]); the capacity a run chooses is at most these.
    pub slots: usize,
}

impl QueueBound {
    /// `declared` where the document declares a capacity, `runtime` where it
    /// declares none.
    fn of(declared: Option<u32>, runtime: usize) -> Self {
        match declared.and_then(|most| usize::try_from(most).ok()) {
            Some(most) => Self {
                most,
                declared: true,
                slots: most,
            },
            None => Self {
                most: runtime,
                declared: false,
                slots: runtime,
            },
        }
    }
}

/// The capacities of the queues a document's flat module holds as records
/// of fixed slots (docs/adr/0156, D17). The external queue's is the one the
/// document declares (`sce:capacity`, or the deployment's default where it
/// fills the document's), and the internal queue takes it too, as the
/// runtime's internal queue takes the external one's where no depth is
/// proven (docs/adr/0076); the delayed sends' is `sce:scheduler-capacity`
/// (docs/adr/0132). Where the document declares none, each is the
/// runtime's bound of that queue. A step that would pass one sets the
/// queue's `over`, which the flat module's `NoOverflow` forbids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capacities {
    /// The external queue's and the internal queue's.
    pub events: QueueBound,
    /// The delayed sends waiting.
    pub delayed: QueueBound,
}

impl Capacities {
    /// The capacities `model` declares, each the runtime's where it declares
    /// none.
    pub fn of(model: &SCXMLModel) -> Self {
        Self {
            events: QueueBound::of(
                model.event_queue_capacity,
                sce_rust_runtime::MAX_EVENT_QUEUE_DEPTH,
            ),
            delayed: QueueBound::of(
                model.scheduler_capacity,
                sce_rust_runtime::MAX_SCHEDULED_EVENTS,
            ),
        }
    }

    /// These capacities, each queue held in the slots `slots` gives it,
    /// and in as many as its capacity where it gives none.
    pub fn held_in(self, slots: Slots) -> Self {
        let held = |bound: QueueBound, slots: Option<usize>| QueueBound {
            slots: slots.unwrap_or(bound.most),
            ..bound
        };
        Self {
            events: held(self.events, slots.events),
            delayed: held(self.delayed, slots.delayed),
        }
    }
}

impl Default for Capacities {
    /// The runtime's capacities: a document that declares none.
    fn default() -> Self {
        Self {
            events: QueueBound::of(None, sce_rust_runtime::MAX_EVENT_QUEUE_DEPTH),
            delayed: QueueBound::of(None, sce_rust_runtime::MAX_SCHEDULED_EVENTS),
        }
    }
}

/// The handlers of a state, `<onentry>` or `<onexit>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handler {
    Entry,
    Exit,
}

impl Handler {
    fn element(self) -> &'static str {
        match self {
            Handler::Entry => "onentry",
            Handler::Exit => "onexit",
        }
    }
}

/// A document's tables as the definitions of its modules
/// ([`Writer::tables`]): the tables as the document writes them, which its
/// flat module holds, and what Appendix D derives from them, which its module
/// gives the semantics. An observer's module writes the two in that order.
struct TableText {
    /// Its states, their order, kinds and parents, its histories' types, its
    /// rows, its handlers, its datamodel when it starts and the block that
    /// binds it, the table of its events' names, its event of no name, its
    /// done events, its conditions and its blocks.
    written: String,
    /// What Appendix D reads beside the tables, derived from them once
    /// (`Structure`).
    derived: String,
}

/// The largest integer TLC holds, which a literal of the model may not pass.
const LARGEST_INTEGER: u64 = i32::MAX as u64;

/// Collects the operators of the module and every refusal met on the way.
struct Writer<'m> {
    model: &'m SCXMLModel,
    tables: &'m DocumentTables,
    refusals: Vec<Refusal>,
    /// Each `<data>`'s id and type, in document order.
    variables: Vec<(String, Ty)>,
    /// Each input's id (`sce:direction="in"`), which the model holds no
    /// value of: its `<data>` and every read of it are refused ([`INPUT`]).
    inputs: Vec<String>,
    /// Each condition's key and its translation, in the order the rows name
    /// them.
    guards: Vec<(String, String)>,
    /// Each block's name and its `Effect`, in the order the module names them.
    blocks: Vec<(String, String)>,
    /// The name of every event of the module's table of names: each the
    /// document raises, sends or names by a descriptor's prefix, the done
    /// event of each state, the event of no name, and each the environment
    /// gives (`Options::events`).
    events: BTreeSet<String>,
    /// The name of every operation of the host the document calls.
    calls: BTreeSet<String>,
    /// Whether an expression needs the integers below zero (`Integers`).
    integers: bool,
    role: Role,
    /// What every name the module defines begins with: [`DOCUMENT_PREFIX`]
    /// for a machine, an observer's own beside it.
    prefix: String,
    /// The datamodels a block's assignments leave, numbered across the
    /// module: each is a definition of a `LET`, and no two definitions of
    /// the specification a checker flattens share a name.
    assigned: usize,
    /// The tables and operators as values, gathered as the text is written.
    values: ModelTables,
}

impl<'m> Writer<'m> {
    fn new(model: &'m SCXMLModel, tables: &'m DocumentTables, role: Role, prefix: &str) -> Self {
        Self {
            model,
            tables,
            refusals: Vec::new(),
            variables: Vec::new(),
            inputs: Vec::new(),
            guards: Vec::new(),
            blocks: Vec::new(),
            events: BTreeSet::new(),
            calls: BTreeSet::new(),
            integers: false,
            role,
            prefix: prefix.to_string(),
            assigned: 0,
            values: ModelTables::default(),
        }
    }

    fn refuse(&mut self, place: impl Into<String>, construct: Construct) {
        self.refusals.push(Refusal {
            place: place.into(),
            construct,
        });
    }

    fn module_name(&mut self, module: &str) {
        if !is_tla_identifier(module) || TAKEN_MODULE_NAMES.contains(&module) {
            self.refuse("the module", Construct::Name(module.to_string()));
        }
    }

    /// `text` as a TLA+ string, refused where a character of it has no place
    /// in one.
    fn string(&mut self, place: &str, text: &str) -> String {
        if !text.chars().all(|c| (' '..='~').contains(&c)) {
            self.refuse(place, Construct::Unspellable(text.to_string()));
        }
        tla_string(text)
    }

    /// An event's name, put among the names of the module's table: each token
    /// refused where a TLA+ string cannot hold it, and the name where a token
    /// of it is empty.
    fn named_event(&mut self, place: &str, name: &str) {
        if name.split('.').any(str::is_empty) {
            self.refuse(place, Construct::EventName(name.to_string()));
        }
        for token in name.split('.') {
            self.string(place, token);
        }
        self.events.insert(name.to_string());
    }

    /// The event `name` a block raises or sends, as its value
    /// ([`event_value`]), its name put among the names of the table.
    fn event(&mut self, place: &str, name: &str) -> String {
        self.named_event(place, name);
        event_value(name)
    }

    /// The descriptors of a transition's `event` attribute, as Appendix D's
    /// `NameMatch` reads them: `<<"*">>` for one that matches every event,
    /// else the tokens of its prefix, as [`EventDescriptor`] reduces it.
    fn descriptors(&mut self, place: &str, attribute: &str) -> String {
        let written: Vec<String> = attribute
            .split_whitespace()
            .map(|token| match EventDescriptor::parse(token) {
                EventDescriptor::Any => "<<\"*\">>".to_string(),
                EventDescriptor::Prefix(prefix) => {
                    self.named_event(place, prefix);
                    tokens_value(prefix)
                }
            })
            .collect();
        format!("{{{}}}", written.join(", "))
    }

    /// The ids of the states and the `<history>` elements, each of which the
    /// module writes as a TLA+ string.
    fn state_ids(&mut self) {
        let model = self.model;
        for id in model.states.keys() {
            if let Some(construct) = state_id_refusal(id) {
                self.refuse(format!("state `{id}`"), construct);
            }
        }
        for id in model.history_states.keys() {
            self.string(&format!("<history> `{id}`"), id);
        }
    }

    /// What the whole document or one of its states carries that the model
    /// does not run.
    fn whole_document(&mut self) {
        let model = self.model;
        if model.datamodel == Datamodel::SceStatic {
            self.refuse(
                "the document",
                Construct::Datamodel(Datamodel::SceStatic.as_str()),
            );
        }
        if model.binding == "late" {
            self.refuse("the document", Construct::LateBinding);
        }
        if let Some(line) = &model.product_line {
            self.refuse(
                "the document",
                Construct::FeatureConditions {
                    model: line.model_name().to_string(),
                    mentioned: line
                        .mentioned_features()
                        .into_iter()
                        .map(str::to_string)
                        .collect(),
                },
            );
        }
        if model.test_component.is_some() {
            self.refuse("the document", Construct::TestComponent);
        }
        for script in &model.global_scripts {
            self.refuse(
                "the document",
                Construct::Action(script.action_type.clone()),
            );
        }
        for (id, state) in &model.states {
            let place = format!("state `{id}`");
            if !state.invokes.is_empty() {
                self.refuse(place.clone(), Construct::Invoke);
            }
            if state.donedata.is_some() {
                self.refuse(place.clone(), Construct::DoneData);
            }
            if !state.on_sample_blocks.is_empty() {
                self.refuse(place, Construct::OnSample);
            }
        }
    }

    /// Every `<data>` of the document in document order (docs/adr/0156, D17):
    /// the root's `<datamodel>`, then each state's, the states in the order
    /// the tables number them, which is document order. Each is bound when the
    /// session starts, under early binding, as a field of the one datamodel.
    fn declared(&self) -> Vec<&'m Variable> {
        let model = self.model;
        let mut declared: Vec<&'m Variable> = model.variables.iter().collect();
        for row in &self.tables.states {
            if let Some(state) = model.states.get(&row.id) {
                declared.extend(state.datamodel.iter());
            }
        }
        declared
    }

    /// [`Self::declared`], each id once: an id declared by a second `<data>` is
    /// refused there by name, since one datamodel holds one field of it.
    fn bound(&mut self) -> Vec<&'m Variable> {
        let mut seen = BTreeSet::new();
        let mut bound = Vec::new();
        for variable in self.declared() {
            if seen.insert(variable.id.as_str()) {
                bound.push(variable);
            } else {
                self.refuse(
                    format!("the <data> `{}`", variable.id),
                    Construct::StateDatamodel(variable.id.clone()),
                );
            }
        }
        bound
    }

    /// The document's `<data>` of every `<datamodel>` ([`Self::bound`]), each
    /// with the type of the literal it starts as, and `DocData0`.
    fn data(&mut self) -> String {
        let mut fields = Vec::new();
        for variable in self.bound() {
            let place = format!("the <data> `{}`", variable.id);
            if !is_tla_identifier(&variable.id) {
                self.refuse(place.clone(), Construct::Name(variable.id.clone()));
            }
            // docs/adr/0172, D1: an input has no value of the document's; the
            // host's is the only one, and the model chooses it (D6).
            if variable.is_input() {
                self.refuse(place, Construct::Data(INPUT));
                self.inputs.push(variable.id.clone());
                continue;
            }
            // docs/adr/0164, D11: a tree has no translation into the integers
            // and the booleans, and is refused by name, whatever it starts as.
            if variable
                .value_type
                .as_ref()
                .is_some_and(|ty| !ty.member_uses().is_empty())
            {
                self.refuse(place, Construct::Inductive(variable.id.clone()));
                continue;
            }
            if !variable.src.is_empty() || !variable.content.trim().is_empty() {
                self.refuse(
                    place,
                    Construct::Data("a value read from src or written as content"),
                );
                continue;
            }
            if variable.expr.trim().is_empty() {
                self.refuse(
                    place,
                    Construct::Data("no value, which the model's data do not hold"),
                );
                continue;
            }
            let Some(expr) = self.parsed(&place, &variable.expr) else {
                continue;
            };
            match self.expression(&expr, false) {
                Ok(value) => {
                    fields.push(format!(
                        "{} |-> {}",
                        variable.id,
                        value.term.tla("data").alone()
                    ));
                    self.variables.push((variable.id.clone(), value.ty));
                    self.values
                        .data
                        .push((variable.id.clone(), value.ty, value.term));
                }
                Err(why) => self.refuse(place, expression_refusal(&variable.expr, why)),
            }
        }
        if fields.is_empty() {
            "[v \\in {} |-> 0]".to_string()
        } else {
            format!("[{}]", fields.join(", "))
        }
    }

    fn type_of(&self, name: &str) -> Option<Ty> {
        self.variables
            .iter()
            .find(|(id, _)| id == name)
            .map(|(_, ty)| *ty)
    }

    /// `text` parsed as ECMAScript, or `None` with its refusal recorded.
    fn parsed(&mut self, place: &str, text: &str) -> Option<Expr> {
        match parse_expression(text) {
            Ok(expr) => Some(expr),
            Err(refusal) => {
                self.refuse(place, expression_refusal(text, refusal.to_string()));
                None
            }
        }
    }

    /// `expr` translated, reading the document's `<data>` where `reads_data`
    /// (a `<data>` value reads none), or why it has no translation.
    fn expression(&mut self, expr: &Expr, reads_data: bool) -> Result<Typed, String> {
        let mut scope = DataScope {
            variables: &self.variables,
            inputs: &self.inputs,
            instant: self.model.datamodel == Datamodel::SceStatic,
            reads_data,
            integers: false,
        };
        let translated = translate(expr, &mut scope);
        self.integers |= scope.integers;
        translated
    }

    /// The key of `cond` in `DocGuard`, its translation recorded once, or
    /// none for a transition with none (`NoCond`).
    fn condition(&mut self, place: &str, cond: &str) -> Option<String> {
        let key = cond.split_whitespace().collect::<Vec<_>>().join(" ");
        if key.is_empty() {
            return None;
        }
        self.string(place, &key);
        if self.guards.iter().any(|(known, _)| *known == key) {
            return Some(key);
        }
        if let Some(expr) = self.parsed(place, cond) {
            match self.expression(&expr, true) {
                Ok(guard) if guard.ty == Ty::Bool => {
                    self.guards.push((key.clone(), guard.term.tla("data").text));
                    self.values.guards.insert(key.clone(), guard.term);
                }
                Ok(guard) => self.refuse(
                    place,
                    expression_refusal(cond, format!("a condition that is {}", guard.ty.word())),
                ),
                Err(why) => self.refuse(place, expression_refusal(cond, why)),
            }
        }
        Some(key)
    }

    /// The name of the block `actions`, its `Effect` recorded, or none for
    /// no actions (`NoContent`).
    fn block(&mut self, place: &str, name: String, actions: &[&Action]) -> Option<String> {
        if actions.is_empty() {
            return None;
        }
        self.string(place, &name);
        let (effect, value) = self.effect(place, actions);
        self.blocks.push((name.clone(), effect));
        self.values.blocks.entry(name.clone()).or_insert(value);
        Some(name)
    }

    /// What `actions` do, in order, as an `Effect` of `data` and `event`:
    /// each `<assign>` a datamodel after the one before, the events each
    /// `<raise>` and `<send>` makes and the call of the host each
    /// `<sce:action>` makes, in the order made. The text of the module's arm,
    /// and the same as a value.
    fn effect(&mut self, place: &str, actions: &[&Action]) -> (String, Effect) {
        let mut steps: Vec<String> = Vec::new();
        let mut current = "data".to_string();
        let mut raised: Vec<String> = Vec::new();
        let mut sent: Vec<String> = Vec::new();
        let mut later: Vec<String> = Vec::new();
        let mut calls: Vec<String> = Vec::new();
        let mut made = Effect::default();
        for action in actions {
            match action.action_type.as_str() {
                "assign" => {
                    if let Some((step, assigned)) = self.assignment(place, action, &current) {
                        self.assigned += 1;
                        let name = format!("{}Assigned{}", self.prefix, self.assigned);
                        steps.push(format!("{name} == {step}"));
                        current = name;
                        made.assigns.push(assigned);
                    }
                }
                "raise" => {
                    raised.push(self.event(place, &action.event));
                    made.raised.push(event_tokens(&action.event));
                }
                "send" if self.role == Role::Observer => {
                    self.refuse(place, Construct::ObserverSend);
                }
                "send" => {
                    if let Some((event, delayed)) = self.send(place, action) {
                        if delayed {
                            later.push(event);
                            made.later.push(event_tokens(&action.event));
                        } else {
                            sent.push(event);
                            made.sent.push(event_tokens(&action.event));
                        }
                    }
                }
                "native_action" if self.role == Role::Observer => {
                    self.refuse(place, Construct::ObserverCall);
                }
                "native_action" if !action.native_action_name.is_empty() => {
                    if let Some((text, call)) = self.host_call(place, action) {
                        calls.push(text);
                        made.calls.push(call);
                    }
                }
                // docs/adr/0185, D9: a print is refused as the text codec it is,
                // not as an element with no translation.
                "sce_print" => self.refuse(place, Construct::TextCodec),
                other => self.refuse(place, Construct::Action(other.to_string())),
            }
        }
        let sequence = |events: &[String]| format!("<<{}>>", events.join(", "));
        let text = match steps.as_slice() {
            [] => format!(
                "Effect(data, {}, {}, {}, {})",
                sequence(&raised),
                sequence(&sent),
                sequence(&later),
                sequence(&calls)
            ),
            [only] => {
                let value = only
                    .split_once(" == ")
                    .map_or(only.as_str(), |(_, value)| value);
                format!(
                    "Effect({value}, {}, {}, {}, {})",
                    sequence(&raised),
                    sequence(&sent),
                    sequence(&later),
                    sequence(&calls)
                )
            }
            _ => format!(
                "(LET {}\n              IN Effect({current}, {}, {}, {}, {}))",
                steps.join("\n                  "),
                sequence(&raised),
                sequence(&sent),
                sequence(&later),
                sequence(&calls)
            ),
        };
        (text, made)
    }

    /// One `<sce:action>` as the call of the host it makes
    /// (docs/adr/0156, D17), or none. An argument-less call is the variant of
    /// its operation's name, carrying no value; a duty and a notice are one call, since what the host owes the
    /// machine is no value of the model. An action with arguments is refused
    /// by each argument: an argument the model holds no value of by that
    /// expression's own refusal (`_event.data.<field>`, the arguments a
    /// document outside `sce-static` may write), and one that would translate
    /// as an argument whose translation is D17's `sce-static` step: only a
    /// `sce-static` document writes one, and the model refuses that document
    /// whole, so no refusal of its own (no `Construct` variant) is needed.
    fn host_call(&mut self, place: &str, action: &Action) -> Option<(String, Call)> {
        let name = &action.native_action_name;
        self.string(place, name);
        if action.params.is_empty() {
            self.calls.insert(name.clone());
            return Some((call_value(name), Call { name: name.clone() }));
        }
        for param in &action.params {
            let Some(expr) = self.parsed(place, &param.expr) else {
                continue;
            };
            let why = match self.expression(&expr, true) {
                Ok(_) => HOST_ARGUMENT.to_string(),
                Err(why) => why,
            };
            self.refuse(place, expression_refusal(&param.expr, why));
        }
        None
    }

    /// One `<assign>` as the datamodel after it, `[data EXCEPT !.v = e]`,
    /// and as the `<data>` it writes with its value.
    fn assignment(
        &mut self,
        place: &str,
        action: &Action,
        data: &str,
    ) -> Option<(String, (String, Term))> {
        let location = action.location.trim();
        let Some(ty) = self.type_of(location) else {
            self.refuse(place, Construct::AssignLocation(location.to_string()));
            return None;
        };
        if !action.content.trim().is_empty() || action.expr.trim().is_empty() {
            self.refuse(
                place,
                Construct::Action("assign with content and no expr".to_string()),
            );
            return None;
        }
        let expr = self.parsed(place, &action.expr)?;
        match self.expression(&expr, true) {
            Ok(value) if value.ty == ty => Some((
                format!(
                    "[{data} EXCEPT !.{location} = {}]",
                    value.term.tla(data).alone()
                ),
                (location.to_string(), value.term),
            )),
            Ok(value) => {
                self.refuse(
                    place,
                    expression_refusal(
                        &action.expr,
                        format!(
                            "assigns {} to {}, which is {}",
                            value.ty.word(),
                            location,
                            ty.word()
                        ),
                    ),
                );
                None
            }
            Err(why) => {
                self.refuse(place, expression_refusal(&action.expr, why));
                None
            }
        }
    }

    /// One `<send>` as the event it sends and whether it is delayed: to the
    /// session's own external queue, by the SCXML Event I/O Processor, its
    /// event and delay written as literals and carrying no data.
    fn send(&mut self, place: &str, action: &Action) -> Option<(String, bool)> {
        let parts: [(bool, &'static str); 12] = [
            (
                action.event.is_empty() && action.eventexpr.is_empty(),
                "no event",
            ),
            (!action.eventexpr.is_empty(), "an eventexpr"),
            (
                !action.target.is_empty() || !action.targetexpr.is_empty(),
                "a target",
            ),
            (
                !(action.send_type.is_empty()
                    || action.send_type
                        == crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE)
                    || !action.typeexpr.is_empty(),
                "a type other than the SCXML Event I/O Processor",
            ),
            (!action.delayexpr.is_empty(), "a delayexpr"),
            (action.delay_invalid, "a delay that is no time"),
            (!action.idlocation.is_empty(), "an idlocation"),
            (!action.namelist.is_empty(), "a namelist"),
            (!action.params.is_empty(), "a <param>"),
            (
                !action.content.trim().is_empty() || !action.contentexpr.is_empty(),
                "a <content>",
            ),
            (!action.sendidexpr.is_empty(), "a sendidexpr"),
            (
                action.target_unsupported || action.send_type_unsupported,
                "a target or a type no processor serves",
            ),
        ];
        let mut refused = false;
        for (present, part) in parts {
            if present {
                self.refuse(place, Construct::Send(part));
                refused = true;
            }
        }
        if refused {
            return None;
        }
        Some((
            self.event(place, &action.event),
            !action.delay.trim().is_empty(),
        ))
    }

    /// Every state and `<history>` in document order: the states in the
    /// order the tables number them, and each `<history>` among the children
    /// of its state where it is written.
    fn document_order(&self) -> Vec<String> {
        let mut histories: HistoriesByState = BTreeMap::new();
        for row in &self.tables.histories {
            let at = self
                .model
                .history_states
                .get(&row.id)
                .map_or((u32::MAX, u32::MAX), |info| {
                    position(info.source_location.as_ref())
                });
            histories
                .entry(row.parent)
                .or_default()
                .push((at, row.id.clone()));
        }
        for written in histories.values_mut() {
            written.sort();
        }
        let mut order = Vec::new();
        for (number, row) in (0u16..).zip(&self.tables.states) {
            if row.parent.is_none() {
                self.visit(number, &histories, &mut order);
            }
        }
        order
    }

    fn visit(&self, number: u16, histories: &HistoriesByState, order: &mut Vec<String>) {
        let id = &self.tables.states[usize::from(number)].id;
        order.push(id.clone());
        let mut own = histories
            .get(&number)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .peekable();
        for (child, row) in (0u16..).zip(&self.tables.states) {
            if row.parent != Some(number) {
                continue;
            }
            let at = position(
                self.model
                    .states
                    .get(&row.id)
                    .and_then(|state| state.source_location.as_ref()),
            );
            while let Some((_, history)) = own.next_if(|(written, _)| *written < at) {
                order.push(history.clone());
            }
            self.visit(child, histories, order);
        }
        order.extend(own.map(|(_, history)| history.clone()));
    }

    /// The text of the module and of its flat module (docs/adr/0156, D17).
    /// The flat module extends the words of the tables and the value modules,
    /// and holds the type aliases of the document's data, its events and its
    /// calls, the constants a run gives, the tables as the document writes
    /// them, and Appendix D evaluated over them (`super::document_flat`). The
    /// module extends the flat module, derives what Appendix D reads beside
    /// the tables, instantiates Appendix D over them by substitution as the
    /// reference and as the promise, and checks that each step of the flat
    /// module is the reference's (`Refines`).
    fn module(
        &mut self,
        module: &str,
        document: &str,
        w3c_verdict: bool,
        slots: Slots,
    ) -> (String, String) {
        self.whole_document();
        self.state_ids();
        let data0 = self.data();
        if w3c_verdict {
            for id in ["pass", "fail"] {
                let top_final = self
                    .model
                    .states
                    .get(id)
                    .is_some_and(|state| state.is_final && state.parent.is_none());
                if !top_final {
                    self.refuse("the document", Construct::W3cVerdict(id));
                }
            }
        }
        // Before the head: the events and the calls the aliases name are
        // found while the tables are written.
        let tables = self.tables(DOCUMENT_PREFIX, &data0);
        let flat_module = format!("{module}{FLAT_SUFFIX}");
        let flat = if self.refusals.is_empty() {
            self.values.capacities = Capacities::of(self.model).held_in(slots);
            let aliases = self.aliases();
            let head = document_flat::Head {
                module: &flat_module,
                machine: module,
                document,
                aliases: &aliases,
                tables: &tables.written,
                w3c_verdict,
            };
            match document_flat::write(&self.values, &head) {
                Ok(flat) => flat,
                Err(why) => {
                    self.refuse("the document", Construct::Tables(why));
                    String::new()
                }
            }
        } else {
            String::new()
        };

        let mut text = String::new();
        let line = |text: &mut String, content: &str| {
            text.push_str(content);
            text.push('\n');
        };
        line(&mut text, &format!("---- MODULE {module} ----"));
        for comment in [
            format!("\\* The document {document} checked against {SEMANTICS} (docs/adr/0115,"),
            "\\* D7), written by `sce-codegen model`: regenerate it, never edit it. The"
                .to_string(),
            format!("\\* module {flat_module} holds the document's tables and {SEMANTICS}"),
            "\\* evaluated over them (docs/adr/0156, D17); this one derives what the".to_string(),
            "\\* semantics reads beside the tables, instantiates it over them as the".to_string(),
            "\\* reference and as the promise, and checks that each step of the flat".to_string(),
            "\\* module is the reference's (Refines).".to_string(),
        ] {
            line(&mut text, &comment);
        }
        line(&mut text, &format!("EXTENDS {flat_module}"));
        line(&mut text, "");
        text.push_str(&tables.derived);
        text.push_str(REFERENCE_OPERATORS);
        line(
            &mut text,
            "\\* Appendix D over the tables (docs/adr/0156, D17): the reference each step",
        );
        line(&mut text, "\\* of the flat module is checked against.");
        line(
            &mut text,
            &format!("{REFERENCE} == INSTANCE {SEMANTICS} WITH"),
        );
        push_substitutions(&mut text, &reference_substitutions());
        line(&mut text, "");
        line(&mut text, &format!("ASSUME {REFERENCE}!TablesHold"));
        line(&mut text, "");
        line(
            &mut text,
            "\\* Appendix D with every part in, over the same tables: what each part taken",
        );
        line(
            &mut text,
            "\\* out must break, beside the invariant it names.",
        );
        line(&mut text, &format!("Promise == INSTANCE {SEMANTICS} WITH"));
        let mut promised = reference_substitutions();
        promised.extend(
            PARTS
                .iter()
                .chain(VALUE_PARTS.iter())
                .map(|part| format!("{part} <- TRUE")),
        );
        push_substitutions(&mut text, &promised);
        line(&mut text, "");
        text.push_str(AGREEMENT);
        line(&mut text, "====");
        (text, flat)
    }

    /// The type aliases the module's annotations and Appendix D's read
    /// (Apalache's type system, Snowcat): `$data`, the record of the
    /// document's `<data>` (a function of no field where it has none);
    /// `$event`, a variant of every event of its table of names; and
    /// `$call`, a variant of every call of the host it makes (a string where
    /// it makes none, so the empty sequences of calls have a type).
    fn aliases(&self) -> String {
        let data = if self.variables.is_empty() {
            "Str -> Int".to_string()
        } else {
            let fields: Vec<String> = self
                .variables
                .iter()
                .map(|(id, ty)| format!("{id}: {}", ty.snowcat()))
                .collect();
            format!("{{{}}}", fields.join(", "))
        };
        let events: Vec<String> = self
            .events
            .iter()
            .map(|name| format!("{}(UNIT)", event_tag(name)))
            .collect();
        let calls: Vec<String> = self
            .calls
            .iter()
            .map(|name| format!("{}(UNIT)", call_tag(name)))
            .collect();
        let variant = |alternatives: &[String], none: &str| {
            if alternatives.is_empty() {
                none.to_string()
            } else {
                alternatives.join("\n        | ")
            }
        };
        format!(
            "(*\n  @typeAlias: data = {data};\n  @typeAlias: event =\n          {};\n  \
             @typeAlias: call =\n          {};\n*)\n{DOCUMENT_PREFIX}Types == TRUE\n\n",
            variant(&events, "Str"),
            variant(&calls, "Str"),
        )
    }

    /// The document's tables as Appendix D takes them, each a definition
    /// named `prefix` and the constant it gives (`DocStates` for `States`
    /// under the prefix `Doc`), each followed by an empty line, in two
    /// parts ([`TableText`]): its states, their order, kinds and parents,
    /// its histories' types, its transitions by row, the blocks of its
    /// handlers, `data0` its datamodel when it starts and the block that
    /// binds it, the table of its events' names, its event of no name, the
    /// done event of each state, and its conditions and blocks; then what
    /// Appendix D derives from them once (`Structure`). A module of the
    /// document and a module that carries a second document beside it (an
    /// observer, `super::properties`) write the same tables under two
    /// prefixes; the document's alone carry their types, which its aliases
    /// name, and its conditions and blocks read the configuration as the
    /// record of one flag a state its flat module holds. Each table is
    /// gathered as a value too ([`ModelTables`]) as it is written.
    fn tables(&mut self, prefix: &str, data0: &str) -> TableText {
        let order = self.document_order();
        self.values.kinds = self.kind_values(&order);
        self.values.parents = self.parent_values(&order);
        self.values.deep = self
            .tables
            .histories
            .iter()
            .filter(|row| row.deep)
            .map(|row| row.id.clone())
            .collect();
        self.values.order = order.clone();
        let quoted_order: Vec<String> = order.iter().map(|id| tla_string(id)).collect();
        let kinds = self.kinds(&order);
        let parents = self.parents(&order);
        let history_types = self.history_types();
        let rows = self.rows();
        let on_entry = self.handlers(&order, Handler::Entry);
        let on_exit = self.handlers(&order, Handler::Exit);
        let states = format!("{prefix}States");
        let no_event = format!("{prefix}NoEvent");
        // Appendix D's enterStates raises the done event of every state that
        // enters a final child; each one is an event of the table.
        let mut done: Vec<(String, String)> = Vec::new();
        for id in &order {
            if self.values.kinds.get(id) == Some(&Kind::History) {
                continue;
            }
            let name = done_event(id);
            done.push((id.clone(), event_value(&name)));
            self.events.insert(name);
        }
        self.events.insert(String::new());
        self.values.events = self.events.iter().cloned().collect();
        let tags: Vec<String> = self
            .events
            .iter()
            .map(|name| tla_string(&event_tag(name)))
            .collect();
        let names: Vec<(String, String)> = self
            .events
            .iter()
            .filter(|name| !name.is_empty())
            .map(|name| (event_tag(name), tokens_value(name)))
            .collect();
        let typed = self.role == Role::Machine;

        let mut text = String::new();
        let mut derived = String::new();
        let define = |text: &mut String, name: &str, ty: &str, value: &str| {
            if typed {
                text.push_str(&format!("\\* @type: {ty};\n"));
            }
            let space = if value.starts_with('\n') { "" } else { " " };
            text.push_str(&format!("{prefix}{name} =={space}{value}\n\n"));
        };
        define(
            &mut text,
            "States",
            "Set(Str)",
            &wrapped(&format!("{states} == {{"), &quoted_order, "}")
                [format!("{states} == ").len()..],
        );
        define(
            &mut text,
            "Order",
            "Seq(Str)",
            &wrapped(&format!("{prefix}Order == <<"), &quoted_order, ">>")
                [format!("{prefix}Order == ").len()..],
        );
        define(
            &mut text,
            "Kind",
            "Str -> Str",
            &function("s", &states, &kinds, "\"state\""),
        );
        define(
            &mut text,
            "Parent",
            "Str -> Str",
            &function("s", &states, &parents, "Root"),
        );
        let history_ids: Vec<String> = self
            .tables
            .histories
            .iter()
            .map(|row| tla_string(&row.id))
            .collect();
        define(
            &mut text,
            "HistoryType",
            "Str -> Str",
            &function(
                "h",
                &format!("{{{}}}", history_ids.join(", ")),
                &history_types,
                "\"shallow\"",
            ),
        );
        let last = rows.len().saturating_sub(1);
        let mut written_rows = "<<\n".to_string();
        for (at, row) in rows.iter().enumerate() {
            let comma = if at == last { "" } else { "," };
            written_rows.push_str(&format!("    {row}{comma}\n"));
        }
        written_rows.push_str(">>");
        define(&mut text, "Transitions", "Seq($row)", &written_rows);
        // What Appendix D reads beside the tables, derived from them once:
        // TLC evaluates this definition before it explores, and one of the
        // instantiated semantics again wherever it is read.
        define(
            &mut derived,
            "Structure",
            "$structure",
            &format!(
                "StructureOf({states}, {prefix}Parent, {prefix}Order, {prefix}Transitions, Root)"
            ),
        );
        define(
            &mut text,
            "OnEntry",
            "Str -> Seq(Str)",
            &function("s", &states, &on_entry, "<<>>"),
        );
        define(
            &mut text,
            "OnExit",
            "Str -> Seq(Str)",
            &function("s", &states, &on_exit, "<<>>"),
        );
        define(&mut text, "Data0", "$data", data0);
        // Early binding: every <data> is bound when the document starts. The model starts with each value written (`data0`), so no
        // block binds one.
        define(&mut text, "BindData", "Str", "NoContent");
        define(
            &mut text,
            "EventTags",
            "Set(Str)",
            &wrapped(&format!("{prefix}EventTags == {{"), &tags, "}")
                [format!("{prefix}EventTags == ").len()..],
        );
        define(
            &mut text,
            "EventName",
            "Str -> Seq(Str)",
            &function("t", &format!("{prefix}EventTags"), &names, "<<>>"),
        );
        define(&mut text, "NoEvent", "$event", &event_value(""));
        define(
            &mut text,
            "Done",
            "Str -> $event",
            &function("s", &states, &done, &no_event),
        );
        let condition = "{holds: Bool, raise: Seq($event), cut: Bool}";
        let guard_type = format!("(Str, $data, $event, $fconf) => {condition}");
        if self.guards.is_empty() {
            text.push_str("\\* No transition of the document has a condition.\n");
            define(
                &mut text,
                "Guard(cond, data, event, conf)",
                &guard_type,
                "Holds(FALSE)",
            );
        } else {
            let mut arms: Vec<(String, String)> = self
                .guards
                .iter()
                .map(|(key, guard)| {
                    (
                        format!("cond = {}", tla_string(key)),
                        format!("Holds({guard})"),
                    )
                })
                .collect();
            arms.push(("OTHER".to_string(), "Holds(FALSE)".to_string()));
            define(
                &mut text,
                "Guard(cond, data, event, conf)",
                &guard_type,
                &case_text(&arms),
            );
        }
        let effect = "{data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), \
                      call: Seq($call), ended: Bool, cut: Bool}";
        let execute_type = format!("(Str, $data, $event, $fconf) => {effect}");
        if self.blocks.is_empty() {
            text.push_str("\\* The document has no executable content.\n");
            define(
                &mut text,
                "Execute(block, data, event, conf)",
                &execute_type,
                "Unchanged(data)",
            );
        } else {
            let mut arms: Vec<(String, String)> = self
                .blocks
                .iter()
                .map(|(name, effect)| (format!("block = {}", tla_string(name)), effect.clone()))
                .collect();
            arms.push(("OTHER".to_string(), "Unchanged(data)".to_string()));
            define(
                &mut text,
                "Execute(block, data, event, conf)",
                &execute_type,
                &case_text(&arms),
            );
        }
        TableText {
            written: text,
            derived,
        }
    }

    /// The kind of every state and `<history>` of `order`.
    fn kind_values(&self, order: &[String]) -> BTreeMap<String, Kind> {
        order
            .iter()
            .map(|id| {
                let kind = if self.model.history_states.contains_key(id) {
                    Kind::History
                } else {
                    match self
                        .tables
                        .state_id(id)
                        .map(|number| self.tables.states[usize::from(number)].kind)
                    {
                        Some(StateKind::Parallel) => Kind::Parallel,
                        Some(StateKind::Final) => Kind::Final,
                        Some(StateKind::Atomic | StateKind::Compound) | None => Kind::State,
                    }
                };
                (id.clone(), kind)
            })
            .collect()
    }

    /// The parent of every state and `<history>` of `order`: none for the
    /// `<scxml>` element.
    fn parent_values(&self, order: &[String]) -> BTreeMap<String, Option<String>> {
        order
            .iter()
            .map(|id| {
                let parent = match self.model.history_states.get(id) {
                    Some(info) => Some(info.parent.clone()),
                    None => self
                        .model
                        .states
                        .get(id)
                        .and_then(|state| state.parent.clone()),
                };
                (id.clone(), parent)
            })
            .collect()
    }

    fn kinds(&self, order: &[String]) -> Vec<(String, String)> {
        order
            .iter()
            .filter_map(|id| {
                let kind = if self.model.history_states.contains_key(id) {
                    "history"
                } else {
                    let number = self.tables.state_id(id)?;
                    match self.tables.states[usize::from(number)].kind {
                        StateKind::Atomic | StateKind::Compound => return None,
                        StateKind::Parallel => "parallel",
                        StateKind::Final => "final",
                    }
                };
                Some((id.clone(), tla_string(kind)))
            })
            .collect()
    }

    fn parents(&self, order: &[String]) -> Vec<(String, String)> {
        order
            .iter()
            .filter_map(|id| {
                let parent = match self.model.history_states.get(id) {
                    Some(info) => info.parent.clone(),
                    None => self.model.states.get(id)?.parent.clone()?,
                };
                Some((id.clone(), tla_string(&parent)))
            })
            .collect()
    }

    fn history_types(&self) -> Vec<(String, String)> {
        self.tables
            .histories
            .iter()
            .filter(|row| row.deep)
            .map(|row| (row.id.clone(), tla_string("deep")))
            .collect()
    }

    /// `OnEntry` or `OnExit`: each state with a block of that kind, as the
    /// sequence of its blocks Appendix D runs one after another, its handlers
    /// in document order written as one block: no action the model translates
    /// can fail, so no handler stops before the next one runs, and one block
    /// does what the handlers one after another do.
    fn handlers(&mut self, order: &[String], handler: Handler) -> Vec<(String, String)> {
        let model = self.model;
        let kind = handler.element();
        let mut found = Vec::new();
        for id in order {
            let Some(state) = model.states.get(id) else {
                continue;
            };
            let blocks = match handler {
                Handler::Entry => &state.on_entry_blocks,
                Handler::Exit => &state.on_exit_blocks,
            };
            let actions: Vec<&Action> = blocks.iter().flatten().collect();
            if actions.is_empty() {
                continue;
            }
            let place = format!("the <{kind}> of state `{id}`");
            if let Some(name) = self.block(&place, format!("{kind} {id}"), &actions) {
                found.push((id.clone(), format!("<<{}>>", tla_string(&name))));
                let handled = match handler {
                    Handler::Entry => &mut self.values.on_entry,
                    Handler::Exit => &mut self.values.on_exit,
                };
                handled.insert(id.clone(), name);
            }
        }
        found
    }

    /// The rows of `DocTransitions`, in the tables' order.
    fn rows(&mut self) -> Vec<String> {
        let model = self.model;
        let tables = self.tables;
        let paths: BTreeMap<(String, usize), String> =
            crate::transition_records::transition_records(model)
                .into_iter()
                .map(|record| ((record.from, record.index), record.node_path))
                .collect();
        let target_ids = |row: &crate::document_tables::TransitionRow| -> Vec<String> {
            tables.targets[row.targets.range()]
                .iter()
                .map(|target| match target {
                    TargetRef::State(state) => tables.states[usize::from(*state)].id.clone(),
                    TargetRef::History(history) => {
                        tables.histories[usize::from(*history)].id.clone()
                    }
                })
                .collect()
        };
        let content_text = |content: &Option<String>| {
            content
                .as_deref()
                .map_or("NoContent".to_string(), tla_string)
        };
        let mut rows = Vec::new();
        for row in &tables.transitions {
            let target_list = target_ids(row);
            let quoted: Vec<String> = target_list.iter().map(|id| tla_string(id)).collect();
            let targets = format!("<<{}>>", quoted.join(", "));
            let source = row
                .source
                .map(|state| tables.states[usize::from(state)].id.clone());
            let value = |source: Option<String>, kind: RowKind, content: Option<String>| Row {
                source,
                kind,
                events: Vec::new(),
                cond: None,
                targets: target_list.clone(),
                internal: false,
                content,
            };
            match (row.origin, source) {
                (TransitionOrigin::Written { index_in_source }, Some(id)) => {
                    let index = usize::from(index_in_source);
                    let Some(transition) =
                        model.states.get(&id).and_then(|s| s.transitions.get(index))
                    else {
                        continue;
                    };
                    let path = paths
                        .get(&(id.clone(), index))
                        .cloned()
                        .unwrap_or_else(|| format!("states.{id}.transitions[{index}]"));
                    let place = format!("transition {index} of state `{id}`");
                    let events = self.descriptors(&place, &transition.event);
                    let cond = self.condition(&place, &transition.cond);
                    let actions: Vec<&Action> = transition.actions.iter().collect();
                    let content = self.block(&place, path, &actions);
                    let constructor = if row.internal {
                        "InternalTransition"
                    } else {
                        "Transition"
                    };
                    rows.push(format!(
                        "{constructor}({}, {events}, {}, {targets}, {})",
                        tla_string(&id),
                        cond.as_deref().map_or("NoCond".to_string(), tla_string),
                        content_text(&content)
                    ));
                    let written = Row {
                        events: descriptor_tokens(&transition.event),
                        cond,
                        internal: row.internal,
                        ..value(Some(id), RowKind::Transition, content)
                    };
                    self.values.rows.push(written);
                }
                (TransitionOrigin::Initial, Some(id)) => {
                    let place = format!("the <initial> of state `{id}`");
                    let actions: Vec<&Action> = model
                        .states
                        .get(&id)
                        .map(|state| state.initial_transition_actions.iter().collect())
                        .unwrap_or_default();
                    let content = self.block(&place, format!("initial {id}"), &actions);
                    rows.push(format!(
                        "Initial({}, {targets}, {})",
                        tla_string(&id),
                        content_text(&content)
                    ));
                    self.values
                        .rows
                        .push(value(Some(id), RowKind::Initial, content));
                }
                (TransitionOrigin::HistoryDefault(history), _) => {
                    let id = tables.histories[usize::from(history)].id.clone();
                    let place = format!("the default transition of <history> `{id}`");
                    let actions: Vec<&Action> = model
                        .history_states
                        .get(&id)
                        .map(|info| info.default_actions.iter().collect())
                        .unwrap_or_default();
                    let content = self.block(&place, format!("default {id}"), &actions);
                    rows.push(format!(
                        "HistoryDefault({}, {targets}, {})",
                        tla_string(&id),
                        content_text(&content)
                    ));
                    self.values
                        .rows
                        .push(value(Some(id), RowKind::Default, content));
                }
                (TransitionOrigin::Document, _) => {
                    rows.push(format!("Initial(Root, {targets}, NoContent)"));
                    self.values.rows.push(value(None, RowKind::Initial, None));
                }
                (TransitionOrigin::Written { .. } | TransitionOrigin::Initial, None) => {}
            }
        }
        rows
    }
}

/// What an expression reads, apart from its literals and its operators: the
/// names, calls, members and strings it holds, which each context of
/// translation answers for itself. A document's conditions read its data
/// ([`DataScope`]); a property's conditions read an observation
/// (`super::properties`).
pub(super) trait Scope {
    /// What a term of this scope reads ([`Term::Var`]).
    type Var;
    /// The identifier `name`.
    fn ident(&mut self, name: &str) -> Result<Typed<Self::Var>, String>;
    /// The call `callee(args)`.
    fn call(&mut self, callee: &Expr, args: &[Expr]) -> Result<Typed<Self::Var>, String>;
    /// The member `object.property`, or `object[index]` with `property`
    /// `None` where the index is computed.
    fn member(&mut self, object: &Expr, property: Option<&str>)
        -> Result<Typed<Self::Var>, String>;
    /// The string literal `text`.
    fn string(&mut self, text: &str) -> Result<Typed<Self::Var>, String>;
    /// The translation needs the integers below zero (`Integers`).
    fn needs_integers(&mut self);
}

/// `expr` as a term over `scope`, or why it has no translation: the integers
/// and the booleans with their operators, each name, call, member and string
/// as `scope` reads it.
pub(super) fn translate<S: Scope + ?Sized>(
    expr: &Expr,
    scope: &mut S,
) -> Result<Typed<S::Var>, String> {
    match &expr.kind {
        ExprKind::Number(spelling) => {
            let decimal = !spelling.is_empty()
                && spelling.bytes().all(|b| b.is_ascii_digit())
                && (spelling == "0" || !spelling.starts_with('0'));
            match spelling.parse::<u64>() {
                Ok(value) if decimal && value <= LARGEST_INTEGER => {
                    Ok(Typed::new(Term::Int(value), Ty::Int))
                }
                _ => Err(format!(
                    "`{spelling}` is no integer written in decimal up to {LARGEST_INTEGER}"
                )),
            }
        }
        ExprKind::Bool(value) => Ok(Typed::new(Term::Bool(*value), Ty::Bool)),
        ExprKind::Ident(name) => scope.ident(name),
        ExprKind::Unary { op, operand } => {
            let inner = translate(operand, scope)?;
            match (op, inner.ty) {
                (UnaryOp::Not, Ty::Bool) => {
                    Ok(Typed::new(Term::Not(Box::new(inner.term)), Ty::Bool))
                }
                (UnaryOp::Neg, Ty::Int) => {
                    scope.needs_integers();
                    Ok(Typed::new(Term::Negate(Box::new(inner.term)), Ty::Int))
                }
                (UnaryOp::Not, ty) | (UnaryOp::Neg, ty) => Err(format!(
                    "`{}` is applied to {}",
                    unary_spelling(*op),
                    ty.word()
                )),
                (UnaryOp::Pos | UnaryOp::BitNot | UnaryOp::TypeOf, _) => Err(format!(
                    "`{}`, which has no translation",
                    unary_spelling(*op)
                )),
            }
        }
        ExprKind::Binary { op, left, right } => {
            enum Operator {
                Compare(Comparison),
                Arithmetic(Arithmetic),
            }
            let operator = match op {
                BinOp::StrictEq | BinOp::LooseEq => Operator::Compare(Comparison::Equal),
                BinOp::StrictNeq | BinOp::LooseNeq => Operator::Compare(Comparison::NotEqual),
                BinOp::Lt => Operator::Compare(Comparison::Less),
                BinOp::Gt => Operator::Compare(Comparison::Greater),
                BinOp::LtEq => Operator::Compare(Comparison::LessOrEqual),
                BinOp::GtEq => Operator::Compare(Comparison::GreaterOrEqual),
                BinOp::Add => Operator::Arithmetic(Arithmetic::Add),
                BinOp::Sub => Operator::Arithmetic(Arithmetic::Subtract),
                BinOp::Mul => Operator::Arithmetic(Arithmetic::Multiply),
                BinOp::Div => return Err("`/`, which leaves the integers".to_string()),
                BinOp::Mod => {
                    return Err("`%`, whose sign TLA+ and ECMAScript take differently".to_string())
                }
                BinOp::BitAnd
                | BinOp::BitOr
                | BinOp::BitXor
                | BinOp::Shl
                | BinOp::Shr
                | BinOp::UShr => {
                    return Err("a bitwise operator, which has no translation".to_string())
                }
                BinOp::InstanceOf | BinOp::In => {
                    return Err("an operator on objects, which the model does not hold".to_string())
                }
            };
            let l = translate(left, scope)?;
            let r = translate(right, scope)?;
            let spelling = match &operator {
                Operator::Compare(op) => op.tla(),
                Operator::Arithmetic(op) => op.tla(),
            };
            let equality = matches!(
                operator,
                Operator::Compare(Comparison::Equal | Comparison::NotEqual)
            );
            if equality {
                if l.ty != r.ty {
                    return Err(format!(
                        "compares {} with {}, which ECMAScript converts",
                        l.ty.word(),
                        r.ty.word()
                    ));
                }
            } else if l.ty != Ty::Int || r.ty != Ty::Int {
                let other = if l.ty == Ty::Int { r.ty } else { l.ty };
                return Err(format!("`{spelling}` is applied to {}", other.word()));
            }
            let (left, right) = (Box::new(l.term), Box::new(r.term));
            Ok(match operator {
                Operator::Compare(op) => Typed::new(Term::Compare(op, left, right), Ty::Bool),
                Operator::Arithmetic(op) => {
                    if op == Arithmetic::Subtract {
                        scope.needs_integers();
                    }
                    Typed::new(Term::Arithmetic(op, left, right), Ty::Int)
                }
            })
        }
        ExprKind::Logical { op, left, right } => {
            let l = translate(left, scope)?;
            let r = translate(right, scope)?;
            if l.ty != Ty::Bool || r.ty != Ty::Bool {
                return Err(
                    "`&&` or `||` of a value that is no boolean, which ECMAScript answers \
                     with an operand"
                        .to_string(),
                );
            }
            let (left, right) = (Box::new(l.term), Box::new(r.term));
            Ok(Typed::new(
                match op {
                    LogicalOp::And => Term::And(left, right),
                    LogicalOp::Or => Term::Or(left, right),
                },
                Ty::Bool,
            ))
        }
        ExprKind::Str(text) => scope.string(text),
        ExprKind::Nullish => {
            Err("null or undefined, which the model's data do not hold".to_string())
        }
        ExprKind::Call { callee, args } => scope.call(callee, args),
        ExprKind::Member { object, property } => scope.member(object, Some(&property.text)),
        ExprKind::Index { object, .. } => scope.member(object, None),
        ExprKind::Conditional { .. } => {
            Err("a conditional expression, which has no translation".to_string())
        }
        ExprKind::This
        | ExprKind::Array(_)
        | ExprKind::Object(_)
        | ExprKind::New { .. }
        | ExprKind::Function { .. } => {
            Err("an object, an array or a function, which the model does not hold".to_string())
        }
        ExprKind::Update { .. } | ExprKind::Assign { .. } => {
            Err("an assignment inside an expression, which has no translation".to_string())
        }
    }
}

/// A document's data, as its conditions and its blocks read them: each
/// `<data>` by its name, and nothing else.
struct DataScope<'v> {
    /// Each `<data>`'s id and type, in document order.
    variables: &'v [(String, Ty)],
    /// Each input's id, whose read is refused by name ([`INPUT`]).
    inputs: &'v [String],
    /// Whether `_x.now_ms` is the turn's instant, as it is in a `sce-static`
    /// document, whose read is refused by name ([`INSTANT`]).
    instant: bool,
    /// Whether a name is read; a `<data>` value reads none.
    reads_data: bool,
    integers: bool,
}

impl Scope for DataScope<'_> {
    type Var = String;

    fn ident(&mut self, name: &str) -> Result<Typed, String> {
        if !self.reads_data {
            return Err(format!(
                "reads `{name}`, and a <data> value is written with literals alone"
            ));
        }
        match self.variables.iter().find(|(id, _)| id == name) {
            Some((_, ty)) => Ok(Typed::new(Term::Var(name.to_string()), *ty)),
            None if self.inputs.iter().any(|id| id == name) => {
                Err(format!("`{name}` is an input, {INPUT}"))
            }
            None => Err(format!("`{name}` is no <data> of the document")),
        }
    }

    fn call(&mut self, _callee: &Expr, _args: &[Expr]) -> Result<Typed, String> {
        Err("a call, In() among them, which has no translation".to_string())
    }

    fn member(&mut self, object: &Expr, property: Option<&str>) -> Result<Typed, String> {
        let (system, now) = crate::forge::expr::TURN_INSTANT_PARTS;
        if self.instant
            && property == Some(now)
            && matches!(&object.kind, ExprKind::Ident(name) if name == system)
        {
            return Err(format!(
                "`{}` is {INSTANT}",
                crate::forge::expr::TURN_INSTANT
            ));
        }
        Err("a member of an object, _event among them, which the model does not hold".to_string())
    }

    fn string(&mut self, _text: &str) -> Result<Typed, String> {
        Err("a string, which the model's data do not hold".to_string())
    }

    fn needs_integers(&mut self) {
        self.integers = true;
    }
}

/// An event's name as the sequence of its tokens, as Appendix D holds it.
pub(super) fn event_tokens(name: &str) -> Vec<String> {
    name.split('.').map(str::to_string).collect()
}

/// The descriptors of the written transitions of a module this generator
/// wrote, read back from its text: each descriptor of each row of
/// `DocTransitions`, as the sequence of tokens Appendix D's `NameMatch` reads
/// (`["*"]` for the wildcard). None where the text holds no such table.
pub(super) fn written_descriptors(module_text: &str) -> Option<Vec<Vec<String>>> {
    let head = format!("{DOCUMENT_PREFIX}Transitions == <<");
    let mut lines = module_text.lines().skip_while(|line| *line != head);
    lines.next()?;
    let mut found = Vec::new();
    for line in lines {
        if line == ">>" {
            return Some(found);
        }
        let row = line.trim_start();
        let Some(rest) = row
            .strip_prefix("Transition(")
            .or_else(|| row.strip_prefix("InternalTransition("))
        else {
            continue;
        };
        let Some(set) = descriptor_set(rest) else {
            continue;
        };
        if let Ok(super::tla_value::Value::Set(descriptors)) = super::tla_value::parse_value(set) {
            for descriptor in descriptors {
                if let super::tla_value::Value::Seq(tokens) = descriptor {
                    found.push(
                        tokens
                            .iter()
                            .filter_map(|token| match token {
                                super::tla_value::Value::Str(text) => Some(text.clone()),
                                _ => None,
                            })
                            .collect(),
                    );
                }
            }
        }
    }
    None
}

/// The names of the events a module this generator wrote holds in its table
/// of names, read back from its text: each tag of `DocEventTags` as the name
/// [`event_tag`] wrote it from (the empty name for `NoEvent`). None where the
/// text holds no such table, or a tag that is no event's.
pub(super) fn written_event_names(module_text: &str) -> Option<BTreeSet<String>> {
    let head = format!("{DOCUMENT_PREFIX}EventTags ==");
    let mut lines = module_text
        .lines()
        .skip_while(|line| !line.starts_with(&head));
    let mut written = lines.next()?[head.len()..].to_string();
    for line in lines {
        if written.trim_end().ends_with('}') {
            break;
        }
        written.push(' ');
        written.push_str(line.trim());
    }
    let super::tla_value::Value::Set(tags) = super::tla_value::parse_value(written.trim()).ok()?
    else {
        return None;
    };
    tags.iter()
        .map(|tag| match tag {
            super::tla_value::Value::Str(tag) => event_of_tag(tag),
            _ => None,
        })
        .collect()
}

/// The set of descriptors of a written row, `rest` being the row after its
/// constructor's `(`: past the source, a TLA+ string, up to the `}` that
/// closes the set, a `}` inside a token's string skipped.
fn descriptor_set(rest: &str) -> Option<&str> {
    let mut chars = rest.char_indices();
    if chars.next()?.1 != '"' {
        return None;
    }
    let mut escaped = false;
    let source_end = loop {
        let (at, c) = chars.next()?;
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => break at,
            _ => {}
        }
    };
    let after = &rest[source_end + 1..];
    let set = after.strip_prefix(", ")?;
    if !set.starts_with('{') {
        return None;
    }
    let mut quoted = false;
    let mut escaped = false;
    for (at, c) in set.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '}' if !quoted => return Some(&set[..=at]),
            _ => {}
        }
    }
    None
}

/// Whether one of `descriptors` selects the event named by `tokens`, as
/// Appendix D's `NameMatch` decides it: the wildcard, or a descriptor whose
/// tokens begin the name's.
pub(super) fn selects(descriptors: &[Vec<String>], tokens: &[String]) -> bool {
    descriptors.iter().any(|descriptor| {
        descriptor.as_slice() == ["*"]
            || (descriptor.len() <= tokens.len() && tokens[..descriptor.len()] == descriptor[..])
    })
}

/// The descriptors of a transition's `event` attribute as `NameMatch` reads
/// them, each a sequence of tokens: `["*"]` for one that matches every event,
/// else the tokens of its prefix, as [`EventDescriptor`] reduces it.
fn descriptor_tokens(attribute: &str) -> Vec<Vec<String>> {
    attribute
        .split_whitespace()
        .map(|token| match EventDescriptor::parse(token) {
            EventDescriptor::Any => vec!["*".to_string()],
            EventDescriptor::Prefix(prefix) => event_tokens(prefix),
        })
        .collect()
}

/// Why a state id has no place in the model, if it has none.
fn state_id_refusal(id: &str) -> Option<Construct> {
    if id.contains('.') {
        Some(Construct::DottedStateId(id.to_string()))
    } else if !id.chars().all(|c| (' '..='~').contains(&c)) {
        Some(Construct::Unspellable(id.to_string()))
    } else {
        None
    }
}

fn expression_refusal(text: &str, why: String) -> Construct {
    Construct::Expression {
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
        why,
    }
}

fn unary_spelling(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Neg => "-",
        UnaryOp::Pos => "+",
        UnaryOp::Not => "!",
        UnaryOp::BitNot => "~",
        UnaryOp::TypeOf => "typeof",
    }
}

/// Whether `name` is a TLA+ identifier no word of TLA+ takes: letters, digits
/// and underscores, at least one letter, and not the prefix of a fairness.
pub(super) fn is_tla_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && name.bytes().any(|b| b.is_ascii_alphabetic())
        && !name.starts_with("WF_")
        && !name.starts_with("SF_")
        && !TLA_WORDS.contains(&name)
}

/// `text` as a TLA+ string literal.
pub(crate) fn tla_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted
}

/// Where an element is written, for an order among elements; one with no
/// position comes after every one that has one.
fn position(location: Option<&SourceLocation>) -> (u32, u32) {
    location.map_or((u32::MAX, u32::MAX), |at| {
        (at.line.unwrap_or(u32::MAX), at.col.unwrap_or(u32::MAX))
    })
}

/// `open`, the items separated by commas and wrapped before the 80th column,
/// and `close`.
pub(super) fn wrapped(open: &str, items: &[String], close: &str) -> String {
    let indent = " ".repeat(open.len());
    let mut text = open.to_string();
    let mut width = open.len();
    for (at, item) in items.iter().enumerate() {
        let piece = if at + 1 == items.len() {
            format!("{item}{close}")
        } else {
            format!("{item},")
        };
        if at > 0 {
            if width + 1 + piece.len() > 79 {
                text.push('\n');
                text.push_str(&indent);
                width = indent.len();
            } else {
                text.push(' ');
                width += 1;
            }
        }
        text.push_str(&piece);
        width += piece.len();
    }
    if items.is_empty() {
        text.push_str(close);
    }
    text
}

/// A function over `domain` whose value at each key of `entries` is the
/// value given there, and `default` everywhere else: the keys of one value
/// grouped in one arm, the arms in the order their values first appear.
fn function(bound: &str, domain: &str, entries: &[(String, String)], default: &str) -> String {
    let mut arms: Vec<(String, Vec<String>)> = Vec::new();
    for (key, value) in entries {
        if value == default {
            continue;
        }
        match arms.iter_mut().find(|(known, _)| known == value) {
            Some((_, keys)) => keys.push(tla_string(key)),
            None => arms.push((value.clone(), vec![tla_string(key)])),
        }
    }
    if arms.is_empty() {
        return format!("[{bound} \\in {domain} |-> {default}]");
    }
    let mut text = format!("[{bound} \\in {domain} |->\n");
    for (at, (value, keys)) in arms.iter().enumerate() {
        let test = match keys.as_slice() {
            [only] => format!("{bound} = {only}"),
            _ => format!("{bound} \\in {{{}}}", keys.join(", ")),
        };
        let lead = if at == 0 { "    CASE " } else { "      [] " };
        text.push_str(&format!("{lead}{test} -> {value}\n"));
    }
    text.push_str(&format!("      [] OTHER -> {default}]"));
    text
}

/// The arms of a `CASE` of an operator's body, each `(test, value)`, on lines
/// of their own after the definition's head.
fn case_text(arms: &[(String, String)]) -> String {
    let mut text = String::new();
    for (at, (test, value)) in arms.iter().enumerate() {
        let lead = if at == 0 {
            "\n    CASE "
        } else {
            "\n      [] "
        };
        text.push_str(&format!("{lead}{test} -> {value}"));
    }
    text
}

/// The constants of Appendix D a document's module gives by a table, or by
/// the structure it derives from its tables (`Structure`), each with the
/// name of the definition that gives it, after the prefix, and its type.
/// Each instance of Appendix D in the module substitutes each by its
/// definition (`Kind <- DocKind`): TLC evaluates a definition of no
/// argument and no variable once, where a definition a configuration gives a
/// constant by (`Kind <- DocKind` in a `.cfg`) is evaluated again wherever
/// it is read. Apalache reads the flat module, which reads no table.
pub(super) const TABLES: [(&str, &str, &str); 14] = [
    ("States", "States", "Set(Str)"),
    ("Kind", "Kind", "Str -> Str"),
    ("Parent", "Parent", "Str -> Str"),
    ("DocumentOrder", "Order", "Seq(Str)"),
    ("HistoryType", "HistoryType", "Str -> Str"),
    ("Transitions", "Transitions", "Seq($row)"),
    ("OnEntry", "OnEntry", "Str -> Seq(Str)"),
    ("OnExit", "OnExit", "Str -> Seq(Str)"),
    ("Data0", "Data0", "$data"),
    ("BindData", "BindData", "Str"),
    ("EventName", "EventName", "Str -> Seq(Str)"),
    ("NoEvent", "NoEvent", "$event"),
    ("Done", "Done", "Str -> $event"),
    ("Structure", "Structure", "$structure"),
];

/// The operators of Appendix D a document's module gives by its own, each
/// with the name of the definition that gives it, after the prefix: an
/// operator is no constant a configuration gives, so each instance
/// substitutes it.
pub(super) const OPERATORS: [(&str, &str); 2] = [("Guard", "Guard"), ("Execute", "Execute")];

/// Each operator of Appendix D, as a substitution of an instance of it:
/// `Guard <- DocGuard` under the prefix `Doc`.
pub(super) fn operator_substitutions(prefix: &str) -> Vec<String> {
    OPERATORS
        .iter()
        .map(|(operator, definition)| format!("{operator} <- {prefix}{definition}"))
        .collect()
}

/// Each table of Appendix D as a configuration gives it to a document's
/// module, by the module's definition: `Kind <- DocKind` under the prefix
/// `Doc`.
pub(super) fn table_assignments(prefix: &str) -> Vec<String> {
    TABLES
        .iter()
        .map(|(constant, definition, _)| format!("{constant} <- {prefix}{definition}"))
        .collect()
}

/// Each table and operator of Appendix D as a substitution of an instance
/// of it, for a module that writes the tables as definitions of its own
/// beside the document's (an observer): `States <- Obs1States` under the
/// prefix `Obs1`.
pub(super) fn table_substitutions(prefix: &str) -> Vec<String> {
    let mut substitutions = table_assignments(prefix);
    substitutions.extend(operator_substitutions(prefix));
    substitutions
}

/// The substitutions of an instance, one a line and separated by commas.
pub(super) fn push_substitutions(text: &mut String, substitutions: &[String]) {
    let last = substitutions.len().saturating_sub(1);
    for (at, substitution) in substitutions.iter().enumerate() {
        let comma = if at == last { "" } else { "," };
        text.push_str(&format!("    {substitution}{comma}\n"));
    }
}

/// The instance of Appendix D a document's module checks its flat module's
/// steps against, and the prefix of the operators it gives it.
pub(super) const REFERENCE: &str = "Ref";

/// The substitutions of each instance of Appendix D in a document's module:
/// each table by the module's definition (`Kind <- DocKind`), each operator
/// by the reference's (`Guard <- RefGuard`), which reads the configuration
/// as the set Appendix D holds, and each queue by the sequence the flat
/// module's record of slots holds (`externalQueue <- QueueSeq(externalQueue)`).
/// The configuration and the history values are substituted by name: the
/// flat module defines `configuration` and `historyValue` from its records.
fn reference_substitutions() -> Vec<String> {
    let mut substitutions = table_assignments(DOCUMENT_PREFIX);
    substitutions.extend(operator_substitutions(REFERENCE));
    substitutions.extend(
        document_flat::QUEUES
            .iter()
            .map(|(variable, sequence)| format!("{variable} <- {sequence}({variable})")),
    );
    substitutions
}

/// Appendix D's `Guard` and `Execute` over the document's, which read the
/// configuration as the flat module holds it.
const REFERENCE_OPERATORS: &str = "\\* Appendix D's Guard and Execute, which read the configuration as a set,
\\* over the document's, which read it as the record the flat module holds.
\\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, ConfRecord(conf))

\\* @type: (Str, $data, $event, Set(Str)) => {data: $data, raise: Seq($event), send: Seq($event), delay: Seq($event), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf) ==
    DocExecute(block, data, event, ConfRecord(conf))

";

/// What a document's module checks of its flat module at every state a run
/// reaches: each step's guard, its result where the guard holds, the cut,
/// and the predicates of the state are the reference's, the flat module's
/// lifted from the records it holds to the sets and the sequences Appendix D
/// holds. The flat module is Appendix D evaluated over the tables ahead of
/// the checker (Jones, Gomard and Sestoft 1993); this is the validation of
/// that translation (Pnueli, Siegel and Singerman, TACAS 1998).
const AGREEMENT: &str =
    "\\* A machine and a step's result of the flat module as AppendixD.tla holds
\\* them: the configuration and the history values as the sets their records
\\* stand for, and each queue as the sequence its slots hold.
LiftMachine(m) ==
    [m EXCEPT !.conf = ConfSet(m.conf),
              !.hist = HistSets(m.hist),
              !.intq = QueueSeq(m.intq),
              !.extq = QueueSeq(m.extq),
              !.delayed = DelayedSeq(m.delayed)]

LiftResult(r) == [r EXCEPT !.m = LiftMachine(r.m)]

\\* Each step of the flat module is the reference's: the same guards, the same
\\* results where a guard holds, the same cut, and the same predicates of the
\\* state (translation validation: Pnueli, Siegel and Singerman, TACAS 1998).
Agrees ==
    /\\ CanStart = Ref!CanStart
    /\\ CanEventless = Ref!CanEventless
    /\\ CanInternal = Ref!CanInternal
    /\\ CanExternal = Ref!CanExternal
    /\\ CanStop = Ref!CanStop
    /\\ CutHere = Ref!CutHere
    /\\ CanStart => LiftResult(StartResult) = Ref!StartResult
    /\\ CanEventless => LiftResult(EventlessResult) = Ref!EventlessResult
    /\\ CanInternal => LiftResult(InternalResult) = Ref!InternalResult
    /\\ CanExternal => LiftResult(ExternalResult) = Ref!ExternalResult
    /\\ CanStop => LiftResult(StopResult) = Ref!StopResult
    /\\ CanStop => StopOutcome = Ref!StopOutcome
    /\\ Settled = Ref!Settled
    /\\ MacrostepDone(Machine) = Ref!MacrostepDone(Ref!Machine)
    /\\ StepEnabled = Ref!StepEnabled
    /\\ LegalConfiguration = Ref!LegalConfiguration
    /\\ ChildrenExitFirst = Ref!ChildrenExitFirst
    /\\ ParentsEnterFirst = Ref!ParentsEnterFirst

\\* The flat module's behaviours are Appendix D's with every part in, and it
\\* agrees with the reference at every state. Agrees is a predicate of the
\\* state alone, so []Agrees is Agrees /\\ [][Agrees']_vars: a step that leaves
\\* vars as they are keeps it, and every other step reaches a state where it
\\* holds. It is written as the predicate of every state because TLC
\\* evaluates a primed expression without the cache its unprimed evaluation
\\* fills, so Agrees' would run the reference's folds again at every step:
\\* the reason AppendixD.tla's LiveSpec reads StepEnabled and not ENABLED.
Refines == Promise!Spec /\\ []Agrees
";

/// `name` as the rest of a variant's tag: each ASCII letter and digit as
/// itself, `_` as `__`, and every other byte as `_` and its two lowercase
/// hexadecimal digits. No two names are written alike, and what is written is
/// an identifier's tail.
fn tag_text(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for byte in name.bytes() {
        match byte {
            b'_' => text.push_str("__"),
            _ if byte.is_ascii_alphanumeric() => text.push(char::from(byte)),
            _ => text.push_str(&format!("_{byte:02x}")),
        }
    }
    text
}

/// The tag of the variant of the event `name` (docs/adr/0156, D17):
/// `Ev_session_2eopen` for `session.open`, and `Ev_` for the event of no
/// name, Appendix D's `NoEvent`.
pub(super) fn event_tag(name: &str) -> String {
    format!("{EVENT_TAG}{}", tag_text(name))
}

/// The tag of the variant of a call of the host's operation `name`.
pub(super) fn call_tag(name: &str) -> String {
    format!("{CALL_TAG}{}", tag_text(name))
}

/// The event whose variant `tag` is, read back as [`event_tag`] writes it;
/// none for a tag that is no event's, the empty name for `NoEvent`.
pub(super) fn event_of_tag(tag: &str) -> Option<String> {
    untagged(tag.strip_prefix(EVENT_TAG)?)
}

/// What a record field of the flat module's configuration and of each of its
/// history values begins with (docs/adr/0156, D17).
const STATE_FIELD: &str = "s_";

/// The field of the record the flat module holds the configuration as that
/// stands for the state `id`: `s_` and the id written as a tag's rest
/// ([`tag_text`]), `s_s0` for `s0` and `s_p0_2ds1` for `p0-s1`. Every id
/// has one, no two ids share one, and each is an identifier of TLA+ and of
/// Apalache that no word of either takes, so no id is refused for it.
pub(super) fn state_field(id: &str) -> String {
    format!("{STATE_FIELD}{}", tag_text(id))
}

/// The id of the state whose field `field` is, read back as
/// [`state_field`] writes it; none for a field that is no state's.
pub(super) fn state_of_field(field: &str) -> Option<String> {
    untagged(field.strip_prefix(STATE_FIELD)?)
}

/// The name a tag's rest is, read back as [`tag_text`] writes it; none for
/// a text it does not write.
fn untagged(rest: &str) -> Option<String> {
    let rest = rest.as_bytes();
    let mut bytes = Vec::with_capacity(rest.len());
    let mut at = 0;
    while at < rest.len() {
        match rest[at] {
            b'_' if rest.get(at + 1) == Some(&b'_') => {
                bytes.push(b'_');
                at += 2;
            }
            b'_' => {
                let digits = std::str::from_utf8(rest.get(at + 1..at + 3)?).ok()?;
                if !digits
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                {
                    return None;
                }
                bytes.push(u8::from_str_radix(digits, 16).ok()?);
                at += 3;
            }
            byte if byte.is_ascii_alphanumeric() => {
                bytes.push(byte);
                at += 1;
            }
            _ => return None,
        }
    }
    String::from_utf8(bytes).ok()
}

/// An event as a model writes its value: the variant of its tag, carrying no
/// data (`Variant("Ev_session_2eopen", UNIT)` for `session.open`). The one
/// printer of an event's value, which a module this generator writes and a
/// module a judge writes beside it both use.
pub(super) fn event_value(name: &str) -> String {
    format!("Variant({}, UNIT)", tla_string(&event_tag(name)))
}

/// An event as TLC prints its value in a state: the function of its one tag,
/// a record (`[Ev_session_2eopen |-> "U_OF_UNIT"]`).
pub(super) fn event_state(name: &str) -> super::tla_value::Value {
    let tag = event_tag(name);
    super::tla_value::Value::record([(tag.as_str(), super::tla_value::Value::string(UNIT_VALUE))])
}

/// A call of the host's operation `name` as a model writes it.
fn call_value(name: &str) -> String {
    format!("Variant({}, UNIT)", tla_string(&call_tag(name)))
}

/// An event's name as the sequence of its tokens, each a TLA+ string
/// (`<<"session", "open">>` for `session.open`): what the table of names
/// gives, and a descriptor of a transition is written as.
pub(super) fn tokens_value(name: &str) -> String {
    let tokens: Vec<String> = name.split('.').map(tla_string).collect();
    format!("<<{}>>", tokens.join(", "))
}

/// The done event of the state `id`, as Appendix D's enterStates raises it.
pub(super) fn done_event(id: &str) -> String {
    format!("done.state.{id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` parsed and analysed, as `sce-codegen model` receives a document.
    fn model_of(text: &str) -> SCXMLModel {
        let mut model = SCXMLParser::new().parse_string(text, "doc").expect("parse");
        crate::analyzer::analyze(&mut model, "");
        model
    }

    /// The document's module and its flat module, the document's first: the
    /// text a test reads what either module writes in.
    fn written(text: &str, options: Options<'_>) -> String {
        let model = write(&model_of(text), "doc.scxml", options).expect("a model");
        format!("{}{}", model.text, model.flat)
    }

    /// The document's model, its two modules apart.
    fn modelled(text: &str) -> DocumentModel {
        write(&model_of(text), "doc.scxml", Options::default()).expect("a model")
    }

    fn refusals(text: &str, options: Options<'_>) -> Vec<String> {
        match write(&model_of(text), "doc.scxml", options) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        }
    }

    const HISTORY: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="s012">
        <datamodel><data id="Var1" expr="0"/></datamodel>
        <state id="s0" initial="s01">
            <onentry><assign location="Var1" expr="Var1 + 1"/></onentry>
            <transition event="entering.s012" cond="Var1 == 1" target="s1">
                <send event="timeout" delay="2s"/>
            </transition>
            <transition event="timeout" target="fail"/>
            <state id="s01" initial="s011">
                <state id="s011"><onentry><raise event="entering.s011"/></onentry></state>
                <state id="s012"><onentry><raise event="entering.s012"/></onentry></state>
            </state>
            <history type="deep" id="h"><transition target="s012"/></history>
        </state>
        <state id="s1"><transition target="h"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// Turns red if the rows leave the code's numbering
    /// (`DocumentTables::of`): the written transitions first, by state, then
    /// each compound state's initial transition, each history's default, and
    /// the document's own initial transition last.
    #[test]
    fn the_rows_are_numbered_as_the_code_numbers_them() {
        let text = written(HISTORY, Options::default());
        let rows = [
            r#"    Transition("s0", {<<"entering", "s012">>}, "Var1 == 1", <<"s1">>, "states.s0.transitions[0]"),"#,
            r#"    Transition("s0", {<<"timeout">>}, NoCond, <<"fail">>, NoContent),"#,
            r#"    Transition("s1", {}, NoCond, <<"h">>, NoContent),"#,
            r#"    Initial("s0", <<"s01">>, NoContent),"#,
            r#"    Initial("s01", <<"s011">>, NoContent),"#,
            r#"    HistoryDefault("h", <<"s012">>, NoContent),"#,
            r#"    Initial(Root, <<"s012">>, NoContent)"#,
        ]
        .join("\n");
        assert!(
            text.contains(&format!("DocTransitions == <<\n{rows}\n>>")),
            "{text}"
        );
    }

    /// Turns red if a <history> is placed by its parent alone rather than
    /// where it is written among its parent's children (`visit`).
    #[test]
    fn a_history_stands_in_document_order_where_it_is_written() {
        let text = written(HISTORY, Options::default());
        assert!(
            text.contains(
                r#"DocOrder == <<"s0", "s01", "s011", "s012", "h", "s1", "pass", "fail">>"#
            ),
            "{text}"
        );
    }

    /// Turns red if a kind, a parent or a history's type is written for the
    /// wrong states, or the default of a function is lost.
    #[test]
    fn kinds_parents_and_history_types_are_functions_of_the_tree() {
        let text = written(HISTORY, Options::default());
        assert!(
            text.contains(
                "DocKind == [s \\in DocStates |->\n    CASE s = \"h\" -> \"history\"\n      [] s \\in {\"pass\", \"fail\"} -> \"final\"\n      [] OTHER -> \"state\"]"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "DocParent == [s \\in DocStates |->\n    CASE s \\in {\"s01\", \"h\"} -> \"s0\"\n      [] s \\in {\"s011\", \"s012\"} -> \"s01\"\n      [] OTHER -> Root]"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "DocHistoryType == [h \\in {\"h\"} |->\n    CASE h = \"h\" -> \"deep\"\n      [] OTHER -> \"shallow\"]"
            ),
            "{text}"
        );
    }

    /// Turns red if a condition, an assignment, a raise or a delayed send is
    /// translated otherwise than Appendix D's `Guard` and `Execute` read them.
    #[test]
    fn conditions_and_blocks_are_operators_over_the_data() {
        let text = written(HISTORY, Options::default());
        for expected in [
            "DocData0 == [Var1 |-> 0]",
            "DocGuard(cond, data, event, conf) ==\n    CASE cond = \"Var1 == 1\" -> Holds(data.Var1 = 1)\n",
            "\n      [] OTHER -> Holds(FALSE)\n",
            "block = \"states.s0.transitions[0]\" -> Effect(data, <<>>, <<>>, <<Variant(\"Ev_timeout\", UNIT)>>, <<>>)",
            "block = \"onentry s0\" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)",
            "block = \"onentry s011\" -> Effect(data, <<Variant(\"Ev_entering_2es011\", UNIT)>>, <<>>, <<>>, <<>>)",
            "\n      [] OTHER -> Unchanged(data)\n",
            "DocOnEntry == [s \\in DocStates |->\n    CASE s = \"s0\" -> <<\"onentry s0\">>\n",
            "DocOnExit == [s \\in DocStates |-> <<>>]",
            "DocBindData == NoContent\n",
            "EXTENDS DocumentTables, Effects\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    const PARALLEL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="p">
        <datamodel><data id="n" expr="0"/><data id="ok" expr="true"/></datamodel>
        <parallel id="p">
            <state id="a" initial="a1">
                <transition event="go" type="internal" target="a2">
                    <assign location="n" expr="n - 1"/>
                    <assign location="ok" expr="n &lt; 0 &amp;&amp; !ok"/>
                </transition>
                <state id="a1"/>
                <state id="a2"/>
            </state>
            <state id="b">
                <transition event="done.state.a error.*" cond="ok || n == 0" target="end"/>
            </state>
        </parallel>
        <final id="end"/>
    </scxml>"#;

    /// Turns red if an internal transition is written as an external one, a
    /// descriptor's wildcard is kept, or assignments stop reading the
    /// datamodel the one before them left.
    #[test]
    fn assignments_are_threaded_and_internal_transitions_kept() {
        let text = written(PARALLEL, Options::default());
        for expected in [
            "EXTENDS DocumentTables, Effects\n",
            "@typeAlias: data = {n: Int, ok: Bool};",
            "DocData0 == [n |-> 0, ok |-> TRUE]",
            r#"    InternalTransition("a", {<<"go">>}, NoCond, <<"a2">>, "states.a.transitions[0]"),"#,
            r#"    Transition("b", {<<"done", "state", "a">>, <<"error">>}, "ok || n == 0", <<"end">>, NoContent),"#,
            "CASE cond = \"ok || n == 0\" -> Holds(data.ok \\/ (data.n = 0))",
            "(LET DocAssigned1 == [data EXCEPT !.n = data.n - 1]\n",
            "DocAssigned2 == [DocAssigned1 EXCEPT !.ok = ((DocAssigned1.n < 0) /\\ (~DocAssigned1.ok))]\n",
            "IN Effect(DocAssigned2, <<>>, <<>>, <<>>, <<>>))",
            "CASE s = \"p\" -> \"parallel\"",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// Turns red if a construct with no translation is translated in part,
    /// dropped in silence, or refused alone while the others go unnamed.
    #[test]
    fn every_construct_without_a_translation_is_refused_by_name() {
        let found = refusals(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" initial="a">
                <datamodel>
                    <data id="x"/>
                    <data id="k" expr="1"/>
                    <data id="r" expr="1.5"/>
                </datamodel>
                <state id="a">
                    <onentry><log expr="1"/></onentry>
                    <transition event="e" cond="In('a')" target="b">
                        <send event="s" target="#_internal"/>
                    </transition>
                    <transition event="f" cond="'yes'" target="b">
                        <assign location="k" expr="true"/>
                    </transition>
                </state>
                <final id="b"/>
            </scxml>"##,
            Options::default(),
        )
        .join("\n");
        for expected in [
            "the <data> `x`: a <data> with no value",
            "the <data> `r`: `1.5`: `1.5` is no integer written in decimal",
            "the <onentry> of state `a`: <log>, which has no translation",
            "transition 0 of state `a`: `In('a')`: a call, In() among them",
            "transition 0 of state `a`: a <send> with a target",
            "transition 1 of state `a`: `'yes'`: a string",
            "transition 1 of state `a`: `true`: assigns a boolean to k, which is an integer",
        ] {
            assert!(found.contains(expected), "missing {expected:?} in\n{found}");
        }
    }

    const NESTED_DATA: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="ecmascript" initial="s0">
        <datamodel><data id="a" expr="1"/></datamodel>
        <state id="s0">
            <datamodel><data id="c" expr="3"/></datamodel>
            <transition event="go" cond="b == 2" target="s1"><assign location="c" expr="a + b"/></transition>
        </state>
        <state id="s1">
            <datamodel><data id="b" expr="2"/></datamodel>
        </state>
    </scxml>"#;

    /// docs/adr/0156, D17: every `<data>` of every `<datamodel>` is bound when
    /// the session starts, in document order, the root's first, so a state's
    /// variable is a field of the one datamodel from the first step and is
    /// read anywhere. Turns red if a state's `<datamodel>` is refused
    /// (`Construct::StateDatamodel` as a whole), dropped, or bound out of
    /// document order (`Writer::declared`).
    #[test]
    fn a_states_datamodel_is_bound_with_the_roots_in_document_order() {
        let text = written(NESTED_DATA, Options::default());
        for expected in [
            "@typeAlias: data = {a: Int, c: Int, b: Int};",
            "DocData0 == [a |-> 1, c |-> 3, b |-> 2]",
            "CASE cond = \"b == 2\" -> Holds(data.b = 2)",
            "Effect([data EXCEPT !.c = data.a + data.b], <<>>, <<>>, <<>>, <<>>)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: an id declared by two `<data>` has no one field of
    /// the datamodel, and is refused by name where it is declared again.
    /// Turns red if the second declaration is dropped in silence or bound as
    /// the first's (`Writer::bound`).
    #[test]
    fn an_id_declared_by_two_datamodels_is_refused_by_name() {
        let mut model = model_of(NESTED_DATA);
        let again = model.variables[0].clone();
        model
            .states
            .get_mut("s1")
            .expect("the state s1")
            .datamodel
            .push(again);
        let found = match write(&model, "doc.scxml", Options::default()) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the id refused, got {other:?}"),
        };
        assert_eq!(
            found,
            [format!(
                "the <data> `a`: {}",
                Construct::StateDatamodel("a".to_string())
            )]
        );
    }

    /// docs/adr/0156, D17: each refusal of D17's table joins the closed list
    /// with a message of its own. Turns red if one is written as another's, or
    /// loses the record that lifts it.
    #[test]
    fn each_refusal_of_d17_names_its_construct() {
        for (construct, expected) in [
            (
                Construct::StateDatamodel("n".to_string()),
                "the id `n` is declared by two <data>, and the model binds every <data> of \
                 every <datamodel> as a field of one datamodel",
            ),
            (
                Construct::Real,
                "a float32 or float64 value or operation: neither checker holds a binary \
                 floating number (docs/adr/0156, D17)",
            ),
            (
                Construct::Decimal,
                "a decimal, which no translation writes before docs/adr/0162's own step",
            ),
            (
                Construct::View("v".to_string()),
                "`v` holds the value of a view, which no translation writes before \
                 docs/adr/0151's own step",
            ),
            (
                Construct::HostAnswer("r".to_string()),
                "the host-run <invoke> `r` completes with data the exploration does not name \
                 (docs/adr/0156, D17)",
            ),
        ] {
            assert_eq!(construct.to_string(), expected);
        }
    }

    /// docs/adr/0185, D9: a print is refused as the text codec it is, beside
    /// the data model the model refuses whole. Turns red if it is refused as an
    /// element with no translation, or dropped in silence.
    #[test]
    fn a_print_is_refused_by_name_by_the_model_generator() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel><data id="out" sce:type="string[64]" expr="''"/></datamodel>
                <state id="a">
                    <onentry><sce:print expr="out" schema="Answer" location="out"/></onentry>
                </state>
            </scxml>"#,
            Options::default(),
        );
        let expected = format!("the <onentry> of state `a`: {}", Construct::TextCodec);
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
        assert!(
            !found.iter().any(|refusal| refusal.contains("<sce_print>")),
            "{found:#?}"
        );
    }

    /// Turns red if late binding is modelled as the early binding the model
    /// runs.
    #[test]
    fn late_binding_is_refused() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" binding="late" initial="a">
                <final id="a"/>
            </scxml>"#,
            Options::default(),
        );
        assert!(
            found.iter().any(|r| r.contains("late binding")),
            "{found:?}"
        );
    }

    const BARE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" initial="a">
        <state id="a"><transition event="go" target="pass"/></state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// Turns red if a document with no data, condition or block is given
    /// operators TLC cannot read (a `CASE` with no arm, a record with no field).
    #[test]
    fn a_document_without_data_or_content_has_total_operators() {
        let text = written(BARE, Options::default());
        for expected in [
            "DocData0 == [v \\in {} |-> 0]",
            "DocGuard(cond, data, event, conf) == Holds(FALSE)",
            "DocExecute(block, data, event, conf) == Unchanged(data)",
            "DocHistoryType == [h \\in {} |-> \"shallow\"]",
            "@typeAlias: data = Str -> Int;",
            "@typeAlias: call =\n          Str;",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// An event is raised under a name longer than every descriptor that
    /// matches it, and one a descriptor of the document names only as the
    /// wildcard matches.
    const PREFIXED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
            datamodel="null" initial="s1">
        <state id="s1">
            <onentry><raise event="request.new"/></onentry>
            <transition event="request" target="s2"/>
        </state>
        <state id="s2">
            <onentry><raise event="other.thing"/></onentry>
            <transition event="request.*" target="fail"/>
            <transition event="*" target="pass"/>
        </state>
        <final id="pass"/>
        <final id="fail"/>
    </scxml>"#;

    /// The model holds an event by its whole name, the name a run trace's step
    /// names it by, and a transition by the descriptors that select it, which
    /// AppendixD's `NameMatch` matches token by token as a prefix of the name,
    /// or as the wildcard. So a run that takes `request.new` on `request` is
    /// judged against the event taken, and no step's name is compared with a
    /// descriptor. Turns red if a raised name is cut to the descriptor that
    /// matches it, a descriptor's trailing `.*` is kept, or the wildcard is
    /// written as a name.
    #[test]
    fn an_event_keeps_its_whole_name_and_a_descriptor_its_prefix() {
        let text = written(PREFIXED, Options::default());
        for expected in [
            r#"    Transition("s1", {<<"request">>}, NoCond, <<"s2">>, NoContent),"#,
            r#"    Transition("s2", {<<"request">>}, NoCond, <<"fail">>, NoContent),"#,
            r#"    Transition("s2", {<<"*">>}, NoCond, <<"pass">>, NoContent),"#,
            r#"block = "onentry s1" -> Effect(data, <<Variant("Ev_request_2enew", UNIT)>>, <<>>, <<>>, <<>>)"#,
            r#"block = "onentry s2" -> Effect(data, <<Variant("Ev_other_2ething", UNIT)>>, <<>>, <<>>, <<>>)"#,
            r#"CASE t = "Ev_done_2estate_2efail" -> <<"done", "state", "fail">>"#,
            r#"[] t = "Ev_request_2enew" -> <<"request", "new">>"#,
            r#"[] t = "Ev_request" -> <<"request">>"#,
        ] {
            assert!(
                text.contains(expected),
                "missing {expected:?} in
{text}"
            );
        }
    }

    /// Turns red if the W3C verdict is written unasked, not written when
    /// asked, or asked of a document with no final state it names.
    #[test]
    fn the_w3c_verdict_is_written_only_when_asked_and_only_of_its_finals() {
        let verdict = Options {
            w3c_verdict: true,
            ..Options::default()
        };
        let asked = written(BARE, verdict);
        assert!(
            asked.contains(
                "NeverFails == outcome # \"fail\"\nPasses == <>(outcome = \"pass\")\n===="
            ),
            "{asked}"
        );
        assert!(!written(BARE, Options::default()).contains("NeverFails"));
        let found = refusals(&BARE.replace("<final id=\"fail\"/>", ""), verdict);
        assert_eq!(
            found,
            ["the document: the W3C verdict, and the document has no top-level <final id=\"fail\">"]
        );
    }

    /// Turns red if the promise every model makes stops being Appendix D with
    /// every part in over the module's tables and the reference's operators,
    /// or the refinement it is checked by stops asking that the flat module
    /// agrees with the reference at every state.
    #[test]
    fn every_model_promises_appendix_d_with_every_part_in() {
        let model = modelled(BARE);
        let text = &model.text;
        let mut promise = "Promise == INSTANCE AppendixD WITH\n".to_string();
        for (constant, definition, _) in TABLES {
            promise.push_str(&format!("    {constant} <- Doc{definition},\n"));
        }
        for (operator, definition) in OPERATORS {
            promise.push_str(&format!("    {operator} <- Ref{definition},\n"));
        }
        for (variable, sequence) in document_flat::QUEUES {
            promise.push_str(&format!("    {variable} <- {sequence}({variable}),\n"));
        }
        for part in PARTS {
            promise.push_str(&format!("    {part} <- TRUE,\n"));
        }
        promise.push_str(
            "    BoundInBytes <- TRUE,\n    AdditionChecked <- TRUE,\n    TruncatedQuotient <- TRUE,\n    \
             PutInPlace <- TRUE,\n    WalkInPutOrder <- TRUE,\n    FailureEndsBlock <- TRUE\n",
        );
        assert!(text.contains(&promise), "{text}");
        assert!(
            text.contains("\nRefines == Promise!Spec /\\ []Agrees\n"),
            "{text}"
        );
        assert!(text.starts_with("---- MODULE doc ----\n"), "{text}");
        assert!(text.ends_with("====\n"), "{text}");
    }

    /// Turns red if a module is named what TLA+ cannot read as a module's name
    /// or what TLC finds before it.
    #[test]
    fn a_module_is_named_by_a_tla_identifier_of_its_own() {
        assert!(is_tla_identifier("W3CTest388"));
        assert!(is_tla_identifier("test_388"));
        for name in ["test-388", "388", "IF", "WF_x", "", "Var\u{e9}"] {
            assert!(!is_tla_identifier(name), "{name:?}");
        }
        let named = Options {
            module: Some("Naturals"),
            ..Options::default()
        };
        assert!(refusals(BARE, named)
            .iter()
            .any(|r| r.starts_with("the module: `Naturals`")));
        let renamed = Options {
            module: Some("W3CTestBare"),
            ..Options::default()
        };
        assert!(written(BARE, renamed).starts_with("---- MODULE W3CTestBare ----\n"));
    }

    /// Turns red if a state id Appendix D would split into tokens, or one a
    /// TLA+ string cannot hold, is let through.
    #[test]
    fn a_state_id_is_one_token_of_printable_ascii() {
        assert_eq!(
            state_id_refusal("a.b"),
            Some(Construct::DottedStateId("a.b".to_string()))
        );
        assert_eq!(
            state_id_refusal("caf\u{e9}"),
            Some(Construct::Unspellable("caf\u{e9}".to_string()))
        );
        assert_eq!(state_id_refusal("s0"), None);
        assert_eq!(tla_string(r#"a"b\c"#), r#""a\"b\\c""#);
    }

    /// Turns red if a long list runs past the 80th column.
    #[test]
    fn a_long_list_is_wrapped_before_the_80th_column() {
        let items: Vec<String> = (0..30).map(|i| tla_string(&format!("state{i}"))).collect();
        let text = wrapped("DocStates == {", &items, "}");
        assert!(text.lines().count() > 1, "{text}");
        assert!(text.lines().all(|line| line.len() < 80), "{text}");
        assert!(text.ends_with("\"state29\"}"), "{text}");
    }

    /// Turns red if an observer's tables are written under another prefix
    /// than the one asked for, its facts lose a state, or an observer may send
    /// (docs/adr/0115, D15).
    #[test]
    fn an_observer_is_written_under_its_prefix_and_sends_nothing() {
        let tables =
            observer_tables(&model_of(BARE), "Obs1", &[]).expect("the tables of an observer");
        for expected in [
            "Obs1States == {\"a\", \"pass\", \"fail\"}\n",
            "Obs1Kind == [s \\in Obs1States |->\n",
            "Obs1Transitions == <<\n",
            "Obs1Guard(cond, data, event, conf) == Holds(FALSE)\n",
            "Obs1Execute(block, data, event, conf) == Unchanged(data)\n",
            "Obs1NoEvent == Variant(\"Ev_\", UNIT)\n",
        ] {
            assert!(
                tables.text.contains(expected),
                "missing {expected:?} in\n{}",
                tables.text
            );
        }
        assert!(!tables.text.contains("DocStates"), "{}", tables.text);
        assert!(
            !tables.text.contains("@type"),
            "an observer's tables are typed by no alias of their own: {}",
            tables.text
        );
        let mut states = tables.facts.states.clone();
        states.sort();
        assert_eq!(states, ["a", "fail", "pass"]);
        let refused =
            observer_tables(&model_of(HISTORY), "Obs1", &[]).expect_err("a send is refused");
        assert!(
            refused.iter().any(|r| r.to_string()
                == "transition 0 of state `s0`: a <send>, and an observer sends nothing: it is \
                    read by the properties alone"),
            "{refused:?}"
        );
    }

    /// Turns red if a document's own module stops writing its tables under
    /// the prefix its configurations name.
    #[test]
    fn a_documents_tables_are_written_under_its_own_prefix() {
        let text = written(BARE, Options::default());
        assert!(
            text.contains("\nDocStates == {\"a\", \"pass\", \"fail\"}\n"),
            "{text}"
        );
        assert!(text.contains("\nDocData0 == "), "{text}");
    }

    /// Turns red if the tables given as values leave the module's: a row
    /// numbered otherwise, a condition or a block keyed otherwise, or a term
    /// other than the one the module prints.
    #[test]
    fn the_tables_as_values_are_the_ones_the_module_is_printed_from() {
        let written = write(&model_of(HISTORY), "doc.scxml", Options::default()).expect("a model");
        let tables = &written.tables;
        assert_eq!(
            tables.order,
            ["s0", "s01", "s011", "s012", "h", "s1", "pass", "fail"]
        );
        assert_eq!(tables.kinds["h"], Kind::History);
        assert_eq!(tables.kinds["pass"], Kind::Final);
        assert_eq!(tables.kinds["s01"], Kind::State);
        assert_eq!(tables.parents["s011"].as_deref(), Some("s01"));
        assert_eq!(tables.parents["h"].as_deref(), Some("s0"));
        assert_eq!(tables.parents["s0"], None);
        assert!(tables.deep.contains("h"));
        assert_eq!(tables.rows.len(), 7, "{:?}", tables.rows);
        let first = &tables.rows[0];
        assert_eq!(first.source.as_deref(), Some("s0"));
        assert_eq!(first.kind, RowKind::Transition);
        assert_eq!(
            first.events,
            vec![vec!["entering".to_string(), "s012".to_string()]]
        );
        assert_eq!(first.cond.as_deref(), Some("Var1 == 1"));
        assert_eq!(first.targets, ["s1"]);
        assert_eq!(first.content.as_deref(), Some("states.s0.transitions[0]"));
        assert_eq!(tables.rows[2].targets, ["h"]);
        assert_eq!(tables.rows[3].kind, RowKind::Initial);
        assert_eq!(tables.rows[5].kind, RowKind::Default);
        assert_eq!(tables.rows[6].source, None);
        assert_eq!(tables.rows[6].targets, ["s012"]);
        let var1 = || Box::new(Term::Var("Var1".to_string()));
        assert_eq!(
            tables.guards["Var1 == 1"],
            Term::Compare(Comparison::Equal, var1(), Box::new(Term::Int(1)))
        );
        assert_eq!(
            tables.blocks["onentry s0"].assigns,
            vec![(
                "Var1".to_string(),
                Term::Arithmetic(Arithmetic::Add, var1(), Box::new(Term::Int(1)))
            )]
        );
        assert_eq!(
            tables.blocks["states.s0.transitions[0]"].later,
            vec![vec!["timeout".to_string()]]
        );
        assert_eq!(
            tables.blocks["onentry s011"].raised,
            vec![vec!["entering".to_string(), "s011".to_string()]]
        );
        assert_eq!(tables.on_entry["s0"], "onentry s0");
        assert!(tables.on_exit.is_empty());
        assert_eq!(
            tables.data,
            vec![("Var1".to_string(), Ty::Int, Term::Int(0))]
        );
    }

    /// Turns red if a substitution misses a name it is given, or replaces one
    /// it is not.
    #[test]
    fn a_substitution_replaces_each_name_it_is_given() {
        let n = || Box::new(Term::Var("n".to_string()));
        let term = Term::And(
            Box::new(Term::Compare(Comparison::Less, n(), Box::new(Term::Int(0)))),
            Box::new(Term::Not(Box::new(Term::Var("ok".to_string())))),
        );
        let replaced = term.substitute(&|name| {
            (name == "n")
                .then(|| Term::Arithmetic(Arithmetic::Subtract, n(), Box::new(Term::Int(1))))
        });
        assert_eq!(replaced.tla("d").alone(), "(((d.n - 1) < 0) /\\ (~d.ok))");
    }

    /// A call of the host in each place a block is written: an `<onentry>`,
    /// an `<onexit>`, a transition (one call before an `<assign>` and one
    /// after it) and a final state's entry. Every call is argument-less, so
    /// the document is one `native_action::validate` accepts as a file is.
    const HOST_CALLS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
            xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="ecmascript" initial="a">
        <datamodel><data id="n" expr="0"/></datamodel>
        <state id="a">
            <onentry><sce:action name="open" effect="duty"/></onentry>
            <onexit><sce:action name="close" effect="duty"/></onexit>
            <transition event="go" target="b">
                <sce:action name="note" effect="notice"/>
                <assign location="n" expr="n + 1"/>
                <sce:action name="mark" effect="notice"/>
            </transition>
        </state>
        <final id="b"><onentry><sce:action name="arrive" effect="notice"/></onentry></final>
    </scxml>"#;

    /// A host call is an output with no answer (docs/adr/0156, D17): it
    /// changes no value and puts nothing on a queue, and is the fifth
    /// sequence of its block's `Effect`, in the order the block makes it.
    /// AppendixD's `RunBlock` appends each block's calls to the step's in the
    /// order the blocks run (the onexit blocks, the transitions' content, the
    /// entry), and the step tells them as `told.called`. Turns red if a call
    /// is refused, dropped or put out of its block's order, or if the
    /// semantics stops threading the calls into what a step tells.
    #[test]
    fn a_call_of_the_host_is_an_output_of_the_block_that_makes_it() {
        let written = write(&model_of(HOST_CALLS), "doc.scxml", Options::default())
            .expect("a model of a document whose content is host calls");
        for expected in [
            r#"block = "onentry a" -> Effect(data, <<>>, <<>>, <<>>, <<Variant("Call_open", UNIT)>>)"#,
            r#"block = "onexit a" -> Effect(data, <<>>, <<>>, <<>>, <<Variant("Call_close", UNIT)>>)"#,
            r#"block = "onentry b" -> Effect(data, <<>>, <<>>, <<>>, <<Variant("Call_arrive", UNIT)>>)"#,
            r#"block = "states.a.transitions[0]" -> Effect([data EXCEPT !.n = data.n + 1], <<>>, <<>>, <<>>, <<Variant("Call_note", UNIT), Variant("Call_mark", UNIT)>>)"#,
            "DocOnExit == [s \\in DocStates |->\n    CASE s = \"a\" -> <<\"onexit a\">>\n",
            "@typeAlias: call =\n          Call_arrive(UNIT)\n        | Call_close(UNIT)\n        | Call_mark(UNIT)\n        | Call_note(UNIT)\n        | Call_open(UNIT);",
        ] {
            assert!(
                written.flat.contains(expected),
                "missing {expected:?} in\n{}",
                written.flat
            );
        }
        let blocks = &written.tables.blocks;
        let bare = |name: &str| Call {
            name: name.to_string(),
        };
        assert_eq!(blocks["onentry a"].calls, vec![bare("open")]);
        assert_eq!(blocks["onexit a"].calls, vec![bare("close")]);
        assert_eq!(
            blocks["states.a.transitions[0]"].calls,
            vec![bare("note"), bare("mark")]
        );
        assert!(blocks["onentry a"].raised.is_empty() && blocks["onentry a"].sent.is_empty());
        let (_, semantics) = SEMANTICS_MODULES[0];
        for threaded in [
            "!.calls = @ \\o blockEffect.call",
            "called |-> enteredStep.m.calls",
            "!.called = stopped.calls",
        ] {
            assert!(semantics.contains(threaded), "AppendixD lost {threaded:?}");
        }
    }

    /// An argument is translated as an `<assign>`'s value is, and one with no
    /// translation is refused by that expression's own refusal, every one at
    /// once, never the action as an element with no translation. The document
    /// is valid as a file is (its arguments are fields of the imported schema
    /// of the triggering event), so it is read through the parser's whole
    /// validation; the model holds no event data, so each argument is refused,
    /// and the argument-less calls beside them translate. Turns red if an
    /// argument the model does not hold is dropped, the call is refused as a
    /// whole, or an argument-less call is refused.
    #[test]
    fn an_argument_with_no_translation_is_refused_by_its_expression() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/event_schema/statechart_native_action.scxml"
        );
        let mut model = SCXMLParser::new()
            .parse_file(path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, path);
        let found = match write(&model, "statechart_native_action.scxml", Options::default()) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the arguments refused, got {other:?}"),
        };
        assert_eq!(
            found,
            [
                "transition 0 of state `idle`: `_event.data.payload`: a member of an object, \
                 _event among them, which the model does not hold",
                "transition 0 of state `idle`: `_event.data.offset`: a member of an object, \
                 _event among them, which the model does not hold",
            ]
        );
    }

    /// An argument that would translate is one only a `sce-static` document
    /// writes (a value of its scope), and its translation is ADR 0156 D17's
    /// `sce-static` step: it is refused by name beside the data model itself,
    /// never written as a call. The document is valid as a file is. Turns red
    /// if such an argument is translated, dropped in silence, or refused as
    /// an element with no translation.
    #[test]
    fn an_argument_that_would_translate_waits_for_the_sce_static_step() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/static_datamodel/static_host_call.scxml"
        );
        let mut model = SCXMLParser::new()
            .parse_file(path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, path);
        let found = match write(&model, "static_host_call.scxml", Options::default()) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        };
        for expected in [
            "the document: the data model `sce-static`, whose expressions have no translation",
            "the <onentry> of state `idle`: `attempts`: an argument of a host call, translated \
             with ADR 0156 D17's sce-static step",
            "the <onentry> of state `idle`: `attempts >= 3`: an argument of a host call, \
             translated with ADR 0156 D17's sce-static step",
        ] {
            assert!(
                found.iter().any(|refusal| refusal == expected),
                "missing {expected:?} in {found:#?}"
            );
        }
        assert!(
            !found
                .iter()
                .any(|refusal| refusal.contains("<native_action>")),
            "{found:#?}"
        );
    }

    /// An input (docs/adr/0172, D1) and the turn's instant (D3) are declared
    /// only in a `sce-static` document, which the model refuses whole until
    /// ADR 0156 D17's step translates it; each is named beside the data model,
    /// at the input's `<data>` and at every read of either, as what the model
    /// chooses as each turn opens (D6). The document is valid as a file is.
    /// Turns red if an input is refused as a `<data>` with no value, its read
    /// as a name the document does not declare, or `_x.now_ms` as a member of
    /// an object, and if `_x.now_ms` is read as the turn's instant in a
    /// document whose data model has no such instant.
    #[test]
    fn an_input_and_the_turns_instant_are_named_where_the_model_refuses_them() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/static_datamodel/static_lease.scxml"
        );
        let mut model = SCXMLParser::new()
            .parse_file(path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, path);
        let found = match write(&model, "static_lease.scxml", Options::default()) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        };
        for expected in [
            "the document: the data model `sce-static`, whose expressions have no translation",
            "the <data> `heard_ms`: a <data> with a value of the host's, which the model \
             chooses anew as each turn opens (docs/adr/0172, D6) after ADR 0156 D17's \
             sce-static step",
            "transition 0 of state `open`: `_x.now_ms < heard_ms + lease_ms`: `_x.now_ms` \
             is the turn's instant, which the model chooses as each turn opens, never below \
             the last (docs/adr/0172, D6), after ADR 0156 D17's sce-static step",
            "transition 1 of state `open`: `_x.now_ms`: `_x.now_ms` is the turn's instant, \
             which the model chooses as each turn opens, never below the last \
             (docs/adr/0172, D6), after ADR 0156 D17's sce-static step",
            "transition 2 of state `open`: `heard_ms`: `heard_ms` is an input, a value of \
             the host's, which the model chooses anew as each turn opens (docs/adr/0172, D6) \
             after ADR 0156 D17's sce-static step",
        ] {
            assert!(
                found.iter().any(|refusal| refusal == expected),
                "missing {expected:?} in {found:#?}"
            );
        }
        for misread in [
            "no value, which the model's data do not hold",
            "is no <data> of the document",
            "_event among them",
        ] {
            assert!(
                !found.iter().any(|refusal| refusal.contains(misread)),
                "{misread:?} in {found:#?}"
            );
        }
        let ecmascript = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" initial="a">
                <state id="a"><transition event="e" cond="_x.now_ms > 0" target="b"/></state>
                <final id="b"/>
            </scxml>"#,
            Options::default(),
        );
        assert_eq!(
            ecmascript,
            [
                "transition 0 of state `a`: `_x.now_ms > 0`: a member of an object, _event \
                 among them, which the model does not hold"
            ]
        );
    }

    /// What the host owes the machine (`effect`) is the host's, and no value
    /// of the model: a duty and a notice are one call. An observer is
    /// constructed with no host, so a call of it is refused. Turns red if the
    /// effect changes the module, or an observer's call is let through.
    #[test]
    fn a_duty_and_a_notice_are_one_call_and_an_observer_makes_none() {
        let duties = HOST_CALLS.replace("effect=\"notice\"", "effect=\"duty\"");
        let notices = HOST_CALLS.replace("effect=\"duty\"", "effect=\"notice\"");
        assert_ne!(duties, notices);
        assert_eq!(
            written(&duties, Options::default()),
            written(&notices, Options::default())
        );
        let refused = observer_tables(&model_of(HOST_CALLS), "Obs1", &[])
            .expect_err("an observer calls nothing");
        assert!(
            refused.iter().any(|r| r.to_string()
                == "the <onentry> of state `a`: an <sce:action>, and an observer calls no host: \
                    it is read by the properties alone"),
            "{refused:?}"
        );
    }
    /// The names a block of declarations of a module declares: each line of
    /// the block after its head that is no comment, up to the first empty
    /// line, by the name it starts with.
    fn declared_in(module: &str, head: &str) -> BTreeSet<String> {
        module
            .split('\n')
            .skip_while(|line| *line != head)
            .skip(1)
            .take_while(|line| !line.trim().is_empty())
            .map(str::trim)
            .filter(|line| !line.starts_with("\\*"))
            .map(|line| {
                line.split(['(', ','])
                    .next()
                    .unwrap_or(line)
                    .trim()
                    .to_string()
            })
            .collect()
    }

    /// Every constant of Appendix D is given by an operator of the reference
    /// or a table of the document, each substituted, or by name by a constant
    /// the flat module declares (the document's module declares none) or a
    /// value module does; and the flat module declares Appendix D's variables
    /// but the configuration and the history values, which it defines from
    /// its own.
    /// Turns red if a constant is added to the semantics and no module of a
    /// document gives it (`ExitOneByOne` out of `PARTS`), a table is dropped
    /// from `TABLES`, or a variable of the semantics is neither declared nor
    /// defined.
    #[test]
    fn every_constant_of_appendix_d_is_given_by_a_table_or_by_name() {
        let (_, semantics) = SEMANTICS_MODULES[0];
        let constants = declared_in(semantics, "CONSTANTS");
        let mut given: BTreeSet<String> = OPERATORS
            .iter()
            .map(|(operator, _)| operator.to_string())
            .chain(TABLES.iter().map(|(constant, _, _)| constant.to_string()))
            .collect();
        given.extend(
            ["Root", "Outside", "MaxOutside", "ArriveSettled", CUT_TO_TLC]
                .into_iter()
                .chain(PARTS)
                .chain(VALUE_PARTS)
                .map(str::to_string),
        );
        assert_eq!(constants, given);
        let model = modelled(BARE);
        assert_eq!(declared_in(&model.text, "CONSTANTS"), BTreeSet::new());
        let mut by_name: BTreeSet<String> = ["Root", "Outside", "MaxOutside", "ArriveSettled"]
            .into_iter()
            .map(str::to_string)
            .collect();
        by_name.extend(PARTS.iter().map(|part| part.to_string()));
        assert_eq!(declared_in(&model.flat, "CONSTANTS"), by_name);
        let mut variables = declared_in(semantics, "VARIABLES");
        for (mapped, held) in [
            ("configuration", document_flat::ACTIVE),
            ("historyValue", document_flat::RECORDED),
        ] {
            assert!(variables.remove(mapped), "{mapped}");
            variables.insert(held.to_string());
            assert!(
                model.flat.contains(&format!("\n{mapped} == ")),
                "{mapped} is no definition of\n{}",
                model.flat
            );
        }
        assert_eq!(declared_in(&model.flat, "VARIABLES"), variables);
        for (module, _) in SEMANTICS_MODULES {
            assert!(TAKEN_MODULE_NAMES.contains(&module), "{module}");
        }
    }

    /// Turns red if a document's module stops extending its flat module,
    /// instantiating Appendix D as the reference over its tables and the
    /// reference's operators, or assuming what Appendix D asks of the tables,
    /// or if it extends Appendix D again; or if a table stops being typed, or
    /// the flat module stops writing the aliases and the operators the
    /// tables are typed by.
    #[test]
    fn a_documents_module_instantiates_appendix_d_with_its_tables() {
        let model = modelled(BARE);
        let text = &model.text;
        let mut instance = "\nRef == INSTANCE AppendixD WITH\n".to_string();
        push_substitutions(&mut instance, &reference_substitutions());
        instance.push_str("\nASSUME Ref!TablesHold\n");
        assert!(text.contains(&instance), "{text}");
        assert_eq!(model.flat_module(), "docFlat");
        assert!(text.contains("\nEXTENDS docFlat\n"), "{text}");
        assert!(!text.contains("EXTENDS AppendixD"), "{text}");
        assert!(
            text.contains(
                "RefGuard(cond, data, event, conf) ==\n    \
                 DocGuard(cond, data, event, ConfRecord(conf))\n"
            ),
            "{text}"
        );
        let flat = &model.flat;
        assert!(
            flat.contains(
                "\\* @type: Str -> $event;\nDocDone == [s \\in DocStates |->\n    \
                 CASE s = \"a\" -> Variant(\"Ev_done_2estate_2ea\", UNIT)\n"
            ),
            "the flat module holds the tables as the document writes them:\n{flat}"
        );
        assert!(
            flat.contains("\nEXTENDS DocumentTables, Effects\n"),
            "{flat}"
        );
        assert!(
            flat.contains(
                "@typeAlias: event =\n          Ev_(UNIT)\n        | Ev_done_2estate_2ea(UNIT)\n        \
                 | Ev_done_2estate_2efail(UNIT)\n        | Ev_done_2estate_2epass(UNIT)\n        \
                 | Ev_go(UNIT);"
            ),
            "{flat}"
        );
        assert!(
            flat.contains("\nDocNoEvent == Variant(\"Ev_\", UNIT)\n"),
            "{flat}"
        );
        assert!(
            flat.contains("\\* @type: (Str, $data, $event, $fconf) => {holds: Bool, "),
            "the flat module's conditions read the configuration as it holds it:\n{flat}"
        );
        for (_, definition, ty) in TABLES {
            let typed = format!("\\* @type: {ty};\nDoc{definition} ==");
            assert!(
                text.contains(&typed) || flat.contains(&typed),
                "Doc{definition} is not typed {ty}:\n{text}\n{flat}"
            );
        }
    }

    /// TLC evaluates a definition of no argument and no variable once, and a
    /// definition a configuration gives a constant by again wherever it is
    /// read: each instance of Appendix D in a document's module substitutes
    /// every table by its definition and each operator by the reference's,
    /// and the module declares no table. Turns red if an instance reads a
    /// table by name, gives Appendix D the flat module's operators, which
    /// read the configuration otherwise than Appendix D does, or gives it a
    /// queue as the record of slots the flat module holds in place of the
    /// sequence the slots hold.
    #[test]
    fn every_instance_of_appendix_d_substitutes_every_table() {
        let model = modelled(BARE);
        let text = &model.text;
        let lines: Vec<&str> = text.split('\n').collect();
        let mut instances = 0;
        for (at, line) in lines.iter().enumerate() {
            if !line.ends_with("INSTANCE AppendixD WITH") {
                continue;
            }
            instances += 1;
            let substituted: BTreeMap<&str, &str> = lines[at + 1..]
                .iter()
                .take_while(|line| line.starts_with("    "))
                .filter_map(|line| line.trim().trim_end_matches(',').split_once(" <- "))
                .collect();
            for (constant, definition, _) in TABLES {
                assert_eq!(
                    substituted.get(constant).copied(),
                    Some(format!("Doc{definition}").as_str()),
                    "{line}:\n{text}"
                );
            }
            for (operator, definition) in OPERATORS {
                assert_eq!(
                    substituted.get(operator).copied(),
                    Some(format!("Ref{definition}").as_str()),
                    "{line}:\n{text}"
                );
            }
            for (variable, sequence) in [
                ("internalQueue", "QueueSeq(internalQueue)"),
                ("externalQueue", "QueueSeq(externalQueue)"),
                ("delayed", "DelayedSeq(delayed)"),
            ] {
                assert_eq!(
                    substituted.get(variable).copied(),
                    Some(sequence),
                    "{line}:\n{text}"
                );
            }
        }
        assert_eq!(instances, 2, "the reference and the promise:\n{text}");
        let declared = declared_in(text, "CONSTANTS");
        for (constant, _, _) in TABLES {
            assert!(
                !declared.contains(constant),
                "{constant} is a constant:\n{text}"
            );
        }
    }

    /// Appendix D reads the structure of the tables (the ancestors, the rows
    /// of each state, its initial and default row) as a constant a module
    /// defines from its own tables, which TLC evaluates once, where a
    /// definition of the instantiated semantics is evaluated again wherever
    /// it is read; each instance of Appendix D in a document's module is
    /// given it by that definition, which the flat module, Appendix D
    /// evaluated ahead of the checker, never reads. Turns red if the
    /// definition is dropped from the tables, is derived from other tables
    /// than its own, is not given, or is written in the flat module.
    #[test]
    fn a_documents_module_defines_its_structure_once_and_gives_it() {
        let model = modelled(BARE);
        let text = &model.text;
        assert!(!model.flat.contains("StructureOf("), "{}", model.flat);
        assert!(
            text.contains(
                "\\* @type: $structure;\nDocStructure == \
                 StructureOf(DocStates, DocParent, DocOrder, DocTransitions, Root)\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("\n    Structure <- DocStructure,\n"),
            "each instance of Appendix D is given the structure by the module's definition:\n{text}"
        );
        let observer =
            observer_tables(&model_of(BARE), "Obs1", &[]).expect("the tables of an observer");
        assert!(
            observer.text.contains(
                "\nObs1Structure == StructureOf(Obs1States, Obs1Parent, Obs1Order, \
                 Obs1Transitions, Root)\n"
            ),
            "{}",
            observer.text
        );
        let (_, semantics) = SEMANTICS_MODULES[0];
        assert!(semantics.contains("\nPathOf == Structure.path\n"));
        assert!(
            semantics.contains(
                "/\\ Structure = StructureOf(States, Parent, DocumentOrder, Transitions, Root)"
            ),
            "Appendix D holds the structure it is given to be its tables' own"
        );
    }

    /// A state is a field of the flat module's configuration named by its id
    /// (docs/adr/0156, D17): every id has one, no two ids share one, each is
    /// an identifier no word of TLA+ takes, and each reads back as the id.
    /// Turns red if `_` is written as itself (`s_a_2db` would stand for
    /// `a_2db` and for `a-b`), a field is not an identifier, or a field reads
    /// back as another id or one that is no state's reads back as any.
    #[test]
    fn a_state_is_a_field_that_reads_back_as_its_id() {
        assert_eq!(state_field("s0"), "s_s0");
        assert_eq!(state_field("a_b"), "s_a__b");
        assert_eq!(state_field("p0-s1"), "s_p0_2ds1");
        let ids = [
            "s0", "a_b", "a-b", "a_2db", "p0-s1", "x y", "_", "9", "TRUE", "len",
        ];
        let fields: BTreeSet<String> = ids.into_iter().map(state_field).collect();
        assert_eq!(fields.len(), ids.len(), "{fields:?}");
        for id in ids {
            let field = state_field(id);
            assert!(is_tla_identifier(&field), "{field}");
            assert_eq!(state_of_field(&field).as_deref(), Some(id));
        }
        assert_eq!(state_of_field("len"), None);
        assert_eq!(state_of_field("s_a_"), None);
        assert_eq!(state_of_field("Ev_go"), None);
    }

    /// An event is the variant of its name (docs/adr/0156, D17), whose tag is
    /// an identifier no other name is written as, and which reads back as the
    /// name. Turns red if `_` is written as itself (`a_2e` and `a.` would
    /// share a tag), a byte is written otherwise than by its two lowercase
    /// hexadecimal digits, or a tag reads back as another name.
    #[test]
    fn an_event_is_a_variant_whose_tag_reads_back_as_its_name() {
        assert_eq!(event_tag("session.open"), "Ev_session_2eopen");
        assert_eq!(event_tag("a_b"), "Ev_a__b");
        assert_eq!(event_tag(""), "Ev_");
        assert_ne!(event_tag("a_2e"), event_tag("a."));
        for name in [
            "",
            "go",
            "session.open",
            "a_b",
            "x.y_z",
            "error.execution",
            "a-b:c",
        ] {
            assert_eq!(event_of_tag(&event_tag(name)).as_deref(), Some(name));
        }
        assert_eq!(event_of_tag("Call_go"), None);
        assert_eq!(event_of_tag("Ev_a_zz"), None);
        assert_eq!(event_of_tag("Ev_a_2"), None);
        assert_eq!(event_value("go"), "Variant(\"Ev_go\", UNIT)");
        assert_eq!(call_tag("open"), "Call_open");
        assert_eq!(
            event_state("go"),
            super::super::tla_value::Value::record([(
                "Ev_go",
                super::super::tla_value::Value::string(UNIT_VALUE)
            )])
        );
    }

    /// The module's table of names holds every event the document raises,
    /// sends, names by a descriptor's prefix or ends a state with, the event
    /// of no name, and every event the environment is said to give; a name
    /// given with an empty token is refused by name. Turns red if the names
    /// the environment gives are not put in the table, are put there
    /// unchecked, or are not read back from the text as they were written.
    #[test]
    fn the_table_of_names_holds_every_event_of_the_document_and_its_environment() {
        let given = ["request.old".to_string()];
        let text = written(
            PREFIXED,
            Options {
                events: &given,
                ..Options::default()
            },
        );
        for expected in [
            r#"[] t = "Ev_request_2eold" -> <<"request", "old">>"#,
            r#"DocEventTags == {"Ev_", "#,
            "      [] OTHER -> <<>>]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            !written(PREFIXED, Options::default()).contains("Ev_request_2eold"),
            "a name nobody gives is in the table"
        );
        let read = written_event_names(&text).expect("a table of names");
        assert!(
            read.contains("request.old") && read.contains(""),
            "{read:?}"
        );
        assert!(
            !written_event_names(&written(PREFIXED, Options::default()))
                .expect("a table of names")
                .contains("request.old"),
            "a name nobody gives is read back"
        );
        assert_eq!(written_event_names("---- MODULE H ----\n====\n"), None);
        let bad = ["a..b".to_string()];
        let found = refusals(
            PREFIXED,
            Options {
                events: &bad,
                ..Options::default()
            },
        );
        assert_eq!(
            found,
            ["the events the environment gives: the event `a..b` has an empty token"]
        );
    }

    /// A module's text with its comments taken out and each string emptied:
    /// what a checker reads as definitions and numerals.
    fn code_of_module(text: &str) -> String {
        let blocks = regex::Regex::new(r"(?s)\(\*.*?\*\)").expect("a pattern");
        let lines = regex::Regex::new(r"\\\*[^\n]*").expect("a pattern");
        let strings = regex::Regex::new(r#""(?:[^"\\]|\\.)*""#).expect("a pattern");
        let text = blocks.replace_all(text, " ");
        let text = lines.replace_all(&text, "");
        strings.replace_all(&text, "\"\"").into_owned()
    }

    /// The name of every definition of a module's code, a LET's among them.
    fn definitions_of(code: &str) -> Vec<String> {
        let definition = regex::Regex::new(
            r"(?:^|[^A-Za-z0-9_!.])([A-Za-z_][A-Za-z0-9_]*)\s*(?:\((?:[^()]|\([^()]*\))*\))?\s*==(?:[^=]|$)",
        )
        .expect("a pattern");
        definition
            .captures_iter(code)
            .map(|found| found[1].to_string())
            .collect()
    }

    /// Turns red if a module of the semantics writes a numeral past TLC's
    /// range, which TLC refuses as it reads the module whether or not it is
    /// evaluated, or two definitions of the semantics, a LET's among them,
    /// share a name, which Apalache refuses once it flattens the modules into
    /// one specification.
    #[test]
    fn the_semantics_is_read_whole_by_both_checkers() {
        let numeral = regex::Regex::new(r"\b[0-9]+\b").expect("a pattern");
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        let mut shared = Vec::new();
        for (module, text) in SEMANTICS_MODULES {
            let code = code_of_module(text);
            for found in numeral.find_iter(&code) {
                let fits = found
                    .as_str()
                    .parse::<i64>()
                    .is_ok_and(|n| n <= 2_147_483_647);
                assert!(
                    fits,
                    "{module}.tla writes the numeral {} past TLC's range",
                    found.as_str()
                );
            }
            for name in definitions_of(&code) {
                if let Some(first) = seen.insert(name.clone(), module) {
                    shared.push(format!("{name}: {first} and {module}"));
                }
            }
        }
        assert_eq!(shared, Vec::<String>::new());
        assert!(seen.contains_key("AddUtf8Width") && seen.contains_key("Add"));
    }

    /// Every annotation of `text`, from `@type:` or `@typeAlias:` to the `;`
    /// that ends it.
    fn annotations_of(text: &str) -> Vec<String> {
        let annotation = regex::Regex::new(r"@type(?:Alias)?:[^;]*;").expect("a pattern");
        annotation
            .find_iter(text)
            .map(|found| found.as_str().to_string())
            .collect()
    }

    /// Turns red if an annotation of the semantics or of a document's module
    /// writes a record as `[field: T]`, the record of no row that Apalache's
    /// type system 1.2 refuses as imprecise, in place of `{field: T}`.
    #[test]
    fn every_record_type_is_written_as_a_row() {
        let written_module = written(PARALLEL, Options::default());
        let mut annotations: Vec<String> = SEMANTICS_MODULES
            .iter()
            .flat_map(|(_, module)| annotations_of(module))
            .collect();
        annotations.extend(annotations_of(&written_module));
        assert!(annotations
            .iter()
            .any(|annotation| annotation == "@typeAlias: data = {n: Int, ok: Bool};"));
        let imprecise: Vec<&String> = annotations
            .iter()
            .filter(|annotation| annotation.contains('[') || annotation.contains(']'))
            .collect();
        assert!(imprecise.is_empty(), "{imprecise:?}");
    }

    /// Turns red if the assignments of two blocks are written as LET
    /// definitions of one name, two definitions of a document's two modules
    /// share a name, or a definition of either takes a name a value module
    /// defines: Apalache refuses either in the specification it flattens
    /// from the flat module, and TLC a module two of whose definitions share
    /// a name. The flat module defines AppendixD.tla's operators by their
    /// names and extends no module of the semantics but the value modules;
    /// the document's module reads Appendix D under instances alone.
    #[test]
    fn every_definition_of_a_documents_module_has_a_name_of_its_own() {
        let two_blocks = PARALLEL.replace(
            r#"<state id="a1"/>"#,
            r#"<state id="a1"><onentry><assign location="n" expr="n + 1"/><assign location="ok" expr="!ok"/></onentry></state>"#,
        );
        assert_ne!(two_blocks, PARALLEL);
        let model =
            write(&model_of(&two_blocks), "doc.scxml", Options::default()).expect("a model");
        let flat = definitions_of(&code_of_module(&model.flat));
        let own = definitions_of(&code_of_module(&model.text));
        for assigned in [
            "DocAssigned1",
            "DocAssigned2",
            "DocAssigned3",
            "DocAssigned4",
        ] {
            assert!(
                flat.iter().any(|name| name == assigned),
                "{assigned} in\n{}",
                model.flat
            );
        }
        let mut seen = BTreeSet::new();
        let twice: Vec<&String> = flat
            .iter()
            .chain(&own)
            .filter(|name| !seen.insert(*name))
            .collect();
        assert!(
            twice.is_empty(),
            "{twice:?} in\n{}\n{}",
            model.flat,
            model.text
        );
        let values: BTreeSet<String> = SEMANTICS_MODULES[1..]
            .iter()
            .flat_map(|(_, module)| definitions_of(&code_of_module(module)))
            .collect();
        let taken: Vec<&String> = flat
            .iter()
            .chain(&own)
            .filter(|name| values.contains(*name))
            .collect();
        assert!(taken.is_empty(), "{taken:?}");
        let (_, semantics) = SEMANTICS_MODULES[0];
        let appendix: BTreeSet<String> = definitions_of(&code_of_module(semantics))
            .into_iter()
            .collect();
        let shadowed: Vec<&String> = own.iter().filter(|name| appendix.contains(*name)).collect();
        assert!(shadowed.is_empty(), "{shadowed:?} in\n{}", model.text);
    }
}
