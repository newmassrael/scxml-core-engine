// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The obligation manifest of docs/adr/0169, D5: what a set of documents must
//! be shown to hold at a build's limits, one record per obligation, derived by
//! the generator with no input from the author, which `sce-codegen formal
//! obligations` writes.
//!
//! An obligation is listed as a prover lists its goals (TLAPS's obligations,
//! Why3's goals): by a **name** a person and a cross-reference use, stable while
//! the document keeps the node it is of; by a **statement** in one canonical
//! form; by the **dischargers** that may take it, in the order they are tried;
//! by the **inputs** it reads, each by its digest; and by a **key**, the digest
//! of every input its discharge is a function of, by which the discharge cache
//! (docs/adr/0169, D6; [`super::discharge`]) would find its record. The name is
//! for people, the key for the cache, as a build system has a target's label
//! and an action's digest.
//!
//! The kind derived is a statechart's inductive obligations (docs/adr/0169, D2,
//! "the generic obligations are inductive"; docs/adr/0156, D4 and D9): for each
//! candidate invariant of the document's flat module, that every initial state
//! satisfies it (`Init => C`), and that one step of each action of `Next`
//! from a state that satisfies every candidate ends in one that satisfies it
//! (`Inv /\ A => C'`, the candidates typing every variable). Apalache checks
//! each in one step from any state within the entry's bound, and
//! TLC's exploration within the bounds takes one the one-step check refutes
//! on an unreachable state. The kinds of D2, D3 and D10 the generator does not
//! derive yet are listed apart, each with the step of docs/adr/0169's order of
//! work that derives it, so a manifest never reads as complete when it is not.
//!
//! The second kind is a composition's (docs/adr/0214, D15): where the set
//! holds the properties of a deployment and an exploration of the same
//! deployment that writes `<sce:composed/>`, each statement the module of the
//! discharges holds is an obligation of the properties document. That is
//! each discharge, of an assumption a discharge names, by each machine that
//! sends its machine events, and each guarantee of several machines; a
//! discharge that can stand by nothing is listed with the statement `FALSE`
//! and why. TLC decides each, under the module's specification. Whether a
//! guarantee holds of its machine alone, and whether that machine's every
//! macrostep ends, are that machine's own judgement and no obligation of
//! this kind.
//!
//! The third kind is a property a construct requires (docs/adr/0169, D3;
//! [`super::requires`]): where the set holds a deployment (a `.yaml` file),
//! each binding of it that declares `delivery: causal`, `ordering: required`
//! or `receipt: durable` names a connector of the runtime, and the
//! connector's obligation is that the module of its mechanism refines its
//! promise module, one obligation per configuration TLC checks it at, each
//! of the binding's node; and each machine of it that keeps its sessions
//! under its key's lease (`sessions:`) names the connector that writes
//! them under the lease's fence, of the node of its `sessions:`. Two
//! bindings that name one connector have one key
//! and two names: the name says which construct relies on the promise, the
//! key what its discharge reads. Any other document of another kind than a
//! statechart or a deployment derives nothing yet, and is listed with its
//! source hash. A statechart of the set that holds a view whose rows have an
//! audience, a view with a viewer, is refused where no properties document of
//! it in the set declares `<sce:noninterference>` of that view, and one that
//! binds a filtered table where none declares `<sce:noninterference/>` of the
//! machine (`obligation/property-undeclared`): the construct is used without
//! the declaration of the property its row names. Where one does, each such
//! statement is an obligation of this kind of the machine, at the `<data>`
//! that holds the view or at the machine's root: that the machine's
//! self-composed model keeps the statement's invariant under its
//! specification, as TLC checks it (docs/adr/0151, D7 and D10, and steps 4
//! and 7 of its order).
//!
//! The exemption ledger (docs/adr/0169, D4) is a part of it: every
//! `<sce:exempt>` of the set, the obligation it waives, the element it stands
//! on, its reason and what answers it, so the count a judgment reports is read
//! from the documents and nowhere else. Whether an exemption waives an
//! obligation the document fails is the generator's judgment where it writes
//! the call or the machine ([`crate::forge::exemption`]); the ledger lists what
//! the documents write.
//!
//! A tensor graph (docs/adr/0177, D2 and order step 6) derives the
//! obligations of D2.1 and D2.2 of each of its operators: that no condition
//! that makes the graph invalid holds (`well-formed`), and that no `REQUIRE`
//! of its operation function fails on the graph's domain (`total`). Each is
//! discharged where the document is read, by the operator's check and by the
//! interval analysis, which refuse a graph one of them fails; the manifest
//! lists them so that a set's account is whole (docs/adr/0169, D5).
//!
//! The manifest is a build output, never committed (docs/adr/0097): the judge
//! and the editor compute it. Its wire form is
//! `schemas/sce-obligations.v1.schema.json`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::discharge::{sha256_hex, KeyInputs};
use super::document_flat::{capacity_constants, obligation_constants};
use super::document_model::{self, DocumentModel, Options, Slots, SEMANTICS_MODULES};
use super::properties::composition::{self, By, Kept, SPEC};
use super::properties::deployment::{self, Member};
use super::properties::{self, declared_noninterference, read_composition, same_file, Unread};
use super::requires::{self, Connector, Derived, Row};
use super::theorems::Action;
use super::toolchain;
use super::verdicts;
use super::FormalError;
use crate::forge::drift::{ClosureOptions, DriftHeader, InputClosure};
use crate::forge::error::{Located, ValidationError};
use crate::forge::model::{ForgeDocument, ForgeKind, PropertyNoninterference};
use crate::forge::tensor_graph;
use crate::forge::view::held::{BoundTable, Shown};
use crate::internal_queue_bound::{InternalQueueBound, Unproven};
use crate::manifest::DocumentKind;
use crate::mesh::deploy::{
    parse_deploy, BindingConfig, DeliveryMode, OrderingRequirement, ReceiptMode,
};
use crate::model::{HeldView, SCXMLModel};
use crate::DocumentLabel;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-obligations.v1.schema.json` repeats.
pub const OBLIGATIONS_SCHEMA_STATUS: &str = "pre-release";

/// What a manifest names itself.
pub const MANIFEST: &str = "sce-obligations";

/// The version of the manifest's format this generator writes.
pub const VERSION: u32 = 1;

/// The kind of a statechart's inductive obligations.
pub const INDUCTIVE: &str = "inductive";

/// The kind of a composition's obligations (docs/adr/0214, D15).
pub const COMPOSITION: &str = "composition";

/// The dischargers of an obligation of a composition: TLC, which runs the
/// module of the discharges with the statement as its invariant.
pub const COMPOSITION_DISCHARGERS: &[&str] = &["tlc"];

/// The kind of the obligations of a property a construct requires
/// (docs/adr/0169, D3).
pub const PROPERTY: &str = "property";

/// The dischargers of a property's obligation: TLC, which runs the
/// connector's module under the configuration the obligation is stated at.
pub const PROPERTY_DISCHARGERS: &[&str] = &["tlc"];

/// The pinned archives a property's discharge runs on, by their names.
const PROPERTY_TOOLS: [&str; 2] = ["tlc", "java"];

/// The pinned archive a property's discharge runs on too where a run reads a
/// standard module of Apalache's, which TLC is given from it
/// ([`requires::Connector::reads_apalache`]).
const PROPERTY_LIBRARY: &str = "apalache";

/// What a document of the set is listed as where it is a deployment, which
/// has no `sce:kind`.
pub const DEPLOYMENT: &str = "deployment";

/// The statement of a discharge that can stand by nothing: no discharger
/// shows it.
pub const UNSTATED: &str = "FALSE";

/// The kind of an obligation that an invariant of a machine's own state
/// holds (docs/adr/0115, D16).
pub const INVARIANT: &str = "invariant";

/// The discharger of an invariant's obligation: TLC, as the properties judge
/// judges every property of the machine (docs/adr/0115, D15 and D16).
pub const INVARIANT_DISCHARGERS: &[&str] = &["tlc"];

/// The node an obligation of the whole machine is of: the document's root.
pub const ROOT_NODE: &str = "/scxml";

/// The node an algorithm's exemption of an obligation of a call stands on.
pub const SIGNATURE_NODE: &str = "/scxml/sce:signature";

/// What an obligation that every initial state satisfies a candidate is
/// named by, in place of an action of `Next`, whose names are capitalised.
pub const INITIAL: &str = "initial";

/// The dischargers of an inductive obligation, in the order they are tried:
/// Apalache's one-step check, and TLC's exploration within the bounds where
/// that check refutes it on a state no run reaches (docs/adr/0169, D2).
pub const INDUCTIVE_DISCHARGERS: &[&str] = &["apalache", "tlc"];

/// The kinds of obligation docs/adr/0169 names that this generator does not
/// derive yet, each with the decision that names it and the step of its order
/// of work that derives it. A tensor graph's `well-formed` and `total`
/// obligations are derived (docs/adr/0177, order step 6); a statechart's are
/// not, and are listed here.
pub const UNDERIVED: [(&str, &str, &str); 7] = [
    (
        "well-formed",
        "ADR 0169 D2.1",
        "of a statechart: refused by the generator as it reads a document, not listed until order step 4 counts it",
    ),
    (
        "total",
        "ADR 0169 D2.2",
        "of a statechart: held by the interval analysis and by TLC on every state it explores, not listed until order step 4 counts it",
    ),
    (
        "ends",
        "ADR 0169 D2.3",
        "derived by order steps 1 and 14: a loop's bound and a macrostep's end",
    ),
    (
        "bounded",
        "ADR 0169 D2.4",
        "judged by the generator where it reads a parameter (order step 1) and where it writes a machine (order step 14, `obligation/state-unbounded`), a statechart's verdict in its `state_bound`, not a record here until order step 4 counts it",
    ),
    (
        "within-budget",
        "ADR 0169 D2.5",
        "judged by the generator where it writes a call or a machine (order steps 1 and 15) and listed by `formal costs`, not a record here until order step 4 counts it",
    ),
    (
        "property",
        "ADR 0169 D3",
        "derived in part by order step 9: of a deployment's bindings and keyed pools, the \
         promise of each connector a causal route, an order, a durable receipt or a lease \
         names; by docs/adr/0151's order step 4, of each view with a viewer a statechart \
         holds, each statement of it a properties document of the set makes; by its order \
         step 7, of each statechart that binds a filtered table, each statement of the \
         machine; every other row of the table waits for what its row names \
         (docs/SCE_ACCEPTED_SUBSET.md)",
    ),
    (
        "seam-contract",
        "ADR 0169 D10",
        "derived by order step 10: a seam's result a choice over its contract",
    ),
];

/// The limits a set of documents' obligations are derived at, as a build
/// gives them: the events the environment may give beside those a document
/// writes, the variant the features select, and the slots each queue is held
/// in (`sce-codegen model`'s options of the same names).
#[derive(Debug, Clone, Copy)]
pub struct Limits<'a> {
    pub outside: &'a [String],
    pub features: Option<&'a [String]>,
    pub slots: Slots,
}

/// The obligation manifest of a set of documents.
#[derive(Debug, Clone, Serialize)]
pub struct Manifest {
    pub manifest: &'static str,
    pub v: u32,
    /// The digest of the sources of the generator that derived it.
    pub generator: &'static str,
    pub limits: LimitsRecord,
    pub documents: Vec<Document>,
    pub obligations: Vec<Obligation>,
    pub underived: Vec<Underived>,
    /// The exemption ledger (docs/adr/0169, D4), in the order the documents
    /// are given and each document's exemptions in document order.
    pub exemptions: Vec<ExemptionRecord>,
}

/// One exemption a document of the set writes (docs/adr/0169, D4).
#[derive(Debug, Clone, Serialize)]
pub struct ExemptionRecord {
    pub document: String,
    /// The element it stands on: [`ROOT_NODE`] for a machine's,
    /// [`SIGNATURE_NODE`] for one of a call of an algorithm.
    pub node: &'static str,
    /// The kind of obligation it waives.
    pub obligation: String,
    pub reason: String,
    /// The record or the open debt that answers it, where it names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
}

impl ExemptionRecord {
    fn of(
        document: &str,
        node: &'static str,
        exemption: &crate::forge::exemption::Exemption,
    ) -> Self {
        Self {
            document: document.to_string(),
            node,
            obligation: exemption.obligation.clone(),
            reason: exemption.reason.clone(),
            answers: exemption.answers.clone(),
        }
    }
}

/// The limits as the manifest records them: a key moves with each.
#[derive(Debug, Clone, Serialize)]
pub struct LimitsRecord {
    pub outside: Vec<String>,
    /// `null` where no variant was selected.
    pub features: Option<Vec<String>>,
    /// `null` where the queue is held in as many slots as its capacity.
    pub queue_slots: Option<usize>,
    pub delayed_slots: Option<usize>,
}

/// One document of the set, by the path it was given as.
#[derive(Debug, Clone, Serialize)]
pub struct Document {
    pub document: String,
    /// The `sce:kind` it was read as, or [`DEPLOYMENT`].
    pub kind: &'static str,
    /// The digest of its input closure (docs/adr/0094).
    pub source_hash: String,
    /// The model its obligations are stated of, where it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelRecord>,
    /// Of the properties of a deployment, the composition its obligations
    /// are stated of, where the set holds an exploration that composes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composition: Option<CompositionRecord>,
    /// The bound of a statechart's state (docs/adr/0169, D2 item 4), as the
    /// generator judges it where it writes the machine.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_bound: Option<StateBound>,
}

/// What a state bound says of the machine's state: proven, a loop that grows
/// it (the generator refuses the machine, `obligation/state-unbounded`), or
/// not judged.
pub const PROVEN: &str = "proven";
/// See [`PROVEN`].
pub const UNBOUNDED: &str = "unbounded";
/// See [`PROVEN`].
pub const NOT_JUDGED: &str = "not-judged";

/// The cause of a state bound that is not judged because the static lowering
/// refuses the document, which the generator then refuses on its own.
pub const LOWERING_REFUSED: &str = "lowering-refused";

/// The cause of a state that a loop grows.
pub const LOOP: &str = "loop";

/// The bound of a statechart's state (docs/adr/0169, D2 item 4): the depth of
/// its internal queue, read from the model the static lowering leaves
/// ([`InternalQueueBound::of_document`]), the reading the generator refuses a
/// machine by. A construct the bound does not count leaves the state not
/// judged, named by its cause, so a manifest never reads it as bounded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StateBound {
    /// [`PROVEN`], [`UNBOUNDED`] or [`NOT_JUDGED`].
    pub verdict: &'static str,
    /// The most events the internal queue holds, where proven.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth: Option<usize>,
    /// [`LOOP`] where a loop grows the state; where it is not judged, the
    /// construct the bound does not count
    /// ([`crate::internal_queue_bound::Uncounted::name`]) or
    /// [`LOWERING_REFUSED`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<&'static str>,
    /// Why no depth is proven, in the bound's words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl StateBound {
    /// The bound of `model`'s state, `model` as the parser and the analyzer
    /// leave it.
    pub fn of(model: &SCXMLModel) -> Self {
        let unproven = |verdict, cause, reason| Self {
            verdict,
            depth: None,
            cause: Some(cause),
            reason: Some(reason),
        };
        match InternalQueueBound::of_document(model) {
            Ok(InternalQueueBound::Proven { bound, .. }) => Self {
                verdict: PROVEN,
                depth: Some(bound),
                cause: None,
                reason: None,
            },
            Ok(InternalQueueBound::NotProven {
                reason,
                kind: Unproven::Loop,
            }) => unproven(UNBOUNDED, LOOP, reason),
            Ok(InternalQueueBound::NotProven {
                reason,
                kind: Unproven::Uncounted(cause),
            }) => unproven(NOT_JUDGED, cause.name(), reason),
            Err(refused) => unproven(NOT_JUDGED, LOWERING_REFUSED, refused.to_string()),
        }
    }

    /// The line a person reads of the bound, below its document's.
    fn line(&self) -> String {
        let reason = self.reason.as_deref().unwrap_or_default();
        match (self.verdict, self.depth, self.cause) {
            (PROVEN, Some(depth), _) => format!(
                "  bounded (ADR 0169 D2.4): the internal queue holds at most {depth} event(s)"
            ),
            (UNBOUNDED, _, _) => format!(
                "  unbounded (ADR 0169 D2.4), refused by the generator as obligation/state-unbounded: {reason}"
            ),
            (_, _, cause) => format!(
                "  not judged: bounded (ADR 0169 D2.4), {}: {reason}",
                cause.unwrap_or_default()
            ),
        }
    }
}

/// The module of the discharges a composition's obligations are stated of
/// (docs/adr/0214, D9 and D15).
#[derive(Debug, Clone, Serialize)]
pub struct CompositionRecord {
    /// The exploration that composes the deployment, by the path it was
    /// given as.
    pub exploration: String,
    pub module: String,
    pub module_sha256: String,
    /// The digest of the semantics the module extends.
    pub semantics_sha256: String,
}

/// The flat module a statechart's inductive obligations are stated of.
#[derive(Debug, Clone, Serialize)]
pub struct ModelRecord {
    pub module: String,
    pub flat_module: String,
    pub flat_sha256: String,
    pub assumptions_sha256: String,
    /// The digest of the semantics the module extends, every module of
    /// [`SEMANTICS_MODULES`] by its name and its text.
    pub semantics_sha256: String,
    /// An operator of the flat module that types the variables, which a
    /// step's statement assumes beside `Inv`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub types: Option<String>,
    /// The longest a sequence or a set of a variable may be in the state a
    /// step's check starts from: Apalache gives every variable any value of
    /// its type within it, and the candidates that type the variables narrow
    /// it to the states the statement assumes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gen: Option<u64>,
    /// The conjuncts of `Inv`, which a step's statement assumes: every
    /// candidate invariant.
    pub invariant: Vec<String>,
    /// The actions of `Next`, with the sets their parameters range over.
    pub actions: Vec<Action>,
}

/// One obligation.
#[derive(Debug, Clone, Serialize)]
pub struct Obligation {
    /// `<kind>:<document>:<node>:<invariant>:<case>`, the case `initial` or
    /// an action of `Next` of a statechart's inductive obligation; a tensor
    /// graph's `<kind>:<document>:<node>`, the node its operator's `<sce:op>`.
    pub name: String,
    pub kind: &'static str,
    pub document: String,
    /// The path of the node it is of: [`ROOT_NODE`] for one of the whole
    /// machine, the `<data>` that holds a view, a binding of a deployment,
    /// or the `<sce:op>` of a tensor graph's operator.
    pub node: String,
    pub statement: String,
    pub dischargers: &'static [&'static str],
    pub inputs: ObligationInputs,
    /// The digest of everything its discharge is a function of.
    pub key: String,
    /// Where the statement is `FALSE`, a discharge that can stand by
    /// nothing: why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// What an obligation reads, by its kind.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum ObligationInputs {
    Inductive(Inputs),
    /// Of an invariant of a machine's own state (docs/adr/0115, D16): the
    /// properties document and the properties module it is stated of.
    Invariant(Inputs),
    Composition(CompositionInputs),
    Property(PropertyInputs),
    View(ViewInputs),
    /// Of a tensor graph's operator (docs/adr/0177, order step 6).
    Graph(GraphInputs),
}

/// What a tensor graph's obligation reads (docs/adr/0177, order step 6).
#[derive(Debug, Clone, Serialize)]
pub struct GraphInputs {
    /// The document's source hash, which holds the digest of each file a
    /// CONST reads.
    pub document: String,
    /// The digest of the generator's sources: the operators' checks and the
    /// interval analysis that discharge the obligation are its own code.
    pub generator: String,
}

/// What an obligation of a view's statement of two runs reads, each by its
/// digest (docs/adr/0151, D7): the machine that holds the view, the
/// properties document that states it, and what TLC runs.
#[derive(Debug, Clone, Serialize)]
pub struct ViewInputs {
    /// The source hash of the machine.
    pub document: String,
    /// The source hash of the properties document that states it.
    pub properties: String,
    /// The sha256 of the machine's self-composed model.
    pub model: String,
    /// The sha256 of the meaning of a view's plan (`docs/formal/View.tla`).
    pub view: String,
    /// The semantics the model extends.
    pub semantics: String,
}

/// What an obligation of a property reads, each by its digest: the
/// deployment whose binding names it, and what TLC runs.
#[derive(Debug, Clone, Serialize)]
pub struct PropertyInputs {
    /// The source hash of the deployment.
    pub document: String,
    /// The sha256 of the module of the connector's mechanism.
    pub module: String,
    /// The sha256 of the promise module it refines.
    pub promise: String,
    /// The sha256 of the configuration TLC runs it under.
    pub config: String,
    /// The sha256 of each other module a run reads, by its name; none for
    /// a connector that reads only its two own.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub reads: BTreeMap<&'static str, String>,
}

/// What an obligation of a composition reads, each by its digest: the two
/// documents of the deployment, the documents of the machines it is of, the
/// binding between them and the module of the discharges.
#[derive(Debug, Clone, Serialize)]
pub struct CompositionInputs {
    /// The source hash of the properties of the deployment.
    pub document: String,
    /// The source hash of the exploration that composes it.
    pub exploration: String,
    /// The source hash of the document each machine it is of is read by:
    /// a machine's contract, or its own document where what is read is the
    /// sends it makes, the receiver first.
    pub documents: Vec<String>,
    /// The sha256 of what carries the events between those machines.
    pub binding: String,
    /// The sha256 of the module of the discharges.
    pub model: String,
    /// The semantics the module extends.
    pub semantics: String,
}

/// What an inductive obligation, or an invariant's, reads, each by its
/// digest.
#[derive(Debug, Clone, Serialize)]
pub struct Inputs {
    /// The document's source hash.
    pub document: String,
    /// The text of the module the obligation is stated of: a statechart's
    /// flat module, or the properties module of an invariant.
    pub model: String,
    /// The text of the module of its assumptions.
    pub assumptions: String,
    /// The semantics the module extends.
    pub semantics: String,
}

/// A kind of obligation the generator does not derive yet.
#[derive(Debug, Clone, Serialize)]
pub struct Underived {
    pub kind: &'static str,
    pub decision: &'static str,
    pub why: &'static str,
}

/// The model of a statechart its obligations were derived from: what the
/// discharger of each runs (`super::discharger`).
#[derive(Debug, Clone)]
pub struct Written {
    /// The document, as the manifest names it.
    pub document: String,
    pub model: DocumentModel,
}

/// The obligations of `documents` at `limits`, in the order the documents are
/// given, with the exemptions each writes; or the parser's refusal of a
/// document, a document with no model (`formal/no-translation`), or one that
/// cannot be read (`formal/declaration`). The manifest names `generator`, the
/// digest of the sources of the generator that derives it.
pub fn derive(
    generator: &'static str,
    documents: &[PathBuf],
    limits: Limits<'_>,
    reading: document_model::Reading<'_>,
) -> Result<Manifest, Unread> {
    derive_written(generator, documents, limits, reading).map(|(manifest, _)| manifest)
}

/// [`derive()`], with the model of each statechart the obligations were
/// derived from, in the order of the documents.
pub fn derive_written(
    generator: &'static str,
    documents: &[PathBuf],
    limits: Limits<'_>,
    reading: document_model::Reading<'_>,
) -> Result<(Manifest, Vec<Written>), Unread> {
    let mut models = Vec::new();
    let semantics = semantics_digest();
    let pins = toolchain::pinned();
    // TLC by everything its jar is built from: a jar built twice is not the
    // same bytes, so no digest of the jar keys what it decided.
    let tlc = pins.tlc_build().digest();
    let tools = [
        ("apalache", pins.apalache.sha256.as_str()),
        ("tlc", tlc.as_str()),
        ("java", pins.java.sha256.as_str()),
    ];
    let limits_record = LimitsRecord {
        outside: limits.outside.to_vec(),
        features: limits.features.map(<[String]>::to_vec),
        queue_slots: limits.slots.events,
        delayed_slots: limits.slots.delayed,
    };
    let limits_text = serde_json::to_string(&limits_record)
        .expect("the limits of a manifest are JSON: texts and numbers");
    let mut manifest = Manifest {
        manifest: MANIFEST,
        v: VERSION,
        generator,
        limits: limits_record,
        documents: Vec::new(),
        obligations: Vec::new(),
        underived: UNDERIVED
            .iter()
            .map(|&(kind, decision, why)| Underived {
                kind,
                decision,
                why,
            })
            .collect(),
        exemptions: Vec::new(),
    };
    // docs/adr/0115, D16: an invariant's obligations are stated under each
    // exploration of its machine the set holds.
    let explorations: Vec<&PathBuf> = documents
        .iter()
        .filter(|path| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| DocumentKind::of(&text).map(|kind| kind.name))
                == Some("exploration")
        })
        .collect();
    let given = Given {
        semantics: &semantics,
        limits: &limits_text,
        tools: &tools,
        reading,
    };
    let stated = stated_noninterference(documents)?;
    for path in documents {
        let shown = path.to_string_lossy().into_owned();
        if is_deployment(path) {
            let source_hash = source_hash(path, &shown, reading)?;
            manifest.obligations.extend(deployment_obligations(
                path,
                &shown,
                &source_hash,
                &requires::ROWS,
                &tools,
            )?);
            manifest.documents.push(Document {
                document: shown,
                kind: DEPLOYMENT,
                source_hash,
                model: None,
                composition: None,
                state_bound: None,
            });
            continue;
        }
        let text = std::fs::read_to_string(path).map_err(|e| {
            Unread::Formal(FormalError::Declaration {
                manifest: shown.clone(),
                problems: vec![format!("cannot be read: {e}")],
            })
        })?;
        // A root that cannot be read is read as a statechart, whose parser
        // refuses it with its own diagnostic.
        let kind = DocumentKind::of(&text).map_or("statechart", |kind| kind.name);
        if kind == ForgeKind::TensorGraph.as_attr() {
            let graph = GraphStated {
                generator,
                document: &shown,
                source_hash: source_hash(path, &shown, reading)?,
                features: serde_json::to_string(&manifest.limits.features)
                    .expect("the features of a manifest are JSON: texts"),
            };
            for obligation in graph_obligations(path, &shown, &text)? {
                manifest.obligations.push(graph.obligation(obligation));
            }
            manifest.documents.push(Document {
                source_hash: graph.source_hash,
                document: shown,
                kind,
                model: None,
                composition: None,
                state_bound: None,
            });
            continue;
        }
        if kind != "statechart" {
            let source_hash = source_hash(path, &shown, reading)?;
            // An algorithm's exemptions stand in its signature, read by the
            // parser that reads every algorithm.
            if kind == ForgeKind::Algorithm.as_attr() {
                let parsed = crate::forge::parser::parse_forge_with_imports(
                    &text,
                    DocumentLabel::for_input_path(&shown),
                )?;
                if let Some(ForgeDocument::Algorithm(algorithm)) =
                    parsed.as_ref().map(|parsed| &parsed.document)
                {
                    manifest.exemptions.extend(
                        algorithm.signature.exemptions.iter().map(|exemption| {
                            ExemptionRecord::of(&shown, SIGNATURE_NODE, exemption)
                        }),
                    );
                }
            }
            if kind == "properties" {
                let of = Of {
                    path,
                    shown: &shown,
                    source_hash: &source_hash,
                };
                manifest
                    .obligations
                    .extend(invariant_obligations(&of, &explorations, &given)?);
            }
            manifest.documents.push(Document {
                source_hash,
                document: shown,
                kind,
                model: None,
                composition: None,
                state_bound: None,
            });
            continue;
        }
        let model = document_model::read_document(&shown, reading.with_features(limits.features))?;
        statements_declared(&model, path, &shown, &stated)?;
        manifest.exemptions.extend(
            model
                .exemptions
                .iter()
                .map(|exemption| ExemptionRecord::of(&shown, ROOT_NODE, exemption)),
        );
        let written = document_model::write(
            &model,
            &shown,
            Options {
                module: None,
                w3c_verdict: false,
                events: limits.outside,
                wired: &[],
                slots: limits.slots,
                given: document_model::Given::default(),
                originated: false,
                children: false,
                product: None,
            },
        )
        .map_err(Unread::Formal)?;
        let document_hash = source_hash(path, &shown, reading)?;
        // docs/adr/0151, D7 and D10: each statement of two runs of a view with
        // a viewer the machine holds and of the machine, listed after the
        // machine's inductive obligations.
        let views = statement_obligations(&StatementsOf {
            model: &model,
            path,
            shown: &shown,
            written: &written,
            document_hash: &document_hash,
            stated: &stated,
            reading,
            semantics: &semantics,
            limits: &limits_text,
            tools: &tools,
        })?;
        let houdini = written.houdini_entry(false);
        let record = ModelRecord {
            module: written.module.clone(),
            flat_module: written.flat_module(),
            flat_sha256: sha256_hex(written.flat.as_bytes()),
            assumptions_sha256: sha256_hex(written.assumptions.as_bytes()),
            semantics_sha256: semantics.clone(),
            types: houdini.types.clone(),
            gen: houdini.gen,
            invariant: houdini.candidates.clone(),
            actions: houdini.actions.clone(),
        };
        let stated = Stated {
            kind: INDUCTIVE,
            dischargers: INDUCTIVE_DISCHARGERS,
            document: &shown,
            inputs: ObligationInputs::Inductive(Inputs {
                document: document_hash.clone(),
                model: record.flat_sha256.clone(),
                assumptions: record.assumptions_sha256.clone(),
                semantics: semantics.clone(),
            }),
            read: vec![
                ("invariant", record.invariant.join(" /\\ ")),
                ("types", record.types.clone().unwrap_or_default()),
                (
                    "gen",
                    record
                        .gen
                        .map(|bound| bound.to_string())
                        .unwrap_or_default(),
                ),
                ("flat", written.flat.clone()),
                ("assumptions", written.assumptions.clone()),
                (
                    "constants",
                    obligation_constants(&written.tables)
                        .unwrap_or_else(|why| format!("unstated: {why}")),
                ),
                ("semantics", semantics.clone()),
                ("limits", limits_text.clone()),
            ],
            tools: &tools,
        };
        for candidate in &record.invariant {
            manifest.obligations.push(stated.obligation(
                candidate,
                INITIAL,
                format!("Init => {candidate}"),
            ));
            for action in &record.actions {
                manifest.obligations.push(stated.obligation(
                    candidate,
                    &action.name,
                    step_statement(record.types.as_deref(), action, candidate),
                ));
            }
        }
        manifest.obligations.extend(views);
        manifest.documents.push(Document {
            document: shown.clone(),
            kind,
            source_hash: document_hash,
            model: Some(record),
            composition: None,
            state_bound: Some(StateBound::of(&model)),
        });
        models.push(Written {
            document: shown,
            model: written,
        });
    }
    // docs/adr/0214, D15: the properties of a deployment with the one
    // exploration of the set that composes the same deployment. Each
    // document was pushed in the order given, so the place of a path is the
    // place of its record.
    for (at, properties) in documents.iter().enumerate() {
        if manifest.documents[at].kind != "properties" {
            continue;
        }
        let mut composing: Option<(usize, deployment::Documents)> = None;
        for (other, exploration) in documents.iter().enumerate() {
            if manifest.documents[other].kind != "exploration" {
                continue;
            }
            let Some(read) = read_composition(properties, exploration, reading)? else {
                continue;
            };
            if let Some((first, _)) = &composing {
                return Err(Unread::Formal(FormalError::Declaration {
                    manifest: manifest.documents[at].document.clone(),
                    problems: vec![format!(
                        "is composed by the explorations {} and {}, and a set of documents \
                         states each discharge of the deployment once (docs/adr/0214, D15)",
                        manifest.documents[*first].document, manifest.documents[other].document
                    )],
                }));
            }
            composing = Some((other, read));
        }
        let Some((other, read)) = composing else {
            continue;
        };
        let shown = manifest.documents[at].document.clone();
        let exploration = manifest.documents[other].document.clone();
        let (record, obligations) =
            composed_obligations(&shown, &exploration, &read, reading, &semantics, &tools)?;
        manifest.documents[at].composition = Some(record);
        manifest.obligations.extend(obligations);
    }
    Ok((manifest, models))
}

/// The name of the inductive obligation that `candidate` holds in `case` (the
/// case [`INITIAL`] or an action of `Next`) of the machine of `document`.
pub fn inductive_name(document: &str, candidate: &str, case: &str) -> String {
    format!("{INDUCTIVE}:{document}:{ROOT_NODE}:{candidate}:{case}")
}

/// The obligations of D2 each operator of the tensor graph at `path`, whose
/// text is `text`, carries (docs/adr/0177, D2), once the build has held the
/// graph to every one of them ([`tensor_graph::check`]); or the refusal of a
/// graph its parser or its check refuses, with its own diagnostic.
fn graph_obligations(
    path: &Path,
    shown: &str,
    text: &str,
) -> Result<Vec<tensor_graph::Obligation>, Unread> {
    let parsed =
        crate::forge::parser::parse_forge_with_imports(text, DocumentLabel::for_input_path(shown))?;
    let Some(parsed) = parsed else {
        return Err(Unread::Formal(FormalError::Declaration {
            manifest: shown.to_string(),
            problems: vec!["is not read as a document of sce:kind=\"tensor-graph\"".to_string()],
        }));
    };
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    tensor_graph::check(&parsed, base_dir, shown)?;
    match &parsed.document {
        ForgeDocument::TensorGraph(model) => Ok(tensor_graph::obligations(model)),
        other => Err(Unread::Formal(FormalError::Declaration {
            manifest: shown.to_string(),
            problems: vec![format!(
                "is read as a document of sce:kind=\"{}\", not a tensor graph",
                other.kind()
            )],
        })),
    }
}

/// What every obligation of one tensor graph is stated over (docs/adr/0177,
/// order step 6).
struct GraphStated<'a> {
    /// The digest of the sources of the generator that derives the manifest.
    generator: &'a str,
    document: &'a str,
    /// The document's source hash.
    source_hash: String,
    /// The features the manifest was derived at, as its limits record them.
    features: String,
}

impl GraphStated<'_> {
    /// The manifest's record of `obligation`: named by its kind and by the
    /// `<sce:op>` that carries it, which a value defined once names while the
    /// document keeps the operator, and keyed by its statement, its node, the
    /// document, the features and the generator, which holds the checks that
    /// discharge it. No limit of a statechart's queue and no pinned model
    /// checker is an input.
    fn obligation(&self, obligation: tensor_graph::Obligation) -> Obligation {
        let kind = obligation.kind.name();
        let node = format!("{ROOT_NODE}/sce:op[@output='{}']", obligation.output);
        let key = KeyInputs::obligation(kind)
            .field("statement", obligation.statement.as_bytes())
            .field("node", node.as_bytes())
            .field("document", self.source_hash.as_bytes())
            .field("features", self.features.as_bytes())
            .field("generator", self.generator.as_bytes())
            .key();
        Obligation {
            name: format!("{kind}:{}:{node}", self.document),
            kind,
            document: self.document.to_string(),
            node,
            statement: obligation.statement,
            dischargers: obligation.kind.dischargers(),
            inputs: ObligationInputs::Graph(GraphInputs {
                document: self.source_hash.clone(),
                generator: self.generator.to_string(),
            }),
            key: key.as_str().to_string(),
            why: None,
        }
    }
}

/// The statements of two runs one properties document declares
/// (docs/adr/0151, D7 and D10), with the machine they are of.
struct StatedOf {
    /// The properties document, by its path.
    properties: PathBuf,
    /// The machine, as the file its `src` names beside the document.
    machine: PathBuf,
    statements: Vec<PropertyNoninterference>,
}

/// The statements of two runs the properties documents of `documents`
/// declare (docs/adr/0151, D7 and D10), each with the machine it is of: what
/// a machine of the set that holds a view with an audience or binds a
/// filtered table is held to ([`statements_declared`]), and what its
/// obligations are of ([`statement_obligations`]). A properties document of
/// a deployment declares none.
fn stated_noninterference(documents: &[PathBuf]) -> Result<Vec<StatedOf>, Unread> {
    let mut stated = Vec::new();
    for path in documents {
        if is_deployment(path) {
            continue;
        }
        // A document that cannot be read is refused where the set is read in
        // order, with the others.
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        if DocumentKind::of(&text).is_some_and(|kind| kind.name == "properties") {
            if let Some((machine, statements)) = declared_noninterference(path)? {
                stated.push(StatedOf {
                    properties: path.clone(),
                    machine,
                    statements,
                });
            }
        }
    }
    Ok(stated)
}

/// The row of D3's table whose obligations `is` names.
fn row_deriving(is: fn(&Derived) -> bool) -> &'static Row {
    requires::ROWS
        .iter()
        .find(|row| is(&row.derived))
        .expect("D3's table holds a row of each kind of statement the deriver reads")
}

/// The first table `held` binds that is a filtered table (docs/adr/0151,
/// D10): a variable bound to a table a view reads through `<sce:visible>`,
/// whose rows reach a viewer only as that view's value for the viewer.
fn filtered_table(held: &HeldView) -> Option<&BoundTable> {
    held.resolved
        .as_ref()
        .expect("a statechart read from its file resolves every view it holds")
        .tables
        .iter()
        .find(|table| table.shown == Shown::Filtered)
}

/// Refuse the statechart `model`, read from `path` and given as `shown`, where
/// it uses a construct of D3's table whose statement of two runs no
/// properties document of it among `stated` declares (docs/adr/0169, D3),
/// refused at the `<data>` that holds the view with the row of the table it
/// is: a view whose rows have an audience, a view with a viewer
/// (docs/adr/0151, D6), with no `<sce:noninterference>` of that view, by the
/// alias the statechart imports it under; and a machine that binds a
/// filtered table, whose rows leave it as a view's value for a viewer
/// (docs/adr/0151, D9 and D10), with no `<sce:noninterference/>` of the
/// machine, at the first `<data>` that binds one.
fn statements_declared(
    model: &SCXMLModel,
    path: &Path,
    shown: &str,
    stated: &[StatedOf],
) -> Result<(), Unread> {
    let declared: Vec<&PropertyNoninterference> = stated
        .iter()
        .filter(|of| same_file(&of.machine, path))
        .flat_map(|of| &of.statements)
        .collect();
    let refused = |held: &HeldView, row: &Row, subject: String, declaration: String| {
        let at = held.source_location.as_ref();
        Unread::Document(Box::new(Located::new(
            ValidationError::ObligationPropertyUndeclared {
                subject,
                construct: row.construct.to_string(),
                property: row.property.to_string(),
                declaration: format!(
                    "{declaration} in the <sce:guarantee> of a properties document of the machine"
                ),
            }
            .into(),
            shown,
            at.and_then(|at| at.line),
            at.and_then(|at| at.col),
        )))
    };
    let of_view = row_deriving(|derived| matches!(derived, Derived::ViewStatement));
    for held in &model.views {
        let viewer = held
            .resolved
            .as_ref()
            .expect("a statechart read from its file resolves every view it holds")
            .viewer;
        if viewer.is_none()
            || declared
                .iter()
                .any(|statement| statement.view.as_deref() == Some(held.view.as_str()))
        {
            continue;
        }
        return Err(refused(
            held,
            of_view,
            format!("<data id=\"{}\" sce:view=\"{}\">", held.id, held.view),
            format!("<sce:noninterference req=\"...\" view=\"{}\"/>", held.view),
        ));
    }
    if declared.iter().any(|statement| statement.view.is_none()) {
        return Ok(());
    }
    let of_machine = row_deriving(|derived| matches!(derived, Derived::MachineStatement));
    match model
        .views
        .iter()
        .find_map(|held| filtered_table(held).map(|table| (held, table)))
    {
        Some((held, table)) => Err(refused(
            held,
            of_machine,
            format!(
                "<data id=\"{}\" sce:view=\"{}\"> binds '{}' to the table '{}', which its view \
                 filters",
                held.id, held.view, table.variable, table.table
            ),
            "<sce:noninterference req=\"...\"/>".to_string(),
        )),
        None => Ok(()),
    }
}

/// What the obligations of the statements of two runs of a statechart are
/// read from ([`statement_obligations`]).
struct StatementsOf<'a> {
    model: &'a SCXMLModel,
    path: &'a Path,
    shown: &'a str,
    /// The machine's model at the limits.
    written: &'a document_model::DocumentModel,
    /// The machine's source hash.
    document_hash: &'a str,
    stated: &'a [StatedOf],
    reading: document_model::Reading<'a>,
    semantics: &'a str,
    /// The limits as the manifest records them, as JSON.
    limits: &'a str,
    tools: &'a [(&'static str, &'a str); 3],
}

/// The obligations of the statements of two runs the properties documents of
/// the set make of the statechart `of.model` (docs/adr/0151, D7 and D10;
/// docs/adr/0169, D3), each that the machine's self-composed model keeps the
/// statement's invariant under its specification, neither copy passing a
/// queue's capacity, as TLC checks it, under the viewers the properties
/// document gives: of each `<data>` that holds a view with a viewer, each
/// `<sce:noninterference view>` of its view; then, where the machine binds a
/// filtered table, each `<sce:noninterference/>` of the machine, of its root.
/// None where the machine holds no view with a viewer; where it holds one,
/// the self-composition's refusal of a machine it has no model of.
fn statement_obligations(of: &StatementsOf<'_>) -> Result<Vec<Obligation>, Unread> {
    let viewed: Vec<_> = of
        .model
        .views
        .iter()
        .filter(|held| {
            held.resolved
                .as_ref()
                .is_some_and(|view| view.viewer.is_some())
        })
        .collect();
    if viewed.is_empty() {
        return Ok(Vec::new());
    }
    // Each node a statement is of, the statement, and the alias of the view a
    // properties document names it by (none for the machine's).
    let mut subjects: Vec<(String, String, Option<&str>)> = viewed
        .iter()
        .map(|held| {
            (
                format!("{ROOT_NODE}/datamodel/{}", held.id),
                format!(
                    "{} => []{} /\\ []{}",
                    super::self_composed::view_spec(&held.id),
                    super::self_composed::view_invariant(&held.id),
                    super::self_composed::NO_OVERFLOW
                ),
                Some(held.view.as_str()),
            )
        })
        .collect();
    if of
        .model
        .views
        .iter()
        .any(|held| filtered_table(held).is_some())
    {
        subjects.push((
            ROOT_NODE.to_string(),
            format!(
                "{} => []{} /\\ []{}",
                super::self_composed::MACHINE_SPEC,
                super::self_composed::MACHINE_INVARIANT,
                super::self_composed::NO_OVERFLOW
            ),
            None,
        ));
    }
    let composed = super::self_composed::write(of.written, of.shown).map_err(Unread::Formal)?;
    let (_, view_text) = super::view_model::MODULE;
    let model = sha256_hex(composed.text.as_bytes());
    let view = sha256_hex(view_text.as_bytes());
    let constants = capacity_constants(of.written.tables.capacities);
    let mut obligations = Vec::new();
    for (node, statement, alias) in &subjects {
        for stated in of
            .stated
            .iter()
            .filter(|stated| same_file(&stated.machine, of.path))
        {
            let properties = source_hash(
                &stated.properties,
                &stated.properties.to_string_lossy(),
                of.reading,
            )?;
            for statement_of in stated
                .statements
                .iter()
                .filter(|declared| declared.view.as_deref() == *alias)
            {
                // The properties document gives the run its viewers, so its
                // digest is read beside the model's.
                let mut key = KeyInputs::obligation(PROPERTY)
                    .field("statement", statement.as_bytes())
                    .field("properties", properties.as_bytes())
                    .field("model", composed.text.as_bytes())
                    .field("view", view_text.as_bytes())
                    .field("constants", constants.as_bytes())
                    .field("semantics", of.semantics.as_bytes())
                    .field("limits", of.limits.as_bytes());
                for (tool, sha256) in of
                    .tools
                    .iter()
                    .filter(|(tool, _)| PROPERTY_TOOLS.contains(tool))
                {
                    key = key.field(tool, sha256.as_bytes());
                }
                obligations.push(Obligation {
                    name: format!(
                        "{PROPERTY}:{}:{node}:{}:{}",
                        of.shown, composed.module, statement_of.req
                    ),
                    kind: PROPERTY,
                    document: of.shown.to_string(),
                    node: node.clone(),
                    statement: statement.clone(),
                    dischargers: PROPERTY_DISCHARGERS,
                    inputs: ObligationInputs::View(ViewInputs {
                        document: of.document_hash.to_string(),
                        properties: properties.clone(),
                        model: model.clone(),
                        view: view.clone(),
                        semantics: of.semantics.to_string(),
                    }),
                    key: key.key().as_str().to_string(),
                    why: None,
                });
            }
        }
    }
    Ok(obligations)
}

/// Whether the document at `path` is a deployment: a `.yaml` or `.yml`
/// file, the form `generate --deploy` reads.
fn is_deployment(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("yaml" | "yml")
    )
}

/// The obligations of the properties the bindings of the deployment at
/// `path`, given as `shown`, name (docs/adr/0169, D3), as the table `rows`
/// holds them: in the order of its devices and their machines, of a machine
/// that keeps its sessions under its key's lease (`sessions:`), each
/// configuration TLC checks the connector that writes them at; then of each
/// of its bindings, in the order of their targets, each configuration TLC
/// checks each connector its declarations name at, where the binding takes
/// it. Refused, naming the machine or the binding: a declaration that names
/// a promise no row holds ([`requires::named`], [`requires::pooled`]), and
/// a connector that does not keep the promise it names as the generator
/// holds it ([`requires::kept`]); and the parser's refusal of the
/// deployment.
fn deployment_obligations(
    path: &Path,
    shown: &str,
    source_hash: &str,
    rows: &[Row],
    tools: &[(&'static str, &str); 3],
) -> Result<Vec<Obligation>, Unread> {
    let refuse = |problem: String| {
        Unread::Formal(FormalError::Declaration {
            manifest: shown.to_string(),
            problems: vec![problem],
        })
    };
    let config = parse_deploy(path).map_err(|refused| refuse(refused.to_string()))?;
    let mut devices: Vec<_> = config.topology.iter().collect();
    devices.sort_by(|a, b| a.0.cmp(b.0));
    let mut obligations = Vec::new();
    for (device, placed) in devices {
        let mut machines: Vec<_> = placed.machines.iter().collect();
        machines.sort_by(|a, b| a.0.cmp(b.0));
        for (machine, deployed) in machines {
            if deployed.sessions.is_some() {
                let at = format!("/topology/{device}/machines/{machine}");
                let node = format!("{at}/sessions");
                let pooled =
                    requires::pooled(rows).map_err(|problem| refuse(format!("{at} {problem}")))?;
                for connector in pooled {
                    let stated = requires::kept(connector)
                        .map_err(|problem| refuse(format!("{node}: {problem}")))?;
                    for stated in &stated {
                        obligations.push(property_obligation(
                            shown,
                            &node,
                            source_hash,
                            connector,
                            stated,
                            tools,
                        ));
                    }
                }
            }
            let mut bindings: Vec<_> = deployed.bindings.iter().collect();
            bindings.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
            for (target, binding) in bindings {
                let durable = matches!(binding.receipt(), ReceiptMode::Durable);
                let node = format!(
                    "/topology/{device}/machines/{machine}/bindings/{}",
                    target.as_str()
                );
                let named = requires::named(rows, &declared(binding))
                    .map_err(|problem| refuse(format!("{node} {problem}")))?;
                for declared in named {
                    let stated = requires::kept(declared.connector)
                        .map_err(|problem| refuse(format!("{node}: {problem}")))?;
                    for stated in stated
                        .iter()
                        .filter(|stated| stated.run.when.admits(durable))
                    {
                        obligations.push(property_obligation(
                            shown,
                            &node,
                            source_hash,
                            declared.connector,
                            stated,
                            tools,
                        ));
                    }
                }
            }
        }
    }
    Ok(obligations)
}

/// What every obligation of a set of documents is keyed by beside its own
/// inputs: the semantics' digest, the limits as the manifest records them,
/// the pinned archives, of which an invariant's key takes those its runs
/// read ([`judged_with`]), and how each statechart is read.
struct Given<'a> {
    semantics: &'a str,
    limits: &'a str,
    tools: &'a [(&'static str, &'a str)],
    reading: document_model::Reading<'a>,
}

/// A properties document of the set: its path, as it is shown, and its
/// source hash.
struct Of<'a> {
    path: &'a Path,
    shown: &'a str,
    source_hash: &'a str,
}

/// The obligations of the invariants the properties document `of` states
/// (docs/adr/0115, D16): one for each invariant under each exploration
/// among `explorations` of the machine the document is of, named by the
/// invariant's id and the exploration, stated as the properties module
/// states it, discharged by TLC as the properties judge judges it, and keyed
/// by what the runs that decide it read, by the one account the judge stages
/// its modules and admits its tools by (`verdicts::reads`): each module
/// those runs are staged with, by its name, the configurations they are
/// given (`verdicts::invariant_configs`), the exploration, the semantics,
/// the limits and the pinned archives they run on, TLC and Java, and
/// Apalache's where a module they read extends one ([`judged_with`]). A
/// document that states an invariant in a set that holds no exploration of
/// its machine is refused by name.
fn invariant_obligations(
    of: &Of<'_>,
    explorations: &[&PathBuf],
    given: &Given<'_>,
) -> Result<Vec<Obligation>, Unread> {
    let model = properties::read_properties(of.path)?;
    if model.invariants.is_empty() {
        return Ok(Vec::new());
    }
    let explored: Vec<&PathBuf> = explorations
        .iter()
        .copied()
        .filter(|exploration| properties::explores(&model, of.path, exploration))
        .collect();
    if explored.is_empty() {
        return Err(Unread::Formal(FormalError::Declaration {
            manifest: of.shown.to_string(),
            problems: vec![
                "states an invariant (docs/adr/0115, D16), and the documents given hold no \
                 exploration of its machine, which its obligations are stated under"
                    .to_string(),
            ],
        }));
    }
    let mut obligations = Vec::new();
    for exploration in explored {
        let documents = properties::read(of.path, exploration, given.reading)?;
        let written = properties::write(&documents).map_err(Unread::Formal)?;
        let case = exploration.to_string_lossy().into_owned();
        let reads = verdicts::reads(&written);
        let tools = judged_with(given.tools, &reads);
        let staged: Vec<(String, &str)> = reads
            .modules
            .iter()
            .map(|(module, text)| (format!("reads:{module}"), *text))
            .collect();
        let stated = Stated {
            kind: INVARIANT,
            dischargers: INVARIANT_DISCHARGERS,
            document: of.shown,
            inputs: ObligationInputs::Invariant(Inputs {
                document: of.source_hash.to_string(),
                model: sha256_hex(written.text.as_bytes()),
                assumptions: sha256_hex(written.machine.assumptions.as_bytes()),
                semantics: given.semantics.to_string(),
            }),
            read: vec![
                (
                    "exploration",
                    source_hash(exploration, &case, given.reading)?,
                ),
                ("semantics", given.semantics.to_string()),
                ("limits", given.limits.to_string()),
            ],
            tools: &tools,
        };
        for invariant in &written.invariants {
            let statement = written
                .statement(&invariant.operator)
                .unwrap_or_else(|| invariant.operator.clone());
            let configs = verdicts::invariant_configs(&written, &invariant.operator);
            let run: Vec<(String, &str)> = staged
                .iter()
                .map(|(name, text)| (name.clone(), *text))
                .chain(
                    configs
                        .iter()
                        .map(|(name, text)| (name.to_string(), text.as_str())),
                )
                .collect();
            obligations.push(stated.keyed(&invariant.req, &case, statement, &run));
        }
    }
    Ok(obligations)
}

/// The pinned archives of `tools` a run of the properties judge that reads
/// `reads` runs on: TLC and the Java it runs on, and Apalache's where a
/// module the run reads extends one of Apalache's standard modules, as the
/// judge then gives TLC the pinned Apalache's (`verdicts::reads`).
fn judged_with<'a>(
    tools: &[(&'static str, &'a str)],
    reads: &verdicts::Reads<'_>,
) -> Vec<(&'static str, &'a str)> {
    tools
        .iter()
        .copied()
        .filter(|(tool, _)| *tool != "apalache" || reads.apalache)
        .collect()
}

/// What `binding` declares that a row of the table may read: each
/// `key: value` that names a connector. Each value of each key is decided
/// here, so a value a deployment gains names a connector or none by a
/// decision, not by being passed over.
fn declared(binding: &BindingConfig) -> Vec<(&'static str, &'static str)> {
    let delivery = binding.delivery.map(|delivery| match delivery {
        DeliveryMode::Causal => ("delivery", "causal"),
    });
    let ordering = match binding.ordering {
        OrderingRequirement::Required => Some(("ordering", "required")),
        OrderingRequirement::None => None,
    };
    let receipt = match binding.receipt() {
        ReceiptMode::Durable => Some(("receipt", "durable")),
        ReceiptMode::Transport => None,
    };
    [delivery, ordering, receipt]
        .into_iter()
        .flatten()
        .collect()
}

/// The obligation of the binding at `node` of the deployment `document`
/// that `connector` keeps its promise, as TLC checks it under the run of
/// `stated`: the configuration's specification implies what it checks, the
/// refinement of the promise among it.
fn property_obligation(
    document: &str,
    node: &str,
    source_hash: &str,
    connector: &Connector,
    stated: &requires::Stated,
    tools: &[(&'static str, &str); 3],
) -> Obligation {
    let run = stated.run;
    let mut key = KeyInputs::obligation(PROPERTY)
        .field("statement", stated.statement.as_bytes())
        .field("module", connector.text.as_bytes())
        .field("promise", connector.promise_text.as_bytes())
        .field("config", run.text.as_bytes());
    for read in connector.reads {
        key = key.field(&format!("reads:{}", read.name), read.text.as_bytes());
    }
    let library = connector.reads_apalache();
    for (tool, sha256) in tools
        .iter()
        .filter(|(tool, _)| PROPERTY_TOOLS.contains(tool) || (library && *tool == PROPERTY_LIBRARY))
    {
        key = key.field(tool, sha256.as_bytes());
    }
    let case = run.config.strip_suffix(".cfg").unwrap_or(run.config);
    Obligation {
        name: format!("{PROPERTY}:{document}:{node}:{}:{case}", connector.module),
        kind: PROPERTY,
        document: document.to_string(),
        node: node.to_string(),
        statement: stated.statement.clone(),
        dischargers: PROPERTY_DISCHARGERS,
        inputs: ObligationInputs::Property(PropertyInputs {
            document: source_hash.to_string(),
            module: sha256_hex(connector.text.as_bytes()),
            promise: sha256_hex(connector.promise_text.as_bytes()),
            config: sha256_hex(run.text.as_bytes()),
            reads: connector
                .reads
                .iter()
                .map(|read| (read.name, sha256_hex(read.text.as_bytes())))
                .collect(),
        }),
        key: key.key().as_str().to_string(),
        why: None,
    }
}

/// The obligations of the composition `documents` read, the properties
/// `shown` and the exploration `exploration` as given (docs/adr/0214,
/// D15): each discharge, of each assumption a discharge names by each machine
/// that sends its machine events, and each guarantee of several machines;
/// or what the composition refuses.
fn composed_obligations(
    shown: &str,
    exploration: &str,
    documents: &deployment::Documents,
    reading: document_model::Reading<'_>,
    semantics: &str,
    tools: &[(&'static str, &str); 3],
) -> Result<(CompositionRecord, Vec<Obligation>), Unread> {
    let written = composition::write(documents).map_err(Unread::Formal)?;
    let record = CompositionRecord {
        exploration: exploration.to_string(),
        module: written.module.clone(),
        module_sha256: sha256_hex(written.text.as_bytes()),
        semantics_sha256: semantics.to_string(),
    };
    let stated = StatedComposition {
        document: shown,
        written: &written,
        semantics,
        tools,
        document_hash: source_hash(&documents.properties.path, shown, reading)?,
        exploration_hash: source_hash(&documents.exploration.path, exploration, reading)?,
        model: record.module_sha256.clone(),
    };
    let members = &documents.members;
    let mut obligations = Vec::new();
    for assumption in &written.assumptions {
        let receiver = &members[assumption.of];
        let invariant = format!("{}.{}", receiver.name, assumption.req);
        for sender in &assumption.senders {
            let from = sender.member.map(|at| &members[at]);
            let mut read = vec![read_by(receiver, false, reading)?];
            if let Some(from) = from {
                read.push(read_by(
                    from,
                    matches!(sender.by, By::Document { .. }),
                    reading,
                )?);
            }
            let carried = match from {
                Some(from) => from.carried_to(receiver),
                None => format!("`{}` is no member of the exploration", sender.name),
            };
            let (statement, why) = match &sender.by {
                By::Guarantee { obligation, .. } | By::Document { obligation } => {
                    (Some(obligation.as_str()), None)
                }
                By::Nothing { why } | By::Unpromised { why, .. } => (None, Some(why.clone())),
            };
            obligations.push(stated.obligation(
                &invariant,
                &sender.name,
                statement,
                why,
                read,
                &carried,
            ));
        }
    }
    for kept in &written.guarantees {
        let Kept::Joined(joined) = kept else {
            continue;
        };
        let at: Vec<&Member> = joined.members.iter().map(|m| &members[*m]).collect();
        let mut read = Vec::with_capacity(at.len());
        let mut carried = Vec::new();
        for from in &at {
            read.push(read_by(from, false, reading)?);
            for to in at.iter().filter(|to| to.name != from.name) {
                carried.push(format!(
                    "{} to {}: {}",
                    from.name,
                    to.name,
                    from.carried_to(to)
                ));
            }
        }
        let case: Vec<&str> = at.iter().map(|member| member.name.as_str()).collect();
        obligations.push(stated.obligation(
            &joined.req,
            &case.join("+"),
            Some(joined.obligation.as_str()),
            None,
            read,
            &carried.join("\n"),
        ));
    }
    Ok((record, obligations))
}

/// The source hash of the document a composition reads `member` by: its
/// contract, or its own document where what is read is the sends it makes
/// (`sends`) or the deployment names no contract of it.
fn read_by(
    member: &Member,
    sends: bool,
    reading: document_model::Reading<'_>,
) -> Result<String, Unread> {
    let path = match (&member.contract, sends) {
        (Some(contract), false) => &contract.properties.path,
        _ => &member.documents.machine.path,
    };
    source_hash(path, &path.to_string_lossy(), reading)
}

/// What every obligation of one composition is stated over.
struct StatedComposition<'a> {
    document: &'a str,
    written: &'a composition::Composition,
    semantics: &'a str,
    tools: &'a [(&'static str, &'a str); 3],
    document_hash: String,
    exploration_hash: String,
    /// The sha256 of the module of the discharges.
    model: String,
}

impl StatedComposition<'_> {
    /// The obligation of `invariant` in `case`: that the module of the
    /// discharges holds the invariant `statement` names, or, where it names
    /// none, `FALSE` for the reason `why`. `read` is the source hash of
    /// each document of a machine it is of, and `carried` what carries the
    /// events between them.
    fn obligation(
        &self,
        invariant: &str,
        case: &str,
        statement: Option<&str>,
        why: Option<String>,
        read: Vec<String>,
        carried: &str,
    ) -> Obligation {
        let (statement, config) = match statement {
            Some(operator) => (
                format!("{SPEC} => []{operator}"),
                self.written.config(operator),
            ),
            None => (UNSTATED.to_string(), String::new()),
        };
        let mut key = KeyInputs::obligation(COMPOSITION)
            .field("statement", statement.as_bytes())
            .field("why", why.as_deref().unwrap_or_default().as_bytes())
            .field("module", self.written.text.as_bytes())
            .field("config", config.as_bytes())
            .field("semantics", self.semantics.as_bytes())
            .field("binding", carried.as_bytes());
        for (tool, sha256) in self.tools {
            key = key.field(tool, sha256.as_bytes());
        }
        Obligation {
            name: format!(
                "{COMPOSITION}:{}:{ROOT_NODE}:{invariant}:{case}",
                self.document
            ),
            kind: COMPOSITION,
            document: self.document.to_string(),
            node: ROOT_NODE.to_string(),
            statement,
            dischargers: COMPOSITION_DISCHARGERS,
            inputs: ObligationInputs::Composition(CompositionInputs {
                document: self.document_hash.clone(),
                exploration: self.exploration_hash.clone(),
                documents: read,
                binding: sha256_hex(carried.as_bytes()),
                model: self.model.clone(),
                semantics: self.semantics.to_string(),
            }),
            key: key.key().as_str().to_string(),
            why,
        }
    }
}

/// What every obligation of one kind of one document is stated over.
struct Stated<'a> {
    kind: &'static str,
    dischargers: &'static [&'static str],
    document: &'a str,
    inputs: ObligationInputs,
    /// Every input of a key beside the statement, by its name.
    read: Vec<(&'static str, String)>,
    /// The pinned archives of the dischargers and what they run on, by their
    /// names.
    tools: &'a [(&'static str, &'a str)],
}

impl Stated<'_> {
    /// The obligation that `candidate` holds in `case`, stated as `statement`.
    fn obligation(&self, candidate: &str, case: &str, statement: String) -> Obligation {
        self.keyed(candidate, case, statement, &[])
    }

    /// The obligation that `candidate` holds in `case`, stated as
    /// `statement`, keyed by the statement, what every obligation of the
    /// kind reads, `run`, what the run that discharges this one reads beside
    /// it, and the pinned archives, in that order.
    fn keyed(
        &self,
        candidate: &str,
        case: &str,
        statement: String,
        run: &[(String, &str)],
    ) -> Obligation {
        let mut key = KeyInputs::obligation(self.kind).field("statement", statement.as_bytes());
        for (name, value) in &self.read {
            key = key.field(name, value.as_bytes());
        }
        for (name, value) in run {
            key = key.field(name, value.as_bytes());
        }
        for (tool, sha256) in self.tools {
            key = key.field(tool, sha256.as_bytes());
        }
        Obligation {
            name: format!(
                "{}:{}:{ROOT_NODE}:{candidate}:{case}",
                self.kind, self.document
            ),
            kind: self.kind,
            document: self.document.to_string(),
            node: ROOT_NODE.to_string(),
            statement,
            dischargers: self.dischargers,
            inputs: self.inputs.clone(),
            key: key.key().as_str().to_string(),
            why: None,
        }
    }
}

/// The statement that one step of `action`, from a state of its type that
/// satisfies every candidate, ends in one that satisfies `candidate`; for
/// every value of its parameters where it takes any.
pub fn step_statement(types: Option<&str>, action: &Action, candidate: &str) -> String {
    let premise = match types {
        Some(types) => format!("{types} /\\ Inv"),
        None => "Inv".to_string(),
    };
    if action.params.is_empty() {
        return format!("{premise} /\\ {} => {candidate}'", action.name);
    }
    let names: Vec<&str> = action.params.iter().map(|p| p.name.as_str()).collect();
    let bounds: Vec<String> = action
        .params
        .iter()
        .map(|p| format!("{} \\in {}", p.name, p.set))
        .collect();
    format!(
        "\\A {} : {premise} /\\ {}({}) => {candidate}'",
        bounds.join(", "),
        action.name,
        names.join(", ")
    )
}

/// The source hash of the document at `path`: the digest of its input closure,
/// its fragments found where `reading` searches them.
fn source_hash(
    path: &Path,
    shown: &str,
    reading: document_model::Reading<'_>,
) -> Result<String, Unread> {
    let options = ClosureOptions {
        include_dirs: reading.include_dirs,
        ..ClosureOptions::default()
    };
    InputClosure::of(&[path], options)
        .map(|closure| DriftHeader::of(&closure).source_hex())
        .map_err(|e| {
            Unread::Formal(FormalError::Declaration {
                manifest: shown.to_string(),
                problems: vec![format!("its input closure cannot be read: {e}")],
            })
        })
}

/// The digest of the semantics compiled into the generator: each module's name
/// and text, each after its length.
fn semantics_digest() -> String {
    let mut bytes = Vec::new();
    for (module, text) in SEMANTICS_MODULES {
        for part in [module.as_bytes(), text.as_bytes()] {
            bytes.extend_from_slice(&(part.len() as u64).to_be_bytes());
            bytes.extend_from_slice(part);
        }
    }
    sha256_hex(&bytes)
}

/// The lines a person reads of `manifest`: each document with the count of
/// its obligations, a statechart's state bound, each obligation by its name
/// and its statement, the kinds not derived, and the count of the whole.
pub fn listing(manifest: &Manifest) -> Vec<String> {
    let mut lines = Vec::new();
    for document in &manifest.documents {
        let of: Vec<&Obligation> = manifest
            .obligations
            .iter()
            .filter(|o| o.document == document.document)
            .collect();
        match (&document.model, &document.composition) {
            (Some(model), _) => {
                let inductive = of.iter().filter(|o| o.kind == INDUCTIVE).count();
                lines.push(format!(
                    "{}: {} obligation(s) of the flat module {}, {} candidate(s) by {} action(s) and the initial states",
                    document.document,
                    inductive,
                    model.flat_module,
                    model.invariant.len(),
                    model.actions.len()
                ));
                // docs/adr/0151, D7 and D10: the statements of two runs of the
                // views it holds and of the machine.
                let statements = of.len() - inductive;
                if statements > 0 {
                    lines.push(format!(
                        "{}: {statements} obligation(s) of the statements of two runs of the views \
                         it holds and of the machine, on its self-composed model",
                        document.document
                    ));
                }
            }
            (None, Some(composition)) => lines.push(format!(
                "{}: {} obligation(s) of the composition {} names, in the module {}",
                document.document,
                of.len(),
                composition.exploration,
                composition.module
            )),
            (None, None) if document.kind == DEPLOYMENT => lines.push(format!(
                "{}: {} obligation(s) of the promises its bindings and pools name",
                document.document,
                of.len()
            )),
            (None, None) if document.kind == ForgeKind::TensorGraph.as_attr() => {
                lines.push(format!(
                    "{}: {} obligation(s) of its {} operator(s), each discharged as the document \
                     is read",
                    document.document,
                    of.len(),
                    of.iter()
                        .filter(|o| o.kind == tensor_graph::ObligationKind::WellFormed.name())
                        .count()
                ))
            }
            (None, None) if !of.is_empty() => lines.push(format!(
                "{}: {} obligation(s) of its invariants, each under each exploration of its \
                 machine",
                document.document,
                of.len()
            )),
            (None, None) => lines.push(format!(
                "{}: a document of sce:kind=\"{}\", of which no obligation is derived yet",
                document.document, document.kind
            )),
        }
        if let Some(bound) = &document.state_bound {
            lines.push(bound.line());
        }
        for obligation in of {
            match &obligation.why {
                Some(why) => lines.push(format!(
                    "  {}: {} ({why})",
                    obligation.name, obligation.statement
                )),
                None => lines.push(format!("  {}: {}", obligation.name, obligation.statement)),
            }
        }
    }
    for underived in &manifest.underived {
        lines.push(format!(
            "not derived: {} ({}): {}",
            underived.kind, underived.decision, underived.why
        ));
    }
    for exemption in &manifest.exemptions {
        let answers = exemption
            .answers
            .as_ref()
            .map(|answers| format!(", answered by {answers}"))
            .unwrap_or_default();
        lines.push(format!(
            "exempt: {} {}: {}, because {}{answers}",
            exemption.document, exemption.node, exemption.obligation, exemption.reason
        ));
    }
    lines.push(format!("{} exemption(s)", manifest.exemptions.len()));
    lines.push(format!(
        "{} obligation(s) of {} document(s)",
        manifest.obligations.len(),
        manifest.documents.len()
    ));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::theorems::Param;
    use crate::formal::WorkDir;
    use serde_json::Value;

    /// One change of a valid manifest the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut Value));

    /// The generator the manifests of these tests are derived by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// [`super::derive`], by [`WRITER`].
    fn derive(
        documents: &[PathBuf],
        limits: Limits<'_>,
        reading: document_model::Reading<'_>,
    ) -> Result<Manifest, Unread> {
        super::derive(WRITER, documents, limits, reading)
    }

    const LAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

    /// A tensor graph whose sum may leave `i32_t`: x at its most value plus
    /// one, which the interval analysis refuses (docs/adr/0177, D2).
    const OVERFLOW: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="tensor-graph" name="overflow" sce:tosa-profile="PRO-INT">
  <datamodel>
    <data id="x" sce:direction="in" sce:type="tensor" sce:dtype="i32_t" sce:shape="[1, 4]"/>
    <data id="y" sce:direction="out" sce:type="tensor" sce:dtype="i32_t" sce:shape="[1, 4]"/>
  </datamodel>
  <sce:op operator="CONST" output="bias" dtype="i32_t" shape="[1, 4]">1 1 1 1</sce:op>
  <sce:op operator="ADD" output="y" dtype="i32_t" shape="[1, 4]" input1="x" input2="bias"/>
</scxml>
"#;

    const ENUM: &str = "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
                        xmlns:sce=\"http://sce.dev/ext\" version=\"1.0\" \
                        sce:kind=\"enum\" name=\"colour\"/>\n";

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-obligations.v1.schema.json"
        ))
        .expect("the obligations schema is JSON")
    }

    fn validator(schema: &Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the obligations schema compiles")
    }

    /// The graph of every operator of the first set the numerical harness
    /// holds to its oracle (docs/adr/0177, order step 6).
    fn mlp_path() -> PathBuf {
        Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources/tensor_graph_mlp.scxml")
    }

    /// The manifest of the graph at `path`.
    fn graph_manifest(path: PathBuf) -> Manifest {
        match derive(&[path], no_limits(), document_model::Reading::default()) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("the graph is refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("the graph has no obligations: {err}"),
        }
    }

    fn no_limits() -> Limits<'static> {
        Limits {
            outside: &[],
            features: None,
            slots: Slots::default(),
        }
    }

    /// The manifest of the lamp, written into `dir`, at `limits`.
    fn lamp(dir: &WorkDir, limits: Limits<'_>) -> Manifest {
        let path = dir.path().join("lamp.scxml");
        std::fs::write(&path, LAMP).expect("the lamp is written");
        match derive(&[path], limits, document_model::Reading::default()) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("the lamp is refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("the lamp has no obligations: {err}"),
        }
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(OBLIGATIONS_SCHEMA_STATUS),
            "schemas/sce-obligations.v1.schema.json x-sce-schema-status disagrees with \
             OBLIGATIONS_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if a manifest leaves its schema, or the count of a
    /// statechart's inductive obligations is not every candidate in the
    /// initial states and in each action.
    #[test]
    fn a_manifest_validates_against_the_wire_schema() {
        let dir = WorkDir::new("obligations-schema").expect("a scratch directory");
        let manifest = lamp(&dir, no_limits());
        let model = manifest.documents[0]
            .model
            .as_ref()
            .expect("a statechart has a model");
        assert_eq!(
            manifest.obligations.len(),
            model.invariant.len() * (1 + model.actions.len())
        );
        let schema = schema();
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        let found: Vec<String> = match validator(&schema).validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if the schema accepts a manifest the generator never writes:
    /// each case changes one field of a manifest first shown valid.
    #[test]
    fn the_obligations_schema_rejects_what_the_generator_does_not_write() {
        let dir = WorkDir::new("obligations-reject").expect("a scratch directory");
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(lamp(&dir, no_limits())).expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 10] = [
            ("a manifest without the generator stamp", |m| {
                m.as_object_mut()
                    .expect("a manifest is an object")
                    .remove("generator");
            }),
            ("another version", |m| m["v"] = serde_json::json!(2)),
            ("a key that is no sha256", |m| {
                m["obligations"][0]["key"] = serde_json::json!("abc");
            }),
            ("a kind the generator does not derive", |m| {
                m["obligations"][0]["kind"] = serde_json::json!("hoped");
            }),
            ("an obligation no discharger takes", |m| {
                m["obligations"][0]["dischargers"] = serde_json::json!([]);
            }),
            ("a member the manifest does not have", |m| {
                m["note"] = serde_json::json!("x");
            }),
            (
                "a state bound of a verdict the generator does not write",
                |m| {
                    m["documents"][0]["state_bound"]["verdict"] = serde_json::json!("maybe");
                },
            ),
            ("an obligation with no statement", |m| {
                m["obligations"][0]
                    .as_object_mut()
                    .expect("an obligation is an object")
                    .remove("statement");
            }),
            ("a manifest with no exemption ledger", |m| {
                m.as_object_mut()
                    .expect("a manifest is an object")
                    .remove("exemptions");
            }),
            ("an exemption with no reason", |m| {
                m["exemptions"] = serde_json::json!([{
                    "document": "lamp.scxml",
                    "node": "/scxml",
                    "obligation": "cost",
                    "reason": "",
                }]);
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// Turns red if a name moves between two derivations of one document, or a
    /// key stays when the slots a queue is held in move.
    #[test]
    fn a_name_is_stable_and_a_key_moves_with_a_limit() {
        let dir = WorkDir::new("obligations-keys").expect("a scratch directory");
        let first = lamp(&dir, no_limits());
        let again = lamp(&dir, no_limits());
        let names = |m: &Manifest| -> Vec<String> {
            m.obligations.iter().map(|o| o.name.clone()).collect()
        };
        let keys =
            |m: &Manifest| -> Vec<String> { m.obligations.iter().map(|o| o.key.clone()).collect() };
        assert_eq!(names(&first), names(&again));
        assert_eq!(keys(&first), keys(&again));
        let fewer = lamp(
            &dir,
            Limits {
                slots: Slots {
                    events: Some(1),
                    delayed: None,
                },
                ..no_limits()
            },
        );
        assert_eq!(names(&first), names(&fewer), "a name does not hold a limit");
        for (before, after) in keys(&first).iter().zip(keys(&fewer)) {
            assert_ne!(before, &after, "a key is of the limits it was derived at");
        }
        let distinct: std::collections::BTreeSet<String> = keys(&first).into_iter().collect();
        assert_eq!(
            distinct.len(),
            first.obligations.len(),
            "two obligations share a key"
        );
    }

    /// Turns red if a document of another kind is given a statechart's
    /// obligations, or is left out of the manifest.
    #[test]
    fn a_document_of_another_kind_derives_nothing_yet() {
        let dir = WorkDir::new("obligations-kind").expect("a scratch directory");
        let path = dir.path().join("colour.scxml");
        std::fs::write(&path, ENUM).expect("the enumeration is written");
        let manifest = match derive(&[path], no_limits(), document_model::Reading::default()) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("refused: {err}"),
        };
        assert!(manifest.obligations.is_empty());
        assert_eq!(manifest.documents.len(), 1);
        assert_eq!(manifest.documents[0].kind, "enum");
        assert!(manifest.documents[0].model.is_none());
        assert!(manifest.documents[0].state_bound.is_none());
        assert_eq!(manifest.documents[0].source_hash.len(), 64);
    }

    /// A document of the fixture the properties judge is run on.
    fn guard(name: &str) -> PathBuf {
        Path::new(crate::PACKAGE_DIR)
            .join("tests/fixtures/formal_properties")
            .join(name)
    }

    /// The manifest of `documents` at no limits, or the test fails with what
    /// refused it.
    fn derived(documents: &[PathBuf]) -> Manifest {
        match derive(documents, no_limits(), document_model::Reading::default()) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("refused: {err}"),
        }
    }

    /// What a composition's obligation reads, which every one of them has.
    fn composition_inputs(obligation: &Obligation) -> &CompositionInputs {
        match &obligation.inputs {
            ObligationInputs::Composition(inputs) => inputs,
            ObligationInputs::Inductive(_)
            | ObligationInputs::Invariant(_)
            | ObligationInputs::Property(_)
            | ObligationInputs::View(_)
            | ObligationInputs::Graph(_) => {
                panic!("{} is of no composition", obligation.name)
            }
        }
    }

    /// The obligation of `manifest` named `name`.
    fn named<'m>(manifest: &'m Manifest, name: &str) -> &'m Obligation {
        manifest
            .obligations
            .iter()
            .find(|obligation| obligation.name == name)
            .unwrap_or_else(|| panic!("no obligation {name} in {:?}", listing(manifest)))
    }

    /// The errors `instance` breaks the obligations schema with.
    fn schema_errors(instance: &Value) -> Vec<String> {
        let schema = schema();
        let mut found = Vec::new();
        if let Err(errors) = validator(&schema).validate(instance) {
            found.extend(errors.map(|e| e.to_string()));
        }
        found
    }

    /// docs/adr/0214, D15: the properties of the yard with the exploration
    /// that composes it state each discharge of the module of the discharges
    /// as an obligation of the properties: the post's assumption by the
    /// gate's guarantee, the gate's by the post's and by what the bell's
    /// document sends. Turns red if a discharge is left out or stated of
    /// another invariant (the loops over the assumptions and their senders in
    /// `composed_obligations`), if the statement is not the invariant under
    /// the module's specification, or if the manifest leaves its schema.
    #[test]
    fn a_composition_states_each_discharge_as_an_obligation_of_its_properties() {
        let properties = guard("guard_properties.scxml");
        let exploration = guard("guard_composed_exploration.scxml");
        let manifest = derived(&[properties.clone(), exploration.clone()]);
        let shown = properties.to_string_lossy().into_owned();
        let names: Vec<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.name.as_str())
            .collect();
        let expected: Vec<String> = [
            "post.POST-ENV-1:gate",
            "gate.GATE-ENV-1:post",
            "gate.GATE-ENV-1:bell",
        ]
        .iter()
        .map(|tail| format!("composition:{shown}:/scxml:{tail}"))
        .collect();
        assert_eq!(names, expected);
        let statements: Vec<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.statement.as_str())
            .collect();
        assert_eq!(
            statements,
            [
                "DischargeSpec => []Discharge1x2",
                "DischargeSpec => []Discharge2x1",
                "DischargeSpec => []Silent2x3",
            ]
        );
        for obligation in &manifest.obligations {
            assert_eq!(obligation.kind, COMPOSITION);
            assert_eq!(obligation.document, shown);
            assert_eq!(obligation.dischargers, ["tlc"]);
            assert!(obligation.why.is_none());
            assert_eq!(composition_inputs(obligation).documents.len(), 2);
        }
        // The gate's contract is read by both of its discharges, first.
        let by_post = composition_inputs(&manifest.obligations[1]);
        let by_bell = composition_inputs(&manifest.obligations[2]);
        assert_eq!(by_post.documents[0], by_bell.documents[0]);
        assert_ne!(by_post.documents[1], by_bell.documents[1]);
        let keys: std::collections::BTreeSet<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.key.as_str())
            .collect();
        assert_eq!(keys.len(), 3, "two obligations share a key");

        assert_eq!(manifest.documents.len(), 2);
        let record = manifest.documents[0]
            .composition
            .as_ref()
            .expect("the properties are stated of their composition");
        assert_eq!(record.module, "guard_propertiesDischarge");
        assert_eq!(record.exploration, exploration.to_string_lossy());
        assert!(manifest.documents[1].composition.is_none());
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        let found = schema_errors(&instance);
        assert!(found.is_empty(), "{found:?}");
    }

    /// docs/adr/0214, D15: a discharge that can stand by nothing, here by a
    /// machine that binds the gate and is no member of the exploration, is
    /// listed with the statement `FALSE` and why, so a manifest never reads
    /// as if it could be discharged. Turns red if such a discharge is left
    /// out, or given a statement a discharger could show.
    #[test]
    fn a_discharge_that_stands_by_nothing_is_false_and_says_why() {
        let properties = guard("guard_properties.scxml");
        let manifest = derived(&[
            properties.clone(),
            guard("guard_composed_pair_exploration.scxml"),
        ]);
        let shown = properties.to_string_lossy().into_owned();
        let bell = named(
            &manifest,
            &format!("composition:{shown}:/scxml:gate.GATE-ENV-1:bell"),
        );
        assert_eq!(bell.statement, UNSTATED);
        let why = bell.why.as_deref().expect("why it stands by nothing");
        assert!(why.contains("is no member the exploration names"), "{why}");
        assert_eq!(composition_inputs(bell).documents.len(), 1);
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        let found = schema_errors(&instance);
        assert!(found.is_empty(), "{found:?}");
    }

    /// docs/adr/0214, D15: an obligation of a composition is keyed by what
    /// carries the events between its machines. With the post's binding for
    /// the gate promising the order it sends in, the module of the discharges
    /// is as it was and the key of the gate's assumption by the post moves,
    /// while the post's by the gate, over a binding that did not change,
    /// stays. Turns red if the binding is no input of the key.
    #[test]
    fn a_composition_obligation_is_keyed_by_the_binding_it_rests_on() {
        let dir = WorkDir::new("obligations-binding").expect("a scratch directory");
        let fixtures = guard("");
        for entry in std::fs::read_dir(&fixtures).expect("the fixtures") {
            let path = entry.expect("a fixture").path();
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if name.starts_with("guard_") {
                std::fs::copy(&path, dir.path().join(name)).expect("a fixture is copied");
            }
        }
        let documents = [
            dir.path().join("guard_properties.scxml"),
            dir.path().join("guard_composed_exploration.scxml"),
        ];
        let before = derived(&documents);
        let deploy = dir.path().join("guard_deploy.yaml");
        let text = std::fs::read_to_string(&deploy).expect("the deployment");
        let bound = "        bindings:\n          \"#gate\":\n            transport: local\n";
        assert!(
            text.contains(bound),
            "the post binds the gate first in\n{text}"
        );
        let ordered = text.replacen(
            bound,
            "        bindings:\n          \"#gate\":\n            transport: local\n            ordering: required\n",
            1,
        );
        std::fs::write(&deploy, ordered).expect("the deployment is written");
        let after = derived(&documents);
        let shown = documents[0].to_string_lossy().into_owned();
        let module = |m: &Manifest| {
            m.documents[0]
                .composition
                .as_ref()
                .expect("a composition")
                .module_sha256
                .clone()
        };
        assert_eq!(module(&before), module(&after));
        let of = |m: &Manifest, tail: &str| {
            named(m, &format!("composition:{shown}:/scxml:{tail}")).clone()
        };
        let (moved, kept) = ("gate.GATE-ENV-1:post", "post.POST-ENV-1:gate");
        assert_ne!(
            composition_inputs(&of(&before, moved)).binding,
            composition_inputs(&of(&after, moved)).binding
        );
        assert_ne!(of(&before, moved).key, of(&after, moved).key);
        assert_eq!(of(&before, kept).key, of(&after, kept).key);
    }

    /// docs/adr/0214, D15 and D17: what the asker and the answerer send the
    /// reader comes by `#talk`, a route of the causal group whose view names
    /// the reader; neither binds the reader by its name. The key of the
    /// reader's assumption by each reads that group and that route. Turns
    /// red if what carries the events is read only from the sender's binding
    /// for the receiver's own name (`Member::carried_to`), which says
    /// `none` here.
    #[test]
    fn a_composition_obligation_over_a_causal_group_is_keyed_by_its_route() {
        let properties = guard("talk_properties.scxml");
        let manifest = derived(&[properties.clone(), guard("talk_composed_exploration.scxml")]);
        let shown = properties.to_string_lossy().into_owned();
        let carried = "causal group talk of asker, answerer, reader by #talk";
        for sender in ["asker", "answerer"] {
            let obligation = named(
                &manifest,
                &format!("composition:{shown}:/scxml:reader.READER-ENV-1:{sender}"),
            );
            assert_eq!(
                composition_inputs(obligation).binding,
                sha256_hex(carried.as_bytes()),
                "the binding of {sender}"
            );
        }
    }

    /// docs/adr/0214, D15: a set of documents states each discharge of a
    /// deployment once. Turns red if two explorations that compose one
    /// properties document are both taken.
    #[test]
    fn two_explorations_that_compose_one_properties_document_are_refused() {
        match derive(
            &[
                guard("guard_properties.scxml"),
                guard("guard_composed_exploration.scxml"),
                guard("guard_composed_pair_exploration.scxml"),
            ],
            no_limits(),
            document_model::Reading::default(),
        ) {
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => assert!(
                problems[0].contains("is composed by the explorations"),
                "{problems:?}"
            ),
            Err(Unread::Formal(err)) => panic!("refused otherwise: {err}"),
            Err(Unread::Document(refused)) => panic!("refused otherwise: {refused:?}"),
            Ok(manifest) => panic!("taken: {:?}", listing(&manifest)),
        }
    }

    /// docs/adr/0214, D15: an exploration that searches the product writes no
    /// composition, so the properties derive nothing with it. Turns red if a
    /// product exploration is read as one that composes.
    #[test]
    fn a_product_exploration_derives_no_obligation_of_a_composition() {
        let manifest = derived(&[
            guard("guard_properties.scxml"),
            guard("guard_exploration.scxml"),
        ]);
        assert!(manifest.obligations.is_empty(), "{:?}", listing(&manifest));
        assert!(manifest.documents[0].composition.is_none());
    }

    /// Turns red if the schema accepts an obligation of a composition the
    /// generator never writes: each case changes one field of a manifest
    /// first shown valid.
    #[test]
    fn the_obligations_schema_rejects_a_composition_the_generator_does_not_write() {
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(derived(&[
            guard("guard_properties.scxml"),
            guard("guard_composed_exploration.scxml"),
        ]))
        .expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 4] = [
            ("a composition that reads no binding", |m| {
                m["obligations"][0]["inputs"]
                    .as_object_mut()
                    .expect("inputs are an object")
                    .remove("binding");
            }),
            ("a composition Apalache takes", |m| {
                m["obligations"][0]["dischargers"] = serde_json::json!(["apalache"]);
            }),
            ("a composition's inputs under the inductive kind", |m| {
                m["obligations"][0]["kind"] = serde_json::json!("inductive");
            }),
            ("a composition's record without its module", |m| {
                m["documents"][0]["composition"]
                    .as_object_mut()
                    .expect("a composition is an object")
                    .remove("module");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// The names of the obligations of `manifest`, in its order.
    fn names_of(manifest: &Manifest) -> Vec<String> {
        manifest
            .obligations
            .iter()
            .map(|obligation| obligation.name.clone())
            .collect()
    }

    /// docs/adr/0169, D3: the gate's binding for the post declares a durable
    /// receipt, so the deployment derives the durable receipt's promise at
    /// each of its configurations, of that binding's node, and the bindings
    /// that declare nothing derive nothing. Turns red if a binding's
    /// declaration is not read (`declared`), if a run is dropped or another
    /// connector's taken, if the statement is not the configuration's, or if
    /// the manifest leaves its schema.
    #[test]
    fn a_durable_receipt_derives_the_promise_of_its_connector() {
        let deployment = guard("guard_durable_deploy.yaml");
        let manifest = derived(std::slice::from_ref(&deployment));
        let shown = deployment.to_string_lossy().into_owned();
        assert_eq!(manifest.documents[0].kind, DEPLOYMENT);
        let node = "/topology/yard/machines/gate/bindings/#post";
        let expected: Vec<String> = [
            "DurableReceipt",
            "DurableReceipt_window",
            "DurableReceipt_live",
        ]
        .iter()
        .map(|case| format!("{PROPERTY}:{shown}:{node}:DurableReceipt:{case}"))
        .collect();
        assert_eq!(names_of(&manifest), expected);
        let first = named(&manifest, &expected[0]);
        assert_eq!(
            first.statement,
            "Spec => []NoPhantom /\\ []Once /\\ []ReceiptKept /\\ []NoLoss /\\ []Bounded /\\ Refines"
        );
        assert_eq!(first.node, node);
        assert_eq!(first.dischargers, PROPERTY_DISCHARGERS);
        assert!(first.why.is_none());
        let live = named(&manifest, &expected[2]);
        assert_eq!(
            live.statement,
            "LiveSpec => Refines /\\ Delivered /\\ Settled"
        );
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        assert_eq!(schema_errors(&instance), Vec::<String>::new());
        assert!(
            listing(&manifest)[0]
                .ends_with(": 3 obligation(s) of the promises its bindings and pools name"),
            "{:?}",
            listing(&manifest)
        );
    }

    /// An order on a binding is kept by the ordering buffer, at the
    /// configurations of a durable stream where the binding declares a
    /// durable receipt as well, and of a stream that times its gaps out where
    /// it does not; the receipt then names its own connector after it.
    /// Turns red if a run is taken for a binding of the other receipt
    /// (`When::admits`), or the bindings are not in the order of their
    /// machines.
    #[test]
    fn an_order_is_kept_by_the_buffer_of_the_receipt_its_binding_declares() {
        let deployment = guard("guard_ordered_deploy.yaml");
        let manifest = derived(std::slice::from_ref(&deployment));
        let shown = deployment.to_string_lossy().into_owned();
        let of = |machine: &str, target: &str, module: &str, case: &str| {
            format!(
                "{PROPERTY}:{shown}:/topology/yard/machines/{machine}/bindings/{target}:{module}:{case}"
            )
        };
        assert_eq!(
            names_of(&manifest),
            vec![
                of("gate", "#post", "OrderingBuffer", "OrderingBuffer_durable"),
                of(
                    "gate",
                    "#post",
                    "OrderingBuffer",
                    "OrderingBuffer_live_durable"
                ),
                of("gate", "#post", "DurableReceipt", "DurableReceipt"),
                of("gate", "#post", "DurableReceipt", "DurableReceipt_window"),
                of("gate", "#post", "DurableReceipt", "DurableReceipt_live"),
                of("post", "#gate", "OrderingBuffer", "OrderingBuffer"),
                of("post", "#gate", "OrderingBuffer", "OrderingBuffer_live"),
            ]
        );
        assert_eq!(
            named(
                &manifest,
                &of("post", "#gate", "OrderingBuffer", "OrderingBuffer")
            )
            .statement,
            "Spec => []InOrder /\\ []LostUnseen /\\ []Accounted /\\ Refines"
        );
    }

    /// The asker and the answerer each bind the causal group `talk`: each
    /// binding derives the causal layer's promise, the two obligations of one
    /// configuration under one key and two names, and the reader, which
    /// binds nothing, derives none. Turns red if the key reads which binding
    /// names the connector, or a causal binding is not read.
    #[test]
    fn two_bindings_of_one_connector_share_its_keys_under_their_names() {
        let deployment = guard("talk_deploy.yaml");
        let manifest = derived(std::slice::from_ref(&deployment));
        let shown = deployment.to_string_lossy().into_owned();
        let of = |machine: &str, case: &str| {
            format!(
                "{PROPERTY}:{shown}:/topology/hall/machines/{machine}/bindings/#talk:CausalLayer:{case}"
            )
        };
        assert_eq!(
            names_of(&manifest),
            vec![
                of("answerer", "CausalLayer"),
                of("answerer", "CausalLayer_live"),
                of("asker", "CausalLayer"),
                of("asker", "CausalLayer_live"),
            ]
        );
        let key = |machine: &str, case: &str| named(&manifest, &of(machine, case)).key.clone();
        assert_eq!(key("asker", "CausalLayer"), key("answerer", "CausalLayer"));
        assert_eq!(
            key("asker", "CausalLayer_live"),
            key("answerer", "CausalLayer_live")
        );
        assert_ne!(
            key("asker", "CausalLayer"),
            key("asker", "CausalLayer_live")
        );
        assert_eq!(
            named(&manifest, &of("asker", "CausalLayer")).statement,
            "Spec => Refines"
        );
    }

    /// A deployment whose bindings declare no promise derives nothing, and
    /// is listed as a deployment. Turns red if a binding of no promise names
    /// a connector.
    #[test]
    fn a_binding_that_declares_no_promise_derives_nothing() {
        let deployment = guard("guard_deploy.yaml");
        let manifest = derived(std::slice::from_ref(&deployment));
        assert!(manifest.obligations.is_empty(), "{:?}", listing(&manifest));
        assert_eq!(manifest.documents[0].kind, DEPLOYMENT);
        assert_eq!(manifest.documents[0].source_hash.len(), 64);
        assert!(manifest.documents[0].model.is_none());
    }

    /// A deployment its parser refuses has no obligations: the refusal is
    /// the parser's, named by the deployment. Turns red if a refused
    /// deployment is listed with none.
    #[test]
    fn a_deployment_its_parser_refuses_is_refused() {
        let dir = WorkDir::new("obligations-deployment-refused").expect("a scratch directory");
        let path = dir.path().join("deploy.yaml");
        std::fs::write(&path, "version: \"9.9\"\ntopology: {}\n")
            .expect("the deployment is written");
        match derive(
            std::slice::from_ref(&path),
            no_limits(),
            document_model::Reading::default(),
        ) {
            Err(Unread::Formal(FormalError::Declaration { manifest, .. })) => {
                assert_eq!(manifest, path.to_string_lossy());
            }
            Err(Unread::Formal(other)) => panic!("refused otherwise: {other}"),
            Err(Unread::Document(refused)) => panic!("refused as a document: {refused:?}"),
            Ok(manifest) => panic!("derived {:?}", listing(&manifest)),
        }
    }

    /// The durable receipt held with a promise module of another name.
    const NO_PROMISE: Connector = Connector {
        promise_text: "---- MODULE OtherService ----\n====\n",
        ..requires::DURABLE_RECEIPT
    };

    /// The table with the row of a binding alone, whose durable receipt is
    /// [`NO_PROMISE`].
    const UNHELD: [Row; 1] = [Row {
        derived: requires::Derived::Binding(&[requires::Declared {
            key: "receipt",
            value: "durable",
            connector: &NO_PROMISE,
        }]),
        ..requires::ROWS[10]
    }];

    /// What the deployment `name` of the fixture derives over the table
    /// `rows`: the problems it is refused with, or the test fails.
    fn refused_over(name: &str, rows: &[Row]) -> Vec<String> {
        let deployment = guard(name);
        let shown = deployment.to_string_lossy().into_owned();
        let tools = [("apalache", "a"), ("tlc", "t"), ("java", "j")];
        match deployment_obligations(&deployment, &shown, &"0".repeat(64), rows, &tools) {
            Err(Unread::Formal(FormalError::Declaration { manifest, problems })) => {
                assert_eq!(manifest, shown);
                problems
            }
            Err(Unread::Formal(other)) => panic!("refused otherwise: {other}"),
            Err(Unread::Document(refused)) => panic!("refused as a document: {refused:?}"),
            Ok(obligations) => panic!("derived {} obligation(s)", obligations.len()),
        }
    }

    /// docs/adr/0169, D3: a binding whose declaration names a promise no row
    /// of the table holds is refused, naming the binding and the
    /// declaration, rather than deriving nothing; the same deployment
    /// derives the receipt's promise over the whole table
    /// (`a_durable_receipt_derives_the_promise_of_its_connector`). Turns red
    /// if `requires::named`'s refusal is passed over.
    #[test]
    fn a_binding_that_names_a_promise_no_row_holds_is_refused() {
        assert_eq!(
            refused_over("guard_durable_deploy.yaml", &requires::ROWS[..10]),
            [
                "/topology/yard/machines/gate/bindings/#post declares `receipt: durable`, which \
                 names a promise no row of the table of docs/adr/0169, D3, holds"
            ]
        );
    }

    /// docs/adr/0169, D3: a connector whose promise module the generator
    /// does not hold under the name it gives derives no obligation over it:
    /// the deployment is refused, naming the binding. Turns red if
    /// `requires::kept`'s refusal is passed over.
    #[test]
    fn a_binding_whose_promise_module_is_not_held_is_refused() {
        assert_eq!(
            refused_over("guard_durable_deploy.yaml", &UNHELD),
            [
                "/topology/yard/machines/gate/bindings/#post: the connector DurableReceipt names \
                 the promise ReceiptService, whose module the generator does not hold"
            ]
        );
    }

    /// docs/adr/0169, D3, the row of a lease or a fence: each machine of the
    /// shelf keeps its sessions under its key's lease (`sessions:`), so each
    /// derives that the pool's write refines the checkpoint service, at every
    /// run of it, of the node of its `sessions:`, keyed by every module the
    /// runs read; the tally's binding declares nothing and derives nothing.
    /// Turns red if a keyed pool is not read, a run is dropped, or a module
    /// the runs read leaves the inputs.
    #[test]
    fn a_keyed_pool_derives_the_promise_of_the_write_under_its_lease() {
        let deployment = guard("shelf_deploy.yaml");
        let manifest = derived(std::slice::from_ref(&deployment));
        let shown = deployment.to_string_lossy().into_owned();
        let of = |machine: &str, case: &str| {
            format!(
                "{PROPERTY}:{shown}:/topology/store/machines/{machine}/sessions:CheckpointWrite:{case}"
            )
        };
        let cases = [
            "CheckpointWrite",
            "CheckpointWrite_two_requests",
            "CheckpointWrite_live",
        ];
        let mut expected = Vec::new();
        for machine in ["stock", "tally"] {
            for case in cases {
                expected.push(of(machine, case));
            }
        }
        assert_eq!(names_of(&manifest), expected);
        let first = named(&manifest, &expected[0]);
        assert_eq!(
            first.statement,
            "Spec => []AtMostOnce /\\ []Answered /\\ []AppendOnce /\\ []NothingLost /\\ Refines \
             /\\ TakenWhenDue"
        );
        assert_eq!(first.node, "/topology/store/machines/stock/sessions");
        match &first.inputs {
            ObligationInputs::Property(inputs) => assert_eq!(
                inputs.reads.keys().copied().collect::<Vec<_>>(),
                [
                    "AtMostOnceService",
                    "EventJournal",
                    "Iteration",
                    "JournalService",
                    "OpenInstances"
                ]
            ),
            ObligationInputs::Inductive(_)
            | ObligationInputs::Invariant(_)
            | ObligationInputs::Composition(_)
            | ObligationInputs::View(_)
            | ObligationInputs::Graph(_) => {
                panic!("{} is of no property", first.name)
            }
        }
        assert_eq!(
            first.key,
            named(&manifest, &of("tally", "CheckpointWrite")).key,
            "two pools of one connector share its keys"
        );
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        assert_eq!(schema_errors(&instance), Vec::<String>::new());
        assert!(
            listing(&manifest)[0]
                .ends_with(": 6 obligation(s) of the promises its bindings and pools name"),
            "{:?}",
            listing(&manifest)
        );
    }

    /// The pool's write held with none of the modules its runs read beside
    /// its own two.
    const NO_READS: Connector = Connector {
        reads: &[],
        ..requires::CHECKPOINT_WRITE
    };

    /// The table with the row of a lease alone, whose write is [`NO_READS`].
    const UNREAD: [Row; 1] = [Row {
        derived: requires::Derived::Pool(&NO_READS),
        ..requires::ROWS[9]
    }];

    /// docs/adr/0169, D3: a keyed pool over a table with no row of a lease
    /// is refused, naming the machine, rather than deriving nothing. Turns
    /// red if `requires::pooled`'s refusal is passed over.
    #[test]
    fn a_pool_whose_promise_no_row_holds_is_refused() {
        assert_eq!(
            refused_over("shelf_deploy.yaml", &requires::ROWS[..9]),
            [
                "/topology/store/machines/stock declares `sessions:`, which names a promise no \
                 row of the table of docs/adr/0169, D3, holds"
            ]
        );
    }

    /// docs/adr/0169, D3: the runs of the pool's write read EventJournal.tla,
    /// which reads Apalache's standard module through `Iteration`, given to
    /// TLC from the pinned Apalache, so the key of each of its obligations
    /// moves with that pin; the durable receipt's runs read no module of
    /// Apalache's, so its keys do not. Turns red if a property's key leaves out the pinned Apalache
    /// where its runs read its modules, or takes it in where they do not.
    #[test]
    fn a_property_whose_runs_read_apalaches_modules_is_keyed_by_its_pin() {
        let keys = |name: &str, apalache: &str| -> Vec<String> {
            let deployment = guard(name);
            let shown = deployment.to_string_lossy().into_owned();
            let tools = [("apalache", apalache), ("tlc", "t"), ("java", "j")];
            deployment_obligations(
                &deployment,
                &shown,
                &"0".repeat(64),
                &requires::ROWS,
                &tools,
            )
            .unwrap_or_else(|_| panic!("{name} derives its obligations"))
            .into_iter()
            .map(|obligation| obligation.key)
            .collect()
        };
        let (pooled, pooled_again) = (
            keys("shelf_deploy.yaml", "a"),
            keys("shelf_deploy.yaml", "b"),
        );
        assert_eq!(pooled.len(), 6);
        assert!(
            pooled
                .iter()
                .zip(&pooled_again)
                .all(|(one, other)| one != other),
            "{pooled:?}"
        );
        let durable = keys("guard_durable_deploy.yaml", "a");
        assert!(!durable.is_empty());
        assert_eq!(durable, keys("guard_durable_deploy.yaml", "b"));
    }

    /// docs/adr/0169, D3: a pool's write whose runs read a module the
    /// generator does not hold derives no obligation: the deployment is
    /// refused, naming the node of the pool. Turns red if
    /// `requires::kept`'s refusal is passed over for a pool.
    #[test]
    fn a_pool_whose_write_reads_a_module_not_held_is_refused() {
        assert_eq!(
            refused_over("shelf_deploy.yaml", &UNREAD),
            [
                "/topology/store/machines/stock/sessions: the connector CheckpointWrite reads the \
                 module OpenInstances, which the generator does not hold"
            ]
        );
    }

    /// Turns red if the schema accepts an obligation of a property the
    /// generator never writes: each case changes one field of a manifest
    /// first shown valid.
    #[test]
    fn the_obligations_schema_rejects_a_property_the_generator_does_not_write() {
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(derived(&[guard("guard_durable_deploy.yaml")]))
            .expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 4] = [
            ("a property with a why", |m| {
                m["obligations"][0]["why"] = serde_json::json!("hoped");
            }),
            ("a property Apalache takes", |m| {
                m["obligations"][0]["dischargers"] = serde_json::json!(["apalache"]);
            }),
            ("a property's inputs without the configuration", |m| {
                m["obligations"][0]["inputs"]
                    .as_object_mut()
                    .expect("the inputs are an object")
                    .remove("config");
            }),
            ("a property's inputs under the inductive kind", |m| {
                m["obligations"][0]["kind"] = serde_json::json!("inductive");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// docs/adr/0115, D16: each invariant a properties document states is an
    /// obligation of its own kind under each exploration of its machine the
    /// set holds, stated as the properties module states it, discharged by
    /// TLC, and keyed apart from every other; a document that states an
    /// invariant in a set with no exploration of its machine is refused, and
    /// one that states none derives nothing. Turns red if an invariant is
    /// left out of the manifest, named or stated otherwise, given another
    /// discharger, keyed alike with another, or passed over where no
    /// exploration states it.
    #[test]
    fn an_invariant_is_an_obligation_of_its_machine() {
        let properties = guard("published_values_invariant_properties.scxml");
        let exploration = guard("published_values_exploration.scxml");
        let manifest = match derive(
            &[properties.clone(), exploration.clone()],
            no_limits(),
            document_model::Reading::default(),
        ) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("refused: {err}"),
        };
        let shown = properties.to_string_lossy().into_owned();
        let case = exploration.to_string_lossy().into_owned();
        let named: Vec<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.name.as_str())
            .collect();
        assert_eq!(
            named,
            [
                format!("invariant:{shown}:/scxml:takes_counted:{case}"),
                format!("invariant:{shown}:/scxml:taken_where_held:{case}"),
            ]
        );
        for obligation in &manifest.obligations {
            assert_eq!(obligation.kind, INVARIANT);
            assert_eq!(obligation.dischargers, ["tlc"]);
            assert_eq!(obligation.document, shown);
        }
        assert!(
            manifest.obligations[0]
                .statement
                .starts_with("Invariant1 == obs.made => ("),
            "{}",
            manifest.obligations[0].statement
        );
        assert!(manifest.obligations[0].statement.contains("obs.data.takes"));
        assert_ne!(manifest.obligations[0].key, manifest.obligations[1].key);
        let kinds: Vec<&str> = manifest.documents.iter().map(|d| d.kind).collect();
        assert_eq!(kinds, ["properties", "exploration"]);
        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        let found: Vec<String> = match validator(&schema()).validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");

        match derive(
            std::slice::from_ref(&properties),
            no_limits(),
            document_model::Reading::default(),
        ) {
            Err(Unread::Formal(FormalError::Declaration { problems, .. })) => assert_eq!(
                problems,
                [
                    "states an invariant (docs/adr/0115, D16), and the documents given hold no \
                     exploration of its machine, which its obligations are stated under"
                ]
            ),
            other => panic!(
                "expected formal/declaration, got {:?}",
                other.map(|m| m.obligations)
            ),
        }

        let guaranteeing = match derive(
            &[guard("published_values_text_properties.scxml"), exploration],
            no_limits(),
            document_model::Reading::default(),
        ) {
            Ok(manifest) => manifest,
            Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("refused: {err}"),
        };
        assert!(guaranteeing.obligations.is_empty());
    }

    /// docs/adr/0115, D16: an invariant's key is of what the runs of the
    /// properties judge that decide it read (`verdicts::reads`): each module
    /// they are staged with, the configurations they are given, of which the
    /// run that checks it alone checks the invariant, and each pinned archive
    /// they run on, Apalache's among them while a module they read extends
    /// one of Apalache's standard modules, as the semantics' values do. Turns
    /// red if `judged_with` leaves the pinned Apalache out of a run that reads
    /// it or keeps it for one that reads none, if `verdicts::reads` leaves out
    /// a module of the machine or the properties module, or if
    /// `verdicts::invariant_configs` gives no run that checks the invariant.
    #[test]
    fn an_invariants_key_takes_each_archive_its_run_reads() {
        let documents = match properties::read(
            &guard("published_values_invariant_properties.scxml"),
            &guard("published_values_exploration.scxml"),
            document_model::Reading::default(),
        ) {
            Ok(documents) => documents,
            Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
            Err(Unread::Formal(err)) => panic!("refused: {err}"),
        };
        let written = properties::write(&documents).expect("the properties are written");
        let reads = verdicts::reads(&written);
        assert!(
            reads.apalache,
            "Values.tla extends Apalache's Variants, and every run reads it"
        );
        let tools = [("apalache", "a"), ("tlc", "t"), ("java", "j")];
        assert_eq!(judged_with(&tools, &reads), tools);
        let none = verdicts::Reads {
            modules: Vec::new(),
            apalache: false,
        };
        assert_eq!(judged_with(&tools, &none), [("tlc", "t"), ("java", "j")]);
        let named: Vec<&str> = reads
            .modules
            .iter()
            .map(|(module, _)| module.as_str())
            .collect();
        for module in [
            written.module.clone(),
            written.machine.module.clone(),
            written.machine.flat_module(),
            written.machine.assumptions_module(),
        ] {
            assert!(named.contains(&module.as_str()), "{module} in {named:?}");
        }
        let invariant = &written.invariants[0];
        let configs = verdicts::invariant_configs(&written, &invariant.operator);
        let checked = format!("INVARIANTS\n    {}\n", invariant.operator);
        assert!(
            configs
                .iter()
                .any(|(name, text)| *name == "config" && text.contains(&checked)),
            "{configs:?}"
        );
    }

    /// docs/adr/0115, D16; docs/adr/0156, D6: an invariant's key is of each
    /// module of the promise its runs are staged with, so a promise rewritten
    /// moves the key of an invariant judged beside its refinement. Turns red
    /// if the key leaves the promise's modules out (`verdicts::reads`).
    #[test]
    fn an_invariants_key_moves_with_the_promise_its_run_stages() {
        let dir = WorkDir::new("obligations-invariant-promise").expect("a scratch directory");
        for name in [
            "published_values.scxml",
            "published_values_mode.scxml",
            "published_values_slot.scxml",
            "published_values_exploration.scxml",
            "HeldService.tla",
        ] {
            std::fs::copy(guard(name), dir.path().join(name)).expect("the fixture is copied");
        }
        let refines = std::fs::read_to_string(guard("published_values_refines_properties.scxml"))
            .expect("the refinement is read");
        let properties = dir.path().join("published_values_refines_properties.scxml");
        std::fs::write(
            &properties,
            refines.replace(
                "</scxml>",
                "  <sce:invariant id=\"takes_counted\" cond=\"takes === slot.number\"/>\n</scxml>",
            ),
        )
        .expect("the properties are written");
        let exploration = dir.path().join("published_values_exploration.scxml");
        let keys = || -> Vec<String> {
            match derive(
                &[properties.clone(), exploration.clone()],
                no_limits(),
                document_model::Reading::default(),
            ) {
                Ok(manifest) => manifest.obligations.into_iter().map(|o| o.key).collect(),
                Err(Unread::Document(refused)) => panic!("refused: {refused:?}"),
                Err(Unread::Formal(err)) => panic!("refused: {err}"),
            }
        };
        let before = keys();
        assert_eq!(before.len(), 1, "one invariant under one exploration");
        let promise = dir.path().join("HeldService.tla");
        let text = std::fs::read_to_string(&promise).expect("the promise is read");
        assert!(text.contains("Next == Take \\/ Give"), "{text}");
        std::fs::write(
            &promise,
            text.replace("Next == Take \\/ Give", "Next == Give \\/ Take"),
        )
        .expect("the promise is rewritten");
        assert_ne!(keys(), before, "a key is of the promise its run stages");
    }

    /// A `sce-static` statechart whose handler of `error.execution` counts
    /// by `count`, read as `formal obligations` reads it.
    fn counting(count: &str) -> SCXMLModel {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="m">
  <datamodel>
    <data id="count" sce:type="uint8" expr="0"/>
    <data id="errors" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="tick">
      <assign location="count" expr="count + 1"/>
    </transition>
    <transition event="error.execution">
      <assign location="errors" expr="{count}"/>
    </transition>
  </state>
</scxml>"#
        );
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(&text, "m")
            .expect("parses");
        crate::analyzer::analyze(&mut model, "m.scxml");
        model
    }

    /// Turns red if a statechart's state bound reads a loop as anything but
    /// unbounded, a proven depth as anything but proven, or a construct the
    /// bound does not count as bounded: each verdict and its line
    /// (`StateBound::of`, `StateBound::line`).
    #[test]
    fn a_statechart_carries_the_bound_of_its_state() {
        let looping = StateBound::of(&counting("errors + 1"));
        assert_eq!(looping.verdict, UNBOUNDED, "{looping:?}");
        assert_eq!(looping.cause, Some(LOOP));
        assert!(looping.line().contains("obligation/state-unbounded"));

        let proven = StateBound::of(&counting("saturatingAdd(errors, 1)"));
        assert_eq!(proven.verdict, PROVEN, "{proven:?}");
        assert!(proven.depth.is_some());
        assert!(proven.reason.is_none());
        assert!(proven.line().starts_with("  bounded (ADR 0169 D2.4)"));

        let mut scripted = counting("saturatingAdd(errors, 1)");
        scripted.datamodel = crate::model::Datamodel::EcmaScript;
        scripted.needs_script_engine = true;
        let unjudged = StateBound::of(&scripted);
        assert_eq!(unjudged.verdict, NOT_JUDGED, "{unjudged:?}");
        assert_eq!(unjudged.cause, Some("script-engine"));
        assert!(unjudged
            .line()
            .starts_with("  not judged: bounded (ADR 0169 D2.4), script-engine: "));
    }

    /// Turns red if the schema's causes of a state bound and the ones the
    /// generator writes part: every cause the bound of the internal queue
    /// names, a loop and a refused lowering, and no other.
    #[test]
    fn the_schema_names_every_cause_of_a_state_bound() {
        let schema = schema();
        let listed: std::collections::BTreeSet<&str> = schema["properties"]["documents"]["items"]
            ["properties"]["state_bound"]["properties"]["cause"]["enum"]
            .as_array()
            .expect("the causes are an enumeration")
            .iter()
            .map(|cause| cause.as_str().expect("a cause is a text"))
            .collect();
        let written: std::collections::BTreeSet<&str> = crate::internal_queue_bound::Uncounted::ALL
            .iter()
            .map(|cause| cause.name())
            .chain([LOOP, LOWERING_REFUSED])
            .collect();
        assert_eq!(listed, written);
    }

    /// Turns red if a statechart is listed without its state bound, or a
    /// document of another kind with one.
    #[test]
    fn a_manifest_lists_a_statecharts_state_bound() {
        let dir = WorkDir::new("obligations-state").expect("a scratch directory");
        let manifest = lamp(&dir, no_limits());
        let bound = manifest.documents[0]
            .state_bound
            .as_ref()
            .expect("a statechart has a state bound");
        assert!(listing(&manifest).contains(&bound.line()));
    }

    /// docs/adr/0151, D7 and D10; docs/adr/0169, D3: the desk holds a view
    /// with a viewer in `desk`, which filters the projects it binds, and its
    /// properties document states DESK-1 of that view and DESK-2 of the
    /// machine. The statement of the view is one obligation of the `<data>`
    /// that holds it, and the statement of the machine one of the machine's
    /// root, each stated on the desk's self-composed model under its own
    /// specification and read by the properties document's digest. The model
    /// is named by the document's `name`, `view_desk`, as a derived model is
    /// (`docs/formal` holds one written under the name `ViewDesk`). Turns red
    /// if `statement_obligations` drops a statement, takes one of the machine
    /// as one of the view, states it under another specification, or leaves
    /// out the properties document's digest, or if the manifest leaves its
    /// schema.
    #[test]
    fn a_view_statement_is_an_obligation_of_the_data_that_holds_the_view() {
        let desk = guard("view_desk.scxml");
        let properties = guard("view_desk_properties.scxml");
        let manifest = derived(&[desk.clone(), properties]);
        let shown = desk.to_string_lossy().into_owned();
        let views: Vec<&Obligation> = manifest
            .obligations
            .iter()
            .filter(|obligation| obligation.kind == PROPERTY)
            .collect();
        let names: Vec<&str> = views.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                format!("property:{shown}:/scxml/datamodel/desk:view_deskSelfComposed:DESK-1"),
                format!("property:{shown}:/scxml:view_deskSelfComposed:DESK-2"),
            ],
            "{:?}",
            listing(&manifest)
        );
        let machine = views[1];
        assert_eq!(machine.node, ROOT_NODE);
        assert_eq!(
            machine.statement,
            "MachineSpec => []MachineNoninterference /\\ []SelfComposedNoOverflow"
        );
        let view = views[0];
        assert_eq!(view.document, shown);
        assert_eq!(view.node, "/scxml/datamodel/desk");
        assert_eq!(
            view.statement,
            "ViewSpec_desk => []ViewNoninterference_desk /\\ []SelfComposedNoOverflow"
        );
        assert_eq!(view.dischargers, PROPERTY_DISCHARGERS);
        let ObligationInputs::View(inputs) = &view.inputs else {
            panic!("{} reads no view's inputs", view.name)
        };
        assert_eq!(inputs.document, manifest.documents[0].source_hash);
        assert_eq!(inputs.properties, manifest.documents[1].source_hash);
        assert_eq!(manifest.documents[1].kind, "properties");
        assert_ne!(inputs.model, inputs.view);
        let ObligationInputs::View(of_machine) = &machine.inputs else {
            panic!("{} reads no view's inputs", machine.name)
        };
        assert_eq!(of_machine.model, inputs.model, "one self-composed model");
        assert_eq!(of_machine.properties, inputs.properties);
        assert_ne!(machine.key, view.key);
        assert!(
            listing(&manifest).iter().any(|line| line
                == &format!(
                    "{shown}: 2 obligation(s) of the statements of two runs of the views it \
                     holds and of the machine, on its self-composed model"
                )),
            "{:?}",
            listing(&manifest)
        );
        let value = serde_json::to_value(&manifest).expect("the manifest is JSON");
        assert_eq!(schema_errors(&value), Vec::<String>::new());
    }

    /// Turns red if the schema accepts the inputs of a view's statement the
    /// generator never writes: each case changes one field of a manifest
    /// first shown valid.
    #[test]
    fn the_obligations_schema_rejects_a_view_statement_the_generator_does_not_write() {
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(derived(&[
            guard("view_desk.scxml"),
            guard("view_desk_properties.scxml"),
        ]))
        .expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let at = valid["obligations"]
            .as_array()
            .expect("the obligations")
            .iter()
            .position(|obligation| obligation["kind"] == PROPERTY)
            .expect("the statement of the view");
        let cases: [Mutation; 3] = [
            (
                "a view's inputs without the properties document",
                |inputs| {
                    inputs
                        .as_object_mut()
                        .expect("the inputs are an object")
                        .remove("properties");
                },
            ),
            ("a view's inputs with a configuration", |inputs| {
                inputs["config"] = inputs["model"].clone();
            }),
            ("a view's inputs with a model that is no digest", |inputs| {
                inputs["model"] = serde_json::json!("view_deskSelfComposed");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed["obligations"][at]["inputs"]);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// Turns red if a tensor graph is listed with no obligation, if an
    /// operator's `well-formed` one or the `total` one of an operator that
    /// states a `REQUIRE` is left out, if one is named, discharged or read
    /// other than docs/adr/0177's order step 6 writes, or if the manifest
    /// leaves its schema.
    #[test]
    fn a_tensor_graph_lists_the_obligations_of_its_operators() {
        let path = mlp_path();
        let shown = path.to_string_lossy().into_owned();
        let manifest = graph_manifest(path);
        assert_eq!(manifest.documents.len(), 1);
        assert_eq!(manifest.documents[0].kind, "tensor-graph");
        assert!(manifest.documents[0].model.is_none());
        let source_hash = manifest.documents[0].source_hash.clone();
        assert_eq!(source_hash.len(), 64);
        // Twenty operators, each well-formed, and the seven that state a
        // REQUIRE total: the MATMUL, two ADDs, two RESCALEs, the CLAMP and
        // the ARGMAX.
        assert_eq!(manifest.obligations.len(), 27);
        let of_kind = |kind: &str| {
            manifest
                .obligations
                .iter()
                .filter(|o| o.kind == kind)
                .count()
        };
        assert_eq!(of_kind("well-formed"), 20);
        assert_eq!(of_kind("total"), 7);
        let first = &manifest.obligations[0];
        assert_eq!(first.node, "/scxml/sce:op[@output='w1']");
        assert_eq!(
            first.name,
            format!("well-formed:{shown}:/scxml/sce:op[@output='w1']")
        );
        let matmul: Vec<&Obligation> = manifest
            .obligations
            .iter()
            .filter(|o| o.node == "/scxml/sce:op[@output='h1']")
            .collect();
        let kinds: Vec<&str> = matmul.iter().map(|o| o.kind).collect();
        assert_eq!(
            kinds,
            ["well-formed", "total"],
            "an operator's well-formedness comes first"
        );
        assert_eq!(matmul[0].dischargers, ["operator-check"]);
        assert_eq!(matmul[1].dischargers, ["interval-analysis"]);
        for obligation in &manifest.obligations {
            match &obligation.inputs {
                ObligationInputs::Graph(inputs) => {
                    assert_eq!(inputs.document, source_hash);
                    assert_eq!(inputs.generator, WRITER);
                }
                _ => panic!("{} reads no graph's inputs", obligation.name),
            }
        }
        let distinct: std::collections::BTreeSet<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.key.as_str())
            .collect();
        assert_eq!(distinct.len(), 27, "two obligations share a key");
        let names: std::collections::BTreeSet<&str> = manifest
            .obligations
            .iter()
            .map(|o| o.name.as_str())
            .collect();
        assert_eq!(names.len(), 27, "two obligations share a name");

        let instance = serde_json::to_value(&manifest).expect("the manifest is JSON");
        let found: Vec<String> = match validator(&schema()).validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");

        let lines = listing(&manifest);
        assert_eq!(
            lines[0],
            format!(
                "{shown}: 27 obligation(s) of its 20 operator(s), each discharged as the document is read"
            )
        );
        assert!(lines.contains(&format!(
            "  total:{shown}:/scxml/sce:op[@output='h1']: no REQUIRE of MATMUL fails for an input of the graph's domain"
        )));
    }

    /// Turns red if the schema takes an obligation of a tensor graph that the
    /// generator never writes: each case changes one field of a graph's
    /// manifest first shown valid.
    #[test]
    fn the_obligations_schema_rejects_a_graphs_obligation_the_generator_does_not_write() {
        let schema = schema();
        let held = validator(&schema);
        let valid = serde_json::to_value(graph_manifest(mlp_path())).expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        assert_eq!(valid["obligations"][0]["kind"], "well-formed");
        assert_eq!(valid["obligations"][12]["kind"], "total");
        let cases: [Mutation; 5] = [
            ("a well-formed obligation a model checker takes", |m| {
                m["obligations"][0]["dischargers"] = serde_json::json!(["tlc"]);
            }),
            (
                "a well-formed obligation the interval analysis takes",
                |m| {
                    m["obligations"][0]["dischargers"] = serde_json::json!(["interval-analysis"]);
                },
            ),
            ("a total obligation the operator check takes", |m| {
                m["obligations"][12]["dischargers"] = serde_json::json!(["operator-check"]);
            }),
            ("a graph's obligation that reads a flat module", |m| {
                m["obligations"][0]["inputs"]["model"] = serde_json::json!("0".repeat(64));
            }),
            ("a graph's obligation that names no generator", |m| {
                m["obligations"][0]["inputs"]
                    .as_object_mut()
                    .expect("the inputs are an object")
                    .remove("generator");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
        }
    }

    /// Turns red if a tensor graph that its check refuses is listed, its
    /// obligations taken as discharged, rather than refused with the
    /// check's own diagnostic (the `tensor_graph::check` call in
    /// `graph_obligations`).
    #[test]
    fn a_tensor_graph_its_check_refuses_lists_nothing() {
        let dir = WorkDir::new("obligations-graph-refused").expect("a scratch directory");
        let path = dir.path().join("overflow.scxml");
        std::fs::write(&path, OVERFLOW).expect("the graph is written");
        match derive(&[path], no_limits(), document_model::Reading::default()) {
            Err(Unread::Document(refused)) => assert!(
                matches!(
                    refused.error,
                    crate::forge::error::ForgeError::Validation(ref v)
                        if matches!(
                            **v,
                            crate::forge::error::ValidationError::TensorGraphUnpredictableReachable { .. }
                        )
                ),
                "{refused:?}"
            ),
            Err(Unread::Formal(err)) => panic!("refused as no graph: {err}"),
            Ok(manifest) => panic!("listed: {:?}", manifest.obligations),
        }
    }

    /// Turns red if a step's statement drops a parameter's range or the
    /// premise of the types.
    #[test]
    fn a_step_quantifies_each_parameter_over_its_range() {
        let due = Action {
            name: "Due".to_string(),
            params: vec![Param {
                name: "i".to_string(),
                set: "1..DelayedCapacity".to_string(),
            }],
        };
        assert_eq!(
            step_statement(Some("AnyState"), &due, "QueueBound"),
            "\\A i \\in 1..DelayedCapacity : AnyState /\\ Inv /\\ Due(i) => QueueBound'"
        );
        let stop = Action {
            name: "Stop".to_string(),
            params: Vec::new(),
        };
        assert_eq!(
            step_statement(None, &stop, "NoOverflow"),
            "Inv /\\ Stop => NoOverflow'"
        );
    }
}
