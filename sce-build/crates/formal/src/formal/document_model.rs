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
//! identifier (`event_tag`) and its value the data it carries: the record of
//! the fields its schema declares for a `sce-static` document's event, and
//! `UNIT` for an event that carries none. The module's table of names
//! (`DocEventName`) gives the tokens of each event's name, which Appendix D's
//! `NameMatch` reads.
//!
//! The tables are the ones the generated code is printed from
//! ([`DocumentTables::of`]), in the code's numbering: row `r` of
//! `DocTransitions` is the transition the code numbers `r - 1`, so a run that
//! tells its transitions by number is read against the model with no table
//! between them (D8). Each condition and each block of executable content is
//! written as the operator Appendix D takes it as (`Guard`, `Execute`), over
//! a finite domain: the integers and the booleans a document's `<data>` start
//! as, and for a `sce-static` document the values of the kinds its `<data>`
//! declare, each expression the computation every lane's judge types, which
//! answers its value, its failure or `Beyond` (`super::static_terms`).
//!
//! A machine's model is an open system (docs/adr/0214, D1): an event from
//! outside is its input, and a `sce-static` document's `<send>` out of its
//! session is its output, which the step that makes it tells among its calls
//! ([`SEND_TAG`]) with where it goes and the event it carries, data and all.
//! Whoever it sends to is its environment, of which the model says nothing.
//! A fact it says into its journal (`<send type="sce:journal">`) is such an
//! output, by the journal's processor to no target, and the event the fact
//! raises on the internal queue (D5).
//!
//! What has no translation into that domain is refused by name, every such
//! construct of the document at once, and the document then has no model:
//! never a model of part of it (D7). The constructs translated, and the ones
//! refused, are the closed list [`Construct`] names.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};

use crate::document_tables::{DocumentTables, StateKind, TargetRef, TransitionOrigin};
use crate::ecmascript::parser::parse_expression;
use crate::ecmascript::{BinOp, Expr, ExprKind, LogicalOp, UnaryOp};
use crate::event_descriptor::EventDescriptor;
use crate::forge::delay_count::{DelayCount, DelayUnit};
use crate::forge::error::{ForgeError, Located, SourceLocation};
pub(super) use crate::forge::held_kinds::is_tla_identifier;
use crate::forge::held_kinds::{event_payloads, EventPayload};
pub use crate::forge::held_kinds::{events_with_data, Held, HeldCase, Width};
use crate::forge::model::{ExploredOrigins, ExploredValues, FieldStart, RecordFieldInit};
use crate::forge::narrowing::{self, Writes};
use crate::forge::type_ctx::{
    LoopVariables, StateContext, StaticEnum, StaticEnumSpelling, StaticScope,
};
use crate::forge::types::{InferredType, TypeCtx};
use crate::host_processor_analyzer::HostDeclaration;
use crate::model::{Action, BlockRole, Invoke, SCXMLModel, Variable};

use super::algorithm_terms::{self, Callees};
use super::document_flat;
use super::iteration::{self, Reader};
use super::json_object::{ExploredObject, MemberRead, Place};
use super::lift_text;
use super::named_operator::{defining, NamedOperator};
pub use super::semantics::SEMANTICS_MODULES;
use super::static_terms::{
    self, At, Carried, Computation, LeftOut, Local, Locals, Operation, Payload, Printed, Printer,
    Unheld, Untranslated, INSTANT_DATA,
};
use super::text_forms::{self, Gathered, SentField, SentTo, Site, Written};
use super::FormalError;

mod seam_calls;

pub(super) use seam_calls::SEAMS_KEEP_CONTRACTS;

/// The module every document's model instantiates: Appendix D, once.
pub const SEMANTICS: &str = "AppendixD";

/// The modules every document's flat module extends, which its module
/// extends in turn before it instantiates [`SEMANTICS`]: the words its tables
/// are written in, and the values its blocks compute with, which extends the
/// rest of the value modules.
pub const EXTENDED: [&str; 2] = ["DocumentTables", "Effects"];

/// The modules of the semantics as `reader` reads them: each of
/// [`SEMANTICS_MODULES`], `Iteration` in the text `reader` is given
/// ([`iteration::text`]), and the definitions of the folds tlapm reads as a
/// module of their own ([`iteration::DEFINED`]), which a model of TLC holds to
/// the folds the checkers read (docs/formal/IterationLaws.tla). That module is
/// no module of the semantics a model extends: it defines the two folds again,
/// under the names `Iteration` gives them.
pub fn semantics_read_by(reader: Reader) -> impl Iterator<Item = (&'static str, &'static str)> {
    SEMANTICS_MODULES
        .into_iter()
        .map(move |(module, text)| {
            if module == iteration::MODULE {
                (module, iteration::text(reader))
            } else {
                (module, text)
            }
        })
        .chain(std::iter::once((
            iteration::DEFINED_MODULE,
            iteration::DEFINED,
        )))
}

/// The parts of Appendix D, each a constant a model of the semantics takes
/// out by giving it FALSE, and each TRUE in the recommendation as
/// docs/adr/0191 amends it: a document's module declares them, and its
/// configuration gives them.
pub const PARTS: [&str; 14] = [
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
    "EntryUpToActive",
    "HistoryEntryInactive",
    "CallsComplete",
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

/// What the tag of the variant of a union's value begins with
/// ([`case_tag`]).
pub const CASE_TAG: &str = "Case_";

/// The tag of the variant of a send out of the session among the outputs a
/// step tells (docs/adr/0214, D1): a value of the document's calls, as a
/// call of the host is, whose tag begins with [`CALL_TAG`] and so is never
/// this one.
pub const SEND_TAG: &str = "Send";

/// The tag of the output that is a send to an instance of an open machine
/// (docs/adr/0214, the amendment of 2026-12-09, S17): the machine, the id of
/// the instance and the event.
pub const SEND_INSTANCE_TAG: &str = "SendInstance";

/// The value of a variant that carries none, Variants.tla's `UNIT`, as TLC
/// prints it.
pub const UNIT_VALUE: &str = "U_OF_UNIT";

/// The prefix of the definitions a document's own module gives the constants
/// of [`SEMANTICS`] by (`DocStates` for `States`).
pub const DOCUMENT_PREFIX: &str = "Doc";

/// The modules a document's model may not be named as: the semantics, and the
/// standard modules TLC, Apalache and tlapm find before any module beside it.
pub(super) const TAKEN_MODULE_NAMES: [&str; 20] = [
    SEMANTICS,
    iteration::MODULE,
    iteration::DEFINED_MODULE,
    "DocumentTables",
    "Values",
    "Checked",
    "Map",
    "Effects",
    "AppendixDTimed",
    "Clock",
    "Apalache",
    "Variants",
    "Naturals",
    "Integers",
    "Sequences",
    "FiniteSets",
    "TLC",
    "NaturalsInduction",
    "SequenceTheorems",
    "TLAPS",
];

/// The `<history>` children of each state, by the state's number in the tables:
/// where each is written in the document (row and column), and its id.
type HistoriesByState = BTreeMap<u16, Vec<((u32, u32), String)>>;

/// What [`write()`] is asked for beside the document.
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
    /// The names of the events the other machines of a product send the
    /// document's machine (docs/adr/0214, D6), which the module's table of
    /// names holds too. A sender gives each its data, so no value is named
    /// for one, as one is for an event the environment gives.
    pub wired: &'a [String],
    /// The slots the flat module holds each queue in, where fewer than the
    /// document's capacity of it: the cutoff its runs are judged at
    /// (docs/adr/0156, D17).
    pub slots: Slots,
    /// The values the environment gives that an exploration names: the
    /// data of its events from outside, the values the deployment supplies
    /// and the inputs of the host's (docs/adr/0115, D15).
    pub given: Given<'a>,
    /// Whether the events carry their origin whatever the document reads: a
    /// member of a product that holds an open machine, so that an event on a
    /// wire is of one shape at both ends (docs/adr/0214, the amendment of
    /// 2026-12-09, S13).
    pub originated: bool,
    /// Whether the model composes the child sessions the document's
    /// `<invoke>`s of a SCXML document start (docs/adr/0214, the amendment of
    /// 2026-12-09, S20 to S22): each `<invoke>` is then a child of its state,
    /// which Appendix D's `Invokers` holds, whether its child runs a field of
    /// the model's own, and a send to it the output the composition hands the
    /// child. Every other model refuses such an `<invoke>`, as one of one
    /// session.
    pub children: bool,
    /// The parties the document's machine is judged with, as the tables of
    /// the normal forms read them, and which of them it is (docs/adr/0156,
    /// D17, amended 2026-12-09): the members of its product and the children
    /// a member's model composes (docs/adr/0214, D6 and the amendment of
    /// 2026-12-09, S20). The data of an event another party sends it is each
    /// text the sender's sends can give, and the ids it generates stay apart
    /// from every text a party holds. None where no other party's document is
    /// read, the data of whose events from `wired` holds texts no table
    /// reads.
    pub product: Option<text_forms::Among<'a>>,
}

/// The values an exploration names for what the environment gives
/// (docs/adr/0115, D15), each set by the name it is given under, its values
/// written as JSON in the saved form: the data of an event from outside
/// (`payloads`), a value the deployment supplies, chosen once as the session
/// starts (`deployed`, docs/adr/0109, D12), and what is chosen again as each
/// turn opens (`sampled`): an input of the host's (docs/adr/0172, D6), the
/// turn's instant, and what the lifts into a variable read, the values a
/// text may read as by the variable and the refusals of one by the variable
/// that holds them (docs/adr/0163, D15); and the records the payload a host
/// verifies may read as, by the record's schema (`decoded`, docs/adr/0170,
/// the amendment of 2026-12-09, item 9). A value
/// that is no value of the kind it is given for is a problem of the
/// exploration (`manifest`), and a set that names what the document does
/// not hold is one too.
#[derive(Debug, Clone, Copy, Default)]
pub struct Given<'a> {
    /// The exploration's path, as a problem of it names it.
    pub manifest: &'a str,
    pub payloads: &'a [ExploredValues],
    pub deployed: &'a [ExploredValues],
    pub sampled: &'a [ExploredValues],
    /// The origins each event from outside may come with, by its name
    /// (docs/adr/0214, the amendment of 2026-12-09, S14).
    pub origins: &'a [ExploredOrigins],
    /// The records a payload a host-run invocation verifies may read as, by
    /// the alias of the schema `sce:payload` names (docs/adr/0170, the
    /// amendment of 2026-12-09, item 9).
    pub decoded: &'a [ExploredValues],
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
/// module, which the module extends, the text of its timed module, which
/// extends the module, and the tables and operators the text gives Appendix
/// D, as values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentModel {
    pub module: String,
    pub text: String,
    /// Appendix D evaluated over the document's tables ahead of the checker
    /// (docs/adr/0156, D17): the module Apalache reads, whose every step the
    /// document's module checks is AppendixD.tla's (`Refines`).
    pub flat: String,
    /// The module with the digital clock of `docs/formal/Clock.tla` beside
    /// the flat module's steps (docs/adr/0115, D15), which extends the module
    /// and checks that with the clock it still refines Appendix D
    /// (`TimedRefines`).
    pub timed: String,
    /// What the models of the document assume of the constants a run gives
    /// them (docs/adr/0156, D4): the module the flat module extends, and the
    /// only one a theorem of the flat module rests on (docs/adr/0179, D4).
    pub assumptions: String,
    pub tables: ModelTables,
}

/// What the name of a document's flat module adds to its module's name.
pub const FLAT_SUFFIX: &str = "Flat";

/// What the name of a document's timed module adds to its module's name.
pub const TIMED_SUFFIX: &str = "Timed";

/// What the name of a document's assumptions module adds to its module's
/// name.
pub const ASSUMPTIONS_SUFFIX: &str = "Assumptions";

impl DocumentModel {
    /// The name of the flat module, which the module extends.
    pub fn flat_module(&self) -> String {
        format!("{}{FLAT_SUFFIX}", self.module)
    }

    /// The name of the timed module, which extends the module.
    pub fn timed_module(&self) -> String {
        format!("{}{TIMED_SUFFIX}", self.module)
    }

    /// The name of the assumptions module, which the flat module extends.
    pub fn assumptions_module(&self) -> String {
        format!("{}{ASSUMPTIONS_SUFFIX}", self.module)
    }

    /// The Houdini entry of the flat module (docs/adr/0156, D9): the
    /// candidate invariants it defines, the actions of its `Next`, the bound
    /// within which every variable starts a step from any value of its type
    /// and its configuration, the verdict
    /// among the candidates where the model was written with it
    /// (`w3c_verdict`). A models manifest declares it, names a run with a
    /// candidate taken out, and records the subset `formal models --record`
    /// finds.
    pub fn houdini_entry(&self, w3c_verdict: bool) -> super::houdini::Houdini {
        document_flat::houdini_entry(&self.flat_module(), &self.tables, w3c_verdict)
    }
}

/// A construct with no translation into the model, by kind. The list is
/// closed: what is not refused here is translated, and a construct the
/// generator meets that it neither translates nor names is refused as an
/// action or an expression it has no translation for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Construct {
    /// A data model other than `null`, `ecmascript` and `sce-static`, whose
    /// expressions have no translation here.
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
    /// An `<invoke>` of a child session or of a peer (a `scxml` or hybrid
    /// child, a Mesh request): the model runs one session, and calls a seam,
    /// or a host feature a standard seam states, as its contract allows
    /// (docs/adr/0170, the amendment in order step 8 and the amendment of
    /// 2026-12-09).
    Invoke,
    /// An `<invoke>` of a child session the model composes with a part it
    /// has no translation for, and why (docs/adr/0214, the amendment of
    /// 2026-12-09, S21).
    ChildInvoke(&'static str),
    /// A host-run `<invoke>` of the type `invoke_type` the model does not
    /// read as the call of a standard seam, and why: no standard seam states
    /// the feature, or the invocation writes what the call of the seam does
    /// not carry (docs/adr/0170, the amendment of 2026-12-09).
    HostInvoke { invoke_type: String, why: String },
    /// A host-run `<invoke>` that reads the bytes of its result as the record
    /// of the schema the document imports under the alias held, where the
    /// exploration names no record of it (docs/adr/0170, the amendment of
    /// 2026-12-09, item 9): no run reads the bytes as one.
    PayloadRecords(String),
    /// An `<invoke>` of an observer, which is read by nothing but the
    /// properties and invokes nothing.
    ObserverInvoke,
    /// An `<sce:action>` of a statechart that imports a seam: a breach of the
    /// call ends its block, a choice of the environment's that the block's one
    /// effect does not hold (docs/adr/0170, the amendment in order step 8,
    /// item 6).
    SeamAction,
    /// A call of a seam whose contract the model cannot read, and why
    /// (docs/adr/0170, the amendment in order step 8, item 6).
    SeamCall(String),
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
    /// A variable that holds the value of a view with no viewer
    /// (docs/adr/0151, D9), a field every expression reads.
    View(String),
    /// A variable that holds the value of a view with a viewer whose plan has
    /// no translation (docs/adr/0151, step 4 of its order): the view's id and
    /// why.
    ViewPlan { id: String, why: String },
    /// A host-run `<invoke>` whose completion data the exploration does not
    /// name (docs/adr/0156, D17): its completion arrives with no value the
    /// model could give it.
    HostAnswer(String),
    /// An event made with no value for a field its schema declares, by its
    /// name: a `<raise>`, which carries no data, or a `<send>` that names no
    /// pair of the field (docs/adr/0156, D17).
    UnsetField(String),
    /// An event the environment gives that carries the data its schema
    /// declares, by its name, whose values the exploration does not name
    /// (docs/adr/0115, D15): no run could give it.
    OutsideData(String),
    /// An event the environment gives whose schema declares a field of a
    /// kind the model holds no value of, by its name.
    OutsideUnheld(String),
    /// An event the environment gives to a document that reads
    /// `_event.origin`, by its name, whose origins the exploration does not
    /// name (docs/adr/0214, the amendment of 2026-12-09, S14).
    OutsideOrigin(String),
    /// A journal states take (`sce:takes`, docs/adr/0243, D5) of a machine
    /// read with no deployment, which alone says what events are entries of
    /// it: the journal and the states that take it.
    TakenUnplaced {
        journal: String,
        states: Vec<String>,
    },
    /// A journal states take that the machine its deployment places does not
    /// follow (`follows:`): the journal and the states that take it.
    TakenUnfollowed {
        journal: String,
        states: Vec<String>,
    },
    /// An event that is an entry of a journal a state takes and of another
    /// journal the machine follows (docs/adr/0243, D5): the model holds an
    /// event by its name, which names no journal, so it cannot hold one of
    /// them and hand the other. The event and the journals.
    TakenShared {
        event: String,
        journals: Vec<String>,
    },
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
    /// A `<send>` of a type no processor of the build serves, by the type
    /// (docs/adr/0214, D2): the site the generator reports as a `send-type`
    /// cause and the C lane refuses.
    UnservedSend(String),
    /// A `<cancel>` with a part the model has no translation for.
    Cancel(&'static str),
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
    /// A `<sce:lift>` into the variable `location` (docs/adr/0087, section
    /// 2.1; docs/adr/0163, D15) the model chooses nothing for: it reads no
    /// text, and holds what the text reads as, a value of the variable's
    /// kind or the refusal of the text, as a choice the environment makes as
    /// each turn opens (`Writer::lifted`). `why` is why it makes none here.
    Lift { location: String, why: &'static str },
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
            Construct::Invoke => f.write_str(
                "an <invoke> of a child session or of a peer: the model runs one session",
            ),
            Construct::HostInvoke { invoke_type, why } => write!(
                f,
                "a host-run <invoke> of `{invoke_type}`, which the model reads as the call of \
                 no standard seam: {why} (docs/adr/0170, the amendment of 2026-12-09)"
            ),
            Construct::PayloadRecords(schema) => write!(
                f,
                "a host-run <invoke> that reads a payload as the record `{schema}`, of which the \
                 exploration names no record (<sce:decoded schema>, docs/adr/0170, the \
                 amendment of 2026-12-09)"
            ),
            Construct::ObserverInvoke => f.write_str(
                "an <invoke> of an observer, which is read by nothing but the properties and \
                 invokes nothing",
            ),
            Construct::ChildInvoke(why) => write!(
                f,
                "an <invoke> of a child session {why} (docs/adr/0214, the amendment of \
                 2026-12-09, S21)"
            ),
            Construct::SeamAction => f.write_str(
                "an <sce:action> of a statechart that imports a seam: a breach of the call ends \
                 its block, which the block's one effect does not hold (docs/adr/0170, the \
                 amendment in order step 8, item 6)",
            ),
            Construct::SeamCall(why) => write!(
                f,
                "a call of a seam whose contract the model cannot read: {why} (docs/adr/0170, the \
                 amendment in order step 8, item 6)"
            ),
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
                "`{id}` holds the value of a view with no viewer, a field every expression \
                 reads, which the model would compute again after every statement that writes \
                 a table it binds (docs/adr/0151, D9)"
            ),
            Construct::ViewPlan { id, why } => write!(
                f,
                "`{id}` holds the value of a view whose plan has no translation into the \
                 model: {why} (docs/adr/0151, D7)"
            ),
            Construct::HostAnswer(id) => write!(
                f,
                "the host-run <invoke> `{id}` completes with data the exploration does not \
                 name (docs/adr/0156, D17)"
            ),
            Construct::UnsetField(event) => write!(
                f,
                "the event `{event}` is made with no value for a field its schema declares, \
                 and the model gives that field none (docs/adr/0156, D17)"
            ),
            Construct::OutsideData(event) => write!(
                f,
                "the event `{event}` comes from outside carrying the data its schema declares, \
                 and the exploration names no value of it (<sce:value> under its <sce:event>, \
                 docs/adr/0115, D15)"
            ),
            Construct::OutsideUnheld(event) => write!(
                f,
                "the event `{event}` comes from outside carrying a field of a kind the model \
                 holds no value of (docs/adr/0156, D17)"
            ),
            Construct::OutsideOrigin(event) => write!(
                f,
                "an event from outside whose origin the exploration names none of: `{event}` \
                 comes to a document that reads `_event.origin` (<sce:origin> under its \
                 <sce:event>, docs/adr/0214, the amendment of 2026-12-09, S14)"
            ),
            Construct::TakenUnplaced { journal, states } => write!(
                f,
                "the journal `{journal}` is taken by the states `{}` (sce:takes), and the \
                 machine is read with no deployment, which alone says what events are entries \
                 of it (docs/adr/0243, D5)",
                states.join("`, `")
            ),
            Construct::TakenUnfollowed { journal, states } => write!(
                f,
                "the journal `{journal}` is taken by the states `{}` (sce:takes), and the \
                 machine does not follow it (`follows:`), so no entry of it comes \
                 (docs/adr/0243, D5)",
                states.join("`, `")
            ),
            Construct::TakenShared { event, journals } => write!(
                f,
                "the event `{event}` is an entry of the journals `{}`, a state takes one of \
                 them, and the model holds an event by its name, which names no journal \
                 (docs/adr/0243, D5)",
                journals.join("`, `")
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
            Construct::UnservedSend(send_type) => write!(
                f,
                "{}, a processor no host of the build is declared to serve: declare it as \
                 `generate --host-processor` does, to `sce-codegen model` by the same flag \
                 and to a judge of properties as the `host-processors` of the exploration's \
                 <sce:machine>",
                crate::host_processor_analyzer::unserved_send(send_type)
            ),
            Construct::Cancel(part) => write!(f, "a <cancel> with {part}"),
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
            Construct::Lift { location, why } => write!(
                f,
                "a <sce:lift> into `{location}`: the model reads no text and chooses what the \
                 text reads as, a value or a refusal, as each turn opens (docs/adr/0163, D15), \
                 and {why}"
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

/// What the build that generates a statechart is given beside the document,
/// and each judge that reads the statechart is given alike (docs/adr/0156,
/// the amendment "a lift is a choice made as a turn opens", "A document is
/// read as its build reads it"), each as `sce-codegen generate` is given it:
/// the features that select the variant built (`--features`; ADR 0057 §6),
/// the directories a fragment is searched in (`--include-dir`), the types the
/// host serves (`--host-processor`, `--host-invoker`) and the deployment that
/// places the machine (`--deploy`). A command gives what its command line
/// holds of them, and a document that names the build of the machine it
/// explores gives what it names (the `features` and the `host-processors` of
/// an exploration's `<sce:machine>`; docs/adr/0214, D2). The default is a
/// build given none of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reading<'a> {
    /// The features the machine is built with; none where the document is
    /// read as written.
    pub features: Option<&'a [String]>,
    /// Where the document's preprocessors resolve a fragment by name, after
    /// the document's own directory.
    pub include_dirs: &'a [PathBuf],
    /// The Event I/O Processor types and the invoke types the host serves,
    /// as the command line declares them.
    pub host: HostDeclaration<'a>,
    /// The Event I/O Processor types the host serves beside those, as a
    /// document that names the build declares them, none of them one SCE
    /// keeps for itself (whoever read them holds them to
    /// [`crate::host_processor_analyzer::check_host_declarations`]). They
    /// reach the model with `host`, as one declaration
    /// ([`HostDeclaration::declare`]).
    pub host_processors: &'a [String],
    /// The deployment that places the machine, whose mutations of its model
    /// the build applies before it generates
    /// (`crate::apply_deploy_model_mutations`): the capacity its scheduler
    /// gives the event queue of a document that declares none among them.
    /// None where the machine is read as its document writes it.
    pub deployment: Option<&'a Path>,
}

impl<'a> Reading<'a> {
    /// This reading of the variant `features` select, or of the document as
    /// written where they are none.
    pub fn with_features(self, features: Option<&'a [String]>) -> Self {
        Self { features, ..self }
    }

    /// This reading of a document no deployment places: an observer of a
    /// properties document is a statechart of the judgement and no machine
    /// of the build.
    pub fn undeployed(self) -> Self {
        Self {
            deployment: None,
            ..self
        }
    }
}

/// The statechart at `path`, analysed as the generator receives it, so its
/// tables are the ones its code is printed from: where `reading` names
/// features, the variant of the document they select (ADR 0057 §6), read
/// through the projection `generate --features` reads, which holds the
/// selection to the document's feature model; where it names none, the
/// document as written, whose feature conditions [`write()`] refuses by name.
/// It is read by the parser a build reads its own statechart with
/// (`crate::statechart_parser`), under what `reading` gives it, and declared
/// the host surfaces every build declares and the ones `reading` names
/// ([`HostDeclaration::declare`]): the events a call of a seam raises are the
/// machine's whether the document names them or not, and a `<send>` of a
/// type the host is declared to serve is the host's from here on, as
/// `generate --host-processor` makes it (docs/adr/0214, D2). Where `reading`
/// names a deployment, the model is then the one `generate --deploy` renders
/// the machine from: the deployment's mutations are applied by the function
/// the build applies them with, after the same steps
/// (`crate::apply_deploy_model_mutations`), with no partition named, and the
/// documents of the deployment's other machines are read as this one is. A
/// deployment the build refuses is refused here, and so is a document the
/// deployment places no machine on, each as `placed` says. Every judge that
/// writes a document's model reads the document here, and `sce-codegen model`
/// too.
pub fn read_document(path: &str, reading: Reading<'_>) -> Result<SCXMLModel, Located<ForgeError>> {
    let mut parser = crate::statechart_parser(reading.include_dirs, reading.features);
    let mut model = parser.parse_file(path)?;
    crate::analyzer::analyze(&mut model, path);
    reading.host.declare(&mut model, reading.host_processors);
    if let Some(deployment) = reading.deployment {
        placed(&mut model, path, deployment, reading)?;
    }
    Ok(model)
}

/// Makes `model`, read from the document at `path`, the machine the
/// deployment at `deployment` places: the model `generate --deploy` renders
/// the machine from.
///
/// The build makes a machine's transport after it renders the machine, and it
/// is there that a document the deployment places no machine on is refused
/// (`crate::mesh::topology::build_resolved_targets`). A model is of the machine
/// and makes no transport, so that one refusal is asked for here, of the
/// function the transport asks: a document read under a deployment that does
/// not place it would else be modelled as written, and pass for deployed.
/// What else the transport refuses (a target no binding resolves, an event no
/// transport carries) is the build's judgement and is not made here.
///
/// A refusal is placed as the set a deployment places places it
/// (`crate::place_mesh_refusal`): one of a key of the deployment at that key,
/// one of a statement of the document on the statement, any other on the
/// document.
fn placed(
    model: &mut SCXMLModel,
    path: &str,
    deployment: &Path,
    reading: Reading<'_>,
) -> Result<(), Located<ForgeError>> {
    let file = deployment.display().to_string();
    let refusal =
        |refused: crate::mesh::error::MeshError| crate::set_machine_refusal(refused, &file, path);
    crate::apply_deploy_model_mutations(
        model,
        deployment,
        None,
        &crate::DocumentReading {
            include_dirs: reading.include_dirs,
            features: reading.features,
            ..crate::DocumentReading::default()
        },
    )
    .map_err(|refused| refusal(refused.source))?;
    let config =
        crate::mesh::deploy::parse_deploy(deployment).map_err(|refused| refusal(refused.into()))?;
    let machine = config.machine_key_for(&model.name);
    crate::mesh::topology::find_machine_bindings(&config, &machine)
        .map_err(|refused| refusal(refused.into()))?;
    // docs/adr/0243, D5: which events a state that takes a journal holds from
    // the machine is the deployment's to say, by the entries of each journal
    // the machine follows. Read where a state takes one, as the build reads a
    // followed machine's document.
    if model.states.values().any(|state| !state.takes.is_empty()) {
        let journals = crate::mesh::topology::followed_journal_entries(
            &machine,
            &config,
            deployment.parent().unwrap_or_else(|| Path::new("")),
            &crate::DocumentReading {
                include_dirs: reading.include_dirs,
                features: reading.features,
                ..crate::DocumentReading::default()
            },
        )
        .map_err(|refused| refusal(refused.into()))?;
        model.followed_journals = Some(journals);
    }
    Ok(())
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
    /// Each `<data>`'s id and type, in document order: of a `sce-static`
    /// document every kind its model holds (docs/adr/0156, D17), each as
    /// [`Ty::of_held`] reads it.
    pub(super) data: Vec<(String, Ty)>,
    /// Each enum a `sce-static` document imports, by the alias it imports it
    /// under, as a value of it is held ([`Held::of_enum`]): what a property
    /// names a variant by (`Alias.variant`). None of another data model.
    pub(super) enums: BTreeMap<String, Held>,
    /// Each row of the transitions, in the tables' order: a written
    /// transition by its source state's id and its position among that
    /// state's own transitions, as a run trace names a transition it took
    /// (docs/adr/0089); `None` for an initial or a default transition, which
    /// no microstep takes on an event or on none.
    pub(super) rows: Vec<Option<(String, u32)>>,
    /// The name of every event of the module's table of names, the event of
    /// no name among them (the empty name).
    pub(super) events: Vec<String>,
    /// The id of each state the machine leaves in the macrostep that enters
    /// it, so that no observation holds it (docs/adr/0214, the amendment of
    /// 2026-12-14, D25): one that, or an ancestor of which, has a transition
    /// present in every variant that waits for no event, no condition and no
    /// guard of the host's. Such a transition is enabled wherever the state
    /// is active, so the eventless transitions a macrostep selects there are
    /// never none and the macrostep goes on. A state left so only under a
    /// condition is not among them, though it may never be rested in too.
    pub(super) passing: BTreeSet<String>,
}

impl Facts {
    fn of(writer: &Writer<'_>) -> Self {
        let tables = writer.tables;
        Self {
            states: tables.states.iter().map(|row| row.id.clone()).collect(),
            data: if writer.statics.is_some() {
                writer.read_data.clone()
            } else {
                writer.variables.clone()
            },
            enums: match &writer.statics {
                Some(statics) => writer
                    .model
                    .imported_enums
                    .iter()
                    .map(|(alias, model)| {
                        let identity =
                            static_terms::enum_identity(&statics.scope.type_scope, alias);
                        (alias.clone(), Held::of_enum(alias, identity, model))
                    })
                    .collect(),
                None => BTreeMap::new(),
            },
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
            passing: passing_states(writer.model, tables.states.iter().map(|row| &row.id)),
        }
    }
}

/// Each of `states` that `model` leaves in the macrostep that enters it
/// ([`Facts::passing`]).
fn passing_states<'s>(
    model: &SCXMLModel,
    states: impl Iterator<Item = &'s String>,
) -> BTreeSet<String> {
    let leaves_at_once = |id: &str| {
        model.states.get(id).is_some_and(|state| {
            state.transitions.iter().any(|transition| {
                transition.event.trim().is_empty()
                    && transition.cond.trim().is_empty()
                    && transition.native_guard.trim().is_empty()
                    && transition.presence.is_none()
                    && transition.requires.is_none()
                    && transition.test_branch.is_none()
                    && transition.snapshot_branch.is_none()
            })
        })
    };
    states
        .filter(|id| {
            let mut at = Some(id.as_str());
            while let Some(state) = at {
                if leaves_at_once(state) {
                    return true;
                }
                at = model
                    .states
                    .get(state)
                    .and_then(|held| held.parent.as_deref());
            }
            false
        })
        .cloned()
        .collect()
}

/// [`write()`], and the [`Facts`] of the document a module beside the model
/// reads it by.
pub(super) fn write_with_facts(
    model: &SCXMLModel,
    document: &str,
    options: Options<'_>,
) -> Result<(DocumentModel, Facts), FormalError> {
    write_gathering(model, document, options).map(|(written, facts, _)| (written, facts))
}

/// [`write_with_facts`], and what the build gathered of the document for
/// the tables of the normal forms ([`text_forms::Gathered`]), which the
/// parties a machine is judged with read the data of an event the document
/// sends another by ([`text_forms::Parties`]).
pub(super) fn write_gathering(
    model: &SCXMLModel,
    document: &str,
    options: Options<'_>,
) -> Result<(DocumentModel, Facts, Gathered), FormalError> {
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
    writer.given = options.given;
    // docs/adr/0214, the amendment of 2026-12-09, S13: the events carry
    // their origin where the document reads it, or where the product the
    // machine is a member of holds an open machine. A document of another
    // data model reads none the model holds.
    writer.reads_origin = writer.statics.is_some() && reads_event_origin(model);
    writer.carriage = if writer.reads_origin || options.originated {
        Carriage::Originated
    } else {
        Carriage::Bare
    };
    writer.values.carriage = writer.carriage;
    writer.values.reads_origin = writer.reads_origin;
    writer.composes = options.children;
    writer.product = options.product;
    writer.read_algorithms(document);
    let module = options.module.unwrap_or(&model.name);
    writer.module_name(module);
    for name in options.events {
        writer.named_event("the events the environment gives", name);
        writer.environment.insert(name.to_string());
        writer.outside_data(name);
    }
    for name in options.wired {
        writer.named_event("the events a member of the product sends", name);
        writer.environment.insert(name.to_string());
        // docs/adr/0156, D17, amended 2026-12-09: where the parties are read
        // the tables read what the sender's sends of it give.
        if options.product.is_none() {
            writer.forms.foreign.insert(name.to_string(), WIRED_DATA);
        }
    }
    for named in options.given.origins {
        let at = named
            .line
            .map(|line| format!(" (line {line})"))
            .unwrap_or_default();
        if !options.events.contains(&named.name) {
            writer.problems.push(format!(
                "origins are named for the event `{}`{at}, which comes from outside in no run \
                 of the exploration",
                named.name
            ));
        } else if !writer.reads_origin {
            writer.problems.push(format!(
                "origins are named for the event `{}`{at}, and the document reads no event's \
                 origin (`_event.origin`)",
                named.name
            ));
        }
    }
    for given in options.given.payloads {
        if !options.events.contains(&given.name) {
            writer.problems.push(format!(
                "values are named for the data of the event `{}`{}, which comes from outside \
                 in no run of the exploration",
                given.name,
                given_at(given)
            ));
        }
    }
    let (text, flat) = writer.module(module, document, options.w3c_verdict, options.slots);
    writer.unclaimed();
    writer.children_alone();
    writer.values.calls = writer.calls.clone();
    // A bound the build gives another number by its name (`--limit`,
    // docs/adr/0050) is a cutoff of the model by that name (docs/adr/0156,
    // D17): the model is of the document as built with it, so a verdict that
    // holds holds within it.
    for (name, number) in crate::limits::applied() {
        writer.values.bounds.push(format!(
            "the limit `{name}` the model is built with ({number})"
        ));
    }
    if !writer.problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: options.given.manifest.to_string(),
            problems: std::mem::take(&mut writer.problems),
        });
    }
    if writer.refusals.is_empty() {
        let facts = Facts::of(&writer);
        let mut gathered = std::mem::take(&mut writer.forms);
        gathered.texts.extend(std::mem::take(&mut writer.texts));
        gathered.joins |= writer.joins;
        Ok((
            DocumentModel {
                module: module.to_string(),
                text,
                flat: flat.flat,
                timed: timed_text(module, document, writer.values.last_moment),
                assumptions: flat.assumptions,
                tables: std::mem::take(&mut writer.values),
            },
            facts,
            gathered,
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
    /// Each member of a JSON object of no schema it reads
    /// ([`ModelTables::json_reads`]).
    pub(super) json_reads: BTreeSet<MemberRead>,
}

/// The tables of the observer `model` under `prefix`, or every construct of
/// it with no translation. An observer is a statechart as a machine is and is
/// translated by the same rules, but for one: it is read by nothing but the
/// properties, so it sends nothing, and a `<send>` of it is refused. It takes
/// each event the machine takes, so its table of names holds `taken`, the
/// names of the machine's, beside its own, and its events carry their data
/// as the machine's do (`carriage`).
pub(super) fn observer_tables(
    model: &SCXMLModel,
    prefix: &str,
    taken: &[String],
    carriage: Carriage,
) -> Result<ObserverTables, Vec<Refusal>> {
    let tables = DocumentTables::of(model).map_err(|why| {
        vec![Refusal {
            place: "the document".to_string(),
            construct: Construct::Tables(why.to_string()),
        }]
    })?;
    let mut writer = Writer::new(model, &tables, Role::Observer, prefix);
    writer.carriage = carriage;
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
            json_reads: writer.values.json_reads,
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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ty {
    Int,
    Bool,
    /// An event, the variant of its name: what a property compares
    /// `_event.name` with (docs/adr/0115, D15). No `<data>` holds one.
    Name,
    /// A value of a `sce-static` document's kind other than an integer and a
    /// boolean, held in the form its model holds it (docs/adr/0156, D17):
    /// what a property reads of such a `<data>`, and a literal it compares
    /// one with. A document's own conditions read none through
    /// [`translate`]: a `sce-static` document's are computed
    /// (`super::static_terms`).
    Value(Held),
    /// `null`, the absent value of the optional value it is compared with
    /// (docs/adr/0055): what a property compares such a `<data>` with, and
    /// a translation of nothing else. No `<data>` holds one.
    Absent,
}

impl Ty {
    /// The type a value of the kind `held` is read as: an integer of any
    /// width and a boolean in the domain every translation reads, and every
    /// other kind as itself.
    pub(super) fn of_held(held: &Held) -> Self {
        match held {
            Held::Integer(_) => Ty::Int,
            Held::Boolean => Ty::Bool,
            other => Ty::Value(other.clone()),
        }
    }

    /// Whether a value of this type is beyond the integers, the booleans and
    /// the names of events, so that only a scope that reads one compares it
    /// ([`Scope::compare`]).
    fn beyond(&self) -> bool {
        matches!(self, Ty::Value(_) | Ty::Absent)
    }

    /// The type of a value of this type, as Apalache's type system (Snowcat)
    /// writes it.
    fn snowcat(&self) -> String {
        match self {
            Ty::Int => "Int".to_string(),
            Ty::Bool => "Bool".to_string(),
            Ty::Name => "$event".to_string(),
            Ty::Value(held) => held.snowcat(),
            Ty::Absent => static_terms::ABSENT_TYPE.to_string(),
        }
    }

    pub(super) fn word(&self) -> String {
        match self {
            Ty::Int => "an integer".to_string(),
            Ty::Bool => "a boolean".to_string(),
            Ty::Name => "an event name".to_string(),
            Ty::Value(held) => {
                let word = held.word();
                let article = if word.starts_with('o') { "an" } else { "a" };
                format!("{article} {word}")
            }
            Ty::Absent => "null".to_string(),
        }
    }
}

/// Whether two kinds of the one value an event carries are of one type
/// (docs/adr/0214, D2): of one type as Snowcat writes it, and of one
/// enumeration or one union where they are values of one, by the document
/// that declares it ([`Held`]'s equality).
pub(super) fn same_one_value(held: &Held, other: &Held) -> bool {
    held.snowcat() == other.snowcat()
        && match (held, other) {
            (Held::Enum { identity, .. }, Held::Enum { identity: of, .. })
            | (Held::Union { identity, .. }, Held::Union { identity: of, .. }) => identity == of,
            _ => true,
        }
}

/// The type of a record of `fields`, as Snowcat writes it, its fields in the
/// order of their names: one record type has one spelling, whatever order a
/// schema declares its fields in.
pub(super) fn record_type(fields: &[(String, Held)]) -> String {
    let mut typed: Vec<String> = fields
        .iter()
        .map(|(name, held)| format!("{name}: {}", held.snowcat()))
        .collect();
    typed.sort();
    format!("{{{}}}", typed.join(", "))
}

/// How TLA+ writes a value of a kind the model holds ([`Held`]): asked by the
/// judges alone, and no part of what a kind is.
pub(super) trait TlaForm {
    /// The longest sequence a value of this kind holds, 0 where it holds
    /// none: the code points of a text, the bytes of a byte string, the
    /// elements of a list, the entries of a map and the keys of a set, at any
    /// depth. How long a sequence a value of the kind's type must be given to
    /// reach every value of the kind (the bound of the Houdini entry of a flat
    /// module, `gen`).
    fn longest_sequence(&self) -> u32;

    /// The type of a value of this kind, as Snowcat writes it.
    fn snowcat(&self) -> String;

    /// The predicate of a value of this kind, of the value `value` writes: the
    /// kind's part of the document's type invariant.
    fn predicate(&self, value: &str, names: &mut Printer<'_>) -> String;

    /// A value of this kind, which a datamodel holds before its `<data>` are
    /// bound and an event's data where it is read under another event's name:
    /// read by no step, since binding writes every field first.
    fn start(&self) -> String;
}

impl TlaForm for Held {
    fn longest_sequence(&self) -> u32 {
        match self {
            Held::Integer(_) | Held::Boolean | Held::Enum { .. } => 0,
            Held::Record { fields, .. } => fields
                .iter()
                .map(|(_, held)| held.longest_sequence())
                .max()
                .unwrap_or(0),
            Held::Union { cases, .. } => cases
                .iter()
                .flat_map(|case| case.fields.iter().flatten())
                .map(|(_, held)| held.longest_sequence())
                .max()
                .unwrap_or(0),
            Held::Optional(inner) => inner.longest_sequence(),
            Held::Text { bound }
            | Held::Bytes { bound }
            | Held::JsonObject { bytes: bound, .. } => *bound,
            Held::List { elem, bound } | Held::Set { key: elem, bound } => {
                (*bound).max(elem.longest_sequence())
            }
            Held::Map { key, value, bound } => (*bound)
                .max(key.longest_sequence())
                .max(value.longest_sequence()),
        }
    }

    fn snowcat(&self) -> String {
        match self {
            Held::Integer(_) => "Int".to_string(),
            Held::Boolean => "Bool".to_string(),
            Held::Enum { .. } => "Str".to_string(),
            Held::Record { fields, .. } => record_type(fields),
            Held::Union { cases, .. } => {
                let alternatives: Vec<String> = cases
                    .iter()
                    .map(|case| {
                        let carried = case
                            .fields
                            .as_deref()
                            .map_or_else(|| "UNIT".to_string(), record_type);
                        format!("{}({carried})", case_tag(&case.variant))
                    })
                    .collect();
                alternatives.join(" | ")
            }
            Held::Optional(inner) => format!("Absent(UNIT) | Present({})", inner.snowcat()),
            Held::Text { .. } => static_terms::TEXT_TYPE.to_string(),
            Held::Bytes { .. } => static_terms::BYTES_TYPE.to_string(),
            Held::List { elem, .. } => format!("Seq({})", elem.snowcat()),
            Held::Map { key, value, .. } => {
                format!("Seq({})", entry_type(key, value))
            }
            Held::Set { key, .. } => format!("Seq({})", key.snowcat()),
            Held::JsonObject { .. } => static_terms::JSON_OBJECT_TYPE.to_string(),
        }
    }

    fn predicate(&self, value: &str, names: &mut Printer<'_>) -> String {
        predicate_within(self, value, 0, names)
    }

    fn start(&self) -> String {
        match self {
            Held::Integer(_) => "0".to_string(),
            Held::Boolean => "FALSE".to_string(),
            Held::Enum { variants, .. } => variants
                .first()
                .map_or_else(|| tla_string(""), |(name, _)| tla_string(name)),
            Held::Record { fields, .. } => start_of(fields),
            Held::Union { cases, .. } => cases.first().map_or_else(
                || "UNIT".to_string(),
                |case| {
                    format!(
                        "Variant({}, {})",
                        tla_string(&case_tag(&case.variant)),
                        case.fields
                            .as_deref()
                            .map_or_else(|| "UNIT".to_string(), start_of)
                    )
                },
            ),
            Held::Optional(_) => "Absent".to_string(),
            Held::Text { .. }
            | Held::Bytes { .. }
            | Held::List { .. }
            | Held::Map { .. }
            | Held::Set { .. } => "<<>>".to_string(),
            Held::JsonObject { .. } => "JsonObjectOf(<<>>)".to_string(),
        }
    }
}

/// The type of an entry of a map from `key` to `value`, as Snowcat writes it.
fn entry_type(key: &Held, value: &Held) -> String {
    format!("<<{}, {}>>", key.snowcat(), value.snowcat())
}

/// [`TlaForm::predicate`] of `held` inside `depth` lists, maps and sets, each
/// of which binds the name the predicate of what it holds reads it by: the
/// names one predicate binds, one inside another, are numbered by depth, so no
/// two of them are the same. The predicate of what one holds is an operator
/// given to IsList, IsMap or IsSet, defined by a name of `names`.
fn predicate_within(held: &Held, value: &str, depth: usize, names: &mut Printer<'_>) -> String {
    match held {
        Held::Integer(width) => format!("InWidth({}, {value})", tla_string(width.name())),
        Held::Boolean => format!("{value} \\in BOOLEAN"),
        Held::Enum { variants, .. } => {
            let names: Vec<String> = variants.iter().map(|(name, _)| tla_string(name)).collect();
            format!("{value} \\in {{{}}}", names.join(", "))
        }
        Held::Record { fields, .. } => {
            let each: Vec<String> = fields
                .iter()
                .map(|(name, held)| {
                    predicate_within(held, &format!("{value}.{name}"), depth, names)
                })
                .collect();
            format!("({})", each.join(" /\\ "))
        }
        Held::Union { cases, .. } => {
            let tags: Vec<String> = cases
                .iter()
                .map(|case| tla_string(&case_tag(&case.variant)))
                .collect();
            let mut each = vec![format!("VariantTag({value}) \\in {{{}}}", tags.join(", "))];
            for (case, tag) in cases.iter().zip(&tags) {
                if let Some(fields) = &case.fields {
                    let carried = format!("VariantGetUnsafe({tag}, {value})");
                    let held = Held::Record {
                        alias: case.variant.clone(),
                        identity: case.variant.clone(),
                        fields: fields.clone(),
                    };
                    each.push(format!(
                        "(VariantTag({value}) = {tag} => {})",
                        predicate_within(&held, &carried, depth, names)
                    ));
                }
            }
            format!("({})", each.join(" /\\ "))
        }
        Held::Optional(inner) => format!(
            "(IsPresent({value}) => {})",
            predicate_within(
                inner,
                &format!("VariantGetUnsafe(\"Present\", {value})"),
                depth,
                names
            )
        ),
        Held::Text { bound } => format!("IsText({value}, {bound})"),
        Held::Bytes { bound } => format!("IsBytes({value}, {bound})"),
        Held::JsonObject { bytes, members, .. } => {
            format!("IsJsonObject({value}, {bytes}, {members})")
        }
        Held::List { elem, bound } => {
            let item = HeldPart::of(elem, format!("held_item{depth}"), depth, names);
            defining(
                &[item.operator()],
                &format!("IsList({value}, {bound}, {})", item.name),
            )
        }
        Held::Map {
            key,
            value: of,
            bound,
        } => {
            let key = HeldPart::of(key, format!("held_key{depth}"), depth, names);
            let of = HeldPart::of(of, format!("held_value{depth}"), depth, names);
            defining(
                &[key.operator(), of.operator()],
                &format!("IsMap({value}, {bound}, {}, {})", key.name, of.name),
            )
        }
        Held::Set { key, bound } => {
            let key = HeldPart::of(key, format!("held_key{depth}"), depth, names);
            defining(
                &[key.operator()],
                &format!("IsSet({value}, {bound}, {})", key.name),
            )
        }
    }
}

/// What a list, a map or a set holds at one of its parts (an element, a key or
/// a value): the predicate of the part's kind as an operator of a name of its
/// own ([`predicate_within`]).
struct HeldPart {
    name: String,
    /// The part as the predicate reads it.
    part: String,
    /// The type of the part, as Snowcat writes it.
    ty: String,
    holds: String,
}

impl HeldPart {
    /// The predicate of a part of the kind `held`, read as `part`, of a list,
    /// a map or a set inside `depth` others.
    fn of(held: &Held, part: String, depth: usize, names: &mut Printer<'_>) -> Self {
        Self {
            name: names.fresh("Held"),
            ty: held.snowcat(),
            holds: predicate_within(held, &part, depth + 1, names),
            part,
        }
    }

    fn operator(&self) -> NamedOperator<'_> {
        NamedOperator {
            name: &self.name,
            parameters: vec![(&self.part, &self.ty)],
            answers: "Bool",
            body: &self.holds,
        }
    }
}

/// The record of `fields` that no step reads, each field a value of its kind
/// ([`TlaForm::start`]).
fn start_of(fields: &[(String, Held)]) -> String {
    let each: Vec<String> = fields
        .iter()
        .map(|(name, held)| format!("{name} |-> {}", held.start()))
        .collect();
    format!("[{}]", each.join(", "))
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

/// Why an argument of a host call that would translate is refused outside the
/// `sce-static` data model: only a document of that data model writes one, and
/// its model translates it (docs/adr/0156, D17).
const HOST_ARGUMENT: &str = "an argument of a host call, which only a document of the \
     sce-static data model writes and its model translates (docs/adr/0156, D17)";

/// Why an input (`sce:direction="in"`, docs/adr/0172, D1) is refused, at its
/// `<data>` and at every read of it: a model chooses its value anew as each
/// turn opens (D6), from the values the exploration names, or from every
/// value of a `bool`, an enum or a declared range; of any other kind no run
/// explores every value.
const INPUT: &str = "a value of the host's, which a model chooses anew as each turn opens \
     (docs/adr/0172, D6), of a kind and range no run explores whole, and the exploration \
     names no value of it (<sce:sampled data>)";

/// Why a read of the turn's instant, `_x.now_ms` (docs/adr/0172, D3), is
/// refused in a `sce-static` document, the one data model that declares it:
/// as [`INPUT`], a model chooses it as each turn opens, never below the
/// last (D6), from the moments the exploration names, and it names none.
const INSTANT: &str = "the turn's instant, which a model chooses as each turn opens, never \
     below the last (docs/adr/0172, D6), from the moments the exploration names, and it names \
     none (<sce:sampled data=\"_x.now_ms\">)";

/// What the id of each field the model holds the choice of a lift under
/// begins with (docs/adr/0163, D15), the variable its lifts write following:
/// no `<data>` of a document the model translates has such an id, since a
/// variable's id does not begin with `_` and a document that declares one
/// is refused where it is read (docs/adr/0213).
pub(super) const LIFT_DATA_PREFIX: &str = "_x_lift_";

/// The field of a lift's choice that says whether a lift of the turn took it:
/// a run that took one is no run a lane replays until a text is shown to read
/// so (`super::behaviour::scenario`).
pub(super) const LIFT_TAKEN_FIELD: &str = "taken";

/// The field of a lift's choice that says whether the text is read, and so
/// which of the two after it the lift writes: the value it reads as, or the
/// refusal of it ([`LIFT_REFUSAL_FIELD`]).
pub(super) const LIFT_READ_FIELD: &str = "read";

/// The field of a lift's choice that holds the refusal of a text that is
/// not read.
pub(super) const LIFT_REFUSAL_FIELD: &str = "refusal";

/// Why a `<sce:lift>` is refused where the exploration names no value for
/// the variable it writes: a record a text reads as is of a kind no run
/// explores whole.
const LIFT_UNNAMED: &str = "the exploration names no value the text may read as \
     (<sce:sampled data> of the variable)";

/// Why an observer's `<sce:lift>` is refused, as a value the environment
/// would give it is ([`OBSERVER_GIVEN`]).
const LIFT_OBSERVED: &str = "no environment gives an observer a text: it reads the machine's \
     observations alone (docs/adr/0115, D15)";

/// Why the lifts into one variable are refused where they write their
/// refusals to two: the model holds one choice a turn for the variable, a
/// value or the refusal of one variable.
const LIFT_REFUSALS: &str = "its lifts write their refusals to more than one variable, which \
     the one choice of a turn does not hold";

/// Why a `<data>` the deployment supplies (`sce:from="deployment"`,
/// docs/adr/0109, D12) is refused: it holds a value of its type from the
/// start that no document writes, which a model chooses when the session
/// starts, from the values the exploration names, or from every value of a
/// `bool` or an enum; of any other kind no run explores every value.
const DEPLOYED: &str = "a value the deployment supplies (docs/adr/0109, D12), which a model \
     chooses when the session starts, of a kind no run explores whole, and the exploration \
     names no value of it (<sce:deployed data>)";

/// Why an observer's `<data>` the environment would give, a value the
/// deployment supplies or an input, is refused: an observer reads the
/// machine's observations alone (docs/adr/0115, D15), and no environment
/// gives it a value.
const OBSERVER_GIVEN: &str = "a value the environment gives, which no environment gives an \
     observer: it reads the machine's observations alone (docs/adr/0115, D15)";

/// Why an open value (`sce:from="open"`, docs/adr/0206, D1) is refused: it
/// holds a value of its range for the machine's life that no document writes,
/// which a model reads as a constant over that range (D6), a reading no
/// translation writes yet.
const OPENED: &str = "a value whoever opens the machine gives (docs/adr/0206, D1), which a \
     model would read as a constant over its range, a reading no translation writes yet";

/// The name of the block that binds every `<data>` of a `sce-static`
/// document when the session starts (`DocBindData`): no state's id, and no
/// name a handler's or a transition's block is written by.
const BIND_BLOCK: &str = "datamodel";

/// The event a statement or a condition that fails raises, on the internal
/// queue, where the document declares it (Effects.tla's `Failed`).
const ERROR_EXECUTION: &str = "error.execution";

/// The event a send no target takes raises, on the internal queue, where the
/// document declares it: the value its `targetexpr` computed is none its
/// `sce:targets` declare, or names nothing. A product gives it a sender
/// whose send to an instance the router has no room to bind
/// (docs/adr/0214, the amendment of 2026-12-09, S18).
pub const ERROR_COMMUNICATION: &str = "error.communication";

/// The target that names the session's internal queue.
const INTERNAL_TARGET: &str = "#_internal";

/// The text that names no target, as every lane reads the value of a
/// `targetexpr` (the Rust runtime's `is_unreachable_target`).
const UNDEFINED_TARGET: &str = "undefined";

/// What a value of `sce:targets` ends with that is the one route to every
/// instance of an open machine (docs/adr/0113, D2).
const INSTANCE_ROUTE: &str = "/{instance}";

/// What a route of the Mesh begins with, the machine's name after it, as
/// the address of a session a product delivers an event from does
/// (docs/adr/0214, the amendment of 2026-12-09, S14).
pub const MESH_PREFIX: &str = "mesh://";

/// The most characters of an instance's id (`origin_instance`,
/// `backends/rust/runtime/src/helpers/send.rs`).
const INSTANCE_ID_LONGEST: usize = 64;

/// The code points an instance's id is made of, `A-Z a-z 0-9 . _ -`, as a
/// TLA+ set (`origin_instance`, `backends/rust/runtime/src/helpers/send.rs`).
const INSTANCE_ID_CODES: &str = "({45, 46, 95} \\cup 48..57 \\cup 65..90 \\cup 97..122)";

/// What follows the id in the address of an instance (`instance_address`,
/// `backends/rust/runtime/src/helpers/send.rs`; docs/adr/0116, the amendment
/// of 2026-12-28). None of the characters of an id is the `;` two of the forms
/// begin with, so a text is of one form at most.
#[derive(Debug, Clone, Copy)]
enum AddressForm {
    /// Nothing: the address does not say for whom it was given.
    Unsaid,
    /// `;for=nobody`.
    Nobody,
    /// `;for=` and a person's tag, base64url of 16 bytes in its one spelling.
    Person,
}

impl AddressForm {
    const EVERY: [Self; 3] = [Self::Unsaid, Self::Nobody, Self::Person];

    /// The code points of a tag, `A-Z a-z 0-9 _ -`, as a TLA+ set.
    const TAG_CODES: &'static str = "({45, 95} \\cup 48..57 \\cup 65..90 \\cup 97..122)";

    /// The last code points a tag may end in, `A Q g w`: the ones whose four
    /// bits past the 16 bytes are none.
    const TAG_ENDS: &'static str = "{65, 81, 103, 119}";

    /// How many characters follow the id.
    fn length(self) -> usize {
        match self {
            Self::Unsaid => 0,
            Self::Nobody => ";for=nobody".len(),
            Self::Person => ";for=".len() + 22,
        }
    }

    /// The condition under which `to`, whose first `route` characters are a
    /// route, is an id and this form after them.
    fn is(self, to: &str, route: usize) -> String {
        let after = self.length();
        let end = match after {
            0 => format!("Len({to})"),
            after => format!("(Len({to}) - {after})"),
        };
        let id = format!(
            "Len({to}) > {} /\\ Len({to}) <= {} /\\ (\\A i \\in {}..{end} : {to}[i] \\in \
             {INSTANCE_ID_CODES})",
            route + after,
            route + INSTANCE_ID_LONGEST + after,
            route + 1
        );
        let said = |text: &str| {
            let last = after - text.len();
            format!(
                "SubSeq({to}, Len({to}) - {}, Len({to}) - {last}) = {}",
                after - 1,
                static_terms::code_points(text)
            )
        };
        match self {
            Self::Unsaid => format!("({id})"),
            Self::Nobody => format!("({id} /\\ {})", said(";for=nobody")),
            Self::Person => format!(
                "({id} /\\ {} /\\ (\\A i \\in (Len({to}) - 21)..Len({to}) : {to}[i] \\in {}) /\\ \
                 {to}[Len({to})] \\in {})",
                said(";for="),
                Self::TAG_CODES,
                Self::TAG_ENDS
            ),
        }
    }

    /// How many characters follow the id of `to`, an address of any form: by
    /// where its `;` is.
    fn after_the_id(to: &str) -> String {
        let [person, nobody] = [Self::Person, Self::Nobody].map(|form| form.length());
        let at = |after: usize| {
            format!(
                "Len({to}) > {after} /\\ {to}[Len({to}) - {}] = 59",
                after - 1
            )
        };
        format!(
            "(IF {} THEN {person} ELSE IF {} THEN {nobody} ELSE 0)",
            at(person),
            at(nobody)
        )
    }
}

/// Why a pair of a `<send>`'s data is refused where its event's schema
/// declares no field of its name, or the event has no schema of fields.
const NO_SCHEMA_FIELD: &str =
    "a <param> or a name of its namelist its event's schema declares no field for";

/// Why a `<send>` is refused whose event's schema declares a field of a
/// kind no translation writes.
const UNHELD_DATA: &str =
    "data of a kind whose form (docs/adr/0156, D17) no translation writes yet";

/// Why a `sce-static` document's `<send>` of one value (docs/adr/0214, D2)
/// is refused where the event is also given in another form: its schema
/// declares fields, the document raises it or sends it with no value or with
/// a value of another kind, the environment gives it, or the platform does,
/// as it does each answer of a seam's call.
/// A variant carries one type, so every value of the event is of one kind.
const ONE_VALUE_ELSEWHERE: &str =
    "one value of an event the document, its environment or the platform also gives in another \
     form";

/// Why a `sce-static` document's `<send>` of one value is refused whose
/// event an `eventexpr` computes (docs/adr/0214, D2): a lane says the data of
/// the events its document names (`events_with_data`).
const ONE_VALUE_COMPUTED_NAME: &str = "one value of an event an eventexpr computes";

/// Why a `sce-static` document's `<send>` of one value is refused whose
/// value may be absent or is of a kind that is no integer, boolean,
/// enumeration, text or byte string (docs/adr/0214, D2): every lane's wire
/// spells a value of those kinds in its saved form, which a run says, and no
/// other kind is carried as one value.
const ONE_VALUE_KIND: &str = "one value that may be absent, or of a kind that is no integer, \
     boolean, enumeration, text or byte string";

/// Why a `sce-static` document's `<send>` is refused whose `<content>` body
/// is an XML document (docs/adr/0214, D2), whose DOM no model holds.
const XML_CONTENT: &str = "a <content> that is an XML document";

/// What a target that names a session by its id begins with (docs/adr/0214,
/// S9).
const SESSION_TARGET_PREFIX: &str = "#_scxml_";

/// What a target that names a session by its location begins with, the id
/// percent-encoded after it (the location a session publishes, docs/adr/0090).
const SESSION_LOCATION_PREFIX: &str = "sce://scxml/";

/// Why a `sce-static` document's `<send>` is refused whose target names a
/// session by its location where the location decodes to no text
/// (docs/adr/0214, S11): an escape that is not `%` and two hex digits, or
/// bytes that are no UTF-8 text.
const LOCATION_UNDECODED: &str = "a session's location that decodes to no text";

/// The field of the datamodel the model holds the session's id under
/// (docs/adr/0214, S10), where a target of the document names a session by a
/// non-empty id: no `<data>` of a document is held under it, since a
/// variable's id does not begin with `_` and a document that declares one
/// is refused where it is read (docs/adr/0213).
pub(super) const SESSION_DATA: &str = "_x_sessionid";

/// Whether `field` of a document's datamodel is one of the model's own, no
/// variable a run says (docs/adr/0214, S12): the session's id, the turn's
/// instant, what the lifts into a variable read and whether a child runs
/// (the amendment of 2026-12-09, S22).
pub(super) fn is_model_own(field: &str) -> bool {
    field == SESSION_DATA
        || field == INSTANT_DATA
        || field.starts_with(LIFT_DATA_PREFIX)
        || field.starts_with(INVOKED_DATA_PREFIX)
}

/// What the field of the datamodel begins with that the model holds whether
/// the child of an `<invoke>` it composes runs under, the `<invoke>`'s place
/// among those it composes after it, from 1 (docs/adr/0214, the amendment of
/// 2026-12-09, S22): no `<data>` of a document is held under it, one declared
/// so being refused by its id ([`INVOKED_TAKEN`]).
pub(super) const INVOKED_DATA_PREFIX: &str = "_x_invoked_";

/// Why a `<data>` whose id begins with [`INVOKED_DATA_PREFIX`] is refused: the
/// model holds whether a child runs under such a field of the datamodel.
const INVOKED_TAKEN: &str = "an id of the fields the model holds whether a child runs under \
     (docs/adr/0214, the amendment of 2026-12-09, S22)";

/// The text of an event's origin that has none (docs/adr/0214, the amendment
/// of 2026-12-09, S14): an event raised or given by the platform, or one a
/// session sends out, whose origin the product gives it where it delivers it.
pub const NO_ORIGIN: &str = "<<>>";

/// How a model's events carry their data (docs/adr/0214, the amendment of
/// 2026-12-09, S13): the variant of an event's name carries its data alone,
/// or the record of its data and its origin, where the document reads
/// `_event.origin` or is a member of a product that holds an open machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Carriage {
    /// The variant carries the event's data, `UNIT` where it has none.
    #[default]
    Bare,
    /// The variant carries `[data |-> D, origin |-> O]`, `O` the code
    /// points of the event's origin, empty where it has none.
    Originated,
}

impl Carriage {
    /// The value a variant of an event carries whose data are `data` and
    /// whose origin is `origin`, each a TLA+ value.
    pub fn value(self, data: &str, origin: &str) -> String {
        match self {
            Carriage::Bare => data.to_string(),
            Carriage::Originated => format!("[data |-> {data}, origin |-> {origin}]"),
        }
    }

    /// The data of an event the variant's value `value` carries.
    pub fn data(self, value: &str) -> String {
        match self {
            Carriage::Bare => value.to_string(),
            Carriage::Originated => format!("{value}.data"),
        }
    }

    /// The type of the value a variant of an event carries whose data are of
    /// the type `data`, as Snowcat writes it.
    pub fn snowcat(self, data: &str) -> String {
        match self {
            Carriage::Bare => data.to_string(),
            Carriage::Originated => {
                format!("{{data: {data}, origin: {}}}", static_terms::TEXT_TYPE)
            }
        }
    }

    /// The event `name` carrying no data and no origin, as a model writes it:
    /// an event the document raises, or the platform gives.
    pub fn event(self, name: &str) -> String {
        self.event_from(name, NO_ORIGIN)
    }

    /// The event `name` carrying no data, from the origin `origin`, a TLA+
    /// text: an event the platform gives that names where it comes from, as
    /// the router's error.communication names the sender's machine
    /// (docs/adr/0214, the amendment of 2026-12-09, S18).
    pub fn event_from(self, name: &str, origin: &str) -> String {
        format!(
            "Variant({}, {})",
            tla_string(&event_tag(name)),
            self.value("UNIT", origin)
        )
    }
}

/// `text` percent-encoded as the runtime writes a session's id into its
/// location (RFC 3986): each unreserved character as it stands, and every
/// other byte of its UTF-8 `%` and two upper-case hex digits
/// (`url_encode`, `backends/rust/runtime/src/helpers/url_encoding.rs`).
fn percent_encoded(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push('%');
            encoded.push(char::from(HEX[usize::from(byte >> 4)]));
            encoded.push(char::from(HEX[usize::from(byte & 0x0F)]));
        }
    }
    encoded
}

/// Why an `<invoke>` of a child session the model composes is refused
/// (docs/adr/0214, the amendment of 2026-12-09, S21): the document it starts
/// is computed, or chosen among candidates.
const CHILD_COMPUTED: &str = "whose document `srcexpr` or `typeexpr` computes";

/// Why an `<invoke>` of another type than SCXML's and `sce:seam` is refused
/// where the model composes children: the model runs no session of it.
const CHILD_OTHER_TYPE: &str = "of a type other than SCXML's, whose session the model does not run";

/// Why an `<invoke>` whose child is written in `<content>`, taken from the
/// standard library or named by a location other than a file is refused: the
/// model is of documents beside the one that invokes them.
const CHILD_NOT_BESIDE: &str =
    "written in <content>, taken from the standard library or named by no file beside the \
     document that invokes it";

/// Why an `<invoke>` that writes no `id`, or holds it in a location, is
/// refused: `#_<id>` and `done.invoke.<id>` name a child by the id written.
const CHILD_UNNAMED: &str = "of no written `id`, or whose id `idlocation` holds";

/// Why an `<invoke>` that hands its child values is refused.
const CHILD_HANDED: &str = "that hands its child values (`<param>`, `namelist`)";

/// Why an `<invoke>` that forwards the events its session takes is refused.
const CHILD_FORWARDED: &str = "that forwards every event its session takes (`autoforward`)";

/// Why an `<invoke>` with a `<finalize>` is refused.
const CHILD_FINALIZED: &str = "with a <finalize>";

/// Why an `<invoke>` of an id another of the document writes is refused: the
/// runtime reaches the first of them by the id.
const CHILD_TWICE: &str = "of an `id` another <invoke> of the document writes";

/// Why an `<invoke>` of a document that reads an event's origin is refused:
/// the model gives the events between a session and its child no origin.
const CHILD_ORIGIN: &str = "of a document that reads an event's origin (`_event.origin`)";

/// Why a send to a child the model composes is refused whose event
/// `eventexpr` computes: the child's table of names holds the events sent it
/// by name (docs/adr/0214, the amendment of 2026-12-09, S21).
const CHILD_SEND_COMPUTED: &str = "an event `eventexpr` computes, to a child session";

/// Why a send to a child from an `<onexit>` is refused (docs/adr/0214, the
/// amendment of 2026-12-09, S24): the runtime delivers it before the child is
/// cancelled or not as the states exit in order, which a step does not hold
/// apart.
const CHILD_SEND_EXIT: &str = "a target that names a child session, in an <onexit>, which the \
     runtime delivers before the child is cancelled or not as the states exit in order \
     (docs/adr/0214, the amendment of 2026-12-09, S24)";

/// Why a document that sends to a child and, with no delay, to its own
/// external queue is refused (docs/adr/0214, the amendment of 2026-12-09,
/// S24): the runtime puts the child's answers there before the sends its
/// block makes after the hand-off, and a step puts its own there as it ends.
const CHILD_SEND_ORDER: &str = "a target that names a child session, beside one with no delay \
     to the session's own external queue, whose order with the child's answers a step does not \
     hold (docs/adr/0214, the amendment of 2026-12-09, S24)";

/// The document the `<invoke>` `info` starts, where it names a file beside
/// the invoking document by its `src` (docs/adr/0214, the amendment of
/// 2026-12-09, S21): its `src` with no `file:` before it. None for a child
/// written in `<content>` or taken from the standard library, which the
/// parser reads in place (`ScxmlInvokeInfo::inline_child`), one a
/// deployment places on another machine, and a location of another scheme.
pub(super) fn child_src(info: &crate::model::ScxmlInvokeInfo) -> Option<String> {
    if info.inline_child.is_some() || info.remote_mesh_target.is_some() {
        return None;
    }
    let src = info.src.trim();
    let path = src
        .strip_prefix("file://")
        .or_else(|| src.strip_prefix("file:"))
        .unwrap_or(src);
    if path.is_empty() || path.starts_with('#') || path.contains(':') {
        return None;
    }
    Some(path.to_string())
}

/// Why a `sce-static` document's `<send>` is refused whose `targetexpr` may
/// compute a peer of a deployment, or an instance of an open machine the
/// model holds no output for (docs/adr/0214, D2): no data model's judge takes
/// a peer among `sce:targets`, and an instance is an output only where the
/// route names one machine and the send is the session's own, not a
/// processor's of the host (the amendment of 2026-12-09, S17).
const COMPUTED_PEER: &str =
    "a targetexpr that may name a peer of a deployment or an instance of an open machine";

/// Why a `<send>` is refused whose target the SCXML Event I/O Processor
/// cannot address: every lane raises error.execution for it, which is
/// another statement.
const UNADDRESSED_TARGET: &str = "a target the SCXML Event I/O Processor cannot address";

/// Why a `sce-static` document's `<send>` is refused whose `eventexpr`
/// reads its name from a place that may hold a text the document does not
/// write (docs/adr/0214, D2): the events of a model are the ones its
/// document writes, and a text such a place holds may be any.
const COMPUTED_EVENT: &str = "an eventexpr that is no choice among names the document writes";

/// Why a fact said into the journal (`<send type="sce:journal">`) is refused
/// that names what no entry has (docs/adr/0214, D5; docs/adr/0114, D1): where
/// a document is read each is refused already, so a model that holds one was
/// built some other way.
const JOURNAL_PART: &str = "a target, a delay, an id, a namelist or a <content> on a fact said \
                            into the journal";

/// How [`Writer::composed`] composes a statement onto the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Composition {
    /// The statements of one block: one that fails ends the block
    /// (Effects.tla's `FailureEndsBlock`).
    Block,
    /// Each runs whatever the ones before it did, as each `<data>` is bound.
    EachAlone,
}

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
    /// Each `<send>` with a delay and each `<cancel>`, in the order run
    /// (Effects.tla's timers).
    pub timers: Vec<Timer>,
    /// Each `<sce:action>` in order: the call it makes. A call changes no
    /// value and puts nothing on a queue, so the second encoding
    /// (`super::document_jani`) writes nothing of it.
    pub calls: Vec<Call>,
}

/// A timer a block sets (Effects.tla's `$timer`): a send with a delay, its
/// event the sequence of its name's tokens, the id it is made under where
/// the document names one and the delay its `delay` writes, or the cancel
/// of every send pending under an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Timer {
    Delay {
        event: Vec<String>,
        id: Option<String>,
        delay: String,
    },
    Cancel(String),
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
    /// `DocBindData`: the block that binds every `<data>` when the session
    /// starts, where one computes a value (a `sce-static` document's), and
    /// none where the datamodel starts as `DocData0` writes it.
    pub bind: Option<String>,
    /// The kind of each `<data>` of a `sce-static` document, in the order they
    /// are bound, whose blocks and conditions are written as the computations
    /// of `docs/formal/Checked.tla` (docs/adr/0156, D17) and not as the terms
    /// of `data`, `guards` and `blocks`, which it leaves empty; none for a
    /// document of another data model.
    pub typed: Option<Vec<(String, Held)>>,
    /// Whether every lane writes the document's variables in the saved form
    /// after each step, which a run trace and a scenario of it then say
    /// (docs/adr/0156, D17): a `sce-static` document whose state a saved
    /// state holds (`static_lowering::saved_shape_text`), whose variables
    /// every lane has the writers of, and no other.
    pub data_saved: bool,
    /// The fields of the data of each event of a `sce-static` document whose
    /// schema declares fields the model holds, each with its kind in the
    /// schema's order, by the event's name: what a scenario writes the data of
    /// an event it takes by (docs/adr/0156, D17). An event of no field, or of
    /// a field the model does not hold, is not here.
    pub payloads: BTreeMap<String, Vec<(String, Held)>>,
    /// The kind of the one value each event a `sce-static` document sends
    /// with a `<content>` that is no record carries, by the event's name
    /// (docs/adr/0214, D2): the type of the event's data, and what a scenario
    /// writes the data of an event it takes by.
    pub one_values: BTreeMap<String, Held>,
    /// The arguments of each call of the host a `sce-static` document makes
    /// with arguments, by the operation's name: each argument with its kind
    /// where the model holds the kind of every one, the kind of the place or
    /// the field it is the value of, or else of the parameter the host
    /// declares for it ([`Held::of_argument`]), and none where it does not
    /// (docs/adr/0156, D17).
    pub call_arguments: BTreeMap<String, Option<Vec<(String, Held)>>>,
    /// Each integer literal the module writes that TLC cannot hold, past a
    /// signed 32-bit integer's range: TLC refuses such a numeral where it reads
    /// the module, so a run of TLC is refused by its name, and Apalache reads
    /// it whole (docs/adr/0156, D17).
    pub past_tlc: Vec<i128>,
    /// Each state that calls a seam, in document order (docs/adr/0170, the
    /// amendment in order step 8): `DocInvokers` holds them, and the states
    /// of the children the model composes ([`Self::children`]).
    pub invokers: Vec<String>,
    /// The id of each `<invoke>` whose call waits (docs/adr/0243, D1), in
    /// document order: its completion is held until a step of the
    /// environment puts it on the external queue (AppendixD.tla's
    /// `Complete`), so the flat module holds at most this many at once.
    pub awaiting: Vec<String>,
    /// `DocTakers` (docs/adr/0243, D5): the states that take each entry of a
    /// journal a state takes, by the entry's event, each an event of
    /// `events`: such an event comes from outside only while one of them is
    /// active (AppendixD.tla's `Handed`). Empty for a document that takes no
    /// journal.
    pub takers: BTreeMap<String, BTreeSet<String>>,
    /// A seam the document calls explores integers: its calls read the
    /// constant `IntValues`, which the assumptions module declares.
    pub seam_integers: bool,
    /// A seam the document calls explores byte strings or texts: its calls
    /// read the constants `ByteValues` and `MaxBytesLength`, which the
    /// assumptions module declares.
    pub seam_bytes: bool,
    /// Each `<data>` of a `sce-static` document whose value the environment
    /// gives (`DocSample`, docs/adr/0115, D15), by its id, in document
    /// order, then the turn's instant where the model holds it, under
    /// [`INSTANT_DATA`], then what the lifts into each variable read, under
    /// a field of the model's own (docs/adr/0163, D15): a scenario says each
    /// apart from the data a step writes.
    pub chosen: Vec<(String, Chosen)>,
    /// The values of each event from outside that carries data, by its
    /// name, as values of the module's events: one for each record of its
    /// fields the exploration names (docs/adr/0115, D15).
    pub outside: BTreeMap<String, Vec<String>>,
    /// Each set of values the exploration names that is not every value of
    /// its kind, in the words a verdict names the bound by: every run
    /// chooses from it, so a verdict that holds holds within it
    /// (docs/adr/0115, D15, "A bound is not an assumption").
    pub bounds: Vec<String>,
    /// What the build knows of the texts the lifts into each variable read
    /// (docs/adr/0163, D15, "A violation through a lift"), by the field the
    /// variable's choice is held under: what a run that takes the choice is
    /// told when it is not judged.
    pub lifts: BTreeMap<String, LiftReadings>,
    /// Each send out of the session a `sce-static` document makes
    /// (docs/adr/0214, D1): an output its steps tell among their calls, which
    /// a property reads by where it goes and its event, and a product of
    /// machines wires to the machine it names.
    pub sends: BTreeSet<Sent>,
    /// Whether the document makes a send with a delay, which waits among the
    /// delayed sends until it comes due: a `sce-static` document's to a
    /// queue of its session's or out of it, and a document's of another data
    /// model to its own external queue. Where it makes none, no send is ever
    /// pending, and a properties module owes none its coming due
    /// (docs/adr/0115, the amendment of 2026-12-14).
    pub delays: bool,
    /// The last moment the exploration names for the turn's instant, where
    /// the model holds it under [`INSTANT_DATA`]: where time ends in the
    /// model (docs/adr/0172, D6), and the clock a send with a delay comes
    /// due against (D3).
    pub last_moment: Option<i128>,
    /// The id of the session no target of the document names, where the
    /// model chooses the session's id among the ids its targets name and
    /// this one (docs/adr/0214, S10): the id a lane's session runs under when
    /// its host gives none, so a scenario of a behaviour in which the session
    /// has another is no run a lane replays.
    pub unnamed_session: Option<String>,
    /// How the model's events carry their data: alone, or beside their
    /// origin (docs/adr/0214, the amendment of 2026-12-09, S13).
    pub carriage: Carriage,
    /// Each send to an instance of an open machine a `sce-static` document
    /// makes (docs/adr/0214, the amendment of 2026-12-09, S17): an output its
    /// steps tell among their calls, which a product takes to the instance
    /// that stands under the id.
    pub instance_sends: BTreeSet<InstanceSent>,
    /// Each `<invoke>` of a child session the model composes, in document
    /// order (docs/adr/0214, the amendment of 2026-12-09, S20): none where
    /// [`Options::children`] is not given.
    pub children: Vec<ChildInvoke>,
    /// Whether the document reads an event's origin (`_event.origin`), which
    /// a child, and a document that invokes one, may not (S21).
    pub reads_origin: bool,
    /// The name of every operation of the host the document calls, which a
    /// child may not (S21).
    pub calls: BTreeSet<String>,
    /// Each view with a viewer a `sce-static` document holds, by the id of
    /// its variable, with the operators of its plan (docs/adr/0151, D7),
    /// which the self-composed module writes ([`super::self_composed`]).
    pub views: Vec<(String, super::view_model::Translated)>,
    /// Each `<data>` of a `sce-static` document the model holds that it
    /// declares `sce:direction="out"`, in document order: what it publishes
    /// beside the tables its views declare public (docs/adr/0151, D10).
    pub published: Vec<String>,
    /// Each integer an expression of a `sce-static` document writes as a
    /// literal: an identity enters the machine through the data of its events
    /// or through a literal, so a self-composition draws the viewers it keeps
    /// from these and from the exploration's values (docs/adr/0151, step 4 of
    /// its order).
    pub literals: BTreeSet<i128>,
    /// Each member of a JSON object of no schema an expression of a
    /// `sce-static` document reads, and each such object the exploration gives
    /// the machine: a judgement says which shapes of a member read none of
    /// them has (docs/adr/0163, "Amendment (2026-12-27)", V5).
    pub json_reads: BTreeSet<MemberRead>,
    pub json_objects: Vec<ExploredObject>,
}

/// An `<invoke>` of a child session a model composes (docs/adr/0214, the
/// amendment of 2026-12-09, S20 to S22): the child's document is a copy of
/// its own model inside the composing one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildInvoke {
    /// Its `id`, which `#_<id>` and `done.invoke.<id>` name.
    pub id: String,
    /// The state that holds it, which starts its child and cancels it.
    pub state: String,
    /// The child's document, as its `src` names it beside the invoking one,
    /// with no `file:` before it.
    pub src: String,
    /// The field of the model's own that holds whether its child runs.
    pub field: String,
    /// The event `done.invoke.<id>` as the model's events write it, which the
    /// composition puts on the external queue as the child's session ends.
    pub done: String,
    /// What a delayed send to the child that comes due after it ended raises
    /// on the internal queue, a sequence of the model's events: the event
    /// error.communication where the document declares it, else none
    /// (docs/adr/0214, the amendment of 2026-12-09, S25).
    pub unreached: String,
}

/// What the build knows of the texts the lifts into one variable read
/// (docs/adr/0163, D15, "A violation through a lift").
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiftReadings {
    /// Each text a lift by schema into the variable is read exactly on: the
    /// text printed of a value the exploration names, or one written to be
    /// refused as a refusal the lifts choose among.
    pub known: Vec<String>,
    /// The texts a lift through each text codec is read exactly on, by the
    /// alias the document imports the codec under.
    pub through: BTreeMap<String, CodecTexts>,
    /// What the build writes no text of, each by its name and why: a lift
    /// that reads one of them takes the model's choice, whatever its text.
    pub unprinted: Vec<String>,
}

/// The texts a lift through one text codec is read exactly on
/// (docs/adr/0163, D15, "A violation through a lift"), each read by the
/// codec's plan walked in the build ([`crate::forge::grammar_walk`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecTexts {
    /// Each text the build writes: the text the grammar prints of a value
    /// the exploration names for the variable, which reads back as the
    /// value, and each text written to be refused, the first of each code.
    pub written: Vec<String>,
    /// How many texts more the exploration itself names, in the data of an
    /// event or a value the deployment supplies, each read as it stands.
    pub named: usize,
}

/// One send out of the session a document makes (docs/adr/0214, D1): where
/// it goes, the processor it goes by and the event it carries, as the output
/// `[to, via, event]` a step tells says them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sent {
    /// The `target` as written; empty for a send that names none.
    pub to: String,
    /// The `type` as written; empty for the SCXML Event I/O Processor.
    pub via: String,
    /// The event's name.
    pub event: String,
}

/// A send to an instance of an open machine a document makes
/// (docs/adr/0214, the amendment of 2026-12-09, S17): the machine, and the
/// event it carries, as the output `[machine, instance, event]` a step tells
/// says them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceSent {
    /// The open machine's name in the deployment.
    pub machine: String,
    /// The event's name.
    pub event: String,
}

impl Sent {
    /// What a condition names where the send goes by (docs/adr/0214, D4):
    /// its target, or its processor for a send with none.
    pub fn destination(&self) -> &str {
        if self.to.is_empty() {
            &self.via
        } else {
            &self.to
        }
    }
}

/// When the environment gives a `<data>` its value (docs/adr/0115, D15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// Once, as the session starts: a value the deployment supplies
    /// (`sce:from="deployment"`, docs/adr/0109, D12).
    Deployed,
    /// Again as each turn opens: an input of the host's
    /// (`sce:direction="in"`, docs/adr/0172, D2 and D6).
    Sampled,
    /// Again as each turn opens, never below the last turn's: the turn's
    /// instant, `_x.now_ms` (docs/adr/0172, D3 and D6).
    Instant,
    /// Again as each turn opens: what the lifts into one variable read
    /// through the turn, a value of the variable's kind or a refusal
    /// (docs/adr/0163, D15), held under a field of the model's own
    /// (`LIFT_DATA_PREFIX`) that no step of a lane says.
    Lifted,
    /// Once, as the session starts: the session's id, which its host gives
    /// or the runtime draws (docs/adr/0214, S10), held under
    /// [`SESSION_DATA`], a field of the model's own that no step of a lane
    /// says.
    Session,
}

/// What names the capacity a deployment gives the event queue of a machine
/// whose document declares none: the key of the machine's entry in the
/// deployment's YAML.
pub const DEPLOYED_QUEUE_CAPACITY: &str = "scheduler.default_event_queue_capacity";

/// The most events a queue of a document holds (docs/adr/0156, D17),
/// whether the document declares it, and the slots its flat module holds the
/// queue in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueBound {
    pub most: usize,
    /// The document declares it, or the deployment the machine is read as
    /// placed by does in its place ([`Self::deployed`]); else it is the
    /// runtime's capacity of the queue where neither declares one.
    pub declared: bool,
    /// It is the deployment's default ([`DEPLOYED_QUEUE_CAPACITY`]), the
    /// document declaring none: a declared capacity, named the deployment's.
    pub deployed: bool,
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
                deployed: false,
                slots: most,
            },
            None => Self {
                most: runtime,
                declared: false,
                deployed: false,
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
    /// none; the external queue's is marked the deployment's where the
    /// deployment's default fills it.
    pub fn of(model: &SCXMLModel) -> Self {
        let events = QueueBound::of(
            model.event_queue_capacity,
            sce_rust_runtime::MAX_EVENT_QUEUE_DEPTH,
        );
        Self {
            events: QueueBound {
                deployed: events.declared && model.event_queue_capacity_deployed,
                ..events
            },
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

/// A `sce-static` document as its model reads it (docs/adr/0156, D17): the
/// scope every lane types its expressions in and its enums, the kind each
/// `<data>` holds, and the kinds of the data of each event whose schema
/// declares fields.
struct StaticData {
    scope: StaticScope,
    enums: Vec<StaticEnum>,
    /// Each `<data>` the model holds, by id, with its kind.
    held: BTreeMap<String, Held>,
    /// The ids of `held` in the order they are bound.
    order: Vec<String>,
    /// Each `<data>` declared with no form the model holds, refused where it
    /// is declared.
    unheld: BTreeSet<String>,
    /// Each `<data>` that holds a view with a viewer (docs/adr/0151, D9): no
    /// field of the data, among `unheld` too.
    viewed: BTreeSet<String>,
    /// The id of every state.
    states: BTreeSet<String>,
    /// Each event whose schema declares fields, by its name: the kind of each
    /// field in the schema's order, or why the model holds none of its data.
    payloads: BTreeMap<String, EventPayload>,
    /// Each algorithm the document imports, by the alias it calls it by: the
    /// operator its body is written as, or why it has none
    /// ([`Writer::read_algorithms`]). None before they are read.
    algorithms: Callees,
}

impl StaticData {
    /// `model` as its model reads it, or none for a document of another data
    /// model.
    fn of(model: &SCXMLModel) -> Option<Self> {
        let scope = StaticScope::of(model)?;
        let enums = StaticEnum::from_imports(&model.imported_enums, |alias, _| {
            StaticEnumSpelling::unlowered(alias)
        });
        let payloads = event_payloads(model);
        Some(Self {
            scope,
            enums,
            held: BTreeMap::new(),
            order: Vec::new(),
            unheld: BTreeSet::new(),
            viewed: BTreeSet::new(),
            states: model.states.keys().cloned().collect(),
            payloads,
            algorithms: Callees::new(),
        })
    }

    /// The type of the data of the event `name`, as Snowcat writes it: the
    /// record of its schema's fields, or `UNIT` for an event that carries
    /// none.
    fn event_data(&self, name: &str) -> String {
        match self.payloads.get(name) {
            Some(Ok(fields)) => record_type(fields),
            _ => "UNIT".to_string(),
        }
    }
}

/// How a block reads the data of the event `name`, whose schema's fields are
/// `fields`: the record the event carries where it is of that name, and a
/// record of the same fields, read by no step, where it is not (Variants.tla's
/// `VariantGetOrElse`), so a condition evaluated under another event is
/// typed and total. Where the model's events carry their origin, the record
/// is the data beside it (docs/adr/0214, the amendment of 2026-12-09, S13).
fn payload_record(name: &str, fields: &[(String, Held)], carriage: Carriage) -> String {
    let otherwise = carriage.value(&start_of(fields), NO_ORIGIN);
    carriage.data(&format!(
        "VariantGetOrElse({}, event, {otherwise})",
        tla_string(&event_tag(name))
    ))
}

/// Every value of the kind `held`, or of the range `range` an input of an
/// integer kind declares (docs/adr/0172, D1a), as a TLA+ set, with how many
/// values it holds: a `bool`'s, an enum's and a range's. None for any other
/// kind, whose every value no run explores.
fn every_value(held: &Held, range: Option<(i128, i128)>) -> Option<(String, usize)> {
    match (held, range) {
        (Held::Boolean, _) => Some(("BOOLEAN".to_string(), 2)),
        (Held::Enum { variants, .. }, _) => {
            let names: Vec<String> = variants.iter().map(|(name, _)| tla_string(name)).collect();
            Some((format!("{{{}}}", names.join(", ")), names.len()))
        }
        (Held::Integer(_), Some((min, max))) => {
            let end = |n: i128| {
                if n < 0 {
                    format!("({n})")
                } else {
                    n.to_string()
                }
            };
            let count =
                usize::try_from(max.saturating_sub(min).saturating_add(1)).unwrap_or(usize::MAX);
            Some((format!("{}..{}", end(min), end(max)), count))
        }
        _ => None,
    }
}

/// The integer a value an exploration names is, as the saved form writes
/// one: a JSON number, or the text of its digits for a 64-bit integer.
pub(super) fn explored_integer_value(value: &serde_json::Value) -> Option<i128> {
    match value {
        serde_json::Value::Number(number) => number
            .as_i64()
            .map(i128::from)
            .or_else(|| number.as_u64().map(i128::from)),
        serde_json::Value::String(digits) => digits.parse::<i128>().ok(),
        _ => None,
    }
}

/// [`explored_integer_value`] of a value written as JSON text.
fn explored_integer(written: &str) -> Option<i128> {
    serde_json::from_str::<serde_json::Value>(written)
        .ok()
        .as_ref()
        .and_then(explored_integer_value)
}

/// The bytes `hex` writes, two hexadecimal digits a byte; none where it
/// holds an odd count of digits or a character that is no digit.
pub(super) fn hex_bytes(hex: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| {
        char::from(c)
            .to_digit(16)
            .and_then(|digit| u8::try_from(digit).ok())
    };
    hex.as_bytes()
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some((digit(*high)? << 4) | digit(*low)?),
            _ => None,
        })
        .collect()
}

/// The elements `value` writes for a list, a map or a set of the kind `held`,
/// which holds at most `bound`: the items of a JSON array, or why it is no
/// value of the kind.
fn explored_items<'v>(
    held: &Held,
    value: &'v serde_json::Value,
    bound: u32,
) -> Result<&'v [serde_json::Value], String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{value} is no {}, written as an array", held.word()))?;
    if items.len() > usize::try_from(bound).unwrap_or(usize::MAX) {
        return Err(format!(
            "{value} holds {}, past the {bound} of {}",
            items.len(),
            held.word()
        ));
    }
    Ok(items.as_slice())
}

/// That no two of `keys` are the same, the keys `value` writes for a map or
/// a set of the kind `held`, each as TLA+; or that it writes one twice.
fn distinct_keys(held: &Held, value: &serde_json::Value, keys: &[String]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    if keys.iter().all(|key| seen.insert(key.as_str())) {
        Ok(())
    } else {
        Err(format!("{value} writes a key of a {} twice", held.word()))
    }
}

/// Where the exploration names `given`, as a problem of it says so: its
/// line, where it is known.
fn given_at(given: &ExploredValues) -> String {
    given
        .line
        .map(|line| format!(" (line {line})"))
        .unwrap_or_default()
}

/// What an expression of a `sce-static` document computes
/// ([`Writer::computed`]): the computation, the type of its value as Snowcat
/// writes it, its kind where it is the value of a place or a field the model
/// holds, and the type every lane's judge infers it at, which a host's
/// parameter that takes it is declared at
/// (`forge::native_action::static_argument_type`).
struct Computed {
    value: Computation,
    ty: String,
    kind: Option<Held>,
    inferred: InferredType,
}

/// A value a statement computes, written as TLA+, with its type as Snowcat
/// writes it: what the step that reads it declares its parameter by.
struct Valued {
    printed: Printed,
    ty: String,
}

/// The type of an effect of Effects.tla, as Snowcat writes it.
const EFFECT_TYPE: &str = "{data: $data, raise: Seq($event), send: Seq($event), \
                           timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool}";

/// What `reads` writes of the name of a step, an operator of Effects.tla
/// given the step (`Then`, `Computed`), the step defined around it: the effect
/// `effect` of `name`, a datamodel or a value of the type `ty`. `name` is
/// fresh, so the step's name, which is made of it, is one no other definition
/// takes.
fn stepped(name: &str, ty: &str, effect: &str, reads: impl FnOnce(&str) -> String) -> String {
    let step = step_of(name);
    let expression = reads(&step);
    defining(
        &[NamedOperator {
            name: &step,
            parameters: vec![(name, ty)],
            answers: EFFECT_TYPE,
            body: effect,
        }],
        &expression,
    )
}

/// The name of the step that reads what `name` names.
fn step_of(name: &str) -> String {
    format!("{name}Step")
}

/// `read` of the context `ctx` with the variables of each loop of `loops`
/// bound, the outermost first: the scope of the body of the innermost, as
/// the data model's judge binds it ([`LoopVariables::bind`]).
fn within_loops<R>(
    ctx: &TypeCtx<'_>,
    loops: &[LoopVariables],
    read: impl FnOnce(&TypeCtx<'_>) -> R,
) -> R {
    match loops.split_first() {
        Some((outermost, rest)) => within_loops(&outermost.bind(ctx), rest, read),
        None => read(ctx),
    }
}

/// The variants a put answers and those a remove answers (docs/adr/0108,
/// D4), the names Map.tla's operators answer by: those of the standard enums
/// `sce:std/collection/put_outcome.scxml` and `remove_outcome.scxml`.
const PUT_OUTCOMES: [&str; 3] = ["inserted", "replaced", "full"];
const REMOVE_OUTCOMES: [&str; 2] = ["removed", "absent"];

/// What `got` computes as a value of the place of kind `held` it lands in,
/// or none where it is no value of that kind: an integer held to the place's
/// width (Checked.tla's `Store`) where it is of another, a value of `T`
/// present where the place holds an `optional<T>` (docs/adr/0055, section 2),
/// and the value itself where it is of the place's kind.
fn fitted(held: &Held, got: &Computed) -> Option<Computation> {
    fitted_value(held, &got.value, got.kind.as_ref(), &got.ty)
}

/// [`fitted`] of `value`, of the kind `kind` where it has one and of the
/// type `ty`.
pub(super) fn fitted_value(
    held: &Held,
    value: &Computation,
    kind: Option<&Held>,
    ty: &str,
) -> Option<Computation> {
    match held {
        Held::Optional(inner) => {
            if matches!(value, Computation::Absent) {
                Some(value.clone())
            } else if ty == held.snowcat() {
                // An optional value of the type, whose present value is held
                // to the place's bound or its width as a value that is always
                // there is: a member's text read into a smaller text fails
                // there on every lane (docs/adr/0055, section 2).
                let read = Computation::Value(Box::new(value.clone()));
                let kind = match kind {
                    Some(Held::Optional(kind)) => Some(&**kind),
                    _ => None,
                };
                let fits = fitted_value(inner, &read, kind, &inner.snowcat())?;
                Some(if fits == read {
                    value.clone()
                } else {
                    Computation::Choose(
                        Box::new(Computation::IsPresent(Box::new(value.clone()))),
                        Box::new(Computation::Present(Box::new(fits))),
                        Box::new(Computation::Absent),
                    )
                })
            } else if value.may_be_absent() {
                None
            } else {
                fitted_value(inner, value, kind, ty)
                    .map(|value| Computation::Present(Box::new(value)))
            }
        }
        Held::Text { bound } => {
            if ty != static_terms::TEXT_TYPE {
                return None;
            }
            // A literal of no more bytes than the bound, or the value of a
            // place or a field of a bound no larger, fits as it is; any other
            // text is held to the bound where it is stored.
            let fits = match value {
                Computation::Text(text) => u32::try_from(text.len()).is_ok_and(|n| n <= *bound),
                _ => matches!(kind, Some(Held::Text { bound: of }) if of <= bound),
            };
            Some(if fits {
                value.clone()
            } else {
                Computation::StoreText(*bound, Box::new(value.clone()))
            })
        }
        Held::Bytes { bound } => {
            if ty != static_terms::BYTES_TYPE {
                return None;
            }
            // A text literal lands in a byte string as the bytes of its UTF-8,
            // as every lane lands it (`expr::land_strings_in_bytes_slot`):
            // printable ASCII the constant of its bytes, any other text the
            // bytes of its UTF-8, never its code points.
            let landed;
            let value = match value {
                Computation::Text(text) => {
                    landed = Computation::Bytes(text.as_bytes().to_vec());
                    &landed
                }
                other => other,
            };
            // A literal of no more bytes than the bound, or the value of a
            // place or a field of a bound no larger, fits as it is; any other
            // byte string is held to the bound where it is stored.
            let fits = match value {
                Computation::Bytes(bytes) => u32::try_from(bytes.len()).is_ok_and(|n| n <= *bound),
                _ => matches!(kind, Some(Held::Bytes { bound: of }) if of <= bound),
            };
            Some(if fits {
                value.clone()
            } else {
                Computation::StoreBytes(*bound, Box::new(value.clone()))
            })
        }
        Held::Integer(width) => {
            if ty != "Int" {
                return None;
            }
            // A literal the judge held to the place, a value of a place or a
            // field of the width (every field a send makes is held to its
            // own), or an operation computed at it.
            let of_width = match value {
                Computation::Integer(_) => true,
                Computation::Checked(_, at, _) => at == width,
                _ => kind == Some(held),
            };
            Some(if of_width {
                value.clone()
            } else {
                Computation::Checked(Operation::Store, *width, vec![value.clone()])
            })
        }
        // A list, a map and a set are taken whole, from a place of exactly
        // the kind or as the empty one (docs/adr/0108, D12 rule 4).
        Held::List { .. } | Held::Map { .. } | Held::Set { .. } => {
            (kind == Some(held)).then(|| value.clone())
        }
        // A value of an enum or a union is taken from a value of the same
        // document, whatever alias names it, as every lane's judge takes it
        // ([`Held`]'s equality); one whose kind is not read (a literal, an
        // operation) is held to its type alone.
        Held::Enum { identity, .. } | Held::Union { identity, .. } => {
            let same_document = match kind {
                Some(Held::Enum { identity: of, .. } | Held::Union { identity: of, .. }) => {
                    of == identity
                }
                _ => true,
            };
            (same_document && ty == held.snowcat()).then(|| value.clone())
        }
        _ => (ty == held.snowcat()).then(|| value.clone()),
    }
}

/// The data of the event an expression of a `sce-static` document is read on
/// ([`Writer::computed`]): the kind of each field its schema declares, in the
/// schema's order, the text that reads the record of them from the event
/// ([`payload_record`]), the schema's name, and the document it is
/// ([`payload_identity`]).
struct EventData<'a> {
    fields: &'a [(String, Held)],
    record: String,
    schema: &'a str,
    identity: String,
}

/// The document of the schema of the data the event `event` carries, as the
/// statechart's `scope` reads it, which a record of that schema is one kind
/// with whatever alias names it ([`Held::Record`]); the event's own name
/// where the statechart reads no schema of it.
fn payload_identity(scope: &StaticScope, event: &str) -> String {
    scope.payload_schema(event).map_or_else(
        || event.to_string(),
        |schema| static_terms::record_identity(&scope.type_scope, schema),
    )
}

/// One step from a value to a place inside it ([`Writer::place_below`]).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// The field of a record.
    Field(String),
    /// The field of the record the case of a union holds, in each of the
    /// variants the union may be in there: those variants and the field.
    Case(Vec<String>, String),
    /// The value of an optional value proven present.
    Present,
}

/// The value `current` writes with `value` at the place `steps` reach, each
/// value around it kept: a record with that field replaced, a union in the
/// same case with that field of its record replaced, and an optional value
/// present with its value so replaced.
fn rebuilt(current: &str, steps: &[Step], value: &str) -> String {
    match steps.split_first() {
        None => value.to_string(),
        Some((Step::Field(field), rest)) => format!(
            "[{current} EXCEPT !.{field} = {}]",
            rebuilt(&format!("{current}.{field}"), rest, value)
        ),
        Some((Step::Case(variants, field), rest)) => {
            let in_case = |variant: &String| {
                let tag = tla_string(&case_tag(variant));
                let carried = format!("VariantGetUnsafe({tag}, {current})");
                let written = format!(
                    "Variant({tag}, [{carried} EXCEPT !.{field} = {}])",
                    rebuilt(&format!("{carried}.{field}"), rest, value)
                );
                (tag, written)
            };
            match variants.as_slice() {
                [only] => in_case(only).1,
                _ => {
                    let arms: Vec<String> = variants
                        .iter()
                        .map(|variant| {
                            let (tag, written) = in_case(variant);
                            format!("VariantTag({current}) = {tag} -> {written}")
                        })
                        .collect();
                    format!("(CASE {})", arms.join(" [] "))
                }
            }
        }
        Some((Step::Present, rest)) => {
            let present = format!("VariantGetUnsafe(\"Present\", {current})");
            format!("Present({})", rebuilt(&present, rest, value))
        }
    }
}

/// One branch of an `<if>` chain as [`Writer::branched`] reads it: its
/// condition, what the tests that hold where the condition is read prove and
/// what they prove where its block runs (`crate::forge::narrowing::Chain`),
/// and the block's statements.
struct Branch<'a> {
    cond: &'a str,
    cond_facts: narrowing::Facts,
    facts: narrowing::Facts,
    actions: Vec<&'a Action>,
}

/// The queue a `<send>` puts its event on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Queue {
    /// `#_internal`, the internal queue, at once.
    Internal,
    /// `#_internal`, the internal queue, after a delay: pending under its id
    /// as a send to the external queue is, and due onto the internal queue.
    InternalLater,
    /// The session's own external queue, at once.
    External,
    /// The session's own external queue, after a delay.
    Later,
}

impl Queue {
    /// The queue a send puts its event on: the internal one or the
    /// session's own external one, at once or after a delay.
    fn of(internal: bool, delayed: bool) -> Self {
        match (internal, delayed) {
            (true, false) => Queue::Internal,
            (true, true) => Queue::InternalLater,
            (false, true) => Queue::Later,
            (false, false) => Queue::External,
        }
    }

    /// The operator of `Effects.tla` that puts an event on it.
    fn operator(self) -> &'static str {
        match self {
            Queue::Internal => "Raised",
            Queue::InternalLater => "RaisedLater",
            Queue::External => "Sent",
            Queue::Later => "SentLater",
        }
    }

    /// Whether a send waits for its delay before its event is on it.
    fn delayed(self) -> bool {
        matches!(self, Queue::InternalLater | Queue::Later)
    }

    /// The effect of putting `event` on it over the datamodel `d`: a send
    /// with the delay `delay`, a text, made under `id` where it waits
    /// (Effects.tla's `SentLater` and `RaisedLater`).
    fn made(self, d: &str, event: &str, id: &str, delay: &str) -> String {
        if self.delayed() {
            format!("{}({d}, {event}, {id}, {delay})", self.operator())
        } else {
            format!("{}({d}, {event})", self.operator())
        }
    }
}

/// Where a `sce-static` document's `<send>` puts its event, by its `type`
/// and its `target` (docs/adr/0214, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Destination<'a> {
    /// No target: the session's own external queue.
    Own,
    /// `#_internal`: the session's internal queue.
    Internal,
    /// `type="sce:journal"`: the session's journal, and its internal queue
    /// (docs/adr/0214, D5).
    Journal,
    /// Any other target, as written: out of the session.
    Out(&'a str),
    /// A `type` the build declares its host serves: out of the session by
    /// that processor, to the target as written, which is the host's to read
    /// and may be none.
    Served { to: &'a str, via: &'a str },
    /// An instance of the open machine `machine`, the one whose id `id`, a
    /// TLA+ text, computes (docs/adr/0214, the amendment of 2026-12-09, S17).
    Instance { machine: &'a str, id: &'a str },
}

impl<'a> Destination<'a> {
    fn of(action: &'a Action) -> Self {
        if action.send_type == crate::forge::journal::SEND_TYPE {
            return Destination::Journal;
        }
        if action.send_type_host_served {
            return Destination::Served {
                to: action.target.trim(),
                via: action.send_type.as_str(),
            };
        }
        match action.target.trim() {
            "" => Destination::Own,
            INTERNAL_TARGET => Destination::Internal,
            target => Destination::Out(target),
        }
    }

    /// Where the `target` `action` writes takes the send: where
    /// [`Self::of`] says, but for a target that names a session by its id
    /// (docs/adr/0214, S11), which is the session itself or none, and one
    /// that names it by a location that decodes to no text, refused.
    fn written(action: &'a Action) -> Route<'a> {
        let destination = Destination::of(action);
        if let Destination::Out(target) = destination {
            match session_named(target) {
                Some(Some(_)) => return Route::Session(target),
                Some(None) => return Route::Refused(LOCATION_UNDECODED),
                None => {}
            }
        }
        Route::To(destination)
    }

    /// Where `target`, a value the `sce:targets` of `action` declare its
    /// `targetexpr` may compute, takes the send (docs/adr/0214, D2): where
    /// the same value written as its `target` would, since every lane routes
    /// a computed target as the written one. `undefined` names nothing, as a
    /// value the send does not declare; a processor of the host's reads the
    /// target itself, whatever it is.
    fn computed(action: &'a Action, target: &'a str) -> Route<'a> {
        if target == UNDEFINED_TARGET {
            return Route::Nowhere;
        }
        // docs/adr/0214, the amendment of 2026-12-09, S17: the route of an
        // open machine's instances is the instance whose id the text names
        // after it; a processor of the host's reads its target itself.
        if target.ends_with(INSTANCE_ROUTE) {
            return match instance_machine(target) {
                Some(machine) if !action.send_type_host_served => Route::Instance(machine),
                _ => Route::Refused(COMPUTED_PEER),
            };
        }
        if action.send_type_host_served {
            return Route::To(Destination::Served {
                to: target,
                via: action.send_type.as_str(),
            });
        }
        if crate::host_processor_analyzer::is_unsupported_scxml_target(target) {
            return Route::Refused(UNADDRESSED_TARGET);
        }
        // docs/adr/0214, S11: the session the value names by its id, the
        // session itself or none; a location read by its percent-decoding.
        match session_named(target) {
            Some(Some(_)) => return Route::Session(target),
            Some(None) => return Route::Refused(LOCATION_UNDECODED),
            None => {}
        }
        match target {
            INTERNAL_TARGET => Route::To(Destination::Internal),
            _ if target.starts_with("#_") => Route::To(Destination::Out(target)),
            _ => Route::Refused(COMPUTED_PEER),
        }
    }
}

/// The open machine whose instances `target`, a value of `sce:targets`,
/// is the route of (`mesh://<machine>/{instance}`, docs/adr/0113, D2): its
/// name, neither empty nor holding a `/`. None for any other value.
fn instance_machine(target: &str) -> Option<&str> {
    target
        .strip_prefix(MESH_PREFIX)?
        .strip_suffix(INSTANCE_ROUTE)
        .filter(|machine| !machine.is_empty() && !machine.contains('/'))
}

/// The id `target` names a session by (docs/adr/0214, S11): what follows
/// `#_scxml_`, empty for the session itself, or what follows `sce://scxml/`
/// read by its percent-decoding to UTF-8, `Some(None)` where it decodes to
/// no text. None for a target that names no session by its id, a location of
/// nothing after its prefix among them, which addresses no session.
fn session_named(target: &str) -> Option<Option<String>> {
    if let Some(id) = target.strip_prefix(SESSION_TARGET_PREFIX) {
        return Some(Some(id.to_string()));
    }
    let encoded = target
        .strip_prefix(SESSION_LOCATION_PREFIX)
        .filter(|encoded| !encoded.is_empty())?;
    Some(percent_decoded(encoded))
}

/// `encoded` with each escape `%XY` the byte of the hex digits `XY`, read
/// as UTF-8 text; none where an escape is not `%` and two hex digits, or the
/// bytes are no UTF-8 text.
fn percent_decoded(encoded: &str) -> Option<String> {
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let high = hex_digit(*bytes.get(at + 1)?)?;
            let low = hex_digit(*bytes.get(at + 2)?)?;
            decoded.push((high << 4) | low);
            at += 3;
        } else {
            decoded.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// The value of the hex digit `byte`, of either case.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Each non-empty id a target of a `<send>` of `model` names a session by
/// (docs/adr/0214, S10): its `target`, or each value its `sce:targets`
/// declare its `targetexpr` may compute, a location decoded.
fn session_ids(model: &SCXMLModel) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (_, action) in model.sends() {
        let routes: Vec<Route<'_>> = if action.targetexpr.trim().is_empty() {
            vec![Destination::written(action)]
        } else {
            action
                .targets
                .iter()
                .map(|target| Destination::computed(action, target))
                .collect()
        };
        ids.extend(
            routes
                .into_iter()
                .filter_map(|route| match route {
                    Route::Session(target) => session_named(target).flatten(),
                    _ => None,
                })
                .filter(|id| !id.is_empty()),
        );
    }
    ids
}

/// Whether an expression of `model` reads `_event.origin` (docs/adr/0214,
/// the amendment of 2026-12-09, S13): a condition of a transition, of an
/// `<if>` or of an `<elseif>`, or an expression or a location of a
/// statement. `_event.origintype` is no read of it.
fn reads_event_origin(model: &SCXMLModel) -> bool {
    model.reads_path(EVENT_ORIGIN_PATH)
}

/// The path of the origin of the event being processed.
const EVENT_ORIGIN_PATH: &str = "_event.origin";

/// Whether the text `written` reads `_event.origin`: the path, followed by
/// no character a name goes on with.
#[cfg(test)]
fn reads_origin_in(written: &str) -> bool {
    crate::model::reads_path_in(written, EVENT_ORIGIN_PATH)
}

/// The id of a session no target of a document names, among the non-empty
/// ids `named` its targets do (docs/adr/0214, S10): the shape of the id the
/// runtime draws for a session, a version 4 UUID, its last group counted up
/// from 0 until it is none of them.
fn unnamed_session_id(named: &BTreeSet<String>) -> String {
    let mut count: u64 = 0;
    loop {
        let id = format!("00000000-0000-4000-8000-{count:012x}");
        if !named.contains(&id) {
            return id;
        }
        count += 1;
    }
}

/// Where one value a `<send>` declares its `targetexpr` may compute takes
/// the send ([`Destination::computed`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Route<'a> {
    /// Where the value written as a `target` would.
    To(Destination<'a>),
    /// The session the value names by its id (docs/adr/0214, S11): the
    /// session itself where the id is empty or the one the model chose for
    /// it, and nowhere otherwise.
    Session(&'a str),
    /// Nowhere: the value names nothing, and the send raises
    /// error.communication as it does for a value it does not declare.
    Nowhere,
    /// The instance of the open machine, by its name, whose id the text
    /// names after the machine's route (docs/adr/0214, the amendment of
    /// 2026-12-09, S17).
    Instance(&'a str),
    /// No translation, by the name of the part refused.
    Refused(&'static str),
}

/// The event a `<send>` names (docs/adr/0214, D2): the one its `event`
/// writes, or each its `eventexpr` chooses among, under the condition that
/// chooses it, or by the name a place holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Named {
    /// One name, as written; empty where the expression writes no name.
    One(String),
    /// The first name where the condition holds, the second where it does
    /// not.
    Either(Computation, Box<Named>, Box<Named>),
    /// The name the place read holds, each of the names it can hold
    /// ([`Writer::held_names`]), in order: the last where it holds none of
    /// the others.
    Held(Computation, Vec<String>),
}

/// Each text `value` may compute, a text the document writes or a choice
/// between such texts, gathered into `names`; false where it may compute
/// another.
fn written_texts(value: &Computation, names: &mut BTreeSet<String>) -> bool {
    match value {
        Computation::Text(name) => {
            names.insert(name.clone());
            true
        }
        Computation::StoreText(_, stored) => written_texts(stored, names),
        Computation::Choose(_, yes, no) => written_texts(yes, names) && written_texts(no, names),
        _ => false,
    }
}

/// A `<send>` as the statement that makes it reads it
/// ([`Writer::send_made`]): the element, the event whose transition it
/// stands on, the datamodel it is read over, whether it waits, the id it is
/// made under and its delay as a text, empty where it does not wait.
struct Making<'a> {
    action: &'a Action,
    trigger: Option<&'a str>,
    d: &'a str,
    delayed: bool,
    id: &'a str,
    delay: &'a str,
}

/// Whether a session of `model` delivers an event it sends itself under
/// `name`, a name it computed: where its events hold the name or a token
/// prefix of it, or a transition of its takes any event. A name no
/// transition of the document could take is dropped by every lane, as one
/// that arrives from outside is (the Rust runtime's
/// `StatePolicy::resolve_event_by_name`).
fn delivered_here(model: &SCXMLModel, name: &str) -> bool {
    let mut candidate = name;
    loop {
        if model.events.contains(candidate) {
            return true;
        }
        match candidate.rfind('.') {
            Some(at) => candidate = &candidate[..at],
            None => break,
        }
    }
    model.states.values().any(|state| {
        state
            .transitions
            .iter()
            .any(|transition| transition.matches_any_event)
    })
}

/// The output that is the send of `event` out of the session
/// (docs/adr/0214, D1): a value of the document's calls, to `to` by the
/// processor `via`, each a TLA+ string.
fn send_output(to: &str, via: &str, event: &str) -> String {
    format!(
        "Variant({}, [to |-> {to}, via |-> {via}, event |-> {event}])",
        tla_string(SEND_TAG)
    )
}

/// The output that is the send of `event` to the instance of the open
/// machine `machine`, a TLA+ string, whose id is the text `instance`
/// (docs/adr/0214, the amendment of 2026-12-09, S17).
fn instance_output(machine: &str, instance: &str, event: &str) -> String {
    format!(
        "Variant({}, [machine |-> {machine}, instance |-> {instance}, event |-> {event}])",
        tla_string(SEND_INSTANCE_TAG)
    )
}

/// The statement that tells the send of `event` out of the session over the
/// datamodel `d` (docs/adr/0214, D1): the output among the step's calls. It
/// changes nothing of the machine (Effects.tla's `Called`).
fn told_send(d: &str, to: &str, via: &str, event: &str) -> String {
    format!("Called({d}, {})", send_output(to, via, event))
}

/// The statement that makes the send of `event` out of the session over the
/// datamodel `d` with the delay `delay`, a text, under the id `id`
/// (docs/adr/0214, D2): pending among the session's delayed sends, it tells
/// `output` among the calls of the step it comes due in, and a `<cancel>`
/// of its id removes it as it removes any send pending (Effects.tla's
/// `CalledLater`).
fn told_send_later(d: &str, event: &str, output: &str, (id, delay): (&str, &str)) -> String {
    format!("CalledLater({d}, {event}, {output}, {id}, {delay})")
}

/// The statement that says the fact `event` into the session's journal over
/// the datamodel `d` (docs/adr/0214, D5): the event on the internal queue,
/// as a `<raise>` puts it, and the entry an output among the step's calls,
/// to no target by the journal's processor.
fn said_fact(d: &str, event: &str) -> String {
    format!(
        "Effect({d}, <<{event}>>, <<>>, <<>>, <<{}>>)",
        send_output(
            &tla_string(""),
            &tla_string(crate::forge::journal::SEND_TYPE),
            event
        )
    )
}

/// The delay of a send, as the model reads it ([`Writer::delay_read`]).
enum DelayRead {
    /// The send is not delayed.
    Now,
    /// The text its `delay` writes.
    Written(String),
    /// What its `delayexpr` computes: `value`, read by `name`, the test
    /// it must pass to be a time where it may be none, and the delay as a
    /// text over `name`.
    Computed {
        value: Valued,
        name: String,
        test: Option<String>,
        text: String,
    },
}

impl DelayRead {
    /// The delay as a text, empty where the send is not delayed.
    fn text(&self) -> &str {
        match self {
            DelayRead::Now => "",
            DelayRead::Written(text) | DelayRead::Computed { text, .. } => text,
        }
    }
}

/// What an id the machine generates for a send begins with, before any `_`
/// that keeps it apart from the texts a document writes ([`id_prefix`]).
const ID_PREFIX: &str = "_sce_";

/// Where a normal form whose texts are not known is refused
/// ([`Writer::text_forms`]).
const TEXT_FORMS_PLACE: &str = "the texts a normal form is applied to";

/// Why the texts of the data of an event another session sends are not
/// known where no document of the sender is read; where the parties are,
/// they are read from the sender's sends ([`text_forms::Parties`]).
const WIRED_DATA: &str = "which a member of the product sends";

/// What every id the machine generates for a send of a document whose
/// literal texts are `texts` begins with: [`ID_PREFIX`], with one `_` more
/// for as long as a text of `texts` begins with it, so no generated id is a
/// text the document writes (docs/adr/0156, D17). Where the document `joins`
/// a text that is no literal, it writes texts no literal is, so the prefix
/// holds a code point no literal holds: one of its own where one is in no
/// literal, else after it the least code point from `!` up that is in no
/// literal and is no digit and no minus sign, which no integer's text holds. No text
/// joined of literals and integers' texts holds that code point, so none is
/// an id (docs/adr/0156, D17, amended 2026-12-09).
fn id_prefix(texts: &BTreeSet<String>, joins: bool) -> String {
    let mut prefix = ID_PREFIX.to_string();
    while texts.iter().any(|text| text.starts_with(&prefix)) {
        prefix.push('_');
    }
    let written = |c: char| texts.iter().any(|text| text.contains(c));
    if joins && prefix.chars().all(written) {
        let apart = ('!'..=char::MAX).find(|c| !c.is_ascii_digit() && *c != '-' && !written(*c));
        if let Some(apart) = apart {
            prefix.push(apart);
        }
    }
    prefix
}

/// What a value holds of texts at one place ([`texts_held`]), as TLA+: one
/// text, or the sequence of the texts a list, a map or a set holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Texts {
    One(String),
    Many(String),
}

/// Each text a value of the kind `held` at `path` holds, as TLA+, with the
/// condition under which it holds it, none where it always does (`when` the
/// condition the value itself is held under): a text itself, each field of
/// a record, an optional value's where it is present, each field of a
/// union's case where the union is in that case, and those of every element
/// of a list, entry of a map and key of a set, as one sequence. `depth`
/// counts the lists, maps and sets around the value, each of which binds the
/// names its fold reads an element by; the fold's step is an operator defined
/// by a name of `names`.
fn texts_held(
    held: &Held,
    path: &str,
    when: Option<&str>,
    depth: usize,
    names: &mut Printer<'_>,
    found: &mut Vec<(Option<String>, Texts)>,
) {
    let within = |condition: String| match when {
        Some(outer) => format!("{outer} /\\ {condition}"),
        None => condition,
    };
    // The texts each element of the sequence at `path` holds, appended in
    // the sequence's order: `inner` those of the element `item` names, of the
    // type `ty`. Its step names its accumulator once, so it is Iteration's
    // fold itself and no strict one of Values.tla's (docs/adr/0115, D15,
    // "Labelled by the alias").
    let folded = |item: &str, ty: &str, inner: &[(Option<String>, Texts)], step: &str| {
        let texts = format!("held_texts{depth}");
        let sequence = format!("Seq({})", static_terms::TEXT_TYPE);
        Texts::Many(defining(
            &[NamedOperator {
                name: step,
                parameters: vec![(&texts, &sequence), (item, ty)],
                answers: &sequence,
                body: &format!("{texts} \\o {}", texts_sequence(inner)),
            }],
            &format!("FoldSeqLeft({step}, <<>>, {path})"),
        ))
    };
    match held {
        Held::Text { .. } => found.push((when.map(str::to_string), Texts::One(path.to_string()))),
        Held::Record { fields, .. } => {
            for (field, inner) in fields {
                texts_held(inner, &format!("{path}.{field}"), when, depth, names, found);
            }
        }
        Held::List { elem, .. } | Held::Set { key: elem, .. } => {
            let item = format!("held_item{depth}");
            let mut inner = Vec::new();
            texts_held(elem, &item, None, depth + 1, names, &mut inner);
            if !inner.is_empty() {
                let texts = folded(&item, &elem.snowcat(), &inner, &names.fresh("Texts"));
                found.push((when.map(str::to_string), texts));
            }
        }
        Held::Map { key, value, .. } => {
            let item = format!("held_item{depth}");
            let mut inner = Vec::new();
            texts_held(
                key,
                &format!("{item}[1]"),
                None,
                depth + 1,
                names,
                &mut inner,
            );
            texts_held(
                value,
                &format!("{item}[2]"),
                None,
                depth + 1,
                names,
                &mut inner,
            );
            if !inner.is_empty() {
                let entry = entry_type(key, value);
                let texts = folded(&item, &entry, &inner, &names.fresh("Texts"));
                found.push((when.map(str::to_string), texts));
            }
        }
        Held::Optional(inner) => {
            let condition = within(format!("IsPresent({path})"));
            texts_held(
                inner,
                &format!("VariantGetUnsafe(\"Present\", {path})"),
                Some(&condition),
                depth,
                names,
                found,
            );
        }
        Held::Union { cases, .. } => {
            for case in cases {
                let tag = tla_string(&case_tag(&case.variant));
                let condition = within(format!("VariantTag({path}) = {tag}"));
                for (field, inner) in case.fields.iter().flatten() {
                    texts_held(
                        inner,
                        &format!("VariantGetUnsafe({tag}, {path}).{field}"),
                        Some(&condition),
                        depth,
                        names,
                        found,
                    );
                }
            }
        }
        // A member's text is JSON, which no id the machine generates is
        // ([`ID_PREFIX`]).
        Held::JsonObject { .. } => {}
        Held::Integer(_) | Held::Boolean | Held::Enum { .. } | Held::Bytes { .. } => {}
    }
}

/// The texts `found` gives ([`texts_held`]) as one sequence of TLA+: those
/// always held written together, each held under a condition alone, and the
/// texts a list, a map or a set holds the sequence its fold gives.
fn texts_sequence(found: &[(Option<String>, Texts)]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut always: Vec<&str> = Vec::new();
    for (when, texts) in found {
        match (when, texts) {
            (None, Texts::One(text)) => always.push(text.as_str()),
            (when, texts) => {
                if !always.is_empty() {
                    parts.push(format!("<<{}>>", always.join(", ")));
                    always.clear();
                }
                let held = match texts {
                    Texts::One(text) => format!("<<{text}>>"),
                    Texts::Many(sequence) => sequence.clone(),
                };
                parts.push(match when {
                    Some(condition) => format!("(IF {condition} THEN {held} ELSE <<>>)"),
                    None => held,
                });
            }
        }
    }
    if !always.is_empty() {
        parts.push(format!("<<{}>>", always.join(", ")));
    }
    if parts.is_empty() {
        "<<>>".to_string()
    } else {
        parts.join(" \\o ")
    }
}

/// A condition's key with every character outside printable ASCII written as
/// its code point, so the TLA+ string the rows name it by holds it.
fn spelled_key(text: &str) -> String {
    let mut spelled = String::with_capacity(text.len());
    for c in text.chars() {
        if (' '..='~').contains(&c) {
            spelled.push(c);
        } else {
            spelled.push_str(&format!("<U+{:04X}>", u32::from(c)));
        }
    }
    spelled
}

/// The choice the model holds for the lifts into one variable
/// (docs/adr/0163, D15).
#[derive(Debug, Clone)]
struct Lifted {
    /// The field of the datamodel the choice is held under.
    field: String,
    /// The variable its lifts write the refusal of a text to.
    refusal: String,
    /// Whether the variable holds an optional value, which the value a text
    /// reads as is written to present.
    optional: bool,
    /// Each text a lift by schema into the variable is read exactly on, with
    /// what it reads as, in the order a lift tests them: the text printed of
    /// each value the exploration names, then each text written to be
    /// refused ([`Writer::lifted`]). None where no lift into the variable
    /// reads by a schema.
    known: Vec<KnownText>,
    /// Each text a lift through a text codec into the variable is read
    /// exactly on, by the codec's alias, in the order a lift tests them
    /// ([`Writer::codec_readings`]).
    through: BTreeMap<String, Vec<KnownText>>,
}

/// A text whose reading by a lift the build knows with no reader of its own
/// (docs/adr/0163, D15, "A violation through a lift"), with what it reads
/// as.
#[derive(Debug, Clone, PartialEq, Eq)]
struct KnownText {
    text: String,
    reads: KnownReading,
}

/// What a [`KnownText`] reads as, as TLA+.
#[derive(Debug, Clone, PartialEq, Eq)]
enum KnownReading {
    /// The value the text reads as.
    Value(String),
    /// The refusal of the text.
    Refusal(String),
}

/// What a lift through a text codec reads ([`Writer::codec_readings`]).
struct CodecRead {
    /// Each text read exactly, in the order a lift tests them.
    known: Vec<KnownText>,
    /// What the verdict of a run that takes the choice is told of them.
    said: CodecTexts,
    /// What no text is known of, each by its name and why.
    unprinted: Vec<String>,
    /// The value each text the exploration names reads as, in the saved
    /// form, which the variable may hold once a lift reads it
    /// (docs/adr/0156, D17, amended 2026-12-09).
    read_as: Vec<serde_json::Value>,
}

/// The lifts of a document into one variable, as [`Writer::lifted`] gathers
/// them: the variables they write their refusals to, whether one reads by a
/// schema, and the text codecs the others read through.
struct LiftSite<'m> {
    location: &'m str,
    refusals: BTreeSet<&'m str>,
    by_schema: bool,
    codecs: BTreeSet<&'m str>,
}

/// The refusals the lifts into a variable choose among
/// ([`Writer::lift_refusals`]).
#[derive(Debug, Clone)]
struct LiftRefusals {
    /// The refusals, as a TLA+ set.
    set: String,
    /// Each refusal that names its code and nothing more, no place, no bound
    /// and no offset: its code and the refusal as TLA+.
    bare: Vec<(String, String)>,
    /// How many refusals of the set name more than their code.
    placed: usize,
}

/// The code of the refusal `written`, a record of the refusal document in
/// the saved form, where it names nothing more: its place the empty pointer
/// and every other field absent.
fn bare_refusal(written: &serde_json::Value) -> Option<String> {
    let code = crate::forge::lift::REFUSAL_CODE_FIELD;
    let object = written.as_object()?;
    let named = object.get(code)?.as_str()?;
    object
        .iter()
        .filter(|(field, _)| field.as_str() != code)
        .all(|(_, value)| value.is_null() || value.as_str() == Some(""))
        .then(|| named.to_string())
}

/// What the build knows of the texts the lifts into one variable read
/// (docs/adr/0163, D15, "A violation through a lift"), as a lift tests them
/// and as a verdict says them. Where a lift into the variable reads by a
/// schema (`by_schema`): the text printed of each value of `named`, the
/// values of the kind `value` the exploration names, each with the JSON it
/// is written as, and each text written to be refused, as the refusal of
/// `refusals` that names its code alone. What no text is written of is said
/// by its name and why: a value with no text, a refusal of a code no text is
/// written for, and a refusal that names more than its code. What a lift
/// through a text codec reads is added by [`Writer::codec_readings`].
fn known_readings(
    value: &Held,
    named: &[(String, serde_json::Value)],
    refusals: &LiftRefusals,
    by_schema: bool,
) -> (Vec<KnownText>, LiftReadings) {
    let mut known: Vec<KnownText> = Vec::new();
    let mut unprinted = Vec::new();
    if by_schema {
        for (term, written) in named {
            match lift_text::printed(value, written) {
                Ok(text) if known.iter().any(|of| of.text == text) => {}
                Ok(text) => known.push(KnownText {
                    text,
                    reads: KnownReading::Value(term.clone()),
                }),
                Err(why) => unprinted.push(format!("the value {written}: {why}")),
            }
        }
        let refused = lift_text::refused_texts();
        let mut unwritten: Vec<String> = Vec::new();
        for (code, term) in &refusals.bare {
            match refused.iter().find(|(of, _)| *of == code.as_str()) {
                Some((_, text)) if known.iter().any(|of| of.text == *text) => {}
                Some((_, text)) => known.push(KnownText {
                    text: (*text).to_string(),
                    reads: KnownReading::Refusal(term.clone()),
                }),
                None => unwritten.push(format!("`{code}`")),
            }
        }
        if !unwritten.is_empty() {
            unprinted.push(format!(
                "the refusals of {} that name no place and no bound: the build writes no text \
                 that is refused so",
                unwritten.join(", ")
            ));
        }
        if refusals.placed > 0 {
            unprinted.push(format!(
                "{} of the refusals the exploration names, with a place, a bound or an offset: \
                 the build writes no text for one",
                refusals.placed
            ));
        }
    }
    let readings = LiftReadings {
        known: known.iter().map(|of| of.text.clone()).collect(),
        through: BTreeMap::new(),
        unprinted,
    };
    (known, readings)
}

/// Collects the operators of the module and every refusal met on the way.
struct Writer<'m> {
    model: &'m SCXMLModel,
    tables: &'m DocumentTables,
    refusals: Vec<Refusal>,
    /// Each `<data>`'s id and type, in document order.
    variables: Vec<(String, Ty)>,
    /// Each `<data>` a `sce-static` document's model holds, by its id with
    /// the type a property reads it as ([`Ty::of_held`]), in document order:
    /// what [`Facts`] holds of its data.
    read_data: Vec<(String, Ty)>,
    /// Each input's id (`sce:direction="in"`), which the model holds no
    /// value of: its `<data>` and every read of it are refused ([`INPUT`]).
    inputs: Vec<String>,
    /// Each condition's key and the arm of `DocGuard` that answers it
    /// (Effects.tla's `Holds` or `Tested`), in the order the rows name them.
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
    /// A `sce-static` document as its model reads it; none for a document of
    /// another data model.
    statics: Option<StaticData>,
    /// The names a `sce-static` condition or block defines (an answer bound
    /// by a `LET`, a datamodel or a value a step of one reads), numbered
    /// across the module as `assigned` is.
    fresh: usize,
    /// The arguments of each call of the host a `sce-static` block makes with
    /// arguments, each by its name with its type as Snowcat writes it.
    call_arguments: BTreeMap<String, Vec<(String, String)>>,
    /// What the tests that hold where a `sce-static` expression stands prove
    /// (docs/adr/0055, section 3; docs/adr/0092, section 6.1): the subjects
    /// proven present and the cases a union is proven in, which the data
    /// model's judge types the expression under ([`narrowing::Facts`]). None where a
    /// block starts.
    proven: narrowing::Facts,
    /// The effect of the statements of each block around the statement being
    /// written that come before it, by depth, the outermost first: the name
    /// its composition binds it to where a statement read the timers it set
    /// ([`Self::timers_before`]), none where none did.
    before: Vec<Option<String>>,
    /// Every text the document writes as a literal: the strings of its
    /// expressions and the ids of its sends and cancels, which no id the
    /// machine generates may begin as ([`id_prefix`]).
    texts: BTreeSet<String>,
    /// Whether an expression of the document or of an algorithm it calls
    /// joins a text that is no literal ([`static_terms::Computation::joins`]),
    /// which keeps a generated id apart by a code point ([`id_prefix`]).
    joins: bool,
    /// Whether a send has the machine generate its id (`idlocation`).
    generates_ids: bool,
    /// The type of the state of the seams the document calls, `$services`
    /// ([`seam_calls::NO_SERVICES`] where none holds one).
    services: String,
    /// The values the exploration names for what the environment gives
    /// ([`Options::given`]).
    given: Given<'m>,
    /// Each `<data>` whose value the environment gives, in document order:
    /// its id, when it is given, and the set of TLA+ values it is chosen
    /// from (`DocSample`).
    choices: Vec<(String, Chosen, String)>,
    /// What the lifts into each variable read (docs/adr/0163, D15), by the
    /// variable: the choice the model holds for them, or why it holds none
    /// ([`Self::lifted`]). A variable the model holds no form of, refused
    /// where it is declared, is not here.
    lifts: BTreeMap<String, Result<Lifted, &'static str>>,
    /// Every variable a lift writes, a value to or a refusal to: what an
    /// exploration names values of beside the inputs.
    lift_places: BTreeSet<String>,
    /// What of the exploration's values is not as the document is: a value
    /// that is no value of the kind it is given for, or a set given for what
    /// the document does not hold.
    problems: Vec<String>,
    /// The operator each algorithm the document imports is written as, each
    /// after the ones it calls ([`Writer::read_algorithms`]): the first
    /// definitions of the tables, which every condition and block may call.
    algorithm_text: String,
    /// The variables the loops around the statement being written bind, by
    /// the name the document gives each: its item, its index and the key of
    /// a map's entry, each as the term the model's fold names it by.
    locals: Locals,
    /// The same variables as every lane's judge types an expression of the
    /// body over them, one entry a loop, the outermost first.
    loops: Vec<LoopVariables>,
    /// Each item and each key of those loops that is a record, by its name,
    /// with the alias the document names the record's schema by: what a call
    /// in the body may hand an algorithm that takes a record
    /// ([`StateContext::loop_records`]).
    loop_records: Vec<(String, String)>,
    /// Each event the document raises or sends carrying no value, by its
    /// name: one no send may carry one value of (docs/adr/0214, D2).
    unit_made: BTreeSet<String>,
    /// Each event the environment gives the machine or a member of the
    /// product sends it, by its name: one no send may carry one value of
    /// (docs/adr/0214, D2).
    environment: BTreeSet<String>,
    /// How the module's events carry their data (docs/adr/0214, the
    /// amendment of 2026-12-09, S13), the machine's for an observer, which
    /// takes the machine's events.
    carriage: Carriage,
    /// Whether the document reads `_event.origin`: an event from outside
    /// it takes comes with each origin the exploration names, and with none
    /// the event is refused ([`Construct::OutsideOrigin`]).
    reads_origin: bool,
    /// Whether the model composes the child sessions the document's
    /// `<invoke>`s start ([`Options::children`]).
    composes: bool,
    /// Each `<invoke>` of a child session the model composes, in document
    /// order ([`ModelTables::children`]).
    children: Vec<ChildInvoke>,
    /// Whether the block being written is a state's `<onexit>`.
    exiting: bool,
    /// Whether the document sends to a child it composes, and whether it
    /// sends to its own external queue with no delay (docs/adr/0214, the
    /// amendment of 2026-12-09, S24).
    sends_child: bool,
    sends_own_now: bool,
    /// What the tables of the normal forms the document applies are read
    /// from, gathered as the document is translated ([`Self::text_forms`]).
    forms: Gathered,
    /// The parties the machine is judged with ([`Options::product`]).
    product: Option<text_forms::Among<'m>>,
}

impl<'m> Writer<'m> {
    fn new(model: &'m SCXMLModel, tables: &'m DocumentTables, role: Role, prefix: &str) -> Self {
        Self {
            model,
            tables,
            refusals: Vec::new(),
            variables: Vec::new(),
            read_data: Vec::new(),
            inputs: Vec::new(),
            guards: Vec::new(),
            blocks: Vec::new(),
            events: BTreeSet::new(),
            calls: BTreeSet::new(),
            integers: false,
            role,
            prefix: prefix.to_string(),
            assigned: 0,
            values: ModelTables {
                data_saved: crate::forge::static_lowering::saved_shape_text(model).is_some(),
                ..ModelTables::default()
            },
            statics: StaticData::of(model),
            fresh: 0,
            call_arguments: BTreeMap::new(),
            proven: narrowing::Facts::none(),
            before: Vec::new(),
            texts: BTreeSet::new(),
            joins: false,
            generates_ids: false,
            services: seam_calls::NO_SERVICES.to_string(),
            given: Given::default(),
            choices: Vec::new(),
            lifts: BTreeMap::new(),
            lift_places: BTreeSet::new(),
            problems: Vec::new(),
            algorithm_text: String::new(),
            locals: Locals::new(),
            loops: Vec::new(),
            loop_records: Vec::new(),
            unit_made: BTreeSet::new(),
            environment: BTreeSet::new(),
            carriage: Carriage::Bare,
            reads_origin: false,
            composes: false,
            children: Vec::new(),
            exiting: false,
            sends_child: false,
            sends_own_now: false,
            forms: Gathered::default(),
            product: None,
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
        self.unit_made.insert(name.to_string());
        self.carriage.event(name)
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
            // A call of a seam is a step of the semantics (docs/adr/0170, the
            // amendment in order step 8), and so is a host feature's
            // invocation a standard seam states (the amendment of
            // 2026-12-09); an observer calls none, and no other invocation
            // runs in the one session the model runs. A model that composes
            // the children of its <invoke>s reads each in document order
            // ([`Self::child_invokes`]).
            for invoke in &state.invokes {
                let refused = match invoke {
                    _ if self.role == Role::Observer => Some(Construct::ObserverInvoke),
                    _ if self.composes => None,
                    Invoke::Unsupported(info) if info.seam_call.is_some() => None,
                    Invoke::Unsupported(info) => {
                        seam_calls::host_seam(info)
                            .err()
                            .map(|why| Construct::HostInvoke {
                                invoke_type: info.invoke_type.clone(),
                                why,
                            })
                    }
                    Invoke::Scxml(_) | Invoke::Hybrid(_) | Invoke::MeshRpc(_) => {
                        Some(Construct::Invoke)
                    }
                };
                if let Some(construct) = refused {
                    self.refuse(place.clone(), construct);
                }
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
    /// with the type of the literal it starts as, and `DocData0`; a
    /// `sce-static` document's by [`Self::static_data`].
    fn data(&mut self) -> String {
        if self.statics.is_some() {
            return self.static_data();
        }
        let mut fields = Vec::new();
        for variable in self.bound() {
            let place = format!("the <data> `{}`", variable.id);
            if !is_tla_identifier(&variable.id) {
                self.refuse(place.clone(), Construct::Name(variable.id.clone()));
            }
            if variable.id.starts_with(INVOKED_DATA_PREFIX) {
                self.refuse(place, Construct::Data(INVOKED_TAKEN));
                continue;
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
                    self.variables.push((variable.id.clone(), value.ty.clone()));
                    self.values
                        .data
                        .push((variable.id.clone(), value.ty, value.term));
                }
                Err(why) => self.refuse(place, expression_refusal(&variable.expr, why)),
            }
        }
        // docs/adr/0214, the amendment of 2026-12-09, S22: whether each child
        // the model composes runs, a field no expression of the document reads.
        fields.extend(
            self.children
                .iter()
                .map(|child| format!("{} |-> FALSE", child.field)),
        );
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
            .map(|(_, ty)| ty.clone())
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
            reads_data,
            integers: false,
        };
        let translated = translate(expr, &mut scope);
        self.integers |= scope.integers;
        translated
    }

    /// The key of `cond` in `DocGuard`, its translation recorded once, or
    /// none for a transition with none (`NoCond`). `trigger` is the event of
    /// the transition it stands on, whose data a `sce-static` condition may
    /// read ([`Self::static_condition`]).
    fn condition(&mut self, place: &str, cond: &str, trigger: Option<&str>) -> Option<String> {
        if self.statics.is_some() {
            return self.static_condition(place, cond, trigger);
        }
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
                    self.guards.push((
                        key.clone(),
                        format!("Holds({})", guard.term.tla("data").text),
                    ));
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
    /// no actions (`NoContent`). `trigger` is the event of the transition
    /// it stands on, whose data a `sce-static` block may read; a
    /// `sce-static` block is written by [`Self::static_block`], and its
    /// value is no [`Effect`] of terms (`ModelTables::typed`).
    fn block(
        &mut self,
        place: &str,
        name: String,
        actions: &[&Action],
        trigger: Option<&str>,
    ) -> Option<String> {
        if actions.is_empty() {
            return None;
        }
        self.string(place, &name);
        if self.statics.is_some() {
            let effect = self.static_block(place, actions, trigger, "data");
            self.blocks.push((name.clone(), effect));
            return Some(name);
        }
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
        let mut timers: Vec<String> = Vec::new();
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
                            self.values.delays = true;
                            let id = literal_id(&action.id);
                            let delay = action.delay.trim();
                            timers.push(delay_timer(
                                &event,
                                &id_value(id),
                                &static_terms::code_points(delay),
                            ));
                            made.timers.push(Timer::Delay {
                                event: event_tokens(&action.event),
                                id: id.map(str::to_string),
                                delay: delay.to_string(),
                            });
                        } else {
                            sent.push(event);
                            made.sent.push(event_tokens(&action.event));
                        }
                    }
                }
                // A `<cancel>` of the id its `sendid` names; one computed by
                // a `sendidexpr` is an expression of a data model the model
                // has no translation of.
                "cancel" if !action.sendidexpr.trim().is_empty() => {
                    self.refuse(place, Construct::Cancel("a sendidexpr"));
                }
                "cancel" => {
                    let id = action.sendid.trim();
                    timers.push(cancel_timer(&static_terms::code_points(id)));
                    made.timers.push(Timer::Cancel(id.to_string()));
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
                sequence(&timers),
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
                    sequence(&timers),
                    sequence(&calls)
                )
            }
            _ => format!(
                "(LET {}\n              IN Effect({current}, {}, {}, {}, {}))",
                steps.join("\n                  "),
                sequence(&raised),
                sequence(&sent),
                sequence(&timers),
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
        let refused = untranslated_send_parts(action, false);
        if !refused.is_empty() {
            for part in refused {
                self.refuse(place, part);
            }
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
    /// module is the reference's (`Refines`). The flat module extends the
    /// module of the document's assumptions of the constants a run gives
    /// (docs/adr/0156, D4), written beside it.
    fn module(
        &mut self,
        module: &str,
        document: &str,
        w3c_verdict: bool,
        slots: Slots,
    ) -> (String, document_flat::FlatModules) {
        self.whole_document();
        self.state_ids();
        if self.composes {
            self.child_invokes();
        }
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
        self.one_values_alone();
        self.values.past_tlc.sort_unstable();
        self.values.past_tlc.dedup();
        let flat_module = format!("{module}{FLAT_SUFFIX}");
        let assumptions_module = format!("{module}{ASSUMPTIONS_SUFFIX}");
        let unwritten = || document_flat::FlatModules {
            flat: String::new(),
            assumptions: String::new(),
        };
        let flat = if self.refusals.is_empty() {
            self.values.capacities = Capacities::of(self.model).held_in(slots);
            let aliases = self.aliases();
            let head = document_flat::Head {
                module: &flat_module,
                machine: module,
                document,
                assumptions: &assumptions_module,
                aliases: &aliases,
                tables: &tables.written,
                w3c_verdict,
            };
            match document_flat::write(&self.values, &head) {
                Ok(flat) => flat,
                Err(why) => {
                    self.refuse("the document", Construct::Tables(why));
                    unwritten()
                }
            }
        } else {
            unwritten()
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
            super::semantics_mark(),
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
            "\\* out must break, beside the invariant it names. The parts of the value",
        );
        line(
            &mut text,
            "\\* modules are the run's, as in the reference: Appendix D reads none of",
        );
        line(
            &mut text,
            "\\* them, and the document's operators it is given read them.",
        );
        line(&mut text, &format!("Promise == INSTANCE {SEMANTICS} WITH"));
        // Only Appendix D's own parts are given TRUE. A part of the value
        // modules is declared once, in the module the document's module and
        // Appendix D's instance of Effects both reach, so a substitution of
        // it here binds the declaration the document's operators read too:
        // TLC evaluates an operator given to the instance inside it, within
        // that instance of Effects (the strict folds of Values.tla), so it read
        // the run's AdditionChecked = FALSE as TRUE in StaticOverflow's guard.
        // Appendix D reads no part of the value modules, so leaving each to
        // its own name, as the reference does, changes nothing it says.
        let mut promised = reference_substitutions();
        promised.extend(PARTS.iter().map(|part| format!("{part} <- TRUE")));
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
    /// it makes none, so the empty sequences of calls have a type); and
    /// `$services`, the record of the state of each seam it calls that holds
    /// one (the function of no field where none does).
    fn aliases(&self) -> String {
        let data = if let Some(statics) = &self.statics {
            let fields: Vec<String> = statics
                .order
                .iter()
                .filter_map(|id| {
                    statics
                        .held
                        .get(id)
                        .map(|held| format!("{id}: {}", held.snowcat()))
                })
                .collect();
            if fields.is_empty() {
                "Str -> Int".to_string()
            } else {
                format!("{{{}}}", fields.join(", "))
            }
        } else if self.variables.is_empty() {
            "Str -> Int".to_string()
        } else {
            let fields: Vec<String> = self
                .variables
                .iter()
                .map(|(id, ty)| format!("{id}: {}", ty.snowcat()))
                .collect();
            format!("{{{}}}", fields.join(", "))
        };
        // A `sce-static` event carries the record of its schema's fields
        // (docs/adr/0156, D17), and a call the record of its arguments.
        // An event a send carries one value of carries that value's type
        // (docs/adr/0214, D2).
        let events: Vec<String> = self
            .events
            .iter()
            .map(|name| {
                let data = match (self.values.one_values.get(name), &self.statics) {
                    (Some(held), _) => held.snowcat(),
                    (None, Some(statics)) => statics.event_data(name),
                    (None, None) => "UNIT".to_string(),
                };
                format!("{}({})", event_tag(name), self.carriage.snowcat(&data))
            })
            .collect();
        let mut calls: Vec<String> = self
            .calls
            .iter()
            .map(|name| {
                let data = self.call_arguments.get(name).map_or_else(
                    || "UNIT".to_string(),
                    |arguments| {
                        let typed: Vec<String> = arguments
                            .iter()
                            .map(|(argument, ty)| format!("{argument}: {ty}"))
                            .collect();
                        format!("{{{}}}", typed.join(", "))
                    },
                );
                format!("{}({data})", call_tag(name))
            })
            .collect();
        // docs/adr/0214, D1: a send out of the session is an output among
        // the calls, where it goes, the processor it goes by and its event.
        if !self.values.sends.is_empty() {
            calls.push(format!("{SEND_TAG}({{to: Str, via: Str, event: $event}})"));
        }
        // docs/adr/0214, the amendment of 2026-12-09, S17: a send to an
        // instance of an open machine, its machine, its id and its event.
        if !self.values.instance_sends.is_empty() {
            calls.push(format!(
                "{SEND_INSTANCE_TAG}({{machine: Str, instance: {}, event: $event}})",
                static_terms::TEXT_TYPE
            ));
        }
        let variant = |alternatives: &[String], none: &str| {
            if alternatives.is_empty() {
                none.to_string()
            } else {
                alternatives.join("\n        | ")
            }
        };
        format!(
            "(*\n  @typeAlias: data = {data};\n  @typeAlias: event =\n          {};\n  \
             @typeAlias: call =\n          {};\n  @typeAlias: services = {};\n*)\n\
             {DOCUMENT_PREFIX}Types == TRUE\n\n{}",
            variant(&events, "Str"),
            variant(&calls, "Str"),
            self.services,
            data_saved_text(self.values.data_saved),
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
        // Before the table of names: the events a call answers are among
        // its names.
        let seams = self.seam_calls(prefix);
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
            done.push((id.clone(), self.carriage.event(&name)));
            self.events.insert(name);
        }
        self.events.insert(String::new());
        self.values.events = self.events.iter().cloned().collect();
        if let Some(statics) = &self.statics {
            self.values.payloads = statics
                .payloads
                .iter()
                .filter_map(|(event, fields)| Some((event.clone(), fields.clone().ok()?)))
                .collect();
        }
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

        // The algorithms the conditions and blocks call come first, after the
        // tables of the normal forms they read, which are read once every
        // expression is translated.
        let mut text = self.text_forms(typed);
        text.push_str(&self.algorithm_text);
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
        // Early binding: every <data> is bound when the document starts. A
        // model whose datamodel starts as each value written (`data0`) has no
        // block that binds one; a `sce-static` document's computes each value
        // in the block it names (`Writer::static_data`).
        let bind = self
            .values
            .bind
            .as_deref()
            .map_or_else(|| "NoContent".to_string(), tla_string);
        define(&mut text, "BindData", "Str", &bind);
        // docs/adr/0115, D15: the datamodels the environment may give as a
        // turn opens, each value the deployment supplies chosen at the start
        // alone and each input at every turn (AppendixD.tla's Sample).
        let sample = self.sample();
        define(
            &mut text,
            "Sample(start, d)",
            "(Bool, $data) => Set($data)",
            &sample,
        );
        if let Some(statics) = &self.statics {
            // The kind of each <data>, as a predicate of the datamodel: the
            // document's part of the type invariant (docs/adr/0156, D17).
            let mut names = Printer::new(&self.prefix, &mut self.fresh);
            let predicates: Vec<String> = statics
                .order
                .iter()
                .filter_map(|id| {
                    statics
                        .held
                        .get(id)
                        .map(|held| held.predicate(&format!("d.{id}"), &mut names))
                })
                .collect();
            let holds = if predicates.is_empty() {
                "TRUE".to_string()
            } else {
                predicates.join(" /\\ ")
            };
            define(&mut text, "DataOK(d)", "$data => Bool", &holds);
        }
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
        define(&mut text, "NoEvent", "$event", &self.carriage.event(""));
        define(
            &mut text,
            "Done",
            "Str -> $event",
            &function("s", &states, &done, &no_event),
        );
        // docs/adr/0243, D5: an entry of a journal a state takes comes from
        // outside only while a state that takes the journal is active
        // (AppendixD.tla's Handed).
        let takers = self.takers();
        let taken_tags: Vec<String> = takers
            .keys()
            .map(|name| tla_string(&event_tag(name)))
            .collect();
        let taken_by: Vec<(String, String)> = takers
            .iter()
            .map(|(name, states)| {
                let quoted: Vec<String> = states.iter().map(|state| tla_string(state)).collect();
                (event_tag(name), format!("{{{}}}", quoted.join(", ")))
            })
            .collect();
        define(
            &mut text,
            "Takers",
            "Str -> Set(Str)",
            &function(
                "t",
                &format!("{{{}}}", taken_tags.join(", ")),
                &taken_by,
                "{}",
            ),
        );
        self.values.takers = takers;
        if self.carriage == Carriage::Originated {
            // docs/adr/0214, the amendment of 2026-12-09, S15: the origin of
            // an event, which `_event.origin` reads, of whatever name it is.
            let arms: Vec<(String, String)> = self
                .events
                .iter()
                .map(|name| {
                    let tag = tla_string(&event_tag(name));
                    (
                        format!("VariantTag(e) = {tag}"),
                        format!("VariantGetUnsafe({tag}, e).origin"),
                    )
                })
                .collect();
            define(
                &mut text,
                "OriginOf(e)",
                &format!("$event => {}", static_terms::TEXT_TYPE),
                &format!("{}\n      [] OTHER -> {NO_ORIGIN}", case_text(&arms)),
            );
        }
        if typed {
            // The document's part of the type invariant of its flat module
            // (docs/adr/0156, D4): an event is one of its table of names,
            // carrying what its schema declares; a datamodel outside
            // sce-static holds each <data> at its type, a sce-static one's
            // kinds being its DataOK above; and a call is one the document
            // makes.
            let tag = |value: &str| format!("VariantTag({value})");
            let mut event_ok = vec![format!("{} \\in {prefix}EventTags", tag("e"))];
            if let Some(statics) = &self.statics {
                for (name, fields) in statics
                    .payloads
                    .iter()
                    .filter(|(name, _)| self.events.contains(name.as_str()))
                {
                    if let Some(fields) = fields.as_ref().ok().filter(|fields| !fields.is_empty()) {
                        let event = tla_string(&event_tag(name));
                        let carried = Held::Record {
                            alias: name.clone(),
                            identity: payload_identity(&statics.scope, name),
                            fields: fields.clone(),
                        }
                        .predicate(
                            &self.carriage.data(&format!("VariantGetUnsafe({event}, e)")),
                            &mut Printer::new(&self.prefix, &mut self.fresh),
                        );
                        event_ok.push(format!("({} = {event} => {carried})", tag("e")));
                    }
                }
            }
            // An event a send carries one value of carries a value of its
            // kind (docs/adr/0214, D2).
            for (name, held) in self
                .values
                .one_values
                .iter()
                .filter(|(name, _)| self.events.contains(name.as_str()))
            {
                let event = tla_string(&event_tag(name));
                let carried = held.predicate(
                    &self.carriage.data(&format!("VariantGetUnsafe({event}, e)")),
                    &mut Printer::new(&self.prefix, &mut self.fresh),
                );
                event_ok.push(format!("({} = {event} => {carried})", tag("e")));
            }
            define(
                &mut text,
                "EventOK(e)",
                "$event => Bool",
                &event_ok.join(" /\\ "),
            );
            if self.statics.is_none() {
                let mut names = Printer::new(&self.prefix, &mut self.fresh);
                let held: Vec<String> = self
                    .variables
                    .iter()
                    .map(|(id, ty)| match ty {
                        Ty::Int => format!("d.{id} \\in Int"),
                        Ty::Bool => format!("d.{id} \\in BOOLEAN"),
                        Ty::Name => format!("{prefix}EventOK(d.{id})"),
                        Ty::Value(held) => held.predicate(&format!("d.{id}"), &mut names),
                        Ty::Absent => format!("d.{id} = Absent"),
                    })
                    .collect();
                let holds = if held.is_empty() {
                    "TRUE".to_string()
                } else {
                    held.join(" /\\ ")
                };
                define(&mut text, "DataOK(d)", "$data => Bool", &holds);
            }
            let calls: Vec<String> = self
                .calls
                .iter()
                .map(|name| tla_string(&call_tag(name)))
                .collect();
            let mut outputs: Vec<String> = Vec::new();
            if !calls.is_empty() {
                outputs.push(format!("{} \\in {{{}}}", tag("c"), calls.join(", ")));
            }
            // docs/adr/0214, D1: a send out of the session is one the
            // document writes, to where it writes it, of an event of its own.
            if !self.values.sends.is_empty() {
                let send = tla_string(SEND_TAG);
                let told = format!("VariantGetUnsafe({send}, c)");
                let event = tag(&format!("{told}.event"));
                let written: Vec<String> = self
                    .values
                    .sends
                    .iter()
                    .map(|sent| {
                        format!(
                            "({told}.to = {} /\\ {told}.via = {} /\\ {event} = {})",
                            tla_string(&sent.to),
                            tla_string(&sent.via),
                            tla_string(&event_tag(&sent.event))
                        )
                    })
                    .collect();
                outputs.push(format!(
                    "({} = {send} /\\ ({}) /\\ {prefix}EventOK({told}.event))",
                    tag("c"),
                    written.join(" \\/ ")
                ));
            }
            // docs/adr/0214, the amendment of 2026-12-09, S17: a send to an
            // instance is one the document writes, to an instance of the
            // machine it names, of an event of its own.
            if !self.values.instance_sends.is_empty() {
                let tagged = tla_string(SEND_INSTANCE_TAG);
                let told = format!("VariantGetUnsafe({tagged}, c)");
                let event = tag(&format!("{told}.event"));
                let written: Vec<String> = self
                    .values
                    .instance_sends
                    .iter()
                    .map(|sent| {
                        format!(
                            "({told}.machine = {} /\\ {event} = {})",
                            tla_string(&sent.machine),
                            tla_string(&event_tag(&sent.event))
                        )
                    })
                    .collect();
                outputs.push(format!(
                    "({} = {tagged} /\\ ({}) /\\ {prefix}EventOK({told}.event))",
                    tag("c"),
                    written.join(" \\/ ")
                ));
            }
            let call_ok = if outputs.is_empty() {
                text.push_str("\\* The document makes no call of the host.\n");
                "FALSE".to_string()
            } else {
                outputs.join(" \\/ ")
            };
            define(&mut text, "CallOK(c)", "$call => Bool", &call_ok);
        }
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
                .map(|(key, guard)| (format!("cond = {}", tla_string(key)), guard.clone()))
                .collect();
            arms.push(("OTHER".to_string(), "Holds(FALSE)".to_string()));
            define(
                &mut text,
                "Guard(cond, data, event, conf)",
                &guard_type,
                &case_text(&arms),
            );
        }
        let execute_type = format!("(Str, $data, $event, $fconf, Seq($pending)) => {EFFECT_TYPE}");
        if self.generates_ids {
            text.push_str(
                "\\* What every id the machine generates for a send begins with: no text the\n\
                 \\* document writes begins with it (docs/adr/0156, D17).\n",
            );
            define(
                &mut text,
                "IdPrefix",
                "Seq(Int)",
                &static_terms::code_points(&id_prefix(&self.texts, self.joins)),
            );
        }
        if self.blocks.is_empty() {
            text.push_str("\\* The document has no executable content.\n");
            define(
                &mut text,
                "Execute(block, data, event, conf, pending)",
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
                "Execute(block, data, event, conf, pending)",
                &execute_type,
                &case_text(&arms),
            );
        }
        text.push_str(&seams);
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
        let exit = matches!(handler, Handler::Exit);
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
            // docs/adr/0214, the amendment of 2026-12-09, S22: the exit of a
            // state cancels the children its <invoke>s started, after its
            // <onexit>, as Appendix D's exitStates does.
            let cancelled: Vec<String> = if exit {
                self.children
                    .iter()
                    .filter(|child| child.state == *id)
                    .map(|child| child.field.clone())
                    .collect()
            } else {
                Vec::new()
            };
            if actions.is_empty() && cancelled.is_empty() {
                continue;
            }
            let place = format!("the <{kind}> of state `{id}`");
            let name = format!("{kind} {id}");
            self.exiting = exit;
            let written = self.block(&place, name.clone(), &actions, None);
            self.exiting = false;
            let written = if cancelled.is_empty() {
                written
            } else {
                Some(self.cancelling(&name, written.is_some(), &cancelled))
            };
            if let Some(name) = written {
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

    /// The block `name` of a state's exit as it cancels the children of the
    /// state's `<invoke>`s after its `<onexit>` (docs/adr/0214, the amendment
    /// of 2026-12-09, S22): each of `fields`, which hold whether each runs,
    /// cleared where the block was not cut, whether or not a failure ended
    /// it, as Appendix D's exitStates cancels after a state's handlers
    /// whatever they did. `ran` says whether the state has an `<onexit>`,
    /// whose effect the block written under `name` holds; one that has none
    /// is given a block that clears the fields alone.
    fn cancelling(&mut self, name: &str, ran: bool, fields: &[String]) -> String {
        let cleared: Vec<String> = fields
            .iter()
            .map(|field| format!("!.{field} = FALSE"))
            .collect();
        let cleared = cleared.join(", ");
        if ran {
            let bound = self.fresh_name("Uninvoked");
            if let Some((_, effect)) = self
                .blocks
                .iter_mut()
                .find(|(written, _)| written.as_str() == name)
            {
                *effect = format!(
                    "(LET {bound} == ({effect})\n IN  IF {bound}.cut THEN {bound}\n     \
                     ELSE [{bound} EXCEPT !.data = [@ EXCEPT {cleared}]])"
                );
            }
        } else {
            self.blocks.push((
                name.to_string(),
                format!("[Unchanged(data) EXCEPT !.data = [@ EXCEPT {cleared}]]"),
            ));
        }
        name.to_string()
    }

    /// Each `<invoke>` of the document as a child session the model composes
    /// (docs/adr/0214, the amendment of 2026-12-09, S20 and S21), in document
    /// order: one of the SCXML processor that names a document beside this
    /// one by its `src` and writes its `id`, each other part of one refused by
    /// name, and an `<invoke>` of another type refused as one whose session
    /// the model does not run. A call of a seam is a step of its own
    /// (docs/adr/0170). Each child's `done.invoke.<id>` is put among the
    /// names of the table, as an event the document takes.
    fn child_invokes(&mut self) {
        let model = self.model;
        let tables = self.tables;
        for row in &tables.states {
            let Some(state) = model.states.get(&row.id) else {
                continue;
            };
            let place = format!("state `{}`", row.id);
            for invoke in &state.invokes {
                let info = match invoke {
                    // A call of a seam, and the invocation of a host feature a
                    // standard seam states, is a step of its own (docs/adr/0170,
                    // the amendment of 2026-12-09).
                    Invoke::Unsupported(info)
                        if info.seam_call.is_some() || seam_calls::host_seam(info).is_ok() =>
                    {
                        continue
                    }
                    Invoke::Scxml(info) => info,
                    Invoke::Hybrid(_) => {
                        self.refuse(place.clone(), Construct::ChildInvoke(CHILD_COMPUTED));
                        continue;
                    }
                    Invoke::MeshRpc(_) | Invoke::Unsupported(_) => {
                        self.refuse(place.clone(), Construct::ChildInvoke(CHILD_OTHER_TYPE));
                        continue;
                    }
                };
                let base = &info.common.base;
                let src = child_src(info);
                let unnamed = base.id_generated
                    || base.invoke_id.trim().is_empty()
                    || !base.idlocation.trim().is_empty();
                let mut whole = true;
                for (refused, why) in [
                    (src.is_none(), CHILD_NOT_BESIDE),
                    (unnamed, CHILD_UNNAMED),
                    (
                        !base.params.is_empty() || !info.namelist.trim().is_empty(),
                        CHILD_HANDED,
                    ),
                    (info.common.autoforward, CHILD_FORWARDED),
                    (info.finalizes(), CHILD_FINALIZED),
                    (
                        self.children.iter().any(|child| child.id == base.invoke_id),
                        CHILD_TWICE,
                    ),
                ] {
                    if refused {
                        self.refuse(place.clone(), Construct::ChildInvoke(why));
                        whole = false;
                    }
                }
                let Some(src) = src.filter(|_| whole) else {
                    continue;
                };
                let id = base.invoke_id.clone();
                self.string(&place, &id);
                let done = self.event(&place, &format!("done.invoke.{id}"));
                let unreached = self.unreached();
                let field = format!("{INVOKED_DATA_PREFIX}{}", self.children.len() + 1);
                self.children.push(ChildInvoke {
                    id,
                    state: row.id.clone(),
                    src,
                    field,
                    done,
                    unreached,
                });
            }
        }
        self.values.children = self.children.clone();
    }

    /// The place among the children the model composes of the one `target`
    /// names, `#_<id>`: none for a target that names no child of the
    /// document.
    fn child_of(&self, target: &str) -> Option<usize> {
        let id = target.strip_prefix("#_")?;
        self.children.iter().position(|child| child.id == id)
    }

    /// The statement that tells the send of the event `name`, written
    /// `event`, to the child of the `<invoke>` at `child` among those the
    /// model composes, by the target `target` names it with, that `making`
    /// reads (docs/adr/0214, the amendment of 2026-12-09, S22): where the
    /// child runs, the output to the target as written, which the
    /// composition hands the child; where it does not, error.communication
    /// where the document declares it, and the block ends, as the runtime's
    /// send to an invocation that is not running does. A send that waits is
    /// the output as it comes due, whether or not the child runs then, which
    /// the composition reads as it hands the event over (S25). A send with no
    /// delay in an `<onexit>`, and one whose event `eventexpr` computes, is
    /// refused by name (S21, S24).
    fn child_output(
        &mut self,
        place: &str,
        making: &Making<'_>,
        (target, child): (&str, usize),
        name: &str,
        event: &str,
    ) -> Option<String> {
        if !making.action.eventexpr.trim().is_empty() {
            self.refuse(place, Construct::Send(CHILD_SEND_COMPUTED));
            return None;
        }
        if making.delayed {
            return Some(self.output(place, making, (target, ""), name, event));
        }
        if self.exiting {
            self.refuse(place, Construct::Send(CHILD_SEND_EXIT));
            return None;
        }
        self.sends_child = true;
        let field = self.children[child].field.clone();
        let sent = self.output(place, making, (target, ""), name, event);
        let unreached = self.unreached();
        let d = making.d;
        Some(format!(
            "(IF {d}.{field} THEN {sent} ELSE Failed({d}, {unreached}))"
        ))
    }

    /// What a document whose model composes its children does that a step
    /// of the model, taken whole, does not hold, each refused by name
    /// (docs/adr/0214, the amendment of 2026-12-09, S21 and S24): an event's
    /// origin read, which the events between a session and its child do not
    /// carry, and a send to a child beside one with no delay to the
    /// session's own external queue.
    fn children_alone(&mut self) {
        if self.children.is_empty() {
            return;
        }
        if self.reads_origin {
            self.refuse("the document", Construct::ChildInvoke(CHILD_ORIGIN));
        }
        if self.sends_child && self.sends_own_now {
            self.refuse("the document", Construct::Send(CHILD_SEND_ORDER));
        }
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
                    // The event whose data `_event.data` is, as every lane
                    // reads it: the one the transition names.
                    let trigger = Some(transition.event.as_str()).filter(|event| !event.is_empty());
                    let cond = self.condition(&place, &transition.cond, trigger);
                    let actions: Vec<&Action> = transition.actions.iter().collect();
                    // A test of a field of the event's data in the condition
                    // proves it in the transition's content, which reads the
                    // same data (docs/adr/0055, section 3).
                    if self.statics.is_some() {
                        self.proven =
                            crate::forge::narrowing::proves_written(&transition.cond, true)
                                .of_payload();
                    }
                    let content = self.block(&place, path, &actions, trigger);
                    self.proven = narrowing::Facts::none();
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
                    let content = self.block(&place, format!("initial {id}"), &actions, None);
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
                    let content = self.block(&place, format!("default {id}"), &actions, None);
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

/// The translation of a `sce-static` document's data, conditions and blocks
/// (docs/adr/0156, D17): each expression the computation the data model's
/// judge types ([`static_terms::computation`]), written as the answers of
/// `docs/formal/Checked.tla`, and each block the composition of its
/// statements' effects by `docs/formal/Effects.tla`.
impl<'m> Writer<'m> {
    /// The document's `<data>` of every `<datamodel>` ([`Self::bound`]) under
    /// `sce-static`: `DocData0`, each field its kind's start value, and the
    /// block that binds them when the session starts ([`BIND_BLOCK`]), which
    /// computes each value written in document order. Each `<data>` is bound
    /// whatever the one before it did: a `<data>` whose value fails is bound
    /// empty, raising error.execution, and the next one is bound, so a failure
    /// here leaves the field its start value and ends nothing.
    fn static_data(&mut self) -> String {
        let model = self.model;
        self.integers = true;
        // Each <data> the model holds, in document order, and those of them
        // the block that binds the data computes: a value the deployment
        // supplies and an input are the environment's (`DocSample`).
        let mut held_data: Vec<(&'m Variable, Held)> = Vec::new();
        let mut bindings: Vec<(&'m Variable, Held)> = Vec::new();
        // Each view with a viewer the document holds, whose plan is written
        // once the kinds of the tables it binds are known.
        let mut viewed: Vec<&'m crate::model::HeldView> = Vec::new();
        for variable in self.bound() {
            let place = format!("the <data> `{}`", variable.id);
            if !is_tla_identifier(&variable.id) {
                self.refuse(place.clone(), Construct::Name(variable.id.clone()));
            }
            let refused = if variable.is_input() || variable.from_deployment {
                // docs/adr/0109, D12 and docs/adr/0172, D1: no value of the
                // document's; the environment gives it (docs/adr/0115, D15).
                match self.chosen_kind(variable) {
                    Ok(held) => {
                        held_data.push((variable, held));
                        None
                    }
                    Err(construct) => {
                        if variable.is_input() {
                            self.inputs.push(variable.id.clone());
                        }
                        Some(construct)
                    }
                }
            } else if variable.from_open {
                Some(Construct::Data(OPENED))
            } else if let Some(view) = model.views.iter().find(|view| view.id == variable.id) {
                if view
                    .resolved
                    .as_ref()
                    .is_some_and(|resolved| !resolved.has_one_value())
                {
                    // docs/adr/0151, D9: a value per viewer, which is no field
                    // of the data; a self-composition reads its plan. One of a
                    // view with parameters is per binding (docs/adr/0194, D1),
                    // which the translation of its plan refuses by name.
                    viewed.push(view);
                    if let Some(statics) = self.statics.as_mut() {
                        statics.viewed.insert(variable.id.clone());
                        statics.unheld.insert(variable.id.clone());
                    }
                    None
                } else {
                    // docs/adr/0151, D9: one value, the query of the tables it
                    // binds, which every expression reads.
                    Some(Construct::View(variable.id.clone()))
                }
            } else if variable
                .value_type
                .as_ref()
                .is_some_and(|ty| !ty.member_uses().is_empty())
            {
                // docs/adr/0164, D11: a tree, whatever it starts as.
                Some(Construct::Inductive(variable.id.clone()))
            } else {
                match variable
                    .value_type
                    .as_ref()
                    .map(|ty| static_terms::held(ty, &model.imported_type_scope))
                {
                    None => Some(Construct::Data(
                        "no sce:type, which a sce-static document declares on every <data>",
                    )),
                    Some(Ok(held)) => {
                        held_data.push((variable, held.clone()));
                        // docs/adr/0108, D1: a list, a map and a set start
                        // empty, and one written no value is bound none.
                        let starts_empty = held.is_collection()
                            && variable.expr.trim().is_empty()
                            && variable.record_fields.is_empty()
                            && variable.src.is_empty()
                            && variable.content.trim().is_empty();
                        if !starts_empty {
                            bindings.push((variable, held));
                        }
                        None
                    }
                    Some(Err(Unheld::Real)) => Some(Construct::Real),
                    Some(Err(Unheld::Decimal)) => Some(Construct::Decimal),
                    Some(Err(Unheld::Inductive)) => Some(Construct::Inductive(variable.id.clone())),
                    Some(Err(Unheld::Kind(why))) => Some(Construct::Data(why)),
                }
            };
            if let Some(construct) = refused {
                if let Some(statics) = self.statics.as_mut() {
                    statics.unheld.insert(variable.id.clone());
                }
                self.refuse(place, construct);
            }
        }
        // docs/adr/0172, D6: the moment each turn opens at, held after the
        // data where the document reads it and the exploration names it.
        let instant = self.instant();
        // docs/adr/0163, D15: what the lifts into each variable read through
        // a turn, held after the data and the instant.
        let lifted = self.lifted(&held_data);
        // docs/adr/0214, S10: the session's id, chosen as it starts, held
        // last, where a target names a session by a non-empty id.
        let session = self.session_choice();
        // docs/adr/0214, the amendment of 2026-12-09, S22: whether each child
        // the model composes runs, held after the session's id.
        let invoked: Vec<(String, Held)> = self
            .children
            .iter()
            .map(|child| (child.field.clone(), Held::Boolean))
            .collect();
        if let Some(statics) = self.statics.as_mut() {
            for (variable, held) in &held_data {
                statics.held.insert(variable.id.clone(), held.clone());
                statics.order.push(variable.id.clone());
            }
            if let Some(held) = &instant {
                statics.held.insert(INSTANT_DATA.to_string(), held.clone());
                statics.order.push(INSTANT_DATA.to_string());
            }
            for (field, held) in &lifted {
                statics.held.insert(field.clone(), held.clone());
                statics.order.push(field.clone());
            }
            if let Some(held) = &session {
                statics.held.insert(SESSION_DATA.to_string(), held.clone());
                statics.order.push(SESSION_DATA.to_string());
            }
            for (field, held) in &invoked {
                statics.held.insert(field.clone(), held.clone());
                statics.order.push(field.clone());
            }
        }
        // docs/adr/0151, D7: the plan of each view with a viewer over the
        // kinds of the tables it binds, and what the machine publishes.
        let kinds: BTreeMap<String, Held> = held_data
            .iter()
            .map(|(variable, held)| (variable.id.clone(), held.clone()))
            .collect();
        for view in viewed {
            let Some(resolved) = &view.resolved else {
                continue;
            };
            let translated = resolved
                .reference
                .as_ref()
                .map_err(String::clone)
                .and_then(|plan| {
                    super::view_model::translate(&view.id, plan, &resolved.tables, &kinds)
                });
            match translated {
                Ok(translated) => self.values.views.push((view.id.clone(), translated)),
                Err(why) => self.refuse(
                    format!("the <data> `{}`", view.id),
                    Construct::ViewPlan {
                        id: view.id.clone(),
                        why,
                    },
                ),
            }
        }
        self.values.published = held_data
            .iter()
            .filter(|(variable, _)| variable.is_published())
            .map(|(variable, _)| variable.id.clone())
            .collect();
        for (variable, held) in &held_data {
            // What a property reads of the data (`Facts`): every kind the
            // model holds, in the form it holds it (docs/adr/0156, D17).
            let ty = Ty::of_held(held);
            if matches!(ty, Ty::Int | Ty::Bool) {
                self.variables.push((variable.id.clone(), ty.clone()));
            }
            self.read_data.push((variable.id.clone(), ty));
        }
        self.values.typed = Some(
            held_data
                .iter()
                .map(|(variable, held)| (variable.id.clone(), held.clone()))
                .chain(
                    instant
                        .iter()
                        .map(|held| (INSTANT_DATA.to_string(), held.clone())),
                )
                .chain(lifted.iter().cloned())
                .chain(
                    session
                        .iter()
                        .map(|held| (SESSION_DATA.to_string(), held.clone())),
                )
                .chain(invoked.iter().cloned())
                .collect(),
        );
        let bound = self.composed(
            "data",
            bindings.len(),
            Composition::EachAlone,
            |writer, at, d| {
                let (variable, held) = &bindings[at];
                writer.bind(variable, held, d)
            },
        );
        if let Some(effect) = bound {
            self.blocks.push((BIND_BLOCK.to_string(), effect));
            self.values.bind = Some(BIND_BLOCK.to_string());
        }
        let fields: Vec<String> = held_data
            .iter()
            .map(|(variable, held)| format!("{} |-> {}", variable.id, held.start()))
            .chain(
                instant
                    .iter()
                    .map(|held| format!("{INSTANT_DATA} |-> {}", held.start())),
            )
            .chain(
                lifted
                    .iter()
                    .map(|(field, held)| format!("{field} |-> {}", held.start())),
            )
            .chain(
                session
                    .iter()
                    .map(|held| format!("{SESSION_DATA} |-> {}", held.start())),
            )
            .chain(
                invoked
                    .iter()
                    .map(|(field, held)| format!("{field} |-> {}", held.start())),
            )
            .collect();
        if fields.is_empty() {
            "[v \\in {} |-> 0]".to_string()
        } else {
            format!("[{}]", fields.join(", "))
        }
    }

    /// The kind of the `<data>` `variable` whose value the environment gives
    /// (docs/adr/0115, D15): a value the deployment supplies, chosen once as
    /// the session starts (docs/adr/0109, D12), or an input of the host's,
    /// chosen again as each turn opens (docs/adr/0172, D2 and D6). The set
    /// it is chosen from is recorded ([`Self::choices`]): the values the
    /// exploration names for it, or, where it names none, every value of a
    /// `bool`, of an enum or of the range an input declares (D1a). Any other
    /// kind it names nothing for is refused by name, since no run explores
    /// every value of it.
    fn chosen_kind(&mut self, variable: &Variable) -> Result<Held, Construct> {
        let (when, unnamed, given) = if variable.is_input() {
            (Chosen::Sampled, INPUT, self.given.sampled)
        } else {
            (Chosen::Deployed, DEPLOYED, self.given.deployed)
        };
        if self.role == Role::Observer {
            return Err(Construct::Data(OBSERVER_GIVEN));
        }
        if variable
            .value_type
            .as_ref()
            .is_some_and(|ty| !ty.member_uses().is_empty())
        {
            return Err(Construct::Inductive(variable.id.clone()));
        }
        let held = match variable
            .value_type
            .as_ref()
            .map(|ty| static_terms::held(ty, &self.model.imported_type_scope))
        {
            None => {
                return Err(Construct::Data(
                    "no sce:type, which a sce-static document declares on every <data>",
                ))
            }
            Some(Ok(held)) => held,
            Some(Err(Unheld::Real)) => return Err(Construct::Real),
            Some(Err(Unheld::Decimal)) => return Err(Construct::Decimal),
            Some(Err(Unheld::Inductive)) => return Err(Construct::Inductive(variable.id.clone())),
            Some(Err(Unheld::Kind(why))) => return Err(Construct::Data(why)),
        };
        let range = variable
            .input_range
            .as_ref()
            .map(|range| (range.min, range.max));
        let every = every_value(&held, range);
        let values = match given.iter().find(|given| given.name == variable.id) {
            Some(given) => {
                let mut terms: Vec<String> = Vec::with_capacity(given.values.len());
                for written in &given.values {
                    let at = Some(Place::variable(&variable.id));
                    let term = self.named_value(&held, written, at).and_then(|(term, _)| {
                        match (range, explored_integer(written)) {
                            (Some((min, max)), Some(number)) if number < min || number > max => {
                                Err(format!(
                                    "{number} is outside the range {min}..{max} `{}` declares",
                                    variable.id
                                ))
                            }
                            _ => Ok(term),
                        }
                    });
                    match term {
                        Ok(term) => terms.push(term),
                        Err(why) => self.problems.push(format!(
                            "the values of `{}`{}: {why}",
                            variable.id,
                            given_at(given)
                        )),
                    }
                }
                terms.sort();
                terms.dedup();
                if every
                    .as_ref()
                    .is_none_or(|(_, count)| *count != terms.len())
                {
                    self.values.bounds.push(format!(
                        "the values of `{}` the exploration names ({})",
                        variable.id,
                        terms.len()
                    ));
                }
                format!("{{{}}}", terms.join(", "))
            }
            None => match every {
                Some((set, _)) => {
                    if let Some((min, max)) = range {
                        self.integers |= min < 0;
                        for end in [min, max] {
                            if i32::try_from(end).is_err() {
                                self.values.past_tlc.push(end);
                            }
                        }
                    }
                    set
                }
                None => return Err(Construct::Data(unnamed)),
            },
        };
        self.choices.push((variable.id.clone(), when, values));
        self.values.chosen.push((variable.id.clone(), when));
        Ok(held)
    }

    /// The turn's instant, `_x.now_ms` (docs/adr/0172, D3), as the model
    /// holds it where the document reads it: a `uint64` chosen as each turn
    /// opens from the moments the exploration names for it
    /// (`<sce:sampled data="_x.now_ms">`), never below the last turn's (D6).
    /// Its choice is recorded ([`Self::choices`]) and its moments are a
    /// bound every run chooses from, so its last moment is where time ends
    /// in the model, by name. None where the document reads no instant, the
    /// exploration names no moment of it, or the model is an observer's, to
    /// which no environment gives one: each read is then refused by name
    /// ([`INSTANT`]).
    fn instant(&mut self) -> Option<Held> {
        let instant = crate::forge::expr::TURN_INSTANT;
        if self.role == Role::Observer || !crate::forge::turn_sample::reads_instant(self.model) {
            return None;
        }
        let sampled = self.given.sampled;
        let given = sampled.iter().find(|given| given.name == instant)?;
        let held = Held::Integer(Width {
            signed: false,
            bits: 64,
        });
        let terms = self.explored_terms(&held, given, &format!("the moments of `{instant}`"));
        self.values.last_moment = given
            .values
            .iter()
            .filter_map(|written| explored_integer(written.as_str()))
            .max();
        self.values.bounds.push(format!(
            "the moments of `{instant}` the exploration names ({})",
            terms.len()
        ));
        let values = format!("{{{}}}", terms.join(", "));
        self.choices
            .push((INSTANT_DATA.to_string(), Chosen::Instant, values));
        self.values
            .chosen
            .push((INSTANT_DATA.to_string(), Chosen::Instant));
        Some(held)
    }

    /// The session's id as the model holds it where a target of the document
    /// names a session by a non-empty id (docs/adr/0214, S10): a text chosen
    /// once as the session starts, among those ids and one none of them names
    /// ([`unnamed_session_id`]), each as its code points. Its choice is
    /// recorded ([`Self::choices`]). None where no target names such an id,
    /// or the model is an observer's, which sends nothing.
    fn session_choice(&mut self) -> Option<Held> {
        if self.role == Role::Observer {
            return None;
        }
        let named = session_ids(self.model);
        if named.is_empty() {
            return None;
        }
        let unnamed = unnamed_session_id(&named);
        let ids: Vec<&String> = named.iter().chain(std::iter::once(&unnamed)).collect();
        let longest = ids.iter().map(|id| id.chars().count()).max().unwrap_or(0);
        let values: Vec<String> = ids.iter().map(|id| static_terms::code_points(id)).collect();
        self.choices.push((
            SESSION_DATA.to_string(),
            Chosen::Session,
            format!("{{{}}}", values.join(", ")),
        ));
        self.values
            .chosen
            .push((SESSION_DATA.to_string(), Chosen::Session));
        self.values.unnamed_session = Some(unnamed);
        Some(Held::Text {
            bound: u32::try_from(longest).unwrap_or(u32::MAX),
        })
    }

    /// What the lifts into each variable read (docs/adr/0163, D15), as the
    /// model holds it: a `<sce:lift>` reads a text the model holds no reader
    /// of, so what the text reads as is the environment's to give, a value of
    /// the variable's kind or the refusal of the text, and the statement
    /// raises nothing either way (docs/adr/0087, section 2.1). A block is a
    /// function of the datamodel (Effects.tla), so the choice is made where
    /// the environment's are, as each turn opens (`DocSample`), and held
    /// under a field of the model's own for each variable its lifts write
    /// ([`LIFT_DATA_PREFIX`]): a record of whether a lift of the turn took
    /// the choice, whether the text is read, the value it reads as and the
    /// refusal of it. Each lift into the variable through one turn reads
    /// that one choice, which every verdict names as a bound.
    ///
    /// The values are those the exploration names for the variable
    /// (`<sce:sampled data>`), each of the kind the variable holds present,
    /// and a variable it names none for has its lifts refused by name
    /// ([`LIFT_UNNAMED`]); the refusals are [`Self::lift_refusals`]. An
    /// observer's lifts are refused, as no environment gives it a text, and
    /// so are the lifts into a variable that write their refusals to two.
    ///
    /// A lift by schema is read exactly, with no choice taken, on each text
    /// the build knows the reading of ([`known_readings`]; docs/adr/0163,
    /// D15, "A violation through a lift"): the text printed of a value the
    /// exploration names, and a text written to be refused as a refusal that
    /// names its code alone. What it knows and what it writes no text of is
    /// recorded for the verdict of a run that takes the choice
    /// ([`ModelTables::lifts`]).
    ///
    /// Each field the model holds so, with its kind, in the order the
    /// document first lifts into its variable; its choice is recorded
    /// ([`Self::choices`], [`Self::lifts`]).
    fn lifted(&mut self, held_data: &[(&Variable, Held)]) -> Vec<(String, Held)> {
        let model = self.model;
        // Each variable a lift writes a value to, in document order, with
        // the variables its lifts write their refusals to and what they
        // read by.
        let mut sites: Vec<LiftSite<'m>> = Vec::new();
        for block in model.content_blocks_in_document_order() {
            for action in block.actions() {
                action.walk(&mut |action: &'m Action| {
                    if action.action_type != "sce_lift" {
                        return;
                    }
                    let (location, refusal) = (action.location.trim(), action.lift_refusal.trim());
                    let at = match sites.iter().position(|site| site.location == location) {
                        Some(at) => at,
                        None => {
                            sites.push(LiftSite {
                                location,
                                refusals: BTreeSet::new(),
                                by_schema: false,
                                codecs: BTreeSet::new(),
                            });
                            sites.len() - 1
                        }
                    };
                    let site = &mut sites[at];
                    site.refusals.insert(refusal);
                    if crate::forge::text_lift::is_text_lift(action) {
                        site.codecs.insert(action.lift_codec.trim());
                    } else {
                        site.by_schema = true;
                    }
                });
            }
        }
        let kind_of = |id: &str| {
            held_data
                .iter()
                .find(|(variable, _)| variable.id == id)
                .map(|(_, held)| held.clone())
        };
        let sampled = self.given.sampled;
        // The texts the exploration names, which a lift through a text
        // codec is read on as they stand.
        let explored = if sites.iter().any(|site| !site.codecs.is_empty()) {
            self.explored_texts(held_data)
        } else {
            Vec::new()
        };
        // The refusals each variable holds, read once however many
        // variables' lifts write theirs to it.
        let mut refusal_sets: BTreeMap<&'m str, Option<LiftRefusals>> = BTreeMap::new();
        let mut fields = Vec::with_capacity(sites.len());
        for site in sites {
            let LiftSite {
                location,
                refusals,
                by_schema,
                codecs,
            } = site;
            self.lift_places.insert(location.to_string());
            self.lift_places
                .extend(refusals.iter().map(|refusal| (*refusal).to_string()));
            if self.role == Role::Observer {
                self.lifts.insert(location.to_string(), Err(LIFT_OBSERVED));
                continue;
            }
            let mut refusals = refusals.into_iter();
            let (Some(refusal), None) = (refusals.next(), refusals.next()) else {
                self.lifts.insert(location.to_string(), Err(LIFT_REFUSALS));
                continue;
            };
            // A variable the model holds no form of is refused where it is
            // declared, and a lift that writes it there alone.
            let (Some(place), Some(Held::Optional(refused))) =
                (kind_of(location), kind_of(refusal))
            else {
                continue;
            };
            let (value, optional) = match place {
                Held::Optional(present) => (*present, true),
                whole => (whole, false),
            };
            let Some(given) = sampled.iter().find(|given| given.name == location) else {
                self.lifts.insert(location.to_string(), Err(LIFT_UNNAMED));
                continue;
            };
            let refusal_set = match refusal_sets.get(refusal) {
                Some(known) => known.clone(),
                None => {
                    let read = self.lift_refusals(refusal, &refused);
                    refusal_sets.insert(refusal, read.clone());
                    read
                }
            };
            let Some(refusal_set) = refusal_set else {
                continue;
            };
            let named = self.explored_pairs(
                &value,
                given,
                &format!("the values a lift reads into `{location}`"),
            );
            let mut values: Vec<String> = named.iter().map(|(term, _)| term.clone()).collect();
            values.sort();
            values.dedup();
            self.values.bounds.push(format!(
                "the values a lift reads into `{location}` the exploration names ({})",
                values.len()
            ));
            self.values.bounds.push(format!(
                "what the lifts into `{location}` read, chosen as each turn opens: every lift \
                 into it through one turn reads alike"
            ));
            let field = format!("{LIFT_DATA_PREFIX}{location}");
            let (known, mut readings) = known_readings(&value, &named, &refusal_set, by_schema);
            let mut through = BTreeMap::new();
            // docs/adr/0156, D17, amended 2026-12-09: each value a lift may
            // read into the variable, which the tables of the normal forms
            // read: each the exploration names, and each a text it names
            // reads as through a codec.
            let mut read_into: Vec<serde_json::Value> =
                named.iter().map(|(_, written)| written.clone()).collect();
            for codec in codecs {
                let read = self.codec_readings(codec, &value, &named, &refused, &explored);
                readings.through.insert(codec.to_string(), read.said);
                readings.unprinted.extend(read.unprinted);
                through.insert(codec.to_string(), read.known);
                read_into.extend(read.read_as);
            }
            self.forms.lifted.insert(location.to_string(), read_into);
            self.values.lifts.insert(field.clone(), readings);
            let (read_as, refused_as) = (self.fresh_name("Lifted"), self.fresh_name("Refused"));
            let choice = |read: &str, value: &str, refusal: &str| {
                format!(
                    "[{LIFT_TAKEN_FIELD} |-> FALSE, {LIFT_READ_FIELD} |-> {read}, value |-> \
                     {value}, {LIFT_REFUSAL_FIELD} |-> {refusal}]"
                )
            };
            let set = format!(
                "({{{} : {read_as} \\in {{{}}}}} \\cup {{{} : {refused_as} \\in {}}})",
                choice("TRUE", &read_as, &refused.start()),
                values.join(", "),
                choice("FALSE", &value.start(), &refused_as),
                refusal_set.set,
            );
            self.choices.push((field.clone(), Chosen::Lifted, set));
            self.values.chosen.push((field.clone(), Chosen::Lifted));
            self.lifts.insert(
                location.to_string(),
                Ok(Lifted {
                    field: field.clone(),
                    refusal: refusal.to_string(),
                    optional,
                    known,
                    through,
                }),
            );
            let kind = Held::Record {
                alias: field.clone(),
                identity: field.clone(),
                fields: vec![
                    (LIFT_TAKEN_FIELD.to_string(), Held::Boolean),
                    (LIFT_READ_FIELD.to_string(), Held::Boolean),
                    ("value".to_string(), value),
                    (LIFT_REFUSAL_FIELD.to_string(), *refused),
                ],
            };
            fields.push((field, kind));
        }
        fields
    }

    /// The refusals a lift writes to the variable `refusal`, a record of
    /// `kind` (docs/adr/0163, D15): those the exploration names for the
    /// variable (`<sce:sampled data>`), or, where it names none, one of each
    /// code the record's `code` declares, every other field as it starts, so
    /// naming no place and no bound. Either is a bound every verdict names.
    /// With the set, each refusal that names its code alone, which a text
    /// written to be refused may be refused as ([`known_readings`]). None
    /// for a record that declares no code, which the refusal record
    /// (docs/adr/0087, section 2.4) does.
    fn lift_refusals(&mut self, refusal: &str, kind: &Held) -> Option<LiftRefusals> {
        let sampled = self.given.sampled;
        if let Some(given) = sampled.iter().find(|given| given.name == refusal) {
            let named = self.explored_pairs(
                kind,
                given,
                &format!("the refusals a lift writes to `{refusal}`"),
            );
            let mut terms: Vec<String> = named.iter().map(|(term, _)| term.clone()).collect();
            terms.sort();
            terms.dedup();
            self.values.bounds.push(format!(
                "the refusals a lift writes to `{refusal}` the exploration names ({})",
                terms.len()
            ));
            let mut bare: Vec<(String, String)> = named
                .iter()
                .filter_map(|(term, written)| {
                    bare_refusal(written).map(|code| (code, term.clone()))
                })
                .collect();
            bare.sort();
            bare.dedup();
            return Some(LiftRefusals {
                set: format!("{{{}}}", terms.join(", ")),
                placed: terms.len().saturating_sub(bare.len()),
                bare,
            });
        }
        let Held::Record { fields, .. } = kind else {
            return None;
        };
        let code = crate::forge::lift::REFUSAL_CODE_FIELD;
        let codes = fields.iter().find_map(|(name, held)| match held {
            Held::Enum { variants, .. } if name == code => Some(variants),
            _ => None,
        })?;
        let bare: Vec<(String, String)> = codes
            .iter()
            .map(|(variant, _)| {
                let written: Vec<String> = fields
                    .iter()
                    .map(|(name, held)| {
                        if name == code {
                            format!("{name} |-> {}", tla_string(variant))
                        } else {
                            format!("{name} |-> {}", held.start())
                        }
                    })
                    .collect();
                (variant.clone(), format!("[{}]", written.join(", ")))
            })
            .collect();
        self.values.bounds.push(format!(
            "the refusals a lift writes to `{refusal}`, one of each code, each naming no place \
             and no bound ({})",
            bare.len()
        ));
        let terms: Vec<&str> = bare.iter().map(|(_, term)| term.as_str()).collect();
        Some(LiftRefusals {
            set: format!("{{{}}}", terms.join(", ")),
            bare,
            placed: 0,
        })
    }

    /// What the build knows of the texts a lift through the text codec
    /// `alias` reads into a variable of the kind `value` (docs/adr/0163, D15,
    /// "A violation through a lift"), as a lift tests them, as a verdict
    /// counts them, and what it knows no text of, each by its name and why.
    /// The codec's plan is walked in the build
    /// ([`crate::forge::grammar_walk::Walker`]), which reads a text as a lane
    /// does and prints one as no lane does:
    ///
    /// - the text the grammar prints of each value of `named`, the values the
    ///   exploration names for the variable, kept where it reads back as the
    ///   value ([`lift_text::printed_through`]); a value whose text does not
    ///   is one the codec's encode refuses (D4), named with why;
    /// - each text written to be refused, the first of each code, read as
    ///   the refusal the read gives it, a record of the kind `refused` as a
    ///   lane writes it, its place, its bound and its offset with its code
    ///   (D12); a code no such text is refused with is named;
    /// - each text of `explored`, the texts the exploration names in an
    ///   event's data or in a value the deployment supplies
    ///   ([`Self::explored_texts`]), read as it stands, a value or a refusal.
    ///
    /// A codec the document's parse read no plan of has no text, by name.
    /// With them, the value each text of `explored` reads as, which the
    /// variable may hold once a lift reads it ([`CodecRead::read_as`]).
    fn codec_readings(
        &mut self,
        alias: &str,
        value: &Held,
        named: &[(String, serde_json::Value)],
        refused: &Held,
        explored: &[String],
    ) -> CodecRead {
        use crate::forge::grammar_walk::{Code, Unread, Walker};
        let model = self.model;
        let mut known: Vec<KnownText> = Vec::new();
        let mut unprinted = Vec::new();
        let walker = model
            .imported_text_codecs
            .get(alias)
            .ok_or_else(|| "this build read no text codec the document imports so".to_string())
            .and_then(|codec| Walker::new(&codec.plan, &codec.value_type, &codec.scope));
        let walker = match walker {
            Ok(walker) => walker,
            Err(why) => {
                unprinted.push(format!(
                    "whatever a lift through the text codec `{alias}` reads: {why}"
                ));
                return CodecRead {
                    known,
                    said: CodecTexts::default(),
                    unprinted,
                    read_as: Vec::new(),
                };
            }
        };
        let mut seeds = Vec::new();
        for (term, written) in named {
            match lift_text::printed_through(&walker, value, written) {
                Ok((text, shape)) => {
                    seeds.push(shape);
                    if !known.iter().any(|of| of.text == text) {
                        known.push(KnownText {
                            text,
                            reads: KnownReading::Value(term.clone()),
                        });
                    }
                }
                Err(why) => unprinted.push(format!(
                    "the value {written} through the text codec `{alias}`: {why}"
                )),
            }
        }
        let witnesses = walker.witnesses(&seeds);
        for code in Code::ALL {
            let Some(witness) = witnesses.iter().find(|of| of.refused.code == code) else {
                unprinted.push(format!(
                    "the refusal `{}` through the text codec `{alias}`: {}",
                    code.name(),
                    lift_text::unwitnessed(code)
                ));
                continue;
            };
            if known.iter().any(|of| of.text == witness.text) {
                continue;
            }
            let term = lift_text::refusal_saved(refused, &witness.refused)
                .and_then(|record| self.explored_term(refused, &record));
            match term {
                Ok(term) => known.push(KnownText {
                    text: witness.text.clone(),
                    reads: KnownReading::Refusal(term),
                }),
                Err(why) => unprinted.push(format!(
                    "the refusal `{}` through the text codec `{alias}`: {why}",
                    code.name()
                )),
            }
        }
        let written: Vec<String> = known.iter().map(|of| of.text.clone()).collect();
        let mut read_as_named = 0;
        let mut read_as = Vec::new();
        for text in explored {
            if known.iter().any(|of| &of.text == text) {
                continue;
            }
            let reads = match walker.read(text) {
                Ok(shape) => lift_text::saved(value, &shape).and_then(|saved| {
                    let term = self.explored_term(value, &saved)?;
                    read_as.push(saved);
                    Ok(KnownReading::Value(term))
                }),
                Err(Unread::Refused(refusal)) => lift_text::refusal_saved(refused, &refusal)
                    .and_then(|record| self.explored_term(refused, &record))
                    .map(KnownReading::Refusal),
                Err(Unread::Disagrees(why)) => Err(why),
            };
            match reads {
                Ok(reads) => {
                    read_as_named += 1;
                    known.push(KnownText {
                        text: text.clone(),
                        reads,
                    });
                }
                Err(why) => unprinted.push(format!(
                    "the text {} through the text codec `{alias}`: {why}",
                    serde_json::Value::String(text.clone())
                )),
            }
        }
        CodecRead {
            known,
            said: CodecTexts {
                written,
                named: read_as_named,
            },
            unprinted,
            read_as,
        }
    }

    /// Each text the exploration names that a document may hand a lift
    /// (docs/adr/0163, D15, "A violation through a lift"): the texts the
    /// data of each event from outside holds, and those a value the
    /// deployment supplies holds, at any depth of each, in the order named,
    /// each once. An input of the host's holds no text (docs/adr/0172, D1),
    /// and the values named for a variable a lift writes are what a text
    /// reads as. `held_data` is each `<data>` the model holds with its kind.
    fn explored_texts(&self, held_data: &[(&Variable, Held)]) -> Vec<String> {
        let mut texts = Vec::new();
        let read = |written: &String| serde_json::from_str::<serde_json::Value>(written).ok();
        for given in self.given.payloads {
            let fields = self
                .statics
                .as_ref()
                .and_then(|statics| statics.payloads.get(&given.name));
            let Some(Ok(fields)) = fields else {
                continue;
            };
            for data in given.values.iter().filter_map(read) {
                for (field, held) in fields {
                    if let Some(member) = data.get(field) {
                        lift_text::texts_named(held, member, &mut texts);
                    }
                }
            }
        }
        for given in self.given.deployed {
            let Some((_, held)) = held_data
                .iter()
                .find(|(variable, _)| variable.id == given.name)
            else {
                continue;
            };
            for data in given.values.iter().filter_map(read) {
                lift_text::texts_named(held, &data, &mut texts);
            }
        }
        texts
    }

    /// The values `given` names, each as the TLA+ value of the kind `held`
    /// ([`Self::explored_value`]), sorted, each once. One that is no value of
    /// the kind is a problem of the exploration, which names it as `what`.
    fn explored_terms(&mut self, held: &Held, given: &ExploredValues, what: &str) -> Vec<String> {
        let mut terms: Vec<String> = self
            .explored_pairs(held, given, what)
            .into_iter()
            .map(|(term, _)| term)
            .collect();
        terms.sort();
        terms.dedup();
        terms
    }

    /// The values `given` names, in the order it names them, each as the
    /// TLA+ value of the kind `held` with the JSON it is written as. One
    /// that is no value of the kind is a problem of the exploration, which
    /// names it as `what`, and is left out.
    fn explored_pairs(
        &mut self,
        held: &Held,
        given: &ExploredValues,
        what: &str,
    ) -> Vec<(String, serde_json::Value)> {
        let mut pairs = Vec::with_capacity(given.values.len());
        for written in &given.values {
            match self.named_value(held, written, Some(Place::variable(&given.name))) {
                Ok(pair) => pairs.push(pair),
                Err(why) => self
                    .problems
                    .push(format!("{what}{}: {why}", given_at(given))),
            }
        }
        pairs
    }

    /// A value the exploration names, `written` as JSON in the saved form,
    /// as the TLA+ value of the kind `held`, or why it is no value of the
    /// kind. A byte string is written `{"hex": "..."}`, two hexadecimal
    /// digits a byte. An integer TLC cannot hold is recorded as one the
    /// module writes ([`ModelTables::past_tlc`]), and a text as one the
    /// document writes, which no id the machine generates begins as.
    fn explored_value(&mut self, held: &Held, written: &str) -> Result<String, String> {
        self.named_value(held, written, None).map(|(term, _)| term)
    }

    /// [`Self::explored_value`] of a value named for `at`, with the JSON it is
    /// written as. Each JSON object of no schema it holds is one the
    /// exploration gives the machine ([`ModelTables::json_objects`]), and one
    /// the reader of this text would change is refused
    /// ([`super::json_object::kept`]).
    fn named_value(
        &mut self,
        held: &Held,
        written: &str,
        at: Option<Place>,
    ) -> Result<(String, serde_json::Value), String> {
        let value: serde_json::Value = serde_json::from_str(written)
            .map_err(|error| format!("`{written}` is no JSON value: {error}"))?;
        super::json_object::kept(held, written, &value)?;
        let term = self.explored_term(held, &value)?;
        super::json_object::gather(held, &value, at, &mut self.values.json_objects);
        Ok((term, value))
    }

    /// `value` as the TLA+ value of the kind `held` ([`Self::explored_value`]).
    fn explored_term(&mut self, held: &Held, value: &serde_json::Value) -> Result<String, String> {
        use serde_json::Value as Json;
        match held {
            Held::Integer(width) => {
                let number = explored_integer_value(value)
                    .ok_or_else(|| format!("{value} is no integer"))?;
                let (least, most) = width.range();
                if number < least || number > most {
                    return Err(format!("{number} is no {}", width.name()));
                }
                if i32::try_from(number).is_err() {
                    self.values.past_tlc.push(number);
                }
                if number < 0 {
                    self.integers = true;
                    Ok(format!("({number})"))
                } else {
                    Ok(number.to_string())
                }
            }
            Held::Boolean => match value {
                Json::Bool(true) => Ok("TRUE".to_string()),
                Json::Bool(false) => Ok("FALSE".to_string()),
                _ => Err(format!("{value} is no bool")),
            },
            Held::Enum {
                alias, variants, ..
            } => match value {
                Json::String(name) if variants.iter().any(|(variant, _)| variant == name) => {
                    Ok(tla_string(name))
                }
                _ => Err(format!("{value} names no variant of the enum `{alias}`")),
            },
            Held::Record { alias, fields, .. } => {
                let object = value
                    .as_object()
                    .ok_or_else(|| format!("{value} is no record `{alias}`"))?;
                self.explored_fields(alias, fields, object)
            }
            Held::Union {
                alias, tag, cases, ..
            } => {
                let object = value
                    .as_object()
                    .ok_or_else(|| format!("{value} is no value of the union `{alias}`"))?;
                let variant = object.get(tag).and_then(Json::as_str).ok_or_else(|| {
                    format!("{value} names no case of the union `{alias}` by its `{tag}`")
                })?;
                let case = cases
                    .iter()
                    .find(|case| case.variant == variant)
                    .ok_or_else(|| format!("`{variant}` is no case of the union `{alias}`"))?;
                let mut rest = object.clone();
                rest.remove(tag);
                let carried = match &case.fields {
                    Some(fields) => self.explored_fields(alias, fields, &rest)?,
                    None if rest.is_empty() => "UNIT".to_string(),
                    None => {
                        return Err(format!(
                            "the case `{variant}` of the union `{alias}` holds no field"
                        ))
                    }
                };
                Ok(format!(
                    "Variant({}, {carried})",
                    tla_string(&case_tag(variant))
                ))
            }
            Held::Optional(inner) => match value {
                Json::Null => Ok("Absent".to_string()),
                _ => Ok(format!("Present({})", self.explored_term(inner, value)?)),
            },
            Held::Text { bound } => {
                let Json::String(text) = value else {
                    return Err(format!("{value} is no text"));
                };
                if text.len() > usize::try_from(*bound).unwrap_or(usize::MAX) {
                    return Err(format!(
                        "{value} is {} bytes long, past the {bound} of string[{bound}]",
                        text.len()
                    ));
                }
                self.texts.insert(text.clone());
                Ok(static_terms::code_points(text))
            }
            Held::Bytes { bound } => {
                let bytes = value
                    .as_object()
                    .filter(|object| object.len() == 1)
                    .and_then(|object| object.get("hex"))
                    .and_then(Json::as_str)
                    .ok_or_else(|| {
                        format!("{value} is no byte string, written {{\"hex\": \"...\"}}")
                    })
                    .and_then(|hex| {
                        hex_bytes(hex).ok_or_else(|| {
                            format!("`{hex}` is no byte string: two hexadecimal digits a byte")
                        })
                    })?;
                if bytes.len() > usize::try_from(*bound).unwrap_or(usize::MAX) {
                    return Err(format!(
                        "{value} is {} bytes long, past the {bound} of bytes[{bound}]",
                        bytes.len()
                    ));
                }
                Ok(static_terms::byte_sequence(&bytes))
            }
            // The object itself (docs/adr/0163, "Amendment (2026-12-25)", A6),
            // each member's text one a run may join and store as any other.
            Held::JsonObject {
                bytes,
                depth,
                members,
            } => {
                let object = super::json_object::canonical(value, *bytes, *depth, *members)?;
                for (_, text) in sce_json_text::object::members(&object) {
                    self.texts.insert(text.to_string());
                }
                Ok(super::json_object::term(&object))
            }
            // The saved form (docs/adr/0108, D8): a list the array of its
            // elements, a set the array of its keys and a map the array of
            // its entries, each a key and its value, in the order held.
            Held::List { elem, bound } => {
                let items = explored_items(held, value, *bound)?;
                let terms = items
                    .iter()
                    .map(|item| self.explored_term(elem, item))
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(format!("<<{}>>", terms.join(", ")))
            }
            Held::Set { key, bound } => {
                let items = explored_items(held, value, *bound)?;
                let terms = items
                    .iter()
                    .map(|item| self.explored_term(key, item))
                    .collect::<Result<Vec<_>, _>>()?;
                distinct_keys(held, value, &terms)?;
                Ok(format!("<<{}>>", terms.join(", ")))
            }
            Held::Map {
                key,
                value: of,
                bound,
            } => {
                let items = explored_items(held, value, *bound)?;
                let mut keys = Vec::with_capacity(items.len());
                let mut entries = Vec::with_capacity(items.len());
                for item in items {
                    let Some([k, v]) = item.as_array().map(Vec::as_slice) else {
                        return Err(format!(
                            "{item} is no entry of a {}, written [key, value]",
                            held.word()
                        ));
                    };
                    let k = self.explored_term(key, k)?;
                    let v = self.explored_term(of, v)?;
                    entries.push(format!("<<{k}, {v}>>"));
                    keys.push(k);
                }
                distinct_keys(held, value, &keys)?;
                Ok(format!("<<{}>>", entries.join(", ")))
            }
        }
    }

    /// The object `object` as the TLA+ record of `fields`, the fields of the
    /// record or the case `alias` names, each a value of its kind; or why it
    /// is not exactly such a record.
    fn explored_fields(
        &mut self,
        alias: &str,
        fields: &[(String, Held)],
        object: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<String, String> {
        if let Some(extra) = object
            .keys()
            .find(|key| !fields.iter().any(|(field, _)| field == *key))
        {
            return Err(format!("`{alias}` declares no field `{extra}`"));
        }
        let mut written = Vec::with_capacity(fields.len());
        for (field, held) in fields {
            let value = object
                .get(field)
                .ok_or_else(|| format!("the field `{field}` of `{alias}` is given no value"))?;
            let term = self
                .explored_term(held, value)
                .map_err(|why| format!("the field `{field}` of `{alias}`: {why}"))?;
            written.push(format!("{field} |-> {term}"));
        }
        Ok(format!("[{}]", written.join(", ")))
    }

    /// `DocSample(start, d)`'s value (AppendixD.tla's `Sample`): `d` with
    /// each `<data>` the environment gives chosen from its set
    /// ([`Self::choices`]), a value the deployment supplies only where
    /// `start` holds and kept otherwise; `{d}` where the document reads
    /// none.
    fn sample(&mut self) -> String {
        if self.choices.is_empty() {
            return "{d}".to_string();
        }
        let choices = self.choices.clone();
        let mut excepts = Vec::with_capacity(choices.len());
        let mut binds = Vec::with_capacity(choices.len());
        for (id, when, values) in &choices {
            let name = self.fresh_name("Sampled");
            excepts.push(format!("!.{id} = {name}"));
            let set = match when {
                Chosen::Deployed | Chosen::Session => {
                    format!("(IF start THEN {values} ELSE {{d.{id}}})")
                }
                Chosen::Sampled | Chosen::Lifted => values.clone(),
                // docs/adr/0172, D6: never below the moment of the last turn,
                // the start's being 0, below every moment.
                Chosen::Instant => {
                    let moment = self.fresh_name("Moment");
                    format!("{{{moment} \\in {values} : {moment} >= d.{id}}}")
                }
            };
            binds.push(format!("{name} \\in {set}"));
        }
        format!(
            "\n    {{[d EXCEPT {}] :\n        {}}}",
            excepts.join(", "),
            binds.join(",\n        ")
        )
    }

    /// The states that take each entry of a journal a state of the document
    /// takes (`sce:takes`, docs/adr/0243, D5), by the entry's event, each an
    /// event of the module's table of names: AppendixD.tla's `Takers`. What
    /// events are entries of a journal the deployment that places the machine
    /// says ([`SCXMLModel::followed_journals`]). Refused for a journal of a
    /// machine read with no deployment ([`Construct::TakenUnplaced`]), for one
    /// the machine does not follow ([`Construct::TakenUnfollowed`]), and for
    /// an event that is an entry of it and of another journal the machine
    /// follows ([`Construct::TakenShared`]).
    fn takers(&mut self) -> BTreeMap<String, BTreeSet<String>> {
        const PLACE: &str = "the journals the states take";
        let model = self.model;
        let mut states: Vec<&crate::model::State> = model.states.values().collect();
        states.sort_by_key(|state| state.document_order);
        let mut taken: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for state in states {
            for journal in &state.takes {
                taken
                    .entry(journal.as_str())
                    .or_default()
                    .push(state.id.clone());
            }
        }
        let mut takers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (journal, states) in taken {
            let Some(followed) = &model.followed_journals else {
                self.refuse(
                    PLACE,
                    Construct::TakenUnplaced {
                        journal: journal.to_string(),
                        states,
                    },
                );
                continue;
            };
            let Some(entries) = followed.get(journal) else {
                self.refuse(
                    PLACE,
                    Construct::TakenUnfollowed {
                        journal: journal.to_string(),
                        states,
                    },
                );
                continue;
            };
            let named: Vec<&String> = entries
                .iter()
                .filter(|event| self.events.contains(*event))
                .collect();
            for event in named {
                let journals: Vec<String> = followed
                    .iter()
                    .filter(|(_, entries)| entries.contains(event))
                    .map(|(name, _)| name.clone())
                    .collect();
                if journals.len() > 1 {
                    self.refuse(
                        PLACE,
                        Construct::TakenShared {
                            event: event.clone(),
                            journals,
                        },
                    );
                    continue;
                }
                takers
                    .entry(event.clone())
                    .or_default()
                    .extend(states.iter().cloned());
            }
        }
        takers
    }

    /// The values of the event `name` from outside where it carries the data
    /// its schema declares (docs/adr/0115, D15): each record of its fields
    /// the exploration names, as a value of the module's events, its set a
    /// bound every run chooses from. Refused where the exploration names
    /// none, or a field is of a kind the model holds no value of. Where the
    /// events carry their origin (docs/adr/0214, the amendment of 2026-12-09,
    /// S14), every event from outside has its values here, each of its data
    /// with each origin it may come with ([`Self::outside_origins`]).
    fn outside_data(&mut self, name: &str) {
        const PLACE: &str = "the events the environment gives";
        let payloads = self.given.payloads;
        let given = payloads.iter().find(|given| given.name == name);
        let fields = self
            .statics
            .as_ref()
            .and_then(|statics| statics.payloads.get(name).cloned());
        let data: Vec<String> = match fields {
            None => {
                if let Some(given) = given {
                    self.problems.push(format!(
                        "values are named for the data of the event `{name}`{}, which carries \
                         none",
                        given_at(given)
                    ));
                    return;
                }
                if self.carriage == Carriage::Bare {
                    return;
                }
                vec!["UNIT".to_string()]
            }
            Some(Err(_)) => {
                self.refuse(PLACE, Construct::OutsideUnheld(name.to_string()));
                return;
            }
            Some(Ok(fields)) => {
                let Some(given) = given else {
                    self.refuse(PLACE, Construct::OutsideData(name.to_string()));
                    return;
                };
                let identity = self.statics.as_ref().map_or_else(
                    || name.to_string(),
                    |statics| payload_identity(&statics.scope, name),
                );
                let record = Held::Record {
                    alias: name.to_string(),
                    identity,
                    fields,
                };
                let mut terms = Vec::with_capacity(given.values.len());
                for written in &given.values {
                    match self.explored_value(&record, written) {
                        Ok(term) => terms.push(term),
                        Err(why) => self.problems.push(format!(
                            "the data of the event `{name}`{}: {why}",
                            given_at(given)
                        )),
                    }
                }
                terms.sort();
                terms.dedup();
                self.values.bounds.push(format!(
                    "the data of the event `{name}` the exploration names ({})",
                    terms.len()
                ));
                terms
            }
        };
        let origins = match self.carriage {
            Carriage::Bare => vec![NO_ORIGIN.to_string()],
            Carriage::Originated => match self.outside_origins(PLACE, name) {
                Some(origins) => origins,
                None => return,
            },
        };
        let tag_text = tla_string(&event_tag(name));
        let tag = tag_text.as_str();
        let carriage = self.carriage;
        let mut values: Vec<String> = data
            .iter()
            .flat_map(|term| {
                origins
                    .iter()
                    .map(move |origin| format!("Variant({tag}, {})", carriage.value(term, origin)))
            })
            .collect();
        values.sort();
        values.dedup();
        self.values.outside.insert(name.to_string(), values);
    }

    /// The origins the event `name` from outside may come with
    /// (docs/adr/0214, the amendment of 2026-12-09, S14), each as its code
    /// points: each the exploration names, their set a bound every run
    /// chooses from, and none but the empty one where it names none and the
    /// document reads no origin. Refused where the document reads one and the
    /// exploration names none ([`Construct::OutsideOrigin`]).
    fn outside_origins(&mut self, place: &str, name: &str) -> Option<Vec<String>> {
        let given = self.given.origins;
        let named = given.iter().find(|named| named.name == name);
        match named {
            Some(named) => {
                let mut origins: Vec<String> = named
                    .origins
                    .iter()
                    .map(|origin| static_terms::code_points(origin))
                    .collect();
                origins.sort();
                origins.dedup();
                self.values.bounds.push(format!(
                    "the origins of the event `{name}` the exploration names ({})",
                    origins.len()
                ));
                Some(origins)
            }
            None if self.reads_origin => {
                self.refuse(place, Construct::OutsideOrigin(name.to_string()));
                None
            }
            None => Some(vec![NO_ORIGIN.to_string()]),
        }
    }

    /// A problem for each set of values the exploration names for a value
    /// the deployment supplies that the document does not declare so, for
    /// each it names as chosen when a turn opens that is neither an input of
    /// the document nor a variable a lift of it writes, for moments of the
    /// turn's instant it names for a document that reads none, and for
    /// records it names for a schema no host-run invocation of the document
    /// reads a payload as.
    fn unclaimed(&mut self) {
        let declared = |chosen: Chosen| -> BTreeSet<String> {
            self.declared()
                .into_iter()
                .filter(|variable| match chosen {
                    Chosen::Deployed => variable.from_deployment,
                    Chosen::Sampled => variable.is_input(),
                    Chosen::Instant | Chosen::Lifted | Chosen::Session => false,
                })
                .map(|variable| variable.id.clone())
                .collect()
        };
        let (deployed, inputs) = (declared(Chosen::Deployed), declared(Chosen::Sampled));
        for given in self.given.deployed {
            if !deployed.contains(&given.name) {
                self.problems.push(format!(
                    "values are named for `{}`{}, which is no <data> the deployment supplies \
                     (sce:from=\"deployment\")",
                    given.name,
                    given_at(given)
                ));
            }
        }
        let reads_instant = crate::forge::turn_sample::reads_instant(self.model);
        for given in self.given.sampled {
            if given.name == crate::forge::expr::TURN_INSTANT {
                if !reads_instant {
                    self.problems.push(format!(
                        "moments are named for `{}`{}, which the document does not read",
                        given.name,
                        given_at(given)
                    ));
                }
                continue;
            }
            // docs/adr/0163, D15: the values a text may read as and the
            // refusals of one are named for the variable a lift writes.
            if !inputs.contains(&given.name) && !self.lift_places.contains(&given.name) {
                self.problems.push(format!(
                    "values are named for `{}`{}, which is no input of the document \
                     (sce:direction=\"in\") and no variable a <sce:lift> writes",
                    given.name,
                    given_at(given)
                ));
            }
        }
        // docs/adr/0170, the amendment of 2026-12-09, item 9: the records a
        // payload reads as are named for the schema an invocation reads it as.
        let read: BTreeSet<String> = self
            .model
            .states
            .values()
            .flat_map(|state| state.invokes.iter())
            .filter_map(|invoke| match invoke {
                Invoke::Unsupported(info) => seam_calls::payload_read(info),
                _ => None,
            })
            .map(|decode| decode.schema)
            .collect();
        for given in self.given.decoded {
            if !read.contains(&given.name) {
                self.problems.push(format!(
                    "records are named for `{}`{}, which no host-run <invoke> of the document \
                     reads a payload as (sce:payload)",
                    given.name,
                    given_at(given)
                ));
            }
        }
    }

    /// The effect of binding the `<data>` `variable`, of kind `held`, over the
    /// datamodel `d`: the value its `expr` computes, or the record or the union
    /// its `<sce:set>` children build ([`Self::built`]). A record no `expr`
    /// names is built from its `<sce:set>` children however many there are,
    /// none where each of its fields starts without one (docs/adr/0087,
    /// "Decided while landing item 8", decision 10): the record every lane's
    /// machine starts it at, each field as its schema's start
    /// ([`crate::forge::model::SchemaField::start`]) says, absent or empty.
    fn bind(&mut self, variable: &Variable, held: &Held, d: &str) -> Option<String> {
        let place = format!("the <data> `{}`", variable.id);
        // A record's or a union's `<sce:set>` children are its content as
        // the document holds it, and are read as the value they build.
        if !variable.src.is_empty()
            || (variable.record_fields.is_empty() && !variable.content.trim().is_empty())
        {
            self.refuse(
                place,
                Construct::Data("a value read from src or written as content"),
            );
            return None;
        }
        let built_whole = matches!(held, Held::Record { .. }) && variable.expr.trim().is_empty();
        let value = if !variable.record_fields.is_empty() || built_whole {
            self.built(&place, variable, held)?
        } else if variable.expr.trim().is_empty() {
            self.refuse(
                place,
                Construct::Data("no value, which the model's data do not hold"),
            );
            return None;
        } else {
            let got = self.computed(&place, &variable.expr, None, held.inferred())?;
            let Some(value) = fitted(held, &got) else {
                self.refuse(
                    place,
                    expression_refusal(
                        &variable.expr,
                        format!(
                            "binds a value that is no {} to `{}`",
                            held.word(),
                            variable.id
                        ),
                    ),
                );
                return None;
            };
            value
        };
        Some(self.stored(&variable.id, &[], held, &value, None, d))
    }

    /// The record or the union the `<sce:set>` children of `variable`, of kind
    /// `held`, build where it is declared (docs/adr/0092, section 6.1 item 5):
    /// a record of each field's value ([`Self::built_fields`]), and a union at
    /// the case of the variant the `<sce:set>` of its tag names as a literal,
    /// of the fields of that case's record so. None, its refusal recorded,
    /// where one is not built.
    fn built(&mut self, place: &str, variable: &Variable, held: &Held) -> Option<Computation> {
        let sets: Vec<&RecordFieldInit> = variable.record_fields.iter().collect();
        match held {
            Held::Record { alias, fields, .. } => {
                let types = self.field_types(alias, None);
                self.built_fields(place, &sets, fields, &types)
                    .map(Computation::Record)
            }
            Held::Union {
                alias, tag, cases, ..
            } => {
                let unnamed = Construct::Data(
                    "a union whose <sce:set> of its tag names no variant of its cases as a literal",
                );
                let Some(set) = sets.iter().find(|set| set.name == *tag) else {
                    self.refuse(place, unnamed);
                    return None;
                };
                let got = self.computed(place, &set.expr, None, None)?;
                let case = match &got.value {
                    Computation::Variant { name, .. } => {
                        cases.iter().find(|case| case.variant == *name)
                    }
                    _ => None,
                };
                let Some(case) = case else {
                    self.refuse(place, unnamed);
                    return None;
                };
                let rest: Vec<&RecordFieldInit> = sets
                    .iter()
                    .copied()
                    .filter(|set| set.name != *tag)
                    .collect();
                let types = self.field_types(alias, Some(case.variant.as_str()));
                let fields = match &case.fields {
                    Some(fields) => Some(self.built_fields(place, &rest, fields, &types)?),
                    None => None,
                };
                Some(Computation::Case {
                    variant: case.variant.clone(),
                    fields,
                })
            }
            _ => {
                self.refuse(
                    place,
                    Construct::Data("<sce:set> children, which build a record or a union alone"),
                );
                None
            }
        }
    }

    /// The type of each field, in the schema's order, of the record the import
    /// `alias` names, or, given a `variant`, of the record of that case of the
    /// union `alias` names, read in the union's own scope: as the statechart's
    /// scope reads them, the one every `<data>`'s kind is read in. None where
    /// the scope reads no such record.
    fn field_types(
        &self,
        alias: &str,
        variant: Option<&str>,
    ) -> Vec<(String, crate::forge::value_type::ValueType)> {
        let Some(scope) = self
            .statics
            .as_ref()
            .map(|statics| &statics.scope.type_scope)
        else {
            return Vec::new();
        };
        let record = match variant {
            None => scope.records.get(alias),
            Some(variant) => scope.unions.get(alias).and_then(|union| {
                let case = union
                    .cases
                    .iter()
                    .find(|case| case.variant.name == variant)?;
                union.scope.records.get(case.record.as_deref()?)
            }),
        };
        record
            .map(|record| record.fields.clone())
            .unwrap_or_default()
    }

    /// Each of `fields`, in the schema's order, the value the `<sce:set>` of
    /// its name among `sets` computes, held to the field's kind. A field no
    /// `<sce:set>` names starts as its type, among `types`, says
    /// ([`FieldStart::of`], the rule the judge and every lane's lowering read):
    /// absent where it is an optional composition, empty where it is a list of
    /// no lower count, a map or a set (docs/adr/0087, "Decided while landing
    /// item 8", decision 10). None, each refusal recorded, where a field has no
    /// value.
    fn built_fields(
        &mut self,
        place: &str,
        sets: &[&RecordFieldInit],
        fields: &[(String, Held)],
        types: &[(String, crate::forge::value_type::ValueType)],
    ) -> Option<Vec<(String, Computation)>> {
        let mut built = Vec::with_capacity(fields.len());
        let mut whole = true;
        for (field, held) in fields {
            let Some(set) = sets.iter().find(|set| set.name == *field) else {
                let start = types
                    .iter()
                    .find(|(id, _)| id == field)
                    .map(|(_, ty)| FieldStart::of(ty));
                if matches!(start, Some(FieldStart::Absent)) {
                    built.push((field.clone(), Computation::Absent));
                } else if matches!(start, Some(FieldStart::Empty)) {
                    built.push((field.clone(), Computation::Empty(held.clone())));
                } else {
                    self.refuse(
                        place,
                        Construct::Data(
                            "a record built with no <sce:set> of a field its schema declares",
                        ),
                    );
                    whole = false;
                }
                continue;
            };
            let Some(got) = self.computed(place, &set.expr, None, held.inferred()) else {
                whole = false;
                continue;
            };
            match fitted(held, &got) {
                Some(value) => built.push((field.clone(), value)),
                None => {
                    self.refuse(
                        place,
                        expression_refusal(
                            &set.expr,
                            format!(
                                "builds the field `{field}` of a value that is no {}",
                                held.word()
                            ),
                        ),
                    );
                    whole = false;
                }
            }
        }
        whole.then_some(built)
    }

    /// The effects of `count` statements composed in order onto the datamodel
    /// `data` (Effects.tla's `Then`): `statement` writes the one at its
    /// index over the datamodel it is named, the one the statements before it
    /// left. A statement refused (none) is left out. None where every one is.
    /// A statement that reads the timers the ones before it set
    /// ([`Self::timers_before`]) has their effect bound to a name by a `LET`
    /// around its composition.
    fn composed(
        &mut self,
        data: &str,
        count: usize,
        composition: Composition,
        mut statement: impl FnMut(&mut Self, usize, &str) -> Option<String>,
    ) -> Option<String> {
        let mut composed: Option<String> = None;
        for at in 0..count {
            composed = match composed.take() {
                None => statement(self, at, data),
                Some(before) => {
                    let d = self.fresh_name("Then");
                    self.before.push(None);
                    let effect = statement(self, at, &d);
                    let named = self.before.pop().flatten();
                    match effect {
                        Some(effect) => {
                            let earlier = named.clone().unwrap_or_else(|| before.clone());
                            let earlier = match composition {
                                Composition::Block => earlier,
                                Composition::EachAlone => {
                                    format!("[{earlier} EXCEPT !.ended = FALSE]")
                                }
                            };
                            let then = stepped(&d, "$data", &effect, |step| {
                                format!("Then({earlier}, {step})")
                            });
                            Some(match named {
                                Some(name) => format!("(LET {name} == {before}\n IN {then})"),
                                None => then,
                            })
                        }
                        None => Some(before),
                    }
                }
            };
        }
        composed
    }

    /// The timers the statements before the one being written set, in the
    /// order set, across every block around it (Effects.tla's FreshId reads
    /// them): each block's effect before the statement bound to a name its
    /// composition writes, and the sequence of none where the statement is
    /// the first of every block around it.
    fn timers_before(&mut self) -> String {
        let missing = self.before.iter().filter(|slot| slot.is_none()).count();
        let names: Vec<String> = (0..missing).map(|_| self.fresh_name("Before")).collect();
        for (slot, name) in self
            .before
            .iter_mut()
            .filter(|slot| slot.is_none())
            .zip(names)
        {
            *slot = Some(name);
        }
        let parts: Vec<String> = self
            .before
            .iter()
            .flatten()
            .map(|name| format!("{name}.timers"))
            .collect();
        if parts.is_empty() {
            "<<>>".to_string()
        } else {
            parts.join(" \\o ")
        }
    }

    /// `read` of the scope and the context every lane's judge types an
    /// expression in where the statement being written stands: the scope of
    /// the document ([`StaticScope`]), with `_event.data` the record of the
    /// schema of the event `trigger` on a transition of that event, what the
    /// tests around the statement prove, and the variables of each loop
    /// around it, the outermost first. None for a document of another data
    /// model.
    fn typed_here<R>(
        &self,
        trigger: Option<&str>,
        read: impl FnOnce(&StaticScope, &TypeCtx<'_>) -> R,
    ) -> Option<R> {
        let statics = self.statics.as_ref()?;
        let paths = statics.scope.event_data(trigger);
        let mut ctx = statics.scope.ctx(&paths, &statics.enums);
        // What the tests around the expression prove, as every lane's judge
        // reads it there.
        ctx.proven = self.proven.clone();
        Some(within_loops(&ctx, &self.loops, |ctx| {
            read(&statics.scope, ctx)
        }))
    }

    /// `text`, written at `place`, as what it computes, with the type of its
    /// value as Snowcat writes it: typed in the scope every lane types it in
    /// ([`StaticScope`]), with `_event.data` the record of the schema of the
    /// event `trigger` where the expression stands on a transition of that
    /// event, and judged against `expected` where the place its value lands in
    /// declares a type. None, its refusal recorded, where it has no
    /// computation.
    fn computed(
        &mut self,
        place: &str,
        text: &str,
        trigger: Option<&str>,
        expected: Option<InferredType>,
    ) -> Option<Computed> {
        self.computed_by(place, text, trigger, expected, static_terms::computation)
    }

    /// [`Self::computed`], `text` read into what it computes by `read`.
    fn computed_by(
        &mut self,
        place: &str,
        text: &str,
        trigger: Option<&str>,
        expected: Option<InferredType>,
        read: static_terms::Reader,
    ) -> Option<Computed> {
        match self.computation_by(text, trigger, expected, read)? {
            Ok(computed) => Some(computed),
            Err(construct) => {
                self.refuse(place, construct);
                None
            }
        }
    }

    /// [`Self::computed`] of `text` with nothing refused: what it computes,
    /// or the construct it is refused as where it has no computation, which
    /// the caller records or answers otherwise.
    fn computation_of(
        &mut self,
        text: &str,
        trigger: Option<&str>,
        expected: Option<InferredType>,
    ) -> Option<Result<Computed, Construct>> {
        self.computation_by(text, trigger, expected, static_terms::computation)
    }

    /// [`Self::computation_of`], the typed expression read into what it
    /// computes by `read`: [`static_terms::computation`] for a value a place
    /// reads, [`static_terms::logged`] for a `<log>`'s.
    fn computation_by(
        &mut self,
        text: &str,
        trigger: Option<&str>,
        expected: Option<InferredType>,
        read: static_terms::Reader,
    ) -> Option<Result<Computed, Construct>> {
        let model = self.model;
        // A record, a list, a union or a map the document hands an algorithm
        // is named where the call is written, and no expression reads one as
        // a value. Every lane's judge types the call with each such argument
        // under a placeholder and the callee under a name that says how each
        // is held ([`StaticScope::rewrite_state_calls`]), so that expression
        // is the one typed here, and a call the document cannot make is
        // refused in the judge's words.
        let rewritten = {
            let statics = self.statics.as_ref()?;
            let paths = statics.scope.event_data(trigger);
            let context = StateContext::of(
                &statics.scope.type_scope,
                &self.loop_records,
                paths.first().map(|(_, place)| place),
            );
            statics.scope.rewrite_state_calls(text, &context)
        };
        let rewrite = match rewritten {
            Ok(rewrite) => rewrite,
            Err(refusal) => {
                return Some(Err(expression_refusal(
                    text,
                    format!("a call of `{}`: {}", refusal.callee, refusal.reason),
                )));
            }
        };
        let typed = self.typed_here(trigger, |_, ctx| match expected {
            Some(ty) => crate::forge::expr::judged(
                &rewrite.text,
                ctx,
                crate::forge::expr::Expected::Slot(ty),
            ),
            None => crate::forge::expr::resolve(&rewrite.text, ctx),
        })?;
        // docs/adr/0214, the amendment of 2026-12-09, S15: `_event.origin`
        // reads the origin of the event being processed, where the events
        // carry one.
        let origin_read = format!("{}OriginOf(event)", self.prefix);
        let origin = (self.carriage == Carriage::Originated).then_some(origin_read.as_str());
        // What the computation reads is borrowed from the document's scope
        // until the computation is made, and no longer.
        let outcome = {
            let statics = self.statics.as_ref()?;
            let event_data: Option<Result<EventData<'_>, &LeftOut>> = trigger.and_then(|event| {
                let payload = statics.payloads.get(event)?;
                Some(payload.as_ref().map(|fields| EventData {
                    fields: fields.as_slice(),
                    record: payload_record(event, fields, self.carriage),
                    schema: statics.scope.payload_schema(event).unwrap_or(event),
                    identity: payload_identity(&statics.scope, event),
                }))
            });
            typed
                .map_err(|refusal| Untranslated::Why(refusal.to_string()))
                .and_then(|tree| {
                    let reading = static_terms::Reading {
                        variables: &statics.held,
                        unheld: &statics.unheld,
                        viewed: &statics.viewed,
                        inputs: &self.inputs,
                        payload: event_data.as_ref().map(|carried| match carried {
                            Ok(data) => Carried::Held(Payload {
                                fields: data.fields,
                                record: data.record.as_str(),
                                schema: data.schema,
                                identity: data.identity.as_str(),
                            }),
                            Err(left_out) => Carried::LeftOut(left_out),
                        }),
                        origin,
                        states: &statics.states,
                        enums: &model.imported_enums,
                        types: &statics.scope.type_scope,
                        algorithms: &statics.algorithms,
                        locals: &self.locals,
                        state: static_terms::StateCalls {
                            names: statics.scope.state_calls(),
                            args: &rewrite.args,
                        },
                    };
                    read(&tree, &reading).map(|value| Computed {
                        ty: value.snowcat(&reading),
                        kind: value.held(&reading),
                        inferred: tree.ty,
                        value,
                    })
                })
        };
        Some(match outcome {
            Ok(computed) => {
                computed.value.literals_past_tlc(&mut self.values.past_tlc);
                computed.value.integer_literals(&mut self.values.literals);
                computed.value.text_literals(&mut self.texts);
                computed.value.member_reads(&mut self.values.json_reads);
                self.joins |= computed.value.joins();
                if computed.value.reaches_forms() {
                    self.forms.sites.push(Site {
                        value: computed.value.clone(),
                        trigger: trigger.map(str::to_string),
                        text: text.trim().to_string(),
                    });
                }
                Ok(computed)
            }
            Err(untranslated) => Err(match untranslated {
                Untranslated::Real => Construct::Real,
                Untranslated::Input(id) => {
                    expression_refusal(text, format!("`{id}` is an input, {INPUT}"))
                }
                Untranslated::Instant => {
                    let why = if self.role == Role::Observer {
                        OBSERVER_GIVEN
                    } else {
                        INSTANT
                    };
                    expression_refusal(
                        text,
                        format!("`{}` is {why}", crate::forge::expr::TURN_INSTANT),
                    )
                }
                Untranslated::Why(why) => expression_refusal(text, why),
            }),
        })
    }

    /// `computation` written over the datamodel `d` and the configuration
    /// `conf`, each name it defines a fresh one.
    fn print(&mut self, computation: &Computation, d: &str) -> Printed {
        Printer::new(&self.prefix, &mut self.fresh).print(
            computation,
            At {
                data: d,
                conf: "conf",
            },
        )
    }

    /// The algorithms the document imports and calls, each written as the
    /// operator its body computes ([`algorithm_terms::translate`]), their
    /// documents read from the directory of `document`, the path the
    /// document was read from, as its own imports were. A call of one whose
    /// body has no translation is refused where it is written, by why.
    fn read_algorithms(&mut self, document: &str) {
        let model = self.model;
        if model.imported_callees.is_empty() {
            return;
        }
        let Some(statics) = self.statics.as_mut() else {
            return;
        };
        let dir = Path::new(document)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let translated = algorithm_terms::translate(model, dir, &self.prefix, &mut self.fresh);
        statics.algorithms = translated.callees;
        self.algorithm_text = translated.text;
        self.values.past_tlc.extend(translated.past_tlc);
        self.texts.extend(translated.texts);
        self.joins |= translated.joins;
        self.forms.summaries = translated.summaries;
    }

    /// The table of each normal form of a text, and of each test of one, the
    /// document and the algorithms it calls apply, as the build computes it
    /// over every text the form is applied to ([`text_forms`]; docs/adr/0156,
    /// D17, amended 2026-12-09), each definition carrying its type where
    /// `typed`. A form whose texts are not known is refused by why, where it
    /// is written. Every text a table answers is a text the machine may hold,
    /// which no id it generates may begin as ([`id_prefix`]).
    fn text_forms(&mut self, typed: bool) -> String {
        // What the parties a machine is judged with read of the document is
        // gathered whether or not the document applies a form itself
        // ([`write_gathering`]).
        self.forms.untraced = self.untraced_places();
        let given = self.given;
        self.forms.take_named(given.payloads, given.deployed);
        // docs/adr/0156, D17, amended 2026-12-09: a text another party holds
        // may come to the machine, so the ids it generates stay apart from
        // each.
        if let Some(product) = self.product {
            self.texts.extend(product.parties.texts.iter().cloned());
            self.joins |= product.parties.joins;
        }
        if self.forms.sites.is_empty() {
            return String::new();
        }
        let mut refused: BTreeSet<(String, String)> = BTreeSet::new();
        let (tables, regexps) = {
            let mut reader = text_forms::Reader::new(&self.forms);
            if let Some(product) = self.product {
                reader = reader.within(product);
            }
            for site in &self.forms.sites {
                let scope = text_forms::Scope::document(site.trigger.as_deref());
                if let Err(why) = reader.applied(&site.value, &scope) {
                    refused.insert((site.text.clone(), why));
                }
            }
            let regexps = reader.regexps().clone();
            (reader.tables(), regexps)
        };
        for (text, why) in refused {
            self.refuse(TEXT_FORMS_PLACE, expression_refusal(&text, why));
        }
        let (mut written, answers) = text_forms::written(&tables, &self.prefix, typed);
        self.texts.extend(answers);
        // docs/adr/0149, D3: what `regexp` answers is a text it was applied to,
        // which the machine holds as it held the text.
        written.push_str(&text_forms::written_regexps(&regexps, &self.prefix, typed));
        written
    }

    /// Each place of the document the tables of the normal forms do not
    /// trace, by its path, with what writes it otherwise than an `<assign>`
    /// does: an input the host gives, a value the journal holds or whoever
    /// opens the machine gives, a place a `<sce:lift>` the model holds no
    /// choice for writes and the refusal a lift writes, a place any other
    /// statement writes ([`crate::forge::static_datamodel::places_written`]),
    /// and an id an `<invoke>` writes. The texts such a place holds are not
    /// all the document's to know, as [`Self::held_names`] holds.
    fn untraced_places(&self) -> BTreeMap<Vec<String>, String> {
        let model = self.model;
        let path = |place: &str| -> Vec<String> {
            let named = place.split('[').next().unwrap_or(place);
            named
                .split('.')
                .map(|step| step.trim().to_string())
                .collect()
        };
        let mut untraced: BTreeMap<Vec<String>, String> = BTreeMap::new();
        for variable in &model.variables {
            let why = if variable.is_input() {
                "an input the host gives"
            } else if variable.from_journal {
                "a value the journal holds"
            } else if variable.from_open {
                "a value whoever opens the machine gives"
            } else {
                continue;
            };
            untraced.insert(vec![variable.id.clone()], why.to_string());
        }
        for place in &self.lift_places {
            // docs/adr/0163, D15: what a lift the model holds a choice for
            // reads into its variable is a value the tables read
            // ([`text_forms::Gathered::lifted`]).
            if matches!(self.lifts.get(place.as_str()), Some(Ok(_))) {
                continue;
            }
            let refusal = self
                .lifts
                .values()
                .any(|lift| matches!(lift, Ok(lifted) if lifted.refusal == *place));
            let why = if refusal {
                "the refusal a <sce:lift> writes"
            } else {
                "a place a <sce:lift> the model holds no choice for writes"
            };
            untraced
                .entry(path(place.as_str()))
                .or_insert_with(|| why.to_string());
        }
        let mut writers: Vec<&Action> = Vec::new();
        for block in model.content_blocks() {
            for action in block.actions() {
                action.walk(&mut |nested| writers.push(nested));
            }
        }
        for action in writers {
            // An `<assign>` is traced, and a lift's places are above.
            if matches!(action.action_type.as_str(), "assign" | "sce_lift") {
                continue;
            }
            for (element, attribute, place) in
                crate::forge::static_datamodel::places_written(action)
            {
                let place = place.trim();
                if !place.is_empty() {
                    untraced.entry(path(place)).or_insert_with(|| {
                        format!("a place the `{attribute}` of a {element} writes")
                    });
                }
            }
        }
        for invoke in model.states.values().flat_map(|state| &state.invokes) {
            let place = invoke.base().idlocation.trim();
            if !place.is_empty() {
                untraced
                    .entry(path(place))
                    .or_insert_with(|| "an id an <invoke> writes".to_string());
            }
        }
        untraced
    }

    /// A name no other definition of the module takes.
    fn fresh_name(&mut self, what: &str) -> String {
        Printer::new(&self.prefix, &mut self.fresh).fresh(what)
    }

    /// What a statement that fails raises (Effects.tla's `Failed`): the
    /// event error.execution on the internal queue where the document
    /// declares it, none where it does not.
    fn errors(&mut self) -> String {
        if self.model.events.contains(ERROR_EXECUTION) {
            self.events.insert(ERROR_EXECUTION.to_string());
            format!("<<{}>>", self.carriage.event(ERROR_EXECUTION))
        } else {
            "<<>>".to_string()
        }
    }

    /// [`Self::print`] of `computation`, whose value is of the type `ty`.
    fn valued(&mut self, computation: &Computation, ty: String, d: &str) -> Valued {
        Valued {
            printed: self.print(computation, d),
            ty,
        }
    }

    /// The effect of a statement that computes `value` over the datamodel `d`
    /// and then does `then` with what it computed: `then` of the value where
    /// it cannot fail, and `Computed` of its answer where it can.
    fn with_value(&mut self, value: Valued, d: &str, then: impl FnOnce(&str) -> String) -> String {
        let name = self.bound_name(&value);
        let effect = then(&name);
        self.binding(&value, d, &name, effect)
    }

    /// The name the effect of a statement that computes `value` reads it
    /// by: a fresh name its answer is bound to where it can fail, the value
    /// itself where it cannot ([`Self::binding`]).
    fn bound_name(&mut self, value: &Valued) -> String {
        if value.printed.answer {
            self.fresh_name("Got")
        } else {
            value.printed.text.clone()
        }
    }

    /// `effect`, over the datamodel `d`, reading `value` by `name`
    /// ([`Self::bound_name`]): `Computed` of its answer where it can fail,
    /// `effect` itself where it cannot.
    fn binding(&mut self, value: &Valued, d: &str, name: &str, effect: String) -> String {
        if value.printed.answer {
            let errors = self.errors();
            stepped(name, &value.ty, &effect, |step| {
                format!("Computed({d}, {}, {step}, {errors})", value.printed.text)
            })
        } else {
            effect
        }
    }

    /// The effect of storing `value` over the datamodel `d` at the place
    /// `steps` reach below the `<data>` `id` ([`rebuilt`]): the `<data>`
    /// itself where they are none. The write is one the tables of the normal
    /// forms read, on the event `trigger` where it stands on a transition of
    /// one ([`Self::text_forms`]).
    fn stored(
        &mut self,
        id: &str,
        steps: &[Step],
        held: &Held,
        value: &Computation,
        trigger: Option<&str>,
        d: &str,
    ) -> String {
        let mut path = vec![id.to_string()];
        path.extend(steps.iter().filter_map(|step| match step {
            Step::Field(field) | Step::Case(_, field) => Some(field.clone()),
            Step::Present => None,
        }));
        self.forms.writes.push(Written {
            path,
            value: value.clone(),
            trigger: trigger.map(str::to_string),
        });
        let value = self.valued(value, held.snowcat(), d);
        self.with_value(value, d, |v| {
            format!(
                "Unchanged([{d} EXCEPT !.{id} = {}])",
                rebuilt(&format!("{d}.{id}"), steps, v)
            )
        })
    }

    /// The place `location` names below the `<data>` `root`, of kind `held`:
    /// the steps that reach it and the kind it holds (docs/adr/0133, D1). A
    /// field of a record at any depth; a field of a union's case, in each case
    /// that declares it the tests that hold here leave the union in; and a
    /// field of the present value of an optional record. The data model's
    /// judge has refused, as the document was read, a write of a union's tag,
    /// of a case's field where no test proves the case, and of an optional
    /// value's `.value` but for a field of a record proven present
    /// (docs/adr/0092, section 6.1 item 6; docs/adr/0055, step 9). Why not,
    /// for a place the model holds no form of.
    fn place_below(
        &self,
        root: &str,
        held: &Held,
        location: &str,
    ) -> Result<(Vec<Step>, Held), String> {
        let mut steps = Vec::new();
        let mut held = held.clone();
        let mut path = root.to_string();
        let mut segments = location.split('.');
        let index = || {
            "writes an element of a list or the value at a key of a map, whose forms \
             (docs/adr/0156, D17) no translation writes yet"
                .to_string()
        };
        if segments.next() != Some(root) {
            return Err(index());
        }
        for segment in segments {
            if segment.contains('[') {
                return Err(index());
            }
            let (step, next) = match &held {
                Held::Record { alias, fields, .. } => {
                    let Some((_, field)) = fields.iter().find(|(name, _)| name == segment) else {
                        return Err(format!("`{segment}` is no field of the record `{alias}`"));
                    };
                    (Step::Field(segment.to_string()), field.clone())
                }
                Held::Union {
                    alias, tag, cases, ..
                } => {
                    let declaring: Vec<(&HeldCase, &Held)> = cases
                        .iter()
                        .filter_map(|case| case.field(segment).map(|field| (case, field)))
                        .collect();
                    let Some(&(_, field)) = declaring.first() else {
                        return Err(format!(
                            "`{segment}` is no field of a case of the union `{alias}`"
                        ));
                    };
                    if declaring
                        .iter()
                        .any(|(_, other)| other.snowcat() != field.snowcat())
                    {
                        return Err(format!(
                            "`{segment}` is a field the cases of the union `{alias}` declare \
                             of two kinds"
                        ));
                    }
                    // The cases the tests that hold here leave the union in:
                    // the value keeps its case, whichever of them it is.
                    let fact = self.proven.cases_of(&format!("{path}.{tag}"));
                    let admitted = |case: &HeldCase| {
                        fact.is_none_or(|fact| {
                            fact.within.as_ref().is_none_or(|within| {
                                within.iter().any(|variant| variant.name == case.variant)
                            }) && !fact.not.iter().any(|variant| variant.name == case.variant)
                        })
                    };
                    let proven: Vec<String> = declaring
                        .iter()
                        .filter(|(case, _)| admitted(case))
                        .map(|(case, _)| case.variant.clone())
                        .collect();
                    let variants = if proven.is_empty() {
                        declaring
                            .iter()
                            .map(|(case, _)| case.variant.clone())
                            .collect()
                    } else {
                        proven
                    };
                    (Step::Case(variants, segment.to_string()), field.clone())
                }
                Held::Optional(inner) if segment == crate::forge::expr::OPTIONAL_VALUE => {
                    (Step::Present, (**inner).clone())
                }
                other => {
                    return Err(format!("`{segment}` is no field of a {}", other.word()));
                }
            };
            steps.push(step);
            held = next;
            path = format!("{path}.{segment}");
        }
        Ok((steps, held))
    }

    /// The key of the condition `cond` in `DocGuard` under `sce-static`, its
    /// translation recorded once: the condition as written, its whitespace
    /// normalized, and, where it reads the event's data, the event whose
    /// schema that data is a record of, since one text on two events reads
    /// two records. A condition that cannot fail `Holds`; one that can is
    /// `Tested`: false where it fails, raising as a statement does.
    fn static_condition(
        &mut self,
        place: &str,
        cond: &str,
        trigger: Option<&str>,
    ) -> Option<String> {
        let written = cond.split_whitespace().collect::<Vec<_>>().join(" ");
        if written.is_empty() {
            return None;
        }
        let computed = self.computed(place, cond, trigger, Some(InferredType::Bool));
        let key = match (&computed, trigger) {
            (Some(computed), Some(event)) if computed.value.reads_payload() => {
                spelled_key(&format!("{written} on {event}"))
            }
            _ => spelled_key(&written),
        };
        if self.guards.iter().any(|(known, _)| *known == key) {
            return Some(key);
        }
        if let Some(computed) = computed {
            let printed = self.print(&computed.value, "data");
            let arm = if printed.answer {
                let errors = self.errors();
                format!("Tested({}, {errors})", printed.text)
            } else {
                format!("Holds({})", printed.text)
            };
            self.guards.push((key.clone(), arm));
        }
        Some(key)
    }

    /// The effect of `actions` over the datamodel `data` under `sce-static`,
    /// each statement composed onto the ones before it; `Unchanged` where none
    /// translates.
    fn static_block(
        &mut self,
        place: &str,
        actions: &[&Action],
        trigger: Option<&str>,
        data: &str,
    ) -> String {
        // Each statement is read under what the tests that hold where the
        // block starts prove, less what the statements before it may write
        // (docs/adr/0055, section 3).
        let entry = self.proven.clone();
        let mut facts = entry.clone();
        let effect = self
            .composed(data, actions.len(), Composition::Block, |writer, at, d| {
                writer.proven = facts.clone();
                let effect = writer.static_statement(place, actions[at], trigger, d);
                facts = facts.after(&Writes::of(actions[at]));
                effect
            })
            .unwrap_or_else(|| format!("Unchanged({data})"));
        self.proven = entry;
        effect
    }

    /// One statement of a `sce-static` block as its effect over the
    /// datamodel `d`, or none, its refusal recorded.
    fn static_statement(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        match action.action_type.as_str() {
            "assign" => self.static_assign(place, action, trigger, d),
            "raise" => self.static_raise(place, action, d),
            "send" if self.role == Role::Observer => {
                self.refuse(place, Construct::ObserverSend);
                None
            }
            "send" => self.static_send(place, action, trigger, d),
            "cancel" => self.static_cancel(place, action, trigger, d),
            "log" => self.static_log(place, action, trigger, d),
            "if" => {
                // The branches as the model defines what lies inside an
                // action (`Action::nested_blocks`), in document order: the
                // `<if>`'s own condition guards its then-block. Each
                // condition and each block is read under what the tests
                // before it prove, as the data model's judge reads it.
                let mut branches: Vec<Branch<'_>> = Vec::new();
                let mut otherwise = Branch {
                    cond: "",
                    cond_facts: narrowing::Facts::none(),
                    facts: self.proven.clone(),
                    actions: Vec::new(),
                };
                for (block, cond_facts, facts) in
                    crate::forge::static_datamodel::nested_blocks_proving(&self.proven, action)
                {
                    let cond = match block.role {
                        BlockRole::Then => action.cond.as_str(),
                        BlockRole::ElseIf => block.cond.unwrap_or_default(),
                        BlockRole::Else | BlockRole::Body => "",
                    };
                    let branch = Branch {
                        cond,
                        cond_facts,
                        facts,
                        actions: block.actions.iter().collect(),
                    };
                    match block.role {
                        BlockRole::Then | BlockRole::ElseIf => branches.push(branch),
                        BlockRole::Else => otherwise = branch,
                        BlockRole::Body => {}
                    }
                }
                self.branched(place, &branches, &otherwise, trigger, d)
            }
            "native_action" if self.role == Role::Observer => {
                self.refuse(place, Construct::ObserverCall);
                None
            }
            "native_action" if !self.model.imported_seams.is_empty() => {
                self.refuse(place, Construct::SeamAction);
                None
            }
            "native_action" if !action.native_action_name.is_empty() => {
                self.static_call(place, action, trigger, d)
            }
            // docs/adr/0185, D9: a print is refused as the text codec it is.
            "sce_print" => {
                self.refuse(place, Construct::TextCodec);
                None
            }
            "sce_lift" => self.static_lift(place, action, trigger, d),
            "sce_append" => self.static_append(place, action, trigger, d),
            "sce_clear" => self.static_clear(place, action, d),
            "sce_put" => self.static_put(place, action, trigger, d),
            "sce_remove" => self.static_remove(place, action, trigger, d),
            "foreach" => self.static_foreach(place, action, trigger, d),
            other => {
                self.refuse(place, Construct::Action(other.to_string()));
                None
            }
        }
    }

    /// A `<sce:lift>` (docs/adr/0087, section 2.1; docs/adr/0163, D15) as
    /// its effect over the datamodel `d`. A lift by schema whose text is
    /// one the build knows the reading of ([`Lifted::known`]) writes that
    /// reading and takes no choice; any other lift writes what the choice of
    /// the turn held for the variable says ([`Self::lifted`]) and marks the
    /// choice taken. A text that is read writes the value it reads as to the
    /// variable, present where the variable is optional, and leaves the
    /// refusal absent; a text that is refused writes the refusal present and
    /// leaves the variable as it was. Nothing is raised either way: the
    /// statement fails in no way a document's error.execution answers.
    /// Refused by the name of its variable where the model holds no choice
    /// for it, and where its variable or its refusal's is refused as
    /// declared, there alone.
    fn static_lift(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let location = action.location.trim();
        let refused_where_declared = self.statics.as_ref().is_some_and(|statics| {
            statics.unheld.contains(location) || statics.unheld.contains(action.lift_refusal.trim())
        });
        if refused_where_declared {
            return None;
        }
        match self.lifts.get(location).cloned() {
            Some(Ok(lifted)) => {
                let (field, refusal) = (&lifted.field, &lifted.refusal);
                let choice = format!("{d}.{field}");
                let present = |value: &str| {
                    if lifted.optional {
                        format!("Present({value})")
                    } else {
                        value.to_string()
                    }
                };
                let value = present(&format!("{choice}.value"));
                let taken = format!("!.{field} = [{choice} EXCEPT !.{LIFT_TAKEN_FIELD} = TRUE]");
                let chosen = format!(
                    "(IF {choice}.{LIFT_READ_FIELD}\n THEN Unchanged([{d} EXCEPT !.{location} = \
                     {value}, !.{refusal} = Absent, {taken}])\n ELSE Unchanged([{d} EXCEPT \
                     !.{refusal} = Present({choice}.{LIFT_REFUSAL_FIELD}), {taken}]))"
                );
                // docs/adr/0163, D15, "A violation through a lift": a text
                // the build knows the reading of is read so, each tested in
                // its order, and the choice is what every other text reads
                // as. A lift reads the texts of what reads it: its schema,
                // or the text codec it names.
                let known = if crate::forge::text_lift::is_text_lift(action) {
                    lifted.through.get(action.lift_codec.trim())
                } else {
                    Some(&lifted.known)
                };
                let Some(known) = known.filter(|known| !known.is_empty()) else {
                    return Some(chosen);
                };
                let Some(text) = self.lift_text_read(action, trigger, d) else {
                    return Some(chosen);
                };
                Some(known.iter().rev().fold(chosen, |otherwise, known| {
                    let read = match &known.reads {
                        KnownReading::Value(value) => format!(
                            "Unchanged([{d} EXCEPT !.{location} = {}, !.{refusal} = Absent])",
                            present(value)
                        ),
                        KnownReading::Refusal(refused) => {
                            format!("Unchanged([{d} EXCEPT !.{refusal} = Present({refused})])")
                        }
                    };
                    format!(
                        "(IF {text} = {}\n THEN {read}\n ELSE {otherwise})",
                        static_terms::code_points(&known.text)
                    )
                }))
            }
            Some(Err(why)) => {
                self.refuse(
                    place,
                    Construct::Lift {
                        location: location.to_string(),
                        why,
                    },
                );
                None
            }
            None => {
                self.refuse(place, Construct::Action(action.action_type.clone()));
                None
            }
        }
    }

    /// The text a `<sce:lift>` reads, written over the datamodel `d`, where
    /// the model writes its computation and the computation cannot fail;
    /// none otherwise, and the lift then reads as the model chooses,
    /// whatever its text. Nothing is refused: a text the model computes no
    /// value of is no fault of the statement, which does not read it in the
    /// model.
    fn lift_text_read(
        &mut self,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let read = self
            .computation_of(action.lift_text.trim(), trigger, None)?
            .ok()?;
        if read.ty != static_terms::TEXT_TYPE {
            return None;
        }
        let printed = self.print(&read.value, d);
        (!printed.answer).then_some(printed.text)
    }

    /// The `<data>` a statement that writes a list, a map or a set names as
    /// its `target`, with its kind: one the model holds, by its name. One
    /// held inside another value (docs/adr/0108, D12) is named, and a
    /// `<data>` refused where it is declared is refused there alone.
    fn written_collection(&mut self, place: &str, action: &Action) -> Option<(String, Held)> {
        let target = action.location.trim();
        let statics = self.statics.as_ref()?;
        let root = target.split(['.', '[']).next().unwrap_or(target);
        if statics.unheld.contains(root) {
            return None;
        }
        match statics.held.get(target).filter(|held| held.is_collection()) {
            Some(held) => Some((target.to_string(), held.clone())),
            None => {
                let why = if root != target {
                    "writes a list, a map or a set held inside another value, whose form \
                     (docs/adr/0156, D17) no translation writes yet"
                } else {
                    "names no list, map or set the document declares as a <data>"
                };
                self.refuse(place, expression_refusal(target, why.to_string()));
                None
            }
        }
    }

    /// The key `text` names, of a statement's entry, as a key of the kind
    /// `kind` the map or the set holds its keys as
    /// ([`static_terms::key_fitted`]). None, its refusal recorded, where it
    /// is none.
    fn static_key(
        &mut self,
        place: &str,
        text: &str,
        trigger: Option<&str>,
        kind: &Held,
    ) -> Option<Computation> {
        if text.trim().is_empty() {
            self.refuse(
                place,
                Construct::Action("sce:put or sce:remove with no key".to_string()),
            );
            return None;
        }
        let got = self.computed(place, text, trigger, kind.inferred())?;
        match static_terms::key_fitted(kind, &got.value, got.kind.as_ref(), &got.ty) {
            Ok(key) => Some(key),
            Err(why) => {
                self.refuse(place, expression_refusal(text, why));
                None
            }
        }
    }

    /// The `<data>` the `outcome` of a put or a remove names (docs/adr/0108,
    /// D4), where it names one: a value of an enum whose variants are
    /// `variants`, the names Map.tla's operators answer by. The outer none
    /// is a refusal, recorded.
    fn outcome_place(
        &mut self,
        place: &str,
        action: &Action,
        variants: &[&str],
    ) -> Option<Option<String>> {
        let written = action.outcome.trim();
        if written.is_empty() {
            return Some(None);
        }
        let standard = match self.statics.as_ref()?.held.get(written) {
            Some(Held::Enum { variants: held, .. }) => {
                held.len() == variants.len()
                    && variants
                        .iter()
                        .all(|name| held.iter().any(|(variant, _)| variant == name))
            }
            _ => false,
        };
        if standard {
            Some(Some(written.to_string()))
        } else {
            self.refuse(
                place,
                expression_refusal(
                    written,
                    format!(
                        "is no <data> of the standard outcome enum ({}) the statement writes \
                         what it did to (docs/adr/0108, D4)",
                        variants.join(", ")
                    ),
                ),
            );
            None
        }
    }

    /// An `<sce:append>` to a list `<data>`: the value held to the element's
    /// kind, then appended (Checked.tla's `ListAppended`), which fails
    /// capacity-exceeded where the list is full, raising error.execution and
    /// ending the block. What an append does instead where it declares so
    /// (docs/adr/0157, D4) is named.
    fn static_append(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let (id, held) = self.written_collection(place, action)?;
        let (elem, bound) = match held {
            Held::List { elem, bound } => (elem, bound),
            other => {
                self.refuse(
                    place,
                    expression_refusal(
                        &id,
                        format!("appends to a {}, which is no list", other.word()),
                    ),
                );
                return None;
            }
        };
        if !action.on_full.trim().is_empty()
            || !action.limit.trim().is_empty()
            || !action.outcome.trim().is_empty()
        {
            self.refuse(
                place,
                Construct::Action("sce:append with on-full, limit or outcome".to_string()),
            );
            return None;
        }
        let got = self.computed(place, &action.expr, trigger, elem.inferred())?;
        let Some(value) = fitted(&elem, &got) else {
            self.refuse(
                place,
                expression_refusal(
                    &action.expr,
                    format!("appends a value that is no {} to `{id}`", elem.word()),
                ),
            );
            return None;
        };
        let list = format!("Seq({})", elem.snowcat());
        let value = self.valued(&value, elem.snowcat(), d);
        let errors = self.errors();
        let appended = self.fresh_name("Got");
        Some(self.with_value(value, d, |element| {
            let effect = format!("Unchanged([{d} EXCEPT !.{id} = {appended}])");
            stepped(&appended, &list, &effect, |step| {
                format!(
                    "Computed({d}, ListAppended({bound}, {d}.{id}, {element}), {step}, {errors})"
                )
            })
        }))
    }

    /// An `<sce:clear>` of a list, a map or a set `<data>`: it holds nothing
    /// after.
    fn static_clear(&mut self, place: &str, action: &Action, d: &str) -> Option<String> {
        let (id, held) = self.written_collection(place, action)?;
        let cleared = match held {
            Held::Map { .. } => format!("MapClear({d}.{id})"),
            _ => format!("SubSeq({d}.{id}, 1, 0)"),
        };
        Some(format!("Unchanged([{d} EXCEPT !.{id} = {cleared}])"))
    }

    /// An `<sce:put>` into a map or a set `<data>` (docs/adr/0108, D3 and
    /// D4; Map.tla's `MapPut` and `SetPut`): the key computed, then the
    /// value, held to the map's value kind, a map of lists, maps or sets
    /// put the empty one where no `expr` is written (D12 rule 4). With an
    /// `outcome` the statement writes what it did there and raises nothing;
    /// with none a put that finds the map full raises error.execution and
    /// ends the block.
    fn static_put(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let (id, held) = self.written_collection(place, action)?;
        let (key_kind, value_kind, bound) = match &held {
            Held::Map { key, value, bound } => (key, Some(value), *bound),
            Held::Set { key, bound } => (key, None, *bound),
            _ => {
                self.refuse(
                    place,
                    expression_refusal(
                        &id,
                        format!("puts into a {}, which is no map or set", held.word()),
                    ),
                );
                return None;
            }
        };
        let key = self.static_key(place, &action.key, trigger, key_kind)?;
        let written = action.expr.trim();
        let value = match value_kind {
            None if written.is_empty() => None,
            None => {
                self.refuse(
                    place,
                    Construct::Action("sce:put of a value into a set".to_string()),
                );
                return None;
            }
            Some(kind) if written.is_empty() && kind.is_collection() => {
                Some(Computation::Empty((**kind).clone()))
            }
            Some(_) if written.is_empty() => {
                self.refuse(place, Construct::Action("sce:put with no expr".to_string()));
                return None;
            }
            Some(kind) => {
                let got = self.computed(place, written, trigger, kind.inferred())?;
                let Some(value) = fitted(kind, &got) else {
                    self.refuse(
                        place,
                        expression_refusal(
                            written,
                            format!("puts a value that is no {} into `{id}`", kind.word()),
                        ),
                    );
                    return None;
                };
                Some(value)
            }
        };
        let outcome = self.outcome_place(place, action, &PUT_OUTCOMES)?;
        let key = self.valued(&key, key_kind.snowcat(), d);
        let key_name = self.bound_name(&key);
        let value = value
            .zip(value_kind)
            .map(|(value, kind)| self.valued(&value, kind.snowcat(), d));
        let value_name = value.as_ref().map(|value| self.bound_name(value));
        let put = self.fresh_name("Put");
        let (made, after) = match &value_name {
            Some(value) => (
                format!("MapPut({d}.{id}, {key_name}, {value}, {bound})"),
                format!("{put}.map"),
            ),
            None => (
                format!("SetPut({d}.{id}, {key_name}, {bound})"),
                format!("{put}.set"),
            ),
        };
        let effect = match outcome {
            Some(outcome) => format!(
                "(LET {put} == {made} IN Unchanged([{d} EXCEPT !.{id} = {after}, !.{outcome} = \
                 {put}.outcome]))"
            ),
            None => {
                let errors = self.errors();
                format!(
                    "(LET {put} == {made} IN IF {put}.outcome = \"full\" THEN Failed({d}, \
                     {errors}) ELSE Unchanged([{d} EXCEPT !.{id} = {after}]))"
                )
            }
        };
        // The key is computed first and the value after it: each failure
        // ends the statement where it occurs.
        let effect = match (&value, &value_name) {
            (Some(value), Some(name)) => self.binding(value, d, name, effect),
            _ => effect,
        };
        Some(self.binding(&key, d, &key_name, effect))
    }

    /// An `<sce:remove>` from a map or a set `<data>` (docs/adr/0108, D3
    /// and D4; Map.tla's `MapRemove` and `SetRemove`): the key taken out,
    /// the `outcome` written where one is named; a remove of an absent key
    /// does nothing.
    fn static_remove(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let (id, held) = self.written_collection(place, action)?;
        let (key_kind, operator, after) = match &held {
            Held::Map { key, .. } => (key, "MapRemove", "map"),
            Held::Set { key, .. } => (key, "SetRemove", "set"),
            _ => {
                self.refuse(
                    place,
                    expression_refusal(
                        &id,
                        format!("removes from a {}, which is no map or set", held.word()),
                    ),
                );
                return None;
            }
        };
        let key = self.static_key(place, &action.key, trigger, key_kind)?;
        let outcome = self.outcome_place(place, action, &REMOVE_OUTCOMES)?;
        let key = self.valued(&key, key_kind.snowcat(), d);
        let removed = self.fresh_name("Removed");
        Some(self.with_value(key, d, |key| {
            let made = format!("{operator}({d}.{id}, {key})");
            match outcome {
                Some(outcome) => format!(
                    "(LET {removed} == {made} IN Unchanged([{d} EXCEPT !.{id} = \
                     {removed}.{after}, !.{outcome} = {removed}.outcome]))"
                ),
                None => format!("Unchanged([{d} EXCEPT !.{id} = {made}.{after}])"),
            }
        }))
    }

    /// Whether `name` is a `<data>` the model holds or a variable of a loop
    /// around the statement being written.
    fn names_a_value(&self, name: &str) -> bool {
        self.locals.contains_key(name)
            || self
                .statics
                .as_ref()
                .is_some_and(|statics| statics.held.contains_key(name))
    }

    /// A `<foreach>` (docs/adr/0108, D5; Effects.tla's `ForEach`): its body
    /// once for each element of the list, entry of the map or key of the set
    /// it walks, as the copy the loop began with holds them, in the order
    /// held (a map and a set in the order their keys were first put, which
    /// is the order Map.tla holds them in). Each pass reads the item, its
    /// index from 0 and, over a map, the key of the entry, by the names the
    /// fold binds them to ([`Local`]), typed as the data model's judge binds
    /// them ([`crate::forge::static_datamodel::foreach_variables`]), under
    /// what the tests around the loop prove that no statement of the body
    /// ends (docs/adr/0055, section 3).
    fn static_foreach(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let array = action.array.trim();
        let (item, index, key) = (action.item.trim(), action.index.trim(), action.key.trim());
        // A list, a map or a set `<data>` is walked by its name, which no
        // expression reads as a value; any other place is an expression.
        let named = self
            .statics
            .as_ref()?
            .held
            .get(array)
            .filter(|held| held.is_collection())
            .cloned();
        let (walked, kind) = match named {
            Some(held) => (Computation::Data(array.to_string()), Some(held)),
            None => {
                let got = self.computed(place, array, trigger, None)?;
                (got.value, got.kind)
            }
        };
        let entry = self.fresh_name("Item");
        let at = self.fresh_name("Index");
        let pass = self.fresh_name("Then");
        let mut bound: Vec<(String, Local)> = Vec::new();
        let local = |term: String, held: Held| Local { term, held };
        let entry_ty = match kind {
            Some(Held::List { elem, .. } | Held::Set { key: elem, .. }) => {
                let ty = elem.snowcat();
                bound.push((item.to_string(), local(entry.clone(), *elem)));
                ty
            }
            Some(Held::Map {
                key: key_kind,
                value,
                ..
            }) => {
                let ty = entry_type(&key_kind, &value);
                bound.push((item.to_string(), local(format!("{entry}[2]"), *value)));
                if !key.is_empty() {
                    bound.push((key.to_string(), local(format!("{entry}[1]"), *key_kind)));
                }
                ty
            }
            _ => {
                self.refuse(
                    place,
                    expression_refusal(
                        array,
                        "a <foreach> over a value that is no list, map or set the model holds"
                            .to_string(),
                    ),
                );
                return None;
            }
        };
        if !index.is_empty() {
            let position = Held::Integer(Width {
                signed: false,
                bits: 32,
            });
            bound.push((index.to_string(), local(at.clone(), position)));
        }
        // The data model's judge refuses a loop that names no item, and a
        // name anything in scope already means, which the loop would hide.
        if item.is_empty() || bound.iter().any(|(name, _)| self.names_a_value(name)) {
            self.refuse(
                place,
                Construct::Action(
                    "foreach whose item, index or key names nothing or what is in scope"
                        .to_string(),
                ),
            );
            return None;
        }
        let variables = self.typed_here(trigger, |scope, ctx| {
            let walk = crate::forge::static_datamodel::loop_walk(scope, ctx, array);
            walk.element.as_ref().map(|element| {
                // A record item, and a record key of a map's entry, is a
                // record a call in the body may hand an algorithm by its
                // name, under the alias the document names its schema by, as
                // the data model's judge holds it there.
                let alias = |at: &crate::forge::value_path::Place| {
                    crate::forge::static_datamodel::statechart_record_alias(&scope.type_scope, at)
                };
                let records: Vec<(String, String)> = [
                    (item, alias(element)),
                    (
                        key,
                        walk.key
                            .as_ref()
                            .filter(|_| !key.is_empty())
                            .and_then(alias),
                    ),
                ]
                .into_iter()
                .filter_map(|(name, alias)| alias.map(|alias| (name.to_string(), alias)))
                .collect();
                let variables = crate::forge::static_datamodel::foreach_variables(
                    scope,
                    &self.model.entry_records(),
                    action,
                    element,
                    walk.key.as_ref(),
                );
                (variables, records)
            })
        });
        let Some((variables, records)) = variables.flatten() else {
            self.refuse(
                place,
                expression_refusal(
                    array,
                    "a <foreach> over what the data model's judge walks no list, map or set of"
                        .to_string(),
                ),
            );
            return None;
        };
        for (name, local) in &bound {
            self.locals.insert(name.clone(), local.clone());
        }
        self.loops.push(variables);
        let records_before = self.loop_records.len();
        self.loop_records.extend(records);
        let entry_facts = self.proven.clone();
        self.proven = narrowing::loop_entry(&entry_facts, &action.actions);
        let actions: Vec<&Action> = action.actions.iter().collect();
        let body = self.static_block(place, &actions, trigger, &pass);
        self.proven = entry_facts;
        self.loops.pop();
        self.loop_records.truncate(records_before);
        for (name, _) in &bound {
            self.locals.remove(name);
        }
        let items = self.valued(&walked, format!("Seq({entry_ty})"), d);
        let step = step_of(&pass);
        Some(self.with_value(items, d, |items| {
            defining(
                &[NamedOperator {
                    name: &step,
                    parameters: vec![(&pass, "$data"), (&entry, &entry_ty), (&at, "Int")],
                    answers: EFFECT_TYPE,
                    body: &body,
                }],
                &format!("ForEach({d}, {items}, {step})"),
            )
        }))
    }

    /// An `<assign>` to a `<data>` or a place below it ([`Self::place_below`]),
    /// its value held to the place's kind.
    fn static_assign(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let location = action.location.trim();
        let statics = self.statics.as_ref()?;
        let root = location.split(['.', '[']).next().unwrap_or(location);
        if statics.unheld.contains(root) {
            // Refused where it is declared, with the kind it holds.
            return None;
        }
        let Some(whole) = statics.held.get(root).cloned() else {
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
        let (steps, held) = match self.place_below(root, &whole, location) {
            Ok(found) => found,
            Err(why) => {
                self.refuse(place, expression_refusal(location, why));
                return None;
            }
        };
        let got = self.computed(place, &action.expr, trigger, held.inferred())?;
        let Some(value) = fitted(&held, &got) else {
            self.refuse(
                place,
                expression_refusal(
                    &action.expr,
                    format!("assigns a value that is no {} to `{location}`", held.word()),
                ),
            );
            return None;
        };
        Some(self.stored(root, &steps, &held, &value, trigger, d))
    }

    /// A `<raise>`: the event on the internal queue, carrying no data. An
    /// event whose schema declares fields carries them, and a `<raise>` gives
    /// them no value (`Construct::UnsetField`).
    fn static_raise(&mut self, place: &str, action: &Action, d: &str) -> Option<String> {
        let name = action.event.as_str();
        if self
            .statics
            .as_ref()
            .is_some_and(|statics| statics.payloads.contains_key(name))
        {
            self.refuse(place, Construct::UnsetField(name.to_string()));
            return None;
        }
        let event = self.event(place, name);
        Some(format!("Raised({d}, {event})"))
    }

    /// A `<send>` to the session's own external queue or to `#_internal`, at
    /// once or after a delay, or out of the session, at once
    /// (docs/adr/0214, D2); its event the one it writes or one its
    /// `eventexpr` chooses, and its target the one it writes or the value
    /// of its `sce:targets` its `targetexpr` computes; its `<param>`s, its
    /// `namelist` and the fields of the record its `<content>` names the
    /// event's data: the record of the fields its schema declares, each the
    /// value of the pair of its name. A delayed send is made under its `id`,
    /// under the id the machine generates for its `idlocation`, or under
    /// none (docs/adr/0156, D17).
    fn static_send(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let refused = untranslated_send_parts(action, true);
        if !refused.is_empty() {
            for part in refused {
                self.refuse(place, part);
            }
            return None;
        }
        let delayed = !action.delay.trim().is_empty() || !action.delayexpr.trim().is_empty();
        let location = action.idlocation.trim();
        if location.is_empty() {
            let id = literal_id(&action.id);
            if let Some(id) = id {
                self.texts.insert(id.to_string());
            }
            return self.send_made(place, action, trigger, d, delayed, &id_value(id));
        }
        self.send_under_generated_id(place, action, trigger, d, delayed, location)
    }

    /// A send that has the machine generate its id for `location`, its
    /// `idlocation`: the least id nothing holds (Effects.tla's FreshId), not
    /// held by a send pending as the block began, by a send the statements
    /// before it set or by a text the datamodel holds, is stored first, and
    /// the send then read over the datamodel that holds it, so a part of the
    /// send that fails leaves the id stored (docs/adr/0156, D17). The data
    /// model's judge has refused an `idlocation` that names no string
    /// variable, or one of a bound the longest id the runtime generates does
    /// not fit, which the model's ids, shorter, fit too.
    fn send_under_generated_id(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
        delayed: bool,
        location: &str,
    ) -> Option<String> {
        let held = self
            .statics
            .as_ref()
            .and_then(|statics| statics.held.get(location).cloned());
        let optional = match held {
            Some(Held::Text { .. }) => false,
            Some(Held::Optional(inner)) if matches!(*inner, Held::Text { .. }) => true,
            // A `<data>` the model holds no form of is refused where it is
            // declared.
            None => return None,
            Some(other) => {
                self.refuse(
                    place,
                    expression_refusal(
                        location,
                        format!(
                            "takes a generated id into a {}, which is no text",
                            other.word()
                        ),
                    ),
                );
                return None;
            }
        };
        // The ids the passes of a loop before this one took are timers of
        // the fold, which no name the statement reads holds.
        if !self.loops.is_empty() {
            self.refuse(
                place,
                Construct::Action("send with idlocation inside a foreach".to_string()),
            );
            return None;
        }
        self.generates_ids = true;
        let id = self.fresh_name("Id");
        let stored = self.fresh_name("Stored");
        let timers = self.timers_before();
        let places = self.text_places(d);
        let value = if optional {
            format!("Present({id})")
        } else {
            id.clone()
        };
        let made = self.send_made(
            place,
            action,
            trigger,
            &stored,
            delayed,
            &format!("Present({id})"),
        )?;
        Some(format!(
            "(LET {id} == FreshId({prefix}IdPrefix, pending, {timers}, {places})\n      \
             {stored} == [{d} EXCEPT !.{location} = {value}]\n  IN {made})",
            prefix = self.prefix
        ))
    }

    /// The send itself over the datamodel `d`, made under `id` where it is
    /// delayed: its delay read first ([`Self::delay_read`]), then the event
    /// it names ([`Self::send_named`]), where it goes
    /// ([`Self::send_routed`]) and its event's data ([`Self::send_to`]),
    /// and the send made with each computed.
    fn send_made(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
        delayed: bool,
        id: &str,
    ) -> Option<String> {
        let named = self.send_names(place, action, trigger)?;
        let delay = self.delay_read(place, action, trigger, d, delayed)?;
        let sent = self.send_named(
            place,
            &Making {
                action,
                trigger,
                d,
                delayed,
                id,
                delay: delay.text(),
            },
            &named,
        )?;
        Some(self.delayed_by(delay, d, sent))
    }

    /// The event a `<send>` names ([`Named`]): the one its `event` writes,
    /// or each its `eventexpr` chooses among. None, its refusal recorded,
    /// for an `eventexpr` that computes no text, or one read from a place
    /// whose names the document does not write ([`Self::held_names`]).
    fn send_names(&mut self, place: &str, action: &Action, trigger: Option<&str>) -> Option<Named> {
        let text = action.eventexpr.trim();
        if text.is_empty() {
            return Some(Named::One(action.event.clone()));
        }
        let got = self.computed(place, text, trigger, Some(InferredType::Str))?;
        let named = if got.ty == static_terms::TEXT_TYPE {
            self.named_of(&got.value)
        } else {
            None
        };
        if named.is_none() {
            self.refuse(place, Construct::Send(COMPUTED_EVENT));
        }
        named
    }

    /// The names `value`, what an `eventexpr` computes, chooses among: a
    /// text the document writes, the name a `<data>` holds where the
    /// document writes each it can hold ([`Self::held_names`]), or a choice
    /// between two of them. None for any other, whose value is a text no
    /// table of the model lists.
    fn named_of(&mut self, value: &Computation) -> Option<Named> {
        match value {
            Computation::Text(name) => Some(Named::One(name.clone())),
            Computation::Data(id) => {
                let names = self.held_names(id)?;
                Some(Named::Held(value.clone(), names))
            }
            Computation::Choose(test, yes, no) => Some(Named::Either(
                (**test).clone(),
                Box::new(self.named_of(yes)?),
                Box::new(self.named_of(no)?),
            )),
            _ => None,
        }
    }

    /// The names the text `<data>` `id` can hold, where the document writes
    /// each (docs/adr/0214, D2): its `expr` and every `<assign>` to it
    /// compute a text the document writes or a choice between such texts,
    /// and nothing else writes it. None for a place the host, the
    /// deployment, the journal, whoever opens the machine, a lift, a
    /// generated id or any other statement may write, whose names no table
    /// of the model lists.
    fn held_names(&mut self, id: &str) -> Option<Vec<String>> {
        let model = self.model;
        let variable = model.variables.iter().find(|variable| variable.id == id)?;
        if variable.is_input()
            || variable.from_deployment
            || variable.from_journal
            || variable.from_open
            || !matches!(self.statics.as_ref()?.held.get(id), Some(Held::Text { .. }))
        {
            return None;
        }
        let mut names = BTreeSet::new();
        let mut written = vec![variable.expr.as_str()];
        let mut writers: Vec<&Action> = Vec::new();
        for block in model.content_blocks() {
            for action in block.actions() {
                action.walk(&mut |nested| writers.push(nested));
            }
        }
        let below = |place: &str| {
            place == id
                || place
                    .strip_prefix(id)
                    .is_some_and(|rest| rest.starts_with(['.', '[']))
        };
        for action in writers {
            for (_, _, place) in crate::forge::static_datamodel::places_written(action) {
                if !below(place.trim()) {
                    continue;
                }
                if action.action_type != "assign"
                    || action.location.trim() != id
                    || !action.content.trim().is_empty()
                {
                    return None;
                }
                written.push(action.expr.as_str());
            }
        }
        if model
            .states
            .values()
            .flat_map(|state| &state.invokes)
            .any(|invoke| invoke.base().idlocation.trim() == id)
        {
            return None;
        }
        for text in written {
            if text.trim().is_empty() {
                return None;
            }
            let Ok(got) = self.computation_of(text, None, Some(InferredType::Str))? else {
                return None;
            };
            if !written_texts(&got.value, &mut names) {
                return None;
            }
        }
        Some(names.into_iter().collect())
    }

    /// The send `making` reads, of each event `named` chooses among under
    /// the condition that chooses it (docs/adr/0214, D2). A name that is
    /// empty names no event, an argument no lane evaluates: it raises
    /// error.execution and nothing is sent, as a condition that fails does.
    fn send_named(&mut self, place: &str, making: &Making<'_>, named: &Named) -> Option<String> {
        match named {
            Named::One(name) if name.is_empty() => {
                let errors = self.errors();
                Some(format!("Failed({}, {errors})", making.d))
            }
            Named::One(name) => self.send_routed(place, making, name),
            Named::Either(test, yes, no) => {
                let test = self.valued(test, "Bool".to_string(), making.d);
                let holds = self.bound_name(&test);
                let sends = (
                    self.send_named(place, making, yes),
                    self.send_named(place, making, no),
                );
                let (yes, no) = (sends.0?, sends.1?);
                let chosen = format!("(IF {holds} THEN {yes} ELSE {no})");
                Some(self.binding(&test, making.d, &holds, chosen))
            }
            // The place holds one of the names, so where it holds none of
            // the others it holds the last.
            Named::Held(held, names) => {
                let value = self.valued(held, static_terms::TEXT_TYPE.to_string(), making.d);
                let name = self.bound_name(&value);
                let mut sends = Vec::with_capacity(names.len());
                for each in names {
                    sends.push(self.send_named(place, making, &Named::One(each.clone())));
                }
                let sends: Vec<String> = sends.into_iter().collect::<Option<_>>()?;
                let mut chosen = sends.last()?.clone();
                for (each, sent) in names.iter().zip(&sends).rev().skip(1) {
                    chosen = format!(
                        "IF {name} = {} THEN {sent} ELSE {chosen}",
                        static_terms::code_points(each)
                    );
                }
                Some(self.binding(&value, making.d, &name, format!("({chosen})")))
            }
        }
    }

    /// The send of the event `name` that `making` reads, where it goes
    /// (docs/adr/0214, D2): to the place its `target` and `type` write, or,
    /// by the text its `targetexpr` computes, to the value of its
    /// `sce:targets` the text is, as the same value written would take it
    /// ([`Destination::computed`]). A text that is none of them, or names
    /// nothing, raises error.communication and sends nothing, judged before
    /// the event's data is read as every lane judges it; a `targetexpr` that
    /// fails raises error.execution.
    fn send_routed(&mut self, place: &str, making: &Making<'_>, name: &str) -> Option<String> {
        let action = making.action;
        let text = action.targetexpr.trim();
        if text.is_empty() {
            // A target with no translation was refused before the send was
            // read ([`untranslated_send_parts`]).
            return match Destination::written(action) {
                Route::To(destination) => self.send_to(place, making, name, destination),
                Route::Session(target) => self.send_to_session(place, making, name, target),
                Route::Nowhere | Route::Refused(_) | Route::Instance(_) => None,
            };
        }
        let d = making.d;
        let got = self.computed(place, text, making.trigger, Some(InferredType::Str))?;
        if got.ty != static_terms::TEXT_TYPE || got.value.may_be_absent() {
            self.refuse(
                place,
                expression_refusal(text, "computes a target that is no text".to_string()),
            );
            return None;
        }
        let value = self.valued(&got.value, got.ty, d);
        let to = if value.printed.answer {
            self.bound_name(&value)
        } else {
            self.fresh_name("To")
        };
        // Each value with the condition under which the text is it, and the
        // send to where it goes.
        let mut routed: Vec<(&str, String, String)> = Vec::new();
        let mut whole = true;
        for target in &action.targets {
            if routed.iter().any(|(taken, _, _)| *taken == target.as_str()) {
                continue;
            }
            let is = format!("{to} = {}", static_terms::code_points(target));
            // A value with no translation was refused before the send was
            // read ([`untranslated_send_parts`]).
            let sent = match Destination::computed(action, target) {
                Route::To(destination) => self
                    .send_to(place, making, name, destination)
                    .map(|sent| (is, sent)),
                Route::Session(named) => self
                    .send_to_session(place, making, name, named)
                    .map(|sent| (is, sent)),
                Route::Instance(machine) => {
                    self.send_to_instance(place, making, name, machine, &to)
                }
                Route::Nowhere | Route::Refused(_) => continue,
            };
            match sent {
                Some((is, sent)) => routed.push((target.as_str(), is, sent)),
                None => whole = false,
            }
        }
        if !whole {
            return None;
        }
        let unreached = self.unreached();
        let mut chosen = format!("Failed({d}, {unreached})");
        for (_, is, sent) in routed.into_iter().rev() {
            chosen = format!("IF {is} THEN {sent} ELSE {chosen}");
        }
        Some(if value.printed.answer {
            self.binding(&value, d, &to, format!("({chosen})"))
        } else {
            format!("(LET {to} == {} IN {chosen})", value.printed.text)
        })
    }

    /// The send of the event `name` that `making` reads to an instance of
    /// the open machine `machine` (docs/adr/0214, the amendment of
    /// 2026-12-09, S17), where the text `to` its `targetexpr` computes is
    /// the machine's route, `mesh://<machine>/`, an id after it as the
    /// runtime reads an instance's, and for whom the address was given or
    /// nothing ([`AddressForm`]): the condition under which it is, and the
    /// output that tells the send to the instance of that id. Whom an address
    /// reaches is its server's to judge, so the output names the instance.
    fn send_to_instance(
        &mut self,
        place: &str,
        making: &Making<'_>,
        name: &str,
        machine: &str,
        to: &str,
    ) -> Option<(String, String)> {
        let route = format!("{MESH_PREFIX}{machine}/");
        let length = route.chars().count();
        let forms = AddressForm::EVERY
            .map(|form| form.is(to, length))
            .join(" \\/ ");
        let is = format!(
            "(Len({to}) > {length} /\\ SubSeq({to}, 1, {length}) = {} /\\ ({forms}))",
            static_terms::code_points(&route),
        );
        let id = format!(
            "SubSeq({to}, {}, Len({to}) - {})",
            length + 1,
            AddressForm::after_the_id(to)
        );
        let sent = self.send_to(
            place,
            making,
            name,
            Destination::Instance { machine, id: &id },
        )?;
        Some((is, sent))
    }

    /// The send of the event `name` that `making` reads to the session
    /// `target` names by its id (docs/adr/0214, S11): the session's own
    /// external queue, as a send of no target, where the id is empty or the
    /// one the model chose for the session as it started (S10), held under
    /// [`SESSION_DATA`] as its code points; otherwise nowhere, which raises
    /// error.communication, judged before the event's data is read.
    fn send_to_session(
        &mut self,
        place: &str,
        making: &Making<'_>,
        name: &str,
        target: &str,
    ) -> Option<String> {
        // A location that decodes to no text was refused before the send
        // was read ([`untranslated_send_parts`]).
        let id = session_named(target).flatten()?;
        let own = self.send_to(place, making, name, Destination::Own)?;
        if id.is_empty() {
            return Some(own);
        }
        let d = making.d;
        let unreached = self.unreached();
        Some(format!(
            "(IF {d}.{SESSION_DATA} = {} THEN {own} ELSE Failed({d}, {unreached}))",
            static_terms::code_points(&id)
        ))
    }

    /// The origin of an event the session sends its own external queue, over
    /// the datamodel `d` (docs/adr/0214, the amendment of 2026-12-09, S14):
    /// the session's location, `sce://scxml/` and its id percent-encoded, of
    /// the id the model chose as the session started where it chooses one
    /// (S10), and else of the id no target names, the one a lane's session
    /// runs under when its host gives none.
    fn own_origin(&self, d: &str) -> String {
        let location = |id: &str| {
            static_terms::code_points(&format!("{SESSION_LOCATION_PREFIX}{}", percent_encoded(id)))
        };
        let named = session_ids(self.model);
        let unnamed = unnamed_session_id(&named);
        if self.role == Role::Observer || named.is_empty() {
            return location(&unnamed);
        }
        let arms: Vec<String> = named
            .iter()
            .map(|id| {
                format!(
                    "{d}.{SESSION_DATA} = {} -> {}",
                    static_terms::code_points(id),
                    location(id)
                )
            })
            .collect();
        format!(
            "(CASE {} [] OTHER -> {})",
            arms.join(" [] "),
            location(&unnamed)
        )
    }

    /// What a send no target takes raises: the event error.communication on
    /// the internal queue where the document declares it, none where it does
    /// not; and the block ends, as it does at a statement that fails
    /// (Effects.tla's `Failed`).
    fn unreached(&mut self) -> String {
        if self.model.events.contains(ERROR_COMMUNICATION) {
            self.events.insert(ERROR_COMMUNICATION.to_string());
            format!("<<{}>>", self.carriage.event(ERROR_COMMUNICATION))
        } else {
            "<<>>".to_string()
        }
    }

    /// The send of the event `name` that `making` reads, to `destination`,
    /// with its event's data: a send out of the session is told as the
    /// output it is (docs/adr/0214, D1), a fact said into the journal as the
    /// output and the event it raises (D5), and each is named among the
    /// document's ([`ModelTables::sends`]). A name the session computed and
    /// sends itself, which no transition of the document could take, is put
    /// on no queue ([`delivered_here`]), its data read all the same.
    fn send_to(
        &mut self,
        place: &str,
        making: &Making<'_>,
        name: &str,
        destination: Destination<'_>,
    ) -> Option<String> {
        let (action, trigger, d) = (making.action, making.trigger, making.d);
        self.named_event(place, name);
        let tag = tla_string(&event_tag(name));
        // Where the send takes its event, which the parties a machine is
        // judged with read the data a session sends another by
        // ([`text_forms::Sender`]).
        let sent_to = match destination {
            Destination::Own | Destination::Internal => SentTo::Here,
            Destination::Journal => SentTo::Journal,
            Destination::Out(target) => SentTo::Out {
                to: target.to_string(),
                via: String::new(),
            },
            Destination::Served { to, via } => SentTo::Out {
                to: to.to_string(),
                via: via.to_string(),
            },
            Destination::Instance { machine, .. } => SentTo::Instance {
                machine: machine.to_string(),
            },
        };
        // docs/adr/0214, D2: a `<content>` that names a record a place holds
        // carries each field of it as the pair of its name, read from the
        // place, as every lane's send does ([`Action::payload_pairs`]); any
        // other `<content>` is the one value the event carries.
        let content = action.contentexpr.trim();
        let content_fields = if content.is_empty() {
            None
        } else {
            self.typed_here(trigger, |scope, ctx| {
                crate::forge::static_datamodel::content_record_of(
                    ctx,
                    &scope.type_scope,
                    &[],
                    &BTreeMap::new(),
                    content,
                )
                .map(|record| record.fields)
            })
            .flatten()
        };
        let one_value =
            content_fields.is_none() && (!content.is_empty() || !action.content.trim().is_empty());
        let pairs = action.payload_pairs(content_fields.as_deref());
        let schema = self
            .statics
            .as_ref()
            .and_then(|statics| statics.payloads.get(name).cloned());
        // docs/adr/0214, the amendment of 2026-12-09, S14: an event the
        // session sends its own external queue comes from the session's
        // location, one on its internal queue from none, and one out of the
        // session from where the product delivers it, which gives it its
        // origin there.
        let origin = match (self.carriage, destination) {
            (Carriage::Originated, Destination::Own) => self.own_origin(d),
            _ => NO_ORIGIN.to_string(),
        };
        let carriage = self.carriage;
        let record = match schema {
            _ if one_value => self.one_value_record(place, making, name, &tag, &origin)?,
            None if pairs.is_empty() => {
                self.unit_made.insert(name.to_string());
                Printed::value(format!(
                    "Variant({tag}, {})",
                    carriage.value("UNIT", &origin)
                ))
            }
            None => {
                self.refuse(place, Construct::Send(NO_SCHEMA_FIELD));
                return None;
            }
            Some(Err(_)) => {
                self.refuse(place, Construct::Send(UNHELD_DATA));
                return None;
            }
            Some(Ok(fields)) => {
                let mut values: Vec<(String, Computation)> = Vec::with_capacity(fields.len());
                let mut whole = true;
                for pair in &pairs {
                    if !fields.iter().any(|(field, _)| *field == pair.name) {
                        self.refuse(place, Construct::Send(NO_SCHEMA_FIELD));
                        whole = false;
                    }
                }
                if fields
                    .iter()
                    .any(|(field, _)| !pairs.iter().any(|pair| pair.name == *field))
                {
                    self.refuse(place, Construct::UnsetField(name.to_string()));
                    whole = false;
                }
                for (field, held) in &fields {
                    let Some(pair) = pairs.iter().find(|pair| pair.name == *field) else {
                        continue;
                    };
                    let text = if pair.expr.trim().is_empty() {
                        pair.location.as_str()
                    } else {
                        pair.expr.as_str()
                    };
                    let Some(got) = self.computed(place, text, trigger, held.inferred()) else {
                        whole = false;
                        continue;
                    };
                    match fitted(held, &got) {
                        Some(value) => {
                            self.forms.sent.push(SentField {
                                event: name.to_string(),
                                field: field.clone(),
                                value: value.clone(),
                                trigger: trigger.map(str::to_string),
                                to: sent_to.clone(),
                            });
                            values.push((field.clone(), value));
                        }
                        None => {
                            self.refuse(
                                place,
                                expression_refusal(
                                    text,
                                    format!(
                                        "gives the field `{field}` a value that is no {}",
                                        held.word()
                                    ),
                                ),
                            );
                            whole = false;
                        }
                    }
                }
                if !whole {
                    return None;
                }
                let printed: Vec<Printed> = values
                    .iter()
                    .map(|(_, value)| self.print(value, d))
                    .collect();
                Printer::new(&self.prefix, &mut self.fresh).sequence(printed, |written| {
                    let fields: Vec<String> = values
                        .iter()
                        .zip(written)
                        .map(|((field, _), value)| format!("{field} |-> {value}"))
                        .collect();
                    let data = format!("[{}]", fields.join(", "));
                    Printed::value(format!(
                        "Variant({tag}, {})",
                        carriage.value(&data, &origin)
                    ))
                })
            }
        };
        let record = Valued {
            printed: record,
            ty: "$event".to_string(),
        };
        let event = self.bound_name(&record);
        let here = matches!(destination, Destination::Own | Destination::Internal);
        let dropped =
            here && !action.eventexpr.trim().is_empty() && !delivered_here(self.model, name);
        let sent = match destination {
            _ if dropped => format!("Unchanged({d})"),
            Destination::Out(target) => match self.child_of(target) {
                Some(child) => self.child_output(place, making, (target, child), name, &event)?,
                None => self.output(place, making, (target, ""), name, &event),
            },
            Destination::Served { to, via } => self.output(place, making, (to, via), name, &event),
            Destination::Instance { machine, id } => {
                self.instance_output(place, making, (machine, id), name, &event)
            }
            Destination::Journal => {
                self.values.sends.insert(Sent {
                    to: String::new(),
                    via: crate::forge::journal::SEND_TYPE.to_string(),
                    event: name.to_string(),
                });
                said_fact(d, &event)
            }
            Destination::Own | Destination::Internal => {
                self.sends_own_now |= destination == Destination::Own && !making.delayed;
                let queue = Queue::of(destination == Destination::Internal, making.delayed);
                self.values.delays |= queue.delayed();
                queue.made(d, &event, making.id, making.delay)
            }
        };
        Some(self.binding(&record, d, &event, sent))
    }

    /// The event `name` that `making` sends with a `<content>` that is no
    /// record a place holds, as the variant `tag` carrying the one value the
    /// content is (docs/adr/0214, D2; docs/adr/0086, section 5.2): what its
    /// expression computes, or the text a body spells as every lane carries
    /// it ([`crate::filters::static_content_wire`]). Every send of the event
    /// carries a value of the kind the first one does
    /// ([`ModelTables::one_values`]). Refused where the event's schema
    /// declares fields, its name is computed, or the value may be absent or
    /// is of a kind no lane carries as one value ([`ONE_VALUE_KIND`]).
    fn one_value_record(
        &mut self,
        place: &str,
        making: &Making<'_>,
        name: &str,
        tag: &str,
        origin: &str,
    ) -> Option<Printed> {
        let (action, trigger, d) = (making.action, making.trigger, making.d);
        if self
            .statics
            .as_ref()
            .is_some_and(|statics| statics.payloads.contains_key(name))
        {
            self.refuse(place, Construct::Send(ONE_VALUE_ELSEWHERE));
            return None;
        }
        if !action.eventexpr.trim().is_empty() {
            self.refuse(place, Construct::Send(ONE_VALUE_COMPUTED_NAME));
            return None;
        }
        let content = action.contentexpr.trim();
        let (kind, value) = if content.is_empty() {
            // A body that opens as XML was refused before the send was read
            // ([`untranslated_send_parts`]); any other is the JSON string of
            // the text it spells.
            let wire = crate::filters::static_content_wire(&action.content);
            let Ok(text) = serde_json::from_str::<String>(&wire) else {
                self.refuse(place, Construct::Send(XML_CONTENT));
                return None;
            };
            self.texts.insert(text.clone());
            let bound = u32::try_from(text.len()).unwrap_or(u32::MAX);
            (Held::Text { bound }, Computation::Text(text))
        } else {
            let got = self.computed(place, content, trigger, None)?;
            // A literal has no kind of a place: it is of the kind its type
            // names, an integer literal of 32 bits and a text literal of its
            // own length. A text computed otherwise has no bound the model
            // holds it to.
            let kind = match (got.kind, &got.value) {
                (Some(kind), _) => Some(kind),
                (None, Computation::Text(text)) => Some(Held::Text {
                    bound: u32::try_from(text.len()).unwrap_or(u32::MAX),
                }),
                (None, _) => match got.inferred {
                    InferredType::Bool => Some(Held::Boolean),
                    InferredType::UntypedInt => Some(Held::Integer(Width {
                        signed: true,
                        bits: 32,
                    })),
                    other => Width::of_inferred(other).map(Held::Integer),
                },
            };
            // Every lane's wire spells a value of these kinds in its saved
            // form, a 64-bit integer as the text of its digits and a byte
            // string as the Latin-1 text of its bytes (docs/adr/0086, section
            // 3), so a run says it as its delivery carried it.
            let carried = match kind {
                Some(
                    kind @ (Held::Integer(_)
                    | Held::Boolean
                    | Held::Enum { .. }
                    | Held::Text { .. }
                    | Held::Bytes { .. }),
                ) => kind,
                _ => {
                    self.refuse(place, Construct::Send(ONE_VALUE_KIND));
                    return None;
                }
            };
            if got.value.may_be_absent() {
                self.refuse(place, Construct::Send(ONE_VALUE_KIND));
                return None;
            }
            (carried, got.value)
        };
        let same = self
            .values
            .one_values
            .get(name)
            .map(|held| same_one_value(held, &kind));
        match same {
            Some(false) => {
                self.refuse(place, Construct::Send(ONE_VALUE_ELSEWHERE));
                return None;
            }
            Some(true) => {}
            None => {
                self.values.one_values.insert(name.to_string(), kind);
            }
        }
        let printed = self.print(&value, d);
        let carriage = self.carriage;
        Some(
            Printer::new(&self.prefix, &mut self.fresh).sequence(vec![printed], |written| {
                Printed::value(format!(
                    "Variant({tag}, {})",
                    carriage.value(&written.concat(), origin)
                ))
            }),
        )
    }

    /// Refuses each event a send carries one value of that the document, its
    /// environment or the platform also gives in another form
    /// (docs/adr/0214, D2): one the document raises or sends with no value,
    /// one the environment gives or a member of the product sends, and an
    /// event of the platform's (`done.`, `error.`), the answers of a seam's
    /// call among them (`done.invoke.<id>`, `error.seam.contract`,
    /// `error.seam.timeout`, [`crate::forge::seam_call`]). A variant carries
    /// one type, so every value of the event is of one kind.
    fn one_values_alone(&mut self) {
        let given_otherwise: Vec<String> = self
            .values
            .one_values
            .keys()
            .filter(|name| {
                self.unit_made.contains(*name)
                    || self.environment.contains(*name)
                    || matches!(name.split('.').next(), Some("done" | "error"))
            })
            .cloned()
            .collect();
        for name in given_otherwise {
            self.refuse(
                format!("the event {name}"),
                Construct::Send(ONE_VALUE_ELSEWHERE),
            );
        }
    }

    /// The statement that tells the send of the event `name`, written
    /// `event`, out of the session, that `making` reads (docs/adr/0214, D1):
    /// to the target `to` by the processor `via`, each as the document
    /// writes it, the send named among the document's. A send that waits is
    /// pending under its id among the session's delayed sends, and tells the
    /// output when it comes due (D2; Effects.tla's `CalledLater`).
    fn output(
        &mut self,
        place: &str,
        making: &Making<'_>,
        (to, via): (&str, &str),
        name: &str,
        event: &str,
    ) -> String {
        let told_to = self.string(place, to);
        let told_via = self.string(place, via);
        self.values.sends.insert(Sent {
            to: to.to_string(),
            via: via.to_string(),
            event: name.to_string(),
        });
        if making.delayed {
            self.values.delays = true;
            told_send_later(
                making.d,
                event,
                &send_output(&told_to, &told_via, event),
                (making.id, making.delay),
            )
        } else {
            told_send(making.d, &told_to, &told_via, event)
        }
    }

    /// The statement that tells the send of the event `name`, written
    /// `event`, to the instance of the open machine `machine` whose id `id`
    /// computes, that `making` reads (docs/adr/0214, the amendment of
    /// 2026-12-09, S17): the output `SendInstance` among the step's calls,
    /// named among the document's ([`ModelTables::instance_sends`]); one
    /// that waits tells it when it comes due, as any send out of the session.
    fn instance_output(
        &mut self,
        place: &str,
        making: &Making<'_>,
        (machine, id): (&str, &str),
        name: &str,
        event: &str,
    ) -> String {
        let told_machine = self.string(place, machine);
        self.values.instance_sends.insert(InstanceSent {
            machine: machine.to_string(),
            event: name.to_string(),
        });
        let output = instance_output(&told_machine, id, event);
        if making.delayed {
            self.values.delays = true;
            told_send_later(making.d, event, &output, (making.id, making.delay))
        } else {
            format!("Called({}, {output})", making.d)
        }
    }

    /// The delay of a send over the datamodel `d` (docs/adr/0156, D17): none
    /// where it is not `delayed`, the text its `delay` writes, or what its
    /// `delayexpr` computes. An integer
    /// joined to the unit it counts is read as the text it spells
    /// (Values.tla's DecimalText and CountIsTime), and needs no test where
    /// every value it can take is a time; another `delayexpr` must compute
    /// a text, tested as a time (Values.tla's IsDuration). The timed module
    /// reads the text (docs/adr/0115, D15), and so does the clock of a
    /// properties module whose machine reads the turn's instant
    /// (docs/adr/0172, D3); the sends pending keep no value of it.
    fn delay_read(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
        delayed: bool,
    ) -> Option<DelayRead> {
        if !delayed {
            return Some(DelayRead::Now);
        }
        let text = action.delayexpr.trim();
        if text.is_empty() {
            return Some(DelayRead::Written(static_terms::code_points(
                action.delay.trim(),
            )));
        }
        if let Some(count) = self.delay_count(text, trigger) {
            let got = self.computed(place, &count.count, trigger, Some(count.slot()))?;
            let value = self.valued(&got.value, got.ty, d);
            let name = self.bound_name(&value);
            let unit = static_terms::code_points(match count.unit {
                DelayUnit::Milliseconds => "ms",
                DelayUnit::Seconds => "s",
            });
            let test = (!count.always_a_time()).then(|| format!("CountIsTime({name}, {unit})"));
            let text = format!("DecimalText({name}) \\o {unit}");
            return Some(DelayRead::Computed {
                value,
                name,
                test,
                text,
            });
        }
        let got = self.computed(place, text, trigger, Some(InferredType::Str))?;
        if got.ty != static_terms::TEXT_TYPE || got.value.may_be_absent() {
            self.refuse(
                place,
                expression_refusal(text, "computes a delay that is no text".to_string()),
            );
            return None;
        }
        let value = self.valued(&got.value, got.ty, d);
        let name = self.bound_name(&value);
        Some(DelayRead::Computed {
            test: Some(format!("IsDuration({name})")),
            text: name.clone(),
            value,
            name,
        })
    }

    /// `sent`, a send over the datamodel `d` with the delay `delay`
    /// ([`Self::delay_read`]): evaluated before the send's data, as the
    /// attribute it is, a delay that fails, or is no time as every lane reads
    /// one, raises error.execution and sends nothing.
    fn delayed_by(&mut self, delay: DelayRead, d: &str, sent: String) -> String {
        let DelayRead::Computed {
            value, name, test, ..
        } = delay
        else {
            return sent;
        };
        let checked = match test {
            Some(test) => {
                let errors = self.errors();
                format!("(IF {test} THEN {sent} ELSE Failed({d}, {errors}))")
            }
            None => sent,
        };
        self.binding(&value, d, &name, checked)
    }

    /// `text`, a `delayexpr`, read as an integer joined to the unit it
    /// counts (`wait + 'ms'`) in the scope every lane's judge reads it in,
    /// none where it is another expression.
    fn delay_count(&self, text: &str, trigger: Option<&str>) -> Option<DelayCount> {
        let statics = self.statics.as_ref()?;
        let paths = statics.scope.event_data(trigger);
        let mut ctx = statics.scope.ctx(&paths, &statics.enums);
        ctx.proven = self.proven.clone();
        crate::forge::delay_count::delay_count(text, &ctx)
    }

    /// A `<cancel>`: every send pending under the id its `sendid` names, or
    /// its `sendidexpr` computes, removed, and none where no send holds it
    /// (docs/adr/0156, D17). A `sendidexpr` that fails raises
    /// error.execution and cancels nothing.
    fn static_cancel(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let text = action.sendidexpr.trim();
        if text.is_empty() {
            let id = action.sendid.trim();
            self.texts.insert(id.to_string());
            return Some(format!("Cancelled({d}, {})", static_terms::code_points(id)));
        }
        let got = self.computed(place, text, trigger, Some(InferredType::Str))?;
        if got.ty != static_terms::TEXT_TYPE || got.value.may_be_absent() {
            self.refuse(
                place,
                expression_refusal(
                    text,
                    "names its send by a value that is no text".to_string(),
                ),
            );
            return None;
        }
        let named = self.valued(&got.value, got.ty, d);
        Some(self.with_value(named, d, |id| format!("Cancelled({d}, {id})")))
    }

    /// Every text the datamodel `d` holds, in the order its `<data>` are
    /// bound, as the sequence FreshId reads: an id a place holds is not given
    /// again while the place holds it (docs/adr/0156, D17).
    fn text_places(&mut self, d: &str) -> String {
        let mut names = Printer::new(&self.prefix, &mut self.fresh);
        let mut found = Vec::new();
        if let Some(statics) = self.statics.as_ref() {
            // The session's id (docs/adr/0214, S10) is no place an id the
            // session generates is held in.
            for id in statics.order.iter().filter(|id| *id != SESSION_DATA) {
                if let Some(held) = statics.held.get(id) {
                    texts_held(held, &format!("{d}.{id}"), None, 0, &mut names, &mut found);
                }
            }
        }
        texts_sequence(&found)
    }

    /// A `<log>`: its expression computed for its failure alone, the value
    /// shown to no one and the datamodel unchanged (docs/adr/0156, D17): a
    /// join of texts as its operands ([`static_terms::logged`]).
    fn static_log(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        if action.expr.trim().is_empty() {
            return Some(format!("Unchanged({d})"));
        }
        // A value read from a field its schema marks, or computed from one,
        // is written as the mark's marker and computed by no lane
        // (docs/adr/0109, Open question 9), so the model reads the
        // expression every lane lowers.
        let marks = crate::forge::sensitivity::Marks::of_statechart(self.model);
        let marker = self
            .typed_here(trigger, |_, ctx| {
                crate::forge::sensitivity::logged_marker(&action.expr, ctx, &marks)
            })
            .flatten();
        let logged = marker.as_deref().unwrap_or(action.expr.as_str());
        let got = self.computed_by(place, logged, trigger, None, static_terms::logged)?;
        let value = self.valued(&got.value, got.ty, d);
        if value.printed.answer {
            Some(self.with_value(value, d, |_| format!("Unchanged({d})")))
        } else {
            Some(format!("Unchanged({d})"))
        }
    }

    /// `<if>`, its `<elseif>`s and its `<else>` as a chain of conditions in
    /// document order (Effects.tla's `Branched`): the first branch whose
    /// condition holds runs, and a condition that fails ends the block. Each
    /// condition and each block is read under what its [`Branch`] says the
    /// tests before it prove.
    fn branched(
        &mut self,
        place: &str,
        branches: &[Branch<'_>],
        otherwise: &Branch<'_>,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let entry = self.proven.clone();
        let Some((branch, rest)) = branches.split_first() else {
            self.proven = otherwise.facts.clone();
            let block = self.static_block(place, &otherwise.actions, trigger, d);
            self.proven = entry;
            return Some(block);
        };
        self.proven = branch.cond_facts.clone();
        let condition = self.computed(place, branch.cond, trigger, Some(InferredType::Bool));
        let yes_data = self.fresh_name("Then");
        self.proven = branch.facts.clone();
        let yes = self.static_block(place, &branch.actions, trigger, &yes_data);
        self.proven = entry;
        let no_data = self.fresh_name("Then");
        let no = self.branched(place, rest, otherwise, trigger, &no_data)?;
        let condition = condition?.value;
        let tested = self.print(&condition, d).as_answer();
        let errors = self.errors();
        let (yes_step, no_step) = (step_of(&yes_data), step_of(&no_data));
        Some(defining(
            &[(&yes_step, &yes_data, &yes), (&no_step, &no_data, &no)].map(|(name, data, body)| {
                NamedOperator {
                    name,
                    parameters: vec![(data, "$data")],
                    answers: EFFECT_TYPE,
                    body,
                }
            }),
            &format!("Branched({d}, {tested}, {yes_step}, {no_step}, {errors})"),
        ))
    }

    /// One `<sce:action>` as the call of the host it makes, an output with no
    /// answer (docs/adr/0156, D17): the variant of its operation's name,
    /// carrying the record of its arguments, each by its name.
    fn static_call(
        &mut self,
        place: &str,
        action: &Action,
        trigger: Option<&str>,
        d: &str,
    ) -> Option<String> {
        let name = &action.native_action_name;
        self.string(place, name);
        self.calls.insert(name.clone());
        if action.params.is_empty() {
            return Some(format!("Called({d}, {})", call_value(name)));
        }
        let mut arguments: Vec<(String, Computation, String)> = Vec::new();
        let mut kinds: Vec<Option<(String, Held)>> = Vec::new();
        let mut whole = true;
        for param in &action.params {
            if !is_tla_identifier(&param.name) {
                self.refuse(place, Construct::Name(param.name.clone()));
                whole = false;
                continue;
            }
            match self.computed(place, &param.expr, trigger, None) {
                // An argument's type is what its value is: `null` alone is of
                // none (docs/adr/0055).
                Some(got) if got.value.may_be_absent() => {
                    self.refuse(
                        place,
                        expression_refusal(
                            &param.expr,
                            "an argument that may be `null`, whose type no place of the call \
                             gives"
                                .to_string(),
                        ),
                    );
                    whole = false;
                }
                Some(got) => {
                    // A list, a map and a set are no value an operation of
                    // the host takes (docs/adr/0108, D2).
                    if let Some(collection) = got.kind.as_ref().and_then(Held::collection) {
                        self.refuse(
                            place,
                            expression_refusal(
                                &param.expr,
                                format!(
                                    "an argument that holds {collection}, which no operation of \
                                     the host takes"
                                ),
                            ),
                        );
                        whole = false;
                        continue;
                    }
                    // The kind of the value of a place or a field is its own;
                    // that of a literal or of an operation's value is the
                    // type the host's parameter is declared at, which every
                    // lane hands it at and writes in its run trace.
                    let kind = got.kind.or_else(|| Held::of_argument(got.inferred));
                    kinds.push(kind.map(|kind| (param.name.clone(), kind)));
                    arguments.push((param.name.clone(), got.value, got.ty));
                }
                None => whole = false,
            }
        }
        if !whole {
            return None;
        }
        self.call_arguments.entry(name.clone()).or_insert_with(|| {
            arguments
                .iter()
                .map(|(argument, _, ty)| (argument.clone(), ty.clone()))
                .collect()
        });
        self.values
            .call_arguments
            .entry(name.clone())
            .or_insert_with(|| kinds.into_iter().collect());
        let tag = tla_string(&call_tag(name));
        let printed: Vec<Printed> = arguments
            .iter()
            .map(|(_, value, _)| self.print(value, d))
            .collect();
        let call = Printer::new(&self.prefix, &mut self.fresh).sequence(printed, |written| {
            let fields: Vec<String> = arguments
                .iter()
                .zip(written)
                .map(|((argument, _, _), value)| format!("{argument} |-> {value}"))
                .collect();
            Printed::value(format!("Variant({tag}, [{}])", fields.join(", ")))
        });
        let call = Valued {
            printed: call,
            ty: "$call".to_string(),
        };
        Some(self.with_value(call, d, |call| format!("Called({d}, {call})")))
    }
}

/// Why `null` is refused where nothing gives it the optional value it is
/// the absent value of.
const NULLISH: &str = "null or undefined, which the model's data do not hold";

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
    /// The string literal `text` compared with a value of the type
    /// `against`: as [`Self::string`] reads it, where the scope reads no
    /// string as a value of that type.
    fn literal(&mut self, text: &str, _against: &Ty) -> Result<Typed<Self::Var>, String> {
        self.string(text)
    }
    /// `null` compared with a value of the type `against`: only a scope
    /// that reads an optional value has one.
    fn null(&mut self, _against: &Ty) -> Result<Typed<Self::Var>, String> {
        Err(NULLISH.to_string())
    }
    /// `l` compared with `r` by `op`, where either is a value beyond the
    /// integers, the booleans and the names of events ([`Ty::Value`]): only
    /// a scope that reads such a value has a translation of the comparison.
    fn compare(
        &mut self,
        _op: Comparison,
        l: Typed<Self::Var>,
        r: Typed<Self::Var>,
    ) -> Result<Typed<Self::Var>, String> {
        Err(format!(
            "compares {} with {}, which the model's data do not hold",
            l.ty.word(),
            r.ty.word()
        ))
    }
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
            match (op, &inner.ty) {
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
            // A string or `null` compared is read as a value of the type of
            // what it is compared with ([`translate_against`]).
            let compared = matches!(operator, Operator::Compare(_));
            let (l, r) = match (&left.kind, &right.kind) {
                (ExprKind::Str(_) | ExprKind::Nullish, _) if compared => {
                    let r = translate(right, scope)?;
                    (translate_against(left, &r.ty, scope)?, r)
                }
                (_, ExprKind::Str(_) | ExprKind::Nullish) if compared => {
                    let l = translate(left, scope)?;
                    let r = translate_against(right, &l.ty, scope)?;
                    (l, r)
                }
                _ => (translate(left, scope)?, translate(right, scope)?),
            };
            match operator {
                Operator::Compare(op) => compare_terms(op, l, r, scope),
                Operator::Arithmetic(op) => {
                    if l.ty != Ty::Int || r.ty != Ty::Int {
                        let other = if l.ty == Ty::Int { &r.ty } else { &l.ty };
                        return Err(format!("`{}` is applied to {}", op.tla(), other.word()));
                    }
                    if op == Arithmetic::Subtract {
                        scope.needs_integers();
                    }
                    Ok(Typed::new(
                        Term::Arithmetic(op, Box::new(l.term), Box::new(r.term)),
                        Ty::Int,
                    ))
                }
            }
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
        ExprKind::Nullish => Err(NULLISH.to_string()),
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

/// `expr`, one side of a comparison whose other side is of the type
/// `against`, as a term over `scope`: a string literal read as a value of
/// that type ([`Scope::literal`]), `null` as its absent value
/// ([`Scope::null`]), and any other expression as [`translate`] reads it.
pub(super) fn translate_against<S: Scope + ?Sized>(
    expr: &Expr,
    against: &Ty,
    scope: &mut S,
) -> Result<Typed<S::Var>, String> {
    match &expr.kind {
        ExprKind::Str(text) => scope.literal(text, against),
        ExprKind::Nullish => scope.null(against),
        _ => translate(expr, scope),
    }
}

/// `l` compared with `r` by `op`, each a term over `scope` already: by the
/// scope where either is a value beyond the integers, the booleans and the
/// names of events ([`Scope::compare`]), and otherwise as TLA+ compares them,
/// two values of one type by equality and two integers by order.
pub(super) fn compare_terms<S: Scope + ?Sized>(
    op: Comparison,
    l: Typed<S::Var>,
    r: Typed<S::Var>,
    scope: &mut S,
) -> Result<Typed<S::Var>, String> {
    if l.ty.beyond() || r.ty.beyond() {
        return scope.compare(op, l, r);
    }
    if matches!(op, Comparison::Equal | Comparison::NotEqual) {
        if l.ty != r.ty {
            return Err(format!(
                "compares {} with {}, which ECMAScript converts",
                l.ty.word(),
                r.ty.word()
            ));
        }
    } else if l.ty != Ty::Int || r.ty != Ty::Int {
        let other = if l.ty == Ty::Int { &r.ty } else { &l.ty };
        return Err(format!("`{}` is applied to {}", op.tla(), other.word()));
    }
    Ok(Typed::new(
        Term::Compare(op, Box::new(l.term), Box::new(r.term)),
        Ty::Bool,
    ))
}

/// A document's data, as its conditions and its blocks read them: each
/// `<data>` by its name, and nothing else.
struct DataScope<'v> {
    /// Each `<data>`'s id and type, in document order.
    variables: &'v [(String, Ty)],
    /// Each input's id, whose read is refused by name ([`INPUT`]).
    inputs: &'v [String],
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
            Some((_, ty)) => Ok(Typed::new(Term::Var(name.to_string()), ty.clone())),
            None if self.inputs.iter().any(|id| id == name) => {
                Err(format!("`{name}` is an input, {INPUT}"))
            }
            None => Err(format!("`{name}` is no <data> of the document")),
        }
    }

    fn call(&mut self, _callee: &Expr, _args: &[Expr]) -> Result<Typed, String> {
        Err("a call, In() among them, which has no translation".to_string())
    }

    fn member(&mut self, _object: &Expr, _property: Option<&str>) -> Result<Typed, String> {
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

/// What a document's module is named by after its prefix where it says
/// whether every lane writes the document's variables in the saved form
/// (docs/adr/0156, D17).
pub const DATA_SAVED: &str = "DataSaved";

/// The definition that says whether every lane writes the variables of the
/// document in the saved form after each step, which a run trace of it then
/// says (docs/adr/0156, D17): `saved` for a `sce-static` document whose
/// state a saved state holds ([`ModelTables::data_saved`]), and for no other.
/// The judge of a run reads it ([`written_data_saved`]), and no step of the
/// model does.
fn data_saved_text(saved: bool) -> String {
    format!(
        "\\* Whether every lane writes the document's variables in the saved form\n\
         \\* after each step, which a run trace of it says (docs/adr/0156, D17).\n\
         \\* @type: Bool;\n{DOCUMENT_PREFIX}{DATA_SAVED} == {}\n\n",
        if saved { "TRUE" } else { "FALSE" }
    )
}

/// Whether a document's module, of which `module_text` is the text with the
/// modules it extends, says every lane writes the document's variables in
/// the saved form ([`data_saved_text`]); none where it says nothing, a module
/// this generator wrote before it said so or one it did not write.
pub(super) fn written_data_saved(module_text: &str) -> Option<bool> {
    let head = format!("{DOCUMENT_PREFIX}{DATA_SAVED} == ");
    module_text
        .lines()
        .find_map(|line| line.strip_prefix(&head))
        .and_then(|value| match value.trim() {
            "TRUE" => Some(true),
            "FALSE" => Some(false),
            _ => None,
        })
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

/// The id a `<send>` is made under where the document writes one: its `id`,
/// none where it is empty.
fn literal_id(id: &str) -> Option<&str> {
    let id = id.trim();
    (!id.is_empty()).then_some(id)
}

/// An id as a send pending holds it (Effects.tla's `$pending`): `Absent`
/// where the send has none, which no `<cancel>` reaches, and `Present` of
/// its code points where it has one.
fn id_value(id: Option<&str>) -> String {
    id.map_or_else(
        || "Absent".to_string(),
        |id| format!("Present({})", static_terms::code_points(id)),
    )
}

/// The timer of a send with the delay `delay`, a text, of the event
/// `event` made under `id`, each as the model writes it (Effects.tla's
/// `Delay`).
fn delay_timer(event: &str, id: &str, delay: &str) -> String {
    format!("Variant(\"Delay\", [event |-> {event}, id |-> {id}, delay |-> {delay}])")
}

/// The timer of a cancel of the id `id`, as the model writes it
/// (Effects.tla's `Cancel`).
fn cancel_timer(id: &str) -> String {
    format!("Variant(\"Cancel\", {id})")
}

/// The parts of `action`, a `<send>`, the model has no translation for, each
/// by name ([`Construct::Send`]), in the order they are refused. A
/// `sce-static` document's `<send>` (`typed`) may also carry data, its
/// `<param>`s and its `namelist`, go to the internal queue, compute its
/// delay (`delayexpr`) and have the machine generate its id
/// (`idlocation`) (docs/adr/0156, D17); it may leave the session, at once
/// or after a delay, by the SCXML Event I/O Processor or by one the build
/// declares its host serves, and carry the record its `<content>` names
/// (docs/adr/0214, D2);
/// it may compute its event (`eventexpr`), and its target among the values
/// its `sce:targets` declare (`targetexpr`), each of which is judged as the
/// target it would be written as; and it may say a fact into the session's
/// journal (`type="sce:journal"`, D5), but no observation of another
/// system's thing (`sce:origin`, docs/adr/0238, step 8). It names no request
/// it answers (`sce:answers`, docs/adr/0240, D5). A type no processor of the build
/// serves is refused as the type it is ([`Construct::UnservedSend`]),
/// whatever the document's data model.
fn untranslated_send_parts(action: &Action, typed: bool) -> Vec<Construct> {
    let destination = Destination::of(action);
    // A written target that names a session by a location that decodes to
    // no text is refused (docs/adr/0214, S11); a processor of the host's
    // reads its target itself.
    let undecoded = typed && Destination::written(action) == Route::Refused(LOCATION_UNDECODED);
    let served = typed && matches!(destination, Destination::Served { .. });
    let journal = typed && destination == Destination::Journal;
    // Each value a computed target may take is a target of its own.
    let routes: Vec<Route<'_>> = if typed && !journal && !action.targetexpr.is_empty() {
        action
            .targets
            .iter()
            .map(|target| Destination::computed(action, target))
            .collect()
    } else {
        Vec::new()
    };
    let mut unrouted: Vec<&'static str> = Vec::new();
    for part in routes.iter().filter_map(|route| match route {
        Route::Refused(part) => Some(*part),
        _ => None,
    }) {
        if !unrouted.contains(&part) {
            unrouted.push(part);
        }
    }
    let delayed = !action.delay.trim().is_empty() || !action.delayexpr.trim().is_empty();
    let content = !action.content.trim().is_empty() || !action.contentexpr.is_empty();
    let parts: [(bool, &'static str); 16] = [
        (
            action.event.is_empty() && action.eventexpr.is_empty(),
            "no event",
        ),
        (
            (!typed || journal) && !action.eventexpr.is_empty(),
            "an eventexpr",
        ),
        (
            !typed && (!action.targetexpr.is_empty() || !action.target.is_empty()),
            "a target",
        ),
        (undecoded, LOCATION_UNDECODED),
        (
            !(action.send_type.is_empty()
                || action.send_type == crate::host_processor_analyzer::SCXML_EVENT_PROCESSOR_TYPE
                || journal
                || served
                || action.send_type_unsupported)
                || !action.typeexpr.is_empty(),
            "a type other than the SCXML Event I/O Processor",
        ),
        (
            journal
                && (!action.target.is_empty()
                    || !action.targetexpr.is_empty()
                    || delayed
                    || !action.id.is_empty()
                    || !action.idlocation.is_empty()
                    || !action.namelist.is_empty()
                    || content),
            JOURNAL_PART,
        ),
        (!typed && !action.delayexpr.is_empty(), "a delayexpr"),
        (action.delay_invalid, "a delay that is no time"),
        (!typed && !action.idlocation.is_empty(), "an idlocation"),
        (!typed && !action.namelist.is_empty(), "a namelist"),
        (!typed && !action.params.is_empty(), "a <param>"),
        (!typed && content, "a <content>"),
        (
            typed && crate::filters::opens_as_xml(&action.content),
            XML_CONTENT,
        ),
        (action.target_unsupported, UNADDRESSED_TARGET),
        // docs/adr/0240, D5: the request a reply answers is a wire id, which no
        // event of the model carries.
        (!action.answers.is_empty(), "a sce:answers"),
        // docs/adr/0238, step 8: an observation is an entry of a stream the
        // deployment names, which no model of the document alone holds, and
        // raises nothing, where a fact raises its event.
        (
            !action.observed_origin.is_empty() || !action.observed_version.is_empty(),
            "a sce:origin",
        ),
    ];
    let unserved = action
        .send_type_unsupported
        .then(|| Construct::UnservedSend(action.send_type.clone()));
    parts
        .into_iter()
        .filter(|(present, _)| *present)
        .map(|(_, part)| part)
        .chain(unrouted)
        .map(Construct::Send)
        .chain(unserved)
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
pub(super) const TABLES: [(&str, &str, &str); 17] = [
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
    ("Invokers", "Invokers", "Set(Str)"),
    ("ServicesStart", "ServicesStart", "Set($services)"),
    ("Takers", "Takers", "Str -> Set(Str)"),
];

/// The operators of Appendix D a document's module gives by its own, each
/// with the name of the definition that gives it, after the prefix: an
/// operator is no constant a configuration gives, so each instance
/// substitutes it.
pub(super) const OPERATORS: [(&str, &str); 4] = [
    ("Guard", "Guard"),
    ("Execute", "Execute"),
    ("Invoke", "Invoke"),
    ("Sample", "Sample"),
];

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

/// Appendix D's `Guard`, `Execute` and `Invoke` over the document's, which
/// read the configuration as the flat module holds it, and its `Sample`,
/// the document's, which reads none.
const REFERENCE_OPERATORS: &str = "\\* Appendix D's Guard, Execute and Invoke, which read the configuration as a set,
\\* over the document's, which read it as the record the flat module holds, and
\\* its Sample, the document's, which reads none.
\\* @type: (Str, $data, $event, Set(Str)) => {holds: Bool, raise: Seq($event), cut: Bool};
RefGuard(cond, data, event, conf) ==
    DocGuard(cond, data, event, ConfRecord(conf))

\\* @type: (Str, $data, $event, Set(Str), Seq($pending)) => {data: $data, raise: Seq($event), send: Seq($event), timers: Seq($timer), call: Seq($call), ended: Bool, cut: Bool};
RefExecute(block, data, event, conf, pending) ==
    DocExecute(block, data, event, ConfRecord(conf), pending)

\\* @type: (Str, $data, $event, Set(Str), $services) => Set({intq: Seq($event), extq: Seq($event), wait: Seq({state: Str, events: Seq($event)}), services: $services, kept: Bool, cut: Bool});
RefInvoke(state, data, event, conf, sv) ==
    DocInvoke(state, data, event, ConfRecord(conf), sv)

\\* @type: (Bool, $data) => Set($data);
RefSample(start, data) ==
    DocSample(start, data)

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
              !.delayed = DelayedSeq(m.delayed),
              !.armed = DelayedSeq(m.armed)]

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
    /\\ CanInvoke = Ref!CanInvoke
    /\\ CanInvoke => InvokeAnswers = Ref!InvokeAnswers
    /\\ CallsKeepPreconditions = Ref!CallsKeepPreconditions
    /\\ CanComplete = Ref!CanComplete
    /\\ \\A e \\in Outside : Handed(e) = Ref!Handed(e)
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

/// What a document's timed module writes after its head (docs/adr/0115,
/// D15): the clock of Clock.tla beside the steps of the flat module, the
/// fairness the interpreter, the clock and each send are owed, and what the
/// module checks of it. It reads only what every flat module defines, so it
/// is the same text for every document whose model holds no instant.
///
/// Where the model holds the turn's instant (docs/adr/0172, D3 and D6), whose
/// last moment is `last_moment`, the instant is the clock's (D3: one clock):
/// the module counts the milliseconds of the clock beside the ticks left to
/// each send, a turn opens only at the instant on the clock, which must be a
/// moment the exploration names, time passes whether or not a send waits, up
/// to the last moment, and a send left waiting where the clock ends is excused
/// the fairness each send is owed, as the properties module excuses it
/// (`TimeEnded`). That a turn opens at the instant on the clock is a part of
/// the module (`ClockOpensTurns`, docs/adr/0115, D5), so a run that takes it
/// out shows what the one clock keeps: a turn may then open at any moment the
/// exploration names that is not below the last.
fn timed_operators(last_moment: Option<i128>) -> String {
    let clock_part = if last_moment.is_some() {
        ",\n    \\* a turn opens at the instant on the clock (docs/adr/0172, D3)\n    \
         \\* @type: Bool;\n    ClockOpensTurns"
    } else {
        ""
    };
    let clock_var = if last_moment.is_some() {
        ",\n    \\* the turn's instant on the clock: its milliseconds since its origin,\n    \
         \\* DelayUnit more at each tick (docs/adr/0172, D3)\n    \\* @type: Int;\n    clockNow"
    } else {
        ""
    };
    let (clock_held, kept, kept_vars, turn, advance, ticking) = if last_moment.is_some() {
        (
            ", clockNow",
            " /\\ UNCHANGED clockNow",
            "<<left, clockNow>>",
            " /\\ (ClockOpensTurns => TurnOnClock)",
            " /\\ clockNow' = clockNow + DelayUnit",
            "(DocClock!Ticking \\/ clockNow' # clockNow)",
        )
    } else {
        ("", "", "left", "", "", "DocClock!Ticking")
    };
    let opens = if last_moment.is_some() {
        "\n    /\\ (ClockOpensTurns => TurnOnClock)\n    /\\ UNCHANGED clockNow"
    } else {
        ""
    };
    let (instant_operators, tick_ready, origin, at_moment, excused) = match last_moment {
        Some(last) => (
            instant_clock_operators(last),
            TICK_READY_ON_THE_INSTANT,
            format!(" /\\ clockNow = datamodel.{INSTANT_DATA}"),
            " /\\ (Settled => ClockOnAMoment)",
            " \\/ <>[]LeftAtClockEnd(n)",
        ),
        None => (String::new(), TICK_READY, String::new(), "", ""),
    };
    format!(
        "CONSTANTS
    \\* the milliseconds of one tick
    \\* @type: Int;
    DelayUnit,
    \\* the most ticks a send may wait
    \\* @type: Int;
    Horizon,
    \\* the marks a send pending may hold, each owed its coming due
    \\* @type: Set(Int);
    Marks,
    \\* time passes only when the machine is settled
    \\* @type: Bool;
    TickSettled,
    \\* a send comes due only when no tick is left to it
    \\* @type: Bool;
    DueAtZero,
    \\* no tick passes a send that is due
    \\* @type: Bool;
    TickBounded{clock_part}

VARIABLES
    \\* [the mark of each send pending -> the ticks left before it is due]
    \\* @type: Int -> Int;
    left{clock_var}

timedVars == <<vars, left{clock_held}>>

\\* The clock (Clock.tla) over the sends the flat module holds.
DocClock == INSTANCE Clock

\\* The ticks left to each send pending after the step of result r.
\\* @type: $fresult => (Int -> Int);
LeftAfter(r) == DocClock!TicksAfter(DelayedSeq(r.m.delayed), r.m.made)

\\* The step of result r makes a send the clock cannot count.
\\* @type: $fresult => Bool;
OffClock(r) == DocClock!Uncountable(DelayedSeq(r.m.delayed), r.m.made)

\\* The step the flat module would take next makes a send the clock cannot
\\* count, so no step of the interpreter is taken.
\\* @type: Bool;
OffClockHere ==
    \\/ CanStart /\\ OffClock(StartResult)
    \\/ (CanEventless \\/ CanInternal) /\\ OffClock(EventlessResult)
    \\/ CanExternal /\\ OffClock(ExternalResult)
    \\/ CanStop /\\ OffClock(StopResult)

\\* No run reaches a step that makes a send the clock cannot count.
\\* @type: Bool;
OnClock == ~OffClockHere

\\* Every send pending holds a mark the fairness of each send names.
\\* @type: Bool;
MarksHeld == DocClock!HeldByMarks
{instant_operators}
\\* The flat module's steps, each giving the sends pending after it their
\\* ticks.
\\* @type: Bool;
TimedStart == Start /\\ ~OffClockHere /\\ left' = LeftAfter(StartResult){kept}
\\* @type: Bool;
TimedMacrostep == Macrostep /\\ ~OffClockHere /\\ left' = LeftAfter(EventlessResult){kept}
\\* @type: Bool;
TimedExternal == External /\\ ~OffClockHere /\\ left' = LeftAfter(ExternalResult){kept}
\\* @type: Bool;
TimedStop == Stop /\\ ~OffClockHere /\\ left' = LeftAfter(StopResult){kept}

\\* What the interpreter does, as against its environment and the clock.
\\* @type: Bool;
TimedStep == TimedStart \\/ TimedMacrostep \\/ TimedExternal \\/ TimedStop

\\* The mark of the send at the place i of the sends pending.
\\* @type: Int => Int;
MarkAt(i) == DelayedAt(delayed, i).mark

\\* The send at the place i comes due (the flat module's Due), only once the
\\* clock allows it, and leaves the clock.
\\* @type: Int => Bool;
TimedDue(i) ==
    /\\ Due(i)
    /\\ DocClock!DueNow(MarkAt(i))
    /\\ left' = DocClock!LeftWithout(MarkAt(i)){opens}

\\* The calls a macrostep left to make are made (the flat module's Call),
\\* which takes no time and makes no send.
\\* @type: Bool;
TimedCall == Call /\\ UNCHANGED {kept_vars}

\\* An event comes from outside (the flat module's Arrive), which takes no
\\* time.
\\* @type: $event => Bool;
TimedArrive(e) == Arrive(e) /\\ UNCHANGED {kept_vars}{turn}

\\* A completion of a call that waits comes (the flat module's Completes),
\\* which takes no time and opens a turn as an event from outside does.
\\* @type: Bool;
TimedComplete == Completes /\\ UNCHANGED {kept_vars}{turn}

{tick_ready}
\\* One tick passes: every send that waits has one tick less, and nothing of
\\* the flat module's state changes.
\\* @type: Bool;
Tick == TickReady /\\ DocClock!Ticked{advance} /\\ UNCHANGED vars

\\* @type: Bool;
TimedInit == Init /\\ left = DocClock!NoTicks{origin}

\\* @type: Bool;
TimedNext ==
    \\/ TimedStep
    \\/ TimedCall
    \\/ \\E i \\in 1..DelayedCapacity : TimedDue(i)
    \\/ \\E e \\in Outside : TimedArrive(e)
    \\/ TimedComplete
    \\/ Tick

\\* @type: Bool;
TimedSpec == TimedInit /\\ [][TimedNext]_timedVars

\\* The send pending of the mark n comes due, in the flat module and here.
\\* @type: Int => Bool;
CameDue(n) == \\E i \\in 1..DelayedCapacity : Due(i) /\\ MarkAt(i) = n
\\* @type: Int => Bool;
TimedCameDue(n) == \\E i \\in 1..DelayedCapacity : TimedDue(i) /\\ MarkAt(i) = n

\\* A send pending holds the mark n. A step marks a send with the least mark
\\* free of the sends pending as it began and as it runs (Effects.tla's
\\* FreeMark), so a mark held in two states in a row is one send's, and a
\\* mark held for ever is one send's for ever.
\\* @type: Int => Bool;
MarkHeld(n) == \\E i \\in 1..DelayedCapacity : i <= delayed.len /\\ MarkAt(i) = n

\\* ENABLED <<CameDue(n)>>_vars as a predicate of the state: the send of the
\\* mark n is pending, and the environment may give it (the flat module's
\\* DueReady, which holds a send to the internal queue to the end of a
\\* macrostep and the calls it left to make); and ENABLED
\\* <<TimedCameDue(n)>>_timedVars: the clock allows it too.
\\* @type: Int => Bool;
DueEnabled(n) == \\E i \\in 1..DelayedCapacity : DueReady(i) /\\ MarkAt(i) = n
\\* @type: Int => Bool;
DueNowEnabled(n) == DueEnabled(n) /\\ DocClock!DueNow(n){at_moment}

\\* The interpreter is not starved: WF of TimedStep, with StepEnabled for its
\\* enabledness, so a step withheld by OffClockHere, as one withheld by a
\\* cut, leaves the behaviour unfair.
\\* @type: Bool;
InterpreterFair == []<>(~StepEnabled) \\/ []<><<TimedStep>>_timedVars

\\* The calls a macrostep left to make are made: WF of TimedCall, as the
\\* flat module's LiveSpec owes Call.
\\* @type: Bool;
CallFair == []<>(~CanInvoke) \\/ []<><<TimedCall>>_timedVars

\\* A call that waits completes: WF of TimedComplete, as the flat module's
\\* LiveSpec owes Completes.
\\* @type: Bool;
CompleteFair == []<>(~CanComplete) \\/ []<><<TimedComplete>>_timedVars

\\* The clock is not stopped: SF of Tick, with TickReady for its enabledness,
\\* so time passes though the steps of the machine and the events from
\\* outside take its turn away each time it comes.
\\* @type: Bool;
TickFair == <>[](~TickReady) \\/ []<><<Tick>>_timedVars

\\* Each send that is due comes due: TimedCameDue(n) strongly fair to each
\\* send, by its mark, with DueNowEnabled for its enabledness. A send held
\\* for ever is from some point never one that may come due, however often
\\* the steps between take that away; a send cancelled and made again is a
\\* new one.
\\* @type: Bool;
DueFair == \\A n \\in Marks : []<>(~MarkHeld(n)) \\/ <>[](~DueNowEnabled(n))

\\* @type: Bool;
TimedLiveSpec == TimedSpec /\\ InterpreterFair /\\ CallFair /\\ CompleteFair /\\ TickFair /\\ DueFair

\\* What the module with the clock earns of the module's fairness: each send
\\* pending comes due, CameDue(n) strongly fair to each send by its mark, with
\\* DueEnabled for its enabledness, the interpreter is not starved, the calls
\\* a macrostep left to make are made, and a call that waits completes.
\\* @type: Bool;
SendsComeDue == \\A n \\in Marks : []<>(~MarkHeld(n)) \\/ <>[](~DueEnabled(n)){excused}
\\* @type: Bool;
UntimedFair ==
    /\\ []<>(~StepEnabled) \\/ []<><<Step>>_vars
    /\\ []<>(~CanInvoke) \\/ []<><<Call>>_vars
    /\\ []<>(~CanComplete) \\/ []<><<Completes>>_vars
    /\\ SendsComeDue

\\* With the clock beside its steps, the module still refines Appendix D
\\* (Refines), with the fairness the interpreter and each send are owed,
\\* earned from the clock's and not assumed.
TimedRefines == Refines /\\ UntimedFair

\\* No time passes within a macrostep: a step that moves the clock alone is
\\* taken on a settled machine.
TimeWaitsForSettling == [][{ticking} => Settled]_timedVars

\\* A send comes due only when no tick is left to it.
DueOnTime ==
    [][\\A i \\in 1..DelayedCapacity : Due(i) => DocClock!ZeroLeft(MarkAt(i))]_timedVars
"
    )
}

/// When the clock of a timed module may tick, where its model holds no
/// instant: as Clock.tla's `TickAllowed`, only while a send waits.
const TICK_READY: &str = "\\* The clock may tick on the running machine, settled as the flat module
\\* settles.
\\* @type: Bool;
TickReady == DocClock!TickAllowed(phase = \"loop\", Settled)
";

/// When the clock of a timed module may tick, where its model holds the
/// turn's instant (docs/adr/0172, D3 and D6): whether or not a send waits,
/// since the instant a later turn opens at passes too, never past the last
/// moment, and, where no tick may pass a send that is due, passing one only
/// where the clock stands at no moment a turn may open at, where it cannot
/// come due.
const TICK_READY_ON_THE_INSTANT: &str =
    "\\* The clock may tick on the running machine, settled as the flat module
\\* settles, whether or not a send waits, since the instant a later turn
\\* opens at passes too, and never past the last moment; where TickBounded
\\* holds, it passes a send that is due only where the clock stands at no
\\* moment a turn may open at.
\\* @type: Bool;
TickReady ==
    /\\ phase = \"loop\"
    /\\ TickSettled => Settled
    /\\ TickBounded => (ClockOnAMoment => \\A n \\in DOMAIN left : left[n] > 0)
    /\\ ~ClockEnded
";

/// What a timed module whose model holds the turn's instant writes of the
/// clock that instant is read on (docs/adr/0172, D3: one clock), where the
/// last moment the exploration names is `last` (D6).
fn instant_clock_operators(last: i128) -> String {
    format!(
        "
\\* The last moment the exploration names for the turn's instant, where time
\\* ends in the model (docs/adr/0172, D6).
\\* @type: Int;
LastMoment == {last}

\\* No tick is left to the clock before the last moment.
\\* @type: Bool;
ClockEnded == clockNow + DelayUnit > LastMoment

\\* The clock stands at a moment a turn may open at: one the exploration
\\* names, not below the instant of the last turn.
\\* @type: Bool;
ClockOnAMoment == \\E co_d \\in DocSample(FALSE, datamodel) : co_d.{INSTANT_DATA} = clockNow

\\* A step that opens a turn, which leaves a settled machine unsettled as an
\\* event from outside and a send coming due to the session do, opens it at
\\* the instant on the clock: the turn's instant and the clock are one
\\* (docs/adr/0172, D3).
\\* @type: Bool;
TurnOnClock == Settled /\\ ~(Settled') => datamodel'.{INSTANT_DATA} = clockNow

\\* The send of the mark n is left waiting where the clock ends: no tick is
\\* left, and it is not due or the clock stands at no moment a turn may
\\* open at.
\\* @type: Int => Bool;
LeftAtClockEnd(n) == ClockEnded /\\ (~DocClock!DueNow(n) \\/ ~ClockOnAMoment)
"
    )
}

/// The text of the timed module of the document `document`, whose module is
/// `module` (docs/adr/0115, D15): the module with the digital clock of
/// `docs/formal/Clock.tla` beside the steps of its flat module, composed over
/// the module rather than written again from the tables, as
/// `docs/formal/AppendixDTimed.tla` puts the same clock beside Appendix D's
/// steps. Where the model holds the turn's instant, `last_moment` is the
/// last moment the exploration names for it, and the clock is the instant's
/// (docs/adr/0172, D3: one clock; [`timed_operators`]).
fn timed_text(module: &str, document: &str, last_moment: Option<i128>) -> String {
    let head = [
        format!("---- MODULE {module}{TIMED_SUFFIX} ----"),
        format!("\\* The document {document} with a clock (docs/adr/0115, D15), written by"),
        "\\* `sce-codegen model --timed`: regenerate it, never edit it. The module".to_string(),
        format!("\\* {module} checks that each step of its flat module is Appendix D's"),
        "\\* (Refines); this one puts the digital clock of Clock.tla beside those".to_string(),
        "\\* steps, as AppendixDTimed.tla puts it beside Appendix D's, and checks that".to_string(),
        "\\* with the clock the module still refines Appendix D, its fairness to the".to_string(),
        "\\* interpreter and to each send earned from the clock's (TimedRefines).".to_string(),
        super::semantics_mark(),
        format!("EXTENDS {module}"),
        String::new(),
    ];
    format!(
        "{}\n{}====\n",
        head.join("\n"),
        timed_operators(last_moment)
    )
}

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

/// The tag of the variant a value of a union is in the case of the variant
/// `name` of its tag's enum (docs/adr/0156, D17): `Case_no__room` for
/// `no_room`. A union's tag reads back as the name, a value of its enum.
pub(super) fn case_tag(name: &str) -> String {
    format!("{CASE_TAG}{}", tag_text(name))
}

/// The event whose variant `tag` is, read back as [`event_tag`] writes it;
/// none for a tag that is no event's, the empty name for `NoEvent`.
pub(super) fn event_of_tag(tag: &str) -> Option<String> {
    untagged(tag.strip_prefix(EVENT_TAG)?)
}

/// The operation whose call's variant `tag` is, read back as [`call_tag`]
/// writes it; none for a tag that is no call's.
pub(super) fn call_of_tag(tag: &str) -> Option<String> {
    untagged(tag.strip_prefix(CALL_TAG)?)
}

/// The variant of a tag's enum whose case's variant `tag` is, read back as
/// [`case_tag`] writes it; none for a tag that is no case's.
pub(super) fn case_of_tag(tag: &str) -> Option<String> {
    untagged(tag.strip_prefix(CASE_TAG)?)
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
/// module a judge writes beside it both use, of a model whose events carry
/// no origin ([`Carriage::event`] writes it of either).
pub(super) fn event_value(name: &str) -> String {
    Carriage::Bare.event(name)
}

/// An event as TLC prints its value in a state: the function of its one tag,
/// a record (`[Ev_session_2eopen |-> "U_OF_UNIT"]`).
pub(super) fn event_state(name: &str) -> super::tla_value::Value {
    let tag = event_tag(name);
    super::tla_value::Value::record([(tag.as_str(), super::tla_value::Value::string(UNIT_VALUE))])
}

/// A call of the host's operation `name` as a model writes it.
pub(super) fn call_value(name: &str) -> String {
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
    use crate::parser::SCXMLParser;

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

    /// The document's model, its modules apart.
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

    /// Every module `sce-codegen model` writes of a document names in its
    /// head the semantics it was written against, where the judge reads it
    /// (docs/adr/0211, D6). Turns red if the model, its flat module, its
    /// assumptions or its timed module is written without the line or with
    /// another digest than the judge's, or if the head of one, the line taken
    /// out, is no longer read as a module `sce-codegen model` wrote.
    #[test]
    fn every_module_of_a_document_names_the_semantics_it_was_written_against() {
        let model = modelled(HISTORY);
        let mark = crate::formal::semantics_mark();
        for (name, text) in [
            ("the model", &model.text),
            ("the flat module", &model.flat),
            ("the assumptions", &model.assumptions),
            ("the timed module", &model.timed),
        ] {
            assert!(text.contains(&format!("\n{mark}\nEXTENDS ")), "{name}");
            assert_eq!(
                crate::formal::written_against_problem(name, text),
                None,
                "{name}"
            );
            let unmarked = text.replacen(&format!("{mark}\n"), "", 1);
            assert!(
                crate::formal::written_against_problem(name, &unmarked)
                    .is_some_and(|problem| problem.contains("does not name the semantics")),
                "{name}"
            );
        }
    }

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
            "block = \"states.s0.transitions[0]\" -> Effect(data, <<>>, <<>>, <<Variant(\"Delay\", [event |-> Variant(\"Ev_timeout\", UNIT), id |-> Absent, delay |-> <<50, 115>>])>>, <<>>)",
            "block = \"onentry s0\" -> Effect([data EXCEPT !.Var1 = data.Var1 + 1], <<>>, <<>>, <<>>, <<>>)",
            "block = \"onentry s011\" -> Effect(data, <<Variant(\"Ev_entering_2es011\", UNIT)>>, <<>>, <<>>, <<>>)",
            "\n      [] OTHER -> Unchanged(data)\n",
            "DocOnEntry == [s \\in DocStates |->\n    CASE s = \"s0\" -> <<\"onentry s0\">>\n",
            "DocOnExit == [s \\in DocStates |-> <<>>]",
            "DocBindData == NoContent\n",
            "EXTENDS DocumentTables, Effects, docAssumptions\n",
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
            "EXTENDS DocumentTables, Effects, docAssumptions\n",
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
                "`v` holds the value of a view with no viewer, a field every expression \
                 reads, which the model would compute again after every statement that writes \
                 a table it binds (docs/adr/0151, D9)",
            ),
            (
                Construct::ViewPlan {
                    id: "v".to_string(),
                    why: "a shift".to_string(),
                },
                "`v` holds the value of a view whose plan has no translation into the model: \
                 a shift (docs/adr/0151, D7)",
            ),
            (
                Construct::HostAnswer("r".to_string()),
                "the host-run <invoke> `r` completes with data the exploration does not name \
                 (docs/adr/0156, D17)",
            ),
            (
                Construct::UnsetField("e".to_string()),
                "the event `e` is made with no value for a field its schema declares, and the \
                 model gives that field none (docs/adr/0156, D17)",
            ),
            (
                Construct::OutsideData("e".to_string()),
                "the event `e` comes from outside carrying the data its schema declares, and the \
                 exploration names no value of it (<sce:value> under its <sce:event>, \
                 docs/adr/0115, D15)",
            ),
            (
                Construct::OutsideUnheld("e".to_string()),
                "the event `e` comes from outside carrying a field of a kind the model holds no \
                 value of (docs/adr/0156, D17)",
            ),
            (
                Construct::TakenUnplaced {
                    journal: "j".to_string(),
                    states: vec!["a".to_string(), "b".to_string()],
                },
                "the journal `j` is taken by the states `a`, `b` (sce:takes), and the machine \
                 is read with no deployment, which alone says what events are entries of it \
                 (docs/adr/0243, D5)",
            ),
            (
                Construct::TakenUnfollowed {
                    journal: "j".to_string(),
                    states: vec!["a".to_string()],
                },
                "the journal `j` is taken by the states `a` (sce:takes), and the machine does \
                 not follow it (`follows:`), so no entry of it comes (docs/adr/0243, D5)",
            ),
            (
                Construct::TakenShared {
                    event: "e".to_string(),
                    journals: vec!["j".to_string(), "k".to_string()],
                },
                "the event `e` is an entry of the journals `j`, `k`, a state takes one of them, \
                 and the model holds an event by its name, which names no journal \
                 (docs/adr/0243, D5)",
            ),
        ] {
            assert_eq!(construct.to_string(), expected);
        }
    }

    /// docs/adr/0185, D9: a print is refused as the text codec it is, beside
    /// the text it prints, a kind the model holds no form of yet. The print
    /// names a schema the document imports, as the parser requires, and writes
    /// into a text every value of it fits, so it is total and the parse takes
    /// it. Turns red if it is refused as an element with no translation, or
    /// dropped in silence.
    #[test]
    fn a_print_is_refused_by_name_by_the_model_generator() {
        let found = refused(
            &static_fixture(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="event-schema" src="print_order.scxml" as="Order"/>
                    <sce:import kind="enum" src="enum_lift_kind.scxml" as="LiftKind"/>
                    <datamodel><data id="out" sce:type="string[256]" expr="''"/></datamodel>
                    <state id="a">
                        <transition event="print.order" type="internal">
                            <sce:print schema="Order" expr="_event.data" location="out"/>
                        </transition>
                    </state>
                </scxml>"#,
            ),
            Options::default(),
        );
        let expected = format!("transition 0 of state `a`: {}", Construct::TextCodec);
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
        assert!(
            !found.iter().any(|refusal| refusal.contains("<sce_print>")),
            "{found:#?}"
        );
    }

    /// A statechart that splices a fragment into its one state by name.
    const SPLICING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:xi="http://www.w3.org/2001/XInclude"
       version="1.0" initial="waiting" name="splicing">
  <state id="waiting">
    <xi:include href="splicing_row.fragment.xml"/>
  </state>
  <final id="done"/>
</scxml>
"#;

    /// The fragment `SPLICING` splices: the transition that leaves its state.
    const SPLICED_ROW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<wrap xmlns="http://www.w3.org/2005/07/scxml">
  <transition event="go" target="done"/>
</wrap>
"#;

    /// docs/adr/0156, the amendment "a lift is a choice made as a turn opens",
    /// "A document is read as its build reads it": a judge reads a statechart
    /// with the directories its build searches a fragment in. Turns red if
    /// `read_document` builds a parser of its own that searches none, so a
    /// document `generate --include-dir` takes has no model.
    #[test]
    fn a_document_is_read_where_its_build_searches_a_fragment() {
        use crate::forge::diagnostic::SingleDiagnostic;

        let documents = tempfile::tempdir().expect("a directory of the document");
        let fragments = tempfile::tempdir().expect("a directory of the fragment");
        let path = documents.path().join("splicing.scxml");
        std::fs::write(&path, SPLICING).expect("the statechart is written");
        std::fs::write(
            fragments.path().join("splicing_row.fragment.xml"),
            SPLICED_ROW,
        )
        .expect("the fragment is written");
        let shown = path.to_string_lossy();
        let unsearched = read_document(&shown, Reading::default())
            .expect_err("no directory searched holds the fragment");
        assert_eq!(
            unsearched.diagnostic_payload().code.as_str(),
            "xml/xinclude-not-found",
            "{unsearched}"
        );
        let searched = [fragments.path().to_path_buf()];
        let model = read_document(
            &shown,
            Reading {
                include_dirs: &searched,
                ..Reading::default()
            },
        )
        .expect("the fragment is found in the directory the reading searches");
        assert!(model.events.contains("go"), "{:?}", model.events);
    }

    /// A judge reads a statechart with the host surfaces every build of it
    /// declares: the chart of the fixture formal_seam_call names no
    /// transition on the event a late answer of a seam raises, and the
    /// machine built of it has the event all the same. Turns red if
    /// `read_document` stops at the analysis and declares nothing, so a
    /// breach the document does not handle answers no event in the model and
    /// one in the machine.
    #[test]
    fn a_document_is_read_with_the_surfaces_every_build_declares() {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/door.scxml",
            crate::PACKAGE_DIR
        );
        let model = read_document(&path, Reading::default()).expect("the fixture is read");
        assert!(
            model
                .events
                .contains(crate::forge::seam_call::TIMEOUT_EVENT),
            "{:?}",
            model.events
        );
        let reserved = ["sce:seam".to_string()];
        assert!(HostDeclaration::checked(&[], &reserved).is_err());
    }

    /// A statechart of the smallest shape, the machine `plain` of
    /// [`PLACED`], whose root declares `declared` beside.
    fn plain(declared: &str) -> String {
        format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"{declared}
       name="plain"
       version="1.0"
       initial="idle"
       datamodel="ecmascript">
  <state id="idle"/>
</scxml>
"##
        )
    }

    /// A deployment of one machine, `plain`, whose scheduler gives its event
    /// queue a capacity of 5.
    const PLACED: &str = r#"version: "1.0"
topology:
  dev1:
    machines:
      plain:
        source: plain.scxml
        platform:
          class: ap
          os: linux
        scheduler:
          kind: cooperative
          worker_stack_budget: 1024
          tick_period_us: 1000
          worker_slot_budget_us: 100
          keepalive_jitter_budget_us: 50
          default_event_queue_capacity: 5
"#;

    /// docs/adr/0156, the amendment "a lift is a choice made as a turn opens",
    /// "A document is read as its build reads it": a judge given the
    /// deployment that places a machine reads the machine `generate --deploy`
    /// renders, so a document that declares no `sce:capacity` is modelled at
    /// the capacity its deployment gives its event queue and not at the
    /// runtime's. Turns red if `read_document` stops applying the
    /// deployment's mutations (the call of `apply_deploy_model_mutations`),
    /// if the deployment's default takes the place of a capacity the document
    /// declares, if a capacity the deployment gives is not marked its own, if
    /// a reading with its deployment taken away still applies it, if a
    /// deployment that cannot be read is passed over, or if a document the
    /// deployment places no machine on is modelled as written and not refused
    /// as the build refuses it (the call of `find_machine_bindings` in
    /// `placed`).
    #[test]
    fn a_document_is_read_as_its_deployment_places_it() {
        let dir = tempfile::tempdir().expect("a directory of the documents");
        let deployment = dir.path().join("deploy.yaml");
        std::fs::write(&deployment, PLACED).expect("the deployment is written");
        let path = dir.path().join("plain.scxml");
        let shown = path.to_string_lossy().into_owned();
        let deployed = Reading {
            deployment: Some(deployment.as_path()),
            ..Reading::default()
        };

        std::fs::write(&path, plain("")).expect("the statechart is written");
        let written = read_document(&shown, Reading::default()).expect("the document is read");
        assert_eq!(Capacities::of(&written), Capacities::default());
        let placed = read_document(&shown, deployed).expect("the placed machine is read");
        assert_eq!(
            Capacities::of(&placed),
            Capacities {
                events: QueueBound {
                    most: 5,
                    declared: true,
                    deployed: true,
                    slots: 5,
                },
                ..Capacities::default()
            }
        );
        let beside = read_document(&shown, deployed.undeployed()).expect("the document is read");
        assert_eq!(Capacities::of(&beside), Capacities::default());

        std::fs::write(
            &path,
            plain(
                r#"
       xmlns:sce="http://sce.dev/ext" sce:capacity="3""#,
            ),
        )
        .expect("the statechart is written");
        let declared = read_document(&shown, deployed).expect("the placed machine is read");
        assert_eq!(
            Capacities::of(&declared).events,
            QueueBound {
                most: 3,
                declared: true,
                deployed: false,
                slots: 3,
            }
        );

        let missing = dir.path().join("none.yaml");
        let refused = read_document(
            &shown,
            Reading {
                deployment: Some(missing.as_path()),
                ..Reading::default()
            },
        )
        .expect_err("no deployment is there to read");
        assert_eq!(refused.location.file, missing.display().to_string());

        let stray = dir.path().join("stray.scxml");
        std::fs::write(
            &stray,
            plain("").replace(r#"name="plain""#, r#"name="stray""#),
        )
        .expect("the statechart is written");
        let stray = stray.to_string_lossy().into_owned();
        read_document(&stray, Reading::default()).expect("the document is read as written");
        let refused = read_document(&stray, deployed)
            .expect_err("the deployment places no machine on the document");
        let unplaced = match &refused.error {
            ForgeError::Mesh(carried) => carried.downcast_ref::<crate::mesh::error::MeshError>(),
            _ => None,
        };
        assert!(
            matches!(
                unplaced,
                Some(crate::mesh::error::MeshError::Topology(not_found)) if matches!(
                    &**not_found,
                    crate::mesh::error::TopologyError::MachineNotFound { machine, .. }
                        if machine == "stray"
                )
            ),
            "{refused:?}"
        );
        assert_eq!(refused.location.file, stray);
    }

    /// The chart of the fixture formal_seam_call, which calls the seam `gate`
    /// beside it twice, read as `sce-codegen model` reads a document.
    fn seam_caller() -> SCXMLModel {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/door.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        model
    }

    /// docs/adr/0170, the amendment in order step 8, items 2 to 5: a call of a
    /// seam is a step of the contract it calls. The states that call are the
    /// table `Invokers`, in document order; the seam starts in its declared
    /// state; each call computes its arguments over the datamodel and answers
    /// every outcome of the operation, its unchecked preconditions the chart's
    /// obligation (`kept`), its postconditions held under the part
    /// `SeamsKeepContracts`, its result delivered as the completion's event,
    /// and the refusal of a precondition the call checks answered as the
    /// breach. Turns red if a call of a seam is refused as an `<invoke>`
    /// (`Writer::whole_document`), or a part of a call's operators is lost.
    #[test]
    fn a_call_of_a_seam_is_a_step_of_the_contract_it_calls() {
        let written = write(
            &seam_caller(),
            "door.scxml",
            Options {
                w3c_verdict: true,
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(written.tables.invokers, ["asking", "again"]);
        // The seams' guarantee is a constant the assumptions module declares
        // and assumes of, as every constant a run gives (docs/adr/0156, D4);
        // the gate reads no integer, so no integers are explored.
        assert!(!written.tables.seam_integers);
        for expected in [
            "\nEXTENDS Naturals\n",
            "CONSTANTS\n    \\* @type: Bool;\n    SeamsKeepContracts\n",
            "ASSUME\n    /\\ SeamsKeepContracts \\in BOOLEAN\n",
        ] {
            assert!(
                written.assumptions.contains(expected),
                "missing {expected:?} in\n{}",
                written.assumptions
            );
        }
        assert!(
            !written.assumptions.contains("IntValues"),
            "{}",
            written.assumptions
        );
        assert!(!written
            .flat
            .contains("CONSTANTS\n    \\* @type: Bool;\n    SeamsKeepContracts"));
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "@typeAlias: services = {gate: {state: {open: Bool}}};",
            "DocInvokers == {\"asking\", \"again\"}",
            "DocServicesStart == [gate: DocSeamGateStarts]",
            "DocServices == [gate: DocSeamGateStates]",
            "TypedInvoking == invoking \\subseteq DocInvokers",
            "TypedServices == services \\in DocServices",
            "DocInvoke(state, data, event, conf, sv) == \
             DocInvokeAfter(state, {NoAnswer(sv)}, data, event, conf)",
            "DocInvoke1After(acc, data, event, conf) == DocInvoke1Called(acc, [first |-> ",
            "DocInvoke2After(acc, data, event, conf) == DocInvoke2Called(acc, [first |-> ",
            "DocInvoke1Kept(sv, p) ==",
            "DocInvoke1Checked(sv, p) ==",
            "(SeamsKeepContracts /\\ DocInvoke1Kept(sv, p)) => ",
            "services |-> [sv EXCEPT !.gate = o.after]",
            "[result |-> o.result]",
            "a \\in {b \\in acc : ~DocInvoke1Checked(b.services, p)}",
            "RefInvoke(state, data, event, conf, sv) ==",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The precondition on the seam's state is the chart's obligation, and
        // the one on the argument alone is checked by the call.
        let kept = text
            .split("DocInvoke1Kept(sv, p) ==")
            .nth(1)
            .and_then(|rest| rest.split("\n\n").next())
            .unwrap_or_default();
        assert!(kept.contains("sv.gate.state.open"), "{kept}");
        assert!(!kept.contains("p.first"), "{kept}");
        let checked = text
            .split("DocInvoke1Checked(sv, p) ==")
            .nth(1)
            .and_then(|rest| rest.split("\n\n").next())
            .unwrap_or_default();
        assert!(checked.contains("p.first"), "{checked}");
        assert!(!checked.contains("sv.gate"), "{checked}");
    }

    /// The chart waiter.scxml of the fixture formal_seam_call, which calls the
    /// seam `teller` beside it, whose operation waits, read as `sce-codegen
    /// model` reads a document.
    fn seam_waiter() -> SCXMLModel {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/waiter.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        model
    }

    /// docs/adr/0243, D1: a call of an operation that waits is made at its
    /// start, and each outcome of it is held as the call's completion, with
    /// the state that made the call, until a step of the environment
    /// (`Complete`) puts it on the external queue; the flat module holds a
    /// place for each call of the document that waits, and `NotCancelled`,
    /// written out to those places, drops the completion of a call whose
    /// state a step exits. A call that does not wait holds nothing. Turns red
    /// if the call that waits is refused again, if its outcome is put on the
    /// queue at its start, if the environment's step is left out of `Next`,
    /// or if the flat module holds no place for the completion.
    #[test]
    fn a_call_that_waits_holds_its_completion_for_a_step_of_the_environment() {
        let options = Options {
            w3c_verdict: true,
            ..Options::default()
        };
        let written = write(&seam_waiter(), "waiter.scxml", options).expect("a model");
        assert_eq!(written.tables.awaiting, ["tell"]);
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "     extq |-> <<>>,\n     wait |-> <<[state |-> \"waiting\",\n",
            "WaitingCalls == 1\n",
            "NotCancelled(nc_aw, nc_exited) ==\n",
            "nc_1 == IF Len(nc_aw) >= 1 /\\ ~NcGone(nc_aw[1])\n",
            "    IN  nc_1\n",
            "/\\ awaited' = NotCancelled(awaited, r.told.exited)\n",
            "/\\ awaited' = awaited \\o a.wait\n",
            "/\\ externalQueue' = QueueCat(externalQueue, awaited[i].events)\n",
            "\\/ \\E i \\in 1..WaitingCalls : Complete(i)\n",
            "/\\ CanComplete = Ref!CanComplete\n",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let door = write(&seam_caller(), "door.scxml", options).expect("a model");
        assert!(door.tables.awaiting.is_empty());
        for expected in [
            "WaitingCalls == 0\n",
            "NotCancelled(nc_aw, nc_exited) == nc_aw\n",
        ] {
            assert!(
                door.flat.contains(expected),
                "missing {expected:?} in\n{}",
                door.flat
            );
        }
        assert!(door.flat.contains("     wait |-> <<>>,\n"), "{}", door.flat);
    }

    /// The chart puller.scxml of the fixture formal_seam_call, which calls the
    /// seam `source` beside it, whose operation pulls, read as `sce-codegen
    /// model` reads a document.
    fn seam_puller() -> SCXMLModel {
        let path = format!(
            "{}/tests/fixtures/formal_seam_call/puller.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        model
    }

    /// docs/adr/0243, D2: a call of an operation that pulls is a call that
    /// waits whose cursor the platform keeps. The model gives it no argument
    /// for the cursor, holds its completion for a step of the environment as
    /// it holds every waiting call's, and reads the rules the checked caller
    /// holds the page to as a clause it checks over what the completion
    /// carries: an outcome but `pulled` carries no `next` and no change, and
    /// `pulled` no more changes than a page holds. Turns red if the call is
    /// refused for the cursor no `<param>` gives, if the cursor is read as an
    /// argument, if the completion is put on the queue at the start, or if the
    /// rules are left out.
    #[test]
    fn a_call_that_pulls_holds_its_completion_and_the_rules_of_its_page() {
        let options = Options {
            w3c_verdict: true,
            ..Options::default()
        };
        let written = write(&seam_puller(), "puller.scxml", options).expect("a model");
        assert_eq!(written.tables.awaiting, ["pull"]);
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "which pulls into the observed\n\\* stream `changes` (docs/adr/0243, D2)",
            "     extq |-> <<>>,\n     wait |-> <<[state |-> \"pulling\",\n",
            "(IF o.result.outcome = \"pulled\" THEN o.result.changes <= 64 \
             ELSE o.result.next = <<>> /\\ o.result.changes = 0)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("p.cursor"), "{text}");
        assert!(!text.contains("cursor |->"), "{text}");
    }

    /// docs/adr/0243, D2: the cursor of a pull is the platform's, so a contract
    /// that reads it is refused by name rather than read over a value the
    /// model does not hold. Turns red if the clause is read with the cursor
    /// as an argument no call gives.
    #[test]
    fn a_pull_whose_contract_reads_its_cursor_is_refused_by_name() {
        let found = refused(
            &fixture_text(
                "formal_seam_call",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="pulling">
                    <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml"
                                as="pull_outcome"/>
                    <sce:import kind="seam" src="source_reading_its_cursor.scxml" as="source"/>
                    <state id="pulling">
                        <invoke type="sce:seam" id="pull" sce:operation="source.changes"
                                sce:observes="changes"/>
                    </state>
                </scxml>"#,
            ),
            Options::default(),
        );
        assert!(
            found
                .iter()
                .any(|refusal| refusal.contains("reads the cursor `cursor`")),
            "{found:#?}"
        );
    }

    /// docs/adr/0243, D6: whether a call made for the entry of a journal starts
    /// is whether the session took one, which no variable of the model says, so
    /// the call is refused by name rather than read as one that always starts.
    /// Turns red if the call is modelled as any call that waits.
    #[test]
    fn a_call_made_for_the_entry_of_a_journal_is_refused_by_name() {
        let mut model = seam_waiter();
        let call = model
            .states
            .values_mut()
            .flat_map(|state| &mut state.invokes)
            .find_map(|invoke| match invoke {
                crate::model::Invoke::Unsupported(info) => info.seam_call.as_deref_mut(),
                _ => None,
            })
            .expect("the waiter calls a seam");
        call.made_for = Some("orders".to_string());
        let found = refused(&model, Options::default());
        assert!(
            found
                .iter()
                .any(|refusal| refusal.contains("the entry of the journal `orders`")),
            "{found:#?}"
        );
    }

    /// docs/adr/0243, D5: a state that takes a journal holds each entry of it
    /// from the machine while no state that takes it is active. Which events
    /// are its entries the deployment says, so the machine is read under the
    /// deployment that places it, and the model gives Appendix D the states
    /// that take each entry, whose arrival `Handed` holds to them. Turns red
    /// if `placed` stops reading the followed journals, if the table of the
    /// takers is left out or names another state, if the flat module's
    /// `Arrive` stops asking `Handed`, or if a machine read with no
    /// deployment, or one whose deployment does not follow the journal, is
    /// modelled as if it took nothing.
    #[test]
    fn a_state_that_takes_a_journal_holds_its_entries_from_the_machine() {
        let dir = tempfile::tempdir().expect("a directory of the documents");
        let write_file = |name: &str, text: &str| {
            std::fs::write(dir.path().join(name), text).expect("the document is written");
        };
        write_file(
            "voided.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="voided" sce:event-name="shelf.voided">
  <datamodel sce:payload="none"/>
</scxml>
"#,
        );
        write_file(
            "keeper.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="keeper" initial="busy" datamodel="ecmascript">
  <state id="busy"><transition event="free" target="open"/></state>
  <state id="open" sce:takes="receipts"><transition event="shelf.voided" target="done"/></state>
  <final id="done"/>
</scxml>
"#,
        );
        let deploy = |follows: &str| {
            format!(
                r#"version: "1.0"
streams:
  receipts:
    schemas: [voided.scxml]
topology:
  store:
    machines:
      keeper:
        source: keeper.scxml
        sessions: {{ key_from: none, idle_ms: 60000 }}
        follows: [{follows}]
"#
            )
        };
        write_file("deploy.yaml", &deploy("receipts"));
        let deployment = dir.path().join("deploy.yaml");
        let shown = dir
            .path()
            .join("keeper.scxml")
            .to_string_lossy()
            .into_owned();
        let deployed = Reading {
            deployment: Some(deployment.as_path()),
            ..Reading::default()
        };
        let placed = read_document(&shown, deployed).expect("the placed machine is read");
        let journal = |events: &[&str]| {
            BTreeMap::from([(
                "receipts".to_string(),
                events
                    .iter()
                    .map(|event| event.to_string())
                    .collect::<BTreeSet<_>>(),
            )])
        };
        assert_eq!(placed.followed_journals, Some(journal(&["shelf.voided"])));
        let written = write(&placed, "keeper.scxml", Options::default()).expect("a model");
        assert_eq!(
            written.tables.takers,
            BTreeMap::from([(
                "shelf.voided".to_string(),
                BTreeSet::from(["open".to_string()])
            )])
        );
        let text = format!("{}{}", written.text, written.flat);
        let tag = event_tag("shelf.voided");
        for expected in [
            format!(
                "\\* @type: Str -> Set(Str);\nDocTakers == [t \\in {{\"{tag}\"}} |->\n    \
                 CASE t = \"{tag}\" -> {{\"open\"}}\n      [] OTHER -> {{}}]\n"
            ),
            "Handed(e) ==\n    VariantTag(e) \\in DOMAIN DocTakers => \
             DocTakers[VariantTag(e)] \\cap configuration # {}\n"
                .to_string(),
            "Arrive(e) ==\n    /\\ phase = \"loop\"\n    /\\ Handed(e)\n".to_string(),
            "    Takers <- DocTakers,\n".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }

        let alone = read_document(&shown, Reading::default()).expect("the document is read");
        assert_eq!(alone.followed_journals, None);
        let found = refused(&alone, Options::default());
        assert!(
            found.iter().any(|refusal| refusal
                .contains("the journal `receipts` is taken by the states `open`")
                && refusal.contains("read with no deployment")),
            "{found:#?}"
        );

        write_file("deploy.yaml", &deploy(""));
        let unfollowed = read_document(&shown, deployed).expect("the placed machine is read");
        assert_eq!(unfollowed.followed_journals, Some(BTreeMap::new()));
        let found = refused(&unfollowed, Options::default());
        assert!(
            found
                .iter()
                .any(|refusal| refusal.contains("the machine does not follow it")),
            "{found:#?}"
        );
    }

    /// docs/adr/0170, the amendment in order step 8: an `<invoke>` of another
    /// type than `sce:seam` runs another session, which the model does not.
    /// Turns red if the refusal is dropped for every `<invoke>` along with
    /// the seam's.
    #[test]
    fn an_invoke_of_another_type_than_a_seam_is_refused_by_name() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" initial="a">
                <state id="a"><invoke id="kid" type="scxml" src="child.scxml"/></state>
            </scxml>"#,
            Options::default(),
        );
        let expected = format!("state `a`: {}", Construct::Invoke);
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
    }

    /// A `<finalize>` is content of its `<invoke>`, run with an event of the
    /// child session the model does not run, so a document whose finalize
    /// raises and sends is refused by its invoke, by name, and never modelled
    /// without what its finalize does. Turns red if the invoke that carries a
    /// finalize is let through.
    #[test]
    fn an_invoke_whose_finalize_raises_and_sends_is_refused_by_name() {
        let found = refusals(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" initial="a">
                <state id="a">
                    <invoke id="kid" type="scxml">
                        <content>
                            <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                                   datamodel="ecmascript" initial="f"><final id="f"/></scxml>
                        </content>
                        <finalize>
                            <raise event="back"/>
                            <send target="#_kid" event="ack"/>
                        </finalize>
                    </invoke>
                    <transition event="back" target="b"/>
                </state>
                <final id="b"/>
            </scxml>"##,
            Options::default(),
        );
        let expected = format!("state `a`: {}", Construct::Invoke);
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
    }

    /// docs/adr/0170, the amendment in order step 8, item 6: an
    /// `<sce:action>` of a chart that imports a seam is refused by name, since
    /// a breach of the call ends its block. Turns red if it is written as the
    /// call of the host it is in a chart that imports no seam.
    #[test]
    fn an_action_of_a_chart_that_imports_a_seam_is_refused_by_name() {
        let found = refused(
            &fixture_text(
                "formal_seam_call",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="seam" src="gate.scxml" as="gate"/>
                    <state id="a">
                        <onentry><sce:action name="gate.shut" effect="notice"/></onentry>
                    </state>
                </scxml>"#,
            ),
            Options::default(),
        );
        let expected = Construct::SeamAction.to_string();
        assert!(
            found.iter().any(|refusal| refusal.ends_with(&expected)),
            "missing {expected:?} in {found:#?}"
        );
    }

    /// docs/adr/0170, the amendment in order step 8, item 6: a call of a seam
    /// whose contract the model cannot read is refused by the seam's name and
    /// why, here a state of a fixed array, which the model of a call does not
    /// hold. Turns red if the reader's refusal is dropped and the call written
    /// without the seam's operators.
    #[test]
    fn a_call_of_a_seam_whose_contract_is_not_read_is_refused_by_the_seam() {
        let found = refused(
            &fixture_text(
                "formal_seam_call",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="seam" src="tape.scxml" as="tape"/>
                    <state id="a">
                        <invoke type="sce:seam" id="look" sce:operation="tape.empty"/>
                        <transition event="done.invoke.look" target="b"/>
                    </state>
                    <final id="b"/>
                </scxml>"#,
            ),
            Options::default(),
        );
        let prefix = "the seam `tape`: a call of a seam whose contract the model cannot read: ";
        assert!(
            found
                .iter()
                .any(|refusal| refusal.starts_with(prefix) && refusal.contains("`data`")),
            "missing {prefix:?} in {found:#?}"
        );
    }

    /// The model of `text`, a chart among the fixtures formal_seam_call, both
    /// modules' text, the document's first.
    fn seam_call_written(text: &str) -> DocumentModel {
        write(
            &fixture_text("formal_seam_call", text),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model")
    }

    /// docs/adr/0170, the amendment of 2026-12-08, item 1: a call that
    /// carries a byte string and answers a text is modelled, the byte string
    /// as its bytes and the text as its code points. The argument is the
    /// value the chart computes, so it has no domain; the answer is explored
    /// over the constants `ByteValues` and `MaxBytesLength` the assumptions
    /// module declares. Turns red if `site_text` refuses a byte string or a
    /// text again, if a text is explored as the byte string of its UTF-8
    /// bytes (`Writer::domain`), or if the constants are not declared.
    #[test]
    fn a_call_that_carries_a_byte_string_and_a_text_is_modelled() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="seam" src="stamp.scxml" as="stamp"/>
                <datamodel>
                    <data id="raw" sce:type="bytes[4]" expr="'ab'"/>
                    <data id="label" sce:type="string[8]" expr="''"/>
                </datamodel>
                <state id="a">
                    <invoke type="sce:seam" id="look" sce:operation="stamp.mark">
                        <param name="frame" expr="raw"/>
                    </invoke>
                    <transition event="done.invoke.look" target="b">
                        <assign location="label" expr="_event.data.result"/>
                    </transition>
                </state>
                <final id="b"/>
            </scxml>"#,
        );
        assert!(written.tables.seam_bytes);
        assert!(!written.tables.seam_integers);
        for expected in [
            "    \\* @type: Set(Int);\n    ByteValues,\n",
            "    \\* @type: Int;\n    MaxBytesLength\n",
            "    /\\ ByteValues \\subseteq 0..255\n    /\\ MaxBytesLength \\in Nat\n",
        ] {
            assert!(
                written.assumptions.contains(expected),
                "missing {expected:?} in\n{}",
                written.assumptions
            );
        }
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "DocSeamStampBytesUpTo(n) ==\n    UNION {{SeqOf(f, k) : f \\in [1..k -> ByteValues]} :\n        \
             k \\in 0..(IF n < MaxBytesLength THEN n ELSE MaxBytesLength)}",
            "DocSeamStampText8 == {t \\in DocSeamStampBytesUpTo(8) : IsText(t, 8)}",
            "DocInvoke1Outcomes == [tag: {\"done\"}, result: DocSeamStampText8]",
            "Set({tag: Str, result: Seq(Int)})",
            "(Set($fanswer), {frame: Seq(Int)}) => Set($fanswer);",
            "[frame |-> data.raw]",
            "[result |-> o.result]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The parameter is the byte string the chart holds, read where the
        // call is made, and the answer a text of 8: neither is explored as
        // the other.
        assert!(!text.contains("DocSeamStampText4"), "{text}");
        assert!(!text.contains("DocSeamStampBytes8"), "{text}");
    }

    /// docs/adr/0212, the order of work, step 6: a call that takes a byte
    /// string that may be absent and a list of a count, and answers a byte
    /// string that may be absent, is modelled. The arguments are the values
    /// the chart holds, the list by the name of its variable, each typed as
    /// the chart's model types a place of its type; the answer is explored
    /// as `Absent` or `Present` of each byte string, as the chart holds one;
    /// and the contract reads `null`, `.value` and an element by its index
    /// over those values. No list is explored. Turns red if `seam_model`'s
    /// `carried_in_a_call` refuses either type again, if `Writer::domain`
    /// explores a value that may be absent as the contract module's sequence
    /// (`<<>>`, `<<v>>`), if `Writer::term` reads `null` or `.value` so,
    /// or if `site_text` refuses the list variable its argument names.
    #[test]
    fn a_call_that_takes_a_byte_string_that_may_be_absent_and_a_list_is_modelled() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="seam" src="ledger.scxml" as="ledger"/>
                <datamodel>
                    <data id="seal" sce:type="optional&lt;bytes[4]&gt;" expr="null"/>
                    <data id="tags" sce:type="list&lt;uint16&gt;[2]"/>
                    <data id="kept" sce:type="optional&lt;bytes[4]&gt;" expr="null"/>
                </datamodel>
                <state id="a">
                    <invoke type="sce:seam" id="put" sce:operation="ledger.file">
                        <param name="seal" expr="seal"/>
                        <param name="tags" expr="tags"/>
                    </invoke>
                    <transition event="done.invoke.put" target="b">
                        <assign location="kept" expr="_event.data.result"/>
                    </transition>
                </state>
                <final id="b"/>
            </scxml>"#,
        );
        assert!(written.tables.seam_bytes);
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            r#"\* @type: Set(Absent(UNIT) | Present(Seq(Int)));
DocSeamLedgerBytes4Optional == {Absent} \cup {Present(v) : v \in DocSeamLedgerBytes4}"#,
            r#"DocInvoke1Outcomes == [tag: {"done", "contract"}, result: DocSeamLedgerBytes4Optional]"#,
            r#"(Set($fanswer), {seal: Absent(UNIT) | Present(Seq(Int)), tags: Seq(Int)}) => Set($fanswer);"#,
            "[seal |-> data.seal, tags |-> data.tags]",
            r#"(p.seal = Absent) \/ (Len(VariantGetUnsafe("Present", p.seal)) # 0)"#,
            r#"(Len(p.tags) = 0) \/ (p.tags[0 + 1] > 0)"#,
            "o.result = p.seal",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The list is the chart's argument, and the contract module's
        // sequences of an optional value are no value the chart holds.
        for unexpected in ["Uint16List", "{<<>>}", "MaxListLength"] {
            assert!(!text.contains(unexpected), "{unexpected:?} in\n{text}");
        }
    }

    /// docs/adr/0212, the order of work, step 6: a call that takes a number
    /// that may be absent and a list of texts, and answers a record whose text
    /// and byte string may be absent, is modelled: the record is explored
    /// field by field, each field that may be absent over `Absent` and
    /// `Present` of its domain and typed as the chart's model types it; `??`
    /// reads the variant; a present text and an element of the list of texts
    /// are their code points, compared as they are, and measured in their
    /// UTF-8 bytes. Turns red if `Writer::snowcat_of` types a field that may
    /// be absent otherwise than the chart's model does, if `??` is read as the
    /// contract module's sequence, or if `Writer::is_text` stops reading an
    /// element of a list of texts as a text.
    #[test]
    fn a_call_that_answers_a_record_of_values_that_may_be_absent_is_modelled() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="seam" src="ledger.scxml" as="ledger"/>
                <datamodel>
                    <data id="at" sce:type="optional&lt;uint16&gt;" expr="null"/>
                    <data id="names" sce:type="list&lt;string[8]&gt;[2]"/>
                    <data id="note" sce:type="optional&lt;string[8]&gt;" expr="null"/>
                    <data id="stamp" sce:type="optional&lt;bytes[2]&gt;" expr="null"/>
                </datamodel>
                <state id="a">
                    <invoke type="sce:seam" id="look" sce:operation="ledger.read">
                        <param name="at" expr="at"/>
                        <param name="names" expr="names"/>
                    </invoke>
                    <transition event="done.invoke.look" target="b">
                        <assign location="note" expr="_event.data.note"/>
                        <assign location="stamp" expr="_event.data.stamp"/>
                    </transition>
                </state>
                <final id="b"/>
            </scxml>"#,
        );
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "result: [count : DocSeamLedgerUint8Values, note : DocSeamLedgerText8Optional, \
             stamp : DocSeamLedgerBytes2Optional]",
            "result: {count: Int, note: Absent(UNIT) | Present(Seq(Int)), \
             stamp: Absent(UNIT) | Present(Seq(Int))}",
            r#"DocSeamLedgerText8Optional == {Absent} \cup {Present(v) : v \in DocSeamLedgerText8}"#,
            r#"(IF p.at = Absent THEN 1 ELSE VariantGetUnsafe("Present", p.at)) # 0"#,
            r#"(o.result.stamp = Absent) \/ (Len(VariantGetUnsafe("Present", o.result.stamp)) = 2)"#,
            r#"VariantGetUnsafe("Present", o.result.note) = p.names[0 + 1]"#,
            "Utf8Length(p.names[0 + 1]) =< 8",
            "[at |-> data.at, names |-> data.names]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0170, the amendment of 2026-12-08, items 2 and 3: a seam whose
    /// abstract state holds a text and whose operation applies a function of
    /// the world holds the graph of the function beside its state. The seam
    /// starts with the graph empty; an outcome chooses the answer of each
    /// application, agrees with every answer the graph holds for the same
    /// arguments, and leaves the graph holding it; the state an outcome leaves
    /// is a record of the state alone (`Moves`). The precondition on the text
    /// is measured in its UTF-8 bytes and checked by the call. Turns red if the
    /// agreement with the graph (`call_text`'s `ran`) or the extension of the
    /// graph (its `services`) is lost, or a text is measured by its code
    /// points.
    #[test]
    fn a_function_of_the_world_is_held_as_the_graph_of_its_answers() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="seam" src="notary.scxml" as="notary"/>
                <datamodel>
                    <data id="said" sce:type="string[8]" expr="'hi'"/>
                    <data id="sealed" sce:type="bytes[2]" expr="''"/>
                </datamodel>
                <state id="a">
                    <invoke type="sce:seam" id="first" sce:operation="notary.stamp">
                        <param name="words" expr="said"/>
                    </invoke>
                    <transition event="done.invoke.first" target="b">
                        <assign location="sealed" expr="_event.data.result"/>
                    </transition>
                    <transition event="error.seam.contract" target="b"/>
                </state>
                <final id="b"/>
            </scxml>"#,
        );
        assert!(written.tables.seam_bytes);
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "@typeAlias: services = {notary: {state: {last: Seq(Int)}, functions: {seal: \
             Set(<<<<Seq(Int)>>, Seq(Int)>>)}}};",
            "DocSeamNotaryStateInitial == [last |-> <<>>]",
            "DocSeamNotaryStates == [state: [last: DocSeamNotaryText8], functions: [seal: \
             {g \\in SUBSET ({<<v>> : v \\in DocSeamNotaryText8} \\X DocSeamNotaryBytes2) : \
             \\A x, y \\in g : x[1] = y[1] => x[2] = y[2]}]]",
            "DocSeamNotaryStarts == [state: {DocSeamNotaryStateInitial}, functions: {[seal |-> {}]}]",
            "\\* @type: Set({state: {last: Seq(Int)}});\nDocSeamNotaryMoves == [state: [last: \
             DocSeamNotaryText8]]",
            "after: DocSeamNotaryMoves",
            "applied: [a1: DocSeamNotaryBytes2]",
            "applied: {a1: Seq(Int)}",
            "\\A q \\in sv.notary.functions.seal : q[1] = <<p.words>> => q[2] = o.applied.a1",
            "(o.result = o.applied.a1) /\\ (o.after.state.last = p.words)",
            "services |-> [sv EXCEPT !.notary.state = o.after.state, \
             !.notary.functions.seal = @ \\cup {<<<<p.words>>, o.applied.a1>>}]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let checked = text
            .split("DocInvoke1Checked(sv, p) ==")
            .nth(1)
            .and_then(|rest| rest.split("\n\n").next())
            .unwrap_or_default();
        assert!(checked.contains("Utf8Length(p.words) # 0"), "{checked}");
        // The postcondition applies the function, which the checked caller
        // does not hold: no breach of it is an outcome.
        assert!(
            !text.contains("DocInvoke1Outcomes == [tag: {\"done\", \"contract\"}"),
            "{text}"
        );
    }

    /// docs/adr/0170, the amendment of 2026-12-08, item 3: a precondition is
    /// read where no outcome is chosen, so one that applies a function of the
    /// world is refused by the function's name. Turns red if the application
    /// is written over an answer no outcome chooses.
    #[test]
    fn a_precondition_that_applies_a_function_of_the_world_is_refused_by_its_name() {
        let found = refused(
            &fixture_text(
                "formal_seam_call",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="seam" src="notary.scxml" as="notary"/>
                    <datamodel>
                        <data id="said" sce:type="string[8]" expr="'hi'"/>
                    </datamodel>
                    <state id="a">
                        <invoke type="sce:seam" id="look" sce:operation="notary.check">
                            <param name="words" expr="said"/>
                        </invoke>
                        <transition event="done.invoke.look" target="b"/>
                    </state>
                    <final id="b"/>
                </scxml>"#,
            ),
            Options::default(),
        );
        let prefix = "the <invoke> `look` of state `a`: a call of a seam whose contract the \
                      model cannot read: ";
        assert!(
            found.iter().any(|refusal| refusal.starts_with(prefix)
                && refusal.contains("applies the function `seal` in `seal(words) === seal(last)`")),
            "missing {prefix:?} in {found:#?}"
        );
    }

    /// docs/adr/0170, the amendment of 2026-12-08, items 2 and 4: a call of the
    /// standard seam `mac`, whose operation answers a record and applies the
    /// function `hmac` of the world, is modelled: the completion carries the
    /// record's fields as its data, the record's text and byte string are
    /// explored as the call's own, and the tag is the answer of the
    /// application, which agrees with the graph of `hmac`. Turns red if a
    /// record result is refused again (`site_text`), the completion carries
    /// `[result |-> ..]` for a record, or the tag is no answer of the graph.
    #[test]
    fn a_call_that_answers_a_record_and_applies_a_function_is_modelled() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="signing">
                <sce:import kind="seam" src="sce:std/crypto/mac.scxml" as="mac"/>
                <sce:import kind="enum" src="sce:std/crypto/mac_outcome.scxml" as="outcome"/>
                <datamodel>
                    <data id="key" sce:type="string[64]" expr="'licence'"/>
                    <data id="message" sce:type="bytes[64]" expr="'seat 1'"/>
                    <data id="code" sce:type="bytes[32]" expr="''"/>
                </datamodel>
                <state id="signing">
                    <invoke type="sce:seam" id="sign" sce:operation="mac.tag">
                        <param name="key_id" expr="key"/>
                        <param name="message" expr="message"/>
                    </invoke>
                    <transition event="done.invoke.sign" cond="_event.data.outcome === outcome.tagged"
                                target="signed">
                        <assign location="code" expr="_event.data.tag"/>
                    </transition>
                    <transition event="done.invoke.sign" target="refused"/>
                    <transition event="error.seam.contract" target="broken"/>
                </state>
                <final id="signed"/>
                <final id="refused"/>
                <final id="broken"/>
            </scxml>"#,
        );
        assert!(written.tables.seam_bytes);
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "@typeAlias: services = {mac: {functions: {hmac: \
             Set(<<<<Seq(Int), Seq(Int)>>, Seq(Int)>>)}}};",
            "DocSeamMacStarts == [functions: {[hmac |-> {}]}]",
            "result: [outcome : DocSeamMacMacOutcomeValues, tag : DocSeamMacBytes32]",
            "result: {outcome: Str, tag: Seq(Int)}",
            "applied: [a1: DocSeamMacBytes32]",
            "\\A q \\in sv.mac.functions.hmac : q[1] = <<p.key_id, p.message>> => \
             q[2] = o.applied.a1",
            "(o.result.outcome # \"tagged\") \\/ (o.result.tag = o.applied.a1)",
            "Len(o.result.tag) = 0",
            "Utf8Length(p.key_id) # 0",
            "services |-> [sv EXCEPT !.mac.functions.hmac = @ \\cup \
             {<<<<p.key_id, p.message>>, o.applied.a1>>}]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let done = format!(
            "Variant({}, o.result)",
            tla_string(&event_tag("done.invoke.sign"))
        );
        assert!(text.contains(&done), "missing {done:?} in\n{text}");
        // The seam holds no abstract state and no world state: an outcome
        // leaves none.
        assert!(!text.contains("DocSeamMacMoves"), "{text}");
        assert!(!text.contains("o.after"), "{text}");
    }

    /// The documents of the host features `sce-host-random-bytes` and
    /// `sce-host-mac` a host-run invocation is typed by, and a machine that
    /// draws 16 bytes and then tags a message, each answer handled as a
    /// completion, a failure and a refusal.
    const DRAW_THEN_TAG: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="drawing">
        <sce:import kind="event-schema" src="sce:std/host/random_bytes_request.scxml" as="RandomBytesRequest"/>
        <sce:import kind="event-schema" src="sce:std/host/random_bytes_result.scxml" as="RandomBytesResult"/>
        <sce:import kind="event-schema" src="sce:std/host/mac_request.scxml" as="MacRequest"/>
        <sce:import kind="event-schema" src="sce:std/host/mac_result.scxml" as="MacResult"/>
        <datamodel>
            <data id="nonce" sce:type="bytes[random_bytes=256]" expr="''"/>
            <data id="message" sce:type="bytes[64]" expr="'seat 1'"/>
            <data id="tag" sce:type="bytes[32]" expr="''"/>
        </datamodel>
        <state id="drawing">
            <invoke type="sce-host-random-bytes" id="draw" sce:request="RandomBytesRequest"
                    sce:result="RandomBytesResult">
                <param name="length" expr="16"/>
            </invoke>
            <transition event="done.invoke.draw" cond="_event.data.error === ''" target="tagging">
                <assign location="nonce" expr="_event.data.bytes"/>
            </transition>
            <transition event="done.invoke.draw" target="failed"/>
            <transition event="error.execution" target="refused"/>
        </state>
        <state id="tagging">
            <invoke type="sce-host-mac" id="mac" sce:request="MacRequest" sce:result="MacResult">
                <param name="key_id" expr="'device-a'"/>
                <param name="message" expr="message"/>
            </invoke>
            <transition event="done.invoke.mac" cond="_event.data.error === ''" target="tagged">
                <assign location="tag" expr="_event.data.tag"/>
            </transition>
            <transition event="done.invoke.mac" target="failed"/>
            <transition event="error.execution" target="refused"/>
        </state>
        <final id="tagged"/>
        <final id="failed"/>
        <final id="refused"/>
    </scxml>"#;

    /// The data of the completion of a host feature's call whose outcome's
    /// variants are `variants`, `success` among them, and whose record's
    /// other fields are `fields`, as `Writer::host_completion` writes it.
    fn host_completion(success: &str, variants: &[&str], fields: &[&str]) -> String {
        let arms: Vec<String> = variants
            .iter()
            .map(|variant| {
                let code = if *variant == success { "" } else { *variant };
                format!(
                    "o.result.outcome = {} -> {}",
                    tla_string(variant),
                    static_terms::code_points(code)
                )
            })
            .collect();
        let mut written = vec![format!("error |-> (CASE {})", arms.join(" [] "))];
        written.extend(
            fields
                .iter()
                .map(|field| format!("{field} |-> o.result.{field}")),
        );
        format!("[{}]", written.join(", "))
    }

    /// docs/adr/0170, the amendment of 2026-12-09: a host-run invocation of a
    /// feature a standard seam states is the call of the seam's operation,
    /// its contract the host's promise. The draw and the tag are each modelled
    /// with every outcome the seam allows: the completion carries the host's
    /// result, `error` the empty text on the success and the outcome's name on
    /// a failure; the refusal raises error.execution and completes nothing;
    /// and the tag is the answer of `hmac`, held in the graph the model keeps
    /// under `host_mac`. No clause is checked, so no breach is an outcome.
    /// Turns red if `whole_document` refuses the invocation as a session
    /// again, if `host_completion` drops `error` or writes the outcome's name
    /// on the success, if the refusal completes the invocation
    /// (`HostRefusal`), or if a clause of the seam is checked at the call.
    #[test]
    fn a_host_feature_a_standard_seam_states_is_the_call_of_the_seam() {
        let written = seam_call_written(DRAW_THEN_TAG);
        let text = format!("{}{}", written.text, written.flat);
        let refused = format!("o.result.outcome = {}", tla_string("invalid_argument"));
        let raised = format!("<<{}>>", event_value(ERROR_EXECUTION));
        for (id, success, variants, fields) in [
            (
                "draw",
                "drawn",
                &["drawn", "invalid_argument", "unavailable"][..],
                &["bytes"][..],
            ),
            (
                "mac",
                "tagged",
                &[
                    "tagged",
                    "invalid_argument",
                    "unknown_key",
                    "key_retired",
                    "unavailable",
                ][..],
                &["tag"][..],
            ),
        ] {
            let done = format!(
                "Variant({}, {})",
                tla_string(&event_tag(&format!("done.invoke.{id}"))),
                host_completion(success, variants, fields)
            );
            for expected in [
                format!("[intq |-> IF {refused} THEN {raised} ELSE <<>>,"),
                format!("extq |-> IF {refused} THEN <<>> ELSE <<{done}>>,"),
            ] {
                assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
            }
        }
        for expected in [
            "\\* The invocation `draw` of the host feature `sce-host-random-bytes` in the state \
             `drawing`, the call\n\\* of `draw` of the standard seam \
             `sce:std/crypto/random_source.scxml`",
            "\\* The seam `mac`, held for the host features it states as `host_mac`: what its \
             contract reads.",
            "@typeAlias: services = {host_mac: {functions: {hmac: \
             Set(<<<<Seq(Int), Seq(Int)>>, Seq(Int)>>)}}};",
            "result: [outcome : DocSeamHostMacMacOutcomeValues, tag : DocSeamHostMacBytes32]",
            "(o.result.outcome # \"tagged\") \\/ (o.result.tag = o.applied.a1)",
            "services |-> [sv EXCEPT !.host_mac.functions.hmac = @ \\cup \
             {<<<<p.key_id, p.message>>, o.applied.a1>>}]",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        // The host runs the feature with no checked caller: no clause is
        // checked at the call, and no outcome is a breach.
        assert!(!text.contains("Checked(sv"), "{text}");
        assert!(!text.contains(&tla_string("contract")), "{text}");
        assert!(!text.contains("o.after"), "{text}");
    }

    /// docs/adr/0170, the amendment of 2026-12-09: the invocations of two
    /// features one standard seam states are calls of that one seam, read
    /// once and held under one name, and each completion carries its own
    /// operation's record. Turns red if `host_seams` reads the seam once for
    /// each invocation, or if an operation is completed with another's
    /// record.
    #[test]
    fn two_host_features_of_one_standard_seam_call_it_alike() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="issuing">
                <sce:import kind="event-schema" src="sce:std/host/credential_issue_request.scxml"
                            as="IssueRequest"/>
                <sce:import kind="event-schema" src="sce:std/host/credential_issue_result.scxml"
                            as="IssueResult"/>
                <sce:import kind="event-schema" src="sce:std/host/credential_revoke_request.scxml"
                            as="RevokeRequest"/>
                <sce:import kind="event-schema" src="sce:std/host/credential_revoke_result.scxml"
                            as="RevokeResult"/>
                <datamodel>
                    <data id="name" sce:type="string[256]" expr="'door'"/>
                    <data id="token" sce:type="string[64]" expr="''"/>
                    <data id="revoked" sce:type="uint32" expr="0"/>
                </datamodel>
                <state id="issuing">
                    <invoke type="sce-host-credential-issue" id="issue" sce:request="IssueRequest"
                            sce:result="IssueResult">
                        <param name="name" expr="name"/>
                        <param name="ttl_s" expr="60"/>
                    </invoke>
                    <transition event="done.invoke.issue" cond="_event.data.error === ''"
                                target="revoking">
                        <assign location="token" expr="_event.data.token"/>
                    </transition>
                    <transition event="done.invoke.issue" target="failed"/>
                    <transition event="error.execution" target="failed"/>
                </state>
                <state id="revoking">
                    <invoke type="sce-host-credential-revoke" id="revoke" sce:request="RevokeRequest"
                            sce:result="RevokeResult">
                        <param name="name" expr="name"/>
                    </invoke>
                    <transition event="done.invoke.revoke" target="done">
                        <assign location="revoked" expr="_event.data.revoked"/>
                    </transition>
                    <transition event="error.execution" target="failed"/>
                </state>
                <final id="done"/>
                <final id="failed"/>
            </scxml>"#,
        );
        let text = format!("{}{}", written.text, written.flat);
        let read = "\\* The seam `credential`, held for the host features it states as \
                    `host_credential`: what its contract reads.";
        assert_eq!(text.matches(read).count(), 1, "{text}");
        let variants = ["done", "invalid_argument", "key_retired", "unavailable"];
        for (id, field) in [("issue", "token"), ("revoke", "revoked")] {
            let done = format!(
                "Variant({}, {})",
                tla_string(&event_tag(&format!("done.invoke.{id}"))),
                host_completion("done", &variants, &[field])
            );
            assert!(text.contains(&done), "missing {done:?} in\n{text}");
        }
    }

    /// docs/adr/0170, the amendment of 2026-12-09: a password hashed and then
    /// checked are calls of the one seam `password`, so the graph of its
    /// function `matches` both apply is one: the hash adds the pair of the
    /// password and the hash it answers, which the check of the two then reads.
    /// That is the law that joins the operations, `verify(p, hash(p))` valid
    /// where both are answered. Turns red if the operation `hash` leaves the
    /// seam or the table `SEAMS`, or if the two invocations are held under
    /// two names.
    #[test]
    fn a_password_hashed_and_checked_reads_one_graph_of_matches() {
        let written = seam_call_written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="hashing">
                <sce:import kind="event-schema" src="sce:std/host/password_hash_request.scxml"
                            as="HashRequest"/>
                <sce:import kind="event-schema" src="sce:std/host/password_hash_result.scxml"
                            as="HashResult"/>
                <sce:import kind="event-schema" src="sce:std/host/password_verify_request.scxml"
                            as="VerifyRequest"/>
                <sce:import kind="event-schema" src="sce:std/host/password_verify_result.scxml"
                            as="VerifyResult"/>
                <sce:import kind="event-schema" src="credential.scxml" as="Credential"/>
                <datamodel>
                    <data id="credential" sce:type="record:Credential">
                        <sce:set name="password" expr="'correct horse'"/>
                        <sce:set name="hash" expr="''"/>
                    </data>
                    <data id="valid" sce:type="bool" expr="false"/>
                </datamodel>
                <state id="hashing">
                    <invoke type="sce-host-password-hash" id="hash" sce:request="HashRequest"
                            sce:result="HashResult">
                        <param name="password" expr="credential.password"/>
                    </invoke>
                    <transition event="done.invoke.hash" cond="_event.data.error === ''"
                                target="checking">
                        <assign location="credential.hash" expr="_event.data.hash"/>
                    </transition>
                    <transition event="done.invoke.hash" target="failed"/>
                    <transition event="error.execution" target="failed"/>
                </state>
                <state id="checking">
                    <invoke type="sce-host-password-verify" id="verify" sce:request="VerifyRequest"
                            sce:result="VerifyResult">
                        <param name="password" expr="credential.password"/>
                        <param name="hash" expr="credential.hash"/>
                    </invoke>
                    <transition event="done.invoke.verify" target="done">
                        <assign location="valid" expr="_event.data.valid"/>
                    </transition>
                    <transition event="error.execution" target="failed"/>
                </state>
                <final id="done"/>
                <final id="failed"/>
            </scxml>"#,
        );
        let text = format!("{}{}", written.text, written.flat);
        let read = "\\* The seam `password`, held for the host features it states as \
                    `host_password`: what its contract reads.";
        assert_eq!(text.matches(read).count(), 1, "{text}");
        for expected in [
            "!.host_password.functions.matches = @ \\cup {<<<<p.password, o.result.hash>>, \
             o.applied.a1>>}",
            "!.host_password.functions.matches = @ \\cup {<<<<p.password, p.hash>>, \
             o.applied.a1>>}",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let hashed = format!(
            "Variant({}, {})",
            tla_string(&event_tag("done.invoke.hash")),
            host_completion(
                "hashed",
                &["hashed", "invalid_argument", "busy", "unavailable"],
                &["hash"]
            )
        );
        assert!(text.contains(&hashed), "missing {hashed:?} in\n{text}");
    }

    /// docs/adr/0170, the amendment of 2026-12-09: a host-run invocation the
    /// model reads as the call of no standard seam is refused by name, with
    /// why, as one of a feature no standard seam states is; and one that reads
    /// a payload as a record (sce:payload) is the seam's call, refused by name
    /// where the exploration names no record of the schema (item 9). Turns
    /// red if `host_seam` stops refusing the feature or refuses the payload
    /// again, if `payload_reading` reads a payload with no record named, or
    /// if `whole_document` refuses either as a session.
    #[test]
    fn a_host_feature_no_standard_seam_reads_is_refused_by_name() {
        let found = refused(
            &static_fixture(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="verifying">
                    <sce:import kind="event-schema" src="sce:std/host/cose_verify1_request.scxml"
                                as="Verify1Request"/>
                    <sce:import kind="event-schema" src="sce:std/host/cose_verify1_result.scxml"
                                as="Verify1Result"/>
                    <sce:import kind="event-schema" src="sce:std/host/mac_verify_request.scxml"
                                as="MacVerifyRequest"/>
                    <sce:import kind="event-schema" src="sce:std/host/mac_verify_result.scxml"
                                as="MacVerifyResult"/>
                    <sce:import kind="event-schema" src="schema_cose_note.scxml" as="Note"/>
                    <datamodel>
                        <data id="cose" sce:type="bytes[cose_signed=4352]" expr="''"/>
                        <data id="message" sce:type="bytes[64]" expr="''"/>
                        <data id="tag" sce:type="bytes[32]" expr="''"/>
                    </datamodel>
                    <state id="verifying">
                        <invoke type="sce-host-cose-verify1" id="verify_note"
                                sce:request="Verify1Request" sce:result="Verify1Result"
                                sce:payload="Note">
                            <param name="trust_set" expr="'device'"/>
                            <param name="cose" expr="cose"/>
                            <param name="external_aad" expr="''"/>
                        </invoke>
                        <transition event="done.invoke.verify_note" target="checking"/>
                    </state>
                    <state id="checking">
                        <invoke type="sce-host-mac-verify" id="mac_verify"
                                sce:request="MacVerifyRequest" sce:result="MacVerifyResult">
                            <param name="key_id" expr="'device-a'"/>
                            <param name="message" expr="message"/>
                            <param name="tag" expr="tag"/>
                        </invoke>
                        <transition event="done.invoke.mac_verify" target="done"/>
                    </state>
                    <final id="done"/>
                </scxml>"#,
            ),
            Options::default(),
        );
        let payload = format!(
            "the <invoke> `verify_note` of state `verifying`: {}",
            Construct::PayloadRecords("Note".to_string())
        );
        assert!(
            found.contains(&payload),
            "missing {payload:?} in {found:#?}"
        );
        let unstated = format!(
            "state `checking`: {}",
            Construct::HostInvoke {
                invoke_type: "sce-host-mac-verify".to_string(),
                why: "no standard seam states the feature".to_string(),
            }
        );
        assert!(
            found.contains(&unstated),
            "missing {unstated:?} in {found:#?}"
        );
        assert!(
            !found
                .iter()
                .any(|refusal| refusal.ends_with(&Construct::Invoke.to_string())),
            "{found:#?}"
        );
    }

    /// A machine that verifies a signed note and reads its payload as the
    /// record `Note` (sce:payload, docs/SCE_HOST_FEATURES.md, section 10).
    const VERIFY_NOTE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="verifying">
        <sce:import kind="event-schema" src="sce:std/host/cose_verify1_request.scxml"
                    as="Verify1Request"/>
        <sce:import kind="event-schema" src="sce:std/host/cose_verify1_result.scxml"
                    as="Verify1Result"/>
        <sce:import kind="event-schema" src="schema_cose_note.scxml" as="Note"/>
        <datamodel>
            <data id="cose" sce:type="bytes[cose_signed=4352]" expr="''"/>
            <data id="note" sce:type="optional&lt;record:Note&gt;" expr="null"/>
        </datamodel>
        <state id="verifying">
            <invoke type="sce-host-cose-verify1" id="verify_note" sce:request="Verify1Request"
                    sce:result="Verify1Result" sce:payload="Note">
                <param name="trust_set" expr="'device'"/>
                <param name="cose" expr="cose"/>
                <param name="external_aad" expr="''"/>
            </invoke>
            <transition event="done.invoke.verify_note"
                        cond="_event.data.error === '' &amp;&amp; _event.data.valid" target="read">
                <assign location="note" expr="_event.data.payload"/>
            </transition>
            <transition event="done.invoke.verify_note" target="refused"/>
            <transition event="error.execution" target="refused"/>
        </state>
        <final id="read"/>
        <final id="refused"/>
    </scxml>"#;

    /// One note `VERIFY_NOTE` may read its payload as, named for `schema`.
    fn notes_named(schema: &str) -> [ExploredValues; 1] {
        [ExploredValues {
            name: schema.to_string(),
            values: vec![
                r#"{"serial": 7, "owner": "ana", "blob": {"hex": "0102"}, "active": true, "offset": 3}"#
                    .to_string(),
            ],
            line: None,
        }]
    }

    /// docs/adr/0170, the amendment of 2026-12-09, item 9: a verification
    /// that reads its payload as a record is the call of `verify1`, and what
    /// the payload's bytes read as is a function of them, held as a graph
    /// under `host_payload_Note`: an outcome that verified reads its bytes as
    /// no record or as a note the exploration names, agreeing with every
    /// reading the graph holds of the same bytes, and the graph then holds it
    /// too; an outcome that did not reads none. Bytes read as no record make
    /// the completion `not_a_record`, every other field at its zero. Turns red
    /// if the graph is not extended or not agreed with, if a reading is chosen
    /// where the bytes are not read, if the completion carries the bytes in
    /// place of the record, or if `not_a_record` is not the completion of
    /// bytes read as no record.
    #[test]
    fn a_payload_a_host_verifies_is_read_as_a_record_by_a_function_of_its_bytes() {
        let decoded = notes_named("Note");
        let written = write(
            &static_fixture(VERIFY_NOTE),
            "doc.scxml",
            Options {
                given: Given {
                    manifest: "exploration.scxml",
                    decoded: &decoded,
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", written.text, written.flat);
        let read = format!(
            "o.result.outcome = {} /\\ o.result.valid",
            tla_string("verified")
        );
        let failed = format!("({read}) /\\ o.decoded = Absent");
        let arms: Vec<String> = ["verified", "invalid_argument", "unknown_key", "unavailable"]
            .iter()
            .map(|variant| {
                let code = if *variant == "verified" { "" } else { *variant };
                format!(
                    "o.result.outcome = {} -> {}",
                    tla_string(variant),
                    static_terms::code_points(code)
                )
            })
            .collect();
        let completion = format!(
            "Variant({}, [error |-> IF {failed} THEN {} ELSE (CASE {}), valid |-> IF {failed} \
             THEN FALSE ELSE o.result.valid, key_id |-> IF {failed} THEN <<>> ELSE \
             o.result.key_id, payload |-> o.decoded])",
            tla_string(&event_tag("done.invoke.verify_note")),
            static_terms::code_points("not_a_record"),
            arms.join(" [] ")
        );
        let note = "{active: Bool, blob: Seq(Int), offset: Int, owner: Seq(Int), serial: Int}";
        for expected in [
            format!("host_payload_Note: Set(<<Seq(Int), Absent(UNIT) | Present({note})>>)"),
            "host_payload_Note: {{}}".to_string(),
            format!("decoded: Absent(UNIT) | Present({note})"),
            "decoded: {Absent, Present([".to_string(),
            format!(
                "({read}) => \\A q \\in sv.host_payload_Note : q[1] = o.result.payload => \
                 q[2] = o.decoded"
            ),
            format!("~({read}) => o.decoded = Absent"),
            format!(
                "!.host_payload_Note = IF {read} THEN @ \\cup {{<<o.result.payload, \
                 o.decoded>>}} ELSE @"
            ),
            completion,
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            written.tables.bounds.contains(
                &"the records a payload reads as `Note` the exploration names (1)".to_string()
            ),
            "{:?}",
            written.tables.bounds
        );
    }

    /// docs/adr/0170, the amendment of 2026-12-09, item 9: records named for
    /// a schema no invocation reads a payload as are a problem of the
    /// exploration, as values named for what the document does not hold
    /// are. Turns red if `unclaimed` lets them through.
    #[test]
    fn records_named_for_a_schema_no_payload_reads_as_are_a_problem() {
        let decoded = [notes_named("Note"), notes_named("Elsewhere")].concat();
        let found = write(
            &static_fixture(VERIFY_NOTE),
            "doc.scxml",
            Options {
                given: Given {
                    manifest: "exploration.scxml",
                    decoded: &decoded,
                    ..Given::default()
                },
                ..Options::default()
            },
        );
        match found {
            Err(FormalError::Declaration { problems, .. }) => assert_eq!(
                problems,
                [
                    "records are named for `Elsewhere`, which no host-run <invoke> of the \
                  document reads a payload as (sce:payload)"
                ]
            ),
            other => panic!("expected a problem of the exploration, got {other:?}"),
        }
    }

    /// docs/adr/0170, the amendment in order step 8, item 6: each refusal of a
    /// call of a seam says what it refuses and why. Turns red if one is
    /// written as another's, or loses its why.
    #[test]
    fn each_refusal_of_a_call_of_a_seam_names_its_construct() {
        assert_eq!(
            Construct::SeamAction.to_string(),
            "an <sce:action> of a statechart that imports a seam: a breach of the call ends \
             its block, which the block's one effect does not hold (docs/adr/0170, the \
             amendment in order step 8, item 6)"
        );
        assert_eq!(
            Construct::SeamCall("w".to_string()).to_string(),
            "a call of a seam whose contract the model cannot read: w (docs/adr/0170, the \
             amendment in order step 8, item 6)"
        );
        assert_eq!(
            Construct::Invoke.to_string(),
            "an <invoke> of a child session or of a peer: the model runs one session"
        );
        assert_eq!(
            Construct::HostInvoke {
                invoke_type: "sce-host-t".to_string(),
                why: "w".to_string(),
            }
            .to_string(),
            "a host-run <invoke> of `sce-host-t`, which the model reads as the call of no \
             standard seam: w (docs/adr/0170, the amendment of 2026-12-09)"
        );
        assert_eq!(
            Construct::PayloadRecords("Note".to_string()).to_string(),
            "a host-run <invoke> that reads a payload as the record `Note`, of which the \
             exploration names no record (<sce:decoded schema>, docs/adr/0170, the amendment \
             of 2026-12-09)"
        );
        assert_eq!(
            Construct::ObserverInvoke.to_string(),
            "an <invoke> of an observer, which is read by nothing but the properties and \
             invokes nothing"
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
            "DocExecute(block, data, event, conf, pending) == Unchanged(data)",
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
    /// if it gives a part of the value modules a value of its own, which the
    /// document's operators would read too, or the refinement it is checked by
    /// stops asking that the flat module agrees with the reference at every
    /// state.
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
        let parts: Vec<String> = PARTS
            .iter()
            .map(|part| format!("    {part} <- TRUE"))
            .collect();
        promise.push_str(&parts.join(",\n"));
        promise.push_str("\n\n");
        assert!(text.contains(&promise), "{text}");
        for part in VALUE_PARTS {
            assert!(!text.contains(&format!("{part} <- ")), "{part}: {text}");
        }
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
        // Every word TLA+ keeps, the ones of its proofs and the last of the
        // alphabet among them: SANY reads none as a name.
        for word in [
            "ACTIONS",
            "STATES",
            "USE",
            "VARIABLE",
            "VARIABLES",
            "WITH",
            "WITNESS",
        ] {
            assert!(!is_tla_identifier(word), "{word:?}");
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
        let tables = observer_tables(&model_of(BARE), "Obs1", &[], Carriage::Bare)
            .expect("the tables of an observer");
        for expected in [
            "Obs1States == {\"a\", \"pass\", \"fail\"}\n",
            "Obs1Kind == [s \\in Obs1States |->\n",
            "Obs1Transitions == <<\n",
            "Obs1Guard(cond, data, event, conf) == Holds(FALSE)\n",
            "Obs1Execute(block, data, event, conf, pending) == Unchanged(data)\n",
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
        let refused = observer_tables(&model_of(HISTORY), "Obs1", &[], Carriage::Bare)
            .expect_err("a send is refused");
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
            tables.blocks["states.s0.transitions[0]"].timers,
            vec![Timer::Delay {
                event: vec!["timeout".to_string()],
                id: None,
                delay: "2s".to_string()
            }]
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

    /// docs/adr/0115, D15: Appendix D with a clock is staged with the
    /// semantics, extends Appendix D, and puts beside its steps the clock,
    /// staged too, which reads of each step the sends it made with their
    /// delays, which Appendix D's RunBlock tells and its Kept forgets. Turns
    /// red if the timed module or the clock is not compiled in, the timed
    /// module stops reading the clock or the clock what a step made, or
    /// Appendix D stops telling it or keeps it in the variables.
    #[test]
    fn the_timed_module_reads_what_a_step_of_appendix_d_made() {
        let staged = |name: &str| {
            SEMANTICS_MODULES
                .iter()
                .find(|(module, _)| *module == name)
                .map(|(_, text)| *text)
                .unwrap_or_else(|| panic!("{name} is staged"))
        };
        let timed = staged("AppendixDTimed");
        for read in [
            "\nEXTENDS AppendixD\n",
            "\nClocked == INSTANCE Clock\n",
            "LeftAfter(r) == Clocked!TicksAfter(r.m.delayed, r.m.made)",
            "Tick == TickReady /\\ Clocked!Ticked /\\ UNCHANGED vars",
        ] {
            assert!(timed.contains(read), "AppendixDTimed lost {read:?}");
        }
        let clock = staged("Clock");
        for read in [
            "\nEXTENDS Effects\n",
            "TicksOf(t) == DelayIn(t, DelayUnit, Horizon)",
            "ELSE TicksOf(MadeDelay(made, n))]",
        ] {
            assert!(clock.contains(read), "Clock lost {read:?}");
        }
        let (_, semantics) = SEMANTICS_MODULES[0];
        for told in [
            "cut: Bool, made: Seq($made), inv: Set(Str)};",
            "!.made = @ \\o TimedMade(m.delayed, blockEffect.timers, m.armed)]",
            "Kept(m) == [m EXCEPT !.calls = <<>>, !.cut = FALSE, !.made = <<>>]",
        ] {
            assert!(semantics.contains(told), "AppendixD lost {told:?}");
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
        let path = format!(
            "{}/tests/fixtures/event_schema/statechart_native_action.scxml",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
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

    /// docs/adr/0156, D17: an argument of a host call is translated as an
    /// `<assign>`'s value is, so one that reads what the model holds is no
    /// refusal; a list, which no operation of the host takes, is refused by
    /// name where it is the argument, the `<data>` itself held; an argument
    /// that may be `null` has no type the call gives it, and is refused by
    /// name. Turns red if an argument the model holds is refused, a list is
    /// handed to the host or refused where it is declared, a `null` argument
    /// is written, or the call is refused as an element with no translation.
    #[test]
    fn an_argument_is_refused_by_what_it_reads() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="idle">
                <datamodel>
                    <data id="attempts" sce:type="uint32" expr="0"/>
                    <data id="label" sce:type="list&lt;uint8&gt;[8]"/>
                </datamodel>
                <state id="idle">
                    <transition event="show" type="internal">
                        <sce:action name="showLabel" effect="notice">
                            <sce:arg name="count" expr="attempts"/>
                            <sce:arg name="label" expr="label"/>
                        </sce:action>
                    </transition>
                    <transition event="clear" type="internal">
                        <sce:action name="showDay" effect="notice">
                            <sce:arg name="count" expr="attempts"/>
                            <sce:arg name="day" expr="null"/>
                        </sce:action>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "transition 0 of state `idle`: `label`: an argument that holds a list, which no \
             operation of the host takes"
                .to_string(),
            "transition 1 of state `idle`: `null`: an argument that may be `null`, whose type \
             no place of the call gives"
                .to_string(),
        ] {
            assert!(
                found.contains(&expected),
                "missing {expected:?} in {found:#?}"
            );
        }
        for misread in ["attempts", "<native_action>", "the <data> `label`"] {
            assert!(
                !found.iter().any(|refusal| refusal.contains(misread)),
                "{misread:?} in {found:#?}"
            );
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0055, over the fixture every lane runs:
    /// an argument of an optional kind is passed as the optional value it is,
    /// `Absent` or `Present` of its value, and the call's type names it so; a
    /// value stored where an optional value is held is `Present` of it, and
    /// `null` stored there is `Absent`. Turns red if an optional argument or
    /// `<data>` is refused, a stored value is written bare where the place
    /// holds it present, or the call's type loses the optional form.
    #[test]
    fn an_optional_argument_is_passed_as_the_optional_value_it_is() {
        let text = both(&static_file("static_host_call.scxml"));
        for expected in [
            "Call_showDue({day: Absent(UNIT) | Present(Int), urgent: Absent(UNIT) | \
             Present(Bool)})",
            "Variant(\"Call_showDue\", [day |-> DocThen",
            "Unchanged([data EXCEPT !.due = Present(7)])",
            "Unchanged([data EXCEPT !.urgent = Present(TRUE)])",
            "Unchanged([data EXCEPT !.due = Absent])",
            "EXCEPT !.urgent = Present(FALSE)])",
            "due |-> Absent, urgent |-> Absent",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// An input (docs/adr/0172, D1) and the turn's instant (D3) are declared
    /// only in a `sce-static` document, and each is what a model chooses as
    /// each turn opens (D6): an input of an integer kind with no declared
    /// range, of which the exploration names no value, and the instant, of
    /// which it names no moment, are each named at the input's `<data>` and
    /// at every read of either, the reads of the lease's `delayexpr` among
    /// them. The document is valid as a file is.
    /// Turns red if an input is refused as a `<data>` with no value, its read
    /// as a name the document does not declare, or `_x.now_ms` as a member of
    /// an object, and if `_x.now_ms` is read as the turn's instant in a
    /// document whose data model has no such instant.
    /// (The instant read where moments are named:
    /// [`the_turns_instant_is_chosen_from_the_moments_the_exploration_names`].)
    #[test]
    fn an_input_and_the_turns_instant_are_named_where_the_model_refuses_them() {
        let found = refused(&static_file("static_lease.scxml"), Options::default());
        for expected in [
            format!("the <data> `heard_ms`: a <data> with {INPUT}"),
            format!(
                "transition 0 of state `open`: `_x.now_ms < heard_ms + lease_ms`: `_x.now_ms` \
                 is {INSTANT}"
            ),
            format!("transition 1 of state `open`: `_x.now_ms`: `_x.now_ms` is {INSTANT}"),
            format!("transition 2 of state `open`: `heard_ms`: `heard_ms` is an input, {INPUT}"),
            format!(
                "the <onentry> of state `open`: `(heard_ms + lease_ms - _x.now_ms)`: `heard_ms` \
                 is an input, {INPUT}"
            ),
        ] {
            assert!(
                found.contains(&expected),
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
        let refused = observer_tables(&model_of(HOST_CALLS), "Obs1", &[], Carriage::Bare)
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
    /// the flat module declares (the document's module declares none), one
    /// its assumptions module declares and types (docs/adr/0156, D4), or one
    /// a value module declares; and the flat module declares Appendix D's
    /// variables but the configuration and the history values, which it
    /// defines from its own.
    /// Turns red if a constant is added to the semantics and no module of a
    /// document gives it (`ExitOneByOne` out of `PARTS`), a table is dropped
    /// from `TABLES`, a constant a run gives leaves the assumptions module,
    /// or a variable of the semantics is neither declared nor defined.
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
        let in_flat: BTreeSet<String> = ["Root", "Outside"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert_eq!(declared_in(&model.flat, "CONSTANTS"), in_flat);
        let mut assumed: BTreeSet<String> = ["MaxOutside", "ArriveSettled"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assumed.extend(PARTS.iter().map(|part| part.to_string()));
        assert_eq!(declared_in(&model.assumptions, "CONSTANTS"), assumed);
        assert!(
            model.assumptions.contains(
                "CONSTANTS\n    \\* @type: Int;\n    QueueCapacity,\n    \\* @type: Int;\n    \
                 DelayedCapacity\n"
            ),
            "{}",
            model.assumptions
        );
        assert_eq!(model.assumptions_module(), "docAssumptions");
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
            flat.contains("\nEXTENDS DocumentTables, Effects, docAssumptions\n"),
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
        let observer = observer_tables(&model_of(BARE), "Obs1", &[], Carriage::Bare)
            .expect("the tables of an observer");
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

    /// docs/adr/0115, D15, "Labelled by the alias": every fold of the
    /// semantics gives its step the value of the folds before it once, so
    /// where TLC keeps no value it evaluates (under a prime) a fold of n
    /// passes whose step reads its accumulator k times costs no k^n. The
    /// folds Iteration.tla gives, `FoldUpTo` and `FoldSeqLeft` (Apalache's
    /// `Repeat` and `ApaFoldSeqLeft` to a checker), are called by their own
    /// names only in Values.tla's `RepeatStrict` and `FoldSeqLeftStrict`,
    /// whose step names its accumulator once and gives the step it wraps the
    /// value as `@`; and in DocumentTables.tla's `StructureOf`, which a
    /// module of a document defines its structure by, a constant TLC
    /// evaluates once before it explores and never under a prime. Iteration
    /// itself, which defines them, is where Apalache's are called. The step
    /// is an operator a `LET` defines with the type of a record of one field,
    /// never a `LAMBDA`: Apalache's type checker types a definition by
    /// itself, and nothing in the step but its annotation says whether what
    /// `EXCEPT` replaces a field of is a record or a function, so without it
    /// every run of Apalache over the semantics ends with status 120
    /// (`Annotation required`). Turns red if a fold of the semantics calls one
    /// directly anywhere else, if a strict fold's step reads its accumulator a
    /// second time, or if the step is a `LAMBDA` or its `LET` carries no
    /// annotation that types the accumulator as that record.
    #[test]
    fn every_fold_step_reads_its_accumulator_once() {
        let raw = regex::Regex::new(
            r"(?:^|[^A-Za-z0-9_])(?:Repeat|ApaFoldSeqLeft|FoldUpTo|FoldSeqLeft)\(",
        )
        .expect("a pattern");
        let top = regex::Regex::new(
            r"(?m)^([A-Za-z_][A-Za-z0-9_]*)\s*(?:\((?:[^()]|\([^()]*\))*\))?\s*==",
        )
        .expect("a pattern");
        let step =
            regex::Regex::new(r"LET\s+([A-Za-z_][A-Za-z0-9_]*)\(\s*([A-Za-z_][A-Za-z0-9_]*)\s*,")
                .expect("a pattern");
        let allowed = [
            ("Values", "RepeatStrict"),
            ("Values", "FoldSeqLeftStrict"),
            ("DocumentTables", "StructureOf"),
        ];
        let mut seen: BTreeSet<(&str, String)> = BTreeSet::new();
        for (module, text) in SEMANTICS_MODULES {
            if module == iteration::MODULE {
                continue;
            }
            let code = code_of_module(text);
            let tops: Vec<(usize, String)> = top
                .captures_iter(&code)
                .map(|found| (found.get(0).expect("a match").start(), found[1].to_string()))
                .collect();
            for call in raw.find_iter(&code) {
                let within = tops
                    .iter()
                    .rev()
                    .find(|(at, _)| *at <= call.start())
                    .map(|(_, name)| name.clone())
                    .unwrap_or_default();
                assert!(
                    allowed.contains(&(module, within.as_str())),
                    "{module}.tla calls {:?} in {within}, not through Values.tla's strict folds",
                    call.as_str()
                );
                seen.insert((module, within));
            }
        }
        let expected: BTreeSet<(&str, String)> = allowed
            .iter()
            .map(|(module, name)| (*module, name.to_string()))
            .collect();
        assert_eq!(seen, expected);
        let (_, values) = SEMANTICS_MODULES
            .iter()
            .find(|(module, _)| *module == "Values")
            .expect("Values.tla");
        let code = code_of_module(values);
        // The text of the definition of `strict` in `text`, from its name to
        // the next definition of the module.
        let definition_in = |text: &str, strict: &str| -> String {
            let start = text
                .find(&format!("\n{strict}("))
                .unwrap_or_else(|| panic!("{strict} in Values.tla"));
            let rest = &text[start + 1..];
            let end = top
                .find_iter(rest)
                .nth(1)
                .map_or(rest.len(), |next| next.start());
            rest[..end].to_string()
        };
        for (strict, fold, passed) in [
            ("RepeatStrict", "FoldUpTo", "Int"),
            ("FoldSeqLeftStrict", "FoldSeqLeft", "b"),
        ] {
            let definition = definition_in(&code, strict);
            assert!(!definition.contains("LAMBDA"), "{definition}");
            let found = step.captures(&definition).expect("a step of its own");
            let (name, held) = (&found[1], &found[2]);
            let named = regex::Regex::new(&format!(r"\b{held}\b"))
                .expect("a pattern")
                .find_iter(&definition)
                .count();
            assert_eq!(
                named, 2,
                "{strict} names {held} once past the parameters of {name}:\n{definition}"
            );
            assert!(
                definition.contains(&format!("[{held} EXCEPT !.value = StrictStep(@, ")),
                "{definition}"
            );
            assert!(
                definition.contains(&format!("IN {fold}({name}, ")),
                "{strict} folds by {name}:\n{definition}"
            );
            let annotated = definition_in(values, strict);
            let typed = format!(
                "LET \\* @type: ({{value: a}}, {passed}) => {{value: a}};\n        {name}({held}, "
            );
            assert!(
                annotated.contains(&typed),
                "{strict}'s step {name} is typed as a record of one field:\n{annotated}"
            );
        }
    }

    /// docs/adr/0115, D15, "Labelled by the alias": a block is a chain of
    /// Effects.tla's `Then`, one a statement, so `Then` reads the effect of
    /// the statements before it once, by the record `thenHeld` whose `@` it
    /// gives `ThenRead`, which runs the statement once and gives its effect
    /// as a value as well, by `thenRan`. Turns red if `Then` names its effect
    /// a second time, `ThenRead` runs the statement in more than one place, or
    /// either record is written where `EXCEPT` reads it.
    #[test]
    fn a_block_reads_the_effect_before_each_statement_once() {
        let top = regex::Regex::new(
            r"(?m)^([A-Za-z_][A-Za-z0-9_]*)\s*(?:\((?:[^()]|\([^()]*\))*\))?\s*==",
        )
        .expect("a pattern");
        let (_, effects) = SEMANTICS_MODULES
            .iter()
            .find(|(module, _)| *module == "Effects")
            .expect("Effects.tla");
        let code = code_of_module(effects);
        let definition = |name: &str| -> String {
            let start = code
                .find(&format!("\n{name}("))
                .unwrap_or_else(|| panic!("{name} in Effects.tla"));
            let rest = &code[start + 1..];
            let end = top
                .find_iter(rest)
                .nth(1)
                .map_or(rest.len(), |next| next.start());
            rest[..end].to_string()
        };
        let then = definition("Then");
        let named = regex::Regex::new(r"\be\b")
            .expect("a pattern")
            .find_iter(&then)
            .count();
        assert_eq!(named, 2, "{then}");
        assert!(then.contains("LET thenHeld == [value |-> e]\n"), "{then}");
        assert!(
            then.contains("IN [thenHeld EXCEPT !.value = ThenRead(@, S)].value"),
            "{then}"
        );
        let read = definition("ThenRead");
        assert_eq!(read.matches("S(").count(), 2, "{read}");
        assert!(
            read.contains("LET thenRan == [value |-> S(e.data)]\n"),
            "{read}"
        );
        assert!(
            read.contains("IN [thenRan EXCEPT !.value = ComposedEffect(e, @)].value"),
            "{read}"
        );
    }

    /// docs/adr/0115, D15, "Labelled by the alias": the checkers read `@` two
    /// ways. TLC binds it to the value; Apalache writes it out, once for each
    /// `@`, as the field of what `EXCEPT` is applied to, so a record or a
    /// call written there is evaluated again at each, and in a chain of `n`
    /// statements `k^n` times. What an `EXCEPT` that reads `@` is applied to
    /// is therefore a name in every module of the semantics: a variable, a
    /// parameter, or a `LET` with no parameter, which Apalache evaluates once.
    /// Turns red if one is applied to anything else, as Effects.tla's `Then`
    /// was while Apalache's runs of StaticHostCall ended out of memory.
    #[test]
    fn an_except_that_reads_its_old_value_is_applied_to_a_name() {
        let mut read = 0;
        for (module, text) in SEMANTICS_MODULES {
            let code = code_of_module(text);
            for (at, word) in code.match_indices("EXCEPT") {
                // What the brackets of this EXCEPT hold after the word, the
                // brackets within them balanced.
                let mut depth = 1_usize;
                let after: String = code[at + word.len()..]
                    .chars()
                    .take_while(|c| {
                        match c {
                            '[' => depth += 1,
                            ']' => depth -= 1,
                            _ => {}
                        }
                        depth > 0
                    })
                    .collect();
                if !after.contains('@') {
                    continue;
                }
                read += 1;
                let before = code[..at].trim_end();
                let applied_to_a_name = before
                    .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    .ends_with('[')
                    && !before.ends_with('[');
                let line = before.rsplit('\n').next().unwrap_or_default();
                assert!(
                    applied_to_a_name,
                    "{module}.tla reads @ of what it writes out, {line} EXCEPT{after}"
                );
            }
        }
        assert!(read > 0, "no EXCEPT of the semantics reads @");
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

    /// docs/adr/0115, D15: a document's timed module extends its module and
    /// puts beside the flat module's steps the clock the semantics stages, by
    /// an instance. Turns red if the timed module stops extending the module,
    /// stops reading the clock by an instance, composes over an operator the
    /// flat module or the module does not define for every document, reads
    /// of the clock an operator Clock.tla does not define, leaves the calls a
    /// macrostep left to make out of its steps or its fairness, enables a
    /// send to the internal queue other than as the flat module's DueReady,
    /// or owes the clock its ticks or a send its coming due only while
    /// nothing takes their turn away (docs/adr/0115, the amendment of
    /// 2026-12-11).
    #[test]
    fn a_timed_module_puts_the_clock_beside_the_flat_modules_steps() {
        let model = modelled(BARE);
        let timed = &model.timed;
        assert_eq!(model.timed_module(), "docTimed");
        assert!(timed.starts_with("---- MODULE docTimed ----\n"), "{timed}");
        assert!(timed.contains("\nEXTENDS doc\n"), "{timed}");
        assert!(timed.contains("\nDocClock == INSTANCE Clock\n"), "{timed}");
        assert!(timed.ends_with("\n====\n"), "{timed}");
        let flat = definitions_of(&code_of_module(&model.flat));
        for composed in [
            "vars",
            "Init",
            "Start",
            "Macrostep",
            "External",
            "Stop",
            "Step",
            "Due",
            "DueReady",
            "Call",
            "CanInvoke",
            "Arrive",
            "Complete",
            "Completes",
            "CanComplete",
            "Settled",
            "StepEnabled",
            "CanStart",
            "CanEventless",
            "CanInternal",
            "CanExternal",
            "CanStop",
            "StartResult",
            "EventlessResult",
            "ExternalResult",
            "StopResult",
            "DelayedAt",
            "DelayedSeq",
        ] {
            assert!(
                flat.iter().any(|name| name == composed),
                "{composed} is no definition of\n{}",
                model.flat
            );
        }
        let own = definitions_of(&code_of_module(&model.text));
        assert!(own.iter().any(|name| name == "Refines"), "{}", model.text);
        assert!(
            timed.contains("\nTimedRefines == Refines /\\ UntimedFair\n"),
            "{timed}"
        );
        // The calls a macrostep left to make are made with the clock beside
        // them, owed their fairness in both specifications, and a send to the
        // internal queue is enabled only as the flat module's DueReady says.
        for owed in [
            "\nTimedCall == Call /\\ UNCHANGED left\n",
            "\n    \\/ TimedStep\n    \\/ TimedCall\n",
            "\nCallFair == []<>(~CanInvoke) \\/ []<><<TimedCall>>_timedVars\n",
            "\nTimedLiveSpec == TimedSpec /\\ InterpreterFair /\\ CallFair /\\ CompleteFair /\\ TickFair /\\ \
             DueFair\n",
            "\n    /\\ []<>(~CanInvoke) \\/ []<><<Call>>_vars\n    \
             /\\ []<>(~CanComplete) \\/ []<><<Completes>>_vars\n    /\\ SendsComeDue\n",
            // docs/adr/0243, D1: a completion held comes with the clock beside
            // it, and is owed its coming in both specifications.
            "\nTimedComplete == Completes /\\ UNCHANGED left\n",
            "\n    \\/ \\E e \\in Outside : TimedArrive(e)\n    \\/ TimedComplete\n    \\/ Tick\n",
            "\nCompleteFair == []<>(~CanComplete) \\/ []<><<TimedComplete>>_timedVars\n",
            "\nDueEnabled(n) == \\E i \\in 1..DelayedCapacity : DueReady(i) /\\ MarkAt(i) = n\n",
            // docs/adr/0115, the amendment of 2026-12-11: the clock is owed
            // its ticks and each send its coming due though the steps between
            // take their turn away each time it comes.
            "\nMarkHeld(n) == \\E i \\in 1..DelayedCapacity : i <= delayed.len /\\ MarkAt(i) = n\n",
            "\nTickFair == <>[](~TickReady) \\/ []<><<Tick>>_timedVars\n",
            "\nDueFair == \\A n \\in Marks : []<>(~MarkHeld(n)) \\/ <>[](~DueNowEnabled(n))\n",
            "\nSendsComeDue == \\A n \\in Marks : []<>(~MarkHeld(n)) \\/ <>[](~DueEnabled(n))\n",
        ] {
            assert!(timed.contains(owed), "missing {owed:?} in\n{timed}");
        }
        let (_, clock) = SEMANTICS_MODULES
            .iter()
            .find(|(module, _)| *module == "Clock")
            .expect("the clock is staged");
        let defined = definitions_of(&code_of_module(clock));
        let read = regex::Regex::new(r"DocClock!([A-Za-z_][A-Za-z0-9_]*)").expect("a pattern");
        let reads: Vec<String> = read
            .captures_iter(timed)
            .map(|found| found[1].to_string())
            .collect();
        assert!(reads.len() > 10, "{timed}");
        for name in &reads {
            assert!(
                defined.contains(name),
                "the timed module reads DocClock!{name}, which Clock.tla does not define"
            );
        }
    }

    /// A document's timed module extends its module, so a name it defines
    /// that the module, the flat module or a module they extend defines too
    /// is refused by TLC, and by Apalache once it flattens them. It reads the
    /// clock and never Appendix D with a clock, so it takes that module's
    /// names for the same steps. Turns red if a definition of the timed
    /// module takes a name of the flat module, of the module, or of the
    /// modules of the semantics the flat module extends, or two of its own
    /// share one; of a model that holds no instant and of one that holds it,
    /// whose timed module defines the clock the instant is read on.
    #[test]
    fn every_definition_of_a_timed_module_has_a_name_of_its_own() {
        for model in [modelled(BARE), instant_delays_model()] {
            timed_definitions_are_its_own(&model);
        }
    }

    fn timed_definitions_are_its_own(model: &DocumentModel) {
        let timed = definitions_of(&code_of_module(&model.timed));
        let mut seen = BTreeSet::new();
        let twice: Vec<&String> = timed.iter().filter(|name| !seen.insert(*name)).collect();
        assert!(twice.is_empty(), "{twice:?} in\n{}", model.timed);
        let extended = ["DocumentTables", "Values", "Checked", "Map", "Effects"];
        let taken: BTreeSet<String> = definitions_of(&code_of_module(&model.flat))
            .into_iter()
            .chain(definitions_of(&code_of_module(&model.text)))
            .chain(
                SEMANTICS_MODULES
                    .iter()
                    .filter(|(module, _)| extended.contains(module))
                    .flat_map(|(_, module)| definitions_of(&code_of_module(module))),
            )
            .collect();
        let shared: Vec<&String> = timed.iter().filter(|name| taken.contains(*name)).collect();
        assert!(shared.is_empty(), "{shared:?} in\n{}", model.timed);
    }

    /// `text` parsed as a file of the directory `dir` (of the test fixtures)
    /// would be, its imports read from there, and analysed.
    fn fixture_text(dir: &str, text: &str) -> SCXMLModel {
        let path = fixture_path(dir);
        let mut model = SCXMLParser::new()
            .parse_file_text(text, &path)
            .expect("the document is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        model
    }

    /// Turns red unless `text`, read as a file of the fixtures of the static
    /// data model, is refused where it is read for declaring the variable
    /// `id`, a name SCXML keeps for the system variables of a session and
    /// the model for fields of its own (docs/adr/0213).
    fn assert_refused_as_no_variable(text: &str, id: &str) {
        let path = fixture_path("static_datamodel");
        let found = SCXMLParser::new().parse_file_text(text, &path);
        let refused = match &found {
            Err(located) => match &located.error {
                ForgeError::Validation(why) => matches!(
                    why.as_ref(),
                    crate::forge::error::ValidationError::MalformedCodeIdentifier {
                        element,
                        value,
                        expected,
                        ..
                    } if element == "data"
                        && value == id
                        && *expected == crate::scxml_identifier::VARIABLE_IDENTIFIER
                ),
                _ => false,
            },
            Ok(_) => false,
        };
        assert!(
            refused,
            "the <data> `{id}` is not refused as no variable: {found:?}"
        );
    }

    /// `text` among the fixtures of the static data model.
    fn static_fixture(text: &str) -> SCXMLModel {
        fixture_text("static_datamodel", text)
    }

    /// The fixture `name` of the static data model, read whole.
    fn static_file(name: &str) -> SCXMLModel {
        let path = format!(
            "{}/tests/fixtures/static_datamodel/{name}",
            crate::PACKAGE_DIR
        );
        let mut model = SCXMLParser::new()
            .parse_file(&path)
            .expect("the fixture is valid as a file is");
        crate::analyzer::analyze(&mut model, &path);
        model
    }

    /// The refusals of `model`, which has no model.
    fn refused(model: &SCXMLModel, options: Options<'_>) -> Vec<String> {
        match write(model, "doc.scxml", options) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        }
    }

    /// The text of both modules of `model`'s model, the document's first.
    fn both(model: &SCXMLModel) -> String {
        let written = write(model, "doc.scxml", Options::default()).expect("a model");
        format!("{}{}", written.text, written.flat)
    }

    /// What D17 says of a kind the model holds no form of yet.
    fn no_form(kind: &str) -> String {
        format!("a <data> with {kind}, whose form (docs/adr/0156, D17) no translation writes yet")
    }

    /// The effect of adding 3 to the `level` of [`STATIC_LEVEL`], raising
    /// `errors` where it fails.
    fn level_raised(errors: &str) -> String {
        stepped(
            "DocGot2",
            "Int",
            "Unchanged([data EXCEPT !.level = DocGot2])",
            |step| format!("Computed(data, Add(\"uint8\", data.level, 3), {step}, {errors})"),
        )
    }

    const STATIC_LEVEL: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="waiting">
        <datamodel>
            <data id="level" sce:type="uint8" expr="250"/>
            <data id="ready" sce:type="bool" expr="false"/>
        </datamodel>
        <state id="waiting">
            <transition event="up" type="internal">
                <assign location="level" expr="level + 3"/>
            </transition>
            <transition event="probe" cond="level + 10 &gt; 0" target="probed"/>
            <transition event="arm" type="internal">
                <assign location="ready" expr="true"/>
                <send event="tick" delay="1s"/>
            </transition>
            <transition event="error.execution" type="internal"/>
        </state>
        <final id="probed"/>
    </scxml>"#;

    /// docs/adr/0156, D17: a `sce-static` document has its model. Each
    /// `<data>` holds its kind's start value in `DocData0` and is bound by the
    /// block `DocBindData` names, which the flat module runs as the session
    /// starts, each `<data>` alone; an integer operation is checked at the
    /// width it is typed at, a statement that fails ends its block raising
    /// error.execution, a condition that fails is `Tested` false, and a
    /// delayed send is a `SentLater` composed after the statement before it.
    /// Turns red if the data model is refused whole, an addition is written
    /// unchecked or at another width, a statement or a condition that can
    /// fail is written as one that cannot, the bind block is not run at the
    /// start (`document_flat::Flat::start`), or a kind's type or predicate
    /// changes.
    #[test]
    fn a_sce_static_document_has_its_model() {
        let model = modelled(STATIC_LEVEL);
        let text = format!("{}{}", model.text, model.flat);
        let errors = r#"<<Variant("Ev_error_2eexecution", UNIT)>>"#;
        for expected in [
            "DocData0 == [level |-> 0, ready |-> FALSE]".to_string(),
            "DocBindData == \"datamodel\"".to_string(),
            format!(
                "block = \"datamodel\" -> {}",
                stepped(
                    "DocThen1",
                    "$data",
                    "Unchanged([DocThen1 EXCEPT !.ready = FALSE])",
                    |step| format!(
                        "Then([Unchanged([data EXCEPT !.level = 250]) EXCEPT !.ended = FALSE], \
                         {step})"
                    ),
                )
            ),
            format!(
                "block = \"states.waiting.transitions[0]\" -> {}",
                level_raised(errors)
            ),
            format!(
                "cond = \"level + 10 > 0\" -> Tested((LET DocAnswer3 == Add(\"uint8\", \
                 data.level, 10) IN IF IsOk(DocAnswer3) THEN Ok((ValueOf(DocAnswer3) > 0)) \
                 ELSE IF IsFail(DocAnswer3) THEN Fail(FailureOf(DocAnswer3)) ELSE Beyond), \
                 {errors})"
            ),
            format!(
                "block = \"states.waiting.transitions[2]\" -> {}",
                stepped(
                    "DocThen4",
                    "$data",
                    "SentLater(DocThen4, Variant(\"Ev_tick\", UNIT), Absent, <<49, 115>>)",
                    |step| format!("Then(Unchanged([data EXCEPT !.ready = TRUE]), {step})"),
                )
            ),
            "@typeAlias: data = {level: Int, ready: Bool};".to_string(),
            "DocDataOK(d) == InWidth(\"uint8\", d.level) /\\ d.ready \\in BOOLEAN".to_string(),
            "st_bound == RunBlock(\"datamodel\", st_b)".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert_eq!(
            model.tables.typed,
            Some(vec![
                (
                    "level".to_string(),
                    Held::Integer(Width {
                        signed: false,
                        bits: 8
                    })
                ),
                ("ready".to_string(), Held::Boolean),
            ])
        );
        assert_eq!(model.tables.bind.as_deref(), Some(BIND_BLOCK));
        assert!(model.tables.blocks.is_empty() && model.tables.guards.is_empty());
    }

    /// A statement or a condition that fails raises error.execution only where
    /// the document's events hold it (Effects.tla's `Failed`), as every lane
    /// raises it only then (`internal_queue_bound`'s `raises_execution`), and
    /// nothing where they do not. A transition on the event puts it among
    /// them, and so does a `<send>`, whose failure every lane raises it for
    /// whether or not a transition takes it. Turns red if the event is raised
    /// by a document whose events never hold it, or not raised by one whose
    /// `<send>` puts it among them (`Writer::errors`).
    #[test]
    fn a_failure_raises_error_execution_only_where_the_document_declares_it() {
        let untaken = STATIC_LEVEL.replace(
            r#"<transition event="error.execution" type="internal"/>"#,
            "",
        );
        let raised = written(&untaken, Options::default());
        assert!(
            raised.contains(&level_raised("<<Variant(\"Ev_error_2eexecution\", UNIT)>>")),
            "{raised}"
        );
        let undeclared = untaken.replace(r#"<send event="tick" delay="1s"/>"#, "");
        let text = written(&undeclared, Options::default());
        assert!(text.contains(&level_raised("<<>>")), "{text}");
        assert!(!text.contains("Ev_error_2eexecution"), "{text}");
    }

    /// docs/adr/0156, D17: `In()` reads the configuration at the moment it is
    /// read, in a condition and in executable content alike, and `<if>` with
    /// its `<else>` is one `Branched`. Turns red if `In()` in executable
    /// content is refused, or read as another state's flag.
    #[test]
    fn in_reads_the_configuration_in_a_condition_and_in_executable_content() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="run">
                <datamodel><data id="n" sce:type="uint8" expr="0"/></datamodel>
                <parallel id="run">
                    <state id="a">
                        <transition event="go" cond="In('b')" type="internal">
                            <if cond="In('b')">
                                <assign location="n" expr="1"/>
                            <else/>
                                <assign location="n" expr="2"/>
                            </if>
                        </transition>
                    </state>
                    <state id="b"/>
                </parallel>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "cond = \"In('b')\" -> Holds(conf.s_b)",
            " DocThen1Step(DocThen1) == Unchanged([DocThen1 EXCEPT !.n = 1]) ",
            " DocThen2Step(DocThen2) == Unchanged([DocThen2 EXCEPT !.n = 2]) IN \
             Branched(data, Ok(conf.s_b), DocThen1Step, DocThen2Step, <<>>))",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// A document whose event `calendar.member` carries the record its
    /// imported schema declares (`node`, a uint64, then `role`, a uint8).
    const MEMBER: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <sce:import kind="event-schema" src="event_member.scxml" as="Member"/>
        <datamodel>
            <data id="last" sce:type="uint64" expr="0"/>
            <data id="role" sce:type="uint8" expr="0"/>
        </datamodel>
        <state id="a">
            <transition event="calendar.member" cond="_event.data.role &gt; 1" type="internal">
                <assign location="last" expr="_event.data.node"/>
            </transition>
            <transition event="give" type="internal">
                <send event="calendar.member" target="#_internal" namelist="role">
                    <param name="node" expr="last + 1"/>
                </send>
            </transition>
        </state>
    </scxml>"##;

    /// docs/adr/0156, D17: a `<send>` to `#_internal` with a `<param>` and a
    /// `namelist` carries the record of its event's schema, each field the
    /// value of the pair of its name in the schema's order, and a condition
    /// and a block on that event read the record it carries, a field held at
    /// its width stored with no check. A `<param>` that fails raises
    /// error.execution, as every lane raises it for a `<send>` whose argument
    /// fails. Turns red if a `<param>`, a `namelist` or `#_internal` is
    /// refused, a field leaves the schema's order or loses its checked
    /// computation, a failure of it raises nothing, an event's type drops its
    /// data, `_event.data` is read as another event's, or a field of the
    /// place's width is stored as if it could fail (`fitted`).
    #[test]
    fn a_send_carries_its_data_and_a_transition_reads_it() {
        let text = both(&static_fixture(MEMBER));
        let record = r#"VariantGetOrElse("Ev_calendar_2emember", event, [node |-> 0, role |-> 0])"#;
        for expected in [
            format!(
                "cond = \"_event.data.role > 1 on calendar.member\" -> Holds(({record}.role > 1))"
            ),
            format!(
                "block = \"states.a.transitions[0]\" -> Unchanged([data EXCEPT !.last = \
                 {record}.node])"
            ),
            format!(
                "block = \"states.a.transitions[1]\" -> {}",
                stepped(
                    "DocGot3",
                    "$event",
                    "Raised(data, DocGot3)",
                    |step| format!(
                        "Computed(data, (LET DocAnswer2 == Add(\"uint64\", data.last, 1) IN IF \
                     IsOk(DocAnswer2) THEN Ok(Variant(\"Ev_calendar_2emember\", [node |-> \
                     ValueOf(DocAnswer2), role |-> data.role])) ELSE IF IsFail(DocAnswer2) THEN \
                     Fail(FailureOf(DocAnswer2)) ELSE Beyond), {step}, \
                     <<Variant(\"Ev_error_2eexecution\", UNIT)>>)"
                    )
                )
            ),
            "Ev_calendar_2emember({node: Int, role: Int})".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// The document's part of the type invariant of its flat module
    /// (docs/adr/0156, D4): an event is one of its table of names, an event
    /// that carries a record carries its schema's fields at their kinds, a
    /// datamodel outside sce-static holds each <data> at its type, and a call
    /// is one the document makes. Turns red if an event is typed by another
    /// table than its names, a payload's fields go unchecked, a <data> goes
    /// untyped, or a call is typed as one the document does not make.
    #[test]
    fn the_tables_type_each_event_datum_and_call() {
        let parallel = modelled(PARALLEL).flat;
        for expected in [
            "\\* @type: $event => Bool;\nDocEventOK(e) == VariantTag(e) \\in DocEventTags\n",
            "\\* @type: $data => Bool;\nDocDataOK(d) == d.n \\in Int /\\ d.ok \\in BOOLEAN\n",
            "\\* The document makes no call of the host.\n\\* @type: $call => Bool;\n\
             DocCallOK(c) == FALSE\n",
        ] {
            assert!(
                parallel.contains(expected),
                "missing {expected:?} in\n{parallel}"
            );
        }
        assert!(
            modelled(BARE).flat.contains("\nDocDataOK(d) == TRUE\n"),
            "a document of no <data>"
        );
        let calls = modelled(HOST_CALLS).flat;
        assert!(
            calls.contains(
                "\nDocCallOK(c) == VariantTag(c) \\in {\"Call_arrive\", \"Call_close\", \
                 \"Call_mark\", \"Call_note\", \"Call_open\"}\n"
            ),
            "{calls}"
        );
        let member = both(&static_fixture(MEMBER));
        assert!(
            member.contains(
                "DocEventOK(e) == VariantTag(e) \\in DocEventTags /\\ (VariantTag(e) = \
                 \"Ev_calendar_2emember\" => (InWidth(\"uint64\", \
                 VariantGetUnsafe(\"Ev_calendar_2emember\", e).node) /\\ InWidth(\"uint8\", \
                 VariantGetUnsafe(\"Ev_calendar_2emember\", e).role)))\n"
            ),
            "{member}"
        );
        assert_eq!(member.matches("\nDocDataOK(d) ==").count(), 1, "{member}");
    }

    /// docs/adr/0156, D17's table: an event made with no value for a field its
    /// schema declares (a `<raise>`, which carries none, or a `<send>` that
    /// names no pair of the field) is `Construct::UnsetField`, and a pair no
    /// field of a schema takes, or any pair of an event of no schema, is
    /// refused as a part of the `<send>`. The parser refuses some of these
    /// shapes first, so they are made here on a parsed document. Turns red if
    /// one is written as an event that carries less or more than its schema.
    #[test]
    fn an_event_made_without_its_schemas_fields_is_refused_by_name() {
        let mut model = static_fixture(MEMBER);
        let pair = |name: &str, expr: &str| crate::model::Param {
            name: name.to_string(),
            expr: expr.to_string(),
            ..crate::model::Param::default()
        };
        let send = |event: &str, namelist: &str, params: Vec<crate::model::Param>| Action {
            action_type: "send".to_string(),
            event: event.to_string(),
            target: INTERNAL_TARGET.to_string(),
            namelist: namelist.to_string(),
            params,
            ..Action::default()
        };
        let made = vec![
            Action {
                action_type: "raise".to_string(),
                event: "calendar.member".to_string(),
                ..Action::default()
            },
            send("calendar.member", "role", Vec::new()),
            send(
                "calendar.member",
                "role",
                vec![pair("node", "last"), pair("x", "1")],
            ),
            send("plain", "", vec![pair("y", "1")]),
        ];
        model.states.get_mut("a").expect("the state a").transitions[1]
            .actions
            .extend(made);
        let found = refused(&model, Options::default());
        let unset = format!(
            "transition 1 of state `a`: {}",
            Construct::UnsetField("calendar.member".to_string())
        );
        let unnamed = format!(
            "transition 1 of state `a`: {}",
            Construct::Send(NO_SCHEMA_FIELD)
        );
        let count = |expected: &str| found.iter().filter(|refusal| *refusal == expected).count();
        assert_eq!((count(&unset), count(&unnamed)), (2, 2), "{found:#?}");
        assert_eq!(found.len(), 4, "{found:#?}");
    }

    /// A desk that asks a ledger to reserve a seat and hands the ledger's
    /// answer on to a clerk, whole: the shape of
    /// `tests/fixtures/formal_properties/sends_desk.scxml`, whose schemas it
    /// imports.
    const DESK: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <sce:import kind="event-schema" src="sends_request.scxml" as="Request"/>
        <sce:import kind="event-schema" src="sends_reserve.scxml" as="Reserve"/>
        <sce:import kind="event-schema" src="sends_reserved.scxml" as="Reserved"/>
        <sce:import kind="event-schema" src="sends_answer.scxml" as="Answer"/>
        <datamodel>
            <data id="seat" sce:type="uint8" expr="0"/>
        </datamodel>
        <state id="idle">
            <transition event="desk.request" target="reserving">
                <send target="#ledger" event="ledger.reserve">
                    <param name="seat" expr="_event.data.seat"/>
                </send>
            </transition>
        </state>
        <state id="reserving">
            <transition event="ledger.reserved" target="idle">
                <send target="#clerk" event="desk.answer">
                    <content expr="_event.data"/>
                </send>
            </transition>
        </state>
    </scxml>"##;

    /// docs/adr/0214, D1 and D2: a `sce-static` document's `<send>` to
    /// another machine is an output the step tells among its calls, where it
    /// goes, the processor it goes by and its event with the data it
    /// carries; a `<content>` that names the payload the transition is on
    /// carries each field of it; the type of the calls gains the output, the
    /// type invariant holds one to the sends the document writes, and the
    /// tables name each. Turns red if a target or such a `<content>` is
    /// refused again, a send out of the session is put on the session's own
    /// queue, a field of a relayed payload is dropped, or an output is typed
    /// as a call of the host.
    #[test]
    fn a_send_out_of_the_session_is_an_output_the_step_tells() {
        let written = write(
            &fixture_text("formal_properties", DESK),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        let sent = |to: &str, event: &str| Sent {
            to: to.to_string(),
            via: String::new(),
            event: event.to_string(),
        };
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([
                sent("#clerk", "desk.answer"),
                sent("#ledger", "ledger.reserve")
            ])
        );
        let text = format!("{}{}", written.text, written.flat);
        let told = r#"VariantGetUnsafe("Send", c)"#;
        for expected in [
            "Called(data, Variant(\"Send\", [to |-> \"#ledger\", via |-> \"\", event |-> "
                .to_string(),
            "Variant(\"Ev_ledger_2ereserve\", [seat |-> ".to_string(),
            "block = \"states.reserving.transitions[0]\" -> Called(data, Variant(\"Send\", [to \
             |-> \"#clerk\", via |-> \"\", event |-> Variant(\"Ev_desk_2eanswer\", [seat |-> "
                .to_string(),
            ".seat, granted |-> ".to_string(),
            ".granted])]))".to_string(),
            "Send({to: Str, via: Str, event: $event})".to_string(),
            format!(
                "DocCallOK(c) == (VariantTag(c) = \"Send\" /\\ (({told}.to = \"#clerk\" /\\ \
                 {told}.via = \"\" /\\ VariantTag({told}.event) = \"Ev_desk_2eanswer\") \\/ \
                 ({told}.to = \"#ledger\" /\\ {told}.via = \"\" /\\ VariantTag({told}.event) = \
                 \"Ev_ledger_2ereserve\")) /\\ DocEventOK({told}.event))\n"
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for queued in [
            "Sent(data, Variant(\"Ev_ledger_2ereserve\"",
            "Sent(data, Variant(\"Ev_desk_2eanswer\"",
        ] {
            assert!(!text.contains(queued), "{queued:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D2's table: each part of a `sce-static` document's
    /// `<send>` out of its session that the model writes no output for is
    /// refused by its name. The parser refuses some of these shapes first,
    /// so they are made here on a parsed document. Turns red if a
    /// `targetexpr` that may compute a peer, the instances of a route that
    /// names no machine (the route of an open machine's instances is an
    /// output, the amendment of 2026-12-09, S17), a
    /// session's location that decodes to no text or a value the processor
    /// cannot address, a written location that decodes to no text, one value
    /// of an event whose schema declares fields, a body or an expression
    /// alike, one value of an event an `eventexpr` computes, or a
    /// `<content>` that is an XML document is written as an output, or
    /// refused under another part's name.
    #[test]
    fn a_part_of_a_send_out_of_the_session_with_no_output_is_refused_by_name() {
        fn computed(send: &mut Action, targets: &[&str]) {
            send.target.clear();
            send.targetexpr = "'x'".to_string();
            send.targets = targets.iter().map(|target| target.to_string()).collect();
        }
        let refusal = |alter: &dyn Fn(&mut Action)| {
            let mut model = fixture_text("formal_properties", DESK);
            alter(
                &mut model
                    .states
                    .get_mut("idle")
                    .expect("the state idle")
                    .transitions[0]
                    .actions[0],
            );
            refused(&model, Options::default())
        };
        let named =
            |part: &'static str| format!("transition 0 of state `idle`: {}", Construct::Send(part));
        // A change made to the send, and the part of it the refusal names.
        type SendChange<'a> = (&'a dyn Fn(&mut Action), &'static str);
        let cases: [SendChange; 10] = [
            (
                &|send: &mut Action| computed(send, &["#_parent", "#ledger"]),
                COMPUTED_PEER,
            ),
            (
                &|send: &mut Action| computed(send, &["mesh://phone/annex/{instance}"]),
                COMPUTED_PEER,
            ),
            (
                &|send: &mut Action| computed(send, &["#_scxml_other", "sce://scxml/%zz"]),
                LOCATION_UNDECODED,
            ),
            (
                &|send: &mut Action| computed(send, &["bogus"]),
                UNADDRESSED_TARGET,
            ),
            (
                &|send: &mut Action| send.target = "sce://scxml/%ff".to_string(),
                LOCATION_UNDECODED,
            ),
            (
                &|send: &mut Action| send.target = "sce://scxml/a%4".to_string(),
                LOCATION_UNDECODED,
            ),
            (
                &|send: &mut Action| send.content = "seat".to_string(),
                ONE_VALUE_ELSEWHERE,
            ),
            (
                &|send: &mut Action| {
                    send.params.clear();
                    send.contentexpr = "seat".to_string();
                },
                ONE_VALUE_ELSEWHERE,
            ),
            (
                &|send: &mut Action| {
                    send.params.clear();
                    send.content = "<seat/>".to_string();
                },
                XML_CONTENT,
            ),
            (
                &|send: &mut Action| {
                    send.params.clear();
                    send.event.clear();
                    send.eventexpr = "'seat.taken'".to_string();
                    send.contentexpr = "seat".to_string();
                },
                ONE_VALUE_COMPUTED_NAME,
            ),
        ];
        for (alter, part) in cases {
            let found = refusal(alter);
            assert_eq!(found, [named(part)], "{part}");
        }
    }

    /// A `sce-static` document that reads `_event.origin` (docs/adr/0214,
    /// the amendment of 2026-12-09, S13 to S15).
    const KNOCK: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <datamodel><data id="from" sce:type="string[32]" expr="''"/></datamodel>
        <state id="idle">
            <transition event="knock" target="heard">
                <assign location="from" expr="_event.origin"/>
                <raise event="rung"/>
                <send event="echo"/>
            </transition>
        </state>
        <state id="heard">
            <transition event="rung"/>
            <transition event="echo" target="idle"/>
        </state>
    </scxml>"#;

    /// docs/adr/0214, the amendment of 2026-12-09, S13 to S15: where the
    /// document reads `_event.origin`, every event carries the record of its
    /// data and its origin: one from outside each origin the exploration
    /// names, a bound every verdict names, one raised or of the platform
    /// none, and one the session sends itself its location under the id no
    /// target names; `_event.origin` reads it of whatever event. Turns red if
    /// an event of such a model is carried bare, a named origin is dropped,
    /// a raised event is given an origin, the session's location is written
    /// otherwise than the runtime writes it, or the origin is read by any
    /// operator but the one over every event of the table.
    #[test]
    fn an_event_carries_its_origin_where_the_document_reads_it() {
        let origins = [ExploredOrigins {
            name: "knock".to_string(),
            origins: vec!["mesh://phone/1".to_string(), String::new()],
            line: None,
        }];
        let written = write(
            &static_fixture(KNOCK),
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                given: Given {
                    manifest: "exploration.scxml",
                    origins: &origins,
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(written.tables.carriage, Carriage::Originated);
        let mut knocks = vec![
            format!(
                "Variant(\"Ev_knock\", [data |-> UNIT, origin |-> {}])",
                static_terms::code_points("mesh://phone/1")
            ),
            format!("Variant(\"Ev_knock\", [data |-> UNIT, origin |-> {NO_ORIGIN}])"),
        ];
        knocks.sort();
        assert_eq!(written.tables.outside.get("knock"), Some(&knocks));
        assert!(
            written.tables.bounds.contains(
                &"the origins of the event `knock` the exploration names (2)".to_string()
            ),
            "{:?}",
            written.tables.bounds
        );
        let text = format!("{}{}", written.text, written.flat);
        let location =
            static_terms::code_points("sce://scxml/00000000-0000-4000-8000-000000000000");
        for expected in [
            "Ev_knock({data: UNIT, origin: Seq(Int)})".to_string(),
            "DocOriginOf(e) ==".to_string(),
            "VariantTag(e) = \"Ev_knock\" -> VariantGetUnsafe(\"Ev_knock\", e).origin".to_string(),
            "[] OTHER -> <<>>".to_string(),
            "DocOriginOf(event)".to_string(),
            format!("Variant(\"Ev_rung\", [data |-> UNIT, origin |-> {NO_ORIGIN}])"),
            format!("Variant(\"Ev_echo\", [data |-> UNIT, origin |-> {location}])"),
            format!("DocNoEvent == Variant(\"Ev_\", [data |-> UNIT, origin |-> {NO_ORIGIN}])"),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }

        // An event from outside whose origins the exploration does not name
        // is refused by name where the document reads them.
        let found = refused(
            &static_fixture(KNOCK),
            Options {
                events: &["knock".to_string()],
                ..Options::default()
            },
        );
        assert!(
            found.contains(&format!(
                "the events the environment gives: {}",
                Construct::OutsideOrigin("knock".to_string())
            )),
            "{found:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S13 and S14: a document
    /// that reads no origin is the model it was, but where a product it is a
    /// member of carries origins, and then an event from outside comes with
    /// the empty one; origins named for it are a problem of the exploration.
    /// The session's location under an id the model chooses is the one of
    /// that id. Turns red if an event of a model that reads no origin and is
    /// carried by no product gains one, if a carried event from outside is
    /// refused for an origin nothing reads, if named origins nothing reads
    /// are taken, or if the location is of the wrong id.
    #[test]
    fn a_document_that_reads_no_origin_carries_one_only_in_a_product() {
        let unread = KNOCK.replace("expr=\"_event.origin\"", "expr=\"'x'\"");
        let bare = write(
            &static_fixture(&unread),
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(bare.tables.carriage, Carriage::Bare);
        assert!(
            !bare.text.contains("origin |->") && !bare.text.contains("OriginOf"),
            "{}",
            bare.text
        );
        assert!(bare.tables.outside.is_empty());
        let carried = write(
            &static_fixture(&unread),
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                originated: true,
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(carried.tables.carriage, Carriage::Originated);
        assert_eq!(
            carried.tables.outside.get("knock"),
            Some(&vec![format!(
                "Variant(\"Ev_knock\", [data |-> UNIT, origin |-> {NO_ORIGIN}])"
            )])
        );
        let origins = [ExploredOrigins {
            name: "knock".to_string(),
            origins: vec!["mesh://phone/1".to_string()],
            line: Some(7),
        }];
        match write(
            &static_fixture(&unread),
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                given: Given {
                    manifest: "exploration.scxml",
                    origins: &origins,
                    ..Given::default()
                },
                ..Options::default()
            },
        ) {
            Err(FormalError::Declaration { problems, .. }) => {
                assert_eq!(
                problems,
                ["origins are named for the event `knock` (line 7), and the document reads no \
                  event's origin (`_event.origin`)"]
            )
            }
            other => panic!("expected a problem of the exploration, got {other:?}"),
        }

        // The session's own location under the id the model chose.
        let mut model = static_fixture(KNOCK);
        model.states.get_mut("idle").expect("the state").transitions[0].actions[2].target =
            "#_scxml_door".to_string();
        let origins = [ExploredOrigins {
            name: "knock".to_string(),
            origins: vec![String::new()],
            line: None,
        }];
        let chosen = write(
            &model,
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                given: Given {
                    manifest: "exploration.scxml",
                    origins: &origins,
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", chosen.text, chosen.flat);
        for expected in [
            format!(
                ".{SESSION_DATA} = {} -> {} [] OTHER -> {})",
                static_terms::code_points("door"),
                static_terms::code_points("sce://scxml/door"),
                static_terms::code_points("sce://scxml/00000000-0000-4000-8000-000000000000"),
            ),
            "origin |-> (CASE ".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S13 and S14: a text is
    /// percent-encoded as the runtime writes a session's id into its
    /// location, and `_event.origin` is read where it is written whole.
    /// Turns red if an unreserved character is escaped, a byte is escaped
    /// in lower case or as a code point, or `_event.origintype` counts.
    #[test]
    fn an_origin_is_read_and_a_location_encoded_as_the_runtime_does() {
        assert_eq!(percent_encoded("a-b_c.d~e9Z"), "a-b_c.d~e9Z");
        assert_eq!(percent_encoded("desk 1/\u{e9}"), "desk%201%2F%C3%A9");
        assert!(reads_origin_in("_event.origin"));
        assert!(reads_origin_in("from + _event.origin"));
        assert!(!reads_origin_in("_event.origintype"));
        assert!(!reads_origin_in("_event.origin_of"));
        assert!(!reads_origin_in("_event.data"));
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S17: a `targetexpr` over
    /// the route of an open machine's instances is the output `SendInstance`
    /// to the instance whose id the text names after the route, under the
    /// condition that it is the route and an id as the runtime reads one;
    /// any other text raises error.communication; the type of the calls and
    /// their invariant gain the output, and the tables name it. Turns red if
    /// the route is refused again, the id is read with the route, a text
    /// past the longest id or of another character is taken, an address that
    /// says for whom it was given is sent nowhere (docs/adr/0116, the
    /// amendment of 2026-12-28), or the output is told as a send to a target.
    #[test]
    fn a_send_to_the_route_of_an_open_machines_instances_is_an_output() {
        let mut model = static_fixture(KNOCK);
        {
            let send =
                &mut model.states.get_mut("idle").expect("the state").transitions[0].actions[2];
            send.event = "answer".to_string();
            send.targetexpr = "_event.origin".to_string();
            send.targets = vec!["mesh://phone/{instance}".to_string()];
        }
        let origins = [ExploredOrigins {
            name: "knock".to_string(),
            origins: vec!["mesh://phone/1".to_string()],
            line: None,
        }];
        let written = write(
            &model,
            "doc.scxml",
            Options {
                events: &["knock".to_string()],
                given: Given {
                    manifest: "exploration.scxml",
                    origins: &origins,
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(
            written.tables.instance_sends,
            BTreeSet::from([InstanceSent {
                machine: "phone".to_string(),
                event: "answer".to_string(),
            }])
        );
        assert!(
            written.tables.sends.is_empty(),
            "{:?}",
            written.tables.sends
        );
        let text = format!("{}{}", written.text, written.flat);
        let route = static_terms::code_points("mesh://phone/");
        for expected in [
            format!("{SEND_INSTANCE_TAG}({{machine: Str, instance: Seq(Int), event: $event}})"),
            format!(", 1, 13) = {route} /\\ (("),
            // The id alone, then the two forms that say for whom it was given.
            " <= 77 /\\ (\\A i \\in 14..Len(".to_string(),
            " <= 88 /\\ (\\A i \\in 14..(Len(".to_string(),
            " <= 104 /\\ (\\A i \\in 14..(Len(".to_string(),
            format!("\\in {INSTANCE_ID_CODES})"),
            format!(" - 0) = {})", static_terms::code_points(";for=nobody")),
            format!(" - 22) = {} /\\ ", static_terms::code_points(";for=")),
            format!("] \\in {})", AddressForm::TAG_ENDS),
            " THEN 27 ELSE IF ".to_string(),
            " THEN 11 ELSE 0)".to_string(),
            "Variant(\"SendInstance\", [machine |-> \"phone\", instance |-> SubSeq(".to_string(),
            format!("event |-> Variant(\"Ev_answer\", [data |-> UNIT, origin |-> {NO_ORIGIN}])"),
            "VariantGetUnsafe(\"SendInstance\", c).machine = \"phone\"".to_string(),
            "ELSE Failed(".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S17: the route of an open
    /// machine's instances names the machine between `mesh://` and
    /// `/{instance}`, neither empty nor of a `/`. Turns red if any other
    /// value is read as such a route.
    #[test]
    fn the_route_of_an_open_machines_instances_names_the_machine() {
        assert_eq!(instance_machine("mesh://phone/{instance}"), Some("phone"));
        assert_eq!(instance_machine("mesh:///{instance}"), None);
        assert_eq!(instance_machine("mesh://a/b/{instance}"), None);
        assert_eq!(instance_machine("mesh://phone"), None);
        assert_eq!(instance_machine("#_phone"), None);
    }

    /// docs/adr/0214, S10 and S11: a target that names a session by its id
    /// is the session itself or nothing. The model chooses the session's id
    /// once as it starts, among the non-empty ids its targets name and one
    /// none of them names, held under a field of its own as code points; a
    /// send to the empty id is the session's own queue, and one to a named
    /// id is that queue where the id chosen is it and fails otherwise,
    /// telling no output. Turns red if a session target is refused again or
    /// told as an output, if the empty id is judged by the id chosen, if the
    /// id is chosen again after the start or among other values, or if the
    /// id no target names is one a target does.
    #[test]
    fn a_send_to_a_session_by_its_id_is_the_session_itself_or_fails() {
        let mut model = fixture_text("formal_properties", DESK);
        for (state, target) in [("idle", "#_scxml_desk"), ("reserving", "#_scxml_")] {
            model.states.get_mut(state).expect("the state").transitions[0].actions[0].target =
                target.to_string();
        }
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        let unnamed = "00000000-0000-4000-8000-000000000000";
        assert_eq!(written.tables.unnamed_session.as_deref(), Some(unnamed));
        assert_eq!(
            written.tables.chosen,
            [(SESSION_DATA.to_string(), Chosen::Session)]
        );
        assert!(
            written.tables.sends.is_empty(),
            "{:?}",
            written.tables.sends
        );
        let desk = static_terms::code_points("desk");
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            format!(
                "(IF data.{SESSION_DATA} = {desk} THEN Sent(data, Variant(\"Ev_ledger_2ereserve\", \
                 [seat |-> "
            ),
            "ELSE Failed(data, ".to_string(),
            "Sent(data, Variant(\"Ev_desk_2eanswer\", ".to_string(),
            format!(
                "(IF start THEN {{{desk}, {}}} ELSE {{d.{SESSION_DATA}}})",
                static_terms::code_points(unnamed)
            ),
            format!("{SESSION_DATA} |-> <<>>"),
            format!("{SESSION_DATA}: {}", static_terms::TEXT_TYPE),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert_eq!(
            text.matches(&format!("data.{SESSION_DATA} = ")).count(),
            1,
            "the empty id is the session itself whatever its id:\n{text}"
        );
        assert!(!text.contains("\"#_scxml_"), "{text}");
    }

    /// docs/adr/0214, S10 and S11: each value a `targetexpr` may compute
    /// that names a session by its id is the session itself or nothing, as
    /// the same value written is, a location read by its percent-decoding
    /// to UTF-8; the ids the model chooses among are those the values name.
    /// Turns red if a computed session target is refused again, a location
    /// is compared undecoded, or an id the values name is left out of the
    /// choice.
    #[test]
    fn a_computed_target_that_names_a_session_is_the_session_itself_or_fails() {
        let mut model = fixture_text("formal_properties", DESK);
        {
            let send = &mut model
                .states
                .get_mut("idle")
                .expect("the state idle")
                .transitions[0]
                .actions[0];
            send.target.clear();
            send.targetexpr = "'#_scxml_desk'".to_string();
            send.targets = vec![
                "#_scxml_desk".to_string(),
                "sce://scxml/desk%2D1".to_string(),
            ];
        }
        assert_eq!(
            session_ids(&model),
            BTreeSet::from(["desk".to_string(), "desk-1".to_string()])
        );
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        let text = format!("{}{}", written.text, written.flat);
        for id in ["desk", "desk-1"] {
            let expected = format!("data.{SESSION_DATA} = {}", static_terms::code_points(id));
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for target in ["#_scxml_desk", "sce://scxml/desk%2D1"] {
            let expected = format!("= {} THEN ", static_terms::code_points(target));
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, S10 and S11: the id a target names a session by, a
    /// location's by its percent-decoding to UTF-8, and the id none of them
    /// names. Turns red if `#_scxml_` names no session, a location is read
    /// undecoded or past an escape that is not one, bytes that are no UTF-8
    /// text are read as a text, a location of nothing names a session, or
    /// the unnamed id is one a target names.
    #[test]
    fn a_session_target_names_an_id_and_one_id_is_named_by_none() {
        assert_eq!(session_named("#_scxml_"), Some(Some(String::new())));
        assert_eq!(
            session_named("#_scxml_a%41"),
            Some(Some("a%41".to_string()))
        );
        assert_eq!(
            session_named("sce://scxml/a%3Ab"),
            Some(Some("a:b".to_string()))
        );
        assert_eq!(
            session_named("sce://scxml/%C3%A9t%c3%a9"),
            Some(Some("\u{e9}t\u{e9}".to_string()))
        );
        for undecoded in [
            "sce://scxml/%ff",
            "sce://scxml/a%4",
            "sce://scxml/%+1",
            "sce://scxml/%",
        ] {
            assert_eq!(session_named(undecoded), Some(None), "{undecoded}");
        }
        for unnamed in ["sce://scxml/", "#_internal", "#_parent", "#ledger", ""] {
            assert_eq!(session_named(unnamed), None, "{unnamed}");
        }
        let first = "00000000-0000-4000-8000-000000000000";
        assert_eq!(unnamed_session_id(&BTreeSet::new()), first);
        let named = BTreeSet::from([
            first.to_string(),
            "00000000-0000-4000-8000-000000000001".to_string(),
        ]);
        assert_eq!(
            unnamed_session_id(&named),
            "00000000-0000-4000-8000-000000000002"
        );
    }

    /// docs/adr/0214, S10: no `<data>` takes the id of the field the
    /// session's id is held under, a document that declares one being
    /// refused where it is read (docs/adr/0213). Turns red if one is let
    /// through, or the field is named as a variable may be.
    #[test]
    fn a_data_of_the_session_id_field_is_refused() {
        let taken = static_text("static_lift.scxml").replacen(
            r#"<data id="said""#,
            &format!(
                r#"<data id="{SESSION_DATA}" sce:type="bool" expr="false"/>
    <data id="said""#
            ),
            1,
        );
        assert_refused_as_no_variable(&taken, SESSION_DATA);
    }

    /// docs/adr/0214, D2: a `<content>` that is no record a place holds is
    /// the one value the event carries, what its expression computes or the
    /// text a body spells, of one type in the module's events, and the event
    /// is among those whose data a run trace says. Turns red if such a
    /// `<content>` is refused again, its value is dropped or given another
    /// type, or the event's data are left out of a lane's run trace.
    #[test]
    fn a_content_of_one_value_is_the_value_the_event_carries() {
        let mut model = fixture_text("formal_properties", DESK);
        {
            let held = &mut model
                .states
                .get_mut("idle")
                .expect("the state idle")
                .transitions[0]
                .actions[0];
            held.event = "seat.held".to_string();
            held.params.clear();
            held.contentexpr = "seat".to_string();
        }
        {
            let noted = &mut model
                .states
                .get_mut("reserving")
                .expect("the state reserving")
                .transitions[0]
                .actions[0];
            noted.event = "seat.noted".to_string();
            noted.contentexpr.clear();
            noted.content = "A1".to_string();
        }
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        let kinds: Vec<(&str, String)> = written
            .tables
            .one_values
            .iter()
            .map(|(name, held)| (name.as_str(), held.snowcat()))
            .collect();
        assert_eq!(
            kinds,
            [
                ("seat.held", "Int".to_string()),
                ("seat.noted", static_terms::TEXT_TYPE.to_string())
            ]
        );
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "Ev_seat_2eheld(Int)".to_string(),
            format!("Ev_seat_2enoted({})", static_terms::TEXT_TYPE),
            "Variant(\"Ev_seat_2eheld\", ".to_string(),
            "Variant(\"Ev_seat_2enoted\", ".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        let traced = events_with_data(&model);
        assert!(
            traced.contains(&"seat.held".to_string()) && traced.contains(&"seat.noted".to_string()),
            "{traced:?}"
        );
    }

    /// docs/adr/0214, D2: the one value an event carries is of one type,
    /// which no other form of the event shares. Turns red if an event a send
    /// carries one value of is also raised or sent with none, carried as a
    /// value of another kind, given by the environment, or named as the
    /// platform's, and the model is written all the same; or a value that
    /// may be absent is.
    #[test]
    fn one_value_an_event_carries_is_its_only_form() {
        fn at(state: &str, alter: &dyn Fn(&mut Action), model: &mut SCXMLModel) {
            alter(&mut model.states.get_mut(state).expect("the state").transitions[0].actions[0]);
        }
        let held = |send: &mut Action| {
            send.event = "seat.held".to_string();
            send.params.clear();
            send.contentexpr = "seat".to_string();
        };
        let elsewhere = Construct::Send(ONE_VALUE_ELSEWHERE);
        let mut unit = fixture_text("formal_properties", DESK);
        at("idle", &held, &mut unit);
        at(
            "reserving",
            &|send: &mut Action| {
                send.event = "seat.held".to_string();
                send.contentexpr.clear();
            },
            &mut unit,
        );
        assert_eq!(
            refused(&unit, Options::default()),
            [format!("the event seat.held: {elsewhere}")]
        );
        let mut other = fixture_text("formal_properties", DESK);
        at("idle", &held, &mut other);
        at(
            "reserving",
            &|send: &mut Action| {
                send.event = "seat.held".to_string();
                send.contentexpr = "true".to_string();
            },
            &mut other,
        );
        // Whichever send is written second is the one refused.
        let found = refused(&other, Options::default());
        assert!(
            found.len() == 1
                && found[0].starts_with("transition 0 of state `")
                && found[0].ends_with(&format!(": {elsewhere}")),
            "{found:?}"
        );
        let mut platform = fixture_text("formal_properties", DESK);
        at(
            "idle",
            &|send: &mut Action| {
                held(send);
                send.event = "error.seat".to_string();
            },
            &mut platform,
        );
        assert_eq!(
            refused(&platform, Options::default()),
            [format!("the event error.seat: {elsewhere}")]
        );
        let mut absent = fixture_text(
            "formal_properties",
            &DESK.replace(
                r#"<data id="seat" sce:type="uint8" expr="0"/>"#,
                r#"<data id="seat" sce:type="uint8" expr="0"/><data id="due" sce:type="optional&lt;uint8&gt;" expr="null"/>"#,
            ),
        );
        at(
            "idle",
            &|send: &mut Action| {
                held(send);
                send.contentexpr = "due".to_string();
            },
            &mut absent,
        );
        assert_eq!(
            refused(&absent, Options::default()),
            [format!(
                "transition 0 of state `idle`: {}",
                Construct::Send(ONE_VALUE_KIND)
            )]
        );
    }

    /// docs/adr/0214, D2: an event a seam's call answers, its completion
    /// `done.invoke.<id>` or a breach `error.seam.contract`, is the
    /// platform's, so a send of one value of it is refused by name. The record
    /// of a completion is declared, as the schema of its `result`, so the
    /// document is refused where it is read, for a send that gives the field no
    /// value; the event of a breach has no schema, and the model refuses it.
    /// Turns red if a document may forge a seam's answer as one value of
    /// another form (`event_schema_check::fields_left_out`,
    /// `one_values_alone`'s platform check).
    #[test]
    fn one_value_of_an_event_a_seam_call_answers_is_refused() {
        let completion = SCXMLParser::new().parse_file_text(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="seam" src="stamp.scxml" as="stamp"/>
                <datamodel>
                    <data id="raw" sce:type="bytes[4]" expr="'ab'"/>
                    <data id="label" sce:type="string[8]" expr="''"/>
                </datamodel>
                <state id="a">
                    <onentry>
                        <send target="#_internal" event="done.invoke.look">
                            <content expr="label"/>
                        </send>
                    </onentry>
                    <invoke type="sce:seam" id="look" sce:operation="stamp.mark">
                        <param name="frame" expr="raw"/>
                    </invoke>
                    <transition event="done.invoke.look" target="b">
                        <assign location="label" expr="_event.data.result"/>
                    </transition>
                </state>
                <final id="b"/>
            </scxml>"##,
            &fixture_path("formal_seam_call"),
        );
        let refused_where_read = match &completion {
            Err(located) => match &located.error {
                ForgeError::Validation(why) => matches!(
                    why.as_ref(),
                    crate::forge::error::ValidationError::EventPayloadFieldMissing {
                        event_name,
                        fields,
                        ..
                    } if event_name == "done.invoke.look" && *fields == ["result"]
                ),
                _ => false,
            },
            Ok(_) => false,
        };
        assert!(
            refused_where_read,
            "a completion sent as one value is not refused for its result: {completion:?}"
        );
        let elsewhere = format!(": {}", Construct::Send(ONE_VALUE_ELSEWHERE));
        let breach = refused(
            &fixture_text(
                "formal_seam_call",
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="seam" src="notary.scxml" as="notary"/>
                    <datamodel>
                        <data id="said" sce:type="string[8]" expr="'hi'"/>
                        <data id="sealed" sce:type="bytes[2]" expr="''"/>
                    </datamodel>
                    <state id="a">
                        <invoke type="sce:seam" id="first" sce:operation="notary.stamp">
                            <param name="words" expr="said"/>
                        </invoke>
                        <transition event="done.invoke.first" target="b">
                            <assign location="sealed" expr="_event.data.result"/>
                            <send target="#_internal" event="error.seam.contract">
                                <content expr="said"/>
                            </send>
                        </transition>
                        <transition event="error.seam.contract" target="b"/>
                    </state>
                    <final id="b"/>
                </scxml>"##,
            ),
            Options::default(),
        );
        assert!(
            breach.iter().any(|refusal| refusal.ends_with(&elsewhere)),
            "missing {elsewhere:?} in {breach:#?}"
        );
    }

    /// docs/adr/0214, D2: a byte string and an integer wider than 32 bits are
    /// one value an event carries as any other kind is: every lane's wire
    /// spells them in their saved form, the Latin-1 text of the bytes and the
    /// text of the digits, which a run says as its delivery carried it. Turns
    /// red if either kind is refused again (`one_value_record`'s `carried`)
    /// or held as another kind.
    #[test]
    fn a_byte_string_and_a_wide_integer_are_carried_as_one_value() {
        let seat = r#"<data id="seat" sce:type="uint8" expr="0"/>"#;
        for (declared, read, kind) in [
            (
                r#"<data id="big" sce:type="uint64" expr="0"/>"#,
                "big",
                Held::Integer(Width {
                    signed: false,
                    bits: 64,
                }),
            ),
            (
                r#"<data id="frame" sce:type="bytes[4]" expr="'ab'"/>"#,
                "frame",
                Held::Bytes { bound: 4 },
            ),
        ] {
            let mut model = fixture_text(
                "formal_properties",
                &DESK.replace(seat, &format!("{seat}{declared}")),
            );
            {
                let send = &mut model
                    .states
                    .get_mut("idle")
                    .expect("the state idle")
                    .transitions[0]
                    .actions[0];
                send.event = "seat.held".to_string();
                send.params.clear();
                send.contentexpr = read.to_string();
            }
            let written = write(&model, "doc.scxml", Options::default()).expect("a model");
            assert_eq!(
                written.tables.one_values.get("seat.held"),
                Some(&kind),
                "{read}"
            );
            let text = format!("{}{}", written.text, written.flat);
            let expected = format!("Ev_seat_2eheld({})", kind.snowcat());
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D2 and docs/adr/0156, D17, amended 2026-12-09: the
    /// data of an event a send carries one value of is read by no expression
    /// of a `sce-static` document. The event has no schema (one that has is
    /// refused one value, `ONE_VALUE_ELSEWHERE`), and the judge reads
    /// `_event.data` only through the schema an import declares for the
    /// transition's event, so a read of it on that event's transition is
    /// refused where the document is read, and the model holds no payload of
    /// it. So the tables of the normal forms take no record of such a send:
    /// no text they are asked of reads it. Turns red if the read is accepted
    /// (the judge's `payload_declared` test in
    /// `forge::static_datamodel`), and the send of one value a text then
    /// needs recording among the sends the tables read (`SentField`).
    #[test]
    fn the_data_of_an_event_sent_as_one_value_is_read_by_no_expression() {
        let document = |read: &str| {
            format!(
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <datamodel>
                        <data id="said" sce:type="string[8]" expr="'hi'"/>
                        <data id="heard" sce:type="string[8]" expr="''"/>
                    </datamodel>
                    <state id="a">
                        <onentry>
                            <send target="#_internal" event="word.said">
                                <content expr="said"/>
                            </send>
                        </onentry>
                        <transition event="word.said" target="b">{read}</transition>
                    </state>
                    <final id="b"/>
                </scxml>"##
            )
        };
        let sent = fixture_text("formal_properties", &document(""));
        let written = write(&sent, "doc.scxml", Options::default()).expect("a model");
        assert_eq!(
            written
                .tables
                .one_values
                .get("word.said")
                .map(Held::snowcat),
            Some(static_terms::TEXT_TYPE.to_string())
        );
        assert!(!written.tables.payloads.contains_key("word.said"));
        let read = SCXMLParser::new().parse_file_text(
            &document(r#"<assign location="heard" expr="_event.data"/>"#),
            &fixture_path("formal_properties"),
        );
        let refused = format!("{read:?}");
        assert!(
            read.is_err() && refused.contains("no payload is in scope"),
            "{refused}"
        );
    }

    /// docs/adr/0214, D2: a `targetexpr` takes the send to the value of its
    /// `sce:targets` the text it computes is, as the same value written as a
    /// `target` would: an output to `#_parent`, the internal queue for
    /// `#_internal`; a text that is none of them, `undefined` among them,
    /// raises error.communication and sends nothing. Turns red if a computed
    /// target is refused again, a declared value is compared with another's
    /// text or routed as another is, `undefined` is given a branch, or a
    /// text the send does not declare sends, or raises nothing.
    #[test]
    fn a_computed_target_is_one_of_the_targets_the_send_declares() {
        let mut model = fixture_text("formal_properties", DESK);
        model.events.insert(ERROR_COMMUNICATION.to_string());
        {
            let send = &mut model
                .states
                .get_mut("idle")
                .expect("the state idle")
                .transitions[0]
                .actions[0];
            send.target.clear();
            send.targetexpr = "seat > 0 ? '#_parent' : '#_internal'".to_string();
            send.targets = ["#_parent", "#_internal", "undefined"]
                .iter()
                .map(|target| target.to_string())
                .collect();
        }
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        let sent = |to: &str, event: &str| Sent {
            to: to.to_string(),
            via: String::new(),
            event: event.to_string(),
        };
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([
                sent("#_parent", "ledger.reserve"),
                sent("#clerk", "desk.answer")
            ])
        );
        let text = format!("{}{}", written.text, written.flat);
        let chosen = |target: &str| format!(" = {} THEN ", static_terms::code_points(target));
        for expected in [
            chosen("#_parent"),
            chosen("#_internal"),
            "Called(data, Variant(\"Send\", [to |-> \"#_parent\", via |-> \"\", event |-> "
                .to_string(),
            "Raised(data, ".to_string(),
            format!(
                " ELSE Failed(data, <<{}>>)",
                event_value(ERROR_COMMUNICATION)
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            text.find(&chosen("#_parent")) < text.find(&chosen("#_internal")),
            "the declared values are not tried in the order declared in\n{text}"
        );
        for absent in [
            chosen("undefined"),
            "Sent(data, Variant(\"Ev_ledger_2ereserve\"".to_string(),
        ] {
            assert!(!text.contains(&absent), "{absent:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D2: a `sce-static` document's `<send>` out of its
    /// session that waits is pending under its id among the session's
    /// delayed sends, in the one list a send to its own queues waits in, and
    /// tells the output when it comes due; a `<cancel>` of its id removes
    /// it as it removes any send pending. Turns red if a delay on a send out
    /// of the session is refused again, such a send is told at once, is
    /// made under another id or delay, is put on a queue of the session's,
    /// the model does not count it among its delayed sends, or the cancel of
    /// its id is not written.
    #[test]
    fn a_send_out_of_the_session_that_waits_is_pending_until_it_comes_due() {
        let mut model = fixture_text("formal_properties", DESK);
        {
            let send = &mut model
                .states
                .get_mut("idle")
                .expect("the state idle")
                .transitions[0]
                .actions[0];
            send.delay = "2s".to_string();
            send.id = "ask".to_string();
        }
        model
            .states
            .get_mut("reserving")
            .expect("the state reserving")
            .transitions[0]
            .actions
            .insert(
                0,
                Action {
                    action_type: "cancel".to_string(),
                    sendid: "ask".to_string(),
                    ..Action::default()
                },
            );
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        assert!(written.tables.delays);
        assert!(
            written.tables.sends.contains(&Sent {
                to: "#ledger".to_string(),
                via: String::new(),
                event: "ledger.reserve".to_string(),
            }),
            "{:?}",
            written.tables.sends
        );
        let text = format!("{}{}", written.text, written.flat);
        let ask = static_terms::code_points("ask");
        for expected in [
            "CalledLater(data, ".to_string(),
            "Variant(\"Send\", [to |-> \"#ledger\", via |-> \"\", event |-> ".to_string(),
            format!(", Present({ask}), {})", static_terms::code_points("2s")),
            format!("Cancelled(data, {ask})"),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for absent in [
            "Called(data, Variant(\"Send\", [to |-> \"#ledger\"",
            "SentLater(data, Variant(\"Ev_ledger_2ereserve\"",
            "Sent(data, Variant(\"Ev_ledger_2ereserve\"",
        ] {
            assert!(!text.contains(absent), "{absent:?} in\n{text}");
        }
    }

    /// A machine that sends itself and its parent an event it names: the
    /// shape the tests of a computed name alter.
    const CHOICE: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <datamodel>
            <data id="seat" sce:type="uint8" expr="0"/>
            <data id="word" sce:type="string[16]" expr="'granted'"/>
        </datamodel>
        <state id="idle">
            <transition event="go">
                <send event="granted"/>
                <send target="#_parent" event="granted"/>
            </transition>
            <transition event="granted"/>
            <transition event="denied.late"/>
        </state>
    </scxml>"##;

    /// [`CHOICE`] with each send naming its event by `expression`.
    fn choosing(expression: &str) -> SCXMLModel {
        let mut model = static_fixture(CHOICE);
        for send in &mut model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[0]
            .actions
        {
            send.event.clear();
            send.eventexpr = expression.to_string();
        }
        model
    }

    /// docs/adr/0214, D2: an `eventexpr` that chooses among names the
    /// document writes makes the send of each under the condition that
    /// chooses it. Out of the session every name goes; to the session itself
    /// a name no transition of the document could take is put on no queue,
    /// one a transition takes by a token prefix is, and a name that is
    /// empty raises error.execution and sends nothing. Turns red if an
    /// `eventexpr` of a `sce-static` document is refused again, a branch
    /// sends the other's event, a name nothing takes is queued, a name a
    /// prefix takes is dropped, or an empty name is sent.
    #[test]
    fn a_computed_event_is_each_name_its_expression_chooses_among() {
        let written = write(
            &choosing("seat > 0 ? 'granted' : 'unheard'"),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        let sent = |event: &str| Sent {
            to: "#_parent".to_string(),
            via: String::new(),
            event: event.to_string(),
        };
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([sent("granted"), sent("unheard")])
        );
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "THEN Sent(data, Variant(\"Ev_granted\", UNIT)) ELSE Unchanged(data))",
            "event |-> Variant(\"Ev_granted\", UNIT)])) ELSE Called(",
            "event |-> Variant(\"Ev_unheard\", UNIT)])))",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        let late = write(
            &choosing("seat > 0 ? 'denied.late.now' : ''"),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        let late = format!("{}{}", late.text, late.flat);
        let expected =
            "THEN Sent(data, Variant(\"Ev_denied_2elate_2enow\", UNIT)) ELSE Failed(data, ";
        assert!(late.contains(expected), "missing {expected:?} in\n{late}");
    }

    /// docs/adr/0214, D2: an `eventexpr` that reads its name from a place
    /// a statement may write with a text the document does not write may
    /// compute a text no table of the model lists, and is refused by name.
    /// Turns red if such a send is written, a place written by anything but
    /// a text the document writes is read as one whose names it lists, or
    /// such a send is refused as an `eventexpr` of any form is under
    /// another data model.
    #[test]
    fn a_computed_event_read_from_a_place_is_refused_by_name() {
        let mut model = choosing("word");
        model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[1]
            .actions
            .push(Action {
                action_type: "assign".to_string(),
                location: "word".to_string(),
                expr: "seat > 0 ? word : 'denied'".to_string(),
                ..Action::default()
            });
        let found = refused(&model, Options::default());
        let named = format!(
            "transition 0 of state `idle`: {}",
            Construct::Send(COMPUTED_EVENT)
        );
        assert!(
            !found.is_empty() && found.iter().all(|refusal| *refusal == named),
            "{found:#?}"
        );
    }

    /// docs/adr/0214, D2: an `eventexpr` that reads a text `<data>` the
    /// document writes only with texts it writes is the send of each name
    /// the place can hold, its initial one and each an `<assign>` gives it,
    /// chosen by the name the place holds, the last where it holds none of
    /// the others. Turns red if such a send is refused again, a name the
    /// place can hold is left out or sent under another's test, or a name
    /// is chosen by another value than the place's.
    #[test]
    fn a_computed_event_read_from_a_place_the_document_writes_is_each_name_it_holds() {
        let mut model = choosing("word");
        model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[1]
            .actions
            .push(Action {
                action_type: "assign".to_string(),
                location: "word".to_string(),
                expr: "seat > 0 ? 'denied.late' : 'granted'".to_string(),
                ..Action::default()
            });
        let written = write(&model, "doc.scxml", Options::default()).expect("a model");
        let sent = |event: &str| Sent {
            to: "#_parent".to_string(),
            via: String::new(),
            event: event.to_string(),
        };
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([sent("denied.late"), sent("granted")])
        );
        let text = format!("{}{}", written.text, written.flat);
        let late = static_terms::code_points("denied.late");
        let sent_here = format!(
            "(IF data.word = {late} THEN Sent(data, Variant(\"Ev_denied_2elate\", UNIT)) \
             ELSE Sent(data, Variant(\"Ev_granted\", UNIT)))"
        );
        assert!(
            text.contains(&sent_here),
            "missing {sent_here:?} in\n{text}"
        );
        // The send out of the session is the second statement of its block, so
        // it reads the place over the datamodel the first left (Effects.tla's
        // `Then`), the one it tells its output over.
        let told_out = regex::Regex::new(&format!(
            r#"\(IF (\w+)\.word = {} THEN Called\((\w+), Variant\("Send", "#,
            regex::escape(&late)
        ))
        .expect("a pattern");
        let read_over = told_out
            .captures(&text)
            .unwrap_or_else(|| panic!("no send out of the session chosen by the place in\n{text}"));
        assert_eq!(&read_over[1], &read_over[2], "{text}");
        assert!(
            !text.contains(&format!("= {} THEN", static_terms::code_points("granted"))),
            "the last name is chosen by a test in\n{text}"
        );
    }

    /// A name a session computes and sends itself is delivered where its
    /// events hold the name or a token prefix of it, or a transition takes
    /// any event, as every lane resolves it. Turns red if a name is matched
    /// by a prefix that ends within a token, a longer name is taken for its
    /// prefix, or a transition that takes any event is not asked.
    #[test]
    fn a_computed_name_is_delivered_where_a_transition_could_take_it() {
        let mut model = static_fixture(CHOICE);
        for (name, delivered) in [
            ("granted", true),
            ("denied.late", true),
            ("denied.late.now", true),
            ("denied", false),
            ("denied.later", false),
            ("unheard", false),
        ] {
            assert_eq!(delivered_here(&model, name), delivered, "{name}");
        }
        model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[2]
            .matches_any_event = true;
        assert!(delivered_here(&model, "unheard"));
    }

    /// A desk that hands a policy's answer on to a console by a processor of
    /// its host's, to no target, and puts a note on the console's board: the
    /// shape of `tests/fixtures/formal_properties/console_desk.scxml`, whose
    /// schemas it imports.
    const CONSOLE: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="waiting">
        <sce:import kind="event-schema" src="console_answer.scxml" as="Answer"/>
        <sce:import kind="event-schema" src="console_shown.scxml" as="Shown"/>
        <sce:import kind="event-schema" src="console_note.scxml" as="Note"/>
        <sce:import kind="event-schema" src="console_noted.scxml" as="Noted"/>
        <datamodel>
            <data id="seat" sce:type="uint8" expr="0"/>
        </datamodel>
        <state id="waiting">
            <transition event="policy.answer" target="answered">
                <send type="x-desk-console" event="console.answer">
                    <content expr="_event.data"/>
                </send>
            </transition>
        </state>
        <state id="answered">
            <transition event="desk.note" target="waiting">
                <send type="x-desk-console" target="board" event="console.note">
                    <param name="seat" expr="_event.data.seat"/>
                </send>
            </transition>
        </state>
    </scxml>"##;

    /// The console's desk as a build whose host is declared to serve
    /// `served` reads it.
    fn console_served_by(served: &[&str]) -> SCXMLModel {
        let mut model = fixture_text("formal_properties", CONSOLE);
        let served: Vec<String> = served.iter().map(|name| name.to_string()).collect();
        HostDeclaration::default().declare(&mut model, &served);
        model
    }

    /// docs/adr/0214, D2: a `sce-static` document's `<send>` of a type the
    /// build declares its host serves is an output the step tells, by that
    /// processor, to the target as written or to none; it is put on no queue
    /// of the session's, the type invariant holds it to the sends the
    /// document writes, and the tables name each with its processor. Turns
    /// red if a declared type is refused still, the output's `via` is left
    /// empty or its target dropped, a send with no target is put on the
    /// session's own external queue, or the relayed payload loses a field.
    #[test]
    fn a_send_by_a_processor_the_host_serves_is_an_output_by_that_processor() {
        let written = write(
            &console_served_by(&["x-desk-console"]),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        let sent = |to: &str, event: &str| Sent {
            to: to.to_string(),
            via: "x-desk-console".to_string(),
            event: event.to_string(),
        };
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([sent("", "console.answer"), sent("board", "console.note")])
        );
        let text = format!("{}{}", written.text, written.flat);
        let told = r#"VariantGetUnsafe("Send", c)"#;
        for expected in [
            "block = \"states.waiting.transitions[0]\" -> Called(data, Variant(\"Send\", [to \
             |-> \"\", via |-> \"x-desk-console\", event |-> Variant(\"Ev_console_2eanswer\", \
             [seat |-> "
                .to_string(),
            "Variant(\"Ev_console_2enote\", [seat |-> ".to_string(),
            ".seat, granted |-> ".to_string(),
            "Called(data, Variant(\"Send\", [to |-> \"board\", via |-> \"x-desk-console\", event \
             |-> "
                .to_string(),
            "Send({to: Str, via: Str, event: $event})".to_string(),
            format!(
                "({told}.to = \"\" /\\ {told}.via = \"x-desk-console\" /\\ \
                 VariantTag({told}.event) = \"Ev_console_2eanswer\")"
            ),
            format!(
                "({told}.to = \"board\" /\\ {told}.via = \"x-desk-console\" /\\ \
                 VariantTag({told}.event) = \"Ev_console_2enote\")"
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        for queued in [
            "Sent(data, Variant(\"Ev_console_2eanswer\"",
            "Sent(data, Variant(\"Ev_console_2enote\"",
        ] {
            assert!(!text.contains(queued), "{queued:?} in\n{text}");
        }
    }

    /// docs/adr/0214, D2: a `<send>` of a type no processor of the build
    /// serves has no output and no model, and is refused as the type it is,
    /// in the words the generator's refusal of the same site uses
    /// ([`crate::host_processor_analyzer::unserved_send`]); a declaration of
    /// another type serves it no more than none does. Turns red if such a
    /// send is told as an output without the declaration, is put on the
    /// session's own queue, or is refused under a name that says no type.
    #[test]
    fn a_send_of_a_type_no_host_is_declared_to_serve_is_refused_as_the_type() {
        let unserved = Construct::UnservedSend("x-desk-console".to_string()).to_string();
        assert!(
            unserved.starts_with(&crate::host_processor_analyzer::unserved_send(
                "x-desk-console"
            )),
            "{unserved}"
        );
        assert!(unserved.starts_with("a <send> of type `x-desk-console`"));
        let declarations: [&[&str]; 2] = [&[], &["x-other-console"]];
        for served in declarations {
            let mut found = refused(&console_served_by(served), Options::default());
            found.sort();
            assert_eq!(
                found,
                [
                    format!("transition 0 of state `answered`: {unserved}"),
                    format!("transition 0 of state `waiting`: {unserved}"),
                ],
                "{served:?}"
            );
        }
    }

    /// docs/adr/0214, D2's table, of a send by a processor the host serves:
    /// its target is the host's to read, so one that would name a session to
    /// the SCXML Event I/O Processor is told as written, and one that waits
    /// is pending among the session's delayed sends as any send out of the
    /// session that waits is, the output it tells when due by that
    /// processor. Turns red if the target of such a send is refused as
    /// naming a session, a send that waits is refused or told as one made at
    /// once, or its output loses its processor.
    #[test]
    fn a_send_by_a_processor_the_host_serves_keeps_its_target_and_its_delay() {
        let altered = |alter: &dyn Fn(&mut Action)| {
            let mut model = console_served_by(&["x-desk-console"]);
            alter(
                &mut model
                    .states
                    .get_mut("answered")
                    .expect("the state answered")
                    .transitions[0]
                    .actions[0],
            );
            model
        };
        let named = written_sends(&altered(&|send: &mut Action| {
            send.target = "#_scxml_other".to_string();
        }));
        assert!(
            named.contains(&Sent {
                to: "#_scxml_other".to_string(),
                via: "x-desk-console".to_string(),
                event: "console.note".to_string(),
            }),
            "{named:?}"
        );
        let waits = write(
            &altered(&|send: &mut Action| send.delay = "1s".to_string()),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        assert!(waits.tables.delays);
        let text = format!("{}{}", waits.text, waits.flat);
        for expected in [
            "CalledLater(data, ".to_string(),
            "Variant(\"Send\", [to |-> \"board\", via |-> \"x-desk-console\", event |-> "
                .to_string(),
            format!(", Absent, {})", static_terms::code_points("1s")),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            !text.contains("Called(data, Variant(\"Send\", [to |-> \"board\""),
            "a send that waits is told at once in\n{text}"
        );
    }

    /// The sends out of the session the model of `model` names.
    fn written_sends(model: &SCXMLModel) -> BTreeSet<Sent> {
        write(model, "doc.scxml", Options::default())
            .expect("a model")
            .tables
            .sends
    }

    /// A session that says the ledger's answer into its journal as a fact,
    /// which it applies: the shape of the fact of
    /// `tests/fixtures/formal_properties/sends_desk.scxml`, whose schemas it
    /// imports.
    const SAYS: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <sce:import kind="event-schema" src="sends_reserved.scxml" as="Reserved"/>
        <sce:import kind="event-schema" src="sends_settled.scxml" as="Settled"/>
        <datamodel>
            <data id="granted" sce:type="bool" expr="false"/>
        </datamodel>
        <state id="idle">
            <transition event="ledger.reserved">
                <send type="sce:journal" event="desk.settled">
                    <param name="seat" expr="_event.data.seat"/>
                    <param name="granted" expr="_event.data.granted"/>
                </send>
            </transition>
            <transition event="desk.settled">
                <assign location="granted" expr="_event.data.granted"/>
            </transition>
        </state>
    </scxml>"##;

    /// docs/adr/0214, D5: a fact said into the journal is the event on the
    /// internal queue, as a `<raise>` puts it, and one output among the
    /// step's calls, to no target by the journal's processor, with the event
    /// and its data; the tables name it among the document's sends, and the
    /// type invariant holds an output to it. Turns red if the fact is refused
    /// as a send of another type, raised with no output told, told with no
    /// event raised, or told as a send to a target.
    #[test]
    fn a_fact_said_into_the_journal_is_an_output_and_the_event_it_raises() {
        let written = write(
            &fixture_text("formal_properties", SAYS),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        assert_eq!(
            written.tables.sends,
            BTreeSet::from([Sent {
                to: String::new(),
                via: "sce:journal".to_string(),
                event: "desk.settled".to_string(),
            }])
        );
        let text = format!("{}{}", written.text, written.flat);
        let told = r#"VariantGetUnsafe("Send", c)"#;
        for expected in [
            "block = \"states.idle.transitions[0]\" -> Effect(data, \
             <<Variant(\"Ev_desk_2esettled\", [seat |-> "
                .to_string(),
            ".granted])>>, <<>>, <<>>, <<Variant(\"Send\", [to |-> \"\", via |-> \
             \"sce:journal\", event |-> Variant(\"Ev_desk_2esettled\", [seat |-> "
                .to_string(),
            ".granted])])>>)".to_string(),
            format!(
                "DocCallOK(c) == (VariantTag(c) = \"Send\" /\\ (({told}.to = \"\" /\\ \
                 {told}.via = \"sce:journal\" /\\ VariantTag({told}.event) = \
                 \"Ev_desk_2esettled\")) /\\ DocEventOK({told}.event))\n"
            ),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            !text.contains("Raised(data, Variant(\"Ev_desk_2esettled\""),
            "{text}"
        );
    }

    /// docs/adr/0214, D5: an entry of the journal has no target, no delay,
    /// no id and no pair but a `<param>`'s, and a fact that names one is
    /// refused by name, as is a type an expression computes. Where a document
    /// is read each is refused already, so they are made here on a parsed
    /// document. Turns red if such a fact is told as an entry all the same,
    /// its target or its delay dropped in silence.
    #[test]
    fn a_fact_that_names_what_no_entry_has_is_refused_by_name() {
        let refusal = |alter: &dyn Fn(&mut Action)| {
            let mut model = fixture_text("formal_properties", SAYS);
            alter(
                &mut model
                    .states
                    .get_mut("idle")
                    .expect("the state idle")
                    .transitions[0]
                    .actions[0],
            );
            refused(&model, Options::default())
        };
        let named =
            |part: &'static str| format!("transition 0 of state `idle`: {}", Construct::Send(part));
        // A change made to the send, and the part of it the refusal names.
        type SendChange<'a> = (&'a dyn Fn(&mut Action), &'static str);
        let cases: [SendChange; 4] = [
            (
                &|send: &mut Action| send.target = "#ledger".to_string(),
                JOURNAL_PART,
            ),
            (
                &|send: &mut Action| send.delay = "1s".to_string(),
                JOURNAL_PART,
            ),
            (
                &|send: &mut Action| send.id = "kept".to_string(),
                JOURNAL_PART,
            ),
            (
                &|send: &mut Action| send.typeexpr = "'sce:journal'".to_string(),
                "a type other than the SCXML Event I/O Processor",
            ),
        ];
        for (alter, part) in cases {
            let found = refusal(alter);
            assert_eq!(found, [named(part)], "{part}");
        }
    }

    /// docs/adr/0240, D5: a send that names the request it answers
    /// (`sce:answers`) is refused by name, since no event of the model carries
    /// a wire id. Made here on a parsed document, as the facts above are. Turns
    /// red if the attribute is dropped in silence and the send told as one that
    /// names no request.
    #[test]
    fn a_send_that_names_the_request_it_answers_is_refused_by_name() {
        let mut model = fixture_text("formal_properties", SAYS);
        model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[0]
            .actions[0]
            .answers = "'kept'".to_string();
        assert_eq!(
            refused(&model, Options::default()),
            [format!(
                "transition 0 of state `idle`: {}",
                Construct::Send("a sce:answers")
            )]
        );
    }

    /// docs/adr/0238, step 8: an observation (`sce:origin` on a send of the
    /// journal) is refused by name. Made here on a parsed document, as the facts
    /// above are. Turns red if the origin is dropped in silence and the
    /// observation told as a fact, whose event the machine would take.
    #[test]
    fn an_observation_said_into_a_stream_is_refused_by_name() {
        let mut model = fixture_text("formal_properties", SAYS);
        let said = &mut model
            .states
            .get_mut("idle")
            .expect("the state idle")
            .transitions[0]
            .actions[0];
        said.observed_origin = "'a1'".to_string();
        said.observed_version = "'1'".to_string();
        assert_eq!(
            refused(&model, Options::default()),
            [format!(
                "transition 0 of state `idle`: {}",
                Construct::Send("a sce:origin")
            )]
        );
    }

    /// An event the environment gives that carries data is refused where the
    /// exploration names no value of its fields (docs/adr/0115, D15). Turns
    /// red if it is let in as an event that carries none.
    #[test]
    fn an_event_from_outside_with_data_is_refused_by_name() {
        let outside = ["calendar.member".to_string()];
        let found = refused(
            &static_fixture(MEMBER),
            Options {
                events: &outside,
                ..Options::default()
            },
        );
        assert_eq!(
            found,
            [format!(
                "the events the environment gives: {}",
                Construct::OutsideData("calendar.member".to_string())
            )]
        );
    }

    /// The values the environment gives a document that reads them
    /// (docs/adr/0115, D15): a value the deployment supplies, chosen at the
    /// start alone from the records the exploration names; a `bool` input and
    /// an input of a declared range, named nothing, chosen at every turn from
    /// every value; and an event from outside with a byte string in its data,
    /// one value of the module's events for each record the exploration
    /// names, the byte string written in hexadecimal. The flat module chooses
    /// them at Init and as a turn opens. Turns red if a value the deployment
    /// supplies is chosen again at a later turn, an input is held at one
    /// value, a record or a byte string is written otherwise than its fields
    /// and its bytes, a named set is not a bound, or a whole one is.
    #[test]
    fn the_environment_gives_the_values_the_exploration_names() {
        let document = static_fixture(GIVEN);
        let outside = ["framed.taken".to_string()];
        let payloads = [ExploredValues {
            name: "framed.taken".to_string(),
            values: vec![
                r#"{"sensor": 2, "frame": {"hex": ""}}"#.to_string(),
                r#"{"sensor": 1, "frame": {"hex": "023E80"}}"#.to_string(),
            ],
            line: None,
        }];
        let deployed = [ExploredValues {
            name: "limits".to_string(),
            values: vec![r#"{"max_rows": 2, "label": "a"}"#.to_string()],
            line: None,
        }];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &payloads,
                    deployed: &deployed,
                    sampled: &[],
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            "DocSample(start, d) ==\n    {[d EXCEPT !.limits = ",
            " \\in (IF start THEN {[max_rows |-> 2, label |-> <<97>>]} ELSE {d.limits}),",
            " \\in BOOLEAN,",
            " \\in 0..3}",
            "    /\\ datamodel \\in DocSample(TRUE, Unstarted.data)\n",
            "TurnOpened == IF Settled THEN DocSample(FALSE, datamodel) ELSE {datamodel}",
            "    /\\ datamodel' \\in TurnOpened\n",
            "RefSample(start, data) ==\n    DocSample(start, data)",
            "    Sample <- RefSample",
            "limits |-> [max_rows |-> 0, label |-> <<>>]",
            "ready |-> FALSE",
            "level |-> 0",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert_eq!(
            model.tables.outside.get("framed.taken"),
            Some(&vec![
                "Variant(\"Ev_framed_2etaken\", [sensor |-> 1, frame |-> <<2, 62, 128>>])"
                    .to_string(),
                "Variant(\"Ev_framed_2etaken\", [sensor |-> 2, frame |-> <<>>])".to_string(),
            ])
        );
        assert_eq!(
            model.tables.chosen,
            [
                ("limits".to_string(), Chosen::Deployed),
                ("ready".to_string(), Chosen::Sampled),
                ("level".to_string(), Chosen::Sampled),
            ]
        );
        assert_eq!(
            model.tables.bounds,
            [
                "the data of the event `framed.taken` the exploration names (2)",
                "the values of `limits` the exploration names (1)",
            ]
        );
        assert!(!text.contains("d.ready}"), "{text}");
        assert!(!text.contains("d.level}"), "{text}");
    }

    /// What of the values an exploration names is not as the document is
    /// (docs/adr/0115, D15) is a problem of the exploration, each by the set
    /// it is named in: a value outside the range an input declares, a byte
    /// string past its bound, a set for a value the document does not
    /// declare the deployment supplies, and one for an event that comes from
    /// outside in no run. A value the deployment supplies of a kind no run
    /// explores whole, named nothing, is refused by name. Turns red if any is
    /// let through, or read as a refusal of the document.
    #[test]
    fn a_value_the_exploration_names_outside_its_kind_is_refused() {
        let document = static_fixture(GIVEN);
        let outside = ["framed.taken".to_string()];
        let payloads = [
            ExploredValues {
                name: "framed.taken".to_string(),
                values: vec![r#"{"sensor": 1, "frame": {"hex": "000102030405060708"}}"#.to_string()],
                line: Some(7),
            },
            ExploredValues {
                name: "elsewhere".to_string(),
                values: vec!["{}".to_string()],
                line: None,
            },
        ];
        let deployed = [
            ExploredValues {
                name: "limits".to_string(),
                values: vec![r#"{"max_rows": 2, "label": "a"}"#.to_string()],
                line: None,
            },
            ExploredValues {
                name: "taken".to_string(),
                values: vec!["1".to_string()],
                line: None,
            },
        ];
        let sampled = [ExploredValues {
            name: "level".to_string(),
            values: vec!["7".to_string()],
            line: Some(9),
        }];
        let found = write(
            &document,
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &payloads,
                    deployed: &deployed,
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        );
        match found {
            Err(FormalError::Declaration { manifest, problems }) => {
                assert_eq!(manifest, "exploration.scxml");
                assert_eq!(
                    problems,
                    [
                        "the data of the event `framed.taken` (line 7): the field `frame` of \
                         `framed.taken`: {\"hex\":\"000102030405060708\"} is 9 bytes long, past \
                         the 8 of bytes[8]",
                        "values are named for the data of the event `elsewhere`, which comes \
                         from outside in no run of the exploration",
                        "the values of `level` (line 9): 7 is outside the range 0..3 `level` \
                         declares",
                        "values are named for `taken`, which is no <data> the deployment \
                         supplies (sce:from=\"deployment\")",
                    ]
                );
            }
            other => panic!("expected problems of the exploration, got {other:?}"),
        }
        let unnamed = refused(&static_fixture(GIVEN), Options::default());
        assert!(
            unnamed.contains(&format!("the <data> `limits`: a <data> with {DEPLOYED}")),
            "{unnamed:#?}"
        );
        assert!(
            !unnamed
                .iter()
                .any(|refusal| refusal.contains("`ready`") || refusal.contains("`level`")),
            "{unnamed:#?}"
        );
    }

    /// docs/adr/0172, D6: the turn's instant is held under its own field of
    /// the datamodel, starting at 0, and chosen as each turn opens from the
    /// moments the exploration names, never below the last turn's; the
    /// moments are a bound, and every read of `_x.now_ms` reads the field.
    /// Turns red if a read of the instant is refused where moments are
    /// named, the instant is chosen below the last moment or held at one,
    /// its moments are no bound, or it is said apart from no data of a step.
    #[test]
    fn the_turns_instant_is_chosen_from_the_moments_the_exploration_names() {
        let document = static_fixture(INSTANT_READ);
        let outside = ["tick".to_string(), "seen".to_string()];
        let sampled = [ExploredValues {
            name: crate::forge::expr::TURN_INSTANT.to_string(),
            values: vec!["250".to_string(), "0".to_string(), "100".to_string()],
            line: Some(4),
        }];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &[],
                    deployed: &[],
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            "DocSample(start, d) ==\n    {[d EXCEPT !._x_now_ms = ",
            " \\in {0, 100, 250} : ",
            " >= d._x_now_ms}}",
            "_x_now_ms |-> 0",
            "data._x_now_ms",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert_eq!(
            model.tables.chosen,
            [(INSTANT_DATA.to_string(), Chosen::Instant)]
        );
        assert_eq!(
            model.tables.bounds,
            ["the moments of `_x.now_ms` the exploration names (3)"]
        );
        let typed = model.tables.typed.expect("the data's kinds");
        assert_eq!(
            typed.last(),
            Some(&(
                INSTANT_DATA.to_string(),
                Held::Integer(Width {
                    signed: false,
                    bits: 64
                })
            ))
        );
    }

    /// docs/adr/0172, D6: moments named for a document that reads no
    /// instant are a problem of the exploration, and no `<data>` takes the
    /// id the instant is held under, a document that declares one being
    /// refused where it is read (docs/adr/0213). Turns red if either is let
    /// through, or the field is named as a variable may be.
    #[test]
    fn the_field_of_the_instant_is_no_data_and_its_moments_are_read() {
        let sampled = [ExploredValues {
            name: crate::forge::expr::TURN_INSTANT.to_string(),
            values: vec!["0".to_string()],
            line: Some(4),
        }];
        let unread = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                version="1.0" datamodel="sce-static" initial="a">
            <datamodel>
                <data id="count" sce:type="uint8" expr="0"/>
            </datamodel>
            <state id="a"/>
        </scxml>"#,
        );
        match write(
            &unread,
            "doc.scxml",
            Options {
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &[],
                    deployed: &[],
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        ) {
            Err(FormalError::Declaration { manifest, problems }) => {
                assert_eq!(manifest, "exploration.scxml");
                assert_eq!(
                    problems,
                    [
                        "moments are named for `_x.now_ms` (line 4), which the document does \
                      not read"
                    ]
                );
            }
            other => panic!("expected a problem of the exploration, got {other:?}"),
        }
        let taken = INSTANT_READ.replace(
            r#"<data id="late" sce:type="bool" expr="false"/>"#,
            &format!(
                r#"<data id="late" sce:type="bool" expr="false"/>
            <data id="{INSTANT_DATA}" sce:type="uint64" expr="0"/>"#
            ),
        );
        assert_refused_as_no_variable(&taken, INSTANT_DATA);
    }

    /// A document that reads the turn's instant in a condition and in an
    /// assignment.
    const INSTANT_READ: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="open">
        <datamodel>
            <data id="opened_ms" sce:type="uint64" expr="0"/>
            <data id="late" sce:type="bool" expr="false"/>
        </datamodel>
        <state id="open">
            <transition event="tick" cond="_x.now_ms &gt;= opened_ms + 100" type="internal">
                <assign location="late" expr="true"/>
            </transition>
            <transition event="seen" type="internal">
                <assign location="opened_ms" expr="_x.now_ms"/>
            </transition>
        </state>
    </scxml>"#;

    /// A document that reads a value the deployment supplies, two inputs and
    /// an event from outside whose data holds a byte string.
    const GIVEN: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <sce:import kind="event-schema" src="schema_framed.scxml" as="Framed"/>
        <sce:import kind="event-schema" src="schema_server_limits.scxml" as="ServerLimits"/>
        <datamodel>
            <data id="limits" sce:type="record:ServerLimits" sce:from="deployment"/>
            <data id="ready" sce:type="bool" sce:direction="in"/>
            <data id="level" sce:type="int32" sce:direction="in" sce:range-min="0" sce:range-max="3"/>
            <data id="taken" sce:type="uint32" expr="0"/>
            <data id="last" sce:type="bytes[8]" expr="''"/>
        </datamodel>
        <state id="a">
            <transition event="framed.taken" cond="ready &amp;&amp; level &lt; 2 &amp;&amp; taken &lt; limits.max_rows" type="internal">
                <assign location="taken" expr="taken + 1"/>
                <assign location="last" expr="_event.data.frame"/>
            </transition>
        </state>
    </scxml>"#;

    /// A document that calls three algorithms of the fixtures of the formal
    /// properties: one in a condition over a byte string of no stated bound,
    /// one that walks a byte string, and one, in a block, that builds a byte
    /// string by appends and a loop of a stated max-iter.
    const CALLS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <sce:import kind="algorithm" src="cantp_pci_type.scxml" as="PciType"/>
        <sce:import kind="algorithm" src="cantp_tester_present.scxml" as="TesterPresent"/>
        <sce:import kind="algorithm" src="cantp_flow_control.scxml" as="FlowControl"/>
        <datamodel>
            <data id="frame" sce:type="bytes[8]" expr="''"/>
            <data id="sent" sce:type="bytes[8]" expr="''"/>
        </datamodel>
        <state id="a">
            <transition event="go" cond="PciType(frame) === 1 &amp;&amp; !TesterPresent(frame)" type="internal">
                <assign location="sent" expr="FlowControl(0, 8)"/>
            </transition>
        </state>
    </scxml>"#;

    /// The path [`fixture_text`] reads a text of the directory `dir` as.
    fn fixture_path(dir: &str) -> String {
        format!(
            "{}/tests/fixtures/{dir}/formal_model.scxml",
            crate::PACKAGE_DIR
        )
    }

    /// docs/adr/0156, D17: an algorithm a document calls is the operator its
    /// body is, written once in the flat module before the tables, and a call
    /// of it is the operator's answer of the arguments: a byte of a byte
    /// string read as every lane reads it, a walk over a byte string a fold
    /// over the bytes it holds, an append held to the buffer's bound, and
    /// a loop a fold of one pass more than its max-iter, the last failing
    /// `loop-passes` (docs/adr/0169, D2), and a buffer returned by its name
    /// whole, as every lane returns it. Turns red if a call is refused
    /// (`static_terms::call`), an operator is written without its type, a
    /// loop's fold loses its bound (`Body::folded`), a walk is given a count
    /// of passes of its own (`Body::foreach`), or a buffer returned by name
    /// is judged as a value (`Body::returned_whole`).
    #[test]
    fn an_algorithm_a_document_calls_is_the_operator_its_body_is() {
        let written = write(
            &fixture_text("formal_properties", CALLS),
            &fixture_path("formal_properties"),
            Options::default(),
        )
        .expect("a model");
        for expected in [
            "\\* @type: (Seq(Int)) => Ok(Int) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_cantp_pci_type(",
            "\\* @type: (Seq(Int)) => Ok(Bool) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_cantp_tester_present(",
            "\\* @type: (Int, Int) => Ok(Seq(Int)) | Fail(Str) | Beyond(UNIT);\n\
             DocAlgorithm_cantp_flow_control(",
            "ByteAt(",
            ".vars.frame, DocState",
            "Shr(\"uint8\", ValueOf(",
            "EXCEPT !.vars.b = DocTurn",
            "IN FoldSeqLeftStrict(DocLoop",
            ".vars.frame).at)",
            "Appended(8, ",
            "Fail(LoopPasses)",
            ", 6, [at |-> Ok(",
            "DocAlgorithm_cantp_pci_type(data.frame)",
            "DocAlgorithm_cantp_tester_present(data.frame)",
            "DocAlgorithm_cantp_flow_control(0, 8)",
        ] {
            assert!(
                written.flat.contains(expected),
                "missing {expected:?} in\n{}",
                written.flat
            );
        }
        // Written once, in the flat module alone.
        assert_eq!(
            written
                .flat
                .matches("DocAlgorithm_cantp_flow_control(DocArg")
                .count(),
            1,
            "{}",
            written.flat
        );
        assert!(
            !written.text.contains("DocAlgorithm_cantp_pci_type(Doc"),
            "{}",
            written.text
        );
        // No recursion, and no fold but Values.tla's strict ones.
        for word in [
            "RECURSIVE",
            "CHOOSE",
            "ApaFoldSeqLeft",
            "FoldSeqLeft(",
            ", 8, [at |-> Ok(",
        ] {
            assert!(!written.flat.contains(word), "{word} in\n{}", written.flat);
        }
    }

    /// An algorithm a call names that cannot be read is refused by its source,
    /// read from a directory the fixtures are not in. Turns red if an
    /// algorithm that cannot be read is left out of the refusal
    /// (`Translator::imported`).
    #[test]
    fn a_call_of_an_algorithm_that_cannot_be_read_is_refused_by_its_source() {
        // Read from a directory the fixtures are not in, none of them is found.
        let unread = refused(
            &fixture_text("formal_properties", CALLS),
            Options::default(),
        );
        assert!(
            unread.iter().any(|refusal| refusal.contains(
                "a call of `PciType`: the algorithm `cantp_pci_type.scxml` cannot be read"
            )),
            "{unread:#?}"
        );
    }

    /// docs/adr/0156, D17, over the fixtures every lane runs: a document that
    /// hands an algorithm a record or a list it keeps has its model, the call
    /// the operator's answer of the record and of the list as the datamodel
    /// holds them, though the algorithm builds a record local or walks the
    /// list. Turns red if a call of such an algorithm is refused where it is
    /// written (`algorithm_terms`' `Body::built` and `Body::foreach_sequence`), or
    /// a list is handed otherwise than as the `<data>` it is.
    #[test]
    fn a_document_hands_an_algorithm_a_record_and_a_list_it_keeps() {
        for (fixture, expected) in [
            (
                "static_record_call.scxml",
                [
                    "DocAlgorithm_ledger_larger(data.best, ",
                    "DocAlgorithm_ledger_line(",
                ],
            ),
            (
                "static_list_call.scxml",
                [
                    "DocAlgorithm_ledger_has(data.entries, ",
                    "DocAlgorithm_ids_above(",
                ],
            ),
        ] {
            let written = write(
                &static_file(fixture),
                &fixture_path("static_datamodel"),
                Options::default(),
            )
            .unwrap_or_else(|refused| panic!("{fixture}: {refused:?}"));
            let text = format!("{}{}", written.text, written.flat);
            for part in expected {
                assert!(
                    text.contains(part),
                    "{fixture}: missing {part:?} in\n{text}"
                );
            }
        }
    }

    /// docs/adr/0156, D17: a call that hands an algorithm the item of a loop
    /// over records is the operator's answer of the item as the fold names
    /// it, the record every lane's judge holds the item as in the loop's
    /// body. Turns red if the item of a loop is no record a call in its body
    /// hands over (`Writer::loop_records`), or is read as a `<data>`.
    #[test]
    fn a_call_hands_an_algorithm_the_item_of_a_loop_over_records() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="open">
                <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
                <sce:import kind="algorithm" src="algorithm_ledger_amount.scxml" as="AmountOf"/>
                <datamodel>
                    <data id="entries" sce:type="list&lt;record:Entry&gt;[8]"/>
                    <data id="total" sce:type="int32" expr="0"/>
                </datamodel>
                <state id="open">
                    <transition event="go" type="internal">
                        <foreach array="entries" item="row">
                            <assign location="total" expr="total + AmountOf(row)"/>
                        </foreach>
                    </transition>
                </state>
            </scxml>"#,
        );
        let written = write(
            &document,
            &fixture_path("static_datamodel"),
            Options::default(),
        )
        .unwrap_or_else(|refused| panic!("{refused:?}"));
        let text = format!("{}{}", written.text, written.flat);
        assert!(
            text.contains("DocAlgorithm_ledger_amount(DocItem"),
            "{text}"
        );
    }

    /// docs/adr/0156, D17: a call that hands an algorithm what no variable
    /// of the type it takes holds is refused where it is written, in the
    /// words every lane's judge refuses it in, and typed no further. That
    /// judge refuses such a document where it is read, so the call is
    /// written into a document read whole. Turns red if the call is typed as
    /// the document writes it, under a name no scope declares.
    #[test]
    fn a_call_the_document_cannot_make_is_refused_as_the_judge_refuses_it() {
        let mut document = static_file("static_record_call.scxml");
        let assign = document
            .states
            .get_mut("open")
            .and_then(|state| state.transitions.first_mut())
            .and_then(|taken| {
                taken
                    .actions
                    .iter_mut()
                    .find(|action| action.expr.starts_with("Larger("))
            })
            .expect("the assignment of the call");
        assign.expr = "Larger(large, _event.data)".to_string();
        let found = match write(
            &document,
            &fixture_path("static_datamodel"),
            Options::default(),
        ) {
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            other => panic!("expected the document refused, got {other:?}"),
        };
        assert!(
            found.iter().any(|refusal| refusal.contains(
                "`Larger(large, _event.data)`: a call of `Larger`: `large` is not a record \
                 variable"
            )),
            "{found:#?}"
        );
    }

    /// docs/adr/0156, D17: a call of an algorithm that the judge types under
    /// the name of how its arguments are held (`state_call_name`) is read as
    /// the call of that algorithm. The census of 2026-12-09 found every such call
    /// refused as "X is not provided ... Available: X__v": a list handed in a
    /// guard with `&&` and `!` (`Has__v`), and an algorithm that takes only a
    /// value of an enum besides scalars, whose name codes nothing (`Settles__`).
    /// Turns red if the model types the call as written, or looks its algorithm
    /// up under the name the rewrite gives it (`static_terms::call`'s
    /// `reading.state.alias`).
    #[test]
    fn a_call_is_the_algorithms_whatever_name_the_judge_types_it_under() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="open">
                <sce:import kind="event-schema" src="schema_entry.scxml" as="Entry"/>
                <sce:import kind="enum" src="enum_item_status.scxml" as="Status"/>
                <sce:import kind="algorithm" src="algorithm_ledger_has.scxml" as="Has"/>
                <sce:import kind="algorithm" src="algorithm_ledger_settles.scxml" as="Settles"/>
                <datamodel>
                    <data id="entries" sce:type="list&lt;record:Entry&gt;[8]"/>
                    <data id="status" sce:type="enum:Status" expr="Status.open"/>
                    <data id="vetted" sce:type="bool" expr="false"/>
                </datamodel>
                <state id="open">
                    <transition event="ledger.entry" type="internal"
                            cond="status === Status.done &amp;&amp; !Has(entries, _event.data.id)">
                        <assign location="vetted" expr="Settles(status, _event.data.amount)"/>
                    </transition>
                </state>
            </scxml>"#,
        );
        let written = write(
            &document,
            &fixture_path("static_datamodel"),
            Options::default(),
        )
        .unwrap_or_else(|refused| panic!("{refused:?}"));
        let text = format!("{}{}", written.text, written.flat);
        for part in [
            "DocAlgorithm_ledger_has(data.entries, ",
            "DocAlgorithm_ledger_settles(data.status, ",
        ] {
            assert!(text.contains(part), "missing {part:?} in\n{text}");
        }
        for renamed in ["Has__v(", "Settles__("] {
            assert!(!text.contains(renamed), "{renamed:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: a value of an enum is its variant's name, compared
    /// by equality alone, and the enum's variants in their declared order are
    /// the predicate of its `<data>`. Turns red if a variant is written as the
    /// integer it is carried as, or the predicate loses a variant.
    #[test]
    fn a_value_of_an_enum_is_its_variants_name() {
        let text = both(&static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="enum" src="enum_take_kind.scxml" as="TakeKind"/>
                <datamodel>
                    <data id="kind" sce:type="enum:TakeKind" expr="TakeKind.taken"/>
                </datamodel>
                <state id="a">
                    <transition event="go" cond="kind === TakeKind.duplicate" type="internal">
                        <assign location="kind" expr="TakeKind.no_room"/>
                    </transition>
                </state>
            </scxml>"#,
        ));
        for expected in [
            "DocData0 == [kind |-> \"taken\"]",
            "block = \"datamodel\" -> Unchanged([data EXCEPT !.kind = \"taken\"])",
            "cond = \"kind === TakeKind.duplicate\" -> Holds((data.kind = \"duplicate\"))",
            "Unchanged([data EXCEPT !.kind = \"no_room\"])",
            "@typeAlias: data = {kind: Str};",
            "DocDataOK(d) == d.kind \\in {\"taken\", \"duplicate\", \"no_room\"}",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// A `sce-static` document of a record, a union and an optional value
    /// among the fixtures of the static data model: each built where it is
    /// declared, read, and written in place.
    const COMPOSITE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <sce:import kind="event-schema" src="shape_rect.scxml" as="Rect"/>
        <sce:import kind="enum" src="enum_take_kind.scxml" as="TakeKind"/>
        <sce:import kind="event-schema" src="schema_take_duplicate.scxml" as="Duplicate"/>
        <sce:import kind="union" src="union_take_result.scxml" as="TakeResult"/>
        <datamodel>
            <data id="panel" sce:type="record:Rect">
                <sce:set name="width" expr="1"/>
                <sce:set name="height" expr="2"/>
            </data>
            <data id="took" sce:type="union:TakeResult">
                <sce:set name="kind" expr="TakeKind.duplicate"/>
                <sce:set name="last" expr="3"/>
            </data>
            <data id="due" sce:type="optional&lt;uint8&gt;" expr="null"/>
            <data id="days" sce:type="uint8" expr="0"/>
        </datamodel>
        <state id="a">
            <transition event="grow" type="internal">
                <assign location="panel.width" expr="panel.width + 1"/>
            </transition>
            <transition event="plan" type="internal">
                <assign location="due" expr="7"/>
            </transition>
            <transition event="read" type="internal">
                <if cond="took.kind === TakeKind.duplicate">
                    <assign location="took.last" expr="took.last + 1"/>
                </if>
            </transition>
            <transition event="count" type="internal">
                <assign location="days" expr="due ?? 0"/>
            </transition>
            <transition event="check" type="internal">
                <if cond="due !== null">
                    <assign location="days" expr="due.value"/>
                </if>
            </transition>
        </state>
    </scxml>"#;

    /// docs/adr/0156, D17: a record is a record of TLA+ of its schema's
    /// fields, a union the variant of its case (`Case_` and the variant's
    /// name) carrying the record of that case, and an optional value `Absent`
    /// or `Present` of its value; each starts as its kind's start value, is
    /// built where it is declared from its `<sce:set>` children or its
    /// `expr`, has its predicate and its type, and is written in place. A
    /// union's tag reads back as its variant's name, a field of its case is
    /// read and written where a test proves the case, an optional value is
    /// tested through `IsPresent` and read through its `Present` value, and a
    /// value of `T` stored where an `optional<T>` is held is `Present` of
    /// it. Turns red if a kind is refused, a field is written by replacing its
    /// whole record, a union's tag is read as its carried integer, an absent
    /// value is compared with a present one by `=`, a `??` drops its
    /// fallback, or a kind's predicate or type changes.
    #[test]
    fn a_record_a_union_and_an_optional_value_have_their_forms() {
        let model =
            write(&static_fixture(COMPOSITE), "doc.scxml", Options::default()).expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        let tag = "(CASE VariantTag(data.took) = \"Case_taken\" -> \"taken\" [] \
                   VariantTag(data.took) = \"Case_duplicate\" -> \"duplicate\" [] \
                   VariantTag(data.took) = \"Case_no__room\" -> \"no_room\")";
        for expected in [
            "DocData0 == [panel |-> [width |-> 0, height |-> 0], took |-> \
             Variant(\"Case_taken\", UNIT), due |-> Absent, days |-> 0]"
                .to_string(),
            "Unchanged([data EXCEPT !.panel = [width |-> 1, height |-> 2]])".to_string(),
            " EXCEPT !.took = Variant(\"Case_duplicate\", [last |-> 3])])".to_string(),
            " EXCEPT !.due = Absent])".to_string(),
            "@typeAlias: data = {panel: {height: Int, width: Int}, took: Case_taken(UNIT) | \
             Case_duplicate({last: Int}) | Case_no__room(UNIT), due: Absent(UNIT) | \
             Present(Int), days: Int};"
                .to_string(),
            "DocDataOK(d) == (InWidth(\"uint16\", d.panel.width) /\\ InWidth(\"uint16\", \
             d.panel.height)) /\\ (VariantTag(d.took) \\in {\"Case_taken\", \"Case_duplicate\", \
             \"Case_no__room\"} /\\ (VariantTag(d.took) = \"Case_duplicate\" => \
             (InWidth(\"uint64\", VariantGetUnsafe(\"Case_duplicate\", d.took).last)))) /\\ \
             (IsPresent(d.due) => InWidth(\"uint8\", VariantGetUnsafe(\"Present\", d.due))) \
             /\\ InWidth(\"uint8\", d.days)"
                .to_string(),
            // A field of a record is written in place, its record kept.
            "Computed(data, Add(\"uint16\", data.panel.width, 1), DocGot".to_string(),
            " == Unchanged([data EXCEPT !.panel = [data.panel EXCEPT !.width = DocGot".to_string(),
            "Unchanged([data EXCEPT !.due = Present(7)])".to_string(),
            format!("Ok(({tag} = \"duplicate\"))"),
            // The case's field, read and written where the test proves it.
            ".took = Variant(\"Case_duplicate\", [VariantGetUnsafe(\"Case_duplicate\", Doc"
                .to_string(),
            ".took) EXCEPT !.last = DocGot".to_string(),
            "Add(\"uint64\", VariantGetUnsafe(\"Case_duplicate\", DocThen".to_string(),
            // `??`: the value where it is present, the fallback where not.
            "Store(\"uint8\", (IF IsPresent(data.due) THEN VariantGetUnsafe(\"Present\", \
             data.due) ELSE 0))"
                .to_string(),
            "Ok(IsPresent(data.due))".to_string(),
            ".due)])".to_string(),
            "EXCEPT !.days = VariantGetUnsafe(\"Present\", Doc".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        let typed = model.tables.typed.expect("the data's kinds");
        assert_eq!(
            typed
                .iter()
                .find(|(id, _)| id == "due")
                .map(|(_, held)| held),
            Some(&Held::Optional(Box::new(Held::Integer(Width {
                signed: false,
                bits: 8
            }))))
        );
        assert!(
            matches!(
                typed.iter().find(|(id, _)| id == "took").map(|(_, held)| held),
                Some(Held::Union { cases, .. }) if cases.len() == 3
                    && cases[1].field("last").is_some()
                    && cases[0].fields.is_none()
            ),
            "{typed:?}"
        );
    }

    /// docs/adr/0156, D17: a place below a `<data>` is written by rebuilding
    /// each value around it: a record with the field replaced, a union in the
    /// case it is in with that case's field replaced, read through a `CASE`
    /// where the tests leave it in more than one case that declares the field,
    /// and an optional record present with its value so replaced. Turns red
    /// if a step replaces a whole value, a union written in place changes its
    /// case, or one of several cases is dropped.
    #[test]
    fn a_place_below_a_data_is_written_by_rebuilding_what_holds_it() {
        let case = |variants: &[&str]| {
            Step::Case(
                variants.iter().map(ToString::to_string).collect(),
                "last".to_string(),
            )
        };
        assert_eq!(
            rebuilt("d.r", &[Step::Field("width".to_string())], "4"),
            "[d.r EXCEPT !.width = 4]"
        );
        assert_eq!(
            rebuilt("d.u", &[case(&["late"])], "5"),
            "Variant(\"Case_late\", [VariantGetUnsafe(\"Case_late\", d.u) EXCEPT !.last = 5])"
        );
        assert_eq!(
            rebuilt("d.u", &[case(&["late", "early"])], "5"),
            "(CASE VariantTag(d.u) = \"Case_late\" -> Variant(\"Case_late\", \
             [VariantGetUnsafe(\"Case_late\", d.u) EXCEPT !.last = 5]) [] \
             VariantTag(d.u) = \"Case_early\" -> Variant(\"Case_early\", \
             [VariantGetUnsafe(\"Case_early\", d.u) EXCEPT !.last = 5]))"
        );
        assert_eq!(
            rebuilt(
                "d.o",
                &[Step::Present, Step::Field("width".to_string())],
                "4"
            ),
            "Present([VariantGetUnsafe(\"Present\", d.o) EXCEPT !.width = 4])"
        );
    }

    /// docs/adr/0156, D17: a record is held where each of its fields is, so a
    /// record of a schema with a real field is refused where it is declared
    /// by the kind of that field. Turns red if the record is let through, or
    /// refused as another kind.
    #[test]
    fn a_record_that_holds_a_kind_without_a_form_is_refused_by_that_kind() {
        let found = refused(
            &static_fixture(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="event-schema" src="schema_reading.scxml" as="Reading"/>
                    <datamodel>
                        <data id="reading" sce:type="record:Reading">
                            <sce:set name="sensor" expr="1"/>
                            <sce:set name="value" expr="0.5"/>
                        </data>
                    </datamodel>
                    <state id="a"/>
                </scxml>"#,
            ),
            Options::default(),
        );
        assert_eq!(
            found,
            [format!("the <data> `reading`: {}", Construct::Real)]
        );
    }

    /// docs/adr/0156, D17: a byte string is the sequence of its bytes, held
    /// within its bound: a literal is the sequence of its bytes, a comparison
    /// of byte strings their equality, `len` the length of the sequence, the
    /// predicate of a `bytes[n]` Values.tla's `IsBytes`, and a byte string
    /// stored where a smaller bound is declared fits it or fails
    /// `capacity-exceeded` (Checked.tla's `StoreBytes`); a record of a
    /// schema with a byte-string field holds it so. Turns red if a byte string
    /// is refused as a kind with no form, written as anything but its bytes,
    /// or a wider one stored unchecked, or a narrower one checked.
    #[test]
    fn a_byte_string_is_its_bytes_held_within_its_bound() {
        let text = both(&static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="schema_framed.scxml" as="Framed"/>
                <datamodel>
                    <data id="frame" sce:type="bytes[8]" expr="'ab'"/>
                    <data id="tail" sce:type="bytes[4]" expr="'xy'"/>
                    <data id="size" sce:type="uint32" expr="0"/>
                    <data id="framed" sce:type="record:Framed">
                        <sce:set name="sensor" expr="1"/>
                        <sce:set name="frame" expr="'ab'"/>
                    </data>
                </datamodel>
                <state id="a">
                    <transition event="go" cond="frame === 'ab'" type="internal">
                        <assign location="frame" expr="'abcdefghi'"/>
                    </transition>
                    <transition event="copy" type="internal">
                        <assign location="tail" expr="frame"/>
                        <assign location="frame" expr="tail"/>
                    </transition>
                    <transition event="measure" type="internal">
                        <assign location="size" expr="len(frame)"/>
                    </transition>
                </state>
            </scxml>"#,
        ));
        for expected in [
            "frame |-> <<>>",
            "Unchanged([data EXCEPT !.frame = <<97, 98>>])",
            "cond = \"frame === 'ab'\" -> Holds((data.frame = <<97, 98>>))",
            "StoreBytes(8, <<97, 98, 99, 100, 101, 102, 103, 104, 105>>)",
            "StoreBytes(4, data.frame)",
            "Store(\"uint32\", Len(data.frame))",
            "frame: Seq(Int)",
            "IsBytes(d.frame, 8)",
            "IsBytes(d.tail, 4)",
            "IsBytes(d.framed.frame, 8)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("StoreBytes(8, Doc"), "{text}");
        assert!(!text.contains("StoreBytes(8, data"), "{text}");
    }

    /// docs/adr/0156, D17: a text is its code points, held within its bound
    /// in UTF-8 bytes: a literal is the sequence of its code points, a
    /// comparison of texts is their equality, and the predicate of a
    /// `string[n]` is Values.tla's `IsText`; a record of a schema with a text
    /// field holds it so. Turns red if a text is refused as a kind with no
    /// form, written as anything but its code points, or typed otherwise
    /// than `Seq(Int)`.
    #[test]
    fn a_text_is_its_code_points_compared_by_equality() {
        let text = both(&static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="schema_echo.scxml" as="Echo"/>
                <datamodel>
                    <data id="said" sce:type="string[4]" expr="'hi'"/>
                    <data id="echoed" sce:type="record:Echo">
                        <sce:set name="total" expr="0"/>
                        <sce:set name="ok" expr="false"/>
                        <sce:set name="tag" expr="'café'"/>
                    </data>
                </datamodel>
                <state id="a">
                    <transition event="go" cond="said === 'hi'" type="internal">
                        <assign location="said" expr="'ok'"/>
                    </transition>
                </state>
            </scxml>"#,
        ));
        for expected in [
            "DocData0 == [said |-> <<>>, echoed |-> [total |-> 0, ok |-> FALSE, tag |-> <<>>]]",
            "Unchanged([data EXCEPT !.said = <<104, 105>>])",
            "tag |-> <<99, 97, 102, 233>>",
            "cond = \"said === 'hi'\" -> Holds((data.said = <<104, 105>>))",
            "Unchanged([data EXCEPT !.said = <<111, 107>>])",
            "said: Seq(Int)",
            "tag: Seq(Int)",
            "IsText(d.said, 4)",
            "IsText(d.echoed.tag, 32)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: a text stored where `string[n]` is declared fits
    /// the bound or fails `capacity-exceeded` (Checked.tla's `StoreText`),
    /// unless it is the value of a place of a bound no larger, which fits by
    /// its kind. Turns red if a wider text is stored unchecked, or a narrower
    /// one is checked.
    #[test]
    fn a_text_is_held_to_the_bound_of_the_place_it_is_stored_in() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="short" sce:type="string[2]" expr="''"/>
                    <data id="wide" sce:type="string[8]" expr="'abc'"/>
                </datamodel>
                <state id="a">
                    <transition event="narrow" type="internal">
                        <assign location="short" expr="wide"/>
                    </transition>
                    <transition event="widen" type="internal">
                        <assign location="wide" expr="short"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "Computed(data, StoreText(2, data.wide), DocGot",
            "Unchanged([data EXCEPT !.wide = data.short])",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("StoreText(8,"), "{text}");
    }

    /// SCE_FORGE.md section 3.4.2: a wrapping and a saturating operation are
    /// written as `Checked.tla`'s, each at its operands' width, and never as a
    /// checked operation; the fixture is the one every lane runs. Turns red if
    /// a total operation is refused as a call, or written as another.
    #[test]
    fn a_wrapping_and_a_saturating_operation_are_checked_tlas_own() {
        let text = both(&static_file("static_wrapping_counter.scxml"));
        // Each answers `Beyond` where a run of TLC cuts its integers
        // (Checked.tla's `CutToTLC`), so its statement is `Computed`.
        for expected in [
            "Computed(data, WrappingAdd(\"uint8\", data.ticks, 1), DocGot",
            "Computed(data, SaturatingSub(\"uint8\", data.fuel, 1), DocGot",
            "WrappingSub(\"uint8\", data.ticks, 250)",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: a host call with arguments is the variant of its
    /// operation carrying the record of its arguments, each by its name, and
    /// the call's type names their types. Turns red if an argument is dropped
    /// or the call is refused.
    #[test]
    fn a_call_of_the_host_carries_its_arguments() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>
                <state id="a">
                    <onentry>
                        <sce:action name="show" effect="notice">
                            <sce:arg name="count" expr="n"/>
                            <sce:arg name="big" expr="n &gt;= 3"/>
                        </sce:action>
                    </onentry>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "block = \"onentry a\" -> Called(data, Variant(\"Call_show\", [count |-> data.n, \
             big |-> (data.n >= 3)]))",
            "Call_show({count: Int, big: Bool})",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0108, over the fixture every lane
    /// runs: a list is the sequence of its elements, empty until a statement
    /// appends, typed a `Seq` of its element's type and held under
    /// Values.tla's `IsList`; an append to a full list fails
    /// capacity-exceeded (Checked.tla's `ListAppended`), `len` is its length
    /// and a clear leaves it empty. Turns red if a list is refused as a kind
    /// with no form, an append is written unchecked, or a clear or a `len`
    /// is refused.
    #[test]
    fn a_list_is_its_elements_appended_within_its_bound() {
        let text = both(&static_file("static_list.scxml"));
        for expected in [
            "picked |-> <<>>",
            "ListAppended(3, data.picked, ",
            " == Unchanged([data EXCEPT !.picked = DocGot",
            "cond = \"len(picked) === 3\" -> Holds((Len(data.picked) = 3))",
            "Unchanged([data EXCEPT !.picked = SubSeq(data.picked, 1, 0)])",
            "picked: Seq(Int)",
            "(held_item0) == InWidth(\"uint8\", held_item0) IN IsList(d.picked, 3, DocHeld",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0108, D1 to D4, over the fixture every
    /// lane runs: a map is the sequence of its entries in the order their
    /// keys were first put, held under Map.tla's `IsMap`; a put with no
    /// `outcome` that finds it full fails, `has` and `m[k]` read it by key,
    /// the read of an absent key failing, a remove writes what it did where
    /// an `outcome` names a variable, and a clear leaves it empty. Turns red
    /// if a map is refused as a kind with no form, a put that finds the map
    /// full is written as one that replaces, a read of an absent key is
    /// written as a value, or a remove's outcome is dropped.
    #[test]
    fn a_map_is_its_entries_put_read_and_removed_by_key() {
        let text = both(&static_file("static_map.scxml"));
        for expected in [
            "amounts |-> <<>>",
            "amounts: Seq(<<Int, Int>>)",
            "(held_key0) == InWidth(\"uint32\", held_key0) (* @type: (Int) => Bool; *) DocHeld",
            "(held_value0) == InWidth(\"int32\", held_value0) IN IsMap(d.amounts, 3, DocHeld",
            " == MapPut(data.amounts, ",
            ", 3) IN IF DocPut",
            ".outcome = \"full\" THEN Failed(data, ",
            " ELSE Unchanged([data EXCEPT !.amounts = DocPut",
            "Store(\"uint32\", Len(DocThen",
            "Unchanged([data EXCEPT !.found = MapHas(data.amounts, 7)])",
            "Computed(data, MapGet(data.amounts, 7), DocGot",
            " == MapRemove(data.amounts, 7) IN Unchanged([data EXCEPT !.amounts = DocRemoved",
            ".map, !.removed = DocRemoved",
            "Unchanged([data EXCEPT !.amounts = MapRemove(data.amounts, 9).map])",
            "Unchanged([data EXCEPT !.amounts = MapClear(data.amounts)])",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0108, D4, over the fixture every lane runs: a put that names
    /// a variable for its `outcome` writes what it did there and raises
    /// nothing, a full map left as it was, while a put that names none fails
    /// where the map is full. Turns red if the put with an outcome is
    /// written as one that can fail, or the one without as one that cannot.
    #[test]
    fn a_put_says_what_it_did_where_an_outcome_names_a_variable() {
        let text = both(&static_file("static_map_full.scxml"));
        for expected in [
            ", 2) IN Unchanged([data EXCEPT !.slots = DocPut",
            ".map, !.putResult = DocPut",
            " == MapPut(data.slots, 99, 0, 2) IN IF DocPut",
            "Unchanged([data EXCEPT !.slots = MapRemove(data.slots, 1).map])",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0108, D5, over the fixture every lane
    /// runs: a set is the sequence of its keys in the order they were first
    /// put, held under Map.tla's `IsSet`; a put and a remove write what they
    /// did, `has` asks for a key, and a `<foreach>` over it is Effects.tla's
    /// `ForEach` of its body, the item and the index the names the fold
    /// binds. Turns red if a set is refused as a kind with no form, its put
    /// is written as a map's, or the body of the loop reads its item or its
    /// index as a `<data>`.
    #[test]
    fn a_set_is_its_keys_and_a_foreach_walks_them() {
        let text = both(&static_file("static_set.scxml"));
        for expected in [
            "tags |-> <<>>",
            "tags: Seq(Seq(Int))",
            "(held_key0) == IsText(held_key0, 8) IN IsSet(d.tags, 3, DocHeld",
            " == SetPut(data.tags, ",
            ", 3) IN Unchanged([data EXCEPT !.tags = DocPut",
            ".set, !.putResult = DocPut",
            "Unchanged([data EXCEPT !.tagged = SetHas(data.tags, <<114, 101, 100>>)])",
            "($data, Seq(Int), Int) => ",
            "ForEach(data, data.tags, DocThen",
            " EXCEPT !.lastTag = DocItem",
            "Add(\"uint32\", DocIndex",
            " == SetRemove(data.tags, <<114, 101, 100>>) IN Unchanged([data EXCEPT !.tags = \
             DocRemoved",
            ".set, !.removeResult = DocRemoved",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0108, D5, over the fixture every lane runs: a `<foreach>`
    /// walks the list as the statement before it left it, a loop inside a
    /// loop is a fold inside a fold, and a body that appends to the list it
    /// walks appends to the datamodel of its own pass, the walk being of the
    /// list the loop began with. Turns red if a loop after a statement walks
    /// the list the block began with, the inner loop is dropped, or the
    /// append in a body writes the datamodel the loop began with.
    #[test]
    fn a_foreach_folds_its_body_over_the_list_it_began_with() {
        let text = both(&static_file("static_foreach.scxml"));
        for expected in [
            "ForEach(data, data.picked, DocThen",
            "ForEach(DocThen",
            ".picked, DocThen",
            "Add(\"uint32\", DocIndex",
            "ListAppended(4, DocThen",
            ".picked, DocItem",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
        assert!(
            !text.contains("ListAppended(4, data.picked, DocItem"),
            "{text}"
        );
    }

    /// docs/adr/0156, D17 and docs/adr/0108, D3, D5 and D12: an element of a
    /// list is read at its index (Checked.tla's `ElementAt`), a loop over a
    /// map binds the value of each entry as its item and the key beside it,
    /// a put with no `expr` into a map of lists puts the empty list, and a
    /// map of lists is typed and held as one. Turns red if the element is
    /// read unchecked, the item of a loop over a map is its entry or its
    /// key, or the empty list is refused.
    #[test]
    fn a_list_and_a_map_are_read_by_index_and_by_a_walk_of_entries() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="picked" sce:type="list&lt;uint8&gt;[3]"/>
                    <data id="amounts" sce:type="map&lt;uint32, int32&gt;[2]"/>
                    <data id="groups" sce:type="map&lt;uint32, list&lt;uint8&gt;[2]&gt;[2]"/>
                    <data id="first" sce:type="uint8" expr="0"/>
                    <data id="total" sce:type="int32" expr="0"/>
                    <data id="last" sce:type="uint32" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="read" type="internal">
                        <assign location="first" expr="picked[0]"/>
                    </transition>
                    <transition event="walk" type="internal">
                        <foreach array="amounts" item="amount" sce:key="id">
                            <assign location="total" expr="total + amount"/>
                            <assign location="last" expr="id"/>
                        </foreach>
                    </transition>
                    <transition event="open" type="internal">
                        <sce:put target="groups" key="7"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "Computed(data, ElementAt(data.picked, 0), DocGot",
            "($data, <<Int, Int>>, Int) => ",
            "ForEach(data, data.amounts, DocThen",
            "[2])",
            " EXCEPT !.last = DocItem",
            "[1]])",
            " == MapPut(data.groups, 7, <<>>, 2) IN IF DocPut",
            "groups: Seq(<<Int, Seq(Int)>>)",
            "(held_key0) == InWidth(\"uint32\", held_key0) (* @type: (Seq(Int)) => Bool; *) DocHeld",
            "(held_value0) == (LET (* @type: (Int) => Bool; *) DocHeld",
            "(held_item1) == InWidth(\"uint8\", held_item1) IN IsList(held_value0, 2, DocHeld",
            " IN IsMap(d.groups, 2, DocHeld",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: what a statement over a list, a map or a set does
    /// that the model writes no form of is refused by name, where it is
    /// written: an append that declares what a full list does, a write of
    /// one held inside another value, a key that would have to be held to
    /// the key's kind, a statement of another kind's, a put of a value into
    /// a set or of none into a map of values, an `outcome` that names no
    /// variable of the standard enum, a loop over a value that is none of
    /// the three or whose item hides a `<data>`, a send that takes a
    /// generated id inside a loop, and a key left out. The data model's
    /// judge refuses most of them where a document is read, so each is
    /// written into a document of statements it accepts, read whole. Turns
    /// red if one is written as the statement it is not, or dropped in
    /// silence.
    #[test]
    fn a_statement_over_a_collection_with_no_form_is_refused_by_name() {
        /// The statement transition `at` of the state `a` holds first.
        fn statement(model: &mut SCXMLModel, at: usize) -> &mut Action {
            model.states.get_mut("a").expect("the state a").transitions[at]
                .actions
                .first_mut()
                .expect("the transition's statement")
        }
        let mut model = model_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="picked" sce:type="list&lt;uint8&gt;[3]"/>
                    <data id="amounts" sce:type="map&lt;uint32, int32&gt;[2]"/>
                    <data id="groups" sce:type="map&lt;uint32, list&lt;uint8&gt;[2]&gt;[2]"/>
                    <data id="tags" sce:type="set&lt;string[8]&gt;[3]"/>
                    <data id="long" sce:type="string[16]" expr="''"/>
                    <data id="first" sce:type="uint8" expr="0"/>
                    <data id="sid" sce:type="string[16]" expr="''"/>
                </datamodel>
                <state id="a">
                    <transition event="t0" type="internal">
                        <sce:append target="picked" expr="1"/>
                    </transition>
                    <transition event="t1" type="internal">
                        <sce:append target="picked" expr="1"/>
                    </transition>
                    <transition event="t2" type="internal">
                        <sce:put target="tags" key="'a'"/>
                    </transition>
                    <transition event="t3" type="internal">
                        <sce:put target="tags" key="'a'"/>
                    </transition>
                    <transition event="t4" type="internal">
                        <sce:append target="picked" expr="1"/>
                    </transition>
                    <transition event="t5" type="internal">
                        <sce:put target="tags" key="'a'"/>
                    </transition>
                    <transition event="t6" type="internal">
                        <sce:put target="amounts" key="1" expr="2"/>
                    </transition>
                    <transition event="t7" type="internal">
                        <sce:put target="tags" key="'a'"/>
                    </transition>
                    <transition event="t8" type="internal">
                        <foreach array="picked" item="x">
                            <assign location="first" expr="0"/>
                        </foreach>
                    </transition>
                    <transition event="t9" type="internal">
                        <foreach array="picked" item="x">
                            <assign location="first" expr="0"/>
                        </foreach>
                    </transition>
                    <transition event="t10" type="internal">
                        <foreach array="picked" item="v">
                            <send event="later" delay="1s"/>
                        </foreach>
                    </transition>
                    <transition event="t11" type="internal">
                        <sce:clear target="picked"/>
                    </transition>
                    <transition event="t12" type="internal">
                        <sce:remove target="tags" key="'a'"/>
                    </transition>
                    <transition event="t13" type="internal">
                        <sce:remove target="tags" key="'a'"/>
                    </transition>
                </state>
            </scxml>"#,
        );
        statement(&mut model, 0).on_full = "evict-oldest".to_string();
        statement(&mut model, 1).location = "groups[7]".to_string();
        statement(&mut model, 2).key = "long".to_string();
        let put = statement(&mut model, 3);
        put.location = "picked".to_string();
        put.key = "1".to_string();
        statement(&mut model, 4).location = "amounts".to_string();
        statement(&mut model, 5).expr = "1".to_string();
        statement(&mut model, 6).expr = String::new();
        statement(&mut model, 7).outcome = "first".to_string();
        statement(&mut model, 8).array = "first".to_string();
        statement(&mut model, 9).item = "first".to_string();
        statement(&mut model, 10).actions[0].idlocation = "sid".to_string();
        statement(&mut model, 11).location = "first".to_string();
        let remove = statement(&mut model, 12);
        remove.location = "picked".to_string();
        remove.key = "1".to_string();
        statement(&mut model, 13).key = String::new();
        let found = refused(&model, Options::default());
        let no_translation = |element: &str| Construct::Action(element.to_string()).to_string();
        for (transition, expected) in [
            no_translation("sce:append with on-full, limit or outcome"),
            "`groups[7]`: writes a list, a map or a set held inside another value, whose form \
             (docs/adr/0156, D17) no translation writes yet"
                .to_string(),
            "`long`: a key held to a string[8] where it is read, whose form (docs/adr/0156, \
             D17) no translation writes yet"
                .to_string(),
            "`picked`: puts into a list<uint8>[3], which is no map or set".to_string(),
            "`amounts`: appends to a map<uint32, int32>[2], which is no list".to_string(),
            no_translation("sce:put of a value into a set"),
            no_translation("sce:put with no expr"),
            "`first`: is no <data> of the standard outcome enum (inserted, replaced, full) the \
             statement writes what it did to (docs/adr/0108, D4)"
                .to_string(),
            "`first`: a <foreach> over a value that is no list, map or set the model holds"
                .to_string(),
            no_translation("foreach whose item, index or key names nothing or what is in scope"),
            no_translation("send with idlocation inside a foreach"),
            "`first`: names no list, map or set the document declares as a <data>".to_string(),
            "`picked`: removes from a list<uint8>[3], which is no map or set".to_string(),
            no_translation("sce:put or sce:remove with no key"),
        ]
        .into_iter()
        .enumerate()
        {
            let expected = format!("transition {transition} of state `a`: {expected}");
            assert!(
                found.contains(&expected),
                "missing {expected:?} in {found:#?}"
            );
        }
    }

    /// One record of `lift_answer.scxml` in the saved form, and the TLA+
    /// record it is.
    const ANSWER: &str = r#"{"id": 7, "amount": "12", "title": "ab", "kind": "task", "note": null, "tag": {"hex": "0a"}, "priority": 3}"#;
    const ANSWER_TERM: &str = "[id |-> 7, amount |-> 12, title |-> <<97, 98>>, kind |-> \"task\", \
         note |-> Absent, tag |-> <<10>>, priority |-> 3]";

    /// The values an exploration names under `name`.
    fn named(name: &str, values: &[&str], line: Option<u32>) -> ExploredValues {
        ExploredValues {
            name: name.to_string(),
            values: values.iter().map(|value| (*value).to_string()).collect(),
            line,
        }
    }

    /// What an exploration that names `sampled` gives a model.
    fn exploring(sampled: &[ExploredValues]) -> Options<'_> {
        Options {
            given: Given {
                manifest: "exploration.scxml",
                payloads: &[],
                deployed: &[],
                sampled,
                origins: &[],
                decoded: &[],
            },
            ..Options::default()
        }
    }

    /// The text of the fixture `name` of the static data model.
    fn static_text(name: &str) -> String {
        let path = format!(
            "{}/tests/fixtures/static_datamodel/{name}",
            crate::PACKAGE_DIR
        );
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    /// Each `<sce:lift>` of `model`, in document order.
    fn lifts_of<'a>(model: &'a SCXMLModel) -> Vec<&'a Action> {
        let mut found = Vec::new();
        for block in model.content_blocks_in_document_order() {
            for action in block.actions() {
                action.walk(&mut |action: &'a Action| {
                    if action.action_type == "sce_lift" {
                        found.push(action);
                    }
                });
            }
        }
        found
    }

    /// The writer of the machine `model` once its data are read under what
    /// the exploration names as chosen when a turn opens, with `DocData0`:
    /// what its lifts read is held (`Writer::lifted`).
    fn lifting<'m>(
        model: &'m SCXMLModel,
        tables: &'m DocumentTables,
        sampled: &'m [ExploredValues],
    ) -> (Writer<'m>, String) {
        lifting_given(model, tables, exploring(sampled).given)
    }

    /// [`lifting`] under everything an exploration names: `given`.
    fn lifting_given<'m>(
        model: &'m SCXMLModel,
        tables: &'m DocumentTables,
        given: Given<'m>,
    ) -> (Writer<'m>, String) {
        let mut writer = Writer::new(model, tables, Role::Machine, DOCUMENT_PREFIX);
        writer.given = given;
        writer.read_algorithms("doc.scxml");
        writer.whole_document();
        writer.state_ids();
        let data0 = writer.data();
        (writer, data0)
    }

    /// The refusal record the variable `refusal` of `writer` holds where it
    /// is present.
    fn refusal_record(writer: &Writer<'_>, refusal: &str) -> Held {
        let typed = writer.values.typed.as_ref().expect("the data's kinds");
        match typed.iter().find(|(id, _)| id == refusal) {
            Some((_, Held::Optional(record))) => (**record).clone(),
            other => panic!("`{refusal}` is {other:?}"),
        }
    }

    /// The fields of [`refusal_record`], each with its kind.
    fn refusal_fields(writer: &Writer<'_>, refusal: &str) -> Vec<(String, Held)> {
        match refusal_record(writer, refusal) {
            Held::Record { fields, .. } => fields,
            other => panic!("`{refusal}` holds an optional {other:?}"),
        }
    }

    /// docs/adr/0163, D15, over the fixture every lane runs: what the lifts
    /// into a variable read is a choice made as each turn opens, held under
    /// a field of the model's own: a value the exploration names, read, or
    /// a refusal, one of each code where the exploration names none, with
    /// the choice not yet taken. Each set and the one choice a turn are
    /// bounds. A lift writes what the choice says: the value present and the
    /// refusal absent, or the refusal present and the variable as it was,
    /// marks the choice taken and raises nothing. Turns red if a lift reads
    /// a value the exploration does not name or no refusal, if the choice
    /// is made anywhere but as a turn opens, if a refused text writes the
    /// variable or a read one leaves the refusal, if a lift raises, or if a
    /// set is no bound.
    #[test]
    fn a_lift_is_a_choice_of_a_value_or_a_refusal_made_as_each_turn_opens() {
        let document = static_file("static_lift.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("answer", &[ANSWER], None)];
        let (mut writer, data0) = lifting(&document, &tables, &sampled);
        let field = format!("{LIFT_DATA_PREFIX}answer");
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        assert!(
            matches!(
                writer.lifts.get("answer"),
                Some(Ok(Lifted { field: held, refusal, optional: true, .. }))
                    if *held == field && refusal == "why"
            ),
            "{:?}",
            writer.lifts
        );
        assert_eq!(
            writer.values.chosen,
            [(field.clone(), Chosen::Lifted)],
            "the choice is the environment's"
        );
        let codes = refusal_fields(&writer, "why")
            .into_iter()
            .find_map(|(name, held)| match held {
                Held::Enum { variants, .. } if name == "code" => Some(variants.len()),
                _ => None,
            })
            .expect("the refusal record declares its code");
        assert_eq!(
            writer.values.bounds,
            [
                format!(
                    "the refusals a lift writes to `why`, one of each code, each naming no \
                     place and no bound ({codes})"
                ),
                "the values a lift reads into `answer` the exploration names (1)".to_string(),
                "what the lifts into `answer` read, chosen as each turn opens: every lift into \
                 it through one turn reads alike"
                    .to_string(),
            ]
        );
        let (id, when, set) = writer.choices.last().cloned().expect("a choice");
        assert_eq!((id.as_str(), when), (field.as_str(), Chosen::Lifted));
        let unread = "[taken |-> FALSE, read |-> FALSE, value |-> [id |-> 0, amount |-> 0, \
                      title |-> <<>>, kind |-> \"meeting\", note |-> Absent, tag |-> <<>>, \
                      priority |-> 0], refusal |-> Doc";
        for expected in [
            "({[taken |-> FALSE, read |-> TRUE, value |-> Doc",
            "refusal |-> [code |-> \"notJson\", path |-> <<>>, bound |-> Absent",
            &format!(" \\in {{{ANSWER_TERM}}}}} \\cup {{{unread}"),
            " \\in {[code |-> \"notJson\", path |-> <<>>, bound |-> Absent",
            "[code |-> \"tooLong\", path |-> <<>>, bound |-> Absent",
        ] {
            assert!(set.contains(expected), "missing {expected:?} in\n{set}");
        }
        assert_eq!(
            set.matches("[code |-> ").count(),
            codes + 1,
            "one refusal of each code, and the one a read text leaves unread:\n{set}"
        );
        let sample = writer.sample();
        assert!(
            sample.contains(&format!("{{[d EXCEPT !.{field} = Doc")) && sample.contains(&set),
            "{sample}"
        );
        assert!(
            data0.contains(&format!(
                "{field} |-> [taken |-> FALSE, read |-> FALSE, value |-> [id |-> 0"
            )),
            "{data0}"
        );
        let typed = writer.values.typed.clone().expect("the data's kinds");
        let Some((_, Held::Optional(answer))) = typed.iter().find(|(id, _)| id == "answer") else {
            panic!("`answer` is held optional: {typed:#?}");
        };
        assert_eq!(
            typed.last(),
            Some(&(
                field.clone(),
                Held::Record {
                    alias: field.clone(),
                    identity: field.clone(),
                    fields: vec![
                        (LIFT_TAKEN_FIELD.to_string(), Held::Boolean),
                        ("read".to_string(), Held::Boolean),
                        ("value".to_string(), (**answer).clone()),
                        ("refusal".to_string(), refusal_record(&writer, "why")),
                    ],
                }
            ))
        );
        let lifts = lifts_of(&document);
        assert_eq!(lifts.len(), 2);
        let refused_before = writer.refusals.len();
        let taken = format!("!.{field} = [d.{field} EXCEPT !.taken = TRUE]");
        let chosen = format!(
            "(IF d.{field}.read\n THEN Unchanged([d EXCEPT !.answer = Present(d.{field}.value), \
             !.why = Absent, {taken}])\n ELSE Unchanged([d EXCEPT !.why = \
             Present(d.{field}.refusal), {taken}]))"
        );
        // The first lift reads the text of its event, which no event is
        // given here to hold: the model computes no text, and the lift is
        // the choice alone. The second reads a variable, and is the choice
        // wherever its text is none the build knows the reading of
        // (`a_violation_through_a_lift_is_made_concrete_or_reported_spurious`).
        assert_eq!(
            writer.static_lift("the block", lifts[0], None, "d"),
            Some(chosen.clone())
        );
        let kept = writer
            .static_lift("the block", lifts[1], Some("text.kept"), "d")
            .expect("a lift of a variable");
        assert!(
            kept.starts_with("(IF d.said = <<") && kept.contains(&format!("\n ELSE {chosen})")),
            "{kept}"
        );
        assert_eq!(
            writer.refusals.len(),
            refused_before,
            "{:#?}",
            writer.refusals
        );
    }

    /// docs/adr/0163, D15, "A violation through a lift", over the fixture
    /// every lane runs: a lift by schema is read exactly, with no choice
    /// taken, on each text the build knows the reading of, so a run through
    /// it is one every lane replays and its violation is judged; on any
    /// other text it is the choice of the turn, and what the build writes no
    /// text of is said by name and why, for the verdict of a run that took
    /// the choice. The texts known are the one printed of each value the
    /// exploration names and each text written to be refused, as the
    /// refusal of its code that names nothing more. Turns red if a lift of
    /// a known text takes the choice or marks it taken, if a known text is
    /// read as another value or refused by another code, if a refused text
    /// writes the variable, if a text is known for a value that has none or
    /// for a refusal that names a place, or if what has no text is left
    /// unsaid.
    #[test]
    fn a_violation_through_a_lift_is_made_concrete_or_reported_spurious() {
        let document = static_file("static_lift.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("answer", &[ANSWER], None)];
        let (mut writer, _) = lifting(&document, &tables, &sampled);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let field = format!("{LIFT_DATA_PREFIX}answer");
        let typed = writer.values.typed.clone().expect("the data's kinds");
        let Some((_, Held::Optional(answer))) = typed.iter().find(|(id, _)| id == "answer") else {
            panic!("`answer` is held optional: {typed:#?}");
        };
        let printed = lift_text::printed(answer, &serde_json::from_str(ANSWER).expect("JSON"))
            .expect("the text printed of the answer");
        let Some(Ok(Lifted { known, .. })) = writer.lifts.get("answer").cloned() else {
            panic!("`answer` is lifted: {:?}", writer.lifts);
        };
        let (_, _, set) = writer.choices.last().cloned().expect("a choice");
        let refusal_of = |code: &str| {
            let term = known
                .iter()
                .find_map(|of| match &of.reads {
                    KnownReading::Refusal(term)
                        if term.starts_with(&format!("[code |-> \"{code}\", path |-> <<>>, ")) =>
                    {
                        Some(term.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| {
                    panic!("no text is known to be refused as `{code}`: {known:#?}")
                });
            assert!(set.contains(&term), "{term} is no refusal of\n{set}");
            term
        };
        let (not_json, not_object) = (refusal_of("notJson"), refusal_of("notObject"));
        assert_eq!(
            known,
            [
                KnownText {
                    text: printed.clone(),
                    reads: KnownReading::Value(ANSWER_TERM.to_string()),
                },
                KnownText {
                    text: String::new(),
                    reads: KnownReading::Refusal(not_json.clone()),
                },
                KnownText {
                    text: "[1]".to_string(),
                    reads: KnownReading::Refusal(not_object.clone()),
                },
            ]
        );
        // What the verdict of a run that took the choice is told: the texts
        // known, and the codes no text is written to be refused with.
        let readings = writer.values.lifts.get(&field).cloned().expect("readings");
        assert_eq!(readings.known, [printed.as_str(), "", "[1]"]);
        assert_eq!(readings.unprinted.len(), 1, "{:#?}", readings.unprinted);
        let unwritten = &readings.unprinted[0];
        assert!(
            unwritten.starts_with("the refusals of `")
                && unwritten.contains("`missing`")
                && unwritten.contains("`tooLong`")
                && !unwritten.contains("`notJson`")
                && !unwritten.contains("`notObject`")
                && unwritten.ends_with(
                    " that name no place and no bound: the build writes no text that is refused so"
                ),
            "{unwritten}"
        );
        // The lift of the variable `said`: each known text tested in its
        // order, read with no choice taken, and the choice for every other.
        let lifts = lifts_of(&document);
        let taken = format!("!.{field} = [d.{field} EXCEPT !.taken = TRUE]");
        let chosen = format!(
            "(IF d.{field}.read\n THEN Unchanged([d EXCEPT !.answer = Present(d.{field}.value), \
             !.why = Absent, {taken}])\n ELSE Unchanged([d EXCEPT !.why = \
             Present(d.{field}.refusal), {taken}]))"
        );
        let reading = |text: &str| {
            format!(
                "(IF {text} = {}\n THEN Unchanged([d EXCEPT !.answer = Present({ANSWER_TERM}), \
                 !.why = Absent])\n ELSE (IF {text} = <<>>\n THEN Unchanged([d EXCEPT !.why = \
                 Present({not_json})])\n ELSE (IF {text} = <<91, 49, 93>>\n THEN Unchanged([d \
                 EXCEPT !.why = Present({not_object})])\n ELSE {chosen})))",
                static_terms::code_points(&printed)
            )
        };
        let refused_before = writer.refusals.len();
        assert_eq!(
            writer.static_lift("the block", lifts[1], Some("text.kept"), "d"),
            Some(reading("d.said"))
        );
        // The lift of the text its event carries is read by the same texts.
        let carried = writer
            .lift_text_read(lifts[0], Some("text.given"), "d")
            .expect("the text of the event's data is computed");
        assert!(carried.ends_with(".text"), "{carried}");
        assert_eq!(
            writer.static_lift("the block", lifts[0], Some("text.given"), "d"),
            Some(reading(&carried))
        );
        assert_eq!(
            writer.refusals.len(),
            refused_before,
            "{:#?}",
            writer.refusals
        );
        // A value no text is printed of and a refusal that names a place
        // have no text: each is said, and neither is tested by a lift.
        let fields = refusal_fields(&writer, "why");
        let refusal = |code: &str, path: &str| {
            let members: Vec<String> = fields
                .iter()
                .map(|(name, _)| match name.as_str() {
                    "code" => format!("\"code\": \"{code}\""),
                    "path" => format!("\"path\": \"{path}\""),
                    other => format!("\"{other}\": null"),
                })
                .collect();
            format!("{{{}}}", members.join(", "))
        };
        let (placed, bare) = (refusal("tooLong", "/title"), refusal("notObject", ""));
        let nul = ANSWER.replace(r#""title": "ab""#, r#""title": "a\u0000""#);
        let sampled = [
            named("why", &[placed.as_str(), bare.as_str()], None),
            named("answer", &[nul.as_str(), ANSWER], None),
        ];
        let (writer, _) = lifting(&document, &tables, &sampled);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let Some(Ok(Lifted { known, .. })) = writer.lifts.get("answer").cloned() else {
            panic!("`answer` is lifted: {:?}", writer.lifts);
        };
        let texts: Vec<&str> = known.iter().map(|of| of.text.as_str()).collect();
        assert_eq!(texts, [printed.as_str(), "[1]"]);
        let readings = writer.values.lifts.get(&field).cloned().expect("readings");
        assert_eq!(readings.known, texts);
        assert_eq!(readings.unprinted.len(), 2, "{:#?}", readings.unprinted);
        assert!(
            readings.unprinted[0].starts_with("the value {")
                && readings.unprinted[0].ends_with(
                    ", with U+0000, which no reader of a text reads (docs/adr/0087, section 2.3)"
                ),
            "{}",
            readings.unprinted[0]
        );
        assert_eq!(
            readings.unprinted[1],
            "1 of the refusals the exploration names, with a place, a bound or an offset: the \
             build writes no text for one"
        );
    }

    /// docs/adr/0163, D15: a lift into a variable that is not optional
    /// writes the value itself; one whose variable or whose refusal's is
    /// refused where it is declared is refused there alone; one the model
    /// holds no choice for is refused by its variable and why; and one of a
    /// variable the model never read a lift of is refused as an element with
    /// no translation. Turns red if a whole record is written present, if a
    /// lift of a refused variable is refused twice or modelled, or if a lift
    /// with no choice is dropped in silence.
    #[test]
    fn a_lift_with_no_choice_is_refused_by_its_variable() {
        let document = static_file("static_lift.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("answer", &[ANSWER], None)];
        let (mut writer, _) = lifting(&document, &tables, &sampled);
        let lift = lifts_of(&document)[0];
        let field = format!("{LIFT_DATA_PREFIX}answer");
        writer.lifts.insert(
            "answer".to_string(),
            Ok(Lifted {
                field: field.clone(),
                refusal: "why".to_string(),
                optional: false,
                known: Vec::new(),
                through: BTreeMap::new(),
            }),
        );
        let whole = writer
            .static_lift("the block", lift, None, "d")
            .expect("a lift into a whole record");
        assert!(
            whole.contains(&format!("!.answer = d.{field}.value, !.why = Absent")),
            "{whole}"
        );
        let refused_before = writer.refusals.len();
        writer
            .lifts
            .insert("answer".to_string(), Err(LIFT_REFUSALS));
        assert_eq!(writer.static_lift("the block", lift, None, "d"), None);
        writer.lifts.clear();
        assert_eq!(writer.static_lift("the block", lift, None, "d"), None);
        assert_eq!(
            writer.refusals[refused_before..],
            [
                Refusal {
                    place: "the block".to_string(),
                    construct: Construct::Lift {
                        location: "answer".to_string(),
                        why: LIFT_REFUSALS,
                    },
                },
                Refusal {
                    place: "the block".to_string(),
                    construct: Construct::Action("sce_lift".to_string()),
                },
            ]
        );
        for unheld in ["answer", "why"] {
            let (mut writer, _) = lifting(&document, &tables, &sampled);
            let refused_before = writer.refusals.len();
            writer
                .statics
                .as_mut()
                .expect("a sce-static document")
                .unheld
                .insert(unheld.to_string());
            assert_eq!(
                writer.static_lift("the block", lift, None, "d"),
                None,
                "{unheld}"
            );
            assert_eq!(writer.refusals.len(), refused_before, "{unheld}");
        }
    }

    /// docs/adr/0163, D15: the refusals a lift writes are those the
    /// exploration names for the variable that holds them, a bound; a value
    /// or a refusal it names that is none of the kind is a problem of the
    /// exploration; a variable it names no value for has its lifts refused,
    /// with no choice made; the lifts into one variable that write their
    /// refusals to two are refused; and the variables a lift writes are the
    /// ones an exploration may name. Turns red if a named refusal is
    /// replaced by every code, a value of another kind is let through, a
    /// choice is made of no value, or two refusal variables share one
    /// choice.
    #[test]
    fn what_a_lift_reads_is_what_the_exploration_names_for_its_variables() {
        let document = static_file("static_lift.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let (writer, _) = lifting(&document, &tables, &[]);
        assert!(
            matches!(writer.lifts.get("answer"), Some(Err(why)) if *why == LIFT_UNNAMED),
            "{:?}",
            writer.lifts
        );
        assert!(writer.choices.is_empty() && writer.values.chosen.is_empty());
        assert!(
            writer.values.bounds.is_empty(),
            "{:#?}",
            writer.values.bounds
        );
        assert_eq!(
            writer.lift_places,
            BTreeSet::from(["answer".to_string(), "why".to_string()])
        );
        // A refusal named by each field of the record: its code and its
        // place, every other field absent.
        let fields = refusal_fields(&writer, "why");
        let (mut json, mut term) = (Vec::new(), Vec::new());
        for (name, _) in &fields {
            let (written, held) = match name.as_str() {
                "code" => ("\"tooLong\"", "\"tooLong\"".to_string()),
                "path" => ("\"/title\"", static_terms::code_points("/title")),
                _ => ("null", "Absent".to_string()),
            };
            json.push(format!("\"{name}\": {written}"));
            term.push(format!("{name} |-> {held}"));
        }
        let refusal = format!("{{{}}}", json.join(", "));
        let sampled = [
            named("why", &[refusal.as_str()], Some(4)),
            named("answer", &[ANSWER, r#"{"id": 7}"#], Some(9)),
        ];
        let (writer, _) = lifting(&document, &tables, &sampled);
        assert_eq!(
            writer.problems,
            [
                "the values a lift reads into `answer` (line 9): the field `amount` of `Answer` \
                 is given no value"
            ]
        );
        assert_eq!(
            writer.values.bounds[..2],
            [
                "the refusals a lift writes to `why` the exploration names (1)",
                "the values a lift reads into `answer` the exploration names (1)",
            ]
        );
        let (_, _, set) = writer.choices.last().cloned().expect("a choice");
        assert!(
            set.ends_with(&format!(" \\in {{[{}]}}}})", term.join(", "))),
            "{set}"
        );
        assert_eq!(set.matches("[code |-> ").count(), 2, "{set}");
        let misnamed = [
            named("why", &[r#"{"code": "tooLong"}"#], Some(4)),
            named("answer", &[ANSWER], Some(9)),
        ];
        let (writer, _) = lifting(&document, &tables, &misnamed);
        assert_eq!(writer.problems.len(), 1, "{:#?}", writer.problems);
        assert!(
            writer.problems[0].starts_with("the refusals a lift writes to `why` (line 4): "),
            "{:#?}",
            writer.problems
        );
        // The second lift writes its refusal to a variable of its own.
        let text = static_text("static_lift.scxml");
        let two = static_fixture(
            &text
                .replacen(
                    r#"<data id="said""#,
                    r#"<data id="why_kept" sce:type="optional&lt;record:LiftRefusal&gt;" expr="null" sce:direction="out"/>
    <data id="said""#,
                    1,
                )
                .replacen(
                    r#"text="said" schema="Answer" location="answer" refusal="why""#,
                    r#"text="said" schema="Answer" location="answer" refusal="why_kept""#,
                    1,
                ),
        );
        let tables = DocumentTables::of(&two).expect("the tables");
        let sampled = [named("answer", &[ANSWER], None)];
        let (writer, _) = lifting(&two, &tables, &sampled);
        assert!(
            matches!(writer.lifts.get("answer"), Some(Err(why)) if *why == LIFT_REFUSALS),
            "{:?}",
            writer.lifts
        );
        assert!(writer.choices.is_empty());
        assert_eq!(
            writer.lift_places,
            BTreeSet::from([
                "answer".to_string(),
                "why".to_string(),
                "why_kept".to_string()
            ])
        );
    }

    /// docs/adr/0163, D15, through the generator's entry over the fixture
    /// every lane runs: a document that lifts has a model where the
    /// exploration names what its lifts read, its choice written in
    /// `DocSample` and each lift in the block of its transition; with no
    /// exploration each lift is refused by its variable, where it is
    /// written. A set the exploration names for what is neither an input nor
    /// a variable a lift writes is a problem of it, and no `<data>` takes an
    /// id the model holds a lift's choice under, a document that declares
    /// one being refused where it is read (docs/adr/0213). Turns red if a
    /// document that lifts is refused whatever the exploration names,
    /// modelled with none, if a set named for nothing is let through, or if
    /// such an id is one a variable may take.
    #[test]
    fn a_document_that_lifts_has_a_model_where_its_lifts_are_named_values() {
        let document = static_file("static_lift.scxml");
        let found = refused(&document, Options::default());
        for transition in 0..2 {
            let expected = format!(
                "transition {transition} of state `lifting`: {}",
                Construct::Lift {
                    location: "answer".to_string(),
                    why: LIFT_UNNAMED,
                }
            );
            assert!(
                found.contains(&expected),
                "missing {expected:?} in {found:#?}"
            );
        }
        let field = format!("{LIFT_DATA_PREFIX}answer");
        let sampled = [named("answer", &[ANSWER], None)];
        let model = write(&document, "doc.scxml", exploring(&sampled)).expect("a model");
        assert_eq!(model.tables.chosen, [(field.clone(), Chosen::Lifted)]);
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            format!("DocSample(start, d) ==\n    {{[d EXCEPT !.{field} = Doc"),
            " \\in ({[taken |-> FALSE, read |-> TRUE, value |-> Doc".to_string(),
            format!(" \\in {{{ANSWER_TERM}}}}} \\cup {{[taken |-> FALSE, read |-> FALSE, "),
            format!(".{field}.read\n THEN Unchanged(["),
            "EXCEPT !.answer = Present(".to_string(),
            format!(".{field}.refusal), !.{field} = ["),
            "TurnOpened == IF Settled THEN DocSample(FALSE, datamodel) ELSE {datamodel}"
                .to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        let unnamed = [
            named("answer", &[ANSWER], None),
            named("lifts", &["1"], Some(3)),
        ];
        match write(&document, "doc.scxml", exploring(&unnamed)) {
            Err(FormalError::Declaration { manifest, problems }) => {
                assert_eq!(manifest, "exploration.scxml");
                assert_eq!(
                    problems,
                    [
                        "values are named for `lifts` (line 3), which is no input of the \
                         document (sce:direction=\"in\") and no variable a <sce:lift> writes"
                    ]
                );
            }
            other => panic!("expected a problem of the exploration, got {other:?}"),
        }
        let seen = format!("{LIFT_DATA_PREFIX}seen");
        let taken = static_text("static_lift.scxml").replacen(
            r#"<data id="said""#,
            &format!(
                r#"<data id="{seen}" sce:type="bool" expr="false"/>
    <data id="said""#
            ),
            1,
        );
        assert_refused_as_no_variable(&taken, &seen);
    }

    /// docs/adr/0163, D15, over the fixture every lane runs of a lift
    /// through a text codec: it is a choice as a lift by schema is, of a
    /// value the exploration names for its variable or of a refusal of any
    /// code, the code of a text no grammar reads among them, and with no
    /// exploration it is refused by its variable. The text the grammar
    /// prints of the value named is the one text the build writes that reads
    /// as a value, tested before the choice, and no text of a schema's is
    /// tested by a lift through a codec. Turns red if a lift through a codec
    /// is refused where a lift by schema is modelled, reads no refusal of
    /// its own code, takes the choice on the text printed of its value, or
    /// is read on a text as a lift by schema is.
    #[test]
    fn a_lift_through_a_text_codec_is_a_choice_of_any_value_or_code() {
        let document = static_file("static_lift_version.scxml");
        let found = refused(&document, Options::default());
        let expected = format!(
            "transition 0 of state `lifting`: {}",
            Construct::Lift {
                location: "version".to_string(),
                why: LIFT_UNNAMED,
            }
        );
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named(
            "version",
            &[r#"{"major": 1, "minor": "2", "patch": 3, "pre": [], "build": []}"#],
            None,
        )];
        let (mut writer, _) = lifting(&document, &tables, &sampled);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let field = format!("{LIFT_DATA_PREFIX}version");
        assert_eq!(writer.values.chosen, [(field.clone(), Chosen::Lifted)]);
        let (_, _, set) = writer.choices.last().cloned().expect("a choice");
        for expected in [
            " \\in {[major |-> 1, minor |-> 2, patch |-> 3, pre |-> <<>>, build |-> <<>>]}} \\cup {",
            "[code |-> \"unexpected\", path |-> <<>>, bound |-> Absent",
            "[code |-> \"notJson\", path |-> <<>>, bound |-> Absent",
        ] {
            assert!(set.contains(expected), "missing {expected:?} in\n{set}");
        }
        assert!(
            writer.values.bounds.contains(
                &"the values a lift reads into `version` the exploration names (1)".to_string()
            ),
            "{:#?}",
            writer.values.bounds
        );
        let lift = lifts_of(&document)[0];
        let written = writer
            .static_lift("the block", lift, Some("version.given"), "d")
            .expect("a lift through a codec");
        let carried = writer
            .lift_text_read(lift, Some("version.given"), "d")
            .expect("the text of the event's data is computed");
        assert!(
            written.starts_with(&format!(
                "(IF {carried} = {}\n THEN Unchanged([d EXCEPT !.version = Present([major |-> 1, \
                 minor |-> 2, patch |-> 3, pre |-> <<>>, build |-> <<>>]), !.why = Absent])\n \
                 ELSE (IF {carried} = <<>>\n THEN ",
                static_terms::code_points("1.2.3")
            )) && written.contains(&format!(
                "\n ELSE (IF d.{field}.read\n THEN Unchanged([d EXCEPT !.version = \
                 Present(d.{field}.value), !.why = Absent, "
            )),
            "{written}"
        );
        assert!(
            matches!(writer.lifts.get("version"), Some(Ok(Lifted { known, .. })) if known.is_empty()),
            "{:?}",
            writer.lifts
        );
        let readings = writer.values.lifts.get(&field).cloned().expect("readings");
        assert!(readings.known.is_empty(), "{:#?}", readings.known);
        assert_eq!(
            readings.through.keys().collect::<Vec<_>>(),
            ["VersionText"],
            "{:#?}",
            readings.through
        );
    }

    /// The refusal a lift through a text codec writes to the variable
    /// `refusal` of `writer` (docs/adr/0163, D12), as the TLA+ record the
    /// model holds: its code, the pointer to its place, the bound broken
    /// and the offset of the byte refused.
    fn codec_refusal(
        writer: &mut Writer<'_>,
        refusal: &str,
        code: &str,
        path: &str,
        bound: Option<u32>,
        offset: u32,
    ) -> String {
        let kind = refusal_record(writer, refusal);
        let written =
            serde_json::json!({"code": code, "path": path, "bound": bound, "offset": offset});
        writer
            .explored_value(&kind, &written.to_string())
            .expect("a refusal of the record")
    }

    /// docs/adr/0163, D15, "A violation through a lift", over the fixture
    /// every lane runs of a lift through a text codec: the build walks the
    /// codec's plan, so the lift is read exactly, with no choice taken, on
    /// the text its grammar prints of each value the exploration names,
    /// which reads back as the value; on each text written to be refused,
    /// the first of each code, as the record a lane writes of it, its place,
    /// bound and offset with its code; and on each text the exploration
    /// names in an event's data, as it stands. A value whose text reads back
    /// as another, and a code no text is refused with, are said by name.
    /// The refusals are the ones `scenarios/static_lift_version.json` holds
    /// every lane to for texts of the same shape. Turns red if a text is
    /// known for a value the grammar's encode refuses, if a text written to
    /// be refused is paired with a refusal other than the read's, if a text
    /// the exploration names takes the choice, or if a code with no text is
    /// left unsaid.
    #[test]
    fn a_lift_through_a_text_codec_is_read_on_the_texts_the_build_reads() {
        const WHOLE: &str = r#"{"major": "1", "minor": "4", "patch": "0", "pre": [{"kind": "alphanumeric", "text": "beta"}, {"kind": "numeric", "number": "2"}], "build": ["build", "7"]}"#;
        const BARE: &str = r#"{"major": 1, "minor": "2", "patch": 3, "pre": [], "build": []}"#;
        // An alphanumeric identifier with no letter: the grammar prints it as
        // a number, so the codec's encode refuses the value (D4).
        const UNREAD: &str = r#"{"major": "1", "minor": "0", "patch": "0", "pre": [{"kind": "alphanumeric", "text": "7"}], "build": []}"#;
        const NEXT: &str = r#"{"major": "2", "minor": "0", "patch": "0", "pre": [], "build": []}"#;
        let document = static_file("static_lift_version.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("version", &[WHOLE, BARE, UNREAD], None)];
        let payloads = [named(
            "version.given",
            &[
                r#"{"text": "2.0.0"}"#,
                r#"{"text": "1.0"}"#,
                r#"{"text": "1.4.0-beta.2+build.7"}"#,
            ],
            None,
        )];
        let given = Given {
            manifest: "exploration.scxml",
            payloads: &payloads,
            deployed: &[],
            sampled: &sampled,
            origins: &[],
            decoded: &[],
        };
        let (mut writer, _) = lifting_given(&document, &tables, given);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let field = format!("{LIFT_DATA_PREFIX}version");
        let typed = writer.values.typed.clone().expect("the data's kinds");
        let Some((_, Held::Optional(version))) = typed.iter().find(|(id, _)| id == "version")
        else {
            panic!("`version` is held optional: {typed:#?}");
        };
        let Some(Ok(Lifted { known, through, .. })) = writer.lifts.get("version").cloned() else {
            panic!("`version` is lifted: {:?}", writer.lifts);
        };
        assert!(known.is_empty(), "{known:#?}");
        let through = through.get("VersionText").cloned().expect("VersionText");
        let mut value = |written: &str| {
            KnownReading::Value(writer.explored_value(version, written).expect("a version"))
        };
        let (whole, bare, next) = (value(WHOLE), value(BARE), value(NEXT));
        let mut refusal = |code: &str, path: &str, bound: Option<u32>, offset: u32| {
            KnownReading::Refusal(codec_refusal(&mut writer, "why", code, path, bound, offset))
        };
        // The text of the whole version with one place made what its type
        // does not hold: a major one past uint64, a build identifier of 65
        // bytes, and a seventeenth pre-release identifier.
        let too_long = format!("1.4.0-beta.2+build.{}", "7".repeat(65));
        let too_many = format!("1.4.0-beta{}+build.7", ".2".repeat(16));
        let expected = [
            ("1.4.0-beta.2+build.7", whole),
            ("1.2.3", bare),
            ("", refusal("unexpected", "/major", None, 0)),
            (
                "18446744073709551616.4.0-beta.2+build.7",
                refusal("outOfRange", "/major", None, 0),
            ),
            (
                too_long.as_str(),
                refusal("tooLong", "/build/1", Some(64), 19),
            ),
            (too_many.as_str(), refusal("tooMany", "/pre", Some(16), 41)),
            ("2.0.0", next),
            ("1.0", refusal("unexpected", "", None, 3)),
        ]
        .map(|(text, reads)| KnownText {
            text: text.to_string(),
            reads,
        });
        assert_eq!(through, expected);
        // What the verdict of a run that took the choice is told.
        let readings = writer.values.lifts.get(&field).cloned().expect("readings");
        assert!(readings.known.is_empty(), "{:#?}", readings.known);
        assert_eq!(
            readings.through,
            BTreeMap::from([(
                "VersionText".to_string(),
                CodecTexts {
                    written: expected[..6].iter().map(|of| of.text.clone()).collect(),
                    named: 2,
                }
            )])
        );
        assert_eq!(readings.unprinted.len(), 3, "{:#?}", readings.unprinted);
        assert!(
            readings.unprinted[0].starts_with("the value {")
                && readings.unprinted[0].ends_with(
                    " through the text codec `VersionText`: the text its grammar prints of it, \
                     \"1.0.0-7\", reads back as another value (docs/adr/0163, D4)"
                ),
            "{}",
            readings.unprinted[0]
        );
        assert_eq!(
            readings.unprinted[1..],
            [
                "the refusal `tooFew` through the text codec `VersionText`: no text the build \
                 writes of the values the exploration names is refused so",
                "the refusal `nulInText` through the text codec `VersionText`: a text that \
                 holds U+0000 is one no statement is given (docs/adr/0087, section 2.3)",
            ]
        );
        // The lift: each known text tested in its order, read with no choice
        // taken, and the choice for every other.
        let lift = lifts_of(&document)[0];
        let carried = writer
            .lift_text_read(lift, Some("version.given"), "d")
            .expect("the text of the event's data is computed");
        let written = writer
            .static_lift("the block", lift, Some("version.given"), "d")
            .expect("a lift through a codec");
        let reading = |of: &KnownText| match &of.reads {
            KnownReading::Value(term) => format!(
                "(IF {carried} = {}\n THEN Unchanged([d EXCEPT !.version = Present({term}), \
                 !.why = Absent])\n ELSE ",
                static_terms::code_points(&of.text)
            ),
            KnownReading::Refusal(term) => format!(
                "(IF {carried} = {}\n THEN Unchanged([d EXCEPT !.why = Present({term})])\n ELSE ",
                static_terms::code_points(&of.text)
            ),
        };
        let tests: String = expected.iter().map(reading).collect();
        let taken = format!("!.{field} = [d.{field} EXCEPT !.taken = TRUE]");
        assert_eq!(
            written,
            format!(
                "{tests}(IF d.{field}.read\n THEN Unchanged([d EXCEPT !.version = \
                 Present(d.{field}.value), !.why = Absent, {taken}])\n ELSE Unchanged([d EXCEPT \
                 !.why = Present(d.{field}.refusal), {taken}])){}",
                ")".repeat(expected.len())
            )
        );
        // A text the deployment supplies is one a document may hand a lift:
        // it is read as it stands, as the data of an event is.
        let pinned = static_fixture(&static_text("static_lift_version.scxml").replacen(
            r#"<data id="why""#,
            r#"<data id="pinned" sce:type="string[96]" sce:from="deployment"/>
    <data id="why""#,
            1,
        ));
        let tables = DocumentTables::of(&pinned).expect("the tables");
        let sampled = [named("version", &[BARE], None)];
        let deployed = [named("pinned", &[r#""3.0.0""#, r#""01.0.0""#], None)];
        let given = Given {
            manifest: "exploration.scxml",
            payloads: &[],
            deployed: &deployed,
            sampled: &sampled,
            origins: &[],
            decoded: &[],
        };
        let (mut writer, _) = lifting_given(&pinned, &tables, given);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let Some(Ok(Lifted { through, .. })) = writer.lifts.get("version").cloned() else {
            panic!("`version` is lifted: {:?}", writer.lifts);
        };
        let through = through.get("VersionText").cloned().expect("VersionText");
        let texts: Vec<&str> = through.iter().map(|of| of.text.as_str()).collect();
        assert_eq!(
            texts,
            ["1.2.3", "", "18446744073709551616.2.3", "3.0.0", "01.0.0"]
        );
        let third = writer
            .explored_value(
                version,
                r#"{"major": 3, "minor": 0, "patch": 0, "pre": [], "build": []}"#,
            )
            .expect("a version");
        assert_eq!(through[3].reads, KnownReading::Value(third));
        assert_eq!(
            through[4].reads,
            KnownReading::Refusal(codec_refusal(&mut writer, "why", "unexpected", "", None, 1))
        );
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a variable a lift the model
    /// holds a choice for reads into is traced to each value the exploration
    /// names for it, and each value a text it names reads as through a codec;
    /// the refusal a lift writes is not traced, by its name. Turns red if
    /// the values a lift reads are not gathered (`Writer::lifted`), a value
    /// read through a codec is left out (`CodecRead::read_as`), the lifted
    /// variable is held untraced, or the refusal is let through.
    #[test]
    fn the_values_a_lift_reads_into_a_variable_are_what_the_tables_read() {
        let document = static_file("static_lift.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("answer", &[ANSWER], None)];
        let (writer, _) = lifting(&document, &tables, &sampled);
        let answer: serde_json::Value = serde_json::from_str(ANSWER).expect("JSON");
        assert_eq!(
            writer.forms.lifted.get("answer").map(Vec::as_slice),
            Some([answer].as_slice())
        );
        let untraced = writer.untraced_places();
        assert!(
            !untraced.contains_key(["answer".to_string()].as_slice()),
            "{untraced:#?}"
        );
        assert_eq!(
            untraced
                .get(["why".to_string()].as_slice())
                .map(String::as_str),
            Some("the refusal a <sce:lift> writes")
        );

        // Through a text codec: the value named, then the value the text of
        // the event's data reads as, which the exploration does not name.
        const BARE: &str = r#"{"major": 1, "minor": "2", "patch": 3, "pre": [], "build": []}"#;
        const NEXT: &str = r#"{"major": "2", "minor": "0", "patch": "0", "pre": [], "build": []}"#;
        let document = static_file("static_lift_version.scxml");
        let tables = DocumentTables::of(&document).expect("the tables");
        let sampled = [named("version", &[BARE], None)];
        let payloads = [named("version.given", &[r#"{"text": "2.0.0"}"#], None)];
        let given = Given {
            manifest: "exploration.scxml",
            payloads: &payloads,
            deployed: &[],
            sampled: &sampled,
            ..Given::default()
        };
        let (mut writer, _) = lifting_given(&document, &tables, given);
        assert!(writer.problems.is_empty(), "{:#?}", writer.problems);
        let typed = writer.values.typed.clone().expect("the data's kinds");
        let Some((_, Held::Optional(version))) = typed.iter().find(|(id, _)| id == "version")
        else {
            panic!("`version` is held optional: {typed:#?}");
        };
        let lifted = writer
            .forms
            .lifted
            .get("version")
            .cloned()
            .expect("the values a lift reads into `version`");
        let mut term = |written: &str| writer.explored_value(version, written).expect("a version");
        let terms: Vec<String> = lifted
            .iter()
            .map(|value| term(&value.to_string()))
            .collect();
        assert_eq!(terms, [term(BARE), term(NEXT)]);
    }

    /// docs/adr/0115, D15 and docs/adr/0163, D15: no environment gives an
    /// observer a text, so a lift of an observer is refused by its variable
    /// as a value the environment would give it is. Turns red if an
    /// observer's lift is given a choice, or refused as unnamed by an
    /// exploration that names nothing for an observer.
    #[test]
    fn a_lift_of_an_observer_is_refused() {
        let document = static_file("static_lift.scxml");
        let refusals = observer_tables(&document, "Seen", &[], Carriage::Bare)
            .expect_err("an observer that lifts has no tables");
        let expected = Construct::Lift {
            location: "answer".to_string(),
            why: LIFT_OBSERVED,
        };
        for transition in 0..2 {
            let place = format!("transition {transition} of state `lifting`");
            assert!(
                refusals
                    .iter()
                    .any(|refusal| refusal.place == place && refusal.construct == expected),
                "missing {place:?} in {refusals:#?}"
            );
        }
        assert!(
            refusals.iter().all(|refusal| !matches!(
                &refusal.construct,
                Construct::Lift { why, .. } if *why != LIFT_OBSERVED
            )),
            "{refusals:#?}"
        );
    }

    /// docs/adr/0156, D17 and docs/adr/0086, section 15: a list of a lower
    /// count holds elements no statement appended, which the model's empty
    /// start is not, so a `<data>` whose record holds one is refused by that
    /// kind. Turns red if such a list is held as one of no lower count.
    #[test]
    fn a_list_of_a_lower_count_is_refused_by_its_kind() {
        let found = refused(
            &static_fixture(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    <sce:import kind="event-schema" src="event_counted.scxml" as="Counted"/>
                    <datamodel>
                        <data id="kept" sce:type="optional&lt;record:Counted&gt;" expr="null"/>
                    </datamodel>
                    <state id="a"/>
                </scxml>"#,
            ),
            Options::default(),
        );
        let expected = format!("the <data> `kept`: {}", no_form("a list of a lower count"));
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
    }

    /// The refusals of a document that reads `read` into the number `n` as the
    /// event `event` of the schema `schema` arrives, none where it has a model.
    fn refusals_of_a_read(schema: &str, event: &str, read: &str) -> Vec<String> {
        let document = static_fixture(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="{schema}" as="Read"/>
                <datamodel><data id="n" sce:type="uint8" expr="0"/></datamodel>
                <state id="a">
                    <transition event="{event}" type="internal">
                        <assign location="n" expr="{read}"/>
                    </transition>
                </state>
            </scxml>"#
        ));
        match write(&document, "doc.scxml", Options::default()) {
            Ok(_) => Vec::new(),
            Err(FormalError::NoTranslation { refusals, .. }) => refusals,
            Err(other) => panic!("{read}: {other:?}"),
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0086, section 15: the read of a field an
    /// event's schema declares as a list of a lower count is refused by that
    /// kind, as the `<data>` that holds one is, and the same two documents
    /// with a list of no lower count have a model. Turns red if the refusal
    /// says that the event has no such field, or if the list of no lower count
    /// is refused with it.
    #[test]
    fn an_event_s_list_of_a_lower_count_is_refused_by_its_kind() {
        let dir = tempfile::tempdir().expect("a directory of the documents");
        let refusals = |list: &str| {
            std::fs::write(
                dir.path().join("items.scxml"),
                format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                            version="1.0" sce:kind="event-schema" name="items"
                            sce:event-name="items">
                        <datamodel>
                            <data id="items" sce:type="{list}" sce:direction="in"/>
                        </datamodel>
                    </scxml>"#
                ),
            )
            .expect("the schema is written");
            let path = dir.path().join("lower_ev.scxml");
            let path = path.to_str().expect("a path of UTF-8");
            let mut model = SCXMLParser::new()
                .parse_file_text(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                            version="1.0" datamodel="sce-static" name="lower_ev" initial="a">
                        <sce:import kind="event-schema" src="items.scxml" as="Items"/>
                        <datamodel>
                            <data id="n" sce:type="uint8" expr="0" sce:direction="out"/>
                        </datamodel>
                        <state id="a">
                            <transition event="items" type="internal">
                                <assign location="n" expr="len(_event.data.items)"/>
                            </transition>
                        </state>
                    </scxml>"#,
                    path,
                )
                .expect("the document is valid");
            crate::analyzer::analyze(&mut model, path);
            match write(&model, "lower_ev.scxml", Options::default()) {
                Ok(_) => Vec::new(),
                Err(FormalError::NoTranslation { refusals, .. }) => refusals,
                Err(other) => panic!("{list}: {other:?}"),
            }
        };
        let lower = refusals("list&lt;uint8&gt;[1..4]");
        assert!(
            matches!(lower.as_slice(), [said] if said.contains(
                "`_event.data.items` holds a list of a lower count, whose form \
                 (docs/adr/0156, D17) no translation writes yet"
            )),
            "{lower:#?}"
        );
        assert_eq!(refusals("list&lt;uint8&gt;[4]"), Vec::<String>::new());
    }

    /// docs/adr/0156, D17: one field of no form leaves an event's data out of
    /// the model whole, so the read of any other field, and of the data as one
    /// value, names the field that does and its kind. Turns red if a field
    /// that has a form is refused as one the schema does not declare, or the
    /// refusal names no cause.
    #[test]
    fn a_field_left_out_with_another_is_refused_by_the_other_s_kind() {
        for (schema, event, read, cause) in [
            (
                "event_counted.scxml",
                "counted.sent",
                "_event.data.hops",
                "`kept` holds a list of a lower count, whose form (docs/adr/0156, D17) no \
                 translation writes yet",
            ),
            (
                "schema_reading.scxml",
                "reading.taken",
                "_event.data.sensor",
                "`value` holds a binary floating number, which the model holds no form of",
            ),
        ] {
            let found = refusals_of_a_read(schema, event, read);
            let expected = format!(
                "`{read}` is not held: the model holds none of the event's data, whose field \
                 {cause}"
            );
            assert!(
                matches!(found.as_slice(), [said] if said.contains(&expected)),
                "missing {expected:?} in {found:#?}"
            );
        }
    }

    /// docs/adr/0115, D15 and docs/adr/0108, D5: an event from outside whose
    /// data holds a list is given as each record the exploration names, the
    /// list the sequence of its elements, and a loop over that list walks the
    /// field of the event's data. Turns red if an event whose data holds a
    /// list is refused as one the model holds no value of, the list is
    /// written otherwise than its elements in order, or the loop walks a
    /// `<data>`.
    #[test]
    fn an_event_from_outside_carries_a_list_a_loop_walks() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
                <datamodel>
                    <data id="seen" sce:type="set&lt;string[8]&gt;[4]"/>
                </datamodel>
                <state id="a">
                    <transition event="batch.item" type="internal">
                        <sce:clear target="seen"/>
                        <foreach array="_event.data.tags" item="tag">
                            <sce:put target="seen" key="tag"/>
                        </foreach>
                    </transition>
                </state>
            </scxml>"#,
        );
        let outside = ["batch.item".to_string()];
        let payloads = [ExploredValues {
            name: "batch.item".to_string(),
            values: vec![concat!(
                r#"{"id": 1, "amount": "5", "label": "a", "level": "low", "due": null, "#,
                r#""blob": {"hex": ""}, "tags": ["x", "yz"]}"#
            )
            .to_string()],
            line: None,
        }];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &payloads,
                    deployed: &[],
                    sampled: &[],
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model");
        assert_eq!(
            model.tables.outside.get("batch.item"),
            Some(&vec![concat!(
                "Variant(\"Ev_batch_2eitem\", [id |-> 1, amount |-> 5, label |-> <<97>>, ",
                "level |-> \"low\", due |-> Absent, blob |-> <<>>, ",
                "tags |-> <<<<120>>, <<121, 122>>>>])"
            )
            .to_string()])
        );
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            ").tags, DocThen",
            " == SetPut(DocThen",
            ".seen, DocItem",
            ", 4) IN IF DocPut",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0115, D15 and docs/adr/0108, D8: a value the exploration
    /// names for a list, a set or a map is written in the saved form, an
    /// array of its elements, of its keys, or of its entries, each a key and
    /// its value, and is the sequence of them in that order; one past the
    /// bound, one that writes a key twice and an entry that is no pair are
    /// each named. Turns red if a value is reordered, one past its bound or
    /// with a key twice is taken, or a map's entry is read as a key alone.
    #[test]
    fn a_collection_the_exploration_names_is_its_saved_form_in_order() {
        let model = model_of(STATIC_LEVEL);
        let Ok(tables) = DocumentTables::of(&model) else {
            panic!("the tables of the document");
        };
        let mut writer = Writer::new(&model, &tables, Role::Machine, DOCUMENT_PREFIX);
        let number = Held::Integer(Width {
            signed: false,
            bits: 8,
        });
        let list = Held::List {
            elem: Box::new(number.clone()),
            bound: 2,
        };
        let set = Held::Set {
            key: Box::new(Held::Text { bound: 4 }),
            bound: 3,
        };
        let map = Held::Map {
            key: Box::new(number),
            value: Box::new(Held::Boolean),
            bound: 2,
        };
        for (held, written, expected) in [
            (&list, "[4, 9]", Ok("<<4, 9>>")),
            (&list, "[]", Ok("<<>>")),
            (
                &list,
                "[1, 2, 3]",
                Err("[1,2,3] holds 3, past the 2 of list<uint8>[2]"),
            ),
            (
                &list,
                "7",
                Err("7 is no list<uint8>[2], written as an array"),
            ),
            (&set, r#"["b", "a"]"#, Ok("<<<<98>>, <<97>>>>")),
            (
                &set,
                r#"["a", "a"]"#,
                Err(r#"["a","a"] writes a key of a set<string[4]>[3] twice"#),
            ),
            (
                &map,
                "[[2, true], [1, false]]",
                Ok("<<<<2, TRUE>>, <<1, FALSE>>>>"),
            ),
            (
                &map,
                "[[2, true], [2, false]]",
                Err("[[2,true],[2,false]] writes a key of a map<uint8, bool>[2] twice"),
            ),
            (
                &map,
                "[[2]]",
                Err("[2] is no entry of a map<uint8, bool>[2], written [key, value]"),
            ),
        ] {
            assert_eq!(
                writer.explored_value(held, written),
                expected.map(str::to_string).map_err(str::to_string),
                "{written}"
            );
        }
    }

    /// docs/adr/0156, D17 and docs/adr/0050: a bound the build gives another
    /// number by its name is a cutoff of the model by that name: the model
    /// holds the list, the map or the set within the number given, and a
    /// verdict that holds names the limit as a bound it holds within. Turns
    /// red if the model is written at the number the document wrote, the
    /// limit is no bound of a verdict, or a document built as written names
    /// one.
    #[test]
    fn a_limit_the_build_gives_is_a_cutoff_a_verdict_names() {
        const SEATS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="a">
            <datamodel>
                <data id="seats" sce:type="map&lt;uint32, bool&gt;[max_seats=64]"/>
            </datamodel>
            <state id="a"/>
        </scxml>"#;
        // The bounds a verdict names and the text of both modules, the
        // document parsed and its model written under the limits.
        let built = |limits: &crate::limits::Limits| {
            let _scope = crate::limits::scope(limits);
            let model = write(&model_of(SEATS), "doc.scxml", Options::default()).expect("a model");
            (model.tables.bounds, format!("{}{}", model.text, model.flat))
        };
        let given = crate::limits::Limits::parse(["max_seats=2"]).expect("a limit");
        let (bounds, text) = built(&given);
        assert_eq!(
            bounds,
            ["the limit `max_seats` the model is built with (2)"]
        );
        assert!(text.contains("IsMap(d.seats, 2, "), "{text}");
        let (bounds, text) = built(&crate::limits::Limits::none());
        assert!(bounds.is_empty(), "{bounds:?}");
        assert!(text.contains("IsMap(d.seats, 64, "), "{text}");
    }

    /// docs/adr/0156, D17: a binary floating number is refused where it is
    /// declared, by name; a text, a list and a map are held, and a join of
    /// texts assigned to one is computed (amended 2026-12-09). Turns red if
    /// the number is let through or refused as another kind, or a text, a
    /// list, a map or the join is refused.
    #[test]
    fn a_kind_without_a_form_is_refused_by_its_name() {
        let mut found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="r" sce:type="float64" expr="1.5"/>
                    <data id="t" sce:type="string[8]" expr="''"/>
                    <data id="u" sce:type="string[16]" expr="''"/>
                    <data id="l" sce:type="list&lt;uint8&gt;[2]"/>
                    <data id="m" sce:type="map&lt;uint32, int32&gt;[2]"/>
                </datamodel>
                <state id="a">
                    <transition event="go" type="internal">
                        <assign location="u" expr="t + 'x'"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        found.sort();
        assert_eq!(found, [format!("the <data> `r`: {}", Construct::Real)]);
    }

    /// `text` with the number each fresh name the printer gives a computed
    /// answer ends in taken away, so an expectation reads the shape of a
    /// computation and not how many names were given before it.
    fn unnumbered(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            if c.is_ascii_digit() && (out.ends_with("DocAnswer") || out.ends_with("DocGot")) {
                continue;
            }
            out.push(c);
        }
        out
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a `<log>` whose expression
    /// joins texts has its model, a step that changes nothing and whose one
    /// outcome is error.execution where an operand can fail. A join of a
    /// field of a record and of a variable with texts (`'id=' + r.f + ' n=' +
    /// n`) cannot fail and leaves the datamodel as it was; a join whose
    /// operands are checked operations, one of them inside a nested join,
    /// computes each in order and raises error.execution where one fails.
    /// Turns red if a log that joins texts is refused, its value is written
    /// where nothing reads it, an operand's failure is not computed, the
    /// operands are computed out of order, or a nested join is refused.
    #[test]
    fn a_log_that_joins_texts_is_computed_for_its_failures_alone() {
        let text = unnumbered(&both(&static_fixture(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="event_member.scxml" as="Member"/>
                <datamodel>
                    <data id="n" sce:type="uint8" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="calendar.member" cond="n === 0" type="internal">
                        <log label="x" expr="'id=' + _event.data.role + ' step: a'"/>
                    </transition>
                    <transition event="calendar.member" type="internal">
                        <log label="x" expr="'id=' + _event.data.role + ' n=' + n"/>
                    </transition>
                    <transition event="past" type="internal">
                        <log label="x" expr="'n+1=' + (n + 1) + (' n*2=' + n * 2)"/>
                    </transition>
                    <transition event="error.execution" type="internal"/>
                </state>
            </scxml>"##,
        )));
        for expected in [
            "block = \"states.a.transitions[0]\" -> Unchanged(data)",
            "block = \"states.a.transitions[1]\" -> Unchanged(data)",
            "(DocGot) == Unchanged(data) IN Computed(data, (LET DocAnswer == \
             Add(\"uint8\", data.n, 1) IN IF IsOk(DocAnswer) THEN (LET DocAnswer == \
             Mul(\"uint8\", data.n, 2) IN IF IsOk(DocAnswer) THEN Ok(UNIT) ELSE IF \
             IsFail(DocAnswer) THEN Fail(FailureOf(DocAnswer)) ELSE Beyond) ELSE IF \
             IsFail(DocAnswer) THEN Fail(FailureOf(DocAnswer)) ELSE Beyond), DocGot",
            ", <<Variant(\"Ev_error_2eexecution\", UNIT)>>))",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09, and docs/adr/0109, Open
    /// question 9: a `<log>` of a value read from a field its schema marks is
    /// written by every lane as the mark's marker, and computes nothing, so it
    /// cannot fail; the same operation on an unmarked value is computed for
    /// its failure. Turns red if a marked value a log reads is computed, so
    /// that the model raises error.execution where no lane does.
    #[test]
    fn a_log_of_a_marked_value_computes_nothing() {
        let text = unnumbered(&both(&static_fixture(
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="schema_password_attempt.scxml" as="Attempt"/>
                <datamodel>
                    <data id="n" sce:type="uint8" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="password.attempt" type="internal">
                        <log label="x" expr="'left=' + (len(_event.data.password) - 1)"/>
                    </transition>
                    <transition event="go" type="internal">
                        <log label="x" expr="'left=' + (n - 1)"/>
                    </transition>
                    <transition event="error.execution" type="internal"/>
                </state>
            </scxml>"##,
        )));
        for expected in [
            "block = \"states.a.transitions[0]\" -> Unchanged(data)",
            " == Unchanged(data) IN Computed(data, (LET DocAnswer == \
             Sub(\"uint8\", data.n, 1) IN",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09: an operand a join of texts
    /// does not carry, whose text is not the same on every lane, is refused
    /// in a `<log>` as every lowering refuses it. Turns red if a log that
    /// joins a boolean is given a model, or refused by other words.
    #[test]
    fn a_log_that_joins_a_boolean_is_refused_by_what_it_joins() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="n" sce:type="uint8" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="go" type="internal">
                        <log label="x" expr="'on=' + (n === 0)"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        assert_eq!(
            found,
            [
                "transition 0 of state `a`: `'on=' + (n === 0)`: a concatenation of texts with \
              a boolean, whose text is not the same on every lane"
            ]
        );
    }

    /// docs/adr/0156, D17: every delayed send of the fixtures, its id written
    /// or generated, to the external queue or to the internal one, and every
    /// `<cancel>`, by a literal id or by the one a `sendidexpr` computes, has
    /// its model. A delayed send to `#_internal` is a `RaisedLater`, pending
    /// under its id as a `SentLater` is and due onto the internal queue. A
    /// generated id is the least free one under a prefix no text of the
    /// document begins with, past the sends pending and those the block made
    /// before it. Turns red if a `delayexpr`, an `idlocation`, a `<cancel>` or
    /// a delay to the internal queue is refused again, such a delay is written
    /// as a send to the external queue or as a raise at once, or a generated
    /// id is chosen without the sends the block made before it.
    #[test]
    fn delayed_sends_their_ids_and_their_cancels_have_their_model() {
        let timers = both(&static_file("static_timers.scxml"));
        let inner = "Variant(\"Ev_inner\", UNIT), Absent, <<49, 115>>)";
        let at = timers
            .find(inner)
            .unwrap_or_else(|| panic!("missing {inner:?} in\n{timers}"));
        assert!(
            timers[..at]
                .rsplit(" == ")
                .next()
                .is_some_and(|made| made.starts_with("RaisedLater(")),
            "the delayed send to #_internal is no RaisedLater in\n{timers}"
        );
        for expected in [
            "Variant(\"Ev_timeout\", UNIT), Present(<<116, 105, 109, 101, 114>>), \
             <<53, 115>>)",
            "Variant(\"Ev_beat\", UNIT), Absent, <<50, 115>>)",
        ] {
            assert!(
                timers.contains(expected),
                "missing {expected:?} in\n{timers}"
            );
        }
        let ids = both(&static_file("static_send_idlocation.scxml"));
        for expected in [
            "DocIdPrefix == <<95, 115, 99, 101, 95>>",
            "FreshId(DocIdPrefix, pending, <<>>, <<data.first, data.second>>)",
            "FreshId(DocIdPrefix, pending, DocBefore",
            "[data EXCEPT !.first = DocId",
            "(IF IsDuration(DocGot",
            "Cancelled(data, data.first)",
            "Cancelled(data, data.second)",
        ] {
            assert!(ids.contains(expected), "missing {expected:?} in\n{ids}");
        }
        let by_expr = both(&static_file("static_cancel_expr.scxml"));
        for expected in [
            "SentLater(data, Variant(\"Ev_a_2edue\", UNIT), Present(<<97>>), \
             <<50, 48, 48, 109, 115>>)",
            "Variant(\"Ev_b_2edue\", UNIT), Present(<<98>>), <<50, 48, 48, 109, 115>>)",
            "Cancelled(data, data.which)",
            " == Cancelled(data, DocGot",
        ] {
            assert!(
                by_expr.contains(expected),
                "missing {expected:?} in\n{by_expr}"
            );
        }
        assert!(!by_expr.contains("IdPrefix"), "{by_expr}");
    }

    /// A `sce-static` document whose blocks send under an id and cancel it,
    /// in both orders, and cancel an id no send of it holds.
    const TIMED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <datamodel>
            <data id="seen" sce:type="uint32" expr="0"/>
        </datamodel>
        <state id="a">
            <transition event="go" type="internal">
                <send event="ping" id="t" delay="1s"/>
                <cancel sendid="t"/>
            </transition>
            <transition event="again" type="internal">
                <cancel sendid="t"/>
                <send event="ping" id="t" delay="1s"/>
            </transition>
            <transition event="drop" type="internal">
                <cancel sendid="never"/>
            </transition>
            <transition event="ping" type="internal"/>
        </state>
    </scxml>"#;

    /// docs/adr/0156, D17: a block's delayed sends and cancels are timers in
    /// the order the block runs them, so a send and then a cancel of its id
    /// leave nothing pending, and a cancel and then a send leave the send
    /// (EffectsLaws.tla's `TimerContract` judges `Timed` of each). Turns red
    /// if a block's timers are composed in another order, a send loses its
    /// id, or a cancel is refused or dropped.
    #[test]
    fn a_send_and_a_cancel_of_its_id_are_timers_in_the_order_run() {
        let text = written(TIMED, Options::default());
        let sent = |d: &str| {
            format!("SentLater({d}, Variant(\"Ev_ping\", UNIT), Present(<<116>>), <<49, 115>>)")
        };
        let cancelled = |d: &str| format!("Cancelled({d}, <<116>>)");
        for (block, name, first, second) in [
            (0, "DocThen1", sent("data"), cancelled("DocThen1")),
            (1, "DocThen2", cancelled("data"), sent("DocThen2")),
        ] {
            let expected = format!(
                "block = \"states.a.transitions[{block}]\" -> {}",
                stepped(name, "$data", &second, |step| format!(
                    "Then({first}, {step})"
                ))
            );
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: a `<cancel>` of an id no send of the document
    /// holds is a timer of that id like any other, which changes nothing
    /// pending (EffectsLaws.tla's `TimerContract`). Turns red if such a
    /// cancel is refused, dropped, or written with another id.
    #[test]
    fn a_cancel_of_an_id_never_made_is_a_timer_of_that_id() {
        let text = written(TIMED, Options::default());
        let expected =
            "block = \"states.a.transitions[2]\" -> Cancelled(data, <<110, 101, 118, 101, 114>>)";
        assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        assert!(!text.contains("IdPrefix"), "{text}");
    }

    /// A `sce-static` document whose computed delay and computed id can
    /// each fail, and which takes error.execution.
    const FAILING: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <datamodel>
            <data id="scale" sce:type="uint32" expr="3"/>
        </datamodel>
        <state id="a">
            <transition event="late" type="internal">
                <send event="ping" delayexpr="(scale * 2000000000) &gt; 1 ? '200ms' : '300ms'"/>
            </transition>
            <transition event="drop" type="internal">
                <cancel sendidexpr="(scale * 2000000000) &gt; 1 ? 'a' : 'b'"/>
            </transition>
            <transition event="error.execution" type="internal"/>
        </state>
    </scxml>"#;

    /// docs/adr/0156, D17: a `delayexpr` is evaluated where Appendix D
    /// evaluates the send's other arguments, and one that fails, or computes
    /// a text that is no CSS2 time, raises error.execution and sends nothing;
    /// a `sendidexpr` that fails raises it and cancels nothing; the send that
    /// passes is made with the delay computed. Turns red if either is
    /// computed as though it cannot fail, a delay is not checked as a time,
    /// the send is made with another delay than the one tested, or the
    /// failure raises another event or none where the document's events hold
    /// error.execution.
    #[test]
    fn a_delay_or_an_id_that_fails_raises_error_execution() {
        let error = "<<Variant(\"Ev_error_2eexecution\", UNIT)>>";
        let text = written(FAILING, Options::default());
        let tested = "(IF IsDuration(";
        let at = text.find(tested).map(|at| at + tested.len());
        let delay = at
            .and_then(|at| text[at..].find(')').map(|end| &text[at..at + end]))
            .unwrap_or_else(|| panic!("no delay tested in\n{text}"));
        assert!(delay.starts_with("DocGot"), "{delay}");
        for expected in [
            "block = \"states.a.transitions[0]\" -> (LET ".to_string(),
            format!(
                "THEN SentLater(data, Variant(\"Ev_ping\", UNIT), Absent, {delay}) ELSE \
                 Failed(data, {error})) IN Computed(data, "
            ),
            format!(", {delay}Step, {error})"),
            "block = \"states.a.transitions[1]\" -> (LET ".to_string(),
            " == Cancelled(data, DocGot".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        // A `<send>` puts error.execution among the document's events whether
        // or not a transition takes it, as every lane raises it for one.
        let untaken = FAILING.replace(
            r#"<transition event="error.execution" type="internal"/>"#,
            "",
        );
        let text = written(&untaken, Options::default());
        assert!(
            text.contains(&format!("ELSE Failed(data, {error})) IN Computed(data, ")),
            "{text}"
        );
    }

    /// docs/adr/0156, D17: a `delayexpr` that joins a count to its unit is
    /// checked as a time where the count can be one that is none, a negative
    /// one, and sent as it is where every value of the count is a time; the
    /// delay the send is made with is the text the count spells joined to its
    /// unit (Values.tla's DecimalText). Turns red if a count that may be
    /// negative is sent unchecked, one that is always a time is checked, or
    /// the send is made with a delay of another count or unit.
    #[test]
    fn a_count_joined_to_its_unit_is_checked_where_it_may_be_no_time() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="wait" sce:type="uint16" expr="5"/>
                    <data id="shift" sce:type="int32" expr="5"/>
                </datamodel>
                <state id="a">
                    <transition event="soon" type="internal">
                        <send event="ping" delayexpr="wait + 'ms'"/>
                    </transition>
                    <transition event="maybe" type="internal">
                        <send event="ping" delayexpr="shift + 's'"/>
                    </transition>
                    <transition event="error.execution" type="internal"/>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "block = \"states.a.transitions[0]\" -> SentLater(data, Variant(\"Ev_ping\", UNIT), \
             Absent, DecimalText(data.wait) \\o <<109, 115>>)",
            "block = \"states.a.transitions[1]\" -> (IF CountIsTime(data.shift, <<115>>) THEN \
             SentLater(data, Variant(\"Ev_ping\", UNIT), Absent, DecimalText(data.shift) \\o \
             <<115>>) ELSE Failed(data, <<Variant(\"Ev_error_2eexecution\", UNIT)>>))",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// A document whose sends to its internal queue wait a delay computed in
    /// each shape a count takes: what is left of a time measured against the
    /// turn's instant and nothing where it has passed, a count as it is held,
    /// one that may be absent with what stands for it, and one chosen by a
    /// flag.
    const INSTANT_DELAYS: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <datamodel>
            <data id="made_ms" sce:type="uint64" expr="0"/>
            <data id="every_ms" sce:type="uint64" expr="100"/>
            <data id="revive_ms" sce:type="optional&lt;uint64&gt;" expr="null"/>
            <data id="beat" sce:type="bool" expr="false"/>
        </datamodel>
        <state id="a">
            <transition event="first" type="internal">
                <send event="due" target="#_internal" id="t"
                      delayexpr="(made_ms + every_ms &gt; _x.now_ms ? made_ms + every_ms - _x.now_ms : 0) + 'ms'"/>
            </transition>
            <transition event="next" type="internal">
                <cancel sendid="t"/>
                <send event="due" target="#_internal" id="t" delayexpr="every_ms + 'ms'"/>
            </transition>
            <transition event="revive" type="internal">
                <send event="due" target="#_internal" id="r" delayexpr="(revive_ms ?? 0) + 'ms'"/>
            </transition>
            <transition event="cull" type="internal">
                <send event="due" target="#_internal" id="c"
                      delayexpr="(beat ? (revive_ms ?? 0) : 0) + 'ms'"/>
            </transition>
            <transition event="due" type="internal"/>
        </state>
    </scxml>"##;

    /// docs/adr/0172, D3: a delay computed from the turn's instant is a count
    /// like any other, joined to its unit as the build reads it, and the
    /// instant in it is the field every read of the turn reads; the model
    /// says that its sends wait and which moment is the last, which is what a
    /// clock of them is written from. With no moment named the instant is
    /// refused in the delay as at any other read, and each delay that reads
    /// none is translated all the same. Turns red if a delay that reads the
    /// instant is refused where moments are named, a count in one of these
    /// shapes is read as a text or sent to another queue, the model keeps no
    /// word of its delays or of its last moment, or says either of a document
    /// that has none.
    #[test]
    fn a_delay_computed_from_the_turns_instant_has_its_model() {
        let document = static_fixture(INSTANT_DELAYS);
        let outside = ["first", "next", "revive", "cull"].map(str::to_string);
        let sampled = [ExploredValues {
            name: crate::forge::expr::TURN_INSTANT.to_string(),
            values: vec!["250".to_string(), "0".to_string(), "100".to_string()],
            line: Some(4),
        }];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &[],
                    deployed: &[],
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model");
        assert!(model.tables.delays);
        assert_eq!(model.tables.last_moment, Some(250));
        let text = format!("{}{}", model.text, model.flat);
        let block = |number: usize| {
            let opens = format!("block = \"states.a.transitions[{number}]\" -> ");
            let at = text
                .find(&opens)
                .unwrap_or_else(|| panic!("missing {opens:?} in\n{text}"))
                + opens.len();
            // A block is written to the next one, or to the blank line that
            // ends the definition of them all.
            let rest = &text[at..];
            let ends = [rest.find("block = \""), rest.find("\n\n")]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(rest.len());
            &rest[..ends]
        };
        for number in 0..4 {
            let written = block(number);
            for expected in ["RaisedLater(", "DecimalText(", " \\o <<109, 115>>)"] {
                assert!(
                    written.contains(expected),
                    "transition {number}: missing {expected:?} in\n{written}"
                );
            }
        }
        assert!(block(0).contains("._x_now_ms"), "{}", block(0));
        assert!(block(1).contains("Cancelled("), "{}", block(1));
        for number in 1..4 {
            assert!(!block(number).contains("._x_now_ms"), "{}", block(number));
        }

        // With no moment named the instant is refused where the first delay
        // reads it, and nothing else of the document is.
        let found = refused(&document, Options::default());
        assert!(!found.is_empty());
        for refusal in &found {
            assert!(
                refusal.starts_with("transition 0 of state `a`: ")
                    && refusal.ends_with(&format!("`_x.now_ms` is {INSTANT}")),
                "{found:#?}"
            );
        }

        // The controls: sends that wait in a document that reads no instant,
        // and an instant read by a document none of whose sends wait.
        let timers = write(
            &static_file("static_timers.scxml"),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        assert!(timers.tables.delays);
        assert_eq!(timers.tables.last_moment, None);
        let read = write(
            &static_fixture(INSTANT_READ),
            "doc.scxml",
            Options {
                events: &["tick".to_string(), "seen".to_string()],
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &[],
                    deployed: &[],
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model");
        assert!(!read.tables.delays);
        assert_eq!(read.tables.last_moment, Some(250));
    }

    /// The model of [`INSTANT_DELAYS`] where the exploration names the moments
    /// 0, 100 and 250 of the turn's instant: its model holds the instant, and
    /// its sends wait.
    fn instant_delays_model() -> DocumentModel {
        let outside = ["first", "next", "revive", "cull"].map(str::to_string);
        let sampled = [ExploredValues {
            name: crate::forge::expr::TURN_INSTANT.to_string(),
            values: vec!["250".to_string(), "0".to_string(), "100".to_string()],
            line: Some(4),
        }];
        write(
            &static_fixture(INSTANT_DELAYS),
            "doc.scxml",
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &[],
                    deployed: &[],
                    sampled: &sampled,
                    origins: &[],
                    decoded: &[],
                },
                ..Options::default()
            },
        )
        .expect("a model")
    }

    /// docs/adr/0172, D3 (one clock) and D6: where the model holds the turn's
    /// instant, its timed module counts the clock's milliseconds beside the
    /// ticks left to each send, from the instant the start was given; a step
    /// that opens a turn opens it at the instant on the clock, every other
    /// step keeps the clock, a tick moves it by one tick's milliseconds,
    /// whether or not a send waits, never past the last moment, and a send
    /// left waiting where the clock ends is excused the fairness each send is
    /// owed. A model that holds no instant is written as before. Turns red if
    /// an event from outside or a send coming due opens a turn at an instant
    /// the clock is not at, a step of the interpreter or a call moves the
    /// clock, a tick does not, the clock passes the last moment or waits for
    /// a send to tick, the start's instant is not the clock's origin, a send
    /// the clock's end strands is owed its coming due, the one clock is no
    /// part a run may take out (`ClockOpensTurns`), or the clock or its part
    /// is written for a model that holds no instant.
    #[test]
    fn a_timed_module_reads_the_turns_instant_on_its_clock() {
        let model = instant_delays_model();
        assert_eq!(model.tables.last_moment, Some(250));
        let timed = &model.timed;
        let definition = |name: &str| -> String {
            let opens = format!("\n{name} ==");
            let at = timed
                .find(&opens)
                .unwrap_or_else(|| panic!("missing {opens:?} in\n{timed}"));
            // A definition runs to the blank line or the comment that follows
            // it: the four steps of the interpreter are written one to a line.
            let rest = &timed[at + 1..];
            let ends = [rest.find("\n\n"), rest.find("\n\\*")]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(rest.len());
            rest[..ends].to_string()
        };
        for expected in [
            "    left,\n    \\* the turn's instant on the clock",
            "    clockNow\n\ntimedVars == <<vars, left, clockNow>>\n",
            "\nLastMoment == 250\n",
            "\nClockEnded == clockNow + DelayUnit > LastMoment\n",
            "\nClockOnAMoment == \\E co_d \\in DocSample(FALSE, datamodel) : \
             co_d._x_now_ms = clockNow\n",
            "\nTurnOnClock == Settled /\\ ~(Settled') => datamodel'._x_now_ms = clockNow\n",
            "\nTimedInit == Init /\\ left = DocClock!NoTicks /\\ clockNow = datamodel._x_now_ms\n",
            "    TickBounded,\n    \\* a turn opens at the instant on the clock",
            "\n    \\* @type: Bool;\n    ClockOpensTurns\n\nVARIABLES\n",
            "\nTimedArrive(e) == Arrive(e) /\\ UNCHANGED <<left, clockNow>> /\\ \
             (ClockOpensTurns => TurnOnClock)\n",
            "\nTimedCall == Call /\\ UNCHANGED <<left, clockNow>>\n",
            "\nTick == TickReady /\\ DocClock!Ticked /\\ clockNow' = clockNow + DelayUnit \
             /\\ UNCHANGED vars\n",
            "\nDueNowEnabled(n) == DueEnabled(n) /\\ DocClock!DueNow(n) /\\ \
             (Settled => ClockOnAMoment)\n",
            "\nSendsComeDue == \\A n \\in Marks : []<>(~MarkHeld(n)) \\/ <>[](~DueEnabled(n)) \
             \\/ <>[]LeftAtClockEnd(n)\n",
            "\nTimeWaitsForSettling == [][(DocClock!Ticking \\/ clockNow' # clockNow) => \
             Settled]_timedVars\n",
        ] {
            assert!(timed.contains(expected), "missing {expected:?} in\n{timed}");
        }
        for step in ["TimedStart", "TimedMacrostep", "TimedExternal", "TimedStop"] {
            assert!(
                definition(step).ends_with(" /\\ UNCHANGED clockNow"),
                "{}",
                definition(step)
            );
        }
        assert!(
            definition("TimedDue(i)").ends_with(
                "\n    /\\ (ClockOpensTurns => TurnOnClock)\n    /\\ UNCHANGED clockNow"
            ),
            "{}",
            definition("TimedDue(i)")
        );
        let ready = definition("TickReady");
        for part in [
            "    /\\ phase = \"loop\"\n",
            "    /\\ TickBounded => (ClockOnAMoment => \\A n \\in DOMAIN left : left[n] > 0)\n",
            "    /\\ ~ClockEnded",
        ] {
            assert!(ready.contains(part), "missing {part:?} in\n{ready}");
        }
        // Time passes on the instant's clock whether or not a send waits: the
        // clock's own rule, which waits for one, is not the rule here.
        assert!(!ready.contains("TickAllowed"), "{ready}");

        // The controls: a model that holds no instant, with sends that wait
        // and with none, has no clock of the instant, and its timed module is
        // the one every such document has.
        let timers = write(
            &static_file("static_timers.scxml"),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        for model in [timers, modelled(BARE)] {
            assert!(!model.timed.contains("clockNow"), "{}", model.timed);
            assert!(!model.timed.contains("ClockOpensTurns"), "{}", model.timed);
            assert!(!model.timed.contains("LastMoment"), "{}", model.timed);
            assert!(
                model
                    .timed
                    .contains("\nTickReady == DocClock!TickAllowed(phase = \"loop\", Settled)\n"),
                "{}",
                model.timed
            );
            assert!(
                model.timed.contains("\ntimedVars == <<vars, left>>\n"),
                "{}",
                model.timed
            );
        }
    }

    /// docs/adr/0156, D17: the ids the machine generates begin with a prefix
    /// no text the document writes begins with, the shortest such one of
    /// `_sce_` and the underscores after it. Turns red if the prefix is one
    /// a text of the document begins with, or longer than it needs to be.
    #[test]
    fn a_generated_id_begins_with_a_prefix_no_text_begins_with() {
        let texts = |all: &[&str]| {
            all.iter()
                .map(|text| text.to_string())
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(id_prefix(&texts(&[]), false), "_sce_");
        assert_eq!(id_prefix(&texts(&["_sce", "a_sce_", ""]), false), "_sce_");
        assert_eq!(id_prefix(&texts(&["_sce_1"]), false), "_sce__");
        assert_eq!(id_prefix(&texts(&["_sce_1", "_sce__"]), false), "_sce___");
        // docs/adr/0156, D17, amended 2026-12-09: where the document joins a
        // text that is no literal, the prefix holds a code point no literal
        // holds, its own where one is, else the least from `!` up that is no
        // digit and no minus sign.
        assert_eq!(id_prefix(&texts(&["_sce_1", "x"]), false), "_sce__");
        assert_eq!(id_prefix(&texts(&["_sce_1", "x"]), true), "_sce__!");
        assert_eq!(id_prefix(&texts(&["a"]), true), "_sce_");
        assert_eq!(id_prefix(&texts(&["_sce!"]), true), "_sce_\"");
        assert_eq!(id_prefix(&texts(&["_sce!\"#$%&'()*+,"]), true), "_sce_.");
        let model = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="kept" sce:type="string[32]" expr="'_sce_0'"/>
                </datamodel>
                <state id="a">
                    <transition event="go" type="internal">
                        <send idlocation="kept" event="ping" delay="1s"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        assert!(
            model.contains("DocIdPrefix == <<95, 115, 99, 101, 95, 95>>"),
            "{model}"
        );
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a join is computed as the
    /// texts of its operands in order and held to the place it is stored in,
    /// a join of literals is the literal it spells, two texts are ordered by
    /// TextOrder, `matches` and `search` test a text by the automaton the
    /// build compiles, and a machine that generates ids and joins a text that
    /// is no literal keeps its ids apart by a code point no literal holds.
    /// Turns red if any of them is refused, a join is printed otherwise, the
    /// automaton is not the build's, or the id prefix holds no such code
    /// point.
    #[test]
    fn texts_are_joined_ordered_and_tested_in_the_model() {
        let text = written(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="t" sce:type="string[8]" expr="''"/>
                    <data id="u" sce:type="string[32]" expr="''"/>
                    <data id="n" sce:type="int32" expr="0"/>
                    <data id="kept" sce:type="string[32]" expr="'_sce_0'"/>
                </datamodel>
                <state id="a">
                    <transition event="key" type="internal">
                        <assign location="u" expr="'key:' + t + ':' + n"/>
                    </transition>
                    <transition event="fold" type="internal">
                        <assign location="u" expr="'a' + 'b' + 1"/>
                    </transition>
                    <transition event="before" cond="t &lt; u" type="internal"/>
                    <transition event="after" cond="t &gt;= u" type="internal"/>
                    <transition event="shaped" cond="matches(t, 'a|b')" type="internal"/>
                    <transition event="holds" cond="search(t, 'a|b')" type="internal"/>
                    <transition event="go" type="internal">
                        <send idlocation="kept" event="ping" delay="1s"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        let automaton = static_terms::Automaton::of(
            &crate::forge::regexp_literal::compiled("a|b")
                .expect("an I-Regexp")
                .expanded(),
        )
        .arguments();
        for expected in [
            "StoreText(32, (<<107, 101, 121, 58>> \\o data.t \\o <<58>> \\o IntegerText(data.n)))"
                .to_string(),
            "<<97, 98, 49>>".to_string(),
            "(TextOrder(data.t, data.u) < 0)".to_string(),
            "(TextOrder(data.t, data.u) >= 0)".to_string(),
            format!("RegexpTest({automaton}, FALSE, data.t)"),
            format!("RegexpTest({automaton}, TRUE, data.t)"),
            "DocIdPrefix == <<95, 115, 99, 101, 95, 95, 33>>".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a normal form of a text and a
    /// test of one are read from a table the build computes by the Rust
    /// lane's own function over every text the form is applied to: each text
    /// the exploration names for an event from outside and the empty text the
    /// data of another event reads as, each text a place holds, and a join of
    /// them. Turns red if a form is refused, a table misses a text its form is
    /// applied to or answers otherwise than the build computes
    /// (`NormalForm::of`), or an application reads no table.
    #[test]
    fn a_normal_form_is_read_from_the_table_the_build_computes() {
        let document = fixture_text(
            "normal_forms",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="idle">
                <sce:import kind="event-schema" src="schema_nfkc_text.scxml" as="Given"/>
                <datamodel>
                    <data id="compatible" sce:type="string[704]" expr="''"/>
                    <data id="kept" sce:type="string[800]" expr="''"/>
                </datamodel>
                <state id="idle">
                    <transition event="text.given" cond="is_stabilized(_event.data.text)" type="internal">
                        <assign location="compatible" expr="nfkc(_event.data.text)"/>
                        <assign location="kept" expr="nfc(compatible + '!')"/>
                    </transition>
                </state>
            </scxml>"#,
        );
        let outside = ["text.given".to_string()];
        let payloads = [ExploredValues {
            name: "text.given".to_string(),
            values: vec![
                r#"{"text": "\uFB01"}"#.to_string(),
                r#"{"text": "a\u0378"}"#.to_string(),
            ],
            line: None,
        }];
        let model = write(
            &document,
            &fixture_path("normal_forms"),
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &payloads,
                    deployed: &[],
                    sampled: &[],
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            "\\* @type: Seq(Int) -> Bool;\nDocTextForm_is_stabilized ==\n    \
             [DocTextFormArg \\in {<<>>, <<97, 888>>, <<64257>>} |->",
            "DocTextFormArg = <<97, 888>> -> FALSE",
            "DocTextFormArg = <<64257>> -> TRUE",
            "\\* @type: Seq(Int) -> Seq(Int);\nDocTextForm_nfkc ==\n    \
             [DocTextFormArg \\in {<<>>, <<97, 888>>, <<64257>>} |->",
            "DocTextFormArg = <<64257>> -> <<102, 105>>",
            "DocTextForm_nfc ==\n    \
             [DocTextFormArg \\in {<<>>, <<33>>, <<97, 888, 33>>, <<102, 105, 33>>} |->",
            "DocTextFormArg = <<102, 105, 33>> -> <<102, 105, 33>>",
            "DocTextForm_is_stabilized[",
            "DocTextForm_nfkc[",
            "DocTextForm_nfc[(",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a test an algorithm applies to
    /// its parameter is read from the table of every text each call of it
    /// hands it, here each text the place it is handed holds, written where
    /// it is declared and from the data of an event from outside; the tables
    /// come before the algorithm that reads them. Turns red if the call is
    /// refused, the algorithm's applications are not read where it is called
    /// (`text_forms::Reader::applied`), a text the place holds is missing, or
    /// a table is written after the operator that reads it.
    #[test]
    fn a_test_an_algorithm_applies_is_read_over_each_argument_of_its_calls() {
        let document = fixture_text(
            "normal_forms",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="idle">
                <sce:import kind="event-schema" src="schema_nfkc_text.scxml" as="Given"/>
                <sce:import kind="algorithm" src="algorithm_stable_text.scxml" as="StableText"/>
                <datamodel>
                    <data id="next" sce:type="string[64]" expr="'x'"/>
                    <data id="stable" sce:type="bool" expr="false"/>
                </datamodel>
                <state id="idle">
                    <transition event="text.given" cond="StableText(next)" type="internal">
                        <assign location="stable" expr="true"/>
                    </transition>
                    <transition event="text.given" type="internal">
                        <assign location="next" expr="_event.data.text"/>
                    </transition>
                </state>
            </scxml>"#,
        );
        let outside = ["text.given".to_string()];
        let payloads = [ExploredValues {
            name: "text.given".to_string(),
            values: vec![r#"{"text": "\uFB01"}"#.to_string()],
            line: None,
        }];
        let model = write(
            &document,
            &fixture_path("normal_forms"),
            Options {
                events: &outside,
                given: Given {
                    manifest: "exploration.scxml",
                    payloads: &payloads,
                    deployed: &[],
                    sampled: &[],
                    ..Given::default()
                },
                ..Options::default()
            },
        )
        .expect("a model");
        let flat = &model.flat;
        for expected in [
            "DocTextForm_is_stabilized ==\n    \
             [DocTextFormArg \\in {<<>>, <<120>>, <<64257>>} |->",
            "DocTextForm_is_nfkc ==\n    [DocTextFormArg \\in {<<>>, <<120>>, <<64257>>} |->",
            "DocTextFormArg = <<64257>> -> FALSE",
            "DocTextForm_is_stabilized[",
            "DocTextForm_is_nfkc[",
            "DocAlgorithm_stable_text(data.next)",
        ] {
            assert!(flat.contains(expected), "missing {expected:?} in\n{flat}");
        }
        let table = flat.find("DocTextForm_is_nfkc ==").expect("the table");
        let operator = flat
            .find("DocAlgorithm_stable_text(DocArg")
            .expect("the operator");
        assert!(table < operator, "{flat}");
    }

    /// docs/adr/0156, D17, amended 2026-12-09: a normal form of texts the
    /// build holds no finite set of is refused by why, where it is written: a
    /// text written from itself, the text of an integer that is no literal,
    /// and the data of an event a member of the product sends. Turns red if
    /// one is let through with a table of some texts of the build's choosing,
    /// or refused by other words.
    #[test]
    fn a_normal_form_of_texts_the_build_cannot_list_is_refused_by_why() {
        let found = refusals(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="t" sce:type="string[16]" expr="''"/>
                    <data id="n" sce:type="int32" expr="0"/>
                    <data id="u" sce:type="string[64]" expr="''"/>
                </datamodel>
                <state id="a">
                    <transition event="grow" type="internal">
                        <assign location="t" expr="nfkc(t + 'a')"/>
                    </transition>
                    <transition event="count" type="internal">
                        <assign location="u" expr="nfkc('n' + n)"/>
                    </transition>
                </state>
            </scxml>"#,
            Options::default(),
        );
        for expected in [
            "the texts a normal form is applied to: `nfkc(t + 'a')`: `nfkc` of `t`, written \
             from a value read from itself, whose texts the build holds no finite set of",
            "the texts a normal form is applied to: `nfkc('n' + n)`: `nfkc` of the text of an \
             integer that is no literal, whose texts the build holds no finite set of",
        ] {
            assert!(
                found.iter().any(|refusal| refusal == expected),
                "missing {expected:?} in {found:#?}"
            );
        }
        let wired = ["text.given".to_string()];
        let found = refused(
            &fixture_text(
                "normal_forms",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="idle">
                    <sce:import kind="event-schema" src="schema_nfkc_text.scxml" as="Given"/>
                    <datamodel>
                        <data id="compatible" sce:type="string[704]" expr="''"/>
                    </datamodel>
                    <state id="idle">
                        <transition event="text.given" type="internal">
                            <assign location="compatible" expr="nfkc(_event.data.text)"/>
                        </transition>
                    </state>
                </scxml>"#,
            ),
            Options {
                wired: &wired,
                ..Options::default()
            },
        );
        let expected =
            "the texts a normal form is applied to: `nfkc(_event.data.text)`: `nfkc` of \
                        the data `text` of the event `text.given`, which a member of the product \
                        sends";
        assert!(
            found.iter().any(|refusal| refusal == expected),
            "missing {expected:?} in {found:#?}"
        );
    }

    /// docs/adr/0156, D17: the texts a generated id is to differ from, every
    /// text of the datamodel: those always held in one sequence, and one held
    /// in an optional or a union's case only where it is. Turns red if a text
    /// held only some of the time is read where it is not, or the texts are
    /// read out of order.
    #[test]
    fn the_texts_a_generated_id_differs_from_are_read_where_they_are_held() {
        assert_eq!(texts_sequence(&[]), "<<>>");
        let found = [
            (None, Texts::One("d.a".to_string())),
            (None, Texts::One("d.b".to_string())),
            (
                Some("IsPresent(d.c)".to_string()),
                Texts::One("c".to_string()),
            ),
            (None, Texts::One("d.e".to_string())),
        ];
        assert_eq!(
            texts_sequence(&found),
            "<<d.a, d.b>> \\o (IF IsPresent(d.c) THEN <<c>> ELSE <<>>) \\o <<d.e>>"
        );
    }

    /// docs/adr/0156, D17: the texts a list, a map or a set holds are read
    /// by a fold over it, each element's in the order the sequence holds
    /// them, a map's key before its value; one that holds no text is not
    /// read. Turns red if the texts of a collection are left out of what a
    /// generated id differs from, a map's value is read as its key, or two
    /// folds one inside another bind one name.
    #[test]
    fn the_texts_a_collection_holds_are_read_by_a_fold_over_it() {
        let text = || Held::Text { bound: 8 };
        let number = || {
            Held::Integer(Width {
                signed: false,
                bits: 8,
            })
        };
        let read = |held: &Held| {
            let (mut next, mut found) = (0, Vec::new());
            let mut names = Printer::new("Doc", &mut next);
            texts_held(held, "d.c", None, 0, &mut names, &mut found);
            texts_sequence(&found)
        };
        assert_eq!(
            read(&Held::Set {
                key: Box::new(text()),
                bound: 3
            }),
            "(LET (* @type: (Seq(Seq(Int)), Seq(Int)) => Seq(Seq(Int)); *) \
             DocTexts1(held_texts0, held_item0) == held_texts0 \\o <<held_item0>> IN \
             FoldSeqLeft(DocTexts1, <<>>, d.c))"
        );
        assert_eq!(
            read(&Held::Map {
                key: Box::new(text()),
                value: Box::new(Held::List {
                    elem: Box::new(text()),
                    bound: 2
                }),
                bound: 3
            }),
            "(LET (* @type: (Seq(Seq(Int)), <<Seq(Int), Seq(Seq(Int))>>) => Seq(Seq(Int)); *) \
             DocTexts2(held_texts0, held_item0) == held_texts0 \\o <<held_item0[1]>> \\o \
             (LET (* @type: (Seq(Seq(Int)), Seq(Int)) => Seq(Seq(Int)); *) \
             DocTexts1(held_texts1, held_item1) == held_texts1 \\o <<held_item1>> IN \
             FoldSeqLeft(DocTexts1, <<>>, held_item0[2])) IN FoldSeqLeft(DocTexts2, <<>>, d.c))"
        );
        assert_eq!(
            read(&Held::List {
                elem: Box::new(number()),
                bound: 3
            }),
            "<<>>"
        );
    }

    /// docs/adr/0156, D17: a `<cancel>` of a document of another data model
    /// is a timer of the id its `sendid` names, after the send of the same
    /// block, and one whose `sendidexpr` computes the id is refused by name.
    /// Turns red if the block's timers are dropped, reordered or keyed
    /// otherwise, or a `sendidexpr` is let through.
    #[test]
    fn a_cancel_by_its_sendid_is_a_timer_and_by_a_sendidexpr_is_refused() {
        let written = write(
            &model_of(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                        datamodel="ecmascript" initial="a">
                    <state id="a">
                        <onentry>
                            <send event="tick" id="x" delay="1s"/>
                            <cancel sendid="x"/>
                        </onentry>
                    </state>
                </scxml>"#,
            ),
            "doc.scxml",
            Options::default(),
        )
        .expect("a model");
        assert_eq!(
            written.tables.blocks["onentry a"].timers,
            vec![
                Timer::Delay {
                    event: vec!["tick".to_string()],
                    id: Some("x".to_string()),
                    delay: "1s".to_string()
                },
                Timer::Cancel("x".to_string()),
            ]
        );
        assert_eq!(
            refusals(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                        datamodel="ecmascript" initial="a">
                    <state id="a">
                        <onentry><cancel sendidexpr="'x'"/></onentry>
                    </state>
                </scxml>"#,
                Options::default()
            ),
            [format!(
                "the <onentry> of state `a`: {}",
                Construct::Cancel("a sendidexpr")
            )]
        );
    }

    /// TLC reads no numeral past a signed 32-bit integer, so each literal the
    /// model writes past that range is recorded, by its value, for a run of
    /// TLC to be refused by (docs/adr/0156, D17); Apalache reads it whole.
    /// Turns red if such a literal is not recorded, recorded twice, or one
    /// within the range is.
    #[test]
    fn a_literal_past_tlcs_range_is_recorded() {
        let model = modelled(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <datamodel>
                    <data id="big" sce:type="uint64" expr="3000000000"/>
                    <data id="small" sce:type="uint32" expr="7"/>
                </datamodel>
                <state id="a">
                    <transition event="go" cond="big &gt; 3000000000" type="internal"/>
                </state>
            </scxml>"#,
        );
        assert_eq!(model.tables.past_tlc, vec![3_000_000_000]);
        assert!(
            model
                .flat
                .contains("Unchanged([data EXCEPT !.big = 3000000000])"),
            "{}",
            model.flat
        );
    }

    /// The shapes of a session's lease that holds its peer: uint64 data, a delayed send re-armed under the same id while a
    /// condition over the data holds, and a `<cancel>` of it by that id.
    const LEASE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="open">
        <datamodel>
            <data id="heard" sce:type="uint64" expr="0"/>
            <data id="armed" sce:type="uint64" expr="0"/>
        </datamodel>
        <state id="open">
            <onentry><send event="lease.check" id="lease" delay="10s"/></onentry>
            <transition event="hear" type="internal">
                <assign location="heard" expr="heard + 1"/>
            </transition>
            <transition event="lease.check" cond="heard !== armed" type="internal">
                <assign location="armed" expr="heard"/>
                <send event="lease.check" id="lease" delay="10s"/>
            </transition>
            <transition event="lease.check" target="closed"/>
            <transition event="close" target="closed">
                <cancel sendid="lease"/>
            </transition>
        </state>
        <final id="closed"/>
    </scxml>"#;

    /// docs/adr/0156, D17: a lease of uint64 data re-armed under its id has its
    /// model, each uint64 held to its width, each send pending under the id
    /// `lease`, and the `<cancel>` of it a timer of that id. Turns red if a
    /// uint64 is refused or held to another width, a send loses its id or its
    /// delay, or the `<cancel>` is refused or dropped.
    #[test]
    fn a_lease_rearmed_under_its_id_and_its_cancel_have_their_model() {
        let lease = "<<108, 101, 97, 115, 101>>";
        let ten = "<<49, 48, 115>>";
        let text = written(LEASE, Options::default());
        for expected in [
            format!(
                "block = \"onentry open\" -> SentLater(data, \
                 Variant(\"Ev_lease_2echeck\", UNIT), Present({lease}), {ten})"
            ),
            "Add(\"uint64\", data.heard, 1)".to_string(),
            "cond = \"heard !== armed\" -> Holds((data.heard # data.armed))".to_string(),
            " == SentLater(DocThen".to_string(),
            format!(
                "Variant(\"Ev_lease_2echeck\", UNIT), Present({lease}), {ten}) IN \
                 Then(Unchanged([data EXCEPT !.armed = data.heard]), DocThen"
            ),
            format!("block = \"states.open.transitions[3]\" -> Cancelled(data, {lease})"),
            "DocDataOK(d) == InWidth(\"uint64\", d.heard) /\\ InWidth(\"uint64\", d.armed)"
                .to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("IdPrefix"), "{text}");
    }

    /// docs/adr/0156, D17, over the fixture every lane runs: the call of an
    /// algorithm that takes a map of the statechart is refused by name, while
    /// the map, the union the call answers, built at its tag, and the uint64
    /// data beside it are held, and the union's tag and the field of its case
    /// each branch reads are no refusal. Turns red if the call is dropped in
    /// silence, or the map, the union, a read of it or a uint64 is refused.
    #[test]
    fn the_call_of_an_algorithm_that_takes_a_map_is_refused_by_name() {
        let found = refused(&static_file("static_map_take.scxml"), Options::default());
        let expected = format!(
            "transition 2 of state `watching`: {}",
            Construct::Action("sce_call".to_string())
        );
        assert!(
            found.contains(&expected),
            "missing {expected:?} in {found:#?}"
        );
        for held in [
            "`resets`",
            "`generation`",
            "`last_duplicate`",
            "`taken`",
            "`took`",
        ] {
            assert!(
                !found
                    .iter()
                    .any(|refusal| refusal.starts_with(&format!("the <data> {held}"))),
                "{held} refused in {found:#?}"
            );
        }
        for read in ["took.kind", "took.last"] {
            assert!(
                !found.iter().any(|refusal| refusal.contains(read)),
                "{read} refused in {found:#?}"
            );
        }
    }

    /// ADR 0057: a `sce-static` document with feature conditions has no model
    /// without a selection of its features, refused naming the features its
    /// conditions name. Turns red if the conditions are read as present in
    /// every variant.
    #[test]
    fn a_sce_static_document_with_feature_conditions_names_them() {
        let found = refused(
            &fixture_text(
                "formal_properties",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="closed">
                    <sce:import kind="feature-model" src="door_features.scxml" as="features"/>
                    <datamodel><data id="alarms" sce:type="uint64" expr="0"/></datamodel>
                    <state id="closed">
                        <transition event="tamper" sce:requires="alarm" type="internal">
                            <assign location="alarms" expr="alarms + 1"/>
                        </transition>
                    </state>
                </scxml>"#,
            ),
            Options::default(),
        );
        assert!(
            found.iter().any(|refusal| refusal
                .starts_with("the document: feature conditions over the feature model")
                && refusal.contains("naming `alarm`")),
            "{found:#?}"
        );
    }

    /// Turns red if a case of tests/durations/css2_time.json is missing from
    /// the cases `docs/formal/DurationLaws.tla` judges `IsDuration` by, or
    /// is written there with other code points or another reading, or if the
    /// module holds a case the table does not: the laws of the formal reader
    /// of a delay are the table every lane's reader is held to.
    #[test]
    fn the_duration_laws_read_every_case_of_the_shared_table() {
        let root = format!("{}/..", crate::PACKAGE_DIR);
        let table: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(format!("{root}/tests/durations/css2_time.json"))
                .expect("the shared duration table"),
        )
        .expect("the table is JSON");
        let laws = std::fs::read_to_string(format!("{root}/docs/formal/DurationLaws.tla"))
            .expect("the duration laws");
        let cases = table["cases"].as_array().expect("the table has cases");
        for case in cases {
            let name = case["name"].as_str().expect("a case's name is a string");
            let text = case["text"].as_str().expect("a case's text is a string");
            let points = text
                .chars()
                .map(|c| u32::from(c).to_string())
                .collect::<Vec<_>>()
                .join(", ");
            let time = if case["us"].as_i64().is_some() {
                "TRUE"
            } else {
                "FALSE"
            };
            let line = format!("[name |-> \"{name}\", text |-> <<{points}>>, time |-> {time}]");
            assert!(laws.contains(&line), "{name}: {line}");
        }
        assert_eq!(
            laws.matches("[name |-> ").count(),
            cases.len(),
            "the laws hold a case the table does not"
        );
    }

    /// docs/adr/0163, "Amendment (2026-12-27)", V5: the cases
    /// `docs/formal/JsonObjectLaws.tla` judges `JsonMember` and
    /// `JsonContains` by are those of the table the runtime of a lane answers,
    /// each value written as a model writes one. Turns red if a case is missing
    /// there, is written with other members or another answer, or is not the
    /// table's.
    #[test]
    fn the_json_object_laws_read_every_case_of_the_shared_table() {
        let root = format!("{}/..", crate::PACKAGE_DIR);
        let table =
            std::fs::read_to_string(format!("{root}/tests/json_text/json_object_members.json"))
                .expect("the shared table of members");
        let rows = super::super::json_object::law_rows(&table).expect("the rows of the table");
        let laws = std::fs::read_to_string(format!("{root}/docs/formal/JsonObjectLaws.tla"))
            .expect("the laws of a JSON object");
        let (_, rest) = laws.split_once("\nCases == <<\n").expect("the cases");
        let (held, _) = rest.split_once("\n>>\n").expect("the end of the cases");
        assert_eq!(held, rows, "docs/formal/JsonObjectLaws.tla: `Cases`");
    }

    /// No module a document's model writes (its module, its flat module, its
    /// timed module and the module of its assumptions) holds the name of a
    /// constant in braces: the placeholder of a format string that a part
    /// pushed as a plain string left as it is, which TLC reads as a set and
    /// SANY refuses where the name is defined nowhere. Turns red if a part of
    /// any of them is written so, as a properties module's `Taking` once was
    /// (`{DOCUMENT_PREFIX}NoEvent`), of every document of
    /// [`models_written_here`].
    #[test]
    fn no_module_of_a_document_holds_a_name_left_in_braces() {
        for (document, model) in &models_written_here() {
            for (what, text) in modules_of(model) {
                let left = crate::formal::unsubstituted_placeholders(text);
                assert!(
                    left.is_empty(),
                    "{document}: its {what} holds {left:?}:\n{text}"
                );
            }
        }
    }

    /// docs/adr/0115, D15 ("Labelled by the alias"): an operator a module of a
    /// document gives another is a definition of a name of its own and with
    /// its type, a step inside another step and the predicate of what a
    /// collection inside another holds among them. Turns red if one is written
    /// a `LAMBDA`, which Apalache's reader names `LAMBDA` and reads as
    /// recursive where one stands inside another, or two are defined by one
    /// name; and if the documents stop holding a step inside a step or a
    /// predicate inside a predicate, so that nothing is asked.
    #[test]
    fn no_module_of_a_document_gives_an_operator_without_a_name() {
        let operator =
            regex::Regex::new(r"\(\* @type: [^;]*; \*\) (\w+)\([^()]*\) == ").expect("a pattern");
        let (mut steps_within, mut predicates_within) = (false, false);
        for (document, model) in &models_written_here() {
            let mut defined = BTreeSet::new();
            for (what, text) in modules_of(model) {
                assert!(
                    !text.contains("LAMBDA"),
                    "{document}: its {what} gives an operator with no name:\n{text}"
                );
                for found in operator.captures_iter(text) {
                    assert!(
                        defined.insert(found[1].to_string()),
                        "{document}: its {what} defines {} a second time:\n{text}",
                        &found[1]
                    );
                    // The body begins with another definition's `LET`.
                    let body = &text[found.get(0).expect("a match").end()..];
                    if body.starts_with("(LET (* @type: ") {
                        steps_within |= found[1].ends_with("Step");
                        predicates_within |= found[1].starts_with("DocHeld");
                    }
                }
            }
        }
        assert!(steps_within, "no document holds a step inside a step");
        assert!(
            predicates_within,
            "no document holds a predicate inside a predicate"
        );
    }

    /// The modules of `model`, each with what it is.
    fn modules_of(model: &DocumentModel) -> [(&'static str, &String); 4] {
        [
            ("module", &model.text),
            ("flat module", &model.flat),
            ("timed module", &model.timed),
            ("assumptions", &model.assumptions),
        ]
    }

    /// The model of every document the tests here write whole, of the corpus's
    /// verdict and a module given its name, of the fixtures that hold a list, a
    /// map and a set and walk them, of one whose entry is steps inside steps
    /// and of one that holds a collection inside another.
    fn models_written_here() -> Vec<(&'static str, DocumentModel)> {
        let static_model = |text: &str| {
            write(&static_fixture(text), "doc.scxml", Options::default()).expect("a model")
        };
        let static_document = |name: &str| {
            write(&static_file(name), "doc.scxml", Options::default()).expect("a model")
        };
        vec![
            ("BARE", modelled(BARE)),
            (
                "BARE, with the verdict and a name",
                write(
                    &model_of(BARE),
                    "doc.scxml",
                    Options {
                        module: Some("W3CTestBare"),
                        w3c_verdict: true,
                        ..Options::default()
                    },
                )
                .expect("a model"),
            ),
            ("HISTORY", modelled(HISTORY)),
            ("PARALLEL", modelled(PARALLEL)),
            ("NESTED_DATA", modelled(NESTED_DATA)),
            ("PREFIXED", modelled(PREFIXED)),
            ("HOST_CALLS", modelled(HOST_CALLS)),
            ("STATIC_LEVEL", modelled(STATIC_LEVEL)),
            ("MEMBER", static_model(MEMBER)),
            ("COMPOSITE", static_model(COMPOSITE)),
            ("TIMED", modelled(TIMED)),
            ("FAILING", modelled(FAILING)),
            ("LEASE", modelled(LEASE)),
            ("static_list", static_document("static_list.scxml")),
            ("static_map", static_document("static_map.scxml")),
            ("static_set", static_document("static_set.scxml")),
            ("static_foreach", static_document("static_foreach.scxml")),
            (
                "steps_within_steps",
                static_document("../../../../docs/formal/documents/steps_within_steps.scxml"),
            ),
            ("COLLECTIONS_WITHIN", modelled(COLLECTIONS_WITHIN)),
        ]
    }

    /// A document of a map that holds a list in each entry, and of a list of
    /// texts beside a send that takes an id the machine generates, which is to
    /// differ from every text of the datamodel.
    const COLLECTIONS_WITHIN: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="a">
        <datamodel>
            <data id="groups" sce:type="map&lt;uint32, list&lt;uint8&gt;[2]&gt;[2]"/>
            <data id="names" sce:type="list&lt;string[4]&gt;[2]"/>
            <data id="sent" sce:type="string[32]" expr="''"/>
        </datamodel>
        <state id="a">
            <transition event="go" type="internal">
                <send event="tick" delay="1s" idlocation="sent"/>
            </transition>
            <transition event="tick" type="internal"/>
        </state>
    </scxml>"#;

    /// docs/adr/0156, D17: a document's module says whether every lane writes
    /// its variables in the saved form, a `sce-static` document's alone, and
    /// the judge of a run reads it back. Turns red if the definition is not
    /// typed, says the other, or is not read back, or a module that says
    /// nothing is read as saying either.
    #[test]
    fn a_module_says_whether_its_lanes_write_the_variables() {
        for saved in [true, false] {
            let text = data_saved_text(saved);
            assert!(text.contains("\\* @type: Bool;\n"), "{text}");
            assert_eq!(written_data_saved(&text), Some(saved), "{text}");
        }
        assert_eq!(written_data_saved("DocTypes == TRUE\n"), None);
    }

    /// docs/adr/0156, D17: the events whose data a lane's run trace says are
    /// the events whose data the model gives a type: an event of a
    /// `sce-static` document whose schema declares fields, and no event of a
    /// document that imports no schema. The typed document is read as a file
    /// is, so its import is resolved: text with no place on disk resolves none
    /// (`SCXMLParser::parse_string`), and has no schema to give data. Turns
    /// red if an event the model gives data is left out, one it gives none is
    /// named, or the two disagree.
    #[test]
    fn a_lane_says_the_data_of_the_events_the_model_gives_data() {
        let typed = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema"
                    src="sce:std/host/notify_permission_result.scxml" as="Permission"/>
                <state id="a">
                    <transition event="host.notify.permission.result" target="b"/>
                    <transition event="plain" target="b"/>
                </state>
                <final id="b"/>
            </scxml>"#,
        );
        assert_eq!(
            events_with_data(&typed),
            vec!["host.notify.permission.result".to_string()]
        );
        let tables = write(&typed, "doc.scxml", Options::default())
            .expect("a model")
            .tables;
        assert_eq!(
            events_with_data(&typed),
            tables.payloads.keys().cloned().collect::<Vec<_>>(),
            "the lanes and the model name the same events"
        );
        let untyped = model_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                    datamodel="ecmascript" initial="a">
                <state id="a"><transition event="plain" target="b"/></state>
                <final id="b"/>
            </scxml>"#,
        );
        assert!(events_with_data(&untyped).is_empty());
    }

    /// docs/adr/0156, D17 and docs/adr/0054: a field of an event's data that
    /// holds an enum is held as that enum whatever the document itself names
    /// the enum's document, since the field's type is read as the schema
    /// writes it, in the scope of the schema's own imports. Turns red if a
    /// document that does not import the enum, or imports it under a name of
    /// its own, is given no data of the event, or the field is held as
    /// anything but the enum's variants under the schema's alias.
    #[test]
    fn an_event_s_enum_field_is_held_as_its_schema_names_the_enum() {
        let imports = [
            "",
            r#"<sce:import kind="enum" src="enum_signal_level.scxml" as="Level"/>"#,
            r#"<sce:import kind="enum" src="enum_signal_level.scxml" as="SignalLevel"/>"#,
        ];
        for import in imports {
            let document = static_fixture(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                        version="1.0" datamodel="sce-static" initial="a">
                    {import}
                    <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
                    <state id="a">
                        <transition event="batch.item" target="b"/>
                    </state>
                    <final id="b"/>
                </scxml>"#
            ));
            assert_eq!(
                events_with_data(&document),
                vec!["batch.item".to_string()],
                "the document imports {import:?}"
            );
            let statics = StaticData::of(&document).expect("a document of the static data model");
            let level = statics
                .payloads
                .get("batch.item")
                .and_then(|fields| fields.as_ref().ok())
                .and_then(|fields| fields.iter().find(|(id, _)| id == "level"))
                .map(|(_, held)| held.clone());
            assert_eq!(
                level,
                Some(Held::Enum {
                    alias: "SignalLevel".to_string(),
                    identity: crate::forge::stdlib::identity(
                        &std::path::Path::new(&fixture_path("static_datamodel"))
                            .with_file_name("enum_signal_level.scxml"),
                    ),
                    variants: vec![
                        ("low".to_string(), 0),
                        ("high".to_string(), 1),
                        ("critical".to_string(), 2),
                    ],
                }),
                "the document imports {import:?}"
            );
        }
    }

    /// docs/adr/0214, D6, and docs/adr/0156, D17: an event a peer sends, here
    /// as a member of a product, carries the data the receiver reads by its
    /// own import of the event's schema, at every depth the schema holds: a
    /// list of records of a schema the receiver does not import, each with a
    /// field of an enum the receiver does not import either, is held as the
    /// schemas write them, and each field the receiver reads is read from the
    /// event's record. Turns red if the fields of a schema are read in the
    /// schema's own scope under the names the receiver gives its enums and
    /// records, which leaves the event's data unheld and refuses every read
    /// of it.
    #[test]
    fn a_peer_s_event_is_read_by_the_schema_the_receiver_imports() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="event_batch.scxml" as="Batch"/>
                <datamodel>
                    <data id="note" sce:type="string[4]" expr="''"/>
                    <data id="count" sce:type="uint32" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="batch.sent" cond="len(_event.data.items) &gt; 0"
                                type="internal">
                        <assign location="note" expr="_event.data.note"/>
                        <assign location="count" expr="len(_event.data.levels)"/>
                    </transition>
                </state>
            </scxml>"#,
        );
        assert_eq!(events_with_data(&document), vec!["batch.sent".to_string()]);
        let level = Held::Enum {
            alias: "SignalLevel".to_string(),
            identity: crate::forge::stdlib::identity(
                &std::path::Path::new(&fixture_path("static_datamodel"))
                    .with_file_name("enum_signal_level.scxml"),
            ),
            variants: vec![
                ("low".to_string(), 0),
                ("high".to_string(), 1),
                ("critical".to_string(), 2),
            ],
        };
        let statics = StaticData::of(&document).expect("a document of the static data model");
        let fields = statics
            .payloads
            .get("batch.sent")
            .and_then(|fields| fields.as_ref().ok())
            .expect("the data of batch.sent is held");
        let field = |id: &str| {
            fields
                .iter()
                .find(|(name, _)| name == id)
                .map(|(_, held)| held.clone())
        };
        assert_eq!(
            field("levels"),
            Some(Held::List {
                elem: Box::new(level.clone()),
                bound: 2,
            })
        );
        let item_level = match field("items") {
            Some(Held::List { elem, bound: 3 }) => match *elem {
                Held::Record { fields, .. } => fields
                    .into_iter()
                    .find(|(name, _)| name == "level")
                    .map(|(_, held)| held),
                other => panic!("an item is held as {other:?}"),
            },
            other => panic!("the items are held as {other:?}"),
        };
        assert_eq!(item_level, Some(level));
        let wired = ["batch.sent".to_string()];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                wired: &wired,
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        for expected in [
            "VariantGetOrElse(\"Ev_batch_2esent\", event, [",
            "]).note",
            "]).items",
            "]).levels",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0055, section 3, and docs/adr/0156, D17: a list of the event's
    /// data that may be absent is tested by whether it is present, and a loop
    /// over it and its length read the list it carries where that test holds,
    /// from the event's record. Turns red if a `<foreach>`
    /// over the present value is refused as no list the model holds, or folds
    /// over the optional value itself.
    #[test]
    fn a_foreach_folds_over_the_present_list_of_an_event() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="event_batch.scxml" as="Batch"/>
                <datamodel>
                    <data id="count" sce:type="uint32" expr="0"/>
                    <data id="sum" sce:type="uint32" expr="0"/>
                </datamodel>
                <state id="a">
                    <transition event="batch.sent" type="internal">
                        <if cond="_event.data.spare !== null">
                            <assign location="count" expr="len(_event.data.spare.value)"/>
                            <foreach array="_event.data.spare.value" item="v">
                                <assign location="sum" expr="sum + v"/>
                            </foreach>
                        </if>
                    </transition>
                </state>
            </scxml>"#,
        );
        let wired = ["batch.sent".to_string()];
        let model = write(
            &document,
            "doc.scxml",
            Options {
                wired: &wired,
                ..Options::default()
            },
        )
        .expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        let held = "VariantGetOrElse(\"Ev_batch_2esent\", event, [";
        for expected in [
            format!("IsPresent({held}"),
            format!("Len(VariantGetUnsafe(\"Present\", {held}"),
            format!(", VariantGetUnsafe(\"Present\", {held}"),
            "]).spare), DocThen".to_string(),
        ] {
            assert!(text.contains(&expected), "missing {expected:?} in\n{text}");
        }
        assert!(!text.contains("]).spare, DocThen"), "{text}");
    }

    /// docs/adr/0156, the amendment of 2026-12-09: an optional record whose
    /// schema holds a list is tested against `null` by whether it is
    /// present, the test every lane's judge admits of it, and nothing of the
    /// list is read. Each test is the first statement of its transition, so
    /// each reads the data the transition starts from. Turns red if a
    /// comparison with such a value on a side is refused whatever the other
    /// side is.
    #[test]
    fn an_optional_record_that_holds_a_list_is_tested_against_null() {
        let document = static_fixture(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="a">
                <sce:import kind="event-schema" src="event_batch_item.scxml" as="Item"/>
                <datamodel>
                    <data id="kept" sce:type="optional&lt;record:Item&gt;" expr="null"/>
                    <data id="cleared" sce:type="bool" expr="false"/>
                </datamodel>
                <state id="a">
                    <transition event="check" type="internal">
                        <if cond="kept === null">
                            <assign location="cleared" expr="true"/>
                        </if>
                    </transition>
                    <transition event="recheck" type="internal">
                        <if cond="kept !== null">
                            <assign location="cleared" expr="false"/>
                        </if>
                    </transition>
                </state>
            </scxml>"#,
        );
        let model = write(&document, "doc.scxml", Options::default()).expect("a model");
        let text = format!("{}{}", model.text, model.flat);
        for expected in ["(~IsPresent(data.kept))", "Ok(IsPresent(data.kept))"] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0156, D17: an argument of a host call that is a literal or the
    /// value of an operation is held at the parameter its host declares for
    /// it, the type every lane's judge infers it at, so the converse says a
    /// run with such a call in the saved form; the value of a place keeps the
    /// place's kind. Turns red if such an argument is left with no kind, so
    /// the converse refuses the run, or is held at another width than the
    /// host's.
    #[test]
    fn a_literal_or_an_operation_argument_is_held_at_its_hosts_parameter() {
        let m = model_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                    version="1.0" datamodel="sce-static" initial="idle">
                <datamodel>
                    <data id="level" sce:type="uint8" expr="250"/>
                </datamodel>
                <state id="idle">
                    <transition event="fine" type="internal">
                        <sce:action name="report" effect="notice">
                            <sce:arg name="next" expr="level + 1"/>
                            <sce:arg name="kept" expr="level"/>
                            <sce:arg name="count" expr="7"/>
                            <sce:arg name="on" expr="true"/>
                            <sce:arg name="line" expr="'hi'"/>
                        </sce:action>
                    </transition>
                </state>
            </scxml>"#,
        );
        let tables = write(&m, "doc.scxml", Options::default())
            .expect("a model")
            .tables;
        let width = |signed: bool, bits: u8| Held::Integer(Width { signed, bits });
        assert_eq!(
            tables.call_arguments.get("report"),
            Some(&Some(vec![
                ("next".to_string(), width(false, 8)),
                ("kept".to_string(), width(false, 8)),
                ("count".to_string(), width(true, 64)),
                ("on".to_string(), Held::Boolean),
                ("line".to_string(), Held::Text { bound: u32::MAX }),
            ]))
        );
    }

    /// A `sce-static` document whose state `busy` starts the child `kid`,
    /// sends it `pong` as it takes `ping`, and leaves on the child's end
    /// (docs/adr/0214, the amendment of 2026-12-09, S20 to S24).
    const INVOKER: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
            version="1.0" datamodel="sce-static" initial="idle">
        <state id="idle">
            <transition event="go" target="busy"/>
        </state>
        <state id="busy">
            <invoke id="kid" type="scxml" src="child.scxml"/>
            <transition event="ping">
                <send target="#_kid" event="pong"/>
            </transition>
            <transition event="done.invoke.kid" target="idle"/>
        </state>
    </scxml>"##;

    /// The options of a model that composes the children its document
    /// invokes.
    fn composing() -> Options<'static> {
        Options {
            children: true,
            ..Options::default()
        }
    }

    /// [`INVOKER`] with `from` written as `to`, the refusals of its model
    /// that composes its children.
    fn invoker_refusals(from: &str, to: &str) -> Vec<String> {
        assert!(INVOKER.contains(from), "{from}");
        refused(&static_fixture(&INVOKER.replacen(from, to, 1)), composing())
    }

    /// Whether `found` holds a refusal of `construct`, at whatever place.
    fn refuses(found: &[String], construct: Construct) -> bool {
        let named = construct.to_string();
        found.iter().any(|refusal| refusal.ends_with(&named))
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S20 to S22: where the model
    /// composes its children, an `<invoke>` of a document beside it is a child
    /// of its id, held whether it runs under a field of the model's own, which
    /// the exit of its state clears; the state is among `Invokers`, whose
    /// calls answer nothing of their own; a send to the child is the output
    /// where it runs and fails where it does not; and the child's end is an
    /// event the document takes. Turns red if the child is not held, its field
    /// is not declared or not cleared as `busy` exits, `busy` is not among
    /// the invokers or its call answers something, the send is written
    /// without its test of the field, or `done.invoke.kid` is not the
    /// child's end.
    #[test]
    fn a_child_is_a_field_of_the_models_own_set_as_it_starts_and_cleared_as_its_state_exits() {
        let written = write(&static_fixture(INVOKER), "doc.scxml", composing()).expect("a model");
        let children = &written.tables.children;
        assert_eq!(children.len(), 1, "{children:?}");
        let child = &children[0];
        assert_eq!(
            (
                child.id.as_str(),
                child.state.as_str(),
                child.src.as_str(),
                child.field.as_str()
            ),
            ("kid", "busy", "child.scxml", "_x_invoked_1")
        );
        assert!(
            child.done.contains("Ev_done_2einvoke_2ekid"),
            "{}",
            child.done
        );
        assert!(
            written
                .tables
                .sends
                .iter()
                .any(|sent| sent.to == "#_kid" && sent.via.is_empty() && sent.event == "pong"),
            "{:?}",
            written.tables.sends
        );
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "DocInvokers == {\"busy\"}",
            "DocInvoke(state, data, event, conf, sv) == {NoAnswer(sv)}",
            "[Unchanged(data) EXCEPT !.data = [@ EXCEPT !._x_invoked_1 = FALSE]]",
            "._x_invoked_1 THEN ",
            " ELSE Failed(",
            "[to |-> \"#_kid\"",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S21: each part of an
    /// `<invoke>` the composition does not hold is refused by name: a
    /// document named by no file beside the invoking one, an id not written,
    /// values handed, events forwarded, a `<finalize>`, and an id two
    /// `<invoke>`s write. The parser refuses first a value handed to a child
    /// it did not read as a document of this data model, an id two
    /// `<invoke>`s write, and any `<finalize>` of this data model, so those
    /// three are made here on a parsed document. Turns red if any of them is
    /// held as a child, or a `<finalize>` is read by its script text alone.
    #[test]
    fn each_part_of_an_invoke_the_composition_does_not_hold_is_refused_by_name() {
        let invoke = r#"<invoke id="kid" type="scxml" src="child.scxml"/>"#;
        for (written, why) in [
            (
                r#"<invoke id="kid" type="scxml" src="http://host/child.scxml"/>"#.to_string(),
                CHILD_NOT_BESIDE,
            ),
            (
                r#"<invoke type="scxml" src="child.scxml"/>"#.to_string(),
                CHILD_UNNAMED,
            ),
            (
                r#"<invoke id="kid" type="scxml" src="child.scxml" autoforward="true"/>"#
                    .to_string(),
                CHILD_FORWARDED,
            ),
        ] {
            let found = invoker_refusals(invoke, &written);
            assert!(
                refuses(&found, Construct::ChildInvoke(why)),
                "{why}: {found:#?}"
            );
        }
        let mut handed = static_fixture(INVOKER);
        handed
            .states
            .get_mut("busy")
            .expect("the state busy")
            .invokes[0]
            .base_mut()
            .params
            .push(crate::model::Param {
                name: "p".to_string(),
                expr: "1".to_string(),
                ..crate::model::Param::default()
            });
        let found = refused(&handed, composing());
        assert!(
            refuses(&found, Construct::ChildInvoke(CHILD_HANDED)),
            "{CHILD_HANDED}: {found:#?}"
        );
        let mut twice = static_fixture(INVOKER);
        let busy = twice.states.get_mut("busy").expect("the state busy");
        let mut other = busy.invokes[0].clone();
        if let Invoke::Scxml(info) = &mut other {
            info.src = "other.scxml".to_string();
        }
        busy.invokes.push(other);
        let found = refused(&twice, composing());
        assert!(
            refuses(&found, Construct::ChildInvoke(CHILD_TWICE)),
            "{CHILD_TWICE}: {found:#?}"
        );
        let mut finalized = static_fixture(INVOKER);
        if let Invoke::Scxml(info) = &mut finalized
            .states
            .get_mut("busy")
            .expect("the state busy")
            .invokes[0]
        {
            info.finalize_content = "console.log('done');".to_string();
        }
        let found = refused(&finalized, composing());
        assert!(
            refuses(&found, Construct::ChildInvoke(CHILD_FINALIZED)),
            "{CHILD_FINALIZED}: {found:#?}"
        );
        // A body that holds an element its script has no statement for has an
        // empty script, and is a `<finalize>` all the same.
        let mut raising = static_fixture(INVOKER);
        if let Invoke::Scxml(info) = &mut raising
            .states
            .get_mut("busy")
            .expect("the state busy")
            .invokes[0]
        {
            info.finalize_actions.push(crate::model::Action {
                action_type: "raise".to_string(),
                event: "back".to_string(),
                ..crate::model::Action::default()
            });
        }
        let found = refused(&raising, composing());
        assert!(
            refuses(&found, Construct::ChildInvoke(CHILD_FINALIZED)),
            "{CHILD_FINALIZED}, a body with no script: {found:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S24: a send to a child
    /// with no delay from an `<onexit>` is refused by name, and a delayed
    /// one is the output as it comes due, the state's exit clearing the
    /// child's field after the `<onexit>` unless it was cut. Turns red if
    /// the immediate send is written, the delayed one refused, or the field
    /// is cleared otherwise than after the block.
    #[test]
    fn a_send_to_a_child_from_an_onexit_is_refused_unless_it_waits() {
        let found = invoker_refusals(
            r#"<transition event="ping">"#,
            r##"<onexit><send target="#_kid" event="pong"/></onexit>
            <transition event="ping">"##,
        );
        assert!(
            refuses(&found, Construct::Send(CHILD_SEND_EXIT)),
            "{found:#?}"
        );
        let delayed = INVOKER.replacen(
            r#"<transition event="ping">"#,
            r##"<onexit><send target="#_kid" event="pong" delay="1s"/></onexit>
            <transition event="ping">"##,
            1,
        );
        let written = write(&static_fixture(&delayed), "doc.scxml", composing()).expect("a model");
        let text = format!("{}{}", written.text, written.flat);
        for expected in [
            "Uninvoked",
            ".cut THEN ",
            "EXCEPT !.data = [@ EXCEPT !._x_invoked_1 = FALSE]])",
        ] {
            assert!(text.contains(expected), "missing {expected:?} in\n{text}");
        }
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S24: a document that sends
    /// a child and, with no delay, its own external queue is refused, since
    /// the order of its own event and the child's answers is the runtime's;
    /// a delayed send to itself is not. Turns red if the document is written
    /// whole, or refused for its delayed send.
    #[test]
    fn a_send_to_a_child_beside_one_to_the_own_queue_now_is_refused() {
        let found = invoker_refusals(
            r##"<send target="#_kid" event="pong"/>"##,
            r##"<send target="#_kid" event="pong"/><send event="go"/>"##,
        );
        assert!(
            refuses(&found, Construct::Send(CHILD_SEND_ORDER)),
            "{found:#?}"
        );
        let delayed = INVOKER.replacen(
            r##"<send target="#_kid" event="pong"/>"##,
            r##"<send target="#_kid" event="pong"/><send event="go" delay="1s"/>"##,
            1,
        );
        write(&static_fixture(&delayed), "doc.scxml", composing())
            .expect("a delayed send to itself beside a send to a child");
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S21: a send to a child
    /// whose event `eventexpr` computes is refused by name, since the
    /// child's table of names holds the events sent it by name. Turns red if
    /// the send is written.
    #[test]
    fn a_send_to_a_child_of_a_computed_event_is_refused_by_name() {
        let mut model = static_fixture(INVOKER);
        let send = &mut model
            .states
            .get_mut("busy")
            .expect("the state busy")
            .transitions[0]
            .actions[0];
        send.event.clear();
        send.eventexpr = "'pong'".to_string();
        let found = refused(&model, composing());
        assert!(
            refuses(&found, Construct::Send(CHILD_SEND_COMPUTED)),
            "{found:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S21: a document that reads
    /// an event's origin is refused where it starts a child, whose events
    /// carry none. Turns red if it is written whole.
    #[test]
    fn a_document_that_reads_an_origin_is_refused_where_it_starts_a_child() {
        let text = KNOCK.replacen(
            r#"<state id="heard">"#,
            r#"<state id="heard"><invoke id="kid" type="scxml" src="child.scxml"/>"#,
            1,
        );
        let found = refused(&static_fixture(&text), composing());
        assert!(
            refuses(&found, Construct::ChildInvoke(CHILD_ORIGIN)),
            "{found:#?}"
        );
    }

    /// docs/adr/0214, the amendment of 2026-12-09, S22: no `<data>` takes an
    /// id of the fields the model holds whether a child runs under, a
    /// document that declares one being refused where it is read
    /// (docs/adr/0213). Turns red if it is held beside the model's own field,
    /// or the field is named as a variable may be.
    #[test]
    fn a_data_under_the_fields_a_child_runs_under_is_refused() {
        let invoked = format!("{INVOKED_DATA_PREFIX}1");
        assert!(INVOKER.contains(r#"<state id="idle">"#));
        let taken = INVOKER.replacen(
            r#"<state id="idle">"#,
            &format!(
                r#"<datamodel><data id="{invoked}" sce:type="uint8" expr="0"/></datamodel>
        <state id="idle">"#
            ),
            1,
        );
        assert_refused_as_no_variable(&taken, &invoked);
    }

    /// A record is one kind by the document of its schema, never by the alias
    /// a document imports it under: a list of records of one document fits a
    /// place another document's alias of it types, as every lane's judge holds
    /// it (`crate::forge::types::RecordId`), and records of two documents
    /// stay two kinds whatever their aliases. Turns red if `Held`'s equality
    /// reads a record's alias again, or stops reading its document.
    #[test]
    fn a_record_is_one_kind_by_its_document_whatever_alias_names_it() {
        let tag = |alias: &str, identity: &str| Held::Record {
            alias: alias.to_string(),
            identity: identity.to_string(),
            fields: vec![(
                "rank".to_string(),
                Held::Integer(Width {
                    signed: false,
                    bits: 8,
                }),
            )],
        };
        let list = |record: Held| Held::List {
            elem: Box::new(record),
            bound: 4,
        };
        let here = list(tag("Tag", "/here/tag.scxml"));
        let granted = list(tag("Grant", "/here/tag.scxml"));
        let elsewhere = list(tag("Tag", "/there/tag.scxml"));
        assert_eq!(here, granted);
        assert_ne!(here, elsewhere);
        assert_ne!(tag("Tag", "/here/tag.scxml"), Held::Boolean);
        let sent = Computation::Data("tags".to_string());
        assert_eq!(
            fitted_value(&granted, &sent, Some(&here), &here.snowcat()),
            Some(sent.clone())
        );
        assert_eq!(
            fitted_value(&elsewhere, &sent, Some(&here), &here.snowcat()),
            None
        );
    }

    /// An enum and a union are one kind by the document that declares each,
    /// as a record is, never by the alias a document imports it under: a
    /// list of values of one union document fits a place another alias of it
    /// types, an enum value is one value of an event whatever alias names
    /// its enum, a union's tag is a value of the enum the union's document
    /// names, and an enum or a union of the same values declared by another
    /// document is another kind. Turns red if `Held`'s equality or
    /// `same_one_value` reads an enum's or a union's alias again, or stops
    /// reading its document, or `Held::tag` drops the tag enum's document.
    #[test]
    fn an_enum_and_a_union_are_one_kind_by_their_document_whatever_alias_names_them() {
        let kind = |alias: &str, identity: &str| Held::Enum {
            alias: alias.to_string(),
            identity: identity.to_string(),
            variants: vec![("taken".to_string(), 0), ("late".to_string(), 1)],
        };
        let result = |alias: &str, identity: &str| Held::Union {
            alias: alias.to_string(),
            identity: identity.to_string(),
            tag: "kind".to_string(),
            tag_enum: "Kind".to_string(),
            tag_identity: "/here/kind.scxml".to_string(),
            cases: vec![
                HeldCase {
                    variant: "taken".to_string(),
                    value: 0,
                    fields: None,
                },
                HeldCase {
                    variant: "late".to_string(),
                    value: 1,
                    fields: None,
                },
            ],
        };
        assert_eq!(
            kind("Kind", "/here/kind.scxml"),
            kind("Mark", "/here/kind.scxml")
        );
        assert_ne!(
            kind("Kind", "/here/kind.scxml"),
            kind("Kind", "/there/kind.scxml")
        );
        assert!(same_one_value(
            &kind("Kind", "/here/kind.scxml"),
            &kind("Mark", "/here/kind.scxml")
        ));
        assert!(!same_one_value(
            &kind("Kind", "/here/kind.scxml"),
            &kind("Kind", "/there/kind.scxml")
        ));
        assert_eq!(
            result("Outcome", "/here/result.scxml"),
            result("Result", "/here/result.scxml")
        );
        assert_ne!(
            result("Outcome", "/here/result.scxml"),
            result("Outcome", "/there/result.scxml")
        );
        assert!(!same_one_value(
            &result("Outcome", "/here/result.scxml"),
            &result("Outcome", "/there/result.scxml")
        ));
        assert_eq!(
            result("Outcome", "/here/result.scxml").tag(),
            Some(kind("Kind", "/here/kind.scxml"))
        );
        assert_ne!(
            result("Outcome", "/here/result.scxml").tag(),
            Some(kind("Kind", "/there/kind.scxml"))
        );
        let list = |union: Held| Held::List {
            elem: Box::new(union),
            bound: 2,
        };
        let mark = Computation::Data("mark".to_string());
        let marked = kind("Kind", "/here/kind.scxml");
        assert_eq!(
            fitted_value(
                &kind("Mark", "/here/kind.scxml"),
                &mark,
                Some(&marked),
                &marked.snowcat()
            ),
            Some(mark.clone())
        );
        assert_eq!(
            fitted_value(
                &kind("Mark", "/there/kind.scxml"),
                &mark,
                Some(&marked),
                &marked.snowcat()
            ),
            None
        );
        let here = list(result("Outcome", "/here/result.scxml"));
        let sent = Computation::Data("outcomes".to_string());
        assert_eq!(
            fitted_value(
                &list(result("Result", "/here/result.scxml")),
                &sent,
                Some(&here),
                &here.snowcat()
            ),
            Some(sent.clone())
        );
        assert_eq!(
            fitted_value(
                &list(result("Outcome", "/there/result.scxml")),
                &sent,
                Some(&here),
                &here.snowcat()
            ),
            None
        );
    }
}
