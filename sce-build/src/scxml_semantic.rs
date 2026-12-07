//! SCXML semantic-validation errors (§wire-W5 producer side).
//!
//! §scxml-3 reference-resolution and §5.8 top-level-script
//! rejection failures detected after the document parses
//! successfully but before the model can be code-generated.
//!
//! Architectural note: these errors are deliberately separated
//! from `forge::error::ValidationError`. The forge enum is scoped
//! to forge-document structure rules (codec/transform/procedure
//! kinds, sce:context handling, etc.) per its file-level doc; SCXML
//! semantic rules come from a different specification (W3C SCXML)
//! with different repair surfaces. §wire-W5 D4 documents the
//! decision to keep these enums parallel rather than generalize
//! `ValidationError` to admit non-forge document kinds.
//!
//! Wire-code mapping (§wire-W5 D2 — §wire-W4 D4 fold precedent):
//! - [`ScxmlSemanticError::InitialStateUnknown`] →
//!   `validation/invalid-reference` (REUSE — concept identity
//!   with forge `ValidationError::InvalidReference`)
//! - [`ScxmlSemanticError::TransitionTargetUnknown`] →
//!   `validation/invalid-reference` (REUSE)
//! - [`ScxmlSemanticError::HistoryDefaultTransitionMissing`] →
//!   `validation/missing-element` (REUSE — concept identity with forge
//!   `ValidationError::MissingElement`: a required child element is
//!   absent)
//! - [`ScxmlSemanticError::IllegalStateSpecification`] →
//!   `validation/attribute-rule-violated` (REUSE — concept identity with
//!   forge `ValidationError::AttributeRuleViolated`: every token of the
//!   value resolves, and the value as a whole breaks a rule the position
//!   states)
//! - [`ScxmlSemanticError::NoStates`] →
//!   `validation/empty-collection` (REUSE)
//! - [`ScxmlSemanticError::TopLevelScriptUnloaded`] →
//!   `scxml/top-level-script-unloaded` (NEW — §scxml-5.8 has
//!   no forge analog)

use thiserror::Error;

/// Which way an event crosses a closed interface
/// ([`ScxmlSemanticError::UndeclaredInterfaceEvent`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceCrossing {
    /// A transition takes it, and neither the statechart nor the platform
    /// raises it.
    Receives,
    /// A transition takes it, and the only thing that gives it to the
    /// statechart is a `<send>` to itself with no target. §scxml-6.2.4 puts
    /// that on the session's EXTERNAL queue, the one a caller delivers to, so
    /// a caller can send the same name: it crosses the interface as surely as
    /// an event no one declared, and unlike a `<raise>` or a send to
    /// `#_internal` the statechart cannot call it its own.
    ReceivesSelfSent,
    /// A `<send>` sends it out of the session.
    Sends,
    /// A `<send>` computes its name (`eventexpr`), which no schema can be
    /// checked against.
    SendsComputed,
    /// A `<send>` addresses it to the session itself and no transition takes
    /// it: a message the machine sends itself and discards.
    SendsToItself,
}

/// [`ScxmlSemanticError::UndeclaredInterfaceEvent`]'s message.
fn undeclared_interface_event_message(
    crossing: InterfaceCrossing,
    event: &str,
    state: &str,
    declared: &[String],
) -> String {
    let schemas = if declared.is_empty() {
        "the document imports no event-schema, so nothing may cross it".to_string()
    } else {
        format!("the imported schemas declare {}", declared.join(", "))
    };
    match crossing {
        InterfaceCrossing::Receives => format!(
            "state '{state}' takes '{event}', which crosses the closed interface \
             undeclared: {schemas} — declare it in an imported event-schema, or \
             take one of those"
        ),
        InterfaceCrossing::ReceivesSelfSent => format!(
            "state '{state}' takes '{event}', which the statechart sends to its own \
             external queue: a caller can deliver '{event}' as well, so it crosses \
             the closed interface undeclared ({schemas}) — send it with \
             target=\"#_internal\" to keep it the statechart's own, or declare it in \
             an imported event-schema"
        ),
        InterfaceCrossing::Sends => format!(
            "state '{state}' sends '{event}' out of the session, and the closed \
             interface does not declare it: {schemas} — declare it in an \
             imported event-schema, or send one of those"
        ),
        InterfaceCrossing::SendsComputed => format!(
            "state '{state}' sends an event named by eventexpr=\"{event}\", which \
             a closed interface cannot check: name the event literally"
        ),
        InterfaceCrossing::SendsToItself => format!(
            "state '{state}' sends '{event}' to its own session and no transition \
             takes it, so the machine sends it to itself and discards it — if it \
             is an output, declare it in an imported event-schema and send it \
             where the interface says"
        ),
    }
}

/// [`ScxmlSemanticError::GeneratedNameCollision`]'s message.
///
/// Names the first backend's spelling and then every other backend that
/// folds the pair, because the repair — renaming one of the two — is the
/// same whichever backend the author builds, and an author told about C++
/// alone would reasonably assume a Rust build is safe.
fn generated_name_collision_message(
    enumeration: crate::member_names::Enumeration,
    name: &str,
    clash: &crate::member_names::Clash,
    spellings: &[(&'static str, String)],
) -> String {
    use crate::member_names::Clash;
    let Some(((language, spelled), rest)) = spellings.split_first() else {
        return format!(
            "{} '{name}' collides in the generated code",
            enumeration.singular()
        );
    };
    let others = match rest {
        [] => String::new(),
        [(l, s)] => format!(" (so does {l} '{s}')"),
        [init @ .., (l, s)] => {
            let listed: Vec<String> = init.iter().map(|(l, s)| format!("{l} '{s}'")).collect();
            format!(" (so do {} and {l} '{s}')", listed.join(", "))
        }
    };
    match clash {
        Clash::Name(other) => format!(
            "'{other}' and '{name}' are two {} of this document, but the generated \
             {language} code spells both '{spelled}'{others} — SCE generates every \
             backend from one document, so rename one of them",
            enumeration.plural()
        ),
        Clash::Generated => format!(
            "{} '{name}' is spelled '{spelled}' in the generated {language} code, \
             which already declares '{spelled}' for its own use{others} — rename it",
            enumeration.singular()
        ),
    }
}

/// The trailing clause that names the other gaps under the same parent.
///
/// Empty when there are none, so the single-gap message reads exactly as
/// it did before and the common case gains no noise.
///
/// The clause reports, it does not warn: a `sce:unhandled` declaration
/// covers the one child-event pair it names, so repairing this gap
/// leaves the others standing. Naming them here is what lets an author
/// repair the compound in one pass instead of one build round per gap.
fn also_clause(also: &[String]) -> String {
    if also.is_empty() {
        return String::new();
    }
    format!(
        " — this compound leaves {} inconsistent too, each needing its \
         own repair",
        also.iter()
            .map(|e| format!("'{e}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The clause that tells an author holding a stale `sce:unhandled`
/// declaration what the parent's gaps actually are.
///
/// Distinguishes "you named the wrong event" from "this state has no
/// gaps at all", because the repairs differ: the first is a correction,
/// the second means the declaration itself has outlived its subject.
fn gaps_clause(gaps: &[String]) -> String {
    if gaps.is_empty() {
        return "that state has no inconsistently-handled events at all".to_string();
    }
    format!(
        "the events it does leave inconsistent are {}",
        gaps.iter()
            .map(|e| format!("'{e}'"))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// Why a declared data model was refused.
///
/// Both refusals reject the document; they are kept apart because the
/// author's next move differs. "Unimplemented" says the document is
/// well-formed W3C SCXML and SCE is the limitation — the repair is to pick
/// a data model SCE has, or to wait for one. "Undefined" says no processor
/// anywhere would accept the value — the repair is almost always a typo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedDatamodelKind {
    /// A value §scxml-3.2 defines that SCE has not implemented (`xpath`).
    Unimplemented,
    /// A value neither the spec nor SCE defines. §scxml-3.2 permits
    /// "other platform-defined values", so this is not malformed on its
    /// face — it is only unusable because SCE, the platform reading it,
    /// defines none.
    Undefined,
}

/// Disambiguates the document scope for an unresolved `initial`
/// attribute. The wire code is the same
/// (`validation/invalid-reference`) for both, but consumers
/// constructing repair guidance benefit from knowing whether the
/// rename surface is the document root or a compound state's
/// children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InitialStateScope {
    /// `<scxml initial="...">` references an undeclared state.
    DocumentRoot,
    /// `<state initial="..." id="<parent>">` references a state
    /// not in `<parent>`'s direct children. `parent_id` carries the
    /// owning state so repair tools can scope candidate suggestions.
    CompoundState { parent_id: String },
}

impl std::fmt::Display for InitialStateScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InitialStateScope::DocumentRoot => write!(f, "document root"),
            InitialStateScope::CompoundState { parent_id } => {
                write!(f, "state '{parent_id}'")
            }
        }
    }
}

/// Where a state specification is written — the four positions §scxml-3.11
/// holds to the same rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateSpecificationPosition {
    /// `<transition target="...">` of a state.
    TransitionTarget,
    /// `initial="..."` of a compound state, or the target of its
    /// `<initial>` child, which the parser folds into the attribute.
    StateInitial,
    /// `<scxml initial="...">`.
    DocumentInitial,
    /// The target of a `<history>`'s default `<transition>`.
    HistoryDefault,
}

impl StateSpecificationPosition {
    /// The element and attribute the value is written on, for the wire. A
    /// `<history>` default is written on its `<transition>` child; `default`
    /// names that position. Mirrored by the C++
    /// `SemanticIllegalStateSpecification`, whose key fragments must agree.
    pub fn element_attribute(&self) -> (&'static str, &'static str) {
        match self {
            StateSpecificationPosition::TransitionTarget => ("transition", "target"),
            StateSpecificationPosition::StateInitial => ("state", "initial"),
            StateSpecificationPosition::DocumentInitial => ("scxml", "initial"),
            StateSpecificationPosition::HistoryDefault => ("history", "default"),
        }
    }
}

/// Which rule of §scxml-3.11 a state specification breaks, and the states
/// that break it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateSpecificationBreach {
    /// Rule 1: `ancestor` is an ancestor of `descendant`, and both are on
    /// the list.
    Ancestor {
        ancestor: String,
        descendant: String,
    },
    /// Rule 2: `first` and `second` meet at `meet` (`None` = the `<scxml>`
    /// element), which is not a `<parallel>`, so adding their ancestors would
    /// put two children of one compound state — or two children of
    /// `<scxml>` — in the configuration at once.
    NotParallel {
        first: String,
        second: String,
        meet: Option<String>,
    },
    /// The additional requirement on an `initial` value and a `<history>`
    /// default: every state is a descendant of `container`, and `state` is
    /// not.
    OutsideContainer { state: String, container: String },
}

/// The rule, stated as the value the position accepts.
pub const LEGAL_STATE_SPECIFICATION_RULE: &str =
    "W3C SCXML 3.11: a legal state specification -- no state on the list is an \
     ancestor of another, every two of them lie in different regions of a \
     <parallel>, and an initial or history default names only descendants of \
     the state that holds it";

/// The entered sibling an unreachable state is an alternative to
/// (§scxml-3.3: a compound state is in one child at a time).
///
/// Two sibling states are alternatives, not concurrent regions: only a
/// `<parallel>` parent enters all its children (§scxml-3.4). An author who
/// meant the states to run side by side, and wrote them under a `<state>` or
/// at the top of the document, gets exactly this orphan — and the bare
/// "unreachable" says neither why nor what to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alternative {
    /// A sibling that is entered from the document's initial configuration.
    pub sibling: String,
    /// The shared parent is the document itself (the states are top-level).
    pub top_level: bool,
}

/// The sentence appended to an orphan's message when it is an [`Alternative`].
fn alternative_note(alternative: &Option<Alternative>) -> String {
    match alternative {
        None => String::new(),
        Some(Alternative { sibling, top_level }) => {
            let (place, together) = if *top_level {
                (
                    "top-level states",
                    "put them under one `<parallel>` and make that the document's initial state",
                )
            } else {
                ("sibling states", "make their parent a `<parallel>`")
            };
            format!(
                ". It is a sibling of '{sibling}', which is entered, and {place} are \
                 alternatives: only one is active at a time. To run them side by side, \
                 {together}; to enter it later, add a transition to it"
            )
        }
    }
}

/// SCXML post-parse semantic failures.
///
/// Each variant maps to a stable wire `DiagnosticCode` via
/// `crate::forge::diagnostic::scxml_semantic_fields`. The mapping
/// is intentional — of the five variants that pair with a C++
/// `Semantic<Variant>` leaf, four reuse forge `validation/*` codes per
/// the §wire-W4 D4 fold precedent (concept identity over namespace
/// duplication) and one introduces `scxml/top-level-script-unloaded`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ScxmlSemanticError {
    /// `initial` attribute names a state that is not declared.
    /// Covers both root-level (`<scxml initial="X">`) and compound
    /// state (`<state id="P" initial="X">`) cases — `scope`
    /// distinguishes. Mirrors C++
    /// `SCE::parsing::SemanticInitialStateUnknown` (§wire-W5 D1).
    #[error("Initial state '{state_id}' not found ({scope})")]
    InitialStateUnknown {
        state_id: String,
        scope: InitialStateScope,
        /// All declared state ids — used for repair-candidate
        /// suggestions. Empty when the model has no states (caller
        /// should emit [`ScxmlSemanticError::NoStates`] instead).
        available: Vec<String>,
    },

    /// `<transition target="X">` references a state that is not
    /// declared. Mirrors C++ `SemanticTransitionTargetUnknown`.
    #[error("Transition in state '{state}' references non-existent target state '{target}'")]
    TransitionTargetUnknown {
        /// Owning state id (the `<state>` containing the bad
        /// `<transition>`).
        state: String,
        /// Unresolved target id.
        target: String,
        /// All declared state ids — used for repair candidates.
        available: Vec<String>,
    },

    /// A `<history>` element declares no default configuration. The
    /// spec requires a single unconditional `<transition>` child naming
    /// the configuration to enter when the parent has no stored
    /// history; without it the pseudostate can never be entered, so the
    /// declaration is unusable rather than merely incomplete.
    ///
    /// The rule is a declaration rule, not a use rule: the child is
    /// required whether or not any transition names the pseudostate.
    ///
    /// Mirrors C++ `SemanticHistoryDefaultMissing`.
    #[error(
        "History state '{history_id}' in state '{parent_id}' declares no \
         default <transition> — W3C SCXML 3.10.2 requires one naming the \
         configuration to enter when '{parent_id}' has no stored history"
    )]
    HistoryDefaultTransitionMissing {
        /// The `<history>` element's id.
        history_id: String,
        /// The compound state containing the `<history>`. The default
        /// configuration is restricted to this state's descendants, so
        /// it scopes the legal targets.
        parent_id: String,
        /// `parent_id`'s children in document order — the legal
        /// default-configuration set the author picks from.
        available: Vec<String>,
    },

    /// A multi-state target or initial value whose tokens all resolve, and
    /// which is still not a legal state specification (§scxml-3.11): two of
    /// its states cannot be in one configuration together.
    ///
    /// ⚠ Every engine used to accept this without a word, because the
    /// reference pass asks each token alone whether it names a state. A
    /// conformant document "MUST either be empty or contain a legal state
    /// specification", and what an illegal one does is unspecified: entering
    /// both would put two children of one compound state in the
    /// configuration, which §scxml-3.11 forbids outright.
    ///
    /// Mirrors C++ `SemanticIllegalStateSpecification`.
    #[error(
        "{}{} names \"{value}\", which is not a legal state specification: {} \
         -- W3C SCXML 3.11",
        match position {
            StateSpecificationPosition::TransitionTarget => "<transition target>",
            StateSpecificationPosition::StateInitial => "initial",
            StateSpecificationPosition::DocumentInitial => "<scxml initial>",
            StateSpecificationPosition::HistoryDefault => "the <history> default target",
        },
        if owner.is_empty() { String::new() } else { format!(" of '{owner}'") },
        match breach {
            StateSpecificationBreach::Ancestor { ancestor, descendant } => format!(
                "'{ancestor}' is an ancestor of '{descendant}', and both are on \
                 the list"
            ),
            StateSpecificationBreach::NotParallel {
                first,
                second,
                meet: Some(meet),
            } => format!(
                "'{first}' and '{second}' meet at '{meet}', which is not a \
                 <parallel>, so both cannot be active"
            ),
            StateSpecificationBreach::NotParallel {
                first,
                second,
                meet: None,
            } => format!(
                "'{first}' and '{second}' lie under different children of \
                 <scxml>, and a configuration holds exactly one"
            ),
            StateSpecificationBreach::OutsideContainer { state, container } => format!(
                "'{state}' is not a descendant of '{container}', which holds \
                 the value"
            ),
        }
    )]
    IllegalStateSpecification {
        /// The state the value is written on — for a `<history>` default,
        /// the history's id. Empty for `<scxml initial>`.
        owner: String,
        /// Which position the value sits in.
        position: StateSpecificationPosition,
        /// The value as written.
        value: String,
        /// Which rule it breaks, and the states that break it.
        breach: StateSpecificationBreach,
    },

    /// SCXML document has no top-level `<state>`, `<parallel>`, or
    /// `<final>`. §scxml-3.2 requires at least one root state.
    ///
    /// The analyzer's refusal of a model with no state. A document the
    /// parsers read is refused before a model is built, as a breach of the
    /// root's content model (`crate::scxml_content_model`), by this engine
    /// and the Interpreter alike; this variant is what a model built
    /// otherwise meets.
    #[error("No state nodes found in SCXML document")]
    NoStates,

    /// A statechart that declares `sce:interface="closed"` takes or sends an
    /// event no imported event-schema declares (`crate::scxml_interface`).
    ///
    /// ⚠ Not a W3C SCXML violation — an open interface is the W3C default —
    /// and no C++ Interpreter mirror: the declaration is SCE's, and the
    /// Interpreter runs a document whatever its schemas say.
    #[error("{}", undeclared_interface_event_message(*crossing, event, state, declared))]
    UndeclaredInterfaceEvent {
        /// Which way the event crosses the boundary.
        crossing: InterfaceCrossing,
        /// The event as written — a transition's descriptor, a `<send
        /// event>`, or for a computed name the `eventexpr`.
        event: String,
        /// The state it is written in.
        state: String,
        /// Every event the imported schemas declare, so the repair — use
        /// one, or declare this one — has its candidates in the record.
        declared: Vec<String>,
    },

    /// Two names the document keeps apart — or one name and a member the
    /// generated code declares for itself — become one member of the code
    /// generated for it (`crate::member_names`).
    ///
    /// ⚠ Not a W3C SCXML violation: §3.14 asks that ids be unique, and XML
    /// Names are case-sensitive, so `idle` and `Idle` are a conforming pair.
    /// It is refused because SCE generates the document in every backend and
    /// one of them would declare the member twice, which its compiler
    /// rejects. There is no C++ Interpreter mirror: the Interpreter declares
    /// nothing per name.
    #[error("{}", generated_name_collision_message(*enumeration, name, clash, spellings))]
    GeneratedNameCollision {
        /// Which of the document's names collide.
        enumeration: crate::member_names::Enumeration,
        /// The name the report is placed on.
        name: String,
        /// Another of the document's names, or a member the code declares.
        clash: crate::member_names::Clash,
        /// `(backend, spelling)` for every backend that folds the pair.
        spellings: Vec<(&'static str, String)>,
    },

    /// The `datamodel` attribute names a data model SCE does not
    /// implement, or one no processor defines.
    ///
    /// §scxml-3.2 lists `"null"`, `"ecmascript"` and `"xpath"` as the
    /// spec-defined values and admits "other platform-defined values".
    /// SCE implements the first two and defines none of its own, so the
    /// remaining cases split into the two `kind`s below — a split that
    /// exists because the repairs differ, not because the messages do.
    ///
    /// Reported where the attribute is read, so an unsupported value never
    /// reaches [`crate::model::Datamodel`]. Before this rule the attribute
    /// reached no decision at all: `"xpath"`, and any invented string,
    /// were accepted and their expressions handed to whichever script
    /// engine the deployment injected.
    #[error(
        "datamodel=\"{declared}\" is {}",
        match kind {
            UnsupportedDatamodelKind::Unimplemented =>
                "a W3C SCXML data model that SCE does not implement",
            UnsupportedDatamodelKind::Undefined =>
                "not a data model any processor defines",
        }
    )]
    UnsupportedDatamodel {
        /// The attribute value verbatim, as the author wrote it.
        declared: String,
        /// Which of the two rejections this is.
        kind: UnsupportedDatamodelKind,
        /// The values SCE accepts, for the repair candidate list.
        supported: Vec<String>,
    },

    /// A construct appears in a document whose declared data model has no
    /// language for it (§scxml-B-1).
    ///
    /// The Null data model is not "a data model with nothing in it" — it
    /// is the absence of four separate languages, and §scxml-B-1 names
    /// them one at a time: `In()` is the whole boolean expression language
    /// (B-1-2), there is no location expression language (B-1-3), no value
    /// expression language (B-1-4), no scripting language (B-1-5), system
    /// variables are not accessible (B-1-6), and `<foreach>` plus the
    /// elements of §5 are unsupported (B-1-7).
    ///
    /// `rule` carries which one, because an author who wrote
    /// `<param expr=…>` under `datamodel="null"` is not making the same
    /// mistake as one who wrote `<script>`, and the sub-section is the
    /// thing they need to read.
    #[error(
        "{construct} is not available under datamodel=\"null\": it needs \
         {needs}, which W3C SCXML {rule} withholds — declare the data \
         model this document actually uses, or remove the construct"
    )]
    NullDatamodelForbidsConstruct {
        /// What appeared, for the message (`<script>`, `expr="x + 1"`,
        /// `cond="x > 1"`).
        construct: String,
        /// The language the construct requires — "a value expression
        /// language", "a scripting language", …
        needs: String,
        /// The §scxml-B-1 sub-section that withholds it.
        rule: String,
        /// Owning state id, empty at document scope.
        state: String,
        /// The construct as the document's own text spells it — the
        /// element's name, or the attribute's value with its entities
        /// still in place — which the wire reports as `actual`
        /// (SCE_ERROR_CONTRACT §3.1.1). `None` for an empty value, which
        /// spells nothing to find.
        observed: Option<String>,
    },

    /// A construct that breaks a rule of SCE's statically typed data
    /// model (`datamodel="sce-static"`, docs/SCE_ACCEPTED_SUBSET.md
    /// §2.15): a `<data>` with no `sce:type`, a `<data>` initialised from
    /// `src` or in-line content, or a `<script>` carrying script text.
    ///
    /// Its own code rather than a share of the Null model's: those rules
    /// are §scxml-B-1's, and these are SCE's own definition of a
    /// platform-defined value, so the section an author needs to read is
    /// a different one.
    #[error("{construct} is not accepted under datamodel=\"{datamodel}\": {rule}")]
    StaticDatamodelRule {
        /// What appeared, for the message (`<script>`, `<data id="x">`,
        /// `sce:type="uint32"`).
        construct: String,
        /// The data model the document declares.
        datamodel: String,
        /// The rule the construct breaks, as a sentence.
        rule: String,
        /// Owning state id, empty at document scope.
        state: String,
        /// The construct as the document's own text spells it, reported
        /// as `actual`; `None` for an empty value.
        observed: Option<String>,
    },

    /// A `<log expr>` of a `datamodel="sce-static"` document whose value is
    /// of a type not every backend writes as text (docs/SCE_ACCEPTED_SUBSET.md
    /// §2.15): a byte string, a record, an optional one of those, or a value
    /// the data model gives no type.
    ///
    /// The document is compiled once per target (docs/adr/0003), and a C or
    /// C++ machine has no text for such a value: the C++ log writes each
    /// value through `operator<<`, which neither a byte vector nor a record
    /// struct has, and the C one through a `printf` conversion, which takes
    /// neither. The other backends print one, each its own way. So the value
    /// is refused for every target where the expression is judged, rather
    /// than refused by one compiler and logged differently by the rest.
    #[error(
        "<log expr=\"{expr}\"> is not accepted under datamodel=\"sce-static\": its value \
         is of type `{ty}`, which a C or C++ machine has no text for and every other \
         backend prints its own way, so the document would log differently, or not \
         compile, by target. A <log> takes {}: log a field of a record, or the len() \
         of a byte string",
        STATIC_LOG_TAKES
    )]
    StaticLogUnloggableValue {
        /// The expression, for the message.
        expr: String,
        /// The value's type, as a `sce:type` spells it where one can, every
        /// bound in its bracket (`bytes[8]`, `record:Day`, `optional<bytes[8]>`).
        ty: String,
        /// Owning state id, empty at document scope.
        state: String,
        /// The expression as the document's own text spells it, entities
        /// still in place, reported as `actual` (SCE_ERROR_CONTRACT §3.1.1);
        /// `None` where no spelling on one row was recorded.
        observed: Option<String>,
    },

    /// Top-level `<script>` element either (a) has empty content
    /// AND empty `src`, or (b) has `src` but the file failed to
    /// load. §scxml-5.8 mandates document rejection in either
    /// case.
    ///
    /// Payload fields are optional because the producer site
    /// (`SCXMLParser::parse_global_scripts` setting
    /// `model.document_rejected = true`) does not capture
    /// the index/src of the failing script. C++ side captures both
    /// via `SemanticTopLevelScriptUnloaded(index, src)`. Wire-code
    /// dispatch is sufficient for test-as-consumer drift pinning;
    /// payload-detail asymmetry is acceptable per the §wire-W5
    /// anti-pattern note ("NEW wire code count > NEW Rust producer
    /// count" — both sides emit the same wire code).
    ///
    /// Mirrors C++ `SemanticTopLevelScriptUnloaded`.
    #[error("Top-level <script> rejected per W3C SCXML 5.8")]
    TopLevelScriptUnloaded {
        /// 1-based script element index (None when producer site
        /// doesn't capture it; analyzer.rs path always emits None).
        index: Option<usize>,
        /// `src` attribute value when known (None for empty-script
        /// rejection or analyzer.rs path).
        src: Option<String>,
    },

    /// A `<state>` / `<parallel>` / `<final>` declared in the
    /// document graph cannot be entered from any execution path that
    /// the parser-stage BFS can derive. The walk seeds at the
    /// document `initial` (or default-first-child when omitted),
    /// follows compound-state initial cascade (§scxml-3.3),
    /// enters every non-history child of a `<parallel>` (W3C SCXML
    /// §3.4), and follows every transition `target` edge plus every
    /// history pseudostate `default_target` (§scxml-3.10). A
    /// state outside the closure is dead code — keeping it through
    /// codegen wastes generated-state surface and masks authoring
    /// mistakes that produce orphan subgraphs (a recurring
    /// generated-SCXML failure mode).
    ///
    /// Emitted in preference to `DeadTransition` only when the
    /// orphan state has zero `<transition>` children — when at least
    /// one transition is present, the per-transition variant fires
    /// first because it points the author at a concrete element to
    /// repair (delete the transition / re-attach the source state).
    #[error(
        "State '{state_id}' is unreachable from the document initial configuration{}",
        alternative_note(.alternative)
    )]
    UnreachableState {
        /// The unreachable state's id.
        state_id: String,
        /// Set when the state has a sibling that IS entered: the orphan is
        /// then an alternative to it, which is the usual reason.
        alternative: Option<Alternative>,
    },

    /// A `<transition>` element lives in a state that is itself
    /// unreachable per the BFS described on [`Self::UnreachableState`].
    /// The transition's `target` may name a perfectly valid state
    /// (and that state may even be reachable through a different
    /// path); the transition still cannot fire because its source
    /// state is never entered.
    ///
    /// Carried in preference to the bare-`UnreachableState` form
    /// when an unreachable state contains transitions — `source` +
    /// `target` together name the specific orphan edge so author
    /// repair lands at one element instead of inferring it from the
    /// state-level diagnostic.
    #[error(
        "Transition in unreachable state '{state}' targets '{target}' — \
         source state is never entered{}",
        alternative_note(.alternative)
    )]
    DeadTransition {
        /// Owning state id (the unreachable `<state>` / `<parallel>`
        /// containing the `<transition>`). Named `state` rather than
        /// `source` so it does not collide with thiserror's reserved
        /// `source` field (which routes to the error-chain accessor).
        state: String,
        /// The transition `target` attribute verbatim (multi-target
        /// space-separated declarations carry the full string —
        /// every target shares the same orphan source so collapsing
        /// to a single diagnostic is correct).
        target: String,
        /// As on [`Self::UnreachableState`]: the entered sibling this
        /// state is an alternative to, when there is one.
        alternative: Option<Alternative>,
    },

    /// A member of a document set sends to its parent session
    /// (`<send target="#_parent">`) and no member of the set invokes it.
    ///
    /// §scxml-6.2.4: started on its own, the machine has no parent, and
    /// each such send raises `error.communication` at runtime. The set is
    /// the only place the build can see who invokes whom, so this is judged
    /// there — and only as design advice, because a member invoked from
    /// OUTSIDE the set (a host supplying the parent, a peer in another
    /// build) looks exactly like this from inside it. Reported once per
    /// member, at its first such send.
    #[error(
        "'{machine}' sends{event_clause} to its parent session (#_parent), but no \
         document in this set invokes it — started on its own it has no \
         parent, and the send raises error.communication",
        event_clause = event.as_deref().map(|e| format!(" '{e}'")).unwrap_or_default()
    )]
    ParentSendWithoutParent {
        /// The member's name — its file stem, the name the set registers
        /// it under and a static `<invoke src>` resolves to.
        machine: String,
        /// The first site's `event`, or `None` when it uses `eventexpr`.
        event: Option<String>,
    },

    /// A compound `<state>` has sibling children that disagree on
    /// whether a given event is handled, with no parent-level
    /// fallthrough to absorb the gap. AI-generated SCXML produces
    /// this constantly — the model emits handler sets for some
    /// siblings and forgets the others — but the parser cannot tell
    /// whether the gap is the author's intent or a typo.
    ///
    /// The validator is intentionally narrow to keep false positives
    /// at zero across the W3C IRP, conformance, and downstream
    /// consumer corpora: it fires only when the sibling children form a
    /// shared event vocabulary (there exists at least one event
    /// matched by every transition-carrying sibling — the "common
    /// ground" precondition) AND a specific event is matched by some
    /// siblings but not others AND the parent itself has no
    /// fallthrough. This excludes the test207-style "sequential
    /// protocol stages with disjoint event vocabularies" pattern
    /// that prevails in the W3C IRP suite.
    ///
    /// Author escape hatch when the intent gap is genuine:
    /// `sce:unhandled="<event>"` on each child the absence is true of.
    /// The declaration sits on the child rather than the parent
    /// because that is the grain at which the author's claim is
    /// actually true — "`berserk` does not handle `combo_timeout`",
    /// not "this compound is exempt". A parent-level opt-out existed
    /// once and was withdrawn: it covered every gap under the parent,
    /// including ones introduced after it was written, so a sibling
    /// added later inherited an exemption nobody had judged.
    ///
    /// `non_handlers` therefore names only the children still lacking
    /// a declaration, and `also` still reports the parent's other gaps
    /// — not because one annotation would silence them, but because
    /// an author repairing this compound wants the whole picture in
    /// one pass rather than one build round per gap.
    #[error(
        "Compound state '{parent}' has children handling event \
         '{event}' inconsistently — handlers: {handlers:?}, \
         non-handlers: {non_handlers:?}. Add the missing transition, \
         add a parent-level fallthrough, or declare the gap on the \
         non-handling child with sce:unhandled=\"{event}\" if it is \
         intentional{}.",
        also_clause(.also)
    )]
    NonExhaustiveEventHandling {
        /// Compound state id whose children disagree on event
        /// coverage.
        parent: String,
        /// Event name (literal token form, no wildcard) that some
        /// siblings handle and others do not.
        event: String,
        /// Sibling ids that take `event` in every configuration they are
        /// active in (§scxml-3.13): by a transition of their own, by
        /// direct/prefix/wildcard matching, or, for a compound sibling, by
        /// every child of it taking it. In document order.
        handlers: Vec<String>,
        /// Sibling ids that neither match `event` nor declare it in
        /// `sce:unhandled`, in document order. Author repair lands on
        /// one of these — add the missing transition, or declare the
        /// absence on that child.
        non_handlers: Vec<String>,
        /// The other events under the same parent that are also
        /// inconsistently handled, in the same order the validator
        /// found them. Empty when `event` is the only gap. Reported so
        /// the author repairs the compound in one pass — see the type
        /// doc above.
        also: Vec<String>,
    },

    /// A state declares an event in `sce:unhandled` that it does in
    /// fact handle. The declaration and the transition table
    /// contradict each other, and the document does not say which one
    /// the author meant, so neither can be honoured.
    ///
    /// Checkable without sibling context, which is why it is separate
    /// from [`Self::StaleUnhandledDeclaration`]: this one is a local
    /// contradiction inside a single state, and its repair is to
    /// delete one of the two halves. Prefix and wildcard matching
    /// count as handling — a state with `event="foo"` handles
    /// `foo.bar` under the token-prefix rules, so declaring `foo.bar`
    /// unhandled there is the same contradiction spelled less
    /// obviously. The rule itself is `crate::event_descriptor`, which
    /// `scxml_exhaustiveness::transition_matches_event` asks; this variant
    /// only reports what that predicate decided.
    #[error(
        "State '{state}' declares sce:unhandled=\"{event}\" but has a \
         transition that handles '{event}'. Remove the event from \
         sce:unhandled, or remove the transition — the document \
         currently asserts both."
    )]
    ContradictoryUnhandledDeclaration {
        /// State id carrying the contradictory declaration.
        state: String,
        /// Event named by the declaration that the state handles.
        event: String,
    },

    /// A state declares an event in `sce:unhandled` that is not a gap
    /// under its parent — no sibling handles it, the parent absorbs
    /// it, the siblings share no common ground, or the state is not a
    /// child of a compound at all.
    ///
    /// Rejected rather than ignored because an exemption that exempts
    /// nothing is exactly the failure this attribute replaced. Left
    /// standing it decays into prose: it survives the change that made
    /// it vacuous, keeps asserting a gap the document no longer has,
    /// and is read by the next author as a statement of fact. The gap
    /// set the validator actually computed rides in `gaps` so the
    /// author can see what the parent does have.
    #[error(
        "State '{state}' declares sce:unhandled=\"{event}\" but '{event}' \
         is not a gap under parent '{parent}' — {}. Remove the event \
         from sce:unhandled.",
        gaps_clause(.gaps)
    )]
    StaleUnhandledDeclaration {
        /// State id carrying the stale declaration.
        state: String,
        /// Parent compound the declaration was checked against, or
        /// `(none)` when the state has no compound parent.
        parent: String,
        /// Event named by the declaration that is not a gap.
        event: String,
        /// The events that *are* gaps naming this state under that
        /// parent, in the order the validator found them. Empty when
        /// the state has no gaps at all.
        gaps: Vec<String>,
    },

    /// A `<transition cond="...">` carries a guard expression whose
    /// value is statically determinable as `false`, so the
    /// transition can never fire. The validator stops short of full
    /// SMT — only trivial cases are recognised:
    ///
    ///   * The literal `false` (ECMAScript convention; lowercase
    ///     per W3C SCXML §B).
    ///   * The numeric literal `0`.
    ///   * A binary equality `N == M` where both sides parse as
    ///     numeric literals with differing values (`1==2`, `0==1`).
    ///   * A binary inequality `N != M` where both sides parse as
    ///     numeric literals with equal values (`1!=1`, `0!=0`).
    ///
    /// Language-prefixed conditions (`cpp:`, `kotlin:`, `rust:`)
    /// remain opaque to the validator — their semantics depend on
    /// the host language's expression evaluator, which the parser
    /// cannot statically inspect. See `docs/SCE_ACCEPTED_SUBSET.md`
    /// for the full opacity contract.
    #[error(
        "Transition in state '{state}' carries guard '{cond}' that \
         is statically false — the transition can never fire. \
         Remove the transition or change the guard expression."
    )]
    AlwaysFalseGuard {
        /// Owning state id.
        state: String,
        /// The raw `cond` attribute text the validator classified as
        /// statically false.
        cond: String,
    },

    /// A `<transition>` is shadowed by an earlier unconditional
    /// sibling: per §scxml-5.10 transition selection, the first
    /// matching transition in document order fires, and an
    /// unconditional transition matching the same event family
    /// (cond empty / cond literal `true` / cond literal `1`) makes
    /// every later same-event transition unreachable.
    ///
    /// The validator only flags the strict prefix-superset case:
    /// the shadowing transition's event descriptor must literally
    /// equal the shadowed transition's event descriptor (including
    /// the empty / `*` cases), and the shadowing transition must
    /// carry no guard. Token-prefix superset cases (`event="foo"`
    /// shadowing `event="foo.bar"`) are deliberately not flagged —
    /// the relative priority depends on ancestor-priority rules
    /// that the parser-stage walker cannot disambiguate without
    /// running the full runtime selection algorithm.
    #[error(
        "Transition #{shadowed_index} in state '{state}' (event \
         '{event}') is shadowed by an earlier unconditional \
         transition #{shadowing_index} with the same event \
         descriptor. The shadowed transition can never fire. \
         Reorder the transitions, add a guard to the shadowing \
         transition, or remove the shadowed transition."
    )]
    ShadowedTransition {
        /// Owning state id.
        state: String,
        /// Event descriptor verbatim (the literal `event` attribute
        /// value of the shadowed transition; same as the shadowing
        /// one by construction).
        event: String,
        /// 0-based document-order index of the unconditional
        /// shadowing transition within the state's transition list.
        shadowing_index: usize,
        /// 0-based document-order index of the shadowed transition
        /// (the later one in the list).
        shadowed_index: usize,
    },

    /// An outer state records a value on an event, and a descendant's own
    /// transition on that event, under a guard that can be true where the
    /// outer one's is, is the one taken while the descendant is active — so
    /// the value is not recorded.
    ///
    /// §scxml-3.13: selection walks out from each atomic state and takes
    /// the first enabled transition, so the descendant's pre-empts the
    /// ancestor's. Legal SCXML and often intended, which is why this is a
    /// lint; measured on a door lock whose skipped speed record let it
    /// unlock at 20 km/h. See [`crate::scxml_recording_interception`].
    #[error(
        "State '{outer}' records {locations} on '{event}', but its descendant \
         '{inner}' has its own transition on that event, which is taken instead \
         while '{inner}' is active — the record is skipped. Assign it in the \
         transition of '{inner}' too, or keep the recording in a <parallel> \
         region of its own."
    )]
    RecordingIntercepted {
        /// The state whose transition records.
        outer: String,
        /// The recording transition's `event` attribute.
        event: String,
        /// The locations it assigns that the intercepting transition does
        /// not, comma-separated in document order.
        locations: String,
        /// The descendant whose transition intercepts it.
        inner: String,
    },

    /// A `<send>` goes to the session itself and no transition takes its
    /// event, so the machine queues it and throws it away.
    ///
    /// Legal SCXML with a defined meaning, which is why this is a lint;
    /// measured as the way six drafted statecharts wrote an output whose
    /// receiver the prose did not name. See [`crate::scxml_self_send`].
    #[error(
        "State '{state}' sends '{event}' to its own session and no transition \
         takes it, so the machine discards it: a <send> with neither target \
         nor type goes to the machine's own queue. To send it out, give it \
         its receiver — the type of an Event I/O Processor the host serves, \
         or target=\"#_parent\" when the specification names the statechart \
         that invokes this one; to act on it, add a transition that takes it."
    )]
    SelfSendDiscarded {
        /// The event sent.
        event: String,
        /// The state whose executable content sends it.
        state: String,
    },

    /// A `<send>` writes a literal `delay` that is not a CSS2 time, so every
    /// backend raises the argument error at the send and schedules nothing.
    ///
    /// Legal SCXML with a defined meaning (§scxml-6.2.4 makes the error a run-time
    /// event), which is why this is a lint; measured as the way a drafted
    /// statechart armed a ten-second wait with `delay="10000"`. No repair is
    /// named: `10000` is ten seconds or ten thousand, and the unit is the
    /// specification's to state. See [`crate::scxml_send_delay`].
    #[error(
        "State '{state}' sends with delay=\"{delay}\", which is not a time: a \
         delay is a number followed directly by ms or s, such as 500ms or \
         1.5s, and anything else raises an error at the <send> and schedules \
         nothing, so the wait it was meant to arm never starts. Write the \
         unit the specification gives."
    )]
    SendDelayInvalid {
        /// The `delay` as written.
        delay: String,
        /// The state whose executable content sends it.
        state: String,
    },

    /// A construct a statechart declaring `sce:transition-function="emit"`
    /// cannot hold: one that makes a macrostep more than one microstep, makes
    /// the configuration more than one leaf, or makes the next state depend on
    /// something besides the current state and the event (SCE Accepted Subset
    /// §2.21, [`crate::scxml_transition_function`]).
    ///
    /// Not a W3C violation: every such document is legal SCXML, and an
    /// Interpreter runs it. What the construct contradicts is the document's
    /// own declaration that it is a pure function, which is why there is no
    /// C++ mirror. Its own code rather than a share of the static data model's
    /// (`StaticDatamodelRule`), whose rules are a different section's.
    #[error("{construct} cannot be part of a transition function: {rule}")]
    TransitionFunctionRule {
        /// What appeared, for the message (`<parallel id="both">`, the
        /// `<transition event="go">` of a state).
        construct: String,
        /// Why it breaks the function, as a sentence.
        rule: String,
        /// Owning state id, empty at document scope.
        state: String,
        /// The construct as the document spells it — the element's name, or
        /// the attribute's value — reported as `actual`.
        observed: Option<String>,
    },

    /// A state of a declared transition function that is not a `<final>` and
    /// that no event takes anywhere: no transition of it or of a state
    /// enclosing it matches any event the machine names.
    ///
    /// Under the function such a state cannot be told from a final one,
    /// except that it was never said to be terminal, so a reader cannot tell
    /// "ends here by design" from "a transition was forgotten". Refused only
    /// for a document that declares the function: a running machine may wait
    /// in such a state for an event the document never names.
    #[error(
        "State '{state}' is not a <final>, and no transition of it or of a state \
         enclosing it takes any event the machine names, so as a transition \
         function it cannot be told from a final state. If the machine ends \
         there, make it a <final> child of <scxml>; otherwise give it a \
         transition."
    )]
    TransitionFunctionDeadEnd {
        /// The state no event leaves.
        state: String,
    },

    /// A descriptor of a declared transition function that matches no event
    /// the machine names, so the transition carrying it is never taken.
    ///
    /// The events of a transition function are the closed set its transitions
    /// name literally: a prefix such as `door.*` that no literal `door...`
    /// event fills, or a `*` in a machine that names no event, describes no
    /// pair of the table. A running machine could still be sent such an event
    /// from outside, which is why this is judged only under the declaration.
    #[error(
        "State '{state}' takes the descriptor '{descriptor}', which matches no \
         event the machine names ({}), so the transition is never taken. Name \
         the event literally on a transition, or remove the descriptor.",
        named_events(.events)
    )]
    TransitionFunctionUnmatchedDescriptor {
        /// The state whose transition carries the descriptor.
        state: String,
        /// The descriptor as written.
        descriptor: String,
        /// Every event the machine names, so the record shows what the
        /// descriptor failed to match.
        events: Vec<String>,
    },
}

/// The values a `<log expr>` of a `sce-static` document takes, which every
/// backend writes as text: [`ScxmlSemanticError::StaticLogUnloggableValue`]'s
/// message names them, and its record carries them as `expected`.
pub const STATIC_LOG_TAKES: &str =
    "a bool, a string, an integer, a real, an enum value, or an optional value of one of those";

/// The events of a transition function, for
/// [`ScxmlSemanticError::TransitionFunctionUnmatchedDescriptor`]'s message.
fn named_events(events: &[String]) -> String {
    if events.is_empty() {
        "it names none".to_string()
    } else {
        events.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
    use crate::forge::error::ForgeError;

    fn single_code(err: &ForgeError) -> &'static str {
        let diags = err.to_diagnostics();
        assert_eq!(
            diags.len(),
            1,
            "expected single diagnostic, got {}",
            diags.len()
        );
        diags[0].code.as_str()
    }

    /// Each variant must map to its declared wire code. The §wire-W5 D2
    /// mapping is load-bearing for the §wire-W4 D4 fold precedent — fold
    /// claims must be testable at the variant level, not just at
    /// the catalog level.
    #[test]
    fn initial_state_unknown_emits_validation_invalid_reference() {
        let err: ForgeError = ScxmlSemanticError::InitialStateUnknown {
            state_id: "armed".into(),
            scope: InitialStateScope::DocumentRoot,
            available: vec!["idle".into(), "running".into()],
        }
        .into();
        assert_eq!(single_code(&err), "validation/invalid-reference");
    }

    #[test]
    fn initial_state_unknown_compound_scope_emits_same_code() {
        // The compound-state vs document-root distinction lives in
        // payload, not in the wire code — both surfaces map to the
        // same `validation/invalid-reference` per §wire-W5 D2 (one
        // C++ leaf `SemanticInitialStateUnknown` covers both).
        let err: ForgeError = ScxmlSemanticError::InitialStateUnknown {
            state_id: "deep".into(),
            scope: InitialStateScope::CompoundState {
                parent_id: "outer".into(),
            },
            available: vec!["a".into(), "b".into()],
        }
        .into();
        assert_eq!(single_code(&err), "validation/invalid-reference");
    }

    #[test]
    fn transition_target_unknown_emits_validation_invalid_reference() {
        let err: ForgeError = ScxmlSemanticError::TransitionTargetUnknown {
            state: "active".into(),
            target: "ghost".into(),
            available: vec!["idle".into()],
        }
        .into();
        assert_eq!(single_code(&err), "validation/invalid-reference");
    }

    #[test]
    fn history_default_transition_missing_emits_validation_missing_element() {
        let err: ForgeError = ScxmlSemanticError::HistoryDefaultTransitionMissing {
            history_id: "resume".into(),
            parent_id: "session".into(),
            available: vec!["opening".into(), "running".into()],
        }
        .into();
        assert_eq!(single_code(&err), "validation/missing-element");
    }

    /// `validation/missing-element` carries `actual` and no `fix`:
    /// SCE_ERROR_CONTRACT §3.1 declares no add-child-element fix
    /// variant, and the catalog row (§5.1) records the code as
    /// fix-free. The C++ counterpart `SemanticHistoryDefaultMissing`
    /// makes the same choice — a `fix` on one side only would make two
    /// producers disagree about a shared wire code.
    #[test]
    fn history_default_transition_missing_names_the_element_without_a_fix() {
        use crate::forge::diagnostic::ToDiagnostics;

        let err: ForgeError = ScxmlSemanticError::HistoryDefaultTransitionMissing {
            history_id: "resume".into(),
            parent_id: "session".into(),
            available: vec!["opening".into()],
        }
        .into();
        let diags = err.to_diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].actual.as_deref(), Some("resume"));
        assert!(
            diags[0].fix.is_none(),
            "missing-element has no structured repair on the wire, got {:?}",
            diags[0].fix
        );
    }

    #[test]
    fn no_states_emits_validation_empty_collection() {
        let err: ForgeError = ScxmlSemanticError::NoStates.into();
        assert_eq!(single_code(&err), "validation/empty-collection");
    }

    #[test]
    fn top_level_script_unloaded_emits_scxml_top_level_script_unloaded() {
        // The 1 NEW wire code §wire-W5 D2 introduces. The Rust
        // analyzer path emits with both fields None; the C++ parser
        // side carries index/src detail.
        let err: ForgeError = ScxmlSemanticError::TopLevelScriptUnloaded {
            index: None,
            src: None,
        }
        .into();
        assert_eq!(single_code(&err), "scxml/top-level-script-unloaded");
    }

    #[test]
    fn top_level_script_unloaded_with_detail_keeps_same_code() {
        // Payload variation MUST NOT change wire code — the wire
        // code is keyed by error concept, not payload shape. C++
        // side emits with detail; Rust analyzer path emits without;
        // the drift test (`cpp_scxml_semantic_*`) pins both sides
        // agree on the code, not on the payload shape (§wire-W5
        // anti-pattern note).
        let err: ForgeError = ScxmlSemanticError::TopLevelScriptUnloaded {
            index: Some(2),
            src: Some("scripts/init.js".into()),
        }
        .into();
        assert_eq!(single_code(&err), "scxml/top-level-script-unloaded");
    }

    /// Drift guard: every `ScxmlSemanticError` variant must be
    /// reachable from `ForgeError::Scxml` via `From`. Without this,
    /// adding a variant could leave an orphan path that the
    /// `forge_error_fields` exhaustive match never sees.
    #[test]
    fn every_variant_routes_through_forge_error() {
        let variants: Vec<ScxmlSemanticError> = vec![
            ScxmlSemanticError::InitialStateUnknown {
                state_id: "x".into(),
                scope: InitialStateScope::DocumentRoot,
                available: vec![],
            },
            ScxmlSemanticError::TransitionTargetUnknown {
                state: "s".into(),
                target: "t".into(),
                available: vec![],
            },
            ScxmlSemanticError::HistoryDefaultTransitionMissing {
                history_id: "h".into(),
                parent_id: "p".into(),
                available: vec![],
            },
            ScxmlSemanticError::IllegalStateSpecification {
                owner: "s".into(),
                position: StateSpecificationPosition::TransitionTarget,
                value: "a b".into(),
                breach: StateSpecificationBreach::NotParallel {
                    first: "a".into(),
                    second: "b".into(),
                    meet: Some("p".into()),
                },
            },
            ScxmlSemanticError::NoStates,
            ScxmlSemanticError::UnsupportedDatamodel {
                declared: "xpath".into(),
                kind: UnsupportedDatamodelKind::Unimplemented,
                supported: vec!["null".into(), "ecmascript".into()],
            },
            ScxmlSemanticError::NullDatamodelForbidsConstruct {
                construct: "<script>".into(),
                needs: "a scripting language".into(),
                rule: "B.1.5".into(),
                state: "s1".into(),
                observed: Some("script".into()),
            },
            ScxmlSemanticError::StaticDatamodelRule {
                construct: "<data id=\"count\">".into(),
                datamodel: "sce-static".into(),
                rule: "every <data> declares its type with sce:type".into(),
                state: String::new(),
                observed: Some("data".into()),
            },
            ScxmlSemanticError::StaticLogUnloggableValue {
                expr: "frame".into(),
                ty: "bytes".into(),
                state: "idle".into(),
                observed: Some("frame".into()),
            },
            ScxmlSemanticError::TopLevelScriptUnloaded {
                index: None,
                src: None,
            },
            ScxmlSemanticError::UnreachableState {
                state_id: "ghost".into(),
                alternative: None,
            },
            ScxmlSemanticError::DeadTransition {
                state: "ghost".into(),
                target: "armed".into(),
                alternative: None,
            },
            ScxmlSemanticError::ParentSendWithoutParent {
                machine: "notifier".into(),
                event: Some("indicator.update".into()),
            },
            ScxmlSemanticError::GeneratedNameCollision {
                enumeration: crate::member_names::Enumeration::State,
                name: "idle".into(),
                clash: crate::member_names::Clash::Name("Idle".into()),
                spellings: vec![("cpp", "Idle".into())],
            },
            ScxmlSemanticError::UndeclaredInterfaceEvent {
                crossing: InterfaceCrossing::Sends,
                event: "product.dispense".into(),
                state: "dispensing".into(),
                declared: vec![],
            },
            ScxmlSemanticError::NonExhaustiveEventHandling {
                parent: "dispatch".into(),
                event: "cmd.stop".into(),
                handlers: vec!["idle".into(), "stopped".into()],
                non_handlers: vec!["active".into()],
                also: Vec::new(),
            },
            ScxmlSemanticError::ContradictoryUnhandledDeclaration {
                state: "active".into(),
                event: "cmd.stop".into(),
            },
            ScxmlSemanticError::StaleUnhandledDeclaration {
                state: "active".into(),
                parent: "dispatch".into(),
                event: "cmd.stop".into(),
                gaps: Vec::new(),
            },
            ScxmlSemanticError::AlwaysFalseGuard {
                state: "armed".into(),
                cond: "false".into(),
            },
            ScxmlSemanticError::ShadowedTransition {
                state: "armed".into(),
                event: "fire".into(),
                shadowing_index: 0,
                shadowed_index: 1,
            },
            ScxmlSemanticError::RecordingIntercepted {
                outer: "released".into(),
                event: "speed.update".into(),
                locations: "speed".into(),
                inner: "unlocked".into(),
            },
            ScxmlSemanticError::SelfSendDiscarded {
                event: "announce".into(),
                state: "waiting".into(),
            },
            ScxmlSemanticError::SendDelayInvalid {
                delay: "10000".into(),
                state: "waiting".into(),
            },
            ScxmlSemanticError::TransitionFunctionRule {
                construct: "<parallel id=\"both\">".into(),
                rule: "its regions are active together".into(),
                state: "both".into(),
                observed: Some("parallel".into()),
            },
            ScxmlSemanticError::TransitionFunctionDeadEnd {
                state: "stuck".into(),
            },
            ScxmlSemanticError::TransitionFunctionUnmatchedDescriptor {
                state: "idle".into(),
                descriptor: "door.*".into(),
                events: vec!["go".into()],
            },
        ];
        // The list above is not self-checking: a new variant reaches
        // `ForgeError` through the blanket `From` impl, so omitting it
        // here left this test green while claiming to cover "every
        // variant". `variant_name`'s match is exhaustive, so a new
        // variant reds the build until it is named there — and the
        // distinct-name count below then reds until it is also added
        // to the list. Both directions are load-bearing.
        let named: std::collections::BTreeSet<&'static str> =
            variants.iter().map(variant_name).collect();
        assert_eq!(
            named.len(),
            VARIANT_COUNT,
            "every ScxmlSemanticError variant must appear in the list \
             above — missing: the arms of `variant_name` not present in \
             {named:?}"
        );

        for v in variants {
            let err: ForgeError = v.into();
            // Constructing the conversion and rendering the wire
            // payload is the assertion — a variant with no
            // `scxml_semantic_fields` arm panics here.
            let _ = err.to_diagnostics();
        }
    }

    /// Number of arms in [`variant_name`]. Kept next to it so the two
    /// move together.
    const VARIANT_COUNT: usize = 26;

    /// Exhaustive discriminant projection — the compile-time half of
    /// `every_variant_routes_through_forge_error`'s coverage claim.
    fn variant_name(v: &ScxmlSemanticError) -> &'static str {
        match v {
            ScxmlSemanticError::InitialStateUnknown { .. } => "InitialStateUnknown",
            ScxmlSemanticError::TransitionTargetUnknown { .. } => "TransitionTargetUnknown",
            ScxmlSemanticError::HistoryDefaultTransitionMissing { .. } => {
                "HistoryDefaultTransitionMissing"
            }
            ScxmlSemanticError::IllegalStateSpecification { .. } => "IllegalStateSpecification",
            ScxmlSemanticError::NoStates => "NoStates",
            ScxmlSemanticError::UnsupportedDatamodel { .. } => "UnsupportedDatamodel",
            ScxmlSemanticError::NullDatamodelForbidsConstruct { .. } => {
                "NullDatamodelForbidsConstruct"
            }
            ScxmlSemanticError::StaticDatamodelRule { .. } => "StaticDatamodelRule",
            ScxmlSemanticError::StaticLogUnloggableValue { .. } => "StaticLogUnloggableValue",
            ScxmlSemanticError::TopLevelScriptUnloaded { .. } => "TopLevelScriptUnloaded",
            ScxmlSemanticError::UnreachableState { .. } => "UnreachableState",
            ScxmlSemanticError::DeadTransition { .. } => "DeadTransition",
            ScxmlSemanticError::ParentSendWithoutParent { .. } => "ParentSendWithoutParent",
            ScxmlSemanticError::GeneratedNameCollision { .. } => "GeneratedNameCollision",
            ScxmlSemanticError::UndeclaredInterfaceEvent { .. } => "UndeclaredInterfaceEvent",
            ScxmlSemanticError::NonExhaustiveEventHandling { .. } => "NonExhaustiveEventHandling",
            ScxmlSemanticError::ContradictoryUnhandledDeclaration { .. } => {
                "ContradictoryUnhandledDeclaration"
            }
            ScxmlSemanticError::StaleUnhandledDeclaration { .. } => "StaleUnhandledDeclaration",
            ScxmlSemanticError::AlwaysFalseGuard { .. } => "AlwaysFalseGuard",
            ScxmlSemanticError::ShadowedTransition { .. } => "ShadowedTransition",
            ScxmlSemanticError::RecordingIntercepted { .. } => "RecordingIntercepted",
            ScxmlSemanticError::SelfSendDiscarded { .. } => "SelfSendDiscarded",
            ScxmlSemanticError::SendDelayInvalid { .. } => "SendDelayInvalid",
            ScxmlSemanticError::TransitionFunctionRule { .. } => "TransitionFunctionRule",
            ScxmlSemanticError::TransitionFunctionDeadEnd { .. } => "TransitionFunctionDeadEnd",
            ScxmlSemanticError::TransitionFunctionUnmatchedDescriptor { .. } => {
                "TransitionFunctionUnmatchedDescriptor"
            }
        }
    }

    /// W4 D4 fold success criterion (applied symmetrically to W5):
    /// SCXML semantic failures and forge validation failures must
    /// share the SAME wire code when the concept is identical.
    /// A consumer dispatching on `validation/invalid-reference`
    /// receives both `ValidationError::InvalidReference` (forge)
    /// and `ScxmlSemanticError::InitialStateUnknown`/
    /// `TransitionTargetUnknown` (SCXML) — confirming the fold is
    /// honest at the wire level.
    #[test]
    fn fold_invariant_holds_for_invalid_reference() {
        use crate::forge::error::ValidationError;
        use crate::forge::model::ForgeKind;

        let scxml_err: ForgeError = ScxmlSemanticError::TransitionTargetUnknown {
            state: "active".into(),
            target: "ghost".into(),
            available: vec![],
        }
        .into();

        let forge_err: ForgeError = ValidationError::InvalidReference {
            kind: ForgeKind::Statechart,
            what: "transition target".into(),
            name: "ghost".into(),
            available: vec!["active".into(), "idle".into()],
        }
        .into();

        assert_eq!(single_code(&scxml_err), single_code(&forge_err));
        assert_eq!(single_code(&forge_err), "validation/invalid-reference");

        // The same DiagnosticCode value (compile-time constant)
        // means consumer dispatch tables only need one entry per
        // wire code, not one per (doc-kind, code) pair.
        let _ = DiagnosticCode::ValidationInvalidReference;
    }

    /// W5 D6 cross-side parity: when a consumer dispatches on
    /// `code()`, SCXML and forge documents should produce the same
    /// branch for the same conceptual failure. This test pins that
    /// invariant by wire-code equality across enums.
    #[test]
    fn fold_invariant_holds_for_empty_collection() {
        use crate::forge::error::ValidationError;
        use crate::forge::model::ForgeKind;

        let scxml_err: ForgeError = ScxmlSemanticError::NoStates.into();

        let forge_err: ForgeError = ValidationError::EmptyCollection {
            kind: ForgeKind::Codec,
            what: "field".into(),
        }
        .into();

        assert_eq!(single_code(&scxml_err), single_code(&forge_err));
        assert_eq!(single_code(&forge_err), "validation/empty-collection");
    }

    // ── §wire-W5 SemanticError cross-side drift tests ──────────────
    //
    // Sister tests to §wire-W4's `cpp_parse_subtypes_match_rust_diagnostic_codes`
    // and `cpp_parse_subtype_code_returns_rust_wire_string` in
    // `sce-build/src/parser.rs`. §wire-W5 D2 inventory: 4 C++ leaves,
    // 3 fold onto existing `validation/*` wire codes (REUSE), 1
    // introduces `scxml/top-level-script-unloaded` (NEW). Cross-side
    // drift is caught when a commit edits one side without updating
    // the other.

    /// Pin the 4 C++ `Semantic<Variant>` leaves declared in
    /// `sce/include/parsing/SemanticError.h` against the §wire-W5 leaf
    /// inventory. Adding a new leaf on the C++ side without a
    /// corresponding Rust `ScxmlSemanticError` variant (or vice
    /// versa) reds this test.
    #[test]
    fn cpp_scxml_semantic_subtypes_match_rust_diagnostic_codes() {
        use std::collections::BTreeSet;

        // §wire-W5 D2 inventory: 1 NEW + 4 REUSED = 5 leaves total.
        // `SemanticHistoryDefaultMissing` joined the inventory with
        // the state-reference-resolution round.
        let rust_to_cpp: &[(&str, &str)] = &[
            (
                "validation/invalid-reference",
                "SemanticInitialStateUnknown",
            ),
            (
                "validation/invalid-reference",
                "SemanticTransitionTargetUnknown",
            ),
            (
                "validation/missing-element",
                "SemanticHistoryDefaultMissing",
            ),
            (
                "scxml/top-level-script-unloaded",
                "SemanticTopLevelScriptUnloaded",
            ),
            // The routing leaf: a root declaring an `sce:kind` this engine
            // does not run. Reuses `validation/wrong-pipeline`, which the
            // Rust side already emits from the inverse arm (Forge refusing
            // a statechart) — so no new wire code, only a second producer
            // of an existing one.
            ("validation/wrong-pipeline", "SemanticWrongPipeline"),
            // A root declaring a `datamodel` this engine does not run: the
            // Interpreter refuses `sce-static`, which generated code runs.
            // Reuses `scxml/unsupported-datamodel`, which this side already
            // emits for `xpath` and any invented token — a second producer
            // of an existing code, refusing a different value.
            (
                "scxml/unsupported-datamodel",
                "SemanticUnsupportedDatamodel",
            ),
            // The legal-state-specification leaf (`IllegalStateSpecification`
            // cites the rule): reuses the rule-violation code.
            (
                "validation/attribute-rule-violated",
                "SemanticIllegalStateSpecification",
            ),
            // The `<assign>` attribute-table leaves: an absent `location`,
            // and `expr` beside children. They mirror the forge
            // `ValidationError::MissingAttribute` / `IncompatibleAttributes`
            // the frontend's `check_assign_attributes` raises, so both reuse
            // those codes.
            ("validation/missing-attribute", "SemanticMissingAttribute"),
            (
                "validation/incompatible-attributes",
                "SemanticIncompatibleAttributes",
            ),
            // The `<param>` attribute-table leaf: both or neither of
            // `expr` and `location`. Mirrors the forge
            // `ValidationError::ExactlyOneAttribute` the frontend's
            // `check_param_attributes` raises, so it reuses that code.
            (
                "validation/exactly-one-attribute",
                "SemanticExactlyOneAttribute",
            ),
            // The `<sce:action>` effect leaves (docs/adr/0038): an effect that
            // is neither word, a name that is a duty at one site and a notice
            // at another, and a `released-by` that cannot be honoured. They
            // mirror what the forge frontend raises for the same documents
            // (`InvalidAttribute`, `NativeActionSignatureConflict`,
            // `NativeActionRelease`), so all three reuse those codes.
            ("validation/invalid-attribute", "SemanticInvalidAttribute"),
            (
                "validation/native-action-signature-conflict",
                "SemanticNativeActionSignatureConflict",
            ),
            (
                "validation/native-action-release",
                "SemanticNativeActionRelease",
            ),
            // The content-model leaf: one judge, `crate::scxml_content_model`,
            // read from one table in both engines, whose three breaches reuse
            // three codes. A child the element does not take, a child it takes
            // exactly one of and lacks, and a statechart's root that holds no
            // state. The last is the refusal `NoStates` mirrored before the
            // judge existed, which is why no leaf of that name remains.
            (
                "validation/unexpected-child-element",
                "SemanticOutsideContentModel",
            ),
            ("validation/missing-element", "SemanticOutsideContentModel"),
            ("validation/empty-collection", "SemanticOutsideContentModel"),
        ];
        assert_eq!(
            rust_to_cpp.len(),
            16,
            "Expected 16 (code, leaf) pairs (§wire-W5 D2 inventory: 1 NEW code, the rest REUSED)"
        );

        let expected_cpp: BTreeSet<&str> = rust_to_cpp.iter().map(|(_, cpp)| *cpp).collect();
        assert_eq!(
            expected_cpp.len(),
            14,
            "Expected 14 distinct SemanticError subtypes"
        );

        let hdr = include_str!("../../sce/include/parsing/SemanticError.h");
        let re =
            regex::Regex::new(r"class\s+(Semantic\w+)\s*:\s*public\s+SemanticError\b").unwrap();
        let mut found: BTreeSet<String> = BTreeSet::new();
        for captures in re.captures_iter(hdr) {
            found.insert(captures[1].to_string());
        }

        assert!(
            !found.is_empty(),
            "sce/include/parsing/SemanticError.h must declare at least \
             one `class Semantic<Variant> : public SemanticError` — if \
             the declaration shape changed, update this drift test in \
             the same commit"
        );

        let found_refs: BTreeSet<&str> = found.iter().map(|s| s.as_str()).collect();
        assert_eq!(
            found_refs, expected_cpp,
            "SemanticError subtype drift: C++ header = {:?}, expected \
             (§wire-W5 D2 inventory) = {:?}. Change both sides in the \
             same commit (§wire-W5).",
            found_refs, expected_cpp
        );

        // Cross-check: the NEW §wire-W5 wire code is spelled as the
        // `serde(rename = "...")` literal in
        // `sce-build/src/forge/diagnostic.rs`. Catches a future
        // rename of the wire string on the Rust side without a C++
        // counter-edit.
        let diag = include_str!("forge/diagnostic.rs");
        let needle = "\"scxml/top-level-script-unloaded\"";
        assert!(
            diag.contains(needle),
            "DiagnosticCode `scxml/top-level-script-unloaded` (paired \
             with C++ `SemanticTopLevelScriptUnloaded`) is not declared \
             as a `serde(rename)` literal in \
             sce-build/src/forge/diagnostic.rs. Keep the wire name, the \
             Rust variant, and the C++ subtype in sync — see §wire-W5."
        );
    }

    /// Pin the wire-string return literal inside each C++
    /// `Semantic<Variant>` subtype's `code()` body. The 1 NEW leaf
    /// returns `scxml/top-level-script-unloaded`; the 3 reused-code
    /// leaves return their respective folded `validation/*` strings.
    /// A rename on either side without a matching counter-edit reds
    /// here with a pointed `does not contain` diff.
    #[test]
    fn cpp_scxml_semantic_subtype_code_returns_rust_wire_string() {
        let class_to_code: &[(&str, &str)] = &[
            (
                "SemanticInitialStateUnknown",
                "validation/invalid-reference",
            ),
            (
                "SemanticTransitionTargetUnknown",
                "validation/invalid-reference",
            ),
            (
                "SemanticHistoryDefaultMissing",
                "validation/missing-element",
            ),
            (
                "SemanticOutsideContentModel",
                "validation/unexpected-child-element",
            ),
            ("SemanticOutsideContentModel", "validation/missing-element"),
            ("SemanticOutsideContentModel", "validation/empty-collection"),
            (
                "SemanticTopLevelScriptUnloaded",
                "scxml/top-level-script-unloaded",
            ),
            (
                "SemanticIllegalStateSpecification",
                "validation/attribute-rule-violated",
            ),
            ("SemanticMissingAttribute", "validation/missing-attribute"),
            (
                "SemanticIncompatibleAttributes",
                "validation/incompatible-attributes",
            ),
            (
                "SemanticExactlyOneAttribute",
                "validation/exactly-one-attribute",
            ),
            (
                "SemanticUnsupportedDatamodel",
                "scxml/unsupported-datamodel",
            ),
        ];
        assert_eq!(class_to_code.len(), 12);

        let hdr = include_str!("../../sce/include/parsing/SemanticError.h");

        for (cpp_class, expected_code) in class_to_code {
            let class_marker = format!("class {} : public SemanticError", cpp_class);
            let class_start = hdr.find(&class_marker).unwrap_or_else(|| {
                panic!(
                    "class `{}` not found in \
                     sce/include/parsing/SemanticError.h — drift in \
                     subtype naming, see \
                     `cpp_scxml_semantic_subtypes_match_rust_diagnostic_codes`",
                    cpp_class
                )
            });
            // Body bounds: from this class's `{` to the start of the
            // next `class ... : public SemanticError` declaration (or
            // end of header). Some leaves contain nested types
            // (`enum class Scope`) whose `};` would confuse a naive
            // find-next-`};` scanner; bounding by sibling-class
            // boundary skips the nesting issue.
            let body_start = hdr[class_start..].find('{').unwrap() + class_start + 1;
            // Bound by next `class Semantic` declaration (or EOF). The
            // `\nclass Semantic` prefix avoids matching nested `enum
            // class` keywords inside this leaf's body.
            let next_class_offset = hdr[body_start..]
                .find("\nclass Semantic")
                .map_or(hdr.len(), |rel| body_start + rel);
            let body = &hdr[body_start..next_class_offset];

            let needle = format!("return \"{}\";", expected_code);
            assert!(
                body.contains(&needle),
                "Class `{}` body does not contain `{}` — the C++ \
                 subtype's `code()` override must return the expected \
                 wire string. Update both sides in the same commit \
                 (§wire-W5 D2).",
                cpp_class,
                needle
            );
        }
    }
}
