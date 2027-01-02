// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A pseudocode rendering of a forge document — the surface a
//! specification author reviews instead of the XML.
//!
//! ```text
//!   algorithm crc16(data: bytes, seed: uint16) -> uint16
//!     const POLY: uint16 = 0x1021
//!     var crc: uint16 = seed
//!     foreach b in data:
//!       crc = crc ^ b
//!     return crc
//! ```
//!
//! # Why this is not the review table
//!
//! [`crate::forge::review_table`] already renders a non-statechart kind
//! for a human, and this module does not replace it. That one is a
//! *projection*: one row per requirement-bearing node, sorted so that
//! behaviour nobody required collects into a `(none)` block. A
//! projection answers "what does this document claim" and is
//! deliberately not invertible.
//!
//! This one answers a different question — *does this document say what
//! the specification says* — and to answer it the rendering must be
//! **total**: every field of the model reaches the output, so that a
//! reader who approves the pseudocode has approved the document and not
//! a summary of it.
//!
//! # ⚠ Totality is the contract, and it is why a kind is refused
//!
//! A renderer that silently omits a field produces a text that reads
//! perfectly well and is not the document. The reviewer signs it, and
//! the generated code carries something they never saw. That failure is
//! worse than having no review surface at all, because it converts an
//! unreviewed document into a signed one.
//!
//! So a kind is either rendered in full or refused by name
//! ([`Unsupported`]) — never rendered partially. The `match` in
//! [`render`] lists every kind on its own line rather than collapsing
//! the remainder behind `_`, so a kind added to
//! [`ForgeDocument`] stops the build
//! until somebody decides which of the two it is. That is the same
//! discipline [`crate::forge::requirement_nodes`] states for itself.
//!
//! # Determinism
//!
//! The output is a pure function of the model: no clock, no path, no
//! environment, and no hash-ordered container. Two runs of one build on
//! one document write the same bytes, which is what makes a round-trip
//! comparison an instrument rather than a coincidence. The same contract
//! `docs/SCE_CODEGEN_DETERMINISM.md` states for codegen applies here,
//! minus the two pinned inputs — this renderer prints neither a stamp
//! nor a provenance path, so it has nothing to pin.
//!
//! # Opaque text
//!
//! Identifiers and expressions are opaque by contract: an id may be any
//! run of non-whitespace and an expression any string the datamodel
//! language accepts, including one carrying a newline written as
//! `&#10;`. A newline reaching the output would end a line that the
//! grammar says continues, so every author-supplied string passes
//! through [`crate::comment_text::encode`] — the encoder the generated
//! comments already use, whose [`crate::comment_text::decode`] is its
//! exact inverse. Sharing it rather than writing a second escape
//! grammar is what lets one decoder serve both surfaces.
//!
//! # Deployment is not the document
//!
//! A mesh deployment changes what a `<send>` does without changing the
//! document that wrote it: the same `<send target="#motor"/>` becomes a
//! same-process call under one `deploy.yaml` and a SOME/IP request
//! under another. A rendering of the document alone cannot say which,
//! so a reviewer approves behaviour the deployment then decides. That
//! is the review gap, and [`render_with_deployment`] is what closes it.
//!
//! Those facts are **derived**, and the rendering says so in its syntax
//! rather than in its typography. Every derived line begins with
//! [`DEPLOYMENT_SIGIL`]:
//!
//! ```text
//!   machine brake (datamodel: null, initial: idle, binding: early)
//!     ! device ecu1
//!     state braking:
//!       on entry:
//!         send brake.activate:
//!           to #motor
//!             ! transport zenoh
//!             ! key sce/brake/motor/cmd
//! ```
//!
//! ⚠ The sigil is not a comment marker and not emphasis. It is the one
//! thing that tells the document's text apart from the deployment's,
//! and three properties rest on it:
//!
//! 1. **[`crate::forge::unpseudo::parse`] refuses any line carrying
//!    it.** A deployed rendering has no document to be read back into,
//!    because part of it came from `deploy.yaml`. The reader says so
//!    instead of quietly dropping those lines, which would let a round
//!    trip report that it had verified a text half of which it never
//!    looked at.
//! 2. **Removing every sigil line yields exactly [`render`]'s output.**
//!    A deployment adds and never alters, so a reviewer's approval of
//!    the authored half is the same approval either way.
//! 3. **No authored line can begin with it.** Every line this module
//!    writes starts with a keyword it chose, and author text reaches
//!    the output only after one — encoded, so it carries no line
//!    terminator to break out with.
//!
//! `sce-build/tests/a_deployment_annotation_is_not_the_document.rs`
//! holds all three to the corpus rather than to this comment.
//!
//! A sigil rather than a word (`derived`, `deployed`) because a word is
//! identifier-shaped: a construct spelled the same way could be added
//! to the grammar later and the two would collide in silence. `!`
//! cannot become a keyword.
//!
//! # Grammar
//!
//! Indentation is two spaces per level and carries block structure;
//! order of lines is order in the document.
//!
//! ```text
//!   machine <name> (datamodel: <d>, initial: <s>[, binding: <b>][, queue: <n>]
//!                  [, scheduler: <n>])
//!     host-handle <kind> capacity <n> [scope <k>] released <e>
//!                 [delivery-ended <e>]
//!     context <id> [cpp-type <t>] [cpp-include <i>] [kt-type <t>]
//!     data <id>[: <type>] [sce-type <t>] [capacity <n>]
//!          [max-size <name>=<n>] [direction <d>] [src <s>] [= <expr>] [content <c>]
//!       (<t> is the type grammar's spelling without its outermost bound;
//!        its one space is the `, ` inside `map<K, T>`, so it ends at the
//!        first space outside its angle brackets)
//!     (state|parallel|final) <id> [initial <s>] [initial-children <s>...]
//!       (a head clause whose value is not one word moves to its own
//!        line in the body, same keyword, value to end of line)
//!         [history <h> default <s>] [unhandled <e>...] [takes <j>...]:
//!       req <id>
//!       on entry: / on exit: / on initial:
//!         <action>...
//!       [on <event> ]-> <target> [<type>] [when <cond>] [native-guard <g>]
//!         <action>...
//!       on sample <link> event <e> [callback <c>]
//!       invoke [<id>]:
//!         id-into <loc> / <param> / req <id>
//!         type (scxml|hybrid|mesh-rpc|<other>)
//!         [autoforward] [src <s>] [namelist <n>] [finalize <t>]
//!         [srcexpr <e>] [contentexpr <e>] [candidates <p>...]
//!         [mesh-target <t>] [mesh-transport <t>]
//!         [target (src|srcexpr) <s>] [event <e>] [deadline <n>ms]
//!         [host-served] [operation <alias>.<operation>] [observes <stream>]
//!         [for <journal>]
//!         child:
//!           <the inline machine, rendered the same way>
//!       done:
//!         <param>
//!         content (expr|text|literal) <v>
//!
//!   <param> is `param <name>` carrying at most one clause inline —
//!     param <name>
//!     param <name> = <expr>
//!     param <name> from <loc>
//!     param <name>:               (when it carries both)
//!       expr <e>
//!       from <l>
//!   and `arg <name>` under `call` takes the same four shapes. A bare
//!   clause keyword is the EMPTY value; no clause is the absent one.
//!
//!   <action> is one of
//!     <location> = <expr>
//!     assign <location>:            (when it carries child content)
//!       [expr <e>] content <c>
//!     cancel [<sendid>] [expr <e>]
//!     log [<label>][: <expr>]
//!     raise <event>
//!     script <text>
//!     call <name>
//!     call <name>:
//!       arg <param>
//!     foreach <item> [index <i>] in <array>:
//!     if <cond>: / elif <cond>: / else:
//!     send <event>                       (when it carries nothing else)
//!     send [<event>]:
//!       eventexpr <e> / to <t> / to-expr <e> / type <t> / type-expr <e>
//!       after <d> / after-expr <e> / id <i> / id-into <l>
//!       namelist <n> / content <c> / content-expr <e> / answers <e>
//!       origin <e> / version <e>
//!       <param>
//!
//!   algorithm <name>(<param>: <type>, ...) [-> <type> [returns-max <n>] [may-fail]] [evaluated-at-build]
//!     ensure <cond>
//!     budget <ticks>
//!     exempt <obligation>
//!       reason <text>
//!       answers <text>
//!     const <name>: <type> = <expr>
//!     const <name>: array<<type>, <n>> = fold <var> in <a>..<b> -> <type>:
//!       <stmt>...
//!       yield <expr>
//!     var <name>: <type> [cap <n>] = <expr>
//!     <target> = <expr>
//!     append <target> <- <expr>
//!     if <cond>:
//!       <stmt>...
//!     else:
//!       <stmt>...
//!     while [max <n>] <cond>:
//!       <stmt>...
//!     foreach <item> in <source>:
//!       <stmt>...
//!     return [<expr>]
//!     call <target>
//!     call <target>:
//!       arg <expr>
//!     fields <item> in <parameter> field-type <name>:
//!       <stmt>...
//!     shape $<name>:
//!       when <pattern>:
//!         type-param <name>[: <class>...]
//!         bound-param <name> min <n>
//!         import <alias>: <kind> <src>
//!           member <name>
//!           type-arg <name>: <type>
//!           bound-arg <name>: <bound>
//!           algorithm-arg <name>: <alias>
//!         <stmt>...
//!     build <name>: <type> field-type <name>:
//!       shape $<name>:
//!         when <pattern>:
//!           <stmt>...
//!           give <expr>
//!     test <hex> -> (bool|uint|int) <literal> @line <n>
//!
//!   procedure <name> initial <state>
//!     in <id>: <type> <field-clause>...
//!     internal <id>: <type> <field-clause>...
//!     helper <name>(<type>, ...) -> <type> [returns-max <n>]
//!     state <id>:
//!       send <service>
//!       send <service>:
//!         subfunc <e> / addr <e> / payload <e> / response-max <n>
//!       [on <event> ]-> <target>[ when <cond>]
//!         <location> = <expr>
//!     final <id>:
//!       done <name> = <expr>
//!
//!   condition <name>
//!     <field>...
//!     when <expr>
//!
//!   transform <name>
//!     <field>...
//!
//!   validator <name>
//!     <field>...
//!     range <id> [min <v>] [max <v>]
//!     rate <id> max-delta <v> interval <n>ms
//!     plausibility <expr>
//!
//!   event-schema <name> event <event>
//!     <field>...
//!
//!   enum <name>: <type> [strict]
//!     variant <name> = <n> [@line <n>]
//!
//!   timer <name> period <n>us fire <event> [reset-on <e>] [cancel-on-exit <s>]
//!
//!   lookup <name>
//!     <field>          (the input, then the output)
//!     <key> -> <value> [req <id>...]
//!     miss default <v> | miss error
//!
//!   filter <name> <type> [window <n>] [alpha <f>]
//!     <field>          (the input, then the output)
//!
//!   observer <name> [domain <d>]
//!     <field>...
//!     monitor <id>:
//!       on-enter <ev> [on-leave <ev>] enter <e> [leave <e>]  (one per line)
//!
//!   interpolation <name> method <m> out-of-bounds <o>
//!     <field>...       (the inputs, then the output)
//!     axis <input> breakpoints <f>...
//!     values <f>...
//!
//!   bounded-collection <name> of <type> capacity (deploy-key <k>|const <n>)
//!       overflow <p> ordering <o> concurrency <c> [index-by <field>]
//!
//!   worker <name> link-rx <l> inbox <queue alias> [outbox <x>]
//!
//!   buffer-pool <name> slots <n> size <n> section <s> align <n>
//!       cache <p> [dma <c>]
//!     reassembly max-fragments <n> timeout <n>ms per-peer-quota <n>
//!
//!   link <name> class <c> framer <f> backpressure <p>
//!       [accept-stage-copy-rate]
//!     rx-pool <p> / tx-pool <p> / headroom <h> / stage-pool <p>
//!     stages <n> / tx-room <e> / tx-idle <e> / closed <e>
//!     instances <n> / opened <e> / refused <e> / backpressure-event <e>
//!     listener <name>
//!     inbound <event> [when <expr>]
//!     outbound <event> encode <e>
//!
//!   codec <name> endian <e> [input-length <n>] [in-place] [per-link] [encode-may-fail]
//!     admission-set <name> unknown-mandatory <refuse|read-past> reserved <refuse|read>
//!       unread-body <refuse|read-past>
//!       body <chain> <id> codec <alias> (one per body the set reads, nested)
//!     flag-input <name> width <n>
//!     build-limit <name> (one per limit the build that compiles the tree fixes)
//!     field <id>: <type> at byte <n> [bit <n>] size <bit-size>
//!       endian <e> / max-size <n> / length-field <f> / length-arith <i>
//!       max-count <n> / repeat-body <a> / tlv-body <a> / embed-body <a>
//!       entry-id <f>[.<flag>] / entry-id-except <f>.<flag> (one per flag)
//!       admit unknown-mandatory refuse mandatory-flag <carrier>.<flag>
//!       admit-reserved <carrier>.<flag> value <v> [refuse] (after admit)
//!       admit-place by-identity (after admit and admit-reserved)
//!       known <id> mandatory <true|false> repeat <last|refuse> [keep <field>]
//!         [feature <name>] [body <alias>] (one per identity, after admit)
//!       embed-length-from <f> / dma-align <n> / quantity <s> <o> <u>
//!       fixed <v>
//!       range <min>..<max> (either end left out)
//!       nonzero
//!       present-if [not] (local|input):<field>.<flag> [or ...]
//!       feature <name>
//!       flag <name> bit <n> width <n> [value <v> | fixed <v>]
//!     variant [tag-field <f>] [tag-flag <f>] [peek-byte <id>]
//!       peek-flag <name> bit <n> width <n> [value <v>]
//!       tag-except <f>.<flag> (one per flag)
//!       arm <n> [feature <name> [crosses]] -> <alias> [default]
//!       refuse mask <m> value <v> [feature <name>]
//!       default-arm <n> [feature <name> crosses] -> <alias> [default]
//!     test <hex> @line <n>
//!       <name> = (bool|uint|int|bytes|string) <literal>
//! ```
//!
//! A `<bit-size>` is `fixed <n>`, `tail`, `length-ref`, `vle <n>`,
//! `repeat (length-field <f>|until-eof|until-unmatched)`, `embed`, or
//! `tlv-chain max-depth <n> terminate <s>`.
//!
//! A codec's bound (`max-size`, `max-count`, `max-depth`, `max-values`) is
//! written `<name>=<n>` where a limit names it, as its attribute writes it,
//! and `<n>` where none does (docs/adr/0077, section 8).
//!
//! A `<field>` is `(in|out|internal) <id>: <type> <field-clause>...`,
//! the direction printed as the keyword rather than inferred from which
//! list the field came out of.
//!
//! ⚠ **One free-text value per line, and it is the last thing on it.**
//! Identifiers and expressions are opaque, so a line with two of them
//! has no unambiguous split — an expression containing the next
//! keyword decides where the line breaks. Measured over 587 documents:
//! ` = `, ` to ` and ` with ` DO occur inside authored strings here, so
//! this is the rule that keeps the grammar readable back rather than a
//! bet that no author writes those words. It is why `send` and
//! `monitor` are blocks and why `= <expr>` ends its line.
//!
//! A `<field-clause>` is any of `max-size <n>`,
//! `quantity <scale> <offset> <unit>`, `retain <scope>`, `initial <value>`,
//! `since <n>`, `optional-since <n>`, `default <text>`, `sensitivity <mark>`,
//! `valid-time from`, `lent`, `default-covers <a> <b> ...`, `= <expr>`, each
//! written only when the model carries it, always in that order. A retained
//! field carries both of the middle two (`retain nvm initial 7`); a field a
//! transform reads through `previous()` carries `initial` alone.
//!
//! ⚠ `= <expr>` comes LAST because of the rule above: it is the line's
//! one free-text value, so anything after it is unreachable to a reader.
//! The clause values before it are single words — a value that would
//! carry a space is escaped to one by `word`, whose comment says why —
//! and `default-covers` is the variadic one, so it sits at the end of
//! the word-shaped clauses where a list can run to the expression.
//!
//! A transition writes `on <event>` only when it has one and
//! `when <cond>` only when it has one, so an unconditional eventless
//! transition is the bare `-> <target>`.

use std::fmt::Write as _;

use crate::comment_text;
use crate::forge::model::MessageCatalogModel;
use crate::forge::model::{
    AbsentPlace, RelationRewrite, RewriteTerm, ViewBody, ViewGroupOutput, ViewJoinKind, ViewModel,
    ViewOrderKey, ViewOutputField, ViewQuery, ViewShape, ViewStep, ViewTableSource, ViewVisibility,
};
use crate::forge::model::{
    AlgorithmConst, AlgorithmConstType, AlgorithmModel, AlgorithmStmt, BackpressurePolicy, BitSize,
    BoundedCollectionModel, BroadcastLogModel, BufferPoolModel, BufferPoolVariant, CachePolicy,
    CapacitySource, CodecEncoding, CodecField, CodecFrequency, CodecModel, CodecTestVector,
    CodecVariant, CollectionOrdering, ConcurrencyMode, ConditionModel, CountRef, DecodedFieldValue,
    DecodedValue, Direction, Endian, EnumModel, EventSchemaModel, FeaturesModel, FilterModel,
    FilterType, FlagDef, FoldBody, ForgeDocument, ForgeField, GrammarLiteral, GrammarPart,
    GrammarRead, GrammarTokenValue, InterpolationMethod, InterpolationModel, LinkClass, LinkModel,
    LookupModel, MissPolicy, ObserverModel, OutOfBounds, OverflowPolicy, PoolSharing,
    PresentIfAtom, PresentIfOp, PresentIfPredicate, PresentIfScope, ProcedureHelper,
    ProcedureModel, ProcedureState, ProcedureTransition, QueueCardinality, QueueModel,
    QueueProgress, QueueSharing, QueueStorage, SceType, TestVector, TestVectorValue,
    TextTemplateModel, TimerModel, TlvRepeat, TlvTerminateStrategy, TransformModel, ValidatorModel,
    VariantArm, WorkerModel,
};
use crate::forge::model::{
    ContractClause, SeamField, SeamLiteral, SeamModel, SeamModifies, SeamParam, SeamType,
};
use crate::forge::model::{
    ExplorationModel, ExploredOrigins, ExploredValues, JudgedSubject, PropertiesModel, Property,
    PropertyForm, PropertyRefinement, RefinementValue,
};
use crate::forge::model::{HoleKind, InductiveModel, MemberBody, TemplatePart, UnionModel};
use crate::forge::model::{
    TensorArgumentValue, TensorConstant, TensorGraphModel, TensorOp, TensorPort,
};
use crate::forge::model::{
    TestCaseModel, TestConfigurationModel, TestMapValue, TestMatcher, TestMatcherForm,
    TestPortTypeModel, TestSuiteModel, TestTemplateModel, TestValue,
};
use crate::forge::page::{Indent, Node, Part, Shape, Word, EN};
use crate::model::BlockRole;

/// Why a document has no pseudocode rendering, as opposed to an empty
/// one.
///
/// ⚠ Carries the kind's own name: a bare marker would make one
/// unanswerable question look like every other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported {
    /// `sce:kind` as authored, e.g. `codec`.
    pub kind: &'static str,
    /// The construct that stopped the rendering.
    ///
    /// ⚠ The refusal is per DOCUMENT, and that is a stronger contract
    /// than per kind rather than a weaker one. What a reviewer needs is
    /// "what I am shown is all of it"; a kind that renders nine
    /// documents in full and abbreviates the tenth would break that
    /// promise while looking covered. Naming the construct is what makes
    /// the refusal actionable — the kind alone says nothing about which
    /// document.
    ///
    /// All eighteen kinds render, so there is no "this kind has no
    /// rendering" case left to express. A kind added to
    /// [`ForgeDocument`] breaks the
    /// `match` in [`render`] until somebody either renders it or names
    /// what stops them.
    pub feature: &'static str,
}

impl Unsupported {
    /// A document carrying a construct this module does not render.
    fn feature(kind: &'static str, feature: &'static str) -> Self {
        Unsupported { kind, feature }
    }
}

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "this '{}' document carries {}, which SCE does not render yet — \
             the rest of it would read like the whole of it, so the document \
             is refused rather than abbreviated",
            self.kind, self.feature
        )
    }
}

/// The first token of every derived line. See the module comment.
///
/// One `const` rather than the character written at each site: the
/// renderer emits it, the reader refuses it, and the gate looks for it,
/// and a three-way agreement spelled three times is a disagreement
/// waiting to happen.
pub const DEPLOYMENT_SIGIL: &str = "!";

/// One thing a deployment settles that the document does not say.
///
/// `name` is a word this renderer and its builder agree on
/// (`transport`, `key`, `device`); `value` is whatever the deployment
/// holds — an opaque string from `deploy.yaml`, encoded on the way out
/// like any author text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    /// What the fact is about, e.g. `transport`.
    pub name: String,
    /// What the deployment settled it to, e.g. `zenoh`.
    pub value: String,
}

impl Fact {
    /// A fact from two things that can be spelled as strings.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Fact {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// A `<send>` the deployment adds to the machine.
///
/// The author did not write it: SCE_MESH.md §13 auto-symmetry adds an
/// `<onexit>` unsubscribe for a qualifying subscribe, and Session E
/// server detection adds the response leg of each detected RPC pair.
/// The generated code sends it, so a reviewer who is not shown it is
/// approving a machine that does something they never read.
///
/// No `PartialEq`: `crate::model::Action` has none, and giving
/// forty-eight fields an equality so this type can have one would put
/// the cost of a review surface onto the core model. Nothing here
/// compares two injected sends — `mesh::review::injected_sends`
/// compares their serialised form instead, which is what it needs.
#[derive(Debug, Clone)]
pub struct InjectedSend {
    /// The state whose actions it was added to.
    pub state: String,
    /// When it fires, as
    /// `SendSite::label`
    /// spells it — `on entry`, `on exit`, `on <event>`.
    pub site: String,
    /// The action itself, rendered by the renderer that draws every
    /// other send. A second way of drawing one would be a second thing
    /// to keep true.
    pub action: crate::model::Action,
}

/// What a deployment adds to a document's meaning.
///
/// Deliberately not a mesh type. `sce-build::mesh` resolves a
/// `deploy.yaml` into transports, service ids and pool plans; this
/// carries only the part of that answer a reviewer reads, so the
/// renderer takes no dependency on the mesh pipeline and a caller can
/// state a deployment without running one. The builder that turns a
/// real resolution into this lives on the mesh side, where the types it
/// reads already are.
#[derive(Debug, Clone, Default)]
pub struct Deployment {
    /// True of the deployed machine as a whole — the device it runs on,
    /// and any send target the deployment could not resolve statically.
    pub machine: Vec<Fact>,
    /// Per `<send>` target, keyed by the target exactly as the document
    /// writes it (`#motor`), which is also how `deploy.yaml` keys its
    /// bindings.
    pub targets: std::collections::BTreeMap<String, Vec<Fact>>,
    /// The sends the deployment adds to the machine, in the order the
    /// model walk finds them.
    pub injected: Vec<InjectedSend>,
}

impl Deployment {
    /// Nothing derived — the rendering is the document alone.
    pub fn is_empty(&self) -> bool {
        self.machine.is_empty() && self.targets.is_empty() && self.injected.is_empty()
    }
}

/// The empty deployment, so [`Out::new`] has one to borrow.
///
/// A borrowed empty value rather than an `Option<&Deployment>` on the
/// writer: an absent deployment and a deployment that settles nothing
/// render the same bytes, and giving the writer one shape to handle is
/// what keeps that true.
///
/// ⚠ `static`, not `const`. A `const` is substituted at each use and
/// would make a temporary the borrow outlives.
static NO_DEPLOYMENT: Deployment = Deployment {
    machine: Vec::new(),
    targets: std::collections::BTreeMap::new(),
    injected: Vec::new(),
};

/// The pseudocode for this document, or why there is none.
///
/// The returned string ends in a newline when it is non-empty, so a
/// caller writing it to a file or to stdout needs no terminator of its
/// own.
pub fn render(doc: &ForgeDocument) -> Result<String, Unsupported> {
    render_with_deployment(doc, &NO_DEPLOYMENT)
}

/// The pseudocode for this document under a deployment.
///
/// Identical to [`render`] except that each fact the deployment settles
/// is written as its own line beginning with [`DEPLOYMENT_SIGIL`]. See
/// the module comment for why the distinction is syntactic.
///
/// ⚠ The result is a review surface and not a document: the reader
/// refuses it. Read [`render`]'s output back, not this.
pub fn render_with_deployment(
    doc: &ForgeDocument,
    deployment: &Deployment,
) -> Result<String, Unsupported> {
    // ⚠ `expect`, and it is not a shortcut: `Indent` is the one shape
    // that cannot refuse — it needs to know nothing about a line — and
    // its signature carries a `Result` only because the trait has to
    // admit shapes that can. Turning that into a refusal type here
    // would make every caller handle a case this shape has no way to
    // produce.
    Ok(Indent
        .write(&render_nodes(doc, deployment)?, &EN)
        .expect("the indent shape refuses nothing"))
}

/// The page before a shape has written it.
///
/// ⚠ The seam a second shape needs, and the one a gate needs to ask
/// whether every block-opening line carries a word — a question about
/// the page's STRUCTURE, which the written text has already flattened
/// away. [`render_with_deployment`] is this plus the default shape.
pub fn render_nodes(
    doc: &ForgeDocument,
    deployment: &Deployment,
) -> Result<Vec<Node>, Unsupported> {
    // A deployment binds `<send>` targets. No other kind has one, so a
    // deployment handed in with one is a caller error, and it is
    // refused by name rather than rendered without the facts it was
    // given — which would hand back a text that looks complete and is
    // missing exactly what the caller asked to see.
    if !deployment.is_empty() && !matches!(doc, ForgeDocument::Statechart(_)) {
        return Err(Unsupported::feature(
            doc.kind().as_attr(),
            "a deployment, which binds the <send> targets only a statechart has",
        ));
    }
    // One arm per kind, listed rather than collapsed behind `_`, so a
    // kind added to the enum stops the build until somebody decides
    // whether it is rendered or refused.
    match doc {
        ForgeDocument::Algorithm(m) => Ok(render_algorithm(m)),
        ForgeDocument::Procedure(m) => Ok(render_procedure(m)),
        ForgeDocument::Condition(m) => Ok(render_condition(m)),
        ForgeDocument::Transform(m) => Ok(render_transform(m)),
        ForgeDocument::Validator(m) => Ok(render_validator(m)),
        ForgeDocument::EventSchema(m) => render_event_schema(m),
        ForgeDocument::Enum(m) => Ok(render_enum(m)),
        ForgeDocument::Timer(m) => Ok(render_timer(m)),
        ForgeDocument::Lookup(m) => Ok(render_lookup(m)),
        ForgeDocument::Filter(m) => Ok(render_filter(m)),
        ForgeDocument::Observer(m) => Ok(render_observer(m)),
        ForgeDocument::Interpolation(m) => Ok(render_interpolation(m)),
        ForgeDocument::BoundedCollection(m) => Ok(render_bounded_collection(m)),
        ForgeDocument::Queue(m) => Ok(render_queue(m)),
        ForgeDocument::BroadcastLog(m) => Ok(render_broadcast_log(m)),
        ForgeDocument::FeatureModel(m) => Ok(render_feature_model(m)),
        ForgeDocument::TextTemplate(m) => Ok(render_text_template(m)),
        ForgeDocument::Union(m) => Ok(render_union(m)),
        ForgeDocument::Inductive(m) => render_inductive(m),
        ForgeDocument::Seam(m) => Ok(render_seam(m)),
        ForgeDocument::TensorGraph(m) => Ok(render_tensor_graph(m)),
        ForgeDocument::MessageCatalog(m) => Ok(render_message_catalog(m)),
        ForgeDocument::TestTemplate(m) => Ok(render_test_template(m)),
        ForgeDocument::TestPortType(m) => Ok(render_test_port_type(m)),
        ForgeDocument::TestConfiguration(m) => Ok(render_test_configuration(m)),
        ForgeDocument::TestCase(m) => Ok(render_test_case(m)),
        ForgeDocument::TestSuite(m) => Ok(render_test_suite(m)),
        ForgeDocument::Properties(m) => Ok(render_properties(m)),
        ForgeDocument::Exploration(m) => Ok(render_exploration(m)),
        ForgeDocument::View(m) => Ok(render_view(m)),
        ForgeDocument::Worker(m) => Ok(render_worker(m)),
        ForgeDocument::BufferPool(m) => Ok(render_buffer_pool(m)),
        ForgeDocument::Link(m) => Ok(render_link(m)),
        // A text a grammar reads (docs/adr/0163) has a page that can refuse a
        // shape it cannot carry back; every other encoding's cannot.
        ForgeDocument::Codec(m) if m.encoding == CodecEncoding::Grammar => render_grammar_codec(m),
        ForgeDocument::Codec(m) => Ok(render_codec(m)),
        ForgeDocument::Statechart(m) => render_statechart(m, deployment),
    }
}

/// `nodes` with the document's `<sce:kind-basis>` written under its head
/// line, the first thing the page says after naming the document:
///
/// ```text
/// transform temperature_from_raw
///   kind-basis:
///     evidence the output is one formula over the current count
///       provenance SPEC-7@2#4.1
///     rather-than interpolation
///       reason the text gives a formula, not values at breakpoints
///   in raw: uint16
/// ```
///
/// A separate step rather than a line inside each kind's renderer: the
/// basis is about the document's kind, which every renderer writes as its
/// head line and none of them otherwise knows how it was chosen. `kind` is
/// what a refusal names.
pub fn with_kind_basis(
    mut nodes: Vec<Node>,
    kind: &'static str,
    basis: Option<&crate::forge::kind_basis::KindBasis>,
) -> Result<Vec<Node>, Unsupported> {
    let Some(basis) = basis else {
        return Ok(nodes);
    };
    if nodes.is_empty() {
        return Err(Unsupported::feature(
            kind,
            "a kind basis on a page with no head line",
        ));
    }
    let mut out = Out::new();
    out.depth = nodes[0].depth + 1;
    out.line_of(vec![Part::Word(Word::KindBasis), Part::Glued(":".into())]);
    out.nested(|out| {
        for evidence in &basis.evidence {
            out.trace_line(Word::Evidence, &evidence.text);
            if let Some(anchor) = &evidence.provenance {
                out.nested(|out| match anchor.to_compact() {
                    Some(compact) => out.trace_line(Word::Provenance, &compact),
                    None => out.refuse("a provenance anchor the compact form cannot spell"),
                });
            }
        }
        for rejected in &basis.rejected {
            out.line_of(vec![
                Part::Word(Word::RatherThan),
                Part::Text(rejected.kind.as_attr().to_string()),
            ]);
            out.nested(|out| out.trace_line(Word::Reason, &rejected.because));
        }
        // The kind itself left open, in the words every other open marker
        // is written in.
        out.traceability(&Traced {
            req: &[],
            provenance: &[],
            unresolved: &basis.unresolved,
        });
    });
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature(kind, gap));
    }
    let tail = nodes.split_off(1);
    nodes.extend(out.nodes);
    nodes.extend(tail);
    Ok(nodes)
}

/// `nodes` with the document's own claims written under its head line, one
/// `req <id>` line each, in the words every other claim is written in: the
/// `sce:req` on its root (`ParsedForge::requirements`, docs/adr/0106, item
/// G3). Like the kind basis, the claims are the document's rather than its
/// kind model's, so every renderer writes its head line and none of them
/// writes them. `kind` is what a refusal names.
pub fn with_root_claims(
    mut nodes: Vec<Node>,
    kind: &'static str,
    claims: &[crate::provenance::RequirementId],
) -> Result<Vec<Node>, Unsupported> {
    if claims.is_empty() {
        return Ok(nodes);
    }
    if nodes.is_empty() {
        return Err(Unsupported::feature(
            kind,
            "a document's claims on a page with no head line",
        ));
    }
    let mut out = Out::new();
    out.depth = nodes[0].depth + 1;
    out.traceability(&Traced {
        req: claims,
        provenance: &[],
        unresolved: &[],
    });
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature(kind, gap));
    }
    let tail = nodes.split_off(1);
    nodes.extend(out.nodes);
    nodes.extend(tail);
    Ok(nodes)
}

// ── Output buffer ──────────────────────────────────────────────

/// Accumulates lines at an indentation depth.
///
/// A plain `String` plus a depth counter rather than a formatter: the
/// grammar's only structural device is leading whitespace, and every
/// writer here appends whole lines.
struct Out<'d> {
    /// The page before a shape has written it.
    ///
    /// ⚠ Nodes rather than a string, so the words and the layout become
    /// two parameters instead of 220 literals — see
    /// [`crate::forge::page`]. The default shape and lexicon reproduce
    /// what this module wrote before, byte for byte, which is the only
    /// thing that makes a refactor of this size checkable: the round
    /// trip over the corpus and the whole-output tests both say so, and
    /// a byte that moves is the refactor being wrong.
    nodes: Vec<Node>,
    depth: usize,
    /// The facts to interleave, borrowed for the whole rendering.
    ///
    /// On the writer rather than threaded through twenty rendering
    /// functions: the writer is already the one place every line goes
    /// through, so a derived line lands at its site without each caller
    /// learning what a deployment is.
    deployment: &'d Deployment,
    /// Which targets already had their facts written.
    ///
    /// A deployment can bind a target the document never names: a
    /// `deploy.yaml` `subscriptions:` entry, or an `<invoke>` whose
    /// target the renderer reaches by another clause. Those facts have
    /// no `to` line to sit under, and without this set they would be
    /// dropped — the review gap this whole surface exists to close,
    /// reappearing one level down. [`Out::annotate_unplaced`] writes
    /// whatever is left.
    annotated: std::collections::BTreeSet<String>,
    /// The first shape this rendering met that no line can carry back,
    /// found while writing rather than by a second walk of the model.
    /// A caller that can refuse turns it into [`Unsupported`]; see
    /// [`Out::traceability`].
    refused: Option<&'static str>,
}

/// A node's traceability family — docs/SCE_ACCEPTED_SUBSET.md §2.10 —
/// borrowed for rendering. Every annotatable statechart node carries the
/// same three lists, so one writer serves them all.
struct Traced<'m> {
    req: &'m [crate::provenance::RequirementId],
    provenance: &'m [crate::provenance::SpecProvenance],
    unresolved: &'m [crate::provenance::UnresolvedMarker],
}

impl Traced<'_> {
    fn is_empty(&self) -> bool {
        self.req.is_empty() && self.provenance.is_empty() && self.unresolved.is_empty()
    }
}

impl<'d> Out<'d> {
    fn new() -> Out<'static> {
        Out::with_deployment(&NO_DEPLOYMENT)
    }

    fn with_deployment(deployment: &'d Deployment) -> Out<'d> {
        Out {
            nodes: Vec::new(),
            depth: 0,
            deployment,
            annotated: Default::default(),
            refused: None,
        }
    }

    /// Record the first shape the page cannot carry back.
    fn refuse(&mut self, why: &'static str) {
        self.refused.get_or_insert(why);
    }

    /// A node's traceability, one line per entry, at the current depth:
    ///
    /// ```text
    /// req <id>
    /// provenance <doc>[@<rev>][#<section>[:<kind>=<value>]]
    /// unresolved <id>            (or `assumed <id>`)
    ///   reason <text>
    ///   candidates <a> <b> ...
    /// ```
    ///
    /// Each value runs to the end of its line. ⚠ An assignment is also
    /// `<word> = <expr>` — `req = 1` assigns a variable called `req` — so
    /// a value may not begin with `=`, and one that does is refused by
    /// name rather than written into the shape the reader would take for
    /// an assignment. A provenance anchor with no compact spelling is
    /// refused the same way ([`crate::provenance::SpecProvenance::to_compact`]).
    fn traceability(&mut self, t: &Traced<'_>) {
        for id in t.req {
            self.trace_line(Word::Req, &id.0);
        }
        for anchor in t.provenance {
            match anchor.to_compact() {
                Some(compact) => self.trace_line(Word::Provenance, &compact),
                None => self.refuse("a provenance anchor the compact form cannot spell"),
            }
        }
        for marker in t.unresolved {
            let word = match marker.kind {
                crate::provenance::MarkerKind::Unresolved => Word::Unresolved,
                crate::provenance::MarkerKind::Assumed => Word::Assumed,
            };
            self.trace_line(word, &marker.id);
            if marker.reason.is_none() && marker.candidates.is_empty() {
                continue;
            }
            self.nested(|out| {
                if let Some(reason) = &marker.reason {
                    if reason.is_empty() {
                        out.refuse("a marker whose reason is empty");
                    }
                    out.line_of(vec![
                        Part::Word(Word::Reason),
                        Part::Text(text(reason).into_owned()),
                    ]);
                }
                if !marker.candidates.is_empty() {
                    // Candidates share one line, separated by spaces, so
                    // an entry that is empty or holds whitespace cannot be
                    // told apart from its neighbours on the way back.
                    if marker
                        .candidates
                        .iter()
                        .any(|c| c.is_empty() || c.chars().any(char::is_whitespace))
                    {
                        out.refuse("a marker candidate that is empty or holds whitespace");
                    }
                    let candidates: Vec<String> = marker
                        .candidates
                        .iter()
                        .map(|c| text(c).into_owned())
                        .collect();
                    out.line_of(vec![
                        Part::Word(Word::Candidates),
                        Part::Text(candidates.join(" ")),
                    ]);
                }
            });
        }
    }

    fn trace_line(&mut self, word: Word, value: &str) {
        if value.is_empty() || value.starts_with('=') {
            self.refuse("a traceability value that is empty or begins with `=`");
        }
        self.line_of(vec![Part::Word(word), Part::Text(text(value).into_owned())]);
    }

    /// Render one node with `render`, then put its traceability as the
    /// first lines of the block its head line opens — for a node whose
    /// renderer is one of many shapes (an action) and should not have to
    /// know where the family goes.
    fn traced_block(&mut self, t: &Traced<'_>, render: impl FnOnce(&mut Self)) {
        let head = self.nodes.len();
        render(self);
        if t.is_empty() {
            return;
        }
        if head == self.nodes.len() {
            self.refuse("an annotated node that renders no line");
            return;
        }
        let tail = self.nodes.split_off(head + 1);
        let saved = self.depth;
        self.depth = self.nodes[head].depth + 1;
        self.traceability(t);
        self.depth = saved;
        self.nodes.extend(tail);
    }

    /// One line at the current depth, in words this module has not been
    /// decomposed into yet.
    ///
    /// ⚠ Scaffolding. A shape that must know a line's leading word
    /// cannot serve a node built this way, so the second shape cannot
    /// ship while any remain — see [`Node::raw`].
    fn line(&mut self, text: &str) {
        self.nodes.push(Node::raw(self.depth, text.to_string()));
    }

    /// One line at the current depth, as the words it is made of.
    fn line_of(&mut self, parts: Vec<Part>) {
        self.nodes.push(Node {
            depth: self.depth,
            parts,
        });
    }

    /// The page, written by the default shape and lexicon.
    fn finish(&self) -> String {
        Indent
            .write(&self.nodes, &EN)
            .expect("the indent shape refuses nothing")
    }

    /// One derived line at the current depth.
    ///
    /// Both halves are encoded. The value is opaque `deploy.yaml` text
    /// and could carry a newline; the name is chosen by the builder and
    /// could not, but encoding it anyway costs nothing and means no
    /// future builder can make this the one unescaped site.
    fn derived(&mut self, fact: &Fact) {
        self.line_of(vec![
            Part::Word(Word::Derived),
            Part::Text(format!("{} {}", text(&fact.name), text(&fact.value))),
        ]);
    }

    /// One derived line carrying text this module already produced.
    ///
    /// Used for an injected send, whose body is drawn by the ordinary
    /// action renderer and is therefore encoded already. Encoding it a
    /// second time would show the reviewer the escapes rather than the
    /// send.
    fn derived_rendered(&mut self, already_rendered: &str) {
        self.line_of(vec![
            Part::Word(Word::Derived),
            Part::Text(already_rendered.to_string()),
        ]);
    }

    /// The deployment's facts about a send target, one level under it.
    ///
    /// `target` is the raw attribute value, not the encoded one —
    /// `deploy.yaml` keys its bindings by what the document wrote.
    fn annotate_target(&mut self, target: &str) {
        // Read the facts out through the deployment's own lifetime
        // before writing, so the buffer is free to be borrowed.
        let deployment: &'d Deployment = self.deployment;
        let Some(facts) = deployment.targets.get(target) else {
            return;
        };
        self.annotated.insert(target.to_string());
        self.nested(|out| {
            for f in facts {
                out.derived(f);
            }
        });
    }

    /// The deployment's facts about the machine, at the current depth.
    fn annotate_machine(&mut self) {
        let deployment: &'d Deployment = self.deployment;
        for f in &deployment.machine {
            self.derived(f);
        }
    }

    /// The facts for every target no clause in the document named.
    ///
    /// ⚠ Written LAST, because which targets those are is only known
    /// once the document has been walked. A `deploy.yaml`
    /// `subscriptions:` entry binds a target the machine never
    /// `<send>`s to, and measured over `tests/mesh` eleven fixtures do
    /// exactly that — so without this block eleven deployments would
    /// have bound a transport that no reviewer was ever shown.
    ///
    /// The target heads its own derived line and its facts nest under
    /// it, so the shape reads like the `to` case rather than inventing
    /// a second one.
    /// Every `<send>` the deployment adds to the machine.
    ///
    /// ⚠ Drawn by [`render_scxml_action`], the same function that draws
    /// an authored send, and then prefixed line by line. A second
    /// renderer for "the same thing, but derived" is two things to keep
    /// true, and the one that is read less often is the one that rots.
    ///
    /// The prefix goes on EVERY line of the send, not only its head, so
    /// a multi-line send is removed whole by a stripper that only ever
    /// looks at a line's first token.
    fn annotate_injected(&mut self) {
        let deployment: &'d Deployment = self.deployment;
        for inj in &deployment.injected {
            self.derived(&Fact::new(
                "injected-send",
                format!("in {} {}", inj.state, inj.site),
            ));
            let mut body = Out::new();
            render_scxml_action(&inj.action, &mut body);
            self.nested(|out| {
                for line in body.finish().lines() {
                    out.derived_rendered(line);
                }
            });
        }
    }

    fn annotate_unplaced(&mut self) {
        let deployment: &'d Deployment = self.deployment;
        for (target, facts) in &deployment.targets {
            if self.annotated.contains(target) {
                continue;
            }
            self.derived(&Fact::new("bound-without-a-send", target));
            self.nested(|out| {
                for f in facts {
                    out.derived(f);
                }
            });
        }
    }

    /// Run `body` one level deeper.
    fn nested(&mut self, body: impl FnOnce(&mut Self)) {
        self.depth += 1;
        body(self);
        self.depth -= 1;
    }

    /// An already-rendered block, re-indented under the current depth.
    ///
    /// Used where a rendering nests one of its own kind — an `<invoke>`
    /// carrying an inline child machine. Re-indenting the finished text
    /// keeps one renderer for a machine instead of a second one that
    /// takes a starting depth, which is how the two would drift.
    /// Another page's nodes, nested under this one.
    ///
    /// ⚠ Nodes, not its text. Splicing the rendered lines back in
    /// would make every one of them RAW — the child's words, and with
    /// them the child's block structure, would be flattened into
    /// strings at the moment it was embedded. An inline child machine
    /// is the only place this happens, and a shape that closes blocks
    /// would have found the child's openers wordless for a reason
    /// nothing in the child explains.
    fn block(&mut self, rendered: Vec<Node>) {
        for node in rendered {
            self.nodes.push(Node {
                depth: self.depth + node.depth,
                parts: node.parts,
            });
        }
    }
}

/// Author-supplied text, encoded so no newline or escape introducer
/// reaches the output. See the module comment.
fn text(s: &str) -> std::borrow::Cow<'_, str> {
    comment_text::encode(s)
}

/// Author-supplied text for a position where the grammar splits on
/// whitespace: a clause value that is NOT the last thing on its line.
///
/// ⚠ WHY A SECOND SPELLING. The module law is that a line carries one
/// free-text value and it comes last, because a reader splitting on
/// spaces cannot find the end of a value that may contain them. Three
/// clause values sit in the middle of a field line anyway — a
/// `quantity` unit, and a `retain` scope and initial value — and for a
/// `string` field `sce:initial="hello world"` is legal today
/// ([`crate::forge::retention::check`] refuses nothing a string can
/// hold). Rendered raw, that line reads back as a different document or
/// as none at all.
///
/// So a value in that position is encoded to exactly one word. The
/// space becomes `\x20`, which [`comment_text::encode`] never emits and
/// [`comment_text::decode`] does not accept, so the reader undoes this
/// layer first and the two escapes cannot be confused: a literal
/// backslash reaches here already encoded as `\x5C`, so the four
/// characters `\x20` in the output can only be the one this wrote.
///
/// ⚠⚠ This is NOT the answer for an expression or an id. Those are long
/// author text where `\x20` would make the review surface unreadable,
/// and the grammar already puts them last on their line, which is the
/// better answer where it is available.
fn word(s: &str) -> String {
    text(s).replace(' ', WORD_SPACE)
}

/// The one spelling of the escaped space [`word`] writes and
/// `crate::forge::unpseudo` undoes.
pub(crate) const WORD_SPACE: &str = "\\x20";

// ── Algorithm ──────────────────────────────────────────────────

fn render_algorithm(m: &AlgorithmModel) -> Vec<Node> {
    let mut out = Out::new();

    let params: Vec<String> = m
        .signature
        .params
        .iter()
        .map(|p| {
            // A map or a set written in place is marked as such
            // (docs/adr/0108, D6).
            let inout = if p.inout { "inout " } else { "" };
            // A stated bound is written in the type, as the document writes it
            // (docs/adr/0192, D3).
            format!("{inout}{}: {}", text(&p.name), p.written_type().as_attr())
        })
        .collect();
    // ⚠ The signature stays ONE text part. Its parentheses and commas
    // are this construct's punctuation and its parameter list is a
    // single value as far as any shape is concerned — splitting it into
    // parts would put a space where `(` sits and invent a grammar no
    // reader has.
    let mut head = vec![
        Part::Word(Word::Algorithm),
        Part::Text(format!("{}({})", text(&m.name), params.join(", "))),
    ];
    if let Some(ret) = &m.signature.return_type {
        head.push(Part::Word(Word::Arrow));
        // The page writes the return's shape and its bound as two clauses, as
        // it always has; the reader folds the bound back into the type. A
        // bound of bound parameters has no number before its instance, so it
        // stays in the type's bracket, as the document writes it
        // (docs/adr/0192, D1), and the reader reads it there.
        let of_parameters = ret
            .stated_outer_bound()
            .is_some_and(|bound| bound.expr.is_some());
        if of_parameters {
            head.push(Part::Text(ret.as_attr()));
        } else {
            head.push(Part::Text(ret.without_outer_bound().as_attr()));
        }
        if let Some(max) = m.signature.returns_max_size().filter(|_| !of_parameters) {
            head.push(Part::Word(Word::ReturnsMax));
            head.push(Part::Text(max.to_string()));
            // The name a build gives another number for, as `cap` is written in a
            // `var`: plain text, spelt the same on every page.
            if let Some(name) = m.signature.returns_limit() {
                head.push(Part::Text(format!("limit {}", text(name))));
            }
        }
        if m.signature.may_fail {
            head.push(Part::Word(Word::MayFail));
        }
    }
    // Where the algorithm is evaluated closes the head, after the return and
    // its clauses, with a return or without one (docs/adr/0231, D1).
    if m.signature.evaluated_at_build {
        head.push(Part::Word(Word::EvaluatedAtBuild));
    }
    out.line_of(head);

    out.nested(|out| {
        // What the algorithm promises when it returns (docs/adr/0170, the
        // amendment of order step 2, item 8), first, as its signature
        // states it.
        for clause in &m.signature.ensures {
            out.line_of(vec![
                Part::Word(Word::Ensure),
                Part::Text(text(&clause.cond).into_owned()),
            ]);
        }
        // The most ticks a call may cost (docs/adr/0169, D2 item 5), after
        // what it promises, as the signature declares it.
        if let Some(budget) = &m.signature.budget {
            out.line_of(vec![Part::Word(Word::Budget), Part::Text(budget.written())]);
        }
        // The obligations of a call the document waives (docs/adr/0169, D4),
        // after the budget one of them may waive.
        for exemption in &m.signature.exemptions {
            render_exemption(exemption, out);
        }
        for c in &m.consts {
            render_const(c, out);
        }
        for stmt in &m.body {
            render_stmt(stmt, out);
        }
        for tv in &m.test_vectors {
            render_test_vector(tv, out);
        }
    });

    out.nodes
}

/// An obligation an element waives (docs/adr/0169, D4): `exempt <obligation>`,
/// with its `reason` and what `answers` it nested under it, so a reason of any
/// text reads back whole.
fn render_exemption(exemption: &crate::forge::exemption::Exemption, out: &mut Out<'_>) {
    out.line_of(vec![
        Part::Word(Word::Exempt),
        Part::Text(text(&exemption.obligation).into_owned()),
    ]);
    out.nested(|out| {
        out.line_of(vec![
            Part::Word(Word::Reason),
            Part::Text(text(&exemption.reason).into_owned()),
        ]);
        if let Some(answers) = &exemption.answers {
            out.line_of(vec![
                Part::Word(Word::Answers),
                Part::Text(text(answers).into_owned()),
            ]);
        }
    });
}

fn render_const(c: &AlgorithmConst, out: &mut Out<'_>) {
    match (&c.sce_type, &c.init, &c.fold) {
        // Scalar form. `compute_at_build` is false here by the parser's
        // "exactly one of init / fold" invariant, so the keyword below
        // carries it without a second spelling.
        (
            t @ (AlgorithmConstType::Scalar(_) | AlgorithmConstType::Decimal { .. }),
            Some(init),
            _,
        ) => {
            out.line(&format!(
                "const {}: {} = {}",
                text(&c.name),
                t.as_attr(),
                text(init)
            ));
        }
        (AlgorithmConstType::Array { elem, len }, _, Some(fold)) => {
            out.line_of(vec![
                Part::Word(Word::Const),
                Part::Text(format!(
                    "{}: array<{}, {}> = {}",
                    text(&c.name),
                    elem.as_attr(),
                    len,
                    fold_head(fold)
                )),
            ]);
            out.nested(|out| {
                for stmt in &fold.body {
                    render_stmt(stmt, out);
                }
                out.line(&format!("yield {}", text(&fold.yield_expr)));
            });
        }
        // The parser admits no other combination — a scalar with a fold
        // body, or an array with a literal init, is refused at parse
        // time. Rendering the shape verbatim rather than guessing keeps
        // this total without inventing a reading the parser forbids.
        (t, init, fold) => {
            out.line(&format!(
                "const {}: {} = <unrepresentable init={} fold={}>",
                text(&c.name),
                t.as_attr(),
                init.is_some(),
                fold.is_some()
            ));
        }
    }
}

fn fold_head(fold: &FoldBody) -> String {
    format!(
        "fold {} in {}..{} -> {}:",
        text(&fold.iter_var),
        fold.range_start,
        fold.range_end,
        fold.elem_type.as_attr()
    )
}

/// An algorithm's `put` or `remove` (docs/adr/0108, D3): `word` and the map
/// on the head line, which opens the block of its clauses, and the key, the
/// value a put writes and the outcome each on a line of its own beneath it.
fn render_map_statement(
    word: Word,
    target: &str,
    key: &str,
    value: Option<&str>,
    outcome: Option<&str>,
    out: &mut Out<'_>,
) {
    out.line_of(vec![
        Part::Word(word),
        Part::Text(text(target).into_owned()),
        Part::Glued(":".into()),
    ]);
    out.nested(|out| {
        out.line_of(vec![
            Part::Word(Word::Key),
            Part::Text(text(key).into_owned()),
        ]);
        if let Some(value) = value {
            out.line(&format!("value {}", text(value)));
        }
        if let Some(outcome) = outcome {
            out.line_of(vec![
                Part::Word(Word::Outcome),
                Part::Text(text(outcome).into_owned()),
            ]);
        }
    });
}

fn render_stmt(stmt: &AlgorithmStmt, out: &mut Out<'_>) {
    match stmt {
        AlgorithmStmt::Var {
            name,
            sce_type,
            init,
            ..
        } => {
            // The shape and the bound are two clauses of the page, as a return's
            // are; the reader folds the bound back into the type. A bound of
            // bound parameters stays in the type's bracket, as the return's
            // does (docs/adr/0192, D1).
            let (shape, cap) = match sce_type.stated_outer_bound() {
                Some(bound) if bound.expr.is_some() => (sce_type.as_attr(), String::new()),
                // A local states no lower count (docs/adr/0086, section 15.7).
                Some(crate::forge::value_type::Bound {
                    max,
                    limit: Some(name),
                    ..
                }) => (
                    sce_type.without_outer_bound().as_attr(),
                    format!(" cap {max} limit {}", text(name)),
                ),
                Some(bound) => (
                    sce_type.without_outer_bound().as_attr(),
                    format!(" cap {}", bound.max),
                ),
                None => (sce_type.without_outer_bound().as_attr(), String::new()),
            };
            // A bytes buffer starts empty: there is no initializer to
            // show, so the line ends at its declaration rather than at a
            // dangling `=`.
            let init = match init {
                Some(init) => format!(" = {}", text(init)),
                None => String::new(),
            };
            out.line_of(vec![
                Part::Word(Word::Var),
                Part::Text(format!("{}: {}{}{}", text(name), shape, cap, init)),
            ]);
        }
        // A record local is built whole: the declaration, then one nested
        // `field = expr` line per field, in the order the author gave them.
        AlgorithmStmt::RecordVar {
            name,
            alias,
            fields,
            ..
        } => {
            // The block's opener names its word, so a shape that closes
            // blocks can write the close (`a_line_that_opens_a_block_
            // carries_its_word`).
            out.line_of(vec![
                Part::Word(Word::Var),
                Part::Text(format!(
                    "{}: {}{}",
                    text(name),
                    crate::forge::model::AlgorithmValueType::RECORD_PREFIX,
                    text(alias)
                )),
            ]);
            out.nested(|out| {
                for f in fields {
                    out.line(&format!("{} = {}", text(&f.name), text(&f.expr)));
                }
            });
        }
        // A union local is built whole as a record local is: the declaration,
        // then one nested `field = expr` line for its tag and each field of its
        // case, in the order the author gave them (docs/adr/0092, section 6.1
        // item 5).
        AlgorithmStmt::UnionVar {
            name,
            alias,
            fields,
            ..
        } => {
            out.line_of(vec![
                Part::Word(Word::Var),
                Part::Text(format!(
                    "{}: {}{}",
                    text(name),
                    crate::forge::model::AlgorithmValueType::UNION_PREFIX,
                    text(alias)
                )),
            ]);
            out.nested(|out| {
                for f in fields {
                    out.line(&format!("{} = {}", text(&f.name), text(&f.expr)));
                }
            });
        }
        // A union local copied whole from an element: one line, as a record
        // local received from a call is (docs/adr/0099, section 5.2).
        AlgorithmStmt::UnionCopied {
            name, alias, init, ..
        } => {
            out.line_of(vec![
                Part::Word(Word::Var),
                Part::Text(format!(
                    "{}: {}{} = {}",
                    text(name),
                    crate::forge::model::AlgorithmValueType::UNION_PREFIX,
                    text(alias),
                    text(init)
                )),
            ]);
        }
        // A record local received whole from a call, or copied whole from an
        // element at an index: one line, as a scalar local with an `init` is.
        AlgorithmStmt::RecordFromCall {
            name, alias, init, ..
        } => {
            out.line_of(vec![
                Part::Word(Word::Var),
                Part::Text(format!(
                    "{}: {}{} = {}",
                    text(name),
                    crate::forge::model::AlgorithmValueType::RECORD_PREFIX,
                    text(alias),
                    text(init)
                )),
            ]);
        }
        AlgorithmStmt::Assign { target, expr, .. } => {
            out.line(&format!("{} = {}", text(target), text(expr)));
        }
        AlgorithmStmt::Append { target, expr, .. } => {
            out.line(&format!("append {} <- {}", text(target), text(expr)));
        }
        // A map's statements (docs/adr/0108, D3): the map on the head line,
        // and each free-text value on a line of its own beneath it, as a
        // call's arguments are, so no value decides where another splits.
        // The head opens the block of its clauses, so it names its word, as
        // a statechart's `<sce:put>` and `<sce:remove>` do.
        AlgorithmStmt::Put {
            target,
            key,
            expr,
            outcome,
            ..
        } => render_map_statement(
            Word::Put,
            target,
            key,
            expr.as_deref(),
            outcome.as_deref(),
            out,
        ),
        AlgorithmStmt::Remove {
            target,
            key,
            outcome,
            ..
        } => render_map_statement(Word::Remove, target, key, None, outcome.as_deref(), out),
        AlgorithmStmt::Clear { target, .. } => {
            out.line(&format!("clear {}", text(target)));
        }
        AlgorithmStmt::If {
            cond,
            then_body,
            else_body,
            ..
        } => {
            out.line_of(vec![
                Part::Word(Word::If),
                Part::Text(text(cond).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for s in then_body {
                    render_stmt(s, out);
                }
            });
            // An absent `else` and an empty one are different documents
            // — `<sce:else/>` with no children is a block the author
            // wrote — so the keyword is printed whenever the model
            // carries `Some`, even for an empty body.
            if let Some(body) = else_body {
                out.line_of(vec![Part::Word(Word::Else), Part::Glued(":".into())]);
                out.nested(|out| {
                    for s in body {
                        render_stmt(s, out);
                    }
                });
            }
        }
        AlgorithmStmt::While {
            cond,
            body,
            max_iter,
            ..
        } => {
            // The bound goes BEFORE the condition, which is the only
            // free-text value on the line. Written the other way round
            // a condition containing ` max ` would decide where the
            // line breaks — no fixture does today (measured: 6
            // conditions, none of them), and the rule is not a bet on
            // that staying true.
            //
            // A number as it is; a bound of bound parameters (docs/adr/0192,
            // D1) or a term of named limits (docs/adr/0118, D2) in its
            // brackets, so the reader takes the spaces of an expression as one
            // bound and keeps each name.
            let bound = max_iter.to_string();
            let parts = vec![
                Part::Word(Word::While),
                Part::Word(Word::Max),
                Part::Text(bound),
                Part::Text(text(cond).into_owned()),
                Part::Glued(":".into()),
            ];
            out.line_of(parts);
            out.nested(|out| {
                for s in body {
                    render_stmt(s, out);
                }
            });
        }
        AlgorithmStmt::Foreach {
            item,
            source,
            key,
            body,
            ..
        } => {
            // A walk over a map names each entry's key after its item
            // (docs/adr/0108, D5); the two are names, so neither splits the
            // other.
            let item = match key {
                Some(key) => format!("{} key {}", text(item), text(key)),
                None => text(item).into_owned(),
            };
            out.line_of(vec![
                Part::Word(Word::Foreach),
                Part::Text(item),
                Part::Word(Word::In),
                Part::Text(text(source).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for s in body {
                    render_stmt(s, out);
                }
            });
        }
        AlgorithmStmt::Return { expr, .. } => match expr {
            Some(e) => out.line(&format!("return {}", text(e))),
            None => out.line("return"),
        },
        AlgorithmStmt::Require { cond, .. } => out.line_of(vec![
            Part::Word(Word::Require),
            Part::Text(text(cond).into_owned()),
        ]),
        AlgorithmStmt::Static(statement) => render_static(statement, out),
        // docs/adr/0165, amendment of 2026-12-22: as a machine's.
        AlgorithmStmt::Graph(decl) => render_graph_decl(decl, out),
        AlgorithmStmt::GraphSearch(search) => {
            render_graph_statement(search.search, &search.statement, out)
        }
        AlgorithmStmt::Call { target, args, .. } => {
            // One argument per line. Joined with `, ` they were several
            // free-text values on one line, and an argument containing
            // a comma-space would have decided where they split. This arm
            // was written to that rule before any fixture called anything;
            // `algorithm_call_statement.scxml` now exercises both shapes.
            if args.is_empty() {
                out.line_of(vec![
                    Part::Word(Word::Call),
                    Part::Text(text(target).into_owned()),
                ]);
            } else {
                out.line_of(vec![
                    Part::Word(Word::Call),
                    Part::Text(text(target).into_owned()),
                    Part::Glued(":".into()),
                ]);
                out.nested(|out| {
                    for arg in args {
                        out.line_of(vec![
                            Part::Word(Word::Arg),
                            Part::Text(text(&arg.expr).into_owned()),
                        ]);
                    }
                });
            }
        }
    }
}

/// A static statement of a generic over a `product` record (docs/adr/0209):
/// a walk over a record's fields, a shape and its arms, a build and a give.
/// The opener of each block names its word, so a shape that closes blocks
/// can write the close.
///
/// A head is told from an assignment to a local of its word's name by what
/// no assignment writes: the clauses of a walk and of a build, a shape's
/// `$`, and a give's expression, which begins with no `=`.
fn render_static(statement: &crate::forge::model::StaticStmt, out: &mut Out<'_>) {
    use crate::forge::model::StaticStmt;
    match statement {
        StaticStmt::Fields {
            of,
            item,
            field_type,
            body,
        } => {
            out.line_of(vec![
                Part::Word(Word::Fields),
                Part::Text(text(item).into_owned()),
                Part::Word(Word::In),
                Part::Text(text(of).into_owned()),
                Part::Word(Word::FieldType),
                Part::Text(text(field_type).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for s in body {
                    render_stmt(s, out);
                }
            });
        }
        StaticStmt::Shape { of, arms } => {
            out.line_of(vec![
                Part::Word(Word::Shape),
                Part::Text(format!("${}", text(of))),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for arm in arms {
                    render_arm(arm, out);
                }
            });
        }
        StaticStmt::Build {
            name,
            ty,
            field_type,
            body,
        } => {
            out.line_of(vec![
                Part::Word(Word::Build),
                Part::Text(format!("{}: {}", text(name), ty.as_attr())),
                Part::Word(Word::FieldType),
                Part::Text(text(field_type).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for s in body {
                    render_stmt(s, out);
                }
            });
        }
        StaticStmt::Give { expr, .. } => out.line_of(vec![
            Part::Word(Word::Give),
            Part::Text(text(expr).into_owned()),
        ]),
    }
}

/// One arm of a shape (docs/adr/0209, D3): its pattern, then, nested under
/// it, the variables the pattern is written over, the arm's imports and its
/// statements, in the order a document writes them.
fn render_arm(arm: &crate::forge::model::ShapeArm, out: &mut Out<'_>) {
    out.line_of(vec![
        Part::Word(Word::When),
        Part::Text(arm.pattern.as_attr()),
        Part::Glued(":".into()),
    ]);
    out.nested(|out| {
        for variable in &arm.types {
            let classes: Vec<&str> = variable
                .classes
                .iter()
                .map(|class| class.as_attr())
                .collect();
            let declared = if classes.is_empty() {
                text(&variable.name).into_owned()
            } else {
                format!("{}: {}", text(&variable.name), classes.join(" "))
            };
            out.line_of(vec![Part::Word(Word::TypeParam), Part::Text(declared)]);
        }
        for variable in &arm.bounds {
            out.line_of(vec![
                Part::Word(Word::BoundParam),
                Part::Text(format!("{} min {}", text(&variable.name), variable.min)),
            ]);
        }
        for import in &arm.imports {
            render_arm_import(import, out);
        }
        for s in &arm.body {
            render_stmt(s, out);
        }
    });
}

/// An import an arm of a shape holds (docs/adr/0209, D3): its alias, its
/// kind and its source, then the member it names and the arguments it
/// passes. An arm's import carries nothing else
/// (`crate::forge::field_walk`), so this is the whole of it.
fn render_arm_import(import: &crate::forge::model::ForgeImport, out: &mut Out<'_>) {
    out.line_of(vec![
        Part::Word(Word::Import),
        Part::Text(format!(
            "{}: {} {}",
            text(&import.alias),
            import.kind.as_attr(),
            word(&import.src)
        )),
    ]);
    out.nested(|out| {
        if let Some(member) = &import.member {
            out.line_of(vec![Part::Word(Word::Member), Part::Text(word(member))]);
        }
        for argument in &import.arguments.types {
            out.line_of(vec![
                Part::Word(Word::TypeArg),
                Part::Text(format!(
                    "{}: {}",
                    text(&argument.name),
                    argument.ty.as_attr()
                )),
            ]);
        }
        for argument in &import.arguments.bounds {
            // A bound written alone, as `<sce:bound-arg bound>` writes it:
            // the bracket's text without the bracket.
            let bracket = argument.bound.to_string();
            let written = bracket
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
                .unwrap_or(&bracket);
            out.line_of(vec![
                Part::Word(Word::BoundArg),
                Part::Text(format!("{}: {written}", text(&argument.name))),
            ]);
        }
        for argument in &import.arguments.algorithms {
            out.line_of(vec![
                Part::Word(Word::AlgorithmArg),
                Part::Text(format!(
                    "{}: {}",
                    text(&argument.name),
                    text(&argument.alias)
                )),
            ]);
        }
    });
}

fn render_test_vector(tv: &TestVector, out: &mut Out<'_>) {
    // One word per argument, `<param>=<kind>:<literal>`, then the expected
    // value as one word too: a text is the one value here that may hold a
    // space, and [`word`] keeps it to one word, so the reader splits the line
    // on whitespace and finds `->` as the one word it is.
    let mut words: Vec<String> = tv
        .args
        .iter()
        .map(|arg| {
            format!(
                "{}={}",
                text(&arg.param),
                vector_word(&arg.value, &arg.value_text)
            )
        })
        .collect();
    words.push("->".to_string());
    words.push(vector_word(&tv.value, &tv.value_text));
    // ⚠ `source_line` is printed although it is a position, not
    // behaviour. Unlike every other position in the IR it is NOT named
    // `source_location`, so a round-trip comparison that strips that one
    // key by name would still see this field differ. Printing it keeps
    // the rendering total and keeps the strip list at exactly one key;
    // the alternative — a second key in the strip list — is the
    // hand-kept exclusion list this design exists to avoid.
    out.line_of(vec![
        Part::Word(Word::Test),
        Part::Text(format!("{} @line {}", words.join(" "), tv.source_line)),
    ]);
}

/// One value of a test-vector row as one word, `<kind>:<literal>`: a number
/// as the author spelled it (`written`, an expected result being written in
/// hex), a byte string in hex, a text through [`word`].
fn vector_word(value: &TestVectorValue, written: &str) -> String {
    match value {
        TestVectorValue::Bool(b) => format!("bool:{b}"),
        TestVectorValue::Uint(v) => format!(
            "uint:{}",
            word(&crate::source_literal::as_written(written, v))
        ),
        TestVectorValue::Int(v) => format!(
            "int:{}",
            word(&crate::source_literal::as_written(written, v))
        ),
        TestVectorValue::Text(s) => format!("text:{}", word(s)),
        TestVectorValue::Bytes(bytes) => format!(
            "bytes:0x{}",
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
        ),
    }
}

// ── Procedure ──────────────────────────────────────────────────

fn render_procedure(m: &ProcedureModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Procedure),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Initial),
        Part::Text(text(&m.initial).into_owned()),
    ]);

    out.nested(|out| {
        for f in &m.inputs {
            render_field(f, out);
        }
        for f in &m.internals {
            render_field(f, out);
        }
        for h in &m.helpers {
            render_helper(h, out);
        }
        for s in &m.states {
            render_state(s, out);
        }
    });

    out.nodes
}

/// One `<data>` field, with every clause the model carries.
///
/// `direction` is printed as the leading keyword rather than inferred
/// from which list the field came out of: the two agree today, and a
/// rendering that relies on them continuing to agree would be a
/// rendering that stops being total the day they do not.
fn render_field(f: &ForgeField, out: &mut Out<'_>) {
    render_typed_field(f, &f.sce_type.as_attr(), out);
}

/// [`render_field`] for a field whose type is spelled `ty`: an event schema's
/// field may be optional (docs/adr/0055), and is written as `optional<T>`.
fn render_typed_field<T>(f: &ForgeField<T>, ty: &str, out: &mut Out<'_>) {
    let dir = match f.direction {
        Direction::In => "in",
        Direction::Out => "out",
        Direction::Internal => "internal",
    };
    let mut line = format!("{} {}: {}", dir, text(&f.id), ty);
    if let Some(max) = f.max_size {
        let _ = write!(line, " max-size {max}");
    }
    if let Some(q) = &f.quantity {
        let _ = write!(
            line,
            " quantity {} {} {}",
            q.scale,
            q.offset,
            word(&q.unit.to_string())
        );
    }
    // Each attribute as its own clause, so a retained field reads
    // `retain <scope> initial <value>` exactly as it always has, and a
    // field carrying only one of the two is shown with that one rather
    // than dropped from the page.
    if let Some(scope) = &f.retain {
        let _ = write!(line, " retain {}", word(scope));
    }
    if let Some(initial) = &f.initial {
        let _ = write!(line, " initial {}", word(initial));
    }
    // A field a later revision of its event schema added, and what a
    // delivery that lacks it takes: each its own clause. The default is
    // written quoted, as a JSON string of the text the author wrote: a
    // string field's default may be empty, or `=`, and a bare word could
    // spell neither.
    if let Some(since) = f.since {
        let _ = write!(line, " since {since}");
    }
    // The revision that widened an optional field from its present type
    // (docs/adr/0055, section 6), its own clause.
    if let Some(widened) = f.optional_since {
        let _ = write!(line, " optional-since {widened}");
    }
    if let Some(default) = &f.default {
        let quoted = serde_json::to_string(default).expect("a string is JSON");
        let _ = write!(line, " default {}", word(&quoted));
    }
    // How a field is redacted where a record of its schema is written to a
    // durable log (docs/adr/0109, D14), its own clause.
    if let Some(mark) = f.sensitivity {
        let _ = write!(line, " sensitivity {}", mark.name());
    }
    // The field an entry of the event journal holds from, its valid time
    // (`sce:valid-time="from"`, docs/adr/0114, D5), a clause of two words.
    if f.valid_time {
        line.push_str(" valid-time from");
    }
    // A field that holds a slot a pool lent in place of its bytes
    // (docs/adr/0111, D7), a clause of one word.
    if f.lent {
        line.push_str(" lent");
    }
    if !f.default_covers.is_empty() {
        let covers: Vec<String> = f.default_covers.iter().map(|c| word(c)).collect();
        let _ = write!(line, " default-covers {}", covers.join(" "));
    }
    // ⚠ LAST, and that is the grammar, not a preference. The expression
    // is the line's one free-text value: the reader takes everything
    // after the first ` = ` as the expression, so a clause written
    // after it is a clause the reader never sees — the silent loss this
    // pair exists to detect. Written first, as it was, `internal c:
    // uint16 = 0 retain nvm initial 7` read back with the expression
    // `0 retain nvm initial 7` and no retention.
    //
    // ⚠⚠ That is not hypothetical, and it is worth saying which
    // measurement covers what. No AUTHORED document in the tree carries
    // an expression beside another clause, which is why the corpus
    // sweep never went red. A model can, and one fixture already did —
    // `forge_pseudo_render::a_procedure_renders_every_form_it_can_carry`
    // pinned that exact line, so the old order was being asserted as
    // correct while it was unreadable.
    if let Some(expr) = &f.expr {
        let _ = write!(line, " = {}", text(expr));
    }
    out.line(&line);
}

fn render_helper(h: &ProcedureHelper, out: &mut Out<'_>) {
    let args: Vec<String> = h.args.iter().map(SceType::as_attr).collect();
    let mut line = format!(
        "helper {}({}) -> {}",
        text(&h.name),
        args.join(", "),
        h.returns.as_attr()
    );
    if let Some(max) = h.returns_max_size {
        let _ = write!(line, " returns-max {max}");
    }
    out.line(&line);
}

fn render_state(s: &ProcedureState, out: &mut Out<'_>) {
    let keyword = if s.is_final { Word::Final } else { Word::State };
    out.line_of(vec![
        Part::Word(keyword),
        Part::Text(text(&s.id).into_owned()),
        Part::Glued(":".into()),
    ]);
    out.nested(|out| {
        for send in &s.on_entry_sends {
            // A block when it carries anything past the service:
            // `subfunc`, `addr` and `payload` are author expressions,
            // and three free-text values on one line have no
            // unambiguous split.
            let clauses: Vec<(&str, String)> = [
                ("subfunc", send.subfunc.clone()),
                ("addr", send.addr.clone()),
                ("payload", send.payload.clone()),
                (
                    "response-max",
                    send.response_max_size.map(|n| n.to_string()),
                ),
            ]
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| (k, v)))
            .collect();

            if clauses.is_empty() {
                out.line_of(vec![
                    Part::Word(Word::Send),
                    Part::Text(text(&send.service).into_owned()),
                ]);
            } else {
                out.line_of(vec![
                    Part::Word(Word::Send),
                    Part::Text(text(&send.service).into_owned()),
                    Part::Glued(":".into()),
                ]);
                out.nested(|out| {
                    for (name, value) in clauses {
                        out.line(&format!("{name} {}", text(&value)));
                    }
                });
            }
        }
        for t in &s.transitions {
            render_transition(t, out);
        }
        for p in &s.done_params {
            out.line_of(vec![
                Part::Word(Word::Done),
                Part::Text(format!("{} = {}", text(&p.name), text(&p.expr))),
            ]);
        }
    });
}

fn render_transition(t: &ProcedureTransition, out: &mut Out<'_>) {
    let mut line = Vec::new();
    // An eventless transition is the bare arrow: `on` with no event
    // would read as an event named by the empty string.
    if let Some(e) = &t.event {
        line.push(Part::Word(Word::On));
        line.push(Part::Text(text(e).into_owned()));
    }
    line.push(Part::Word(Word::Arrow));
    line.push(Part::Text(text(&t.target).into_owned()));
    // The guard goes LAST, after the target, because it is the only
    // free-text value on the line and the rule puts those at the end.
    // Written before the arrow, a condition containing ` -> ` would
    // decide where the line breaks — none of the 232 conditions in
    // this tree does, and the rule is not a bet on that.
    if let Some(c) = &t.cond {
        line.push(Part::Word(Word::When));
        line.push(Part::Text(text(c).into_owned()));
    }
    out.line_of(line);

    out.nested(|out| {
        for a in &t.assigns {
            out.line(&format!("{} = {}", text(&a.location), text(&a.expr)));
        }
    });
}

// ── Declarative kinds ──────────────────────────────────────────
//
// Each of these is its whole document: the model carries what the
// author wrote and nothing a backend derived, which is why the
// rendering is a transcription rather than a walk. `render_field` is
// shared with the procedure above for the same reason the review table
// shares its row type — two spellings of one field is how they drift.

fn render_condition(m: &ConditionModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Condition),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        for f in &m.inputs {
            render_field(f, out);
        }
        out.line_of(vec![
            Part::Word(Word::When),
            Part::Text(text(&m.expr).into_owned()),
        ]);
    });
    out.nodes
}

fn render_transform(m: &TransformModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Transform),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        for f in m.inputs.iter().chain(&m.outputs) {
            render_field(f, out);
        }
    });
    out.nodes
}

fn render_validator(m: &ValidatorModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Validator),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        for f in &m.inputs {
            render_field(f, out);
        }
        for r in &m.rules.ranges {
            // Each bound as the author spelled it: a reviewer holds the page
            // against the document, and `0x00` is not found as `0`.
            let mut line = format!("range {}", text(&r.id));
            if let Some(v) = &r.min {
                let _ = write!(
                    line,
                    " min {}",
                    text(&crate::source_literal::as_written(&r.min_text, v))
                );
            }
            if let Some(v) = &r.max {
                let _ = write!(
                    line,
                    " max {}",
                    text(&crate::source_literal::as_written(&r.max_text, v))
                );
            }
            out.line(&line);
        }
        for r in &m.rules.rate_of_changes {
            out.line(&format!(
                "rate {} max-delta {} interval {}ms",
                text(&r.id),
                text(&r.max_delta),
                r.sample_interval_ms
            ));
        }
        if let Some(p) = &m.rules.plausibility {
            out.line(&format!("plausibility {}", text(p)));
        }
    });
    out.nodes
}

/// ```text
/// event-schema <name> event <event>
///   payload none                    (the specification: no data)
///   unresolved <id>                 (the datamodel's open markers)
///     reason <text>
///   in <field>: <type>              (the fields, if it has any)
/// ```
///
/// ⚠ What a schema with no field says about having none is written before
/// its fields, and always: a page that showed only `event-schema X event Y`
/// would read as an event that carries nothing, when the specification may
/// have left that open.
fn render_event_schema(m: &EventSchemaModel) -> Result<Vec<Node>, Unsupported> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::EventSchema),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Event),
        Part::Text(text(&m.event_name).into_owned()),
    ]);
    out.nested(|out| {
        // Which revision of the schema this is, when the document says: the
        // fields a later revision added carry `since` against it.
        if let Some(revision) = m.revision {
            out.line(&format!("revision {revision}"));
        }
        if m.payload_none {
            out.line_of(vec![Part::Word(Word::Payload), Part::Word(Word::None)]);
        }
        out.traceability(&Traced {
            req: &[],
            provenance: &[],
            unresolved: &m.datamodel_markers,
        });
        // A field's type as the one type grammar spells it, every bound in its
        // bracket (docs/adr/0086).
        // A field of a link's handle type is written as its type is
        // (docs/adr/0111, amendment of 2026-12-14), not as the record it is
        // held in.
        for f in &m.fields {
            let written = match &f.link {
                Some(alias) => format!("{}{alias}", crate::model::LINK_TYPE_PREFIX),
                None => f.sce_type.to_string(),
            };
            render_typed_field(f, &written, out);
        }
    });
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature("event-schema", gap));
    }
    Ok(out.nodes)
}

fn render_enum(m: &EnumModel) -> Vec<Node> {
    let mut out = Out::new();
    // ⚠ The first kind decomposed into words. The colon stays inside
    // the text part on purpose: it is this construct's punctuation, and
    // a shape that placed it would have to know which construct it was
    // looking at — see `crate::forge::page`.
    let mut head = vec![
        Part::Word(Word::Enum),
        Part::Text(format!(
            "{}: {}",
            text(&m.name),
            m.underlying_type.as_attr()
        )),
    ];
    if m.strict_variants {
        head.push(Part::Word(Word::Strict));
    }
    out.line_of(head);
    out.nested(|out| {
        // Which revision of the enum this is, when the document says: the
        // variants a later revision added carry `since` against it
        // (docs/adr/0044).
        if let Some(revision) = m.revision {
            out.line(&format!("revision {revision}"));
        }
        for v in &m.variants {
            // `source_line` is printed for the reason the algorithm's
            // test vector prints its own: it is a position that does NOT
            // travel under the `source_location` key, so a round trip
            // stripping that one key would still see it differ.
            // The author's spelling, not the number: a wire key is
            // written in hex wherever the protocol's table is, and a
            // reviewer checking the page against that table looks for
            // `0x10`. See `crate::source_literal`.
            // A text of the variant's own follows the value, before the line
            // (docs/adr/0015); its punctuation is part of the text, as `=` is.
            let own_text = v
                .text
                .as_deref()
                .map(|t| format!(" text {}", text(t)))
                .unwrap_or_default();
            // The revision that added the variant follows its text.
            let since = v
                .since
                .map(|since| format!(" since {since}"))
                .unwrap_or_default();
            let mut parts = vec![
                Part::Word(Word::Variant),
                Part::Text(format!(
                    "{} = {}{own_text}{since}",
                    text(&v.name),
                    text(&crate::source_literal::as_written(&v.value_text, v.value))
                )),
            ];
            if let Some(l) = v.source_line {
                parts.push(Part::Word(Word::AtLine));
                parts.push(Part::Text(l.to_string()));
            }
            out.line_of(parts);
        }
    });
    out.nodes
}

fn render_timer(m: &TimerModel) -> Vec<Node> {
    let mut out = Out::new();
    let mut head = format!(
        "timer {} period {}us fire {}",
        text(&m.name),
        m.period_us,
        text(&m.fire_event)
    );
    if let Some(e) = &m.reset_on_event {
        let _ = write!(head, " reset-on {}", text(e));
    }
    if let Some(s) = &m.cancel_on_state_exit {
        let _ = write!(head, " cancel-on-exit {}", text(s));
    }
    out.line(&head);
    out.nodes
}

/// An `f64` as the shortest text that reads back as the same value.
///
/// ⚠ This is deterministic but NOT the author's spelling: a breakpoint
/// written `1.0` prints as `1`, because the model holds an `f64` and the
/// literal's text was already gone before this module saw it. Same
/// class as an enum variant written `0x10` arriving as `16`. It costs
/// nothing under a model-level round trip and it costs a reviewer
/// something, which is why it is written down rather than left to be
/// rediscovered.
fn num(v: f64) -> String {
    format!("{v}")
}

fn render_filter(m: &FilterModel) -> Vec<Node> {
    let mut out = Out::new();
    let kind = match m.filter_type {
        FilterType::MovingAverage => Word::MovingAverage,
        FilterType::LowPass => Word::LowPass,
        FilterType::Debounce => Word::Debounce,
    };
    let mut head = vec![
        Part::Word(Word::Filter),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(kind),
    ];
    if let Some(w) = m.window {
        head.push(Part::Word(Word::Window));
        head.push(Part::Text(w.to_string()));
    }
    if let Some(a) = m.alpha {
        head.push(Part::Word(Word::Alpha));
        head.push(Part::Text(num(a)));
    }
    out.line_of(head);
    out.nested(|out| {
        render_field(&m.input, out);
        render_field(&m.output, out);
    });
    out.nodes
}

fn render_observer(m: &ObserverModel) -> Vec<Node> {
    let mut out = Out::new();
    // ⚠ The first composite head taken apart. `write!`-ing clause after
    // clause onto one string is what let a value decide where a clause
    // ended — the `while` head was doing exactly that. As parts, a
    // clause is a word and its value, and a value carrying the next
    // clause's word cannot move the boundary.
    let mut head = vec![
        Part::Word(Word::Observer),
        Part::Text(text(&m.name).into_owned()),
    ];
    if let Some(d) = &m.event_domain {
        head.push(Part::Word(Word::Domain));
        head.push(Part::Text(text(d).into_owned()));
    }
    out.line_of(head);
    out.nested(|out| {
        for f in &m.inputs {
            render_field(f, out);
        }
        for mon in &m.monitors {
            // A BLOCK, not a line. `enter` and `leave` carry author
            // expressions, and two free-text values on one line have no
            // unambiguous split: an expression containing the word
            // `leave` would decide where the line breaks. One free-text
            // value per line, at the end of it, is the rule this whole
            // grammar follows — measured over 587 documents, the tokens
            // that do occur inside authored strings (` = `, ` to `,
            // ` with `) are exactly the ones that sit beside free text.
            // ⚠ The colon rides in the text part, as the module note in
            // `page` says: it is this construct's punctuation, and a
            // shape that placed it would have to know the construct.
            out.line_of(vec![
                Part::Word(Word::Monitor),
                Part::Text(format!("{}:", text(&mon.id))),
            ]);
            out.nested(|out| {
                out.line(&format!("on-enter {}", text(&mon.on_enter)));
                if let Some(e) = &mon.on_leave {
                    out.line(&format!("on-leave {}", text(e)));
                }
                out.line(&format!("enter {}", text(&mon.enter_expr)));
                if let Some(e) = &mon.leave_expr {
                    out.line(&format!("leave {}", text(e)));
                }
            });
        }
    });
    out.nodes
}

fn render_interpolation(m: &InterpolationModel) -> Vec<Node> {
    let mut out = Out::new();
    let method = match m.method {
        InterpolationMethod::Linear => Word::Linear,
        InterpolationMethod::Bilinear => Word::Bilinear,
    };
    let oob = match m.out_of_bounds {
        OutOfBounds::Clamp => Word::Clamp,
        OutOfBounds::Extrapolate => Word::Extrapolate,
        OutOfBounds::Error => Word::Error,
    };
    out.line_of(vec![
        Part::Word(Word::Interpolation),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Method),
        Part::Word(method),
        Part::Word(Word::OutOfBounds),
        Part::Word(oob),
    ]);
    out.nested(|out| {
        for f in &m.inputs {
            render_field(f, out);
        }
        render_field(&m.output, out);
        for a in &m.axes {
            let bps: Vec<String> = a.breakpoints.iter().copied().map(num).collect();
            out.line(&format!(
                "axis {} breakpoints {}",
                text(&a.input_id),
                bps.join(" ")
            ));
        }
        let vals: Vec<String> = m.values.iter().copied().map(num).collect();
        out.line(&format!("values {}", vals.join(" ")));
    });
    out.nodes
}

fn render_bounded_collection(m: &BoundedCollectionModel) -> Vec<Node> {
    let mut out = Out::new();
    let capacity = match &m.capacity {
        CapacitySource::DeployKey { key } => format!("deploy-key {}", text(key)),
        CapacitySource::CompileConst { value } => format!("const {value}"),
    };
    let overflow = match m.on_overflow {
        OverflowPolicy::DiagnosticEvent => "diagnostic-event",
        OverflowPolicy::Reject => "reject",
        OverflowPolicy::OldestWins => "oldest-wins",
    };
    let ordering = match m.ordering {
        CollectionOrdering::Insertion => "insertion",
        CollectionOrdering::SortedByIndex => "sorted-by-index",
    };
    let concurrency = match m.concurrency {
        ConcurrencyMode::SingleWriter => "single-writer",
        ConcurrencyMode::MultiWriter => "multi-writer",
    };
    let mut head = format!(
        "bounded-collection {} of {} capacity {capacity} overflow {overflow}",
        text(&m.name),
        text(&m.element_type)
    );
    let _ = write!(head, " ordering {ordering} concurrency {concurrency}");
    if let Some(ix) = &m.index_by {
        let _ = write!(head, " index-by {}", text(ix));
    }
    out.line(&head);
    out.nodes
}

/// A queue is one head line, as a bounded collection is: what it carries,
/// who works its two sides, the progress it promises, and where it keeps its
/// elements.
fn render_queue(m: &QueueModel) -> Vec<Node> {
    let mut out = Out::new();
    let cardinality = |c: QueueCardinality| match c {
        QueueCardinality::One => "one",
        QueueCardinality::Many => "many",
    };
    let progress = |p: QueueProgress| match p {
        QueueProgress::WaitFree => "wait-free",
        QueueProgress::LockFree => "lock-free",
        QueueProgress::Blocking => "blocking",
    };
    let source = |c: &CapacitySource| match c {
        CapacitySource::DeployKey { key } => format!("deploy-key {}", text(key)),
        CapacitySource::CompileConst { value } => format!("const {value}"),
    };
    let storage = match &m.storage {
        QueueStorage::Bounded { capacity } => format!("bounded capacity {}", source(capacity)),
        QueueStorage::Segmented {
            segment,
            allocator_progress,
        } => format!(
            "segmented segment {segment} allocator-progress {}",
            progress(*allocator_progress)
        ),
        QueueStorage::Intrusive => "intrusive".to_string(),
    };
    let mut head = format!(
        "queue {} of {} producers {} consumers {} progress {} {storage}",
        text(&m.name),
        text(&m.element_type),
        cardinality(m.producers),
        cardinality(m.consumers),
        progress(m.progress),
    );
    if let Some(participants) = &m.participants {
        let _ = write!(head, " participants {}", source(participants));
    }
    // ADR 0157 D2: each only where the document departs from the default.
    if !m.on_full.is_refuse() {
        let _ = write!(head, " on-full {}", m.on_full.word());
    }
    if let Some(fullness) = m.fullness {
        let _ = write!(head, " fullness {}", fullness.word());
    }
    if m.closable {
        head.push_str(" closable");
    }
    if m.sharing == QueueSharing::Owner {
        head.push_str(" sharing owner");
    }
    out.line(&head);
    out.nodes
}

/// A broadcast log is one head line, as a queue is: what it carries, how many
/// producers write it, the progress it promises, and how many of the latest
/// entries a reader may rely on.
fn render_broadcast_log(m: &BroadcastLogModel) -> Vec<Node> {
    let mut out = Out::new();
    let producers = match m.producers {
        QueueCardinality::One => "one",
        QueueCardinality::Many => "many",
    };
    let progress = match m.progress {
        QueueProgress::WaitFree => "wait-free",
        QueueProgress::LockFree => "lock-free",
        QueueProgress::Blocking => "blocking",
    };
    let retention = match &m.retention {
        CapacitySource::DeployKey { key } => format!("deploy-key {}", text(key)),
        CapacitySource::CompileConst { value } => format!("const {value}"),
    };
    out.line(&format!(
        "broadcast-log {} of {} producers {producers} progress {progress} retention {retention}",
        text(&m.name),
        text(&m.element_type),
    ));
    out.nodes
}

// ── Feature model ──────────────────────────────────────────────

/// A feature model: one line per feature, in document order, with what it
/// requires. A feature name has no space (its grammar admits none), so each
/// name is one word wherever it stands.
fn render_feature_model(m: &FeaturesModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::FeatureModel),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        for feature in &m.features {
            let mut line = format!("feature {}", text(&feature.name));
            if !feature.requires.is_empty() {
                let required: Vec<_> = feature.requires.iter().map(|r| text(r)).collect();
                let _ = write!(line, " requires {}", required.join(" "));
            }
            out.line(&line);
        }
    });
    out.nodes
}

// ── Properties and exploration ─────────────────────────────────

/// What a properties or an exploration document named `name` is of, as the
/// head of its rendering says it: the machine's document, or the deployment's
/// YAML after the word that says it is one (docs/adr/0214, D7 and D8).
fn subject_text(name: &str, subject: Option<JudgedSubject<'_>>) -> String {
    match subject {
        Some(JudgedSubject::Deployment(src)) => {
            format!("{} of deployment {}", text(name), text(src))
        }
        Some(JudgedSubject::Machine(src)) => format!("{} of {}", text(name), text(src)),
        None => text(name).into_owned(),
    }
}

/// A properties document (docs/adr/0115, D15): the machine it is of, or the
/// deployment (docs/adr/0214, D8) with each contract and each discharge it
/// names (D9), each observer, then the assumptions and the guarantees, one
/// property per line with its form and its name, a statement of two runs
/// (docs/adr/0151, D7 and D10) after the guarantee's properties. A
/// condition is free text, so each is the last value of a line of its own: a
/// form with one condition writes it after the name, and a form with two
/// writes each under it.
fn render_properties(m: &PropertiesModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Properties),
        Part::Text(subject_text(&m.name, m.subject())),
    ]);
    out.nested(|out| {
        for contract in &m.contracts {
            out.line(&format!(
                "contract {} {}",
                text(&contract.machine),
                text(&contract.properties)
            ));
        }
        for discharge in &m.discharges {
            out.line(&format!(
                "discharge {} of {} by {} of {}",
                text(&discharge.assume),
                text(&discharge.of),
                text(&discharge.by),
                text(&discharge.from)
            ));
        }
        for observer in &m.observers {
            out.line(&format!(
                "observer {} {}",
                text(&observer.id),
                text(&observer.src)
            ));
        }
        for (block, properties) in [
            (Word::Assume, &m.assumptions),
            (Word::Guarantee, &m.guarantees),
        ] {
            let arrival = block == Word::Assume && m.arrives_settled;
            // docs/adr/0151, D7 and D10: a statement of two runs is guaranteed.
            let statements: &[_] = if block == Word::Guarantee {
                &m.noninterference
            } else {
                &[]
            };
            if properties.is_empty() && !arrival && statements.is_empty() {
                continue;
            }
            out.line_of(vec![Part::Word(block)]);
            out.nested(|out| {
                if arrival {
                    out.line("arrival when settled");
                }
                for property in properties {
                    render_property(out, property);
                }
                for statement in statements {
                    match &statement.view {
                        Some(view) => out.line(&format!(
                            "noninterference {} view {}",
                            text(&statement.req),
                            text(view)
                        )),
                        None => out.line(&format!("noninterference {}", text(&statement.req))),
                    }
                }
            });
        }
        // docs/adr/0115, D16: each invariant of the machine's own state,
        // apart from the guarantees, its condition the last value of its line.
        for invariant in &m.invariants {
            out.line(&format!(
                "invariant {} cond {}",
                text(&invariant.id),
                text(&invariant.cond)
            ));
        }
        if let Some(refinement) = &m.refinement {
            render_refinement(out, refinement);
        }
    });
    out.nodes
}

/// The refinement of [`render_properties`] (docs/adr/0156, D6): the promise
/// and its specification, one line per map with each case under it, then
/// each prophecy and each clause. A value is the last of its line.
fn render_refinement(out: &mut Out<'_>, refinement: &PropertyRefinement) {
    out.line_of(vec![
        Part::Word(Word::Refines),
        Part::Text(format!(
            "{} {} spec {}",
            text(&refinement.req),
            text(&refinement.src),
            text(&refinement.spec)
        )),
    ]);
    let value = |value: &RefinementValue| match value {
        RefinementValue::Expr(expr) => format!("expr {}", text(expr)),
        RefinementValue::Text(written) => format!("value {}", text(written)),
    };
    out.nested(|out| {
        for map in &refinement.maps {
            if map.cases.is_empty() {
                out.line_of(vec![
                    Part::Word(Word::Map),
                    Part::Text(format!("{} {}", text(&map.name), value(&map.otherwise))),
                ]);
                continue;
            }
            out.line_of(vec![
                Part::Word(Word::Map),
                Part::Text(text(&map.name).into_owned()),
            ]);
            out.nested(|out| {
                for case in &map.cases {
                    out.line_of(vec![
                        Part::Word(Word::Case),
                        Part::Word(Word::When),
                        Part::Text(text(&case.when).into_owned()),
                    ]);
                    out.nested(|out| out.line(&value(&case.then)));
                }
                out.line(&format!("otherwise {}", value(&map.otherwise)));
            });
        }
        for prophecy in &refinement.prophecies {
            out.line_of(vec![
                Part::Word(Word::Prophecy),
                Part::Text(text(&prophecy.id).into_owned()),
            ]);
            out.nested(|out| {
                out.line(&format!("predicts {}", text(&prophecy.predicts)));
                if let Some(when) = &prophecy.when {
                    out.line(&format!("when {}", text(when)));
                }
            });
        }
        for clause in &refinement.clauses {
            out.line(&format!("clause {}", text(&clause.action)));
        }
    });
}

/// One property of [`render_properties`].
fn render_property(out: &mut Out<'_>, property: &Property) {
    let head = format!("{} {}", property.form.element(), text(&property.req));
    match &property.form {
        PropertyForm::Always { cond }
        | PropertyForm::Step { cond }
        | PropertyForm::Possible { cond, from: None } => {
            out.line(&format!("{head} cond {}", text(cond)));
        }
        // docs/adr/0115, D9: a line carries one condition, and last, so a
        // possibility asked from a condition nests both, as a leads-to does.
        PropertyForm::Possible {
            cond,
            from: Some(from),
        } => {
            out.line_of(vec![
                Part::Word(Word::Possible),
                Part::Text(text(&property.req).into_owned()),
            ]);
            out.nested(|out| {
                out.line(&format!("from {}", text(from)));
                out.line(&format!("cond {}", text(cond)));
            });
        }
        PropertyForm::Recurs { cond, unless } => {
            out.line_of(vec![
                Part::Word(Word::Recurs),
                Part::Text(text(&property.req).into_owned()),
            ]);
            out.nested(|out| {
                out.line(&format!("cond {}", text(cond)));
                if let Some(unless) = unless {
                    out.line(&format!("unless {}", text(unless)));
                }
            });
        }
        PropertyForm::LeadsTo { from, to } => {
            out.line_of(vec![
                Part::Word(Word::LeadsTo),
                Part::Text(text(&property.req).into_owned()),
            ]);
            out.nested(|out| {
                out.line(&format!("from {}", text(from)));
                out.line(&format!("to {}", text(to)));
            });
        }
    }
}

/// An exploration document (docs/adr/0115, D15): the machine it explores, the
/// features it is built with where it names them, the most events that come
/// from outside where it names them, one line per event that may come with a
/// line under it per value its data may be and per origin it may come with
/// (docs/adr/0214, the amendment of 2026-12-09, S14), and the values each
/// `<data>` the deployment supplies or the host samples may hold and the
/// records each verified payload may read as. Each line that opens a block
/// names the word a shape closes it with. An exploration of a
/// deployment (docs/adr/0214, D7) says in their place each member with the
/// exploration it is judged alone with, and the most events a wire holds,
/// the most entries a journal holds (D5) and the most changes a causal
/// group holds (D6) where it names them, or that it is composed (D9). What
/// may come to a child session is a block of its own after the machine's,
/// which names the child (docs/adr/0261, D4).
fn render_exploration(m: &ExplorationModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Exploration),
        Part::Text(subject_text(&m.name, m.subject())),
    ]);
    if m.deployment.is_some() {
        out.nested(|out| {
            for member in &m.members {
                out.line(&format!(
                    "member {} {}",
                    text(&member.machine),
                    text(&member.exploration)
                ));
            }
            if let Some(most) = m.wire {
                out.line(&format!("wire most {most}"));
            }
            if let Some(most) = m.journal {
                out.line(&format!("journal most {most}"));
            }
            if let Some(most) = m.group {
                out.line(&format!("group most {most}"));
            }
            if m.composed {
                out.line("composed");
            }
        });
        return out.nodes;
    }
    out.nested(|out| {
        match &m.features {
            Some(features) if features.is_empty() => out.line("built with no feature"),
            Some(features) => out.line(&format!("built with {}", text(&features.join(" ")))),
            None => {}
        }
        if !m.host_processors.is_empty() {
            out.line(&format!(
                "host serves {}",
                text(&m.host_processors.join(" "))
            ));
        }
        render_outside(
            out,
            None,
            m.most,
            (m.outside.as_slice(), &m.payloads, &m.origins),
        );
        for child in &m.children {
            render_outside(
                out,
                Some(&child.invoke),
                child.most,
                (child.outside.as_slice(), &child.payloads, &[]),
            );
        }
        for (word, data) in m
            .deployed
            .iter()
            .map(|data| (Word::Deployed, data))
            .chain(m.sampled.iter().map(|data| (Word::Sampled, data)))
            .chain(m.decoded.iter().map(|data| (Word::Decoded, data)))
        {
            out.line_of(vec![
                Part::Word(word),
                Part::Text(text(&data.name).into_owned()),
            ]);
            out.nested(|out| {
                for value in &data.values {
                    out.line(&format!("value {}", text(value)));
                }
            });
        }
    });
    out.nodes
}

/// What may come from outside to the machine, or to the child `invoke` names,
/// and the most that comes: each event with a line under it per value its
/// data may be and per origin it may come with.
fn render_outside(
    out: &mut Out,
    invoke: Option<&str>,
    most: Option<u32>,
    (events, payloads, origins): (&[String], &[ExploredValues], &[ExploredOrigins]),
) {
    let said: Vec<String> = invoke
        .map(|invoke| format!("of child {}", text(invoke)))
        .into_iter()
        .chain(most.map(|most| format!("most {most}")))
        .collect();
    let mut opened = vec![Part::Word(Word::Outside)];
    if !said.is_empty() {
        opened.push(Part::Text(said.join(" ")));
    }
    out.line_of(opened);
    out.nested(|out| {
        for event in events {
            out.line_of(vec![
                Part::Word(Word::Event),
                Part::Text(text(event).into_owned()),
            ]);
            let values = payloads
                .iter()
                .find(|data| data.name == *event)
                .map_or(&[] as &[String], |data| data.values.as_slice());
            let origins = origins
                .iter()
                .find(|named| named.name == *event)
                .map_or(&[] as &[String], |named| named.origins.as_slice());
            out.nested(|out| {
                for value in values {
                    out.line(&format!("value {}", text(value)));
                }
                // The empty origin, `<sce:origin/>`, the one an event that
                // comes from no sender reads, is the word alone.
                for origin in origins {
                    if origin.is_empty() {
                        out.line("origin");
                    } else {
                        out.line(&format!("origin {}", text(origin)));
                    }
                }
            });
        }
    });
}

// ── View ───────────────────────────────────────────────────────

/// A view (docs/adr/0151, D1 and D5): its viewer, each table with who may
/// read a row, then its query, one line per operator in the order written,
/// and its result; or each relation and its rewrite.
fn render_view(m: &ViewModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::View),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        if let Some(viewer) = &m.viewer {
            out.line(&format!("viewer {}", text(&viewer.of.to_string())));
        }
        for param in &m.params {
            out.line_of(vec![
                Part::Word(Word::Param),
                Part::Text(format!(
                    "{} type {}",
                    text(&param.name),
                    text(&param.ty.to_string())
                )),
            ]);
            if let Some(visible) = &param.visible {
                out.nested(|out| {
                    out.line_of(vec![
                        Part::Word(Word::Visible),
                        Part::Text(format!(
                            "{} {}",
                            text(&visible.relations),
                            text(&visible.relation)
                        )),
                    ]);
                });
            }
        }
        for table in &m.tables {
            let source = match &table.source {
                ViewTableSource::Type(ty) => format!("type {}", text(&ty.to_string())),
                ViewTableSource::View(alias) => format!("view {}", text(alias)),
            };
            out.line_of(vec![
                Part::Word(Word::Table),
                Part::Text(format!("{} {source}", text(&table.name))),
            ]);
            out.nested(|out| match &table.visibility {
                Some(ViewVisibility::Public) => out.line("public"),
                Some(ViewVisibility::Relation {
                    relations,
                    relation,
                    object,
                    at,
                }) => {
                    out.line_of(vec![
                        Part::Word(Word::Visible),
                        Part::Text(format!(
                            "{} {} object {}",
                            text(relations),
                            text(relation),
                            text(object)
                        )),
                    ]);
                    if let Some(at) = at {
                        out.nested(|out| out.line(&format!("at {}", text(at))));
                    }
                }
                None => {}
            });
        }
        match &m.body {
            ViewBody::Query(query) => render_view_query(out, query),
            ViewBody::Relations { relations } => {
                for relation in relations {
                    out.line_of(vec![
                        Part::Word(Word::Relation),
                        Part::Text(format!(
                            "{}#{}",
                            text(&relation.object),
                            text(&relation.name)
                        )),
                    ]);
                    out.nested(|out| render_rewrite(out, &relation.rewrite));
                }
            }
        }
    });
    out.nodes
}

/// The operators of a query, each a line, and its result.
fn render_view_query(out: &mut Out<'_>, query: &ViewQuery) {
    out.line(&format!(
        "from {} as {}",
        text(&query.from.table),
        text(&query.from.alias)
    ));
    for step in &query.steps {
        match step {
            ViewStep::Join(join) => {
                let kind = match join.kind {
                    ViewJoinKind::Inner => "join",
                    ViewJoinKind::Left => "left join",
                };
                out.line(&format!(
                    "{kind} {} as {} on {}",
                    text(&join.table),
                    text(&join.alias),
                    text(&join.on)
                ));
            }
            ViewStep::Where(filter) => out.line(&format!("where {}", text(&filter.cond))),
        }
    }
    let field = |out: &mut Out<'_>, word: &str, field: &ViewOutputField| {
        out.line(&format!(
            "{word} {} {}",
            text(&field.name),
            text(&field.expr)
        ));
    };
    match &query.shape {
        ViewShape::Group(group) => {
            out.line_of(vec![
                Part::Word(Word::GroupBy),
                Part::Text(text(&group.by.join(", ")).into_owned()),
            ]);
            out.nested(|out| {
                for output in &group.outputs {
                    match output {
                        ViewGroupOutput::Field(f) => field(out, "field", f),
                        ViewGroupOutput::Count { name, .. } => {
                            out.line(&format!("count {}", text(name)))
                        }
                        ViewGroupOutput::Sum(f) => field(out, "sum", f),
                        ViewGroupOutput::Min(f) => field(out, "min", f),
                        ViewGroupOutput::Max(f) => field(out, "max", f),
                        ViewGroupOutput::Nest(nest) => {
                            out.line_of(vec![
                                Part::Word(Word::Nest),
                                Part::Text(format!(
                                    "{} record:{} bound {}",
                                    text(&nest.name),
                                    text(&nest.row),
                                    nest.bound
                                )),
                            ]);
                            out.nested(|out| {
                                if !nest.order.is_empty() {
                                    out.line(&format!("order {}", text(&order_keys(&nest.order))));
                                }
                                for f in &nest.fields {
                                    field(out, "field", f);
                                }
                            });
                        }
                    }
                }
            });
        }
        ViewShape::Select(select) => {
            out.line_of(vec![Part::Word(Word::Select)]);
            out.nested(|out| {
                for f in &select.fields {
                    field(out, "field", f);
                }
            });
        }
    }
    if !query.order.is_empty() {
        out.line(&format!("order {}", text(&order_keys(&query.order))));
    }
    out.line(&format!(
        "result record:{} key {} bound {}",
        text(&query.result.record),
        text(&query.result.key.join(", ")),
        query.result.bound
    ));
    if let Some(page) = &query.page {
        let examines = page
            .examines
            .as_ref()
            .map(|bound| format!(" examines {bound}"))
            .unwrap_or_default();
        out.line(&format!(
            "page record:{} after record:{}{examines}",
            text(&page.record),
            text(&page.after)
        ));
    }
}

/// An order's keys as the document writes them.
fn order_keys(keys: &[ViewOrderKey]) -> String {
    keys.iter()
        .map(|key| {
            let direction = if key.descending { " desc" } else { "" };
            let absent = match key.absent {
                Some(AbsentPlace::First) => " absent first",
                Some(AbsentPlace::Last) => " absent last",
                None => "",
            };
            format!("{}{direction}{absent}", key.expr)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A rewrite of a relation: one line per term, an intersection and an
/// exclusion nested under their own lines.
fn render_rewrite(out: &mut Out<'_>, rewrite: &RelationRewrite) {
    for term in &rewrite.terms {
        match term {
            RewriteTerm::Direct { subjects, everyone } => {
                let everyone = if *everyone { " everyone" } else { "" };
                let sets: Vec<String> = subjects
                    .iter()
                    .map(|s| format!("{}#{}", s.object, s.relation))
                    .collect();
                let subjects = match sets.as_slice() {
                    [] => String::new(),
                    sets => format!(" subjects {}", text(&sets.join(" "))),
                };
                out.line(&format!("direct{everyone}{subjects}"));
            }
            RewriteTerm::Computed { relation } => out.line(&format!("computed {}", text(relation))),
            RewriteTerm::Through { relation, then } => {
                out.line(&format!("through {} then {}", text(relation), text(then)))
            }
            RewriteTerm::All(inner) => {
                out.line_of(vec![Part::Word(Word::All)]);
                out.nested(|out| render_rewrite(out, inner));
            }
        }
    }
    if let Some(excluded) = &rewrite.excluded {
        out.line_of(vec![Part::Word(Word::ButNot)]);
        out.nested(|out| render_rewrite(out, excluded));
    }
}

// ── Text template ──────────────────────────────────────────────

/// A text template (docs/adr/0087, section 3): its head, one line per hole
/// with its type and trust, the fence's two markers on lines of their own,
/// and the text as one line per literal part and per put. Each line carries
/// one free-text value, at its end, so a marker or a literal holding a space
/// keeps it.
fn render_text_template(m: &TextTemplateModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TextTemplate),
        Part::Text(format!("{} revision {}", text(&m.name), m.revision())),
    ]);
    out.nested(|out| {
        for hole in &m.holes {
            let line = match &hole.kind {
                HoleKind::Text { max, trust } => {
                    format!("hole {} string{max} {}", text(&hole.id), trust.as_attr())
                }
                HoleKind::Integer(ty) => format!("hole {} {}", text(&hole.id), ty.as_attr()),
                HoleKind::Enum(reference) => {
                    format!("hole {} enum:{}", text(&hole.id), text(&reference.alias))
                }
            };
            out.line(&line);
        }
        if let Some(fence) = &m.fence {
            out.line(&format!("fence open {}", text(&fence.open)));
            out.line(&format!("fence close {}", text(&fence.close)));
        }
        for part in &m.parts {
            match part {
                TemplatePart::Literal(literal) => out.line(&format!("text {}", text(literal))),
                TemplatePart::Put(hole) => out.line(&format!("put {}", text(hole))),
            }
        }
    });
    out.nodes
}

/// A union (docs/adr/0092, section 1.1): its tag, the key it is written under
/// and the enum it is a value of, then one line per case in document order,
/// with the record the case holds or nothing for an empty case. A key, an
/// alias and a variant name have no space (each is an identifier), so each is
/// one word wherever it stands.
fn render_union(m: &UnionModel) -> Vec<Node> {
    let mut out = Out::new();
    union_lines(&mut out, m);
    out.nodes
}

/// A union's head line and its cases nested under it: a union document's, and
/// a union member's of an inductive document, written alike.
fn union_lines(out: &mut Out, m: &UnionModel) {
    out.line_of(vec![
        Part::Word(Word::Union),
        Part::Text(format!(
            "{} tag {} enum:{}",
            text(&m.name),
            text(&m.tag),
            text(&m.tag_enum)
        )),
    ]);
    out.nested(|out| {
        for case in &m.cases {
            let line = match &case.record {
                Some(record) => format!("case {} record:{}", text(&case.variant), text(record)),
                None => format!("case {} empty", text(&case.variant)),
            };
            out.line(&line);
        }
    });
}

/// An inductive document (docs/adr/0164, D1): its head, its revision where it
/// states one, and each member nested under it in document order, a record
/// member as the line `record <name>` and its fields as an event schema's are
/// written, a union member as a union is.
fn render_inductive(m: &InductiveModel) -> Result<Vec<Node>, Unsupported> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Inductive),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        if let Some(revision) = m.revision {
            out.line(&format!("revision {revision}"));
        }
        for member in &m.members {
            match &member.body {
                MemberBody::Record { fields } => {
                    out.line_of(vec![
                        Part::Word(Word::Record),
                        Part::Text(text(&member.name).into_owned()),
                    ]);
                    out.nested(|out| {
                        for f in fields {
                            render_typed_field(f, &f.sce_type.to_string(), out);
                        }
                    });
                }
                MemberBody::Union(union) => union_lines(out, union),
            }
        }
    });
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature("inductive", gap));
    }
    Ok(out.nodes)
}

// ── Message catalog (docs/adr/0158, D2) ────────────────────────

/// A message catalog: its head, the language it is in, the message set it is
/// of, then one line per message in document order, the case's name and the
/// message as written. A tag, an alias and a case's name have no space, so
/// each is one word, and the message is the one free text of its line, at its
/// end.
fn render_message_catalog(m: &MessageCatalogModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::MessageCatalog),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        out.line(&format!("language {}", text(&m.language)));
        out.line(&format!("of {}", text(&m.of)));
        for message in &m.messages {
            out.line(&format!(
                "message {} {}",
                text(&message.case),
                text(&message.text)
            ));
        }
    });
    out.nodes
}

// ── Tensor graph (docs/adr/0177, D5) ───────────────────────────

/// A tensor graph: its head, then its profile, the extensions its operators
/// require, its inputs and outputs, each with its type and shape, and its
/// operators in order, each line the value it defines, its type and shape,
/// and the operator with its arguments; a CONST's values as written, or the
/// file it names with the digest of its bytes.
fn render_tensor_graph(m: &TensorGraphModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TensorGraph),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        out.line(&format!("profile {}", text(&m.profile)));
        for extension in &m.extensions {
            out.line(&format!("extension {}", text(extension)));
        }
        for port in &m.inputs {
            out.line(&format!("in {}", tensor_port(port)));
        }
        for port in &m.outputs {
            out.line(&format!("out {}", tensor_port(port)));
        }
        for op in &m.ops {
            out.line(&tensor_op_line(op));
        }
    });
    out.nodes
}

/// A tensor's type as a tensor graph writes it: its data type and its shape.
fn tensor_type(dtype: &str, shape: &[usize]) -> String {
    let dimensions: Vec<String> = shape.iter().map(usize::to_string).collect();
    format!("{}[{}]", text(dtype), dimensions.join(", "))
}

/// An input or an output: `<name>: <dtype>[<shape>]`, and an input's domain
/// after it, `requires least <bounds> most <bounds>` (docs/adr/0177, D7).
fn tensor_port(port: &TensorPort) -> String {
    let typed = format!(
        "{}: {}",
        text(&port.name),
        tensor_type(&port.dtype, &port.shape)
    );
    match &port.requires {
        None => typed,
        Some(domain) => {
            let bounds = |values: &[i64]| -> String {
                values
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            format!(
                "{typed} requires least {} most {}",
                bounds(&domain.least),
                bounds(&domain.most)
            )
        }
    }
}

/// One operator: `<output>: <dtype>[<shape>] = <OPERATOR>(<name>: <value>, ...)`,
/// a CONST's values after its name.
fn tensor_op_line(op: &TensorOp) -> String {
    let arguments: Vec<String> = op
        .arguments
        .iter()
        .map(|argument| {
            let value = match &argument.value {
                TensorArgumentValue::Value(name)
                | TensorArgumentValue::RoundingMode(name)
                | TensorArgumentValue::ResizeMode(name) => text(name).into_owned(),
                TensorArgumentValue::Bool(value) => value.to_string(),
                TensorArgumentValue::Integer(value) => value.to_string(),
                TensorArgumentValue::Values(names) => {
                    let names: Vec<String> =
                        names.iter().map(|name| text(name).into_owned()).collect();
                    format!("[{}]", names.join(", "))
                }
                TensorArgumentValue::Integers(values) => {
                    let values: Vec<String> = values.iter().map(i64::to_string).collect();
                    format!("[{}]", values.join(", "))
                }
            };
            format!("{}: {value}", text(&argument.name))
        })
        .collect();
    let mut line = format!(
        "{}: {} = {}({})",
        text(&op.output),
        tensor_type(&op.dtype, &op.shape),
        text(&op.operator),
        arguments.join(", ")
    );
    match &op.constant {
        Some(TensorConstant::Inline { values }) => {
            let values: Vec<String> = values.iter().map(i64::to_string).collect();
            let _ = write!(line, " values {}", values.join(" "));
        }
        Some(TensorConstant::File { src, sha256 }) => {
            let _ = write!(line, " file {} sha256 {}", word(src), text(sha256));
        }
        None => {}
    }
    line
}

// ── Seam (docs/adr/0170, D1) ───────────────────────────────────

/// A seam document: its head, then its world, its abstract state, its init and
/// its operations, each nested under the line that opens it, each field of a
/// frame a `modifies` line and each contract clause a `require` or an
/// `ensure` line under its declaration.
fn render_seam(m: &SeamModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Seam),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        let world = &m.world;
        if !world.handles.is_empty() || !world.state.is_empty() || !world.calls.is_empty() {
            out.line_of(vec![Part::Word(Word::World)]);
            out.nested(|out| {
                for handle in &world.handles {
                    out.line(&format!("handle {}", text(&handle.name)));
                }
                for field in &world.state {
                    out.line(&seam_field_line(field));
                }
                for call in &world.calls {
                    // A function of the world states no contract and no
                    // frame: its signature is the whole of it.
                    if call.function {
                        out.line_of(seam_signature(
                            Word::Function,
                            &call.name,
                            &call.params,
                            call.result.as_ref(),
                        ));
                        continue;
                    }
                    out.line_of(seam_signature(
                        Word::Call,
                        &call.name,
                        &call.params,
                        call.result.as_ref(),
                    ));
                    out.nested(|out| {
                        seam_frame_lines(out, &call.modifies);
                        seam_contract_lines(out, &call.requires, &call.ensures);
                    });
                }
            });
        }
        for field in &m.state {
            out.line(&seam_field_line(field));
        }
        if let Some(init) = &m.init {
            out.line_of(seam_signature(
                Word::Init,
                "",
                &init.params,
                Some(&init.result),
            ));
            out.nested(|out| {
                for failure in &init.fails {
                    out.line(&format!("fails {}", text(&failure.outcome)));
                }
                seam_frame_lines(out, &init.modifies);
                seam_contract_lines(out, &init.requires, &init.ensures);
            });
        }
        for op in &m.operations {
            out.line_of(seam_signature(
                Word::Operation,
                &op.name,
                &op.params,
                op.result.as_ref(),
            ));
            out.nested(|out| {
                for failure in &op.fails {
                    out.line(&format!("fails {}", text(&failure.outcome)));
                }
                if let Some(us) = op.returns_within_us {
                    out.line(&format!("returns within {us}us"));
                }
                // docs/adr/0243, D1 and D2: an operation whose call ends off
                // the engine's thread, and one that pulls, with the records a
                // change of its page may be.
                if op.waits {
                    out.line("waits");
                }
                if let Some(pull) = &op.pull {
                    let page: Vec<String> =
                        pull.page.iter().map(|a| text(a).into_owned()).collect();
                    out.line(&format!("pull page {}", page.join(" ")));
                }
                seam_frame_lines(out, &op.modifies);
                seam_contract_lines(out, &op.requires, &op.ensures);
            });
        }
    });
    out.nodes
}

/// `state <name>: <type> = <initial>`.
fn seam_field_line(field: &SeamField) -> String {
    format!(
        "state {}: {} = {}",
        text(&field.name),
        field.sce_type,
        seam_literal(&field.initial)
    )
}

/// A literal of a seam's field as its `initial` writes it, the empty byte
/// string, the empty text and the empty list as `""`.
fn seam_literal(literal: &SeamLiteral) -> String {
    match literal {
        SeamLiteral::Bool(value) => value.to_string(),
        SeamLiteral::Int(value) => value.to_string(),
        SeamLiteral::Variant(name) => text(name).into_owned(),
        SeamLiteral::EmptyBytes | SeamLiteral::EmptyText => "\"\"".to_string(),
        SeamLiteral::Null => "null".to_string(),
        SeamLiteral::Array(items) if items.is_empty() => "\"\"".to_string(),
        SeamLiteral::Array(items) => items.iter().map(seam_literal).collect::<Vec<_>>().join(","),
    }
}

/// `<word> <name>(<p>: <t>, …) [-> <t>]`, as an algorithm's head writes its
/// parameters and its return. The word is a part of its own: the line opens
/// the block of its contract, so a shape closes that block with it.
fn seam_signature(
    word: Word,
    name: &str,
    params: &[SeamParam],
    result: Option<&SeamType>,
) -> Vec<Part> {
    let params: Vec<String> = params
        .iter()
        .map(|p| format!("{}: {}", text(&p.name), p.sce_type))
        .collect();
    let mut signature = format!("{}({})", text(name), params.join(", "));
    if let Some(result) = result {
        let _ = write!(signature, " -> {result}");
    }
    vec![Part::Word(word), Part::Text(signature)]
}

/// One `modifies <field>` line per field of a frame (docs/adr/0170, the
/// amendment that states the frame).
fn seam_frame_lines(out: &mut Out<'_>, modifies: &[SeamModifies]) {
    for named in modifies {
        out.line(&format!("modifies {}", text(&named.field)));
    }
}

/// One `require <cond>` line per precondition, then one `ensure <cond>` line
/// per postcondition.
fn seam_contract_lines(out: &mut Out<'_>, requires: &[ContractClause], ensures: &[ContractClause]) {
    for clause in requires {
        out.line_of(vec![
            Part::Word(Word::Require),
            Part::Text(text(&clause.cond).into_owned()),
        ]);
    }
    for clause in ensures {
        out.line_of(vec![
            Part::Word(Word::Ensure),
            Part::Text(text(&clause.cond).into_owned()),
        ]);
    }
}

// ── Test profile (docs/SCE_TEST_PROFILE.md §11) ────────────────
//
// Each declaration kind of the profile is its head line, with what it
// declares nested under it one line apiece. A name is an identifier, so it is
// one word wherever it stands; a literal, which may hold a space, and a
// condition are the last thing on their line.

/// A port type (§11.3): one line per message, its event schema and its
/// direction, and the bound of the octets message type (docs/adr/0102,
/// amendment of 2026-12-23); and one per value the system adapter is handed
/// with a system port of the type (docs/adr/0247, D12).
fn render_test_port_type(m: &TestPortTypeModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TestPortType),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        for message in &m.messages {
            let bound = message
                .max_size
                .map(|max| format!(" max-size {max}"))
                .unwrap_or_default();
            out.line(&format!(
                "message {} {}{bound}",
                text(&message.schema),
                message.direction.as_attr()
            ));
        }
        for parameter in &m.map_parameters {
            out.line(&format!(
                "map-parameter {} {}",
                text(&parameter.id),
                parameter.parameter_type
            ));
        }
    });
    out.nodes
}

/// A template (§11.4): its type, its formal parameters, and its matchers,
/// each nested under the matcher it stands in.
fn render_test_template(m: &TestTemplateModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TestTemplate),
        Part::Text(format!("{} type {}", text(&m.name), m.template_type)),
    ]);
    out.nested(|out| {
        for parameter in &m.parameters {
            out.line(&format!(
                "parameter {} {}",
                text(&parameter.id),
                parameter.parameter_type
            ));
        }
        render_test_matcher(&m.matcher, out);
    });
    out.nodes
}

/// A value a matcher names: `value <literal>` or `param <name>`.
fn test_value_words(value: &TestValue) -> String {
    match value {
        TestValue::Value(literal) => format!("value {}", text(literal)),
        TestValue::Param(name) => format!("param {}", text(name)),
    }
}

/// One matcher: its element and its attributes on one line, the free-text
/// literal of a specific value last; the matchers inside it nested under it.
fn render_test_matcher(m: &TestMatcher, out: &mut Out<'_>) {
    let mut words = m.form.element().to_string();
    if let Some(field) = &m.field {
        let _ = write!(words, " field {}", text(field));
    }
    if let Some(min) = m.length_min {
        let _ = write!(words, " length-min {min}");
    }
    if let Some(max) = m.length_max {
        let _ = write!(words, " length-max {max}");
    }
    if m.ifpresent {
        words.push_str(" ifpresent");
    }
    match &m.form {
        TestMatcherForm::UnionMatch { variant, .. } => {
            let _ = write!(words, " variant {}", text(variant));
        }
        TestMatcherForm::ValueRange { lower, upper, .. } => {
            if let Some(lower) = lower {
                let _ = write!(words, " lower {}", test_value_words(lower));
            }
            if let Some(upper) = upper {
                let _ = write!(words, " upper {}", test_value_words(upper));
            }
        }
        TestMatcherForm::TemplateRef { template, args } => {
            let _ = write!(words, " template {}", text(template));
            if !args.is_empty() {
                let args: Vec<_> = args.iter().map(|a| text(a)).collect();
                let _ = write!(words, " args {}", args.join(" "));
            }
        }
        TestMatcherForm::Specific { value } => {
            let _ = write!(words, " {}", test_value_words(value));
        }
        TestMatcherForm::Replace {
            param,
            index,
            value,
        } => {
            let _ = write!(
                words,
                " param {} index {index} value {}",
                text(param),
                text(value)
            );
        }
        TestMatcherForm::RecordMatch { .. }
        | TestMatcherForm::ListMatch { .. }
        | TestMatcherForm::ValueList { .. }
        | TestMatcherForm::Complement { .. }
        | TestMatcherForm::AnyValue
        | TestMatcherForm::AnyValueOrNone
        | TestMatcherForm::Omit => {}
    }
    out.line_of(vec![Part::Word(Word::Matcher), Part::Text(words)]);
    let children = m.children();
    if !children.is_empty() {
        out.nested(|out| {
            for child in children {
                render_test_matcher(child, out);
            }
        });
    }
}

/// A test configuration (§11.6): the MTC, each PTC, each port of the test
/// system interface, each map with what it hands the system adapter nested
/// under it, and each connect.
fn render_test_configuration(m: &TestConfigurationModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TestConfiguration),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        out.line(&format!("mtc {}", text(&m.mtc)));
        for ptc in &m.ptcs {
            out.line(&format!(
                "ptc {} type {}",
                text(&ptc.id),
                text(&ptc.component)
            ));
        }
        for port in &m.system_ports {
            out.line(&format!(
                "system-port {} type {}",
                text(&port.id),
                text(&port.port_type)
            ));
        }
        for map in &m.maps {
            out.line_of(vec![
                Part::Word(Word::Map),
                Part::Text(format!(
                    "{} {} system-port {}",
                    text(&map.component),
                    text(&map.port),
                    text(&map.system_port)
                )),
            ]);
            out.nested(|out| {
                for param in &map.params {
                    let name = Part::Text(format!("map-param {}", text(&param.name)));
                    out.line_of(match &param.given {
                        TestMapValue::Value(value) => {
                            vec![name, Part::Text(format!("value {}", text(value)))]
                        }
                        TestMapValue::ModuleParameter(id) => vec![
                            name,
                            Part::Word(Word::ModuleParameter),
                            Part::Text(text(id).into_owned()),
                        ],
                    });
                }
            });
        }
        for connect in &m.connects {
            let ends: Vec<String> = connect
                .endpoints
                .iter()
                .map(|e| format!("{} {}", text(&e.component), text(&e.port)))
                .collect();
            out.line(&format!("connect {}", ends.join(" with ")));
        }
    });
    out.nodes
}

/// A test case (§11.7): its configuration, and what it is to show.
fn render_test_case(m: &TestCaseModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TestCase),
        Part::Text(format!(
            "{} configuration {}",
            text(&m.name),
            text(&m.configuration)
        )),
    ]);
    if let Some(description) = &m.description {
        out.nested(|out| out.line(&format!("description {}", text(description))));
    }
    out.nodes
}

/// A test suite (§11.8): its version, its feature model, its module parameters,
/// its test cases in run order, each with its guard and its selection, and
/// each codec message type it binds to a consumer's module (docs/adr/0102,
/// section 1.3).
fn render_test_suite(m: &TestSuiteModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::TestSuite),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        if let Some(version) = &m.version {
            out.line(&format!("suite-version {}", text(version)));
        }
        if let Some(features) = &m.features {
            out.line(&format!("features {}", text(features)));
        }
        for parameter in &m.module_parameters {
            let mut line = format!("{} {}", text(&parameter.id), parameter.parameter_type);
            if parameter.secret {
                line.push_str(" secret");
            }
            if let Some(value) = &parameter.value {
                let _ = write!(line, " value {}", text(value));
            }
            out.line_of(vec![Part::Word(Word::ModuleParameter), Part::Text(line)]);
            if let Some(description) = &parameter.description {
                out.nested(|out| out.line(&format!("description {}", text(description))));
            }
        }
        for execute in &m.executes {
            let mut line = format!("execute {}", text(&execute.test_case));
            if let Some(guard) = execute.guard_us {
                let _ = write!(line, " guard-us {guard}");
            }
            if let Some(rounds) = execute.max_rounds {
                let _ = write!(line, " max-rounds {rounds}");
            }
            if let Some(requires) = &execute.requires {
                let _ = write!(line, " requires {}", text(requires));
            }
            out.line(&line);
        }
        for binding in &m.codec_bindings {
            let canonical = if binding.canonical { " canonical" } else { "" };
            out.line(&format!(
                "codec-binding {} ttcn3-module {}{canonical}",
                text(&binding.codec_type),
                text(&binding.ttcn3_module)
            ));
        }
    });
    out.nodes
}

// ── Statechart ─────────────────────────────────────────────────
//
// The one kind whose model is mostly NOT the document: of its 92
// fields, 39 are written by the analyzer (measured — see
// `sce-build/tests/the_analyzer_declares_which_fields_it_writes.rs`),
// and showing any of them to a reviewer would be showing SCE's
// arithmetic rather than their machine. What is rendered here is the
// authored core: the states, their executable content, the datamodel
// and the transitions.
//
// ⚠ Five of those 39 are authored fields the analyzer REWRITES —
// `datamodel`, `states`, `transitions`, `variables` and a transition's
// `type`. They are rendered from the model as given, which is correct
// on the `--emit-ast` path (no analyzer pass) and is the reason the
// contract says a rendering must come from before that pass.

/// The constructs a statechart document may carry that this module does
/// not render yet, checked before anything is written.
///
/// Returning the FIRST one found rather than a list: the author needs
/// to know the document is not fully rendered, and one name says that
/// as well as five do.
fn statechart_gap(m: &crate::model::SCXMLModel) -> Option<&'static str> {
    // The root's `invokes` is a flat index of the ones the states own,
    // so the rendering walks the states and skips the index. That is
    // only sound while the two agree: an invoke reachable from the root
    // and from no state would be dropped in silence, which is the one
    // thing this module may not do.
    let owned: usize = m.states.values().map(|s| s.invokes.len()).sum();
    if m.invokes.len() != owned {
        return Some("an <invoke> no state owns");
    }
    // An open value (docs/adr/0206, D1) and the bounds that name it have no
    // clause: a `capacity` line holds a number, and the value's range has no
    // line at all, so the page would show a machine of fixed bounds.
    if m.variables.iter().any(|v| v.from_open) {
        return Some("an open value (sce:from=\"open\") and the bounds that name it");
    }
    // The two shapes no line can carry back. A list is written as its
    // entries separated by spaces, so an entry with whitespace inside
    // it cannot be told from two entries; and `history <h> default <d>`
    // puts two values on one line, which only works while each is a
    // single word. Neither occurs in this tree — refusing by name is
    // what keeps that "neither occurs" from turning into silent
    // corruption the first time one does.
    // Each state is written under its parent, so one its parent does not
    // list among its children would not be written at all.
    for s in m.states.values() {
        if let Some(parent) = &s.parent {
            if !m
                .states
                .get(parent)
                .is_some_and(|p| p.children.contains(&s.id))
            {
                return Some("a state its parent does not list as a child");
            }
        }
    }
    // A history is written under its parent state, for the same reason.
    if m.history_states
        .values()
        .any(|h| !m.states.contains_key(&h.parent))
    {
        return Some("a history whose parent is not a state");
    }
    // The head's clause list is `(<key>: <value>, ...)`, so a name that
    // spells the separator or the closing parenthesis cannot be found
    // again.
    if m.scxml_name.contains(", ") || m.scxml_name.ends_with(')') {
        return Some("an <scxml name> the head clause list cannot delimit");
    }
    for s in m.states.values() {
        if s.initial_children
            .iter()
            .chain(s.unhandled.iter())
            .chain(s.takes.iter())
            .any(|e| e.chars().any(char::is_whitespace))
        {
            return Some("a state id list whose entry carries whitespace");
        }
        if !s.initial_history_id.is_empty()
            && !(head_inlinable(&text(&s.initial_history_id))
                && head_inlinable(&text(&s.initial_history_default_target)))
        {
            return Some("a history clause whose id is not a single word");
        }
    }
    None
}

fn render_statechart(
    m: &crate::model::SCXMLModel,
    deployment: &Deployment,
) -> Result<Vec<Node>, Unsupported> {
    if let Some(gap) = statechart_gap(m) {
        return Err(Unsupported::feature("statechart", gap));
    }

    let mut out = Out::with_deployment(deployment);
    let datamodel = m.datamodel.as_str();
    let mut clauses: Vec<(Word, String)> = Vec::new();
    // The name the author gave the machine (§scxml-3.2 `name`), which is
    // not the file name the head line leads with — a document may carry
    // one, the other, or two different ones. Until 2026-09-28 only the
    // file name reached the page.
    if !m.scxml_name.is_empty() {
        clauses.push((Word::ClauseName, text(&m.scxml_name).into_owned()));
    }
    clauses.push((Word::ClauseDatamodel, datamodel.to_string()));
    clauses.push((Word::ClauseInitial, text(&m.initial).into_owned()));
    if !m.binding.is_empty() {
        clauses.push((Word::ClauseBinding, text(&m.binding).into_owned()));
    }
    if let Some(cap) = m.event_queue_capacity {
        clauses.push((Word::ClauseQueue, cap.to_string()));
    }
    if let Some(cap) = m.scheduler_capacity {
        clauses.push((Word::ClauseScheduler, cap.to_string()));
    }
    if let Some(budget) = &m.budget {
        clauses.push((Word::ClauseBudget, budget.written()));
    }
    // The clause list's parentheses and commas are this construct's
    // punctuation and stay text, the same call the algorithm signature
    // gets — see `page`'s module note. Its KEYS are words, so a lexicon
    // can name them: the first sits right after the opening parenthesis,
    // the others after a comma and a space.
    let mut head = vec![
        Part::Word(Word::Machine),
        Part::Text(text(&m.name).into_owned()),
    ];
    let last = clauses.len() - 1;
    for (i, (key, value)) in clauses.into_iter().enumerate() {
        if i == 0 {
            head.push(Part::Text("(".into()));
            head.push(Part::GluedWord(key));
        } else {
            head.push(Part::Word(key));
        }
        head.push(Part::Text(value));
        head.push(Part::Glued(if i == last { ")" } else { "," }.into()));
    }
    out.line_of(head);

    let mut nested: Result<(), Unsupported> = Ok(());
    out.nested(|out| {
        // The machine's own derived facts come first, before anything
        // the document says, so a reader meets the deployment before
        // the behaviour it reinterprets rather than after it.
        out.annotate_machine();
        // The obligations of the machine its document waives (docs/adr/0169,
        // D4), each with its reason.
        for exemption in &m.exemptions {
            render_exemption(exemption, out);
        }
        // ⚠ Only `href`, and that is the whole of a `DriverRef` the
        // author wrote: `resolved_path` is `None` until the
        // compile-time resolver runs, `document_order` is this loop's
        // own index, and `source_location` is a position.
        //
        // ⚠⚠ This was missing until 2026-09-20 and nothing could see
        // it. No document in the checkout declared a driver, so a field
        // the model carries reached no page and the totality this
        // module promises was false for it — the `<sce:while max-iter>`
        // shape, in the renderer instead of the parser. Found by
        // writing the first document that declares one.
        for d in &m.driver_refs {
            out.line(&format!("driver {}", text(&d.href)));
        }
        // docs/adr/0111, D3: every field of a kind is the author's.
        for h in &m.host_handles {
            let mut line = format!("host-handle {} capacity {}", text(&h.kind), h.capacity);
            if let Some(scope) = &h.scope {
                let _ = write!(line, " scope {}", text(scope));
            }
            let _ = write!(line, " released {}", text(&h.released));
            if let Some(event) = &h.delivery_ended {
                let _ = write!(line, " delivery-ended {}", text(event));
            }
            out.line(&line);
        }
        // ⚠ `context_objects`, not `context_object_ids`: the parser
        // fills the id set alongside the list from the same elements, so
        // rendering both would print each object twice — the shape the
        // invoke rendering was caught doing.
        for c in &m.context_objects {
            let mut line = format!("context {}", text(&c.id));
            if !c.cpp_type.is_empty() {
                let _ = write!(line, " cpp-type {}", text(&c.cpp_type));
            }
            if !c.cpp_include.is_empty() {
                let _ = write!(line, " cpp-include {}", text(&c.cpp_include));
            }
            if !c.kt_type.is_empty() {
                let _ = write!(line, " kt-type {}", text(&c.kt_type));
            }
            out.line(&line);
        }
        if let Some(profile) = &m.test_component {
            render_test_component_profile(profile, out);
        }
        for v in &m.variables {
            render_variable(v, out);
        }
        // docs/adr/0165, D1: every field of a graph is the author's. The two
        // tables are each one name, and each expression over an entry stands
        // last on a line of its own, since it may hold any word.
        for g in &m.graphs {
            render_graph_decl(g, out);
        }
        for s in &m.global_scripts {
            render_scxml_action(s, out);
        }
        // ⚠ NOT `m.invokes`. The model keeps every invoke twice — once
        // on the state that owns it and once in a flat index on the
        // root — so rendering both printed each `<invoke>` a second
        // time, and a reviewer would have counted two where the
        // document has one. Measured on test187. The invariant that
        // makes the flat index redundant is asserted above.
        // States are held in a map, so the order a reviewer reads must
        // come from `document_order` — the field the model keeps
        // precisely because the container lost it.
        //
        // ⚠ Only the top level here: each state renders its own
        // children, indented under it (§scxml-3.3 — a compound state
        // CONTAINS its children, and which state a transition leaves
        // depends on it). Until 2026-09-28 every state was written at
        // the top level, so the page could not say which state was
        // inside which, and the reader built a flat machine from it — a
        // round trip that passed because both halves dropped the same
        // thing.
        let mut states: Vec<&crate::model::State> =
            m.states.values().filter(|s| s.parent.is_none()).collect();
        states.sort_by_key(|s| (s.document_order, s.id.clone()));
        for s in states {
            if let Err(e) = render_scxml_state(s, m, out) {
                nested = Err(e);
            }
        }
        // Last, once every clause that could have claimed a target has
        // had its turn. See `Out::annotate_unplaced`.
        out.annotate_injected();
        out.annotate_unplaced();
    });
    nested?;
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature("statechart", gap));
    }

    Ok(out.nodes)
}

/// The lines one block of executable content is written as on the
/// statechart page, in `lexicon`, one per page line, indentation kept.
///
/// The seam another surface takes the page's words through: a print
/// diagram shows a state's `<onentry>` inside its box, and writing those
/// actions with a renderer of its own would let the figure and the page a
/// reviewer approved say different things about the same action. So the
/// diagram asks here, and the page's totality contract comes with it: a
/// construct the page refuses is refused here by the same name.
pub fn action_lines(
    actions: &[crate::model::Action],
    lexicon: &crate::forge::page::Lexicon,
) -> Result<Vec<String>, Unsupported> {
    page_lines(lexicon, |out| {
        for a in actions {
            render_scxml_action(a, out);
        }
    })
}

/// The lines one transition is written as on the statechart page — its
/// head (`on E -> T [type] when C`), then its traceability and actions
/// nested under it — for the same reason as [`action_lines`]: a figure's
/// table describes each transition in the page's own words.
pub fn transition_lines(
    t: &crate::model::Transition,
    lexicon: &crate::forge::page::Lexicon,
) -> Result<Vec<String>, Unsupported> {
    page_lines(lexicon, |out| render_scxml_transition(t, out))
}

/// The lines one `<history>` pseudo-state is written as on the page —
/// `history <id> <type> -> <default>` and its default transition's
/// actions (§scxml-3.10.2) — for the same reason as [`action_lines`].
pub fn history_lines(
    id: &str,
    h: &crate::model::HistoryInfo,
    lexicon: &crate::forge::page::Lexicon,
) -> Result<Vec<String>, Unsupported> {
    page_lines(lexicon, |out| render_history(id, h, out))
}

/// What `render` writes into a fresh page, as its lines in the indent
/// shape — the one path every seam above takes, so none of them can lay
/// a line out differently from the page.
fn page_lines(
    lexicon: &crate::forge::page::Lexicon,
    render: impl FnOnce(&mut Out<'_>),
) -> Result<Vec<String>, Unsupported> {
    let mut out = Out::new();
    render(&mut out);
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature("statechart", gap));
    }
    let page = Indent
        .write(&out.nodes, lexicon)
        .expect("the indent shape refuses nothing");
    Ok(page.lines().map(str::to_string).collect())
}

/// One `<invoke>`, in whichever of its four shapes.
///
/// ⚠ What is deliberately NOT printed, named here so the omission is
/// stated rather than silent: `field_suffix` and `state_name` on
/// [`InvokeBase`](crate::model::InvokeBase), and `child_name`,
/// `use_specific_event`, `child_needs_script_engine`,
/// `child_has_send_to_parent`, `child_needs_event_scheduler` and
/// `child_is_static` on
/// [`InvokeSessionCommon`](crate::model::InvokeSessionCommon). Every one
/// is a codegen-facing conclusion SCE draws about the child — symbol
/// naming, whether the child needs an engine — and not a thing the
/// author wrote. Printing them would put SCE's reasoning in front of a
/// reviewer as if it were their machine.
///
/// ⚠⚠ `inline_child_xml` is also absent, and for a different reason: it
/// is the same content as `inline_child`, in its source form. The
/// parsed child is rendered; repeating its XML underneath would be one
/// document shown twice.
fn render_invoke(inv: &crate::model::Invoke, out: &mut Out<'_>) -> Result<(), Unsupported> {
    use crate::model::Invoke;

    let base = match inv {
        Invoke::Scxml(i) => &i.common.base,
        Invoke::Hybrid(i) => &i.common.base,
        Invoke::MeshRpc(i) => &i.base,
        Invoke::Unsupported(i) => &i.base,
    };

    let mut head = vec![Part::Word(Word::Invoke)];
    if !base.invoke_id.is_empty() {
        head.push(Part::Text(text(&base.invoke_id).into_owned()));
        // A generated id is real at runtime (`done.invoke.<id>`), so the
        // page shows it — marked, so it is never read as the author's.
        if base.id_generated {
            head.push(Part::Word(Word::GeneratedId));
        }
    }
    head.push(Part::Glued(":".into()));
    out.line_of(head);

    let mut nested: Result<(), Unsupported> = Ok(());
    out.nested(|out| {
        if !base.idlocation.is_empty() {
            out.line(&format!("id-into {}", text(&base.idlocation)));
        }
        for p in &base.params {
            render_param_into(Word::Param, p, out);
        }
        out.traceability(&Traced {
            req: &base.req,
            provenance: &base.provenance,
            unresolved: &base.unresolved,
        });

        match inv {
            Invoke::Scxml(i) => {
                out.line("type scxml");
                if i.common.autoforward {
                    out.line("autoforward");
                }
                if !i.src.is_empty() {
                    out.line(&format!("src {}", text(&i.src)));
                }
                if !i.namelist.is_empty() {
                    out.line(&format!("namelist {}", text(&i.namelist)));
                }
                if let Some(t) = &i.remote_mesh_target {
                    out.line_of(vec![
                        Part::Word(Word::MeshTarget),
                        Part::Text(text(t).into_owned()),
                    ]);
                    // An `<invoke>` names a target too, and the
                    // deployment binds it exactly as it binds a
                    // `<send>`'s. Annotated here so the facts sit at
                    // the clause that names them rather than in the
                    // trailing block, which is where they would
                    // otherwise land — correct, and further from the
                    // thing they are about.
                    out.annotate_target(t);
                }
                if let Some(t) = &i.remote_mesh_transport {
                    out.line(&format!("mesh-transport {}", text(t)));
                }
                if !i.finalize_content.is_empty() {
                    out.line(&format!("finalize {}", text(&i.finalize_content)));
                }
                if let Some(child) = &i.inline_child {
                    // ⚠ The child renders WITHOUT the parent's
                    // deployment, and that is the honest answer rather
                    // than a shortcut: a deployment binds one machine's
                    // send targets, and an inline child is a different
                    // machine whose `deploy.yaml` entry is its own. A
                    // child's own deployment is a thing this surface
                    // does not yet show — stated here because the
                    // alternative, lending it the parent's facts, would
                    // print bindings that are not its.
                    match render_statechart(child, &NO_DEPLOYMENT) {
                        Ok(rendered) => {
                            out.line_of(vec![Part::Word(Word::Child), Part::Glued(":".into())]);
                            out.nested(|out| out.block(rendered));
                        }
                        // A child the renderer cannot finish makes the
                        // PARENT unrenderable: a machine shown without
                        // the machine it invokes is the abbreviation
                        // this module exists to refuse.
                        Err(e) => nested = Err(e),
                    }
                }
            }
            Invoke::Hybrid(i) => {
                out.line("type hybrid");
                if i.common.autoforward {
                    out.line("autoforward");
                }
                if !i.srcexpr.is_empty() {
                    out.line(&format!("srcexpr {}", text(&i.srcexpr)));
                }
                if !i.contentexpr.is_empty() {
                    out.line(&format!("contentexpr {}", text(&i.contentexpr)));
                }
                // The paths as `sce:candidates` spelled them, space
                // separated, exactly as the attribute carries them. The
                // stem beside each one is derived, so rendering it too
                // would print a second spelling of one fact and let a
                // reader hand this surface a pair that disagree.
                if !i.candidates.is_empty() {
                    let paths = i
                        .candidates
                        .iter()
                        .map(|c| c.path.as_str())
                        .collect::<Vec<_>>()
                        .join(" ");
                    out.line(&format!("candidates {}", text(&paths)));
                }
                if !i.namelist.is_empty() {
                    out.line(&format!("namelist {}", text(&i.namelist)));
                }
            }
            Invoke::MeshRpc(i) => {
                out.line("type mesh-rpc");
                match &i.target {
                    crate::model::MeshRpcTarget::Src { src } => {
                        out.line(&format!("target src {}", text(src)))
                    }
                    crate::model::MeshRpcTarget::SrcExpr { srcexpr } => {
                        out.line(&format!("target srcexpr {}", text(srcexpr)))
                    }
                }
                out.line_of(vec![
                    Part::Word(Word::Event),
                    Part::Text(text(&i.mesh_event).into_owned()),
                ]);
                if let Some(d) = i.deadline_ms {
                    out.line(&format!("deadline {d}ms"));
                }
            }
            Invoke::Unsupported(i) => {
                out.line(&format!("type {}", text(&i.invoke_type)));
                if !i.src.is_empty() {
                    out.line(&format!("src {}", text(&i.src)));
                }
                // The clauses the scxml and hybrid arms print for the same
                // attributes, so one attribute reads one way on the page
                // whichever kind of invoke carries it.
                if !i.srcexpr.is_empty() {
                    out.line(&format!("srcexpr {}", text(&i.srcexpr)));
                }
                if !i.namelist.is_empty() {
                    out.line(&format!("namelist {}", text(&i.namelist)));
                }
                if !i.content.is_empty() {
                    out.line(&format!("content {}", text(&i.content)));
                }
                if !i.contentexpr.is_empty() {
                    out.line(&format!("contentexpr {}", text(&i.contentexpr)));
                }
                if i.host_served {
                    out.line("host-served");
                }
                // The typed interface is part of the contract with the
                // host, so the page shows it as the document wrote it.
                if !i.request_schema.is_empty() {
                    out.line(&format!("request {}", text(&i.request_schema)));
                }
                if !i.result_schema.is_empty() {
                    out.line(&format!("result {}", text(&i.result_schema)));
                }
                if !i.answer_schema.is_empty() {
                    out.line(&format!("answer {}", text(&i.answer_schema)));
                }
                if !i.entry_schema.is_empty() {
                    out.line(&format!("entry {}", text(&i.entry_schema)));
                }
                if !i.form_schema.is_empty() {
                    out.line(&format!("form {}", text(&i.form_schema)));
                }
                if !i.payload_schema.is_empty() {
                    out.line(&format!("payload-record {}", text(&i.payload_schema)));
                }
                // A call of a seam (docs/adr/0170, the amendment of order
                // step 6): the operation `sce:operation` names, and the
                // observed stream a call of an operation that pulls appends
                // its page to (`sce:observes`, docs/adr/0243, D2), and the
                // journal whose entry a call is made for (`sce:for`, D6). What
                // the build derives of the seam's declaration is no clause.
                if let Some(call) = &i.seam_call {
                    out.line(&format!(
                        "operation {}.{}",
                        text(&call.alias),
                        text(&call.operation)
                    ));
                    if let Some(stream) = &call.observes {
                        out.line(&format!("observes {}", text(stream)));
                    }
                    if let Some(journal) = &call.made_for {
                        out.line(&format!("for {}", text(journal)));
                    }
                }
            }
        }
    });
    nested
}

fn render_variable(v: &crate::model::Variable, out: &mut Out<'_>) {
    let traced = Traced {
        req: &v.req,
        provenance: &v.provenance,
        unresolved: &v.unresolved,
    };
    out.traced_block(&traced, |out| render_variable_body(v, out));
}

fn render_variable_body(v: &crate::model::Variable, out: &mut Out<'_>) {
    let mut line = text(&v.id).into_owned();
    if !v.var_type.is_empty() {
        let _ = write!(line, ": {}", text(&v.var_type));
    }
    // The declared type under `datamodel="sce-static"` is a clause of its
    // own, apart from the classified `: <type>` above: one is what the
    // author wrote, the other what the analyzer inferred. The grammar's own
    // spelling, though a map's holds a space (`map<K, T>`): the reader ends
    // the type at the first space outside its angle brackets, so the page
    // shows the type as the author wrote it rather than an escaped one.
    // A host handle's variable is written as its author wrote it,
    // `handle:<kind>` (docs/adr/0111, D3): the record of its index and the
    // index no entry is taken at, which the parser gives it, are no clause of
    // the page.
    if let Some(kind) = &v.host_handle {
        let _ = write!(
            line,
            " sce-type {}",
            text(&format!("{}{kind}", crate::model::HOST_HANDLE_TYPE_PREFIX))
        );
    } else if let Some(alias) = &v.link {
        // A link's handle variable, `link:<alias>` (docs/adr/0111, D1), the
        // same way.
        let _ = write!(
            line,
            " sce-type {}",
            text(&format!("{}{alias}", crate::model::LINK_TYPE_PREFIX))
        );
    } else if let Some(t) = &v.value_type {
        let _ = write!(
            line,
            " sce-type {}",
            text(&t.without_outer_bound().as_attr())
        );
    }
    if let Some(n) = v.capacity() {
        let _ = write!(line, " capacity {n}");
    }
    // docs/adr/0153, D7: the bound of the blobs its references name.
    if let Some(blob) = &v.blob {
        let _ = write!(
            line,
            " max-size {}",
            bound_words(blob.max, Some(&blob.limit))
        );
    }
    if let Some(d) = v.direction {
        let _ = write!(line, " direction {}", d.as_attr());
    }
    // docs/adr/0109, D12: a value the deployment supplies, which has no `= <expr>`.
    if v.from_deployment {
        line.push_str(" from deployment");
    }
    // docs/adr/0116, the amendment of 2026-12-27: the name a server's store
    // holds the value under.
    if let Some(name) = &v.settled {
        let _ = write!(line, " settled {name}");
    }
    // docs/adr/0114, D1: a value held to the journal's facts, which keeps its
    // `= <expr>`.
    if v.from_journal {
        line.push_str(" from journal");
    }
    if !v.src.is_empty() {
        let _ = write!(line, " src {}", text(&v.src));
    }
    // `= <expr>` and `content` are the free-text clauses, so they close
    // the line. No variable in this tree carries an expression together
    // with a `src` or a content body (measured: 0 of 425), so the order
    // changes nothing anyone has written — it removes the shape in
    // which a future one could not be read back.
    if !v.expr.is_empty() {
        let _ = write!(line, " = {}", text(&v.expr));
    }
    if !v.content.is_empty() {
        let _ = write!(line, " content {}", text(&v.content));
    }
    out.line_of(vec![Part::Word(Word::Data), Part::Text(line)]);
    // A record variable is built whole, one nested `<field> = <expr>` line
    // per field — the lines an algorithm's record local nests.
    if !v.record_fields.is_empty() && v.host_handle.is_none() && v.link.is_none() {
        out.nested(|out| {
            for f in &v.record_fields {
                out.line(&format!("{} = {}", text(&f.name), text(&f.expr)));
            }
        });
    }
}

/// Whether a clause value may sit on a head line.
///
/// A head line is a sequence of keyword-led clauses, so the reader
/// finds a clause's end by finding the next keyword. A value is safe
/// there only while it is one word that no keyword spells: whitespace
/// in it reads as two clauses, and a value spelling a keyword ends the
/// clause before it. Everything else goes to its own line, where the
/// value runs to the end and nothing can follow it — the same rule the
/// `<send>` block already follows for author text.
fn head_inlinable(value: &str) -> bool {
    !value.is_empty()
        && !value.chars().any(char::is_whitespace)
        && !matches!(
            value,
            "initial" | "initial-children" | "history" | "default" | "unhandled" | "takes"
        )
}

fn render_scxml_state(
    s: &crate::model::State,
    m: &crate::model::SCXMLModel,
    out: &mut Out<'_>,
) -> Result<(), Unsupported> {
    let keyword = if s.is_final {
        Word::Final
    } else if s.is_parallel {
        Word::Parallel
    } else {
        Word::State
    };
    let mut head = vec![Part::Word(keyword), Part::Text(text(&s.id).into_owned())];
    // Clauses the head line cannot delimit move to their own line in
    // the body, where the value runs to the end of the line and nothing
    // follows it. See `head_inlinable`: `initial="s11p112 s11p122"` is
    // legal SCXML, and while it sat on the head line the reader took
    // the first id and reported the second as an unknown clause.
    let mut deferred: Vec<Vec<Part>> = Vec::new();
    let mut place = |head: &mut Vec<Part>, keyword: Word, value: String| {
        let parts = vec![Part::Word(keyword), Part::Text(value.clone())];
        if head_inlinable(&value) {
            head.extend(parts);
        } else {
            deferred.push(parts);
        }
    };
    if !s.initial.is_empty() {
        place(&mut head, Word::Initial, text(&s.initial).into_owned());
    }
    if !s.initial_children.is_empty() {
        let kids: Vec<String> = s
            .initial_children
            .iter()
            .map(|k| text(k).into_owned())
            .collect();
        place(&mut head, Word::InitialChildren, kids.join(" "));
    }
    if !s.initial_history_id.is_empty() {
        head.push(Part::Word(Word::History));
        head.push(Part::Text(text(&s.initial_history_id).into_owned()));
        head.push(Part::Word(Word::Default));
        head.push(Part::Text(
            text(&s.initial_history_default_target).into_owned(),
        ));
    }
    if !s.unhandled.is_empty() {
        let u: Vec<String> = s.unhandled.iter().map(|k| text(k).into_owned()).collect();
        place(&mut head, Word::Unhandled, u.join(" "));
    }
    // docs/adr/0243, D5: the journals a configuration that holds the state
    // takes, each one word.
    if !s.takes.is_empty() {
        let t: Vec<String> = s.takes.iter().map(|j| text(j).into_owned()).collect();
        place(&mut head, Word::Takes, t.join(" "));
    }
    head.push(Part::Glued(":".into()));
    out.line_of(head);

    let mut nested: Result<(), Unsupported> = Ok(());
    out.nested(|out| {
        for line in deferred {
            out.line_of(line);
        }
        out.traceability(&Traced {
            req: &s.req,
            provenance: &s.provenance,
            unresolved: &s.unresolved,
        });
        for v in &s.datamodel {
            render_variable(v, out);
        }
        for inv in &s.invokes {
            if let Err(e) = render_invoke(inv, out) {
                nested = Err(e);
            }
        }
        // ⚠ Per state, not from the root's `on_sample_links`: that set
        // is filled by the ANALYZER from these same blocks
        // (`analyzer.rs`), so it is a derived index and printing it too
        // would say each link twice.
        let mut samples: Vec<&crate::model::OnSampleNode> = s.on_sample_blocks.iter().collect();
        samples.sort_by_key(|n| n.document_order);
        for n in samples {
            let mut line = format!("on sample {} event {}", text(&n.link), text(&n.event));
            if let Some(c) = &n.callback {
                let _ = write!(line, " callback {}", text(c));
            }
            out.line(&line);
        }
        for block in &s.on_entry_blocks {
            out.line_of(vec![Part::Word(Word::OnEntry), Part::Glued(":".into())]);
            out.nested(|out| {
                for a in block {
                    render_scxml_action(a, out);
                }
            });
        }
        for block in &s.on_exit_blocks {
            out.line_of(vec![Part::Word(Word::OnExit), Part::Glued(":".into())]);
            out.nested(|out| {
                for a in block {
                    render_scxml_action(a, out);
                }
            });
        }
        if !s.initial_transition_actions.is_empty() {
            out.line_of(vec![Part::Word(Word::OnInitial), Part::Glued(":".into())]);
            out.nested(|out| {
                for a in &s.initial_transition_actions {
                    render_scxml_action(a, out);
                }
            });
        }
        // `transition_index` is what the model keeps document order in;
        // selection depends on it, so a reviewer must read them in it.
        let mut ts: Vec<&crate::model::Transition> = s.transitions.iter().collect();
        ts.sort_by_key(|t| t.transition_index);
        for t in ts {
            render_scxml_transition(t, out);
        }
        if let Some(d) = &s.donedata {
            render_donedata(d, out);
        }
        // §scxml-3.10: the `<history>` pseudo-states this state holds,
        // before its states. The model keeps them apart from the states
        // and in no document order, so they come in id order — the one
        // order the map gives. Until 2026-09-28 none reached the page: a
        // transition to `h` was written and `h` itself — its type, its
        // default and the actions on the way there — was not.
        for (id, h) in m.history_states.iter().filter(|(_, h)| h.parent == s.id) {
            render_history(id, h, out);
        }
        // The children last, in document order (`children` is it). The
        // model does not keep how a child interleaved with its parent's
        // transitions in the source, and neither order changes what the
        // machine does, so one fixed place is the whole of the rule.
        for child in &s.children {
            match m.states.get(child) {
                Some(c) => {
                    if let Err(e) = render_scxml_state(c, m, out) {
                        nested = Err(e);
                    }
                }
                None => out.refuse("a child state the machine does not hold"),
            }
        }
    });
    nested
}

/// `history <id> <shallow|deep> -> <default target>`, and under it the
/// actions of its default transition (§scxml-3.10.2).
///
/// ⚠ `leaf_target` is not written: the parser derives it from the
/// default target (`resolve_history_targets`), so it is SCE's arithmetic
/// rather than the author's.
fn render_history(id: &str, h: &crate::model::HistoryInfo, out: &mut Out<'_>) {
    // The id and the type sit mid-line, so each must be one word; the
    // default target runs to the end, where a list of ids may.
    if !head_inlinable(&text(id)) || !head_inlinable(&text(&h.history_type)) {
        out.refuse("a history whose id or type is not a single word");
    }
    out.line_of(vec![
        Part::Word(Word::History),
        Part::Text(text(id).into_owned()),
        Part::Text(text(&h.history_type).into_owned()),
        Part::Word(Word::Arrow),
        Part::Text(text(&h.default_target).into_owned()),
    ]);
    out.nested(|out| {
        for a in &h.default_actions {
            render_scxml_action(a, out);
        }
    });
}

fn render_scxml_transition(t: &crate::model::Transition, out: &mut Out<'_>) {
    let mut line = Vec::new();
    if !t.event.is_empty() {
        line.push(Part::Word(Word::On));
        line.push(Part::Text(text(&t.event).into_owned()));
    }
    line.push(Part::Word(Word::Arrow));
    if t.target.is_empty() {
        line.push(Part::Word(Word::NoTarget));
    } else {
        line.push(Part::Text(text(&t.target).into_owned()));
    }
    match t.transition_type.as_str() {
        // `external` is what a transition that says nothing means, and
        // the parser records it for one that does not say it, so a
        // written marker would be on every transition of a document
        // that never chose a type. Not written, and read back as
        // `external` (`unpseudo`), so the two spellings are one.
        "" | "external" => {}
        // `internal` is a word, so a lexicon can name it; any other
        // value stays as the author wrote it. The brackets are this
        // clause's punctuation and travel with the value, for the
        // reason `page`'s module note gives.
        "internal" => line.push(Part::Word(Word::TypeInternal)),
        other => line.push(Part::Text(format!("[{}]", text(other)))),
    }
    // The guard goes last: it is the line's only free-text value, and
    // no transition in this tree carries both a condition and a native
    // guard (measured over 587 documents), so "last" is unambiguous.
    if !t.cond.is_empty() {
        line.push(Part::Word(Word::When));
        line.push(Part::Text(text(&t.cond).into_owned()));
    }
    if !t.native_guard.is_empty() {
        line.push(Part::Word(Word::NativeGuard));
        line.push(Part::Text(text(&t.native_guard).into_owned()));
    }
    out.line_of(line);

    out.nested(|out| {
        out.traceability(&Traced {
            req: &t.req,
            provenance: &t.provenance,
            unresolved: &t.unresolved,
        });
        if let Some(branch) = &t.test_branch {
            render_test_branch(branch, out);
        }
        for a in &t.actions {
            render_scxml_action(a, out);
        }
    });
}

/// What a `test-component` declares of the test profile
/// (docs/SCE_TEST_PROFILE.md §11.5), a line apiece: its ports, its timers,
/// its module parameters, and the statements the profile adds, each with the
/// state whose executable content holds it. A PTC's `<invoke>` is written by
/// the state that owns it, as every invoke is.
fn render_test_component_profile(
    profile: &crate::test_component::TestComponentProfile,
    out: &mut Out<'_>,
) {
    for port in &profile.ports {
        let mut line = format!(
            "test-port {} type {}",
            text(&port.id),
            text(&port.port_type)
        );
        if let Some(capacity) = port.capacity {
            let _ = write!(line, " capacity {capacity}");
        }
        out.line(&line);
    }
    for timer in &profile.timers {
        let mut line = format!("test-timer {}", text(&timer.id));
        if let Some(duration) = &timer.duration {
            let _ = write!(line, " duration {}", text(duration));
        }
        out.line(&line);
    }
    for id in &profile.module_parameters {
        out.line_of(vec![
            Part::Word(Word::ModuleParameter),
            Part::Text(text(id).into_owned()),
        ]);
    }
}

/// A test component's statement, in its place in its block
/// (docs/SCE_TEST_PROFILE.md §4.7, §5.1). Each name is one word, and the one
/// free-text value, a verdict's reason, is last on the line.
fn render_test_statement(statement: &crate::test_component::TestStatement, out: &mut Out<'_>) {
    use crate::test_component::TestStatement;
    let (word, rest) = match statement {
        TestStatement::Setverdict { verdict, reason } => {
            let mut rest = verdict.as_attr().to_string();
            if let Some(reason) = reason {
                let _ = write!(rest, " reason {}", text(reason));
            }
            (Word::SetVerdict, rest)
        }
        TestStatement::StartTimer {
            timer,
            duration,
            durationexpr,
        } => {
            let mut rest = text(timer).into_owned();
            if let Some(duration) = duration {
                let _ = write!(rest, " duration {}", text(duration));
            }
            if let Some(durationexpr) = durationexpr {
                let _ = write!(rest, " durationexpr {}", text(durationexpr));
            }
            (Word::StartTimer, rest)
        }
        TestStatement::StopTimer { timer } => (Word::StopTimer, text(timer).into_owned()),
        TestStatement::DynamicError { why } => (Word::DynamicError, text(why).into_owned()),
    };
    out.line_of(vec![Part::Word(word), Part::Text(rest)]);
}

/// The branch a transition of a `test-component` is
/// (docs/SCE_TEST_PROFILE.md §4.2): its port or its timer, and the template
/// it matches with.
fn render_test_branch(branch: &crate::test_component::TestBranch, out: &mut Out<'_>) {
    let mut line = "branch".to_string();
    if let Some(port) = &branch.receive {
        let _ = write!(line, " receive {}", text(port));
    }
    if let Some(timer) = &branch.timeout {
        let _ = write!(line, " timeout {}", text(timer));
    }
    if let Some(template) = &branch.template.template {
        let _ = write!(line, " template {}", text(template));
    }
    if !branch.template.args.is_empty() {
        let args: Vec<_> = branch.template.args.iter().map(|a| text(a)).collect();
        let _ = write!(line, " args {}", args.join(" "));
    }
    out.line(&line);
}

fn render_donedata(d: &crate::model::DoneData, out: &mut Out<'_>) {
    out.line_of(vec![Part::Word(Word::Done), Part::Glued(":".into())]);
    out.nested(|out| {
        for p in &d.params {
            render_donedata_param(p, out);
        }
        match &d.content {
            crate::model::DoneDataContent::None => {}
            crate::model::DoneDataContent::Expression(e) => out.line_of(vec![
                Part::Word(Word::Content),
                Part::Word(Word::Expr),
                Part::Text(text(e).into_owned()),
            ]),
            // ⚠ `text` stays inside the value for now: it is a grammar
            // word with no `Word` yet, and inventing one in the same edit
            // as a mechanical migration would hide a vocabulary decision
            // inside a refactor. Inline text under every data model is this
            // one kind; the Null data model's had a `literal` of its own
            // until it took the one reading.
            crate::model::DoneDataContent::InlineText(e) => out.line_of(vec![
                Part::Word(Word::Content),
                Part::Text(format!("text {}", text(e))),
            ]),
        }
    });
}

/// One item of executable content.
///
/// The field each tag reads is `Action::authored_fields`, measured over
/// 587 documents; the derived half is deliberately absent, because a
/// reviewer approving `cond_cpp` would be approving SCE's lowering.
/// One action, with its traceability as the first lines under its head.
///
/// ⚠ An `<onentry>` / `<onexit>` block has no node of its own in the
/// model: the parser copies the block's `sce:req` and `sce:provenance`
/// onto every action inside it (`parse_annotated_block`). So a block's
/// requirement reaches the page here, once per action it covers — which
/// is what the model says, and until 2026-09-28 it reached the page not
/// at all, because no action's family was written.
fn render_scxml_action(a: &crate::model::Action, out: &mut Out<'_>) {
    let traced = Traced {
        req: &a.req,
        provenance: &a.provenance,
        unresolved: &a.unresolved,
    };
    out.traced_block(&traced, |out| render_scxml_action_body(a, &traced, out));
}

fn render_scxml_action_body(a: &crate::model::Action, traced: &Traced<'_>, out: &mut Out<'_>) {
    match a.action_type.as_str() {
        "assign" => {
            // The common shape is one line with the expression last. An
            // `<assign>` carrying child content instead becomes a block:
            // `= <expr> content <c>` put free text before a keyword, and
            // one assign in this tree does carry content.
            // ⚠ The block is also what an EMPTY location gets. W3C
            // requires one, but the model can hold a document that
            // omitted it, and rendering that as ` = 1` produces a line
            // starting with the operator — which reads as nothing and
            // cannot be read back. Two fixtures in this tree do it.
            // ⚠ And it is what an assign with a traceability family gets.
            // The family goes under the head line, so the head opens a
            // block, and a block's head names the word that opened it:
            // the endmark shape closes the block by that word, and
            // `x = 1` names none.
            if a.content.is_empty() && !a.location.is_empty() && traced.is_empty() {
                out.line_of(vec![
                    Part::Text(text(&a.location).into_owned()),
                    Part::Text("=".into()),
                    Part::Text(text(&a.expr).into_owned()),
                ]);
            } else {
                let id = text(&a.location);
                let mut head = vec![Part::Word(Word::Assign)];
                if !id.is_empty() {
                    head.push(Part::Text(id.into_owned()));
                }
                head.push(Part::Glued(":".into()));
                out.line_of(head);
                out.nested(|out| {
                    if !a.expr.is_empty() {
                        out.line_of(vec![
                            Part::Word(Word::Expr),
                            Part::Text(text(&a.expr).into_owned()),
                        ]);
                    }
                    if !a.content.is_empty() {
                        out.line_of(vec![
                            Part::Word(Word::Content),
                            Part::Text(text(&a.content).into_owned()),
                        ]);
                    }
                });
            }
        }
        "cancel" => {
            let mut line = vec![Part::Word(Word::Cancel)];
            if !a.sendid.is_empty() {
                line.push(Part::Text(text(&a.sendid).into_owned()));
            }
            if !a.sendidexpr.is_empty() {
                line.push(Part::Text(format!("expr {}", text(&a.sendidexpr))));
            }
            out.line_of(line);
        }
        // ⚠ A label and an expression are two free-text values, so
        // they may not share a line. `<log label="…is: " expr="Var1"/>`
        // is a real W3C document (test307), and while both sat on one
        // line the reader split at the label's own colon and came back
        // with a different label and a different expression — which
        // then RE-RENDERED to the same bytes, so the text round trip
        // could not see it. One value per line, each at the end of it.
        "log" => match (a.label.is_empty(), a.expr.is_empty()) {
            (true, true) => out.line_of(vec![Part::Word(Word::Log)]),
            (false, true) => out.line_of(vec![
                Part::Word(Word::Log),
                Part::Text(text(&a.label).into_owned()),
            ]),
            (true, false) => out.line_of(vec![
                Part::Word(Word::Log),
                Part::Glued(":".into()),
                Part::Text(text(&a.expr).into_owned()),
            ]),
            (false, false) => {
                out.line_of(vec![Part::Word(Word::Log), Part::Glued(":".into())]);
                out.nested(|out| {
                    out.line(&format!("label {}", text(&a.label)));
                    out.line_of(vec![
                        Part::Word(Word::Expr),
                        Part::Text(text(&a.expr).into_owned()),
                    ]);
                });
            }
        },
        "raise" => out.line_of(vec![
            Part::Word(Word::Raise),
            Part::Text(text(&a.event).into_owned()),
        ]),
        "script" => out.line_of(vec![
            Part::Word(Word::Script),
            Part::Text(text(&a.content).into_owned()),
        ]),
        "native_action" => {
            // The effect is stated by every action (docs/adr/0038), so the
            // line always opens a block: the effect, the release when there
            // is one, then one argument per line, as the algorithm's `call`
            // does and for the same reason.
            out.line_of(vec![
                Part::Word(Word::Call),
                Part::Text(text(&a.native_action_name).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                out.line_of(vec![
                    Part::Word(Word::Effect),
                    Part::Text(text(&a.native_action_effect).into_owned()),
                ]);
                if !a.native_action_released_by.is_empty() {
                    out.line_of(vec![
                        Part::Word(Word::ReleasedBy),
                        Part::Text(text(&a.native_action_released_by).into_owned()),
                    ]);
                }
                // An argument that lends is its own word, so the page keeps
                // what the call hands the host (docs/adr/0111, D7).
                for p in &a.params {
                    let keyword = if p.lent { Word::Lend } else { Word::Arg };
                    render_param_into(keyword, p, out);
                }
            });
        }
        "foreach" => {
            // The array is an expression and goes last; the index is an
            // identifier and moves in front of it. Written the other
            // way round, an array containing ` index ` would decide
            // where the line breaks — and 8 foreach in this tree do
            // carry both an array and an index.
            let mut head = vec![
                Part::Word(Word::Foreach),
                Part::Text(text(&a.item).into_owned()),
            ];
            // The key a walk over a map binds (docs/adr/0108, D5), an
            // identifier as the item and the index are.
            if !a.key.is_empty() {
                head.push(Part::Word(Word::Key));
                head.push(Part::Text(text(&a.key).into_owned()));
            }
            if !a.index.is_empty() {
                head.push(Part::Word(Word::Index));
                head.push(Part::Text(text(&a.index).into_owned()));
            }
            head.push(Part::Word(Word::In));
            head.push(Part::Text(text(&a.array).into_owned()));
            head.push(Part::Glued(":".into()));
            out.line_of(head);
            out.nested(|out| {
                for inner in &a.actions {
                    render_scxml_action(inner, out);
                }
            });
        }
        "if" => {
            // ⚠ Descended through the shared definition rather than over the
            // three fields. A renderer has to know each block's SYNTAX, so it
            // looks as though naming them here costs nothing -- but the
            // blocks it would then walk are whichever three somebody
            // remembered, and a fourth arrives silently. Asking
            // `nested_blocks` makes the list the model's, and an unhandled
            // one stops here instead of being rendered as an `elif`.
            for block in a.nested_blocks() {
                let head = match block.role {
                    // `<foreach>`'s body. An `<if>` has none, and rendering
                    // an empty one would emit a headless indent.
                    BlockRole::Body => continue,
                    BlockRole::Then => vec![
                        Part::Word(Word::If),
                        Part::Text(text(&a.cond).into_owned()),
                        Part::Glued(":".into()),
                    ],
                    BlockRole::ElseIf => vec![
                        Part::Word(Word::Elif),
                        Part::Text(text(block.cond.unwrap_or_default()).into_owned()),
                        Part::Glued(":".into()),
                    ],
                    BlockRole::Else if block.actions.is_empty() => continue,
                    BlockRole::Else => vec![Part::Word(Word::Else), Part::Glued(":".into())],
                };
                out.line_of(head);
                out.nested(|out| {
                    for inner in block.actions {
                        render_scxml_action(inner, out);
                    }
                });
            }
        }
        // docs/adr/0111, D3: a send over a link is written as a send is, and
        // told from one by its type.
        "send" | "sce_link_send" => render_send(a, out),
        // A `sce-static` list's statements, in the form an algorithm's
        // `<sce:append>` already renders — one statement, one spelling.
        "sce_append" if a.on_full.is_empty() && a.limit.is_empty() && a.outcome.is_empty() => out
            .line_of(vec![
                Part::Word(Word::Append),
                Part::Text(format!("{} <- {}", text(&a.location), text(&a.expr))),
            ]),
        // docs/adr/0157, D4: an append that declares what it does when its list
        // is full names the list alone, and its value, its policy, its limit and
        // its outcome each stand last on a line of their own, as a map's write
        // does, since a value or a limit is an expression and may hold any word.
        "sce_append" => {
            out.line_of(vec![
                Part::Word(Word::Append),
                Part::Text(text(&a.location).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                out.line_of(vec![
                    Part::Word(Word::Expr),
                    Part::Text(text(&a.expr).into_owned()),
                ]);
                if !a.on_full.is_empty() {
                    out.line(&format!("on-full {}", text(&a.on_full)));
                }
                if !a.limit.is_empty() {
                    out.line(&format!("limit {}", text(&a.limit)));
                }
                if !a.outcome.is_empty() {
                    out.line_of(vec![
                        Part::Word(Word::Outcome),
                        Part::Text(text(&a.outcome).into_owned()),
                    ]);
                }
            });
        }
        "sce_clear" => out.line_of(vec![
            Part::Word(Word::Clear),
            Part::Text(text(&a.location).into_owned()),
        ]),
        // docs/adr/0111, D3: the handle is one name, a variable of its type.
        "sce_handle_end" => out.line_of(vec![
            Part::Word(Word::HandleEnd),
            Part::Text(text(&a.location).into_owned()),
        ]),
        // docs/adr/0111, D3, as amended 2026-12-14: the close of the one
        // instance a handle names, once what it armed is taken, is one line,
        // the handle one place with no space in it; any other form says each
        // attribute it writes on a line of its own.
        "sce_link_close" if !a.location.is_empty() && a.target.is_empty() && a.armed.is_empty() => {
            out.line_of(vec![
                Part::Word(Word::LinkClose),
                Part::Text(text(&a.location).into_owned()),
            ])
        }
        "sce_link_close" => {
            out.line_of(vec![Part::Word(Word::LinkClose), Part::Glued(":".into())]);
            out.nested(|out| {
                for (clause, value) in [
                    ("link", &a.location),
                    ("every", &a.target),
                    ("armed", &a.armed),
                ] {
                    if !value.is_empty() {
                        out.line(&format!("{clause} {}", text(value)));
                    }
                }
            });
        }
        // docs/adr/0108, D3 and D4: the map is one name; the key, the value and
        // the outcome each stand last on a line of their own, since a key or a
        // value is an expression and may hold any word.
        "sce_put" | "sce_remove" => {
            let word = if a.action_type == "sce_put" {
                Word::Put
            } else {
                Word::Remove
            };
            out.line_of(vec![
                Part::Word(word),
                Part::Text(text(&a.location).into_owned()),
                Part::Glued(":".into()),
            ]);
            out.nested(|out| {
                for (clause, value) in [
                    (Word::Key, &a.key),
                    (Word::Expr, &a.expr),
                    (Word::Outcome, &a.outcome),
                ] {
                    if !value.is_empty() {
                        out.line_of(vec![
                            Part::Word(clause),
                            Part::Text(text(value).into_owned()),
                        ]);
                    }
                }
            });
        }
        // docs/adr/0108, D6 item 2: the call is an expression and stands last;
        // the location, one name with no space in it, stands before it as an
        // assignment's does. `call:` with no name is never a host action's
        // head, which names its operation.
        "sce_call" if a.location.is_empty() => out.line_of(vec![
            Part::Word(Word::Call),
            Part::Glued(":".into()),
            Part::Text(text(&a.expr).into_owned()),
        ]),
        "sce_call" => out.line_of(vec![
            Part::Word(Word::Call),
            Part::Text(text(&a.location).into_owned()),
            Part::Text("=".into()),
            Part::Text(text(&a.expr).into_owned()),
        ]),
        // docs/adr/0087, section 2.1: each of the four is one name or path, with
        // no space in it, so each keyword selects the one after it.
        "sce_lift" if a.lift_codec.is_empty() => out.line_of(vec![
            Part::Word(Word::Lift),
            Part::Text(format!(
                "{} as {} into {} else {}",
                text(&a.lift_text),
                text(&a.lift_schema),
                text(&a.location),
                text(&a.lift_refusal)
            )),
        ]),
        // docs/adr/0163, D12: a lift by a text codec names the codec after `by`
        // where a lift by schema names the schema after `as`.
        "sce_lift" => out.line_of(vec![
            Part::Word(Word::Lift),
            Part::Text(format!(
                "{} by {} into {} else {}",
                text(&a.lift_text),
                text(&a.lift_codec),
                text(&a.location),
                text(&a.lift_refusal)
            )),
        ]),
        // docs/adr/0185, D1: as a lift's, each part is one name or path with no
        // space in it, and the refusal, where the print names one, stands last.
        "sce_print" if a.print_refusal.is_empty() => out.line_of(vec![
            Part::Word(Word::Print),
            Part::Text(format!(
                "{} as {} into {}",
                text(&a.expr),
                text(&a.print_schema),
                text(&a.location)
            )),
        ]),
        "sce_print" => out.line_of(vec![
            Part::Word(Word::Print),
            Part::Text(format!(
                "{} as {} into {} else {}",
                text(&a.expr),
                text(&a.print_schema),
                text(&a.location),
                text(&a.print_refusal)
            )),
        ]),
        // docs/adr/0087, section 3.1, item 6: the template's alias and the
        // variable are each one name, and each hole's value is the last thing
        // on its own line, so a value holding ` = ` keeps it.
        "sce_render" => {
            out.line_of(vec![
                Part::Word(Word::Render),
                Part::Text(format!(
                    "{} into {}",
                    text(&a.render_template),
                    text(&a.location)
                )),
            ]);
            out.nested(|out| {
                for set in &a.render_sets {
                    out.line(&format!("set {} = {}", text(&set.name), text(&set.expr)));
                }
            });
        }
        "sce_dynamic_error" | "sce_setverdict" | "sce_start_timer" | "sce_stop_timer" => {
            match &a.test_statement {
                Some(statement) => render_test_statement(statement, out),
                None => out.line(&format!("<unrendered action {}>", text(&a.action_type))),
            }
        }
        other => match (
            crate::forge::graph::Search::of_action_type(other),
            &a.graph_statement,
        ) {
            (Some(search), Some(statement)) => render_graph_statement(search, statement, out),
            _ => out.line(&format!("<unrendered action {}>", text(other))),
        },
    }
}

/// A graph (docs/adr/0165, D1), a machine's or an algorithm's: `graph <id>:`,
/// and under it its two tables, each one name, and each expression over an
/// entry last on a line of its own, since it may hold any word.
fn render_graph_decl(g: &crate::model::GraphDecl, out: &mut Out<'_>) {
    out.line_of(vec![
        Part::Word(Word::Graph),
        Part::Text(text(&g.id).into_owned()),
        Part::Glued(":".into()),
    ]);
    out.nested(|out| {
        out.line(&format!("nodes {}", text(&g.nodes)));
        out.line(&format!("edges {}", text(&g.edges)));
        out.line(&format!("tail {}", text(&g.tail)));
        out.line(&format!("head {}", text(&g.head)));
        if !g.weight.is_empty() {
            out.line(&format!("weight {}", text(&g.weight)));
        }
        if g.symmetric {
            out.line("symmetric");
        }
    });
}

/// The word a statement over a graph opens its block with: the one its
/// element is named by, in the default lexicon.
fn search_word(search: crate::forge::graph::Search) -> Word {
    use crate::forge::graph::Search;
    match search {
        Search::Reach => Word::Reach,
        Search::BreadthFirst => Word::BreadthFirst,
        Search::ShortestPaths => Word::ShortestPaths,
        Search::TopologicalOrder => Word::TopologicalOrder,
        Search::Prune => Word::Prune,
    }
}

/// A statement over a graph (docs/adr/0165, D3): `<statement> <graph>:`, the
/// graph one name, and under it its roots, an expression, and each result
/// with the variable it is written to, each last on a line of its own.
fn render_graph_statement(
    search: crate::forge::graph::Search,
    statement: &crate::model::GraphStatement,
    out: &mut Out<'_>,
) {
    out.line_of(vec![
        Part::Word(search_word(search)),
        Part::Text(text(&statement.graph).into_owned()),
        Part::Glued(":".into()),
    ]);
    out.nested(|out| {
        if !statement.roots.is_empty() {
            out.line(&format!("roots {}", text(&statement.roots)));
        }
        for result in &statement.results {
            out.line(&format!(
                "{} {}",
                text(&result.name),
                text(&result.variable)
            ));
        }
    });
}

/// `<keyword> <name>`, plus the one clause it carries — or a block when
/// it carries both.
///
/// ⚠ **One free-text value per line, at the end of it.** A `<param>`
/// carries two, an expression and a location, and while both shared a
/// line the separator decided where each ended. Measured 2026-09-20:
/// `param first from a` read back as a param with **no location at
/// all**, because the reader looked for ` from ` and the line began
/// with `from `; four W3C documents lost their location that way. The
/// keyword after the name now selects the clause and the rest of the
/// line is the value, so a value containing ` from ` or ` = ` cannot
/// move the boundary.
fn render_param_into(keyword: Word, p: &crate::model::Param, out: &mut Out<'_>) {
    let name = Part::Text(text(&p.name).into_owned());
    match (p.expr.is_empty(), p.location.is_empty()) {
        (true, true) => out.line_of(vec![Part::Word(keyword), name]),
        (false, true) => out.line_of(vec![
            Part::Word(keyword),
            name,
            Part::Text("=".into()),
            Part::Text(text(&p.expr).into_owned()),
        ]),
        (true, false) => out.line_of(vec![
            Part::Word(keyword),
            name,
            Part::Word(Word::From),
            Part::Text(text(&p.location).into_owned()),
        ]),
        (false, false) => {
            out.line_of(vec![Part::Word(keyword), name, Part::Glued(":".into())]);
            out.nested(|out| {
                out.line_of(vec![
                    Part::Word(Word::Expr),
                    Part::Text(text(&p.expr).into_owned()),
                ]);
                out.line_of(vec![
                    Part::Word(Word::From),
                    Part::Text(text(&p.location).into_owned()),
                ]);
            });
        }
    }
}

/// The same grammar for `<donedata>`'s param, whose clauses are
/// optional rather than empty-when-absent.
///
/// ⚠ A clause keyword with nothing after it is the EMPTY value; no
/// clause line at all is the absent one. `<param name="Var3"
/// location=""/>` is a real document here (W3C test298 references a
/// location that does not exist, on purpose), so collapsing the two
/// would move the IR across the round trip.
fn render_donedata_param(p: &crate::model::DoneDataParam, out: &mut Out<'_>) {
    /// The clause, and its value only when there is one. ⚠ A bare
    /// keyword IS the empty value here, so the value part is dropped
    /// rather than emitted empty — a trailing separator would be a
    /// space the page carries and the reader has to guess about.
    fn clause(keyword: Word, value: &str) -> Vec<Part> {
        if value.is_empty() {
            vec![Part::Word(keyword)]
        } else {
            vec![Part::Word(keyword), Part::Text(text(value).into_owned())]
        }
    }
    let name = Part::Text(text(&p.name).into_owned());
    match (&p.expr, &p.location) {
        (None, None) => out.line_of(vec![Part::Word(Word::Param), name]),
        (Some(e), None) => {
            let mut parts = vec![Part::Word(Word::Param), name, Part::Text("=".into())];
            if !e.is_empty() {
                parts.push(Part::Text(text(e).into_owned()));
            }
            out.line_of(parts);
        }
        (None, Some(l)) => {
            let mut parts = vec![Part::Word(Word::Param), name];
            parts.extend(clause(Word::From, l));
            out.line_of(parts);
        }
        (Some(e), Some(l)) => {
            out.line_of(vec![Part::Word(Word::Param), name, Part::Glued(":".into())]);
            out.nested(|out| {
                out.line_of(clause(Word::Expr, e));
                out.line_of(clause(Word::From, l));
            });
        }
    }
}

/// A `<send>`, as a block when it carries more than its event.
///
/// ⚠ The block is not decoration. `content`, `contentexpr` and the
/// expression clauses carry author text, and while they sat mid-line
/// after other clauses a value containing ` to ` or ` with ` decided
/// where the line broke. Both tokens DO occur inside authored strings
/// in this tree (measured: 5 and 2 occurrences). One free-text value
/// per line, at the end of it, removes the question instead of betting
/// that no author writes the word.
///
/// A bare `send <event>` stays one line: with nothing after the event
/// there is nothing to be ambiguous about, and most sends are that.
fn render_send(a: &crate::model::Action, out: &mut Out<'_>) {
    // A `test-component`'s send names its template and the variables bound
    // to its parameters (docs/SCE_TEST_PROFILE.md §11.5).
    let test_template = a
        .test_template
        .as_ref()
        .and_then(|used| used.template.as_deref())
        .unwrap_or("");
    let template_args = a
        .test_template
        .as_ref()
        .map(|used| used.args.join(" "))
        .unwrap_or_default();
    let clauses: Vec<(&str, &str)> = [
        ("eventexpr", a.eventexpr.as_str()),
        ("to", a.target.as_str()),
        ("to-expr", a.targetexpr.as_str()),
        ("type", a.send_type.as_str()),
        ("type-expr", a.typeexpr.as_str()),
        ("after", a.delay.as_str()),
        ("after-expr", a.delayexpr.as_str()),
        ("id", a.id.as_str()),
        ("id-into", a.idlocation.as_str()),
        ("namelist", a.namelist.as_str()),
        ("content", a.content.as_str()),
        ("content-expr", a.contentexpr.as_str()),
        ("answers", a.answers.as_str()),
        ("origin", a.observed_origin.as_str()),
        ("version", a.observed_version.as_str()),
        ("test-template", test_template),
        ("template-args", template_args.as_str()),
    ]
    .into_iter()
    .filter(|(_, v)| !v.is_empty())
    .collect();

    if clauses.is_empty() && a.params.is_empty() {
        out.line_of(vec![
            Part::Word(Word::Send),
            Part::Text(text(&a.event).into_owned()),
        ]);
        return;
    }

    // ⚠ `send:` with no event is a real shape — the document computed
    // the name (`<send eventexpr=…>`), and the reader's guard did not
    // admit it until this session. As parts the absent name is simply
    // a part that is not pushed.
    let mut head = vec![Part::Word(Word::Send)];
    if !a.event.is_empty() {
        head.push(Part::Text(text(&a.event).into_owned()));
    }
    head.push(Part::Glued(":".into()));
    out.line_of(head);
    out.nested(|out| {
        for (name, value) in clauses {
            // The deployment binds a target, so its facts belong under
            // the clause that names one, which is why `to` is a word: the
            // line may open a block. `to-expr` is deliberately not
            // annotated: an expression is resolved at run time and the
            // deployment has nothing to say about it — the builder
            // records that as a machine-level fact instead, where it
            // reads as "this send could not be resolved" rather than as
            // an absence nobody notices.
            if name == "to" {
                out.line_of(vec![
                    Part::Word(Word::To),
                    Part::Text(text(value).into_owned()),
                ]);
                out.annotate_target(value);
            } else {
                out.line(&format!("{name} {}", text(value)));
            }
        }
        for p in &a.params {
            render_param_into(Word::Param, p, out);
        }
    });
}

// ── Codec ──────────────────────────────────────────────────────
//
// The widest declarative kind: `CodecField` alone carries eighteen
// fields. A field is therefore rendered as a BLOCK rather than as one
// line — a line naming all eighteen would be unreadable, and an
// unreadable rendering fails the only purpose this module has.

fn endian_word(e: Endian) -> Word {
    match e {
        Endian::Big => Word::Big,
        Endian::Little => Word::Little,
        Endian::Native => Word::Native,
    }
}

/// A bound as its attribute writes it (docs/adr/0077, section 8): `name=N`
/// where a limit names it, the bare number where none does. The number is the
/// one the build holds.
fn bound_words(n: u32, limit: Option<&str>) -> String {
    match limit {
        Some(name) => format!("{name}={n}"),
        None => n.to_string(),
    }
}

/// The words after `size`; `depth_limit` is the limit a chain's
/// `max-depth` names, written in it.
fn bit_size_words(b: &BitSize, depth_limit: Option<&str>) -> String {
    match b {
        BitSize::Fixed { bits } => format!("fixed {bits}"),
        BitSize::Tail => "tail".to_string(),
        BitSize::LengthRef { .. } => "length-ref".to_string(),
        BitSize::Vle { width_bits } => format!("vle {width_bits}"),
        BitSize::QuicVarint { width_bits } => format!("quic-varint {width_bits}"),
        BitSize::Repeat { count_ref } => match count_ref {
            CountRef::LengthField(f) => format!("repeat length-field {}", text(f)),
            CountRef::UntilEof => "repeat until-eof".to_string(),
            CountRef::UntilUnmatched => "repeat until-unmatched".to_string(),
        },
        // The entry identifier, the flag-inputs the chain supplies entry by
        // entry and its admission are clause lines of their own (`entry-id …`,
        // `entry-flag-bind …`, `admit …`; `render_codec_field`), not words here:
        // the words after `size` are read back by position, and an optional
        // word in the middle would make every later one ambiguous.
        BitSize::TlvChain {
            max_depth,
            terminate_on,
            entry_id: _,
            entry_binds: _,
            admission: _,
        } => {
            let terminate = match terminate_on {
                TlvTerminateStrategy::ExhaustOrDepth => "exhaust-or-depth".to_string(),
                TlvTerminateStrategy::EntryFlag { flag_name } => {
                    format!("entry-flag {}", text(flag_name))
                }
            };
            // The depth keeps its position whether the protocol states one:
            // `none` where it does not (docs/adr/0077 §7).
            let depth =
                max_depth.map_or_else(|| "none".to_string(), |d| bound_words(d, depth_limit));
            format!("tlv-chain max-depth {depth} terminate {terminate}")
        }
        BitSize::Embed => "embed".to_string(),
    }
}

/// A `present-if` formula (docs/adr/0100 §1.3).
///
/// The scope of each atom is printed as a word (`local` / `input` /
/// `chain`) rather than in the attribute's own encoding. The distinction
/// decides which document the flag is read from, so a reviewer has to see it;
/// spelling it out is the only form that says so without the reader knowing
/// the attribute grammar. A chain-membership test reads
/// `chain:<chain> has <value>`, the value as the author wrote it. The
/// operators are words too: `not`, `and`, `or`, a comparison `is` or
/// `is not` its constant, and a group in parentheses where the precedence of
/// the words (`not`, then `is`, then `and`, then `or`) would read it
/// otherwise, so a disjunction of clauses reads as it did before the formula.
fn present_if_words(p: &PresentIfPredicate) -> String {
    // An operand of `and` is grouped where it is an `or` (or an `and`,
    // which the parser keeps flat), and an operand of `or` where it is an
    // `or`, which the parser keeps flat too.
    let grouped = |q: &PresentIfPredicate, inside_and: bool| match q {
        PresentIfPredicate::Or(_) => format!("({})", present_if_words(q)),
        PresentIfPredicate::And(_) if inside_and => format!("({})", present_if_words(q)),
        _ => present_if_words(q),
    };
    match p {
        PresentIfPredicate::Atom(atom) => present_if_atom_words(atom),
        PresentIfPredicate::Cmp(cmp) => format!(
            "{} is {}{}",
            present_if_atom_words(&cmp.operand),
            match cmp.op {
                PresentIfOp::Eq => "",
                PresentIfOp::Ne => "not ",
            },
            crate::source_literal::as_written(&cmp.value_text, cmp.value)
        ),
        PresentIfPredicate::Not(inner) => match inner.as_ref() {
            PresentIfPredicate::Atom(atom) => format!("not {}", present_if_atom_words(atom)),
            other => format!("not ({})", present_if_words(other)),
        },
        PresentIfPredicate::And(each) => each
            .iter()
            .map(|q| grouped(q, true))
            .collect::<Vec<_>>()
            .join(" and "),
        PresentIfPredicate::Or(each) => {
            let mut s = String::new();
            for (at, q) in each.iter().enumerate() {
                if at > 0 {
                    s.push_str(" or ");
                }
                s.push_str(&grouped(q, false));
            }
            s
        }
    }
}

/// One atom of a `present-if` formula, its scope a word.
fn present_if_atom_words(p: &PresentIfAtom) -> String {
    match p.scope {
        PresentIfScope::Local => format!("local:{}.{}", text(&p.field_id), text(&p.flag_name)),
        PresentIfScope::Input => format!("input:{}.{}", text(&p.field_id), text(&p.flag_name)),
        PresentIfScope::Chain => format!(
            "chain:{} has {}",
            text(&p.field_id),
            crate::source_literal::as_written(&p.entry_id_text, p.entry_id.unwrap_or_default())
        ),
    }
}

fn render_codec(m: &CodecModel) -> Vec<Node> {
    if m.encoding == CodecEncoding::Cbor {
        return render_cbor_codec(m);
    }
    if m.encoding == CodecEncoding::ContentLine {
        return render_content_line_codec(m);
    }
    let mut out = Out::new();
    let mut head = vec![
        Part::Word(Word::Codec),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Endian),
        Part::Word(endian_word(m.default_endian)),
    ];
    if let Some(n) = m.input_length {
        head.push(Part::Word(Word::InputLength));
        head.push(Part::Text(n.to_string()));
    }
    // docs/adr/0232: a writer that reads the consumer's value where it lies.
    if m.source.is_in_place() {
        head.push(Part::Word(Word::InPlace));
    }
    if m.frequency == CodecFrequency::PerLink {
        head.push(Part::Word(Word::PerLink));
    }
    if m.encode_may_fail {
        head.push(Part::Word(Word::EncodeMayFail));
    }
    out.line_of(head);

    out.nested(|out| {
        // docs/adr/0199, D1: each admission set the document names, in its
        // order, every rule written out.
        for set in &m.admission_sets {
            out.line_of(vec![
                Part::Word(Word::AdmissionSet),
                Part::Text(format!(
                    "{} unknown-mandatory {} reserved {} unread-body {}",
                    word(&set.name),
                    if set.refuse_unknown_mandatory {
                        "refuse"
                    } else {
                        "read-past"
                    },
                    if set.refuse_reserved {
                        "refuse"
                    } else {
                        "read"
                    },
                    if set.refuse_unread_body {
                        "refuse"
                    } else {
                        "read-past"
                    },
                )),
            ]);
            // Each body the set reads by a codec of its own, under the set
            // (docs/adr/0199, amendment of 2026-12-10).
            out.nested(|out| {
                for body in &set.bodies {
                    out.line(&format!(
                        "body {} {} codec {}",
                        word(&body.chain),
                        crate::source_literal::as_written(&body.id_text, body.id),
                        word(&body.codec)
                    ));
                }
            });
        }
        for fi in &m.flag_inputs {
            out.line(&format!("flag-input {} width {}", text(&fi.name), fi.width));
        }
        // docs/adr/0222: each limit the build that compiles the tree fixes, in
        // the order the document declares them. A field's `max-size <name>=<n>`
        // that names one is bounded by it.
        for limit in &m.build_limits {
            out.line(&format!("build-limit {}", text(limit)));
        }
        for f in &m.fields {
            render_codec_field(f, out);
        }
        if let Some(v) = &m.variant {
            render_codec_variant(v, out);
        }
        for tv in &m.test_vectors {
            render_codec_test_vector(tv, out);
        }
    });
    out.nodes
}

/// `codec <name> encoding cbor [per-link] [encode-may-fail]`, then one line per map entry:
/// `entry <id>: <type> key <n> [length <n>]`, where `<type>` is the bare type
/// of an entry that must be present and `optional<T>` that of one that may be
/// absent (docs/adr/0055, section 8), spelled as the one type grammar writes
/// it, every bound in it (`string[64]`, `list<record:R>[8]`), but for an exact
/// byte string, whose bound is its `length` (docs/adr/0101, section 1.2).
fn render_cbor_codec(m: &CodecModel) -> Vec<Node> {
    let mut out = Out::new();
    let mut head = vec![
        Part::Word(Word::Codec),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Encoding),
        Part::Word(Word::Cbor),
    ];
    if m.frequency == CodecFrequency::PerLink {
        head.push(Part::Word(Word::PerLink));
    }
    if m.encode_may_fail {
        head.push(Part::Word(Word::EncodeMayFail));
    }
    out.line_of(head);
    out.nested(|out| {
        for e in &m.cbor_entries {
            // An exact length is the bound of its byte string: the page writes
            // it once, as `length`, over the type with no bracket, as a
            // document does (docs/adr/0101, section 1.2).
            let ty = match e.length {
                Some(_) => e.sce_type.written().without_outer_bound().to_string(),
                None => e.sce_type.to_string(),
            };
            let mut line = format!("entry {}: {ty} key {}", text(&e.id), e.key);
            if let Some(n) = e.length {
                let _ = write!(line, " length {n}");
            }
            out.line(&line);
        }
    });
    out.nodes
}

/// `codec <name> encoding content-line component <C> [per-link] [encode-may-fail]`, then
/// one line per entry:
/// `entry <id>: <type> property <P> [param <Q>] [text] [max-size <n>]
/// [max-count <n>]` (docs/adr/0010), where `<type>` is the bare type of an entry
/// that must be present and `optional<T>` that of one that may be absent
/// (docs/adr/0055, section 8).
fn render_content_line_codec(m: &CodecModel) -> Vec<Node> {
    let mut out = Out::new();
    let Some(content) = &m.content_line else {
        return out.nodes;
    };
    let mut head = vec![
        Part::Word(Word::Codec),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Encoding),
        Part::Word(Word::ContentLine),
        Part::Word(Word::Component),
        Part::Text(text(&content.component).into_owned()),
    ];
    if m.frequency == CodecFrequency::PerLink {
        head.push(Part::Word(Word::PerLink));
    }
    if m.encode_may_fail {
        head.push(Part::Word(Word::EncodeMayFail));
    }
    out.line_of(head);
    out.nested(|out| {
        for e in &content.entries {
            let mut line = format!(
                "entry {}: {} property {}",
                text(&e.id),
                e.sce_type.as_attr(),
                text(&e.property)
            );
            if let Some(param) = &e.param {
                let _ = write!(line, " param {}", text(param));
            }
            if e.text {
                line.push_str(" text");
            }
            if let Some(n) = e.max_size {
                let _ = write!(
                    line,
                    " max-size {}",
                    bound_words(n, e.max_size_limit.as_deref())
                );
            }
            if e.repeated {
                line.push_str(" repeated");
            }
            if let Some(n) = e.max_count {
                let _ = write!(
                    line,
                    " max-count {}",
                    bound_words(n, e.max_count_limit.as_deref())
                );
            }
            if let Some(separator) = &e.separator {
                let _ = write!(line, " separator {separator}");
            }
            if let Some(n) = e.max_values {
                let _ = write!(
                    line,
                    " max-values {}",
                    bound_words(n, e.max_values_limit.as_deref())
                );
            }
            out.line(&line);
        }
    });
    out.nodes
}

/// `codec <name> encoding grammar [per-link] [encode-may-fail]`, then the codec's type and
/// its grammar (docs/adr/0163, D2 and D3), each author text one word
/// ([`word`]):
///
/// ```text
/// codec semver_text encoding grammar encode-may-fail
///   type record:Version
///   token number decimal regexp 0|[1-9][0-9]*
///   rule version type record:Version
///     field major token number
///     literal .
///     list pre rule identifier
///       prefix -
///       separator .
///     option build token build
///       prefix + over plus
///     cases
///       case numeric
///         field number token number
/// ```
///
/// A literal clause is the text, then `insensitive` and an `over <token>` for each
/// token it wins over; a token's is its name, its conversion, `lower`, its
/// `over` clauses, then `regexp`. A text or an expression that is empty has no
/// word to be written as, and the page is refused rather than written without
/// it.
fn render_grammar_codec(m: &CodecModel) -> Result<Vec<Node>, Unsupported> {
    let mut out = Out::new();
    let mut head = vec![
        Part::Word(Word::Codec),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Encoding),
        Part::Word(Word::Grammar),
    ];
    if m.frequency == CodecFrequency::PerLink {
        head.push(Part::Word(Word::PerLink));
    }
    if m.encode_may_fail {
        head.push(Part::Word(Word::EncodeMayFail));
    }
    out.line_of(head);
    let Some(grammar) = &m.grammar else {
        return Err(Unsupported::feature(
            "codec",
            "sce:encoding=\"grammar\" with no grammar",
        ));
    };
    out.nested(|out| {
        out.line(&format!("type {}", grammar.sce_type));
        for token in &grammar.tokens {
            let mut line = format!(
                "token {} {}",
                word(&token.name),
                match token.value {
                    GrammarTokenValue::Text => "text",
                    GrammarTokenValue::Decimal => "decimal",
                    GrammarTokenValue::Hex => "hex",
                }
            );
            if token.lower {
                line.push_str(" lower");
            }
            for over in &token.over {
                let _ = write!(line, " over {}", word(over));
            }
            if token.regexp.is_empty() {
                out.refuse("a grammar token whose regexp is empty");
            }
            let _ = write!(line, " regexp {}", word(&token.regexp));
            out.line(&line);
        }
        for rule in &grammar.rules {
            out.line_of(vec![
                Part::Word(Word::Rule),
                Part::Text(format!("{} type {}", word(&rule.name), rule.sce_type)),
            ]);
            out.nested(|out| render_grammar_parts(&rule.body, out));
        }
    });
    if let Some(gap) = out.refused {
        return Err(Unsupported::feature("codec", gap));
    }
    Ok(out.nodes)
}

/// The parts of a grammar rule or case, one line each, an option's and a list's
/// literals and a choice's cases nested under it.
fn render_grammar_parts(parts: &[GrammarPart], out: &mut Out<'_>) {
    let read = |read: &GrammarRead| match read {
        GrammarRead::Token(name) => format!("token {}", word(name)),
        GrammarRead::Rule(name) => format!("rule {}", word(name)),
    };
    for part in parts {
        match part {
            GrammarPart::Literal { literal } => {
                let line = grammar_literal("literal", literal, out);
                out.line(&line);
            }
            GrammarPart::Field { name, read: by } => {
                out.line(&format!("field {} {}", word(name), read(by)));
            }
            GrammarPart::Optional {
                field,
                prefix,
                value,
            } => {
                out.line_of(vec![
                    Part::Word(Word::Optional),
                    Part::Text(format!("{} {}", word(field), read(value))),
                ]);
                out.nested(|out| {
                    if let Some(prefix) = prefix {
                        let line = grammar_literal("prefix", prefix, out);
                        out.line(&line);
                    }
                });
            }
            GrammarPart::List {
                field,
                prefix,
                separator,
                element,
            } => {
                out.line_of(vec![
                    Part::Word(Word::List),
                    Part::Text(format!("{} {}", word(field), read(element))),
                ]);
                out.nested(|out| {
                    for (clause, literal) in [("prefix", prefix), ("separator", separator)] {
                        if let Some(literal) = literal {
                            let line = grammar_literal(clause, literal, out);
                            out.line(&line);
                        }
                    }
                });
            }
            GrammarPart::Cases { cases } => {
                out.line_of(vec![Part::Word(Word::Cases)]);
                out.nested(|out| {
                    for case in cases {
                        out.line_of(vec![Part::Word(Word::Case), Part::Text(word(&case.name))]);
                        out.nested(|out| render_grammar_parts(&case.body, out));
                    }
                });
            }
        }
    }
}

/// `<clause> <text> [insensitive] [over <token>]...`: a fixed text of a grammar.
fn grammar_literal(clause: &str, literal: &GrammarLiteral, out: &mut Out<'_>) -> String {
    if literal.text.is_empty() {
        out.refuse("a grammar literal whose text is empty");
    }
    let mut line = format!("{clause} {}", word(&literal.text));
    if literal.insensitive {
        line.push_str(" insensitive");
    }
    for over in &literal.over {
        let _ = write!(line, " over {}", word(over));
    }
    line
}

fn render_codec_field(f: &CodecField, out: &mut Out<'_>) {
    // ⚠ Two words, not `<byte>.<bit>`. The dotted form round-trips
    // perfectly and reads to a person as a decimal: a field the author
    // wrote as `byte="0" bit-offset="5"` came out as `at 0.5`, in which
    // neither number they typed appears. On a surface whose whole job
    // is being held against a specification, a composite that looks
    // like a different kind of value is the same failure as respelling
    // one.
    let at = match f.bit_offset {
        Some(b) => format!("byte {} bit {b}", f.byte_offset),
        None => format!("byte {}", f.byte_offset),
    };
    out.line_of(vec![
        Part::Word(Word::Field),
        Part::Text(format!(
            "{}: {} at {at} size {}",
            text(&f.id),
            f.sce_type.as_attr(),
            bit_size_words(&f.bit_size, f.max_depth_limit.as_deref())
        )),
    ]);
    out.nested(|out| {
        if let Some(e) = f.endian {
            out.line_of(vec![Part::Word(Word::Endian), Part::Word(endian_word(e))]);
        }
        if let Some(n) = f.max_size {
            out.line(&format!(
                "max-size {}",
                bound_words(n, f.max_size_limit.as_deref())
            ));
        }
        if let Some(v) = f.length_field() {
            out.line(&format!("length-field {}", text(v)));
        }
        if let Some(n) = f.length_arith {
            out.line(&format!("length-arith {n}"));
        }
        if let Some(n) = f.max_count {
            out.line(&format!(
                "max-count {}",
                bound_words(n, f.max_count_limit.as_deref())
            ));
        }
        if let Some(v) = &f.repeat_body_alias {
            out.line(&format!("repeat-body {}", text(v)));
        }
        if let Some(v) = &f.tlv_chain_body_alias {
            out.line(&format!("tlv-body {}", text(v)));
        }
        if let BitSize::TlvChain {
            entry_id: Some(id), ..
        } = &f.bit_size
        {
            match &id.carrier {
                Some(carrier) => {
                    out.line(&format!("entry-id {}.{}", text(carrier), text(&id.name)))
                }
                None => out.line(&format!("entry-id {}", text(&id.name))),
            }
            // One flag per line, in the order the author listed them: a
            // line carries one free-text value and it comes last.
            for flag in &id.except {
                out.line(&format!(
                    "entry-id-except {}.{}",
                    text(&id.name),
                    text(flag)
                ));
            }
        }
        // One bind per line, in the order the author wrote them, after the
        // identifier each reads its value from. The value as the author
        // wrote it: an identifier is written in hex.
        if let BitSize::TlvChain { entry_binds, .. } = &f.bit_size {
            for bind in entry_binds {
                out.line(&format!(
                    "entry-flag-bind {} previous-entry-id {}",
                    text(&bind.input),
                    crate::source_literal::as_written(
                        &bind.previous_entry_id_text,
                        bind.previous_entry_id
                    )
                ));
            }
        }
        // Which entries the chain admits (docs/adr/0173 decision 5), after the
        // identifier it reads: its head on one line, then one line per identity
        // it knows, in the order the author wrote them, each as written.
        if let BitSize::TlvChain {
            admission: Some(admission),
            ..
        } = &f.bit_size
        {
            out.line(&format!(
                "admit unknown-mandatory refuse mandatory-flag {}.{}",
                text(&admission.mandatory_carrier),
                text(&admission.mandatory_flag)
            ));
            // docs/adr/0199, D2: the reserved value, as written, and the
            // chain's own refusal of it; a chain whose rule reads it, the
            // default, writes no word.
            if let Some(reserved) = &admission.reserved {
                out.line(&format!(
                    "admit-reserved {}.{} value {}{}",
                    word(&reserved.carrier),
                    word(&reserved.flag),
                    crate::source_literal::as_written(&reserved.value_text, reserved.value),
                    if reserved.refuse { " refuse" } else { "" }
                ));
            }
            // docs/adr/0199, D7: the parts placed by identity; a chain held
            // as its list, the default, writes no line.
            if admission.place_by_identity {
                out.line("admit-place by-identity");
            }
            // docs/adr/0180, amendment of 2026-12-18: the chain's tail beside
            // the identities it writes from fields of their own; a chain that
            // states none writes no line.
            if let Some(tail) = admission.tail {
                out.line(match tail {
                    crate::forge::model::TlvTail::List => "admit-tail list",
                    crate::forge::model::TlvTail::Unlisted => "admit-tail none",
                });
            }
            // Each identity whole, its id and the mandatory mark its entries
            // bear (docs/adr/0199, amendment of 2026-12-10), then its repeat,
            // then each optional part in one order: the field it is kept in,
            // its build feature and the codec its body is read by
            // (docs/adr/0180 D6, docs/adr/0199 D3 and D4).
            for known in &admission.known {
                // Each a value in the middle of the line, spelled as one word.
                let part = |keyword: &str, value: Option<&str>| {
                    value.map_or_else(String::new, |value| format!(" {keyword} {}", word(value)))
                };
                out.line(&format!(
                    "known {} mandatory {} repeat {}{}{}{}",
                    crate::source_literal::as_written(&known.id_text, known.id),
                    known.mandatory,
                    match known.repeat {
                        TlvRepeat::Last => "last",
                        TlvRepeat::Refuse => "refuse",
                    },
                    part("keep", known.keep.as_deref()),
                    part("feature", known.feature.as_deref()),
                    part("body", known.body.as_deref()),
                ));
            }
        }
        if let Some(v) = &f.embed_body_alias {
            out.line(&format!("embed-body {}", text(v)));
        }
        if let Some(v) = &f.embed_length_from {
            out.line(&format!("embed-length-from {}", text(v)));
        }
        if let Some(n) = f.dma_burst_align {
            out.line(&format!("dma-align {n}"));
        }
        if let Some(q) = &f.quantity {
            out.line(&format!("quantity {} {} {}", q.scale, q.offset, q.unit));
        }
        // docs/adr/0100 §3: the one value the frame holds in the field, as
        // the author spelled it.
        if let Some(v) = f.fixed {
            out.line(&format!(
                "fixed {}",
                text(&crate::source_literal::as_written(&f.fixed_text, v))
            ));
        }
        // docs/adr/0100 §6: the values the frame may hold, as the author
        // spelled them, and a byte string that holds a byte that is not zero.
        if let Some(range) = f.range {
            out.line(&format!(
                "range {}",
                text(&crate::source_literal::as_written(&f.range_text, range))
            ));
        }
        if f.nonzero {
            out.line("nonzero");
        }
        if let Some(p) = &f.present_if {
            out.line(&format!("present-if {}", present_if_words(p)));
        }
        if let Some(feature) = &f.feature {
            out.line(&format!("feature {}", text(feature)));
        }
        for fl in &f.flags {
            render_flag_def("flag", fl, out);
        }
    });
}

fn render_flag_def(keyword: &str, fl: &FlagDef, out: &mut Out<'_>) {
    let mut line = format!(
        "{keyword} {} bit {} width {}",
        text(&fl.name),
        fl.bit,
        fl.width
    );
    if let Some(v) = fl.value {
        // The author's spelling. A wire constant is written in hex.
        let _ = write!(
            line,
            " value {}",
            text(&crate::source_literal::as_written(&fl.value_text, v))
        );
    }
    // docs/adr/0100 §3: a flag states `value` or `fixed`, never both, so the
    // word after the width says which constant the number is.
    if let Some(v) = fl.fixed {
        let _ = write!(
            line,
            " fixed {}",
            text(&crate::source_literal::as_written(&fl.fixed_text, v))
        );
    }
    out.line(&line);
}

fn render_codec_variant(v: &CodecVariant, out: &mut Out<'_>) {
    let mut head = vec![Part::Word(Word::Variant)];
    if let Some(f) = &v.tag_field {
        head.push(Part::Word(Word::TagField));
        head.push(Part::Text(text(f).into_owned()));
    }
    if let Some(f) = &v.tag_flag {
        head.push(Part::Word(Word::TagFlag));
        head.push(Part::Text(text(f).into_owned()));
    }
    if let Some(p) = &v.peek_byte {
        head.push(Part::Word(Word::PeekByte));
        head.push(Part::Text(text(&p.id).into_owned()));
    }
    out.line_of(head);
    out.nested(|out| {
        if let Some(p) = &v.peek_byte {
            for fl in &p.flags {
                render_flag_def("peek-flag", fl, out);
            }
        }
        // One flag the tag leaves out per line, in the order the author
        // listed them (docs/adr/0100 §1.1), as a chain's entry-id-except is.
        let tag_field = v.tag_field.as_deref().unwrap_or_default();
        for flag in &v.tag_except {
            out.line(&format!("tag-except {}.{}", text(tag_field), text(flag)));
        }
        for a in &v.arms {
            // The author's spelling, not the number: a discriminator is
            // written in hex throughout this tree, and a reviewer
            // checking the page against their own table looks for
            // `0x1a`. See `crate::source_literal`.
            // The build feature stands before the arrow, so the alias stays
            // the last free-text value on the line (docs/adr/0072), and so
            // does what a build without it does where it crosses the arm (the
            // amendment of 2026-12-15).
            let feature = arm_feature(a);
            let mut line = format!(
                "arm {}{feature} -> {}",
                text(&crate::source_literal::as_written(&a.value_text, a.value)),
                text(&a.body_alias)
            );
            if a.is_default {
                line.push_str(" default");
            }
            out.line(&line);
        }
        // Each rule that refuses tags no arm names, by its author's spelling,
        // the feature it is in force under last (docs/adr/0100 §2.1).
        for r in &v.refusals {
            let mut line = format!(
                "refuse mask {} value {}",
                text(&crate::source_literal::as_written(&r.mask_text, r.mask)),
                text(&crate::source_literal::as_written(&r.value_text, r.value))
            );
            if let Some(feature) = &r.feature {
                line.push_str(&format!(" feature {}", text(feature)));
            }
            out.line(&line);
        }
        if let Some(a) = &v.default_arm {
            let feature = arm_feature(a);
            let mut line = format!(
                "default-arm {}{feature} -> {}",
                text(&crate::source_literal::as_written(&a.value_text, a.value)),
                text(&a.body_alias)
            );
            if a.is_default {
                line.push_str(" default");
            }
            out.line(&line);
        }
    });
}

/// The build feature an arm names and what a build without it does, as an arm's
/// line prints them before its arrow: ` feature <name>`, then ` crosses` where a
/// build without it crosses the arm (docs/adr/0072, amendment of 2026-12-15);
/// nothing for an arm every build reads.
fn arm_feature(a: &VariantArm) -> String {
    match &a.feature {
        Some(f) if a.crosses => format!(" feature {} crosses", text(f)),
        Some(f) => format!(" feature {}", text(f)),
        None => String::new(),
    }
}

fn render_codec_test_vector(tv: &CodecTestVector, out: &mut Out<'_>) {
    // The author's spelling of the wire bytes. A payload is written
    // without a `0x` throughout this tree, and a reviewer holding the
    // page against a wire dump looks for exactly what they typed; the
    // canonical `0x`-prefixed form is the fallback for a model that
    // never saw a source document.
    let canonical: String = tv.hex.iter().map(|b| format!("{b:02x}")).collect();
    let hex = if tv.hex_text.is_empty() {
        format!("0x{canonical}")
    } else {
        tv.hex_text.clone()
    };
    out.line_of(vec![
        Part::Word(Word::Test),
        Part::Text(text(&hex).into_owned()),
        Part::Word(Word::AtLine),
        Part::Text(tv.source_line.to_string()),
    ]);
    out.nested(|out| {
        let DecodedValue::Plain { fields } = &tv.decoded;
        for f in fields {
            let v = match &f.value {
                DecodedFieldValue::Bool(b) => format!("bool {b}"),
                // The author's spelling: a test vector's expected value
                // is written in hex, and a reviewer checking the page
                // against the wire dump looks for `0xCAFEBABE`.
                DecodedFieldValue::Uint(u) => format!(
                    "uint {}",
                    text(&crate::source_literal::as_written(&f.value_text, u))
                ),
                DecodedFieldValue::Int(i) => format!(
                    "int {}",
                    text(&crate::source_literal::as_written(&f.value_text, i))
                ),
                DecodedFieldValue::Bytes(b) => {
                    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
                    format!("bytes 0x{h}")
                }
                DecodedFieldValue::String(s) => format!("string {}", text(s)),
            };
            out.line(&format!("{} = {v}", text(&f.name)));
        }
    });
}

// ── MCU kinds ──────────────────────────────────────────────────
//
// ⚠ The enum spellings below come from `schemas/sce-forge-ext.xsd`'s
// `xs:enumeration` values, NOT from the serde rename on the Rust enum.
// The two disagree: `LinkClass` carries `rename_all = "snake_case"` while
// the grammar spells it `raw_eth`, and a kebab rendering would print words
// no author ever wrote. What a reviewer compares against the
// specification is the authored spelling.

fn render_worker(m: &WorkerModel) -> Vec<Node> {
    let mut out = Out::new();
    let mut head = format!(
        "worker {} link-rx {} inbox {}",
        text(&m.name),
        text(&m.link_rx),
        text(&m.inbox.queue_ref)
    );
    if let Some(o) = &m.outbox {
        let _ = write!(head, " outbox {}", text(o));
    }
    out.line(&head);
    out.nodes
}

fn render_buffer_pool(m: &BufferPoolModel) -> Vec<Node> {
    let mut out = Out::new();
    let cache = match m.cache_policy {
        CachePolicy::Maintain => Word::Maintain,
        CachePolicy::NonCacheable => Word::NonCacheable,
        CachePolicy::None => Word::None,
    };
    let mut head = vec![
        Part::Word(Word::BufferPool),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Slots),
        Part::Text(m.slot_count.to_string()),
        Part::Word(Word::Size),
        Part::Text(m.slot_size.to_string()),
        Part::Word(Word::Section),
        Part::Text(text(&m.section).into_owned()),
        Part::Word(Word::Align),
        Part::Text(m.alignment.to_string()),
        Part::Word(Word::Cache),
        Part::Word(cache),
    ];
    if let Some(c) = &m.dma_channel {
        head.push(Part::Word(Word::Dma));
        head.push(Part::Text(text(c).into_owned()));
    }
    // `owner` is what a document that says nothing means, so only the other
    // value is written (docs/adr/0111 D4).
    if m.sharing == PoolSharing::Shared {
        head.push(Part::Word(Word::Sharing));
        head.push(Part::Word(Word::Shared));
    }
    out.line_of(head);
    match &m.variant {
        BufferPoolVariant::Default => {}
        BufferPoolVariant::Reassembly(r) => out.nested(|out| {
            out.line(&format!(
                "reassembly max-fragments {} timeout {}ms per-peer-quota {}",
                r.max_fragments_per_message, r.reassembly_timeout_ms, r.per_peer_quota
            ));
        }),
    }
    out.nodes
}

fn render_link(m: &LinkModel) -> Vec<Node> {
    let mut out = Out::new();
    let class = match m.class {
        LinkClass::Udp => Word::Udp,
        LinkClass::Tcp => Word::Tcp,
        LinkClass::Serial => Word::Serial,
        LinkClass::Websocket => Word::Websocket,
        LinkClass::RawEth => Word::RawEth,
    };
    let backpressure = match m.backpressure {
        BackpressurePolicy::Drop => Word::Drop,
        BackpressurePolicy::Block => Word::Block,
        BackpressurePolicy::SignalEvent => Word::SignalEvent,
    };
    let mut head = vec![
        Part::Word(Word::Link),
        Part::Text(text(&m.name).into_owned()),
        Part::Word(Word::Class),
        Part::Word(class),
        Part::Word(Word::Framer),
        Part::Text(text(&m.framer).into_owned()),
        Part::Word(Word::Backpressure),
        Part::Word(backpressure),
    ];
    if m.accept_stage_copy_rate {
        head.push(Part::Word(Word::AcceptStageCopyRate));
    }
    out.line_of(head);
    out.nested(|out| {
        if let Some(length) = &m.framer_length {
            let mut line = format!("length-field {}", text(&length.field));
            if !length.counts.is_following() {
                let _ = write!(line, " counts {}", length.counts);
            }
            out.line(&line);
        }
        if let Some(v) = &m.rx_pool {
            out.line(&format!("rx-pool {}", text(v)));
        }
        if let Some(v) = &m.tx_pool {
            out.line(&format!("tx-pool {}", text(v)));
        }
        if m.tx.headroom != 0 {
            out.line(&format!("headroom {}", m.tx.headroom));
        }
        if let Some(v) = &m.stage_pool {
            out.line(&format!("stage-pool {}", text(v)));
        }
        if let Some(n) = m.tx.stages {
            out.line(&format!("stages {n}"));
        }
        for (word, event) in [("tx-room", &m.tx.tx_room), ("tx-idle", &m.tx.tx_idle)] {
            if let Some(e) = event {
                out.line(&format!("{word} {}", text(e)));
            }
        }
        if let Some(n) = m.instances.capacity {
            out.line(&format!("instances {n}"));
        }
        if let Some(e) = &m.instances.opened {
            out.line(&format!("opened {}", text(e)));
        }
        for name in &m.instances.listeners {
            out.line(&format!("listener {}", text(name)));
        }
        if let Some(e) = &m.instances.closed {
            out.line(&format!("closed {}", text(e)));
        }
        if let Some(e) = &m.instances.refused {
            out.line(&format!("refused {}", text(e)));
        }
        if let Some(e) = &m.instances.backpressure_event {
            out.line(&format!("backpressure-event {}", text(e)));
        }
        for e in &m.inbound {
            let mut line = format!("inbound {}", text(&e.event));
            if let Some(c) = &e.decode {
                let _ = write!(line, " decode {}", text(c));
            }
            if let Some(f) = &e.each {
                let _ = write!(line, " each {}", text(f));
            }
            if let Some(w) = &e.when {
                let _ = write!(line, " when {}", text(w));
            }
            out.line(&line);
            // Each input of the row on a line of its own after it, its value
            // last, since an expression may hold a space.
            for input in &e.inputs {
                out.line(&format!(
                    "input {} {}",
                    text(&input.name),
                    text(&input.expr)
                ));
            }
        }
        for e in &m.outbound {
            out.line(&format!(
                "outbound {} encode {}",
                text(&e.event),
                text(&e.encode)
            ));
        }
    });
    out.nodes
}

fn render_lookup(m: &LookupModel) -> Vec<Node> {
    let mut out = Out::new();
    out.line_of(vec![
        Part::Word(Word::Lookup),
        Part::Text(text(&m.name).into_owned()),
    ]);
    out.nested(|out| {
        render_field(&m.input, out);
        render_field(&m.output, out);
        for e in &m.entries {
            let mut line = format!("{} -> {}", text(&e.key), text(&e.value));
            if !e.requirements.is_empty() {
                let ids: Vec<String> = e
                    .requirements
                    .iter()
                    .map(|r| text(&r.to_string()).into_owned())
                    .collect();
                let _ = write!(line, " req {}", ids.join(" "));
            }
            out.line(&line);
        }
        match &m.miss_policy {
            MissPolicy::Default(v) => out.line(&format!("miss default {}", text(v))),
            MissPolicy::Error => out.line("miss error"),
        }
    });
    out.nodes
}

#[cfg(test)]
mod root_claims_tests {
    use super::*;

    fn condition() -> crate::forge::model::ParsedForge {
        let src = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="condition" name="probe_condition" sce:req="REQ-A REQ-B">
  <datamodel>
    <data id="speed" sce:type="uint16" sce:direction="in"/>
    <data id="result" sce:type="bool" sce:direction="out" expr="speed &gt; 10"/>
  </datamodel>
</scxml>"#;
        crate::forge::parser::parse_forge_with_imports(
            src,
            crate::document_source::DocumentLabel {
                identifier: "probe_condition",
                diagnostic_label: "probe_condition.scxml",
            },
        )
        .expect("the probe document parses")
        .expect("a condition document is a forge document")
    }

    /// The document's claims are written under its head line, one `req`
    /// line each, in document order, and the rest of the page follows.
    #[test]
    fn the_documents_claims_sit_under_its_head_line() {
        let parsed = condition();
        let plain = render_nodes(&parsed.document, &Deployment::default()).expect("renders");
        let with = with_root_claims(plain.clone(), "condition", &parsed.requirements)
            .expect("the claims are written");
        assert_eq!(with.len(), plain.len() + 2);
        assert_eq!(with[0], plain[0], "the head line stays first");
        let shape = crate::forge::page::shape_named("indent").expect("the default shape");
        let page = crate::forge::page::write_page(&with, shape, &EN).expect("the page is written");
        let lines: Vec<&str> = page.lines().collect();
        assert_eq!(lines[1].trim(), "req REQ-A", "{page}");
        assert_eq!(lines[2].trim(), "req REQ-B", "{page}");
    }

    /// A document claiming nothing is the page `render` writes.
    #[test]
    fn no_claims_leave_the_page_as_it_is() {
        let parsed = condition();
        let plain = render_nodes(&parsed.document, &Deployment::default()).expect("renders");
        assert_eq!(
            with_root_claims(plain.clone(), "condition", &[]).expect("nothing to write"),
            plain
        );
    }
}

#[cfg(test)]
mod block_heads_carry_their_words_tests {
    use super::*;
    use crate::forge::page::{canonical, normalise_page, write_page, LEXICONS, SHAPES};

    const SEAM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="counter_clock">
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
  <sce:world>
    <sce:world-state>
      <sce:field name="ticks" type="uint32" initial="0"/>
    </sce:world-state>
    <sce:call name="read_counter" result="uint32">
      <sce:modifies field="ticks"/>
      <sce:ensure cond="result &gt;= old(ticks) &amp;&amp; ticks === result"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="last" type="uint32" initial="0"/>
  </sce:state>
  <sce:init result="enum:init_outcome">
    <sce:fails outcome="refused"/>
  </sce:init>
  <sce:operation name="now" result="uint32">
    <sce:returns within="1ms"/>
    <sce:modifies field="last"/>
    <sce:ensure cond="result &gt;= old(last) &amp;&amp; last === result"/>
  </sce:operation>
</scxml>"#;

    const REFINES: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="properties" name="turnstile_refines_properties">
  <sce:machine src="turnstile.scxml"/>
  <sce:refines req="REF-1" src="TurnstileService.tla" spec="Spec">
    <sce:map name="open">
      <sce:case when="In('unlocked')" expr="true"/>
      <sce:otherwise expr="false"/>
    </sce:map>
    <sce:map name="paid" expr="coins"/>
    <sce:prophecy id="closing" predicts="In('locked')" when="_event.name == 'push'"/>
    <sce:clause action="Pay"/>
  </sce:refines>
</scxml>"#;

    fn nodes_of(src: &str, name: &str) -> Vec<Node> {
        let parsed = crate::forge::parser::parse_forge_with_imports(
            src,
            crate::document_source::DocumentLabel {
                identifier: name,
                diagnostic_label: name,
            },
        )
        .expect("the probe document parses")
        .expect("the probe document is a forge document");
        render_nodes(&parsed.document, &Deployment::default()).expect("renders")
    }

    /// Every line that opens a block leads with the word that opened it, so
    /// a shape that closes blocks can write the close, and the page in every
    /// shape and lexicon reads back as the canonical one.
    fn assert_every_block_is_closable(nodes: &[Node]) {
        for (i, node) in nodes.iter().enumerate() {
            let opens = nodes.get(i + 1).is_some_and(|next| next.depth > node.depth);
            if opens {
                assert!(
                    matches!(node.parts.first(), Some(Part::Word(_))),
                    "{node:?} opens a block and names no word"
                );
            }
        }
        let want = canonical(nodes);
        for shape in SHAPES {
            for lexicon in LEXICONS {
                let page = write_page(nodes, *shape, lexicon).expect("the shape writes the page");
                let back = normalise_page(&page).expect("the page reads back");
                assert_eq!(back, want, "{} x {}:\n{page}", shape.name(), lexicon.name);
            }
        }
    }

    /// The seam's world, its calls, its init and its operations open blocks by
    /// name, and the canonical page says what it said before they did; each
    /// field of a frame is a `modifies` line under its declaration
    /// (docs/adr/0170, the amendment that states the frame). Turns red if
    /// `seam_frame_lines` writes nothing.
    #[test]
    fn a_seams_blocks_carry_their_words() {
        let nodes = nodes_of(SEAM, "counter_clock");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        for line in [
            "  world",
            "    call read_counter() -> uint32",
            "      modifies ticks",
            "  init () -> enum:init_outcome",
            "  operation now() -> uint32",
            "    modifies last",
        ] {
            assert!(
                page.lines().any(|l| l == line),
                "{line:?} is not on the page:\n{page}"
            );
        }
    }

    /// docs/SCE_TEST_PROFILE.md §11.6 and §11.8: a configuration's map opens
    /// the block of what it hands the system adapter and a suite's module
    /// parameter that of what it is for, each by its word, and a map's value
    /// names the module parameter it is taken from by the same one. Turns red
    /// if any of the three lines is raw text.
    #[test]
    fn a_map_and_a_module_parameter_open_their_blocks_by_name() {
        let ko = crate::forge::page::lexicon_named("ko").expect("the Korean lexicon");
        let endmark = crate::forge::page::shape_named("endmark").expect("the endmark shape");
        for (name, src, page) in [
            (
                "handed_configuration",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-configuration" name="handed_configuration">
  <sce:import kind="test-component" src="handed_tester.scxml" as="Tester"/>
  <sce:import kind="test-port-type" src="handed_port.scxml" as="HandedPort"/>
  <sce:mtc type="Tester"/>
  <sce:system-port id="sut" type="HandedPort"/>
  <sce:map component="mtc" port="sut" system-port="sut">
    <sce:map-param name="greets" value="true"/>
    <sce:map-param name="address" module-parameter="device_address"/>
  </sce:map>
</scxml>"#,
                "\
test-configuration begin handed_configuration
  mtc Tester
  system-port sut type HandedPort
  map begin mtc sut system-port sut
    map-param greets value true
    map-param address module-parameter device_address
  map end
test-configuration end
",
            ),
            (
                "described_suite",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="described_suite">
  <sce:import kind="test-case" src="answers.scxml" as="Answers"/>
  <sce:module-parameter id="device_address" type="string[64]"
                        description="Where the device is reached"/>
  <sce:module-parameter id="answer_limit" type="uint32" value="500"/>
  <sce:execute test-case="Answers"/>
</scxml>"#,
                "\
test-suite begin described_suite
  module-parameter begin device_address string[64]
    description Where the device is reached
  module-parameter end
  module-parameter answer_limit uint32 value 500
  execute Answers
test-suite end
",
            ),
        ] {
            let nodes = nodes_of(src, name);
            assert_every_block_is_closable(&nodes);
            let written = |lexicon| {
                endmark
                    .write(&nodes, lexicon)
                    .expect("the shape writes the page")
            };
            assert_eq!(written(&EN), page);
            // The word is the lexicon's on every line that spends it.
            let in_korean = written(ko);
            assert!(!in_korean.contains("module-parameter"), "{in_korean}");
        }
    }

    /// docs/adr/0243, D1 and D2: an operation whose call waits says so on a
    /// line of its block, and one that pulls names the records a change of its
    /// page may be. Turns red if either line is left off the page.
    #[test]
    fn an_operation_that_waits_and_pulls_says_so_on_its_page() {
        let src = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="asker_page">
  <sce:operation name="ask" result="bool" waits="true">
    <sce:param name="asked" type="bool"/>
  </sce:operation>
</scxml>"#;
        let mut parsed = crate::forge::parser::parse_forge_with_imports(
            src,
            crate::document_source::DocumentLabel {
                identifier: "asker_page",
                diagnostic_label: "asker_page",
            },
        )
        .expect("the probe document parses")
        .expect("the probe document is a forge document");
        let ForgeDocument::Seam(seam) = &mut parsed.document else {
            panic!("a seam parses as one");
        };
        // The records of a page are imports a page of its own would resolve;
        // the page is written from the operation as it is.
        seam.operations[0].pull = Some(crate::forge::model::SeamPull {
            page: vec!["changed".to_string(), "removed".to_string()],
        });
        let nodes = render_nodes(&parsed.document, &Deployment::default()).expect("renders");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        for line in [
            "  operation ask(asked: bool) -> bool",
            "    waits",
            "    pull page changed removed",
        ] {
            assert!(
                page.lines().any(|l| l == line),
                "{line:?} is not on the page:\n{page}"
            );
        }
    }

    /// A refinement, a map with cases, a case and a prophecy open blocks by
    /// name; a map with no case is one line led by the same word.
    #[test]
    fn a_refinements_blocks_carry_their_words() {
        let nodes = nodes_of(REFINES, "turnstile_refines_properties");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        for line in [
            "  refines REF-1 TurnstileService.tla spec Spec",
            "    map open",
            "      case when In('unlocked')",
            "    map paid expr coins",
            "    prophecy closing",
        ] {
            assert!(
                page.lines().any(|l| l == line),
                "{line:?} is not on the page:\n{page}"
            );
        }
    }

    /// docs/adr/0115, D16: an invariant is a line of its own, by its id and
    /// with its condition last under the word a guarantee's is written
    /// under, after the guarantees. Turns red if
    /// `render_properties` writes no invariant.
    #[test]
    fn an_invariant_is_a_line_of_its_own() {
        let nodes = nodes_of(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="properties" name="turnstile_properties">
  <sce:machine src="turnstile.scxml"/>
  <sce:invariant id="paid_while_open" cond="coins >= 0"/>
</scxml>"#,
            "turnstile_properties",
        );
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        assert!(
            page.lines()
                .any(|l| l == "  invariant paid_while_open cond coins >= 0"),
            "the invariant is not on the page:\n{page}"
        );
    }

    /// docs/adr/0115, D9: a possibility asked from a condition nests the
    /// condition it is asked from and its own under the word that names it,
    /// each last on its line; one asked from every state stays one line.
    /// Turns red if `render_property` drops `from`, writes it on the line
    /// of the condition, or opens a block with no word a shape closes it with.
    #[test]
    fn a_possibility_asked_from_a_condition_nests_both() {
        let nodes = nodes_of(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="properties" name="turnstile_properties">
  <sce:machine src="turnstile.scxml"/>
  <sce:guarantee>
    <sce:possible req="TURN-5" from="coins &gt; 0" cond="In('locked')"/>
    <sce:possible req="TURN-6" cond="In('unlocked')"/>
  </sce:guarantee>
</scxml>"#,
            "turnstile_properties",
        );
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        let lines: Vec<&str> = page.lines().collect();
        let at = lines
            .iter()
            .position(|l| *l == "    possible TURN-5")
            .unwrap_or_else(|| panic!("the possibility is not on the page:\n{page}"));
        assert_eq!(
            lines[at + 1..at + 3],
            ["      from coins > 0", "      cond In('locked')"],
            "{page}"
        );
        assert!(
            lines.contains(&"    possible TURN-6 cond In('unlocked')"),
            "{page}"
        );
    }

    /// docs/adr/0115, D15, and docs/adr/0214, the amendment of 2026-12-09,
    /// S14: an event from outside, a value the deployment supplies, an input
    /// the host samples and a payload's records each open the block of what
    /// they may be under the word that names them, and an event's origins are
    /// said under it after its values, the empty origin as the word alone.
    /// What may come to a child session is a block of its own that names the
    /// child (docs/adr/0261, D4). Turns red if `render_exploration` opens one
    /// of these blocks with no word, or leaves an origin or a child off the
    /// page.
    #[test]
    fn an_explorations_events_and_data_open_their_blocks_by_word() {
        let nodes = nodes_of(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="exploration" name="door_exploration">
  <sce:machine src="door.scxml"/>
  <sce:outside most="2">
    <sce:event name="knock">
      <sce:origin>mesh://phone/1</sce:origin>
      <sce:value>1</sce:value>
      <sce:origin/>
    </sce:event>
    <sce:event name="leave"/>
  </sce:outside>
  <sce:outside invoke="list" most="1">
    <sce:event name="change">
      <sce:value>5</sce:value>
    </sce:event>
  </sce:outside>
  <sce:deployed data="cfg">
    <sce:value>2</sce:value>
  </sce:deployed>
  <sce:sampled data="reading">
    <sce:value>3</sce:value>
  </sce:sampled>
  <sce:decoded schema="frame">
    <sce:value>4</sce:value>
  </sce:decoded>
</scxml>"#,
            "door_exploration",
        );
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        assert_eq!(
            page.lines().collect::<Vec<_>>(),
            [
                "exploration door_exploration of door.scxml",
                "  outside most 2",
                "    event knock",
                "      value 1",
                "      origin mesh://phone/1",
                "      origin",
                "    event leave",
                "  outside of child list most 1",
                "    event change",
                "      value 5",
                "  deployed cfg",
                "    value 2",
                "  sampled reading",
                "    value 3",
                "  decoded frame",
                "    value 4",
            ],
            "{page}"
        );
    }

    const GRAMMAR_CODEC: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0"
       sce:kind="codec"
       name="codec_sort_text"
       sce:encoding="grammar"
       sce:type="record:SortKey"
       sce:encode-may-fail="true">
  <sce:import kind="event-schema" src="sort_key.scxml" as="SortKey"/>
  <sce:import kind="enum" src="enum_sort_direction.scxml" as="Direction"/>
  <sce:token name="name" regexp="[A-Za-z_][A-Za-z0-9_]*" value="text" case="ascii-lower"/>
  <sce:rule name="key" type="record:SortKey">
    <sce:field name="field" token="name"/>
    <sce:option field="direction">
      <sce:prefix>:</sce:prefix>
      <sce:value rule="direction"/>
    </sce:option>
  </sce:rule>
  <sce:rule name="direction" type="enum:Direction">
    <sce:cases>
      <sce:case name="asc">
        <sce:literal case="ascii-insensitive">asc</sce:literal>
      </sce:case>
      <sce:case name="desc">
        <sce:literal case="ascii-insensitive">desc</sce:literal>
      </sce:case>
    </sce:cases>
  </sce:rule>
</scxml>"#;

    /// A text grammar's rules, its optional part, its choice and each case of
    /// it open blocks by name.
    #[test]
    fn a_text_grammars_blocks_carry_their_words() {
        let nodes = nodes_of(GRAMMAR_CODEC, "codec_sort_text");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        for line in [
            "  rule key type record:SortKey",
            "    option direction rule direction",
            "  rule direction type enum:Direction",
            "    cases",
            "      case asc",
            "      case desc",
        ] {
            assert!(
                page.lines().any(|l| l == line),
                "{line:?} is not on the page:\n{page}"
            );
        }
    }

    const ANNOTATED_STATECHART: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="ecmascript">
  <state id="a">
    <onentry sce:req="REQ_ENTRY">
      <cancel sendid="tick"/>
      <script>var x = 1;</script>
      <send event="go" target="#motor"/>
    </onentry>
  </state>
</scxml>"##;

    /// An action whose traceability is nested under it, a send's target whose
    /// deployment facts are nested under it, and a target the deployment binds
    /// that no send names each open a block by name.
    #[test]
    fn an_annotated_actions_and_a_deployments_blocks_carry_their_words() {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(ANNOTATED_STATECHART, "annotated")
            .expect("the probe statechart parses");
        let deployment = Deployment {
            targets: std::collections::BTreeMap::from([
                ("#motor".to_string(), vec![Fact::new("transport", "zenoh")]),
                ("#lamp".to_string(), vec![Fact::new("transport", "udp")]),
            ]),
            ..Deployment::default()
        };
        let nodes = render_nodes(&ForgeDocument::Statechart(Box::new(model)), &deployment)
            .expect("renders");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        for line in [
            "cancel tick",
            "script var x = 1;",
            "req REQ_ENTRY",
            "to #motor",
            "! transport zenoh",
            "! bound-without-a-send #lamp",
            "! transport udp",
        ] {
            assert!(
                page.lines().any(|l| l.trim() == line),
                "{line:?} is not on the page:\n{page}"
            );
        }
    }

    /// An assign whose block carries a requirement takes the block form:
    /// `x = 2` opens no block by name, so its family under it could not
    /// be closed.
    #[test]
    fn an_assign_with_a_family_opens_its_block_by_name() {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(
                r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="ecmascript">
  <datamodel><data id="x" expr="0"/></datamodel>
  <state id="a">
    <onentry sce:req="REQ_SET">
      <assign location="x" expr="2"/>
    </onentry>
  </state>
</scxml>"##,
                "assigned",
            )
            .expect("the probe statechart parses");
        let nodes = render_nodes(&ForgeDocument::Statechart(Box::new(model)), &NO_DEPLOYMENT)
            .expect("renders");
        assert_every_block_is_closable(&nodes);
        let page = canonical(&nodes);
        let lines: Vec<&str> = page.lines().map(str::trim).collect();
        let head = lines
            .iter()
            .position(|&l| l == "assign x:")
            .unwrap_or_else(|| panic!("no assign block on the page:\n{page}"));
        assert_eq!(
            ["req REQ_SET", "expr 2"],
            lines[head + 1..head + 3],
            "the family comes first under the head, then the expression:\n{page}"
        );
        assert!(
            !lines.iter().any(|l| l.starts_with("content")),
            "an assign with no content writes no content line:\n{page}"
        );
    }
}

#[cfg(test)]
mod exploration_of_a_deployment_tests {
    use super::*;

    /// docs/adr/0214, D5 to D7: the page of an exploration of a deployment
    /// says each bound of the product it names, one line each. Turns red if
    /// the most of a wire, of a journal or of a causal group is left off the
    /// page, or said of another.
    #[test]
    fn each_bound_of_the_product_is_a_line_of_its_page() {
        let src = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="exploration" name="hall_exploration">
  <sce:deployment src="hall.yaml"/>
  <sce:member machine="first" exploration="first_exploration.scxml"/>
  <sce:wire most="1"/>
  <sce:journal most="2"/>
  <sce:group most="3"/>
</scxml>"#;
        let parsed = crate::forge::parser::parse_forge_with_imports(
            src,
            crate::document_source::DocumentLabel {
                identifier: "hall_exploration",
                diagnostic_label: "hall_exploration.scxml",
            },
        )
        .expect("the probe document parses")
        .expect("an exploration is a forge document");
        let page = render(&parsed.document).expect("renders");
        let lines: Vec<&str> = page.lines().map(str::trim).collect();
        for bound in ["wire most 1", "journal most 2", "group most 3"] {
            assert!(lines.contains(&bound), "missing {bound:?} in\n{page}");
        }
    }
}
