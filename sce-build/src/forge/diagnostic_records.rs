// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the golden records of a family of errors are held to, by the unit tests
//! that stand beside the error that raises them (docs/adr/0245, D4).
//!
//! The tests of [`crate::forge::diagnostic`] hold the records of the families
//! that module names. A family raised above it ([`RAISED_ABOVE`]) holds its own,
//! and each crate that raises one includes this file by its path, so that one
//! text says what a record is held to whoever raises it ([`hold_family`]).

// Each crate that includes this file asks a part of it.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use crate::forge::diagnostic::{
    Diagnostic, DiagnosticCode, Fix, SingleDiagnostic, ToDiagnostics, ALL_DIAGNOSTIC_CODES,
};

/// A family of codes whose errors stand above `forge::diagnostic`. That module
/// names no error of theirs, so no table of its tests holds a record of one: the
/// records are pinned beside the error, by a test there that every code of the
/// family has one and that each is as the contract asks ([`hold_family`]).
pub(crate) struct Family {
    /// The heading of the family's section of the generated catalog in
    /// SCE_ERROR_CONTRACT.md §5, whose rows that test renders.
    pub section: &'static str,
    /// The codes of the family: one that ends in `/` is every code that begins
    /// with it.
    codes: &'static [&'static str],
}

/// The families raised above, in the order of their sections. A code that is of
/// none of them and has no record in a table of `forge::diagnostic` is what the
/// test `every_code_has_a_golden` of that module refuses.
pub(crate) const RAISED_ABOVE: &[Family] = &[
    // `mesh::error`, and beside the codes named as its own those of a link, a
    // timer and a view that only a deployment can break.
    Family {
        section: "5.3 Mesh",
        codes: &[
            "mesh/",
            "deploy/",
            "link/concurrent-count-exceeds-scheduler-slots",
            "link/per-link-budget-exceeds-tick-period",
            "timer/slot-overflow",
            "view/parameterized-view-subscribed",
            "view/readable-mismatch",
        ],
    },
    // `formal::error`.
    Family {
        section: "5.4 Formal",
        codes: &["formal/"],
    },
];

impl Family {
    /// Whether an error of the family raises `code`.
    fn holds(&self, code: &DiagnosticCode) -> bool {
        self.codes.iter().any(|of| {
            if of.ends_with('/') {
                code.as_str().starts_with(of)
            } else {
                code.as_str() == *of
            }
        })
    }

    /// The codes of the closed list an error of the family raises.
    pub(crate) fn raises(&self) -> BTreeSet<&'static str> {
        ALL_DIAGNOSTIC_CODES
            .iter()
            .filter(|code| self.holds(code))
            .map(DiagnosticCode::as_str)
            .collect()
    }
}

/// Whether the error that raises `code` stands above `forge::diagnostic`.
pub(crate) fn raised_above(code: &DiagnosticCode) -> bool {
    RAISED_ABOVE.iter().any(|family| family.holds(code))
}

/// Who the records of these tests are written by: 64 hex digits, as a
/// digest of sources is, and the digest of nothing. A record must name the
/// writer it was handed, which the generator's own digest would not show.
pub(crate) const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// Extract the single diagnostic from any `ToDiagnostics`. Panics
/// if the error produced zero or multiple records — tests that
/// target multi-record paths (XSD) call `.to_diagnostics()`
/// directly instead.
pub(crate) fn single(err: &impl ToDiagnostics) -> Diagnostic {
    let mut v = err.to_diagnostics();
    assert_eq!(v.len(), 1, "expected single diagnostic, got {}", v.len());
    v.pop().unwrap()
}

/// The wire line of the one record `err` makes, written by [`WRITER`].
pub(crate) fn written(err: &impl ToDiagnostics) -> String {
    line_of(&single(err))
}

/// The wire line of `diagnostic`, written by [`WRITER`].
pub(crate) fn line_of(diagnostic: &Diagnostic) -> String {
    serde_json::to_string(&diagnostic.written_by(WRITER)).expect("a record serializes")
}

/// Assert the generator stamp is present, correct and where the wire has
/// it, and return the line without it.
///
/// The goldens pin the wire *shape* of each record. The generator
/// stamp names the whole generator: its value changes with every edit
/// to any generator source, so a golden that spelled it would have to
/// be rewritten by nearly every change — and a golden table rewritten
/// that often stops being read.
///
/// Removing it here rather than dropping the field from golden
/// coverage keeps the assertion strictly stronger than a byte match
/// would have been: every entry in the table is checked for the
/// stamp *and* for its exact value, against a value no golden could
/// have written down. The place is held too, between `id` and `code`:
/// cut out of the line wherever it stood, a stamp that had moved would
/// leave the golden bytes behind it, and the wire's order is part of
/// what the goldens pin.
pub(crate) fn without_generator_stamp(line: &str) -> String {
    let stamp = format!(",\"generator\":\"{WRITER}\"");
    let (before, after) = line
        .split_once(&stamp)
        .unwrap_or_else(|| panic!("every diagnostic record must carry {stamp}: {line}"));
    assert!(
        before.starts_with("{\"v\":1,\"id\":\"") && after.starts_with(",\"code\":\""),
        "the stamp stands after `id` and before `code`: {line}"
    );
    format!("{before}{after}")
}

/// Bucket for the non-overlap rule. Distinct from the `Fix?` column
/// in the contract's code catalog — the classes track invariant
/// shape, not which fix variant is used.
#[derive(Debug, PartialEq)]
pub(crate) enum NonOverlapClass {
    /// Emits `fix` as `ReplaceOneOf` / `AddOneOf`. `expected` must
    /// be absent; the candidate list rides `fix` alone.
    FixCarriesCandidates,
    /// Emits `expected` as non-repair metadata (parser expectation,
    /// cardinality). `fix` must be absent; the producer cannot name
    /// a structured repair.
    ExpectedIsMetadata,
    /// Either emits a deterministic fix (`AddAttribute`, `ReplaceWith`,
    /// …) or no fix at all. Either way, `expected` must be absent —
    /// non-overlap still applies, but neither field carries
    /// candidate lists.
    NeutralOrDeterministic,
}

pub(crate) fn non_overlap_class(code: DiagnosticCode) -> NonOverlapClass {
    use DiagnosticCode::*;
    use NonOverlapClass::*;
    // Exhaustive match — adding a new DiagnosticCode fails the
    // build until it is placed into one of the three buckets.
    match code {
        // ── Fix carries a closed candidate / attr list ─────
        ValidationInvalidAttribute
        | ValidationUnexpectedChildElement
        | ValidationUnknownSceAttribute
        // The value space's own variants are the closed set the
        // acknowledgement should have drawn from. Its two siblings
        // are NOT here: both repair by removal, which is why they
        // are separate codes at all.
        | ValidationDefaultCoversUnknownVariant
        | ValidationInvalidReference
        | ValidationRequireEither
        | ValidationUnsupportedKind
        | ValidationKindNotInlineEligible
        | ValidationInvalidDirection
        | LinkLinkClassUnknown
        | LinkClassUnsupportedOnTarget
        | LinkPoolRefNotDeclared
        | LinkFramerRefNotDeclared
        | MemPoolSectionConflict
        | MeshDeployStagePoolNotDeclared
        | MeshDeployStagePoolWrongKind
        | PoolSampleTakeWithoutStagePool
        | ScxmlOnSampleLinkNotDeclared
        | ScxmlOnSampleLinkWrongKind
        // Listener-role — `<sce:session-role kind="X"/>`
        // unknown-kind diagnostic rides `Fix::ReplaceOneOf` with
        // the v1 vocabulary (currently `["accept-side"]`). Future
        // kind variants extend the candidate list in lockstep
        // without changing the non-overlap bucket.
        | ScxmlUnknownSessionRoleKind
        // `datamodel="X"` for an X SCE cannot honor: the same shape
        // as the session-role kind above — an enumerated attribute
        // whose legal values are a closed set, so the fix is
        // `Fix::ReplaceOneOf` over that set. `xpath` and a typo take
        // the same repair even though they differ in why.
        | ScxmlUnsupportedDatamodel
        // A standard method name this datamodel does not implement.
        // What it *does* implement is a closed set — the emitter's
        // dispatch table, or the member list of a namespace this
        // repository installs — so the candidates ride `fix` and
        // `expected` stays absent, exactly as the unsupported
        // `datamodel` value above.
        | ExpressionUnsupportedBuiltin
        // A name nothing declares. The candidate set is open in
        // principle — any name could be declared — but what rides
        // `fix` is the closed part of it: the declarations already in
        // this document that are one or two edits away. Same bucket
        // for the same reason, and empty candidates become no `fix`
        // rather than an empty choice.
        | ExpressionUnknownIdentifier
        // The imported enum's declared variants — a closed set, which
        // is this bucket's definition, and `expected` stays absent.
        | ExpressionUnknownEnumVariant
        // The values of a strict enum's variants, for the same reason.
        | ValidationEnumValueNotDeclared
        // A closed record's declared members, for the same reason.
        | ExpressionUnknownMember
        | MeshDeployUnsupportedVersion
        // The machines of the child's device, and the ids of the
        // parent's `<invoke>` sites: each a closed set the deploy names
        // one of.
        | MeshDeployChildUnknownParent
        | MeshDeployChildUnknownInvoke
        // The values a machine's document declares that its `config:`
        // does not give yet: a closed set the unknown key names one of.
        | MeshDeployConfigUnknown
            // The places of a machine's document whose storage its deployment
            // does not name yet, or the one storage its platform keeps.
            | MeshDeployStorageInvalid
        | MeshTopologyMachineNotFound
        | MeshTopologySubscriptionSourceUnbound
        | MeshCodegenUnsupportedLanguage
        | MeshCodegenUnsupportedTransport
        | CliUnknownLanguage
        | CliInvalidFormatOption
        // `<sce:extern>` whitelist rejection: 2 of the 4 codes
        // ride `Fix::ReplaceOneOf` (NotInWhitelist closest names,
        // OrderingUnspecified suffix-bearing completions).
        // SignatureMismatch and AbiMismatch sit in
        // NeutralOrDeterministic below — the registry names one
        // value for each, carried by `Fix::ReplaceWith`.
        | ExternSymbolNotInWhitelist
        | ExternOrderingUnspecified
        // Both offer a closed set — the powers of two a D-cache line
        // can be, the languages a CLI accepts — and were filed as
        // neutral until every golden was held to its bucket.
        | MemDcacheLineSizeNotPowerOfTwo
        | CliUnsupportedLanguage
        // The script-engine languages there are, and the ones this
        // backend can emit for — each a closed set.
        | CliUnknownScriptEngine
        | CliUnsupportedScriptEngine
        // C5 cache-policy on no-dcache core: closed candidate
        // list = `["none"]` (the only legal policy on a core
        // without D-cache). `Fix::ReplaceOneOf` carries the
        // single repair axis; the other 5 C5 codes have
        // multi-axis or codegen-invariant repairs (Fix::None)
        // and sit in NeutralOrDeterministic below.
        | MemCachePolicyUnsupportedOnNoDcacheCore
        // Worker cross-resolution: link-rx ref-unknown rides
        // `Fix::ReplaceOneOf` with sorted alias lists from
        // `parsed.imports` filtered to kind=link. Precedent:
        // `LinkClassUnsupportedOnTarget` carries closed candidates
        // the same way. (Outbox cross-resolution against statechart
        // / worker docs rides
        // the SCXML-side `compile_scxml_with_imports` orchestrator
        // that builds the cross-doc registry the validator
        // consumes — see `WorkerOutboxRefUnknown` +
        // `WorkerOutboxTargetWrongKind` below.)
        | WorkerLinkRxRefUnknown
        // The inbox ref resolves against the queue-kind imports, the
        // same closed set shape as the link-rx ref above.
        | WorkerInboxRefUnknown
        // ── Worker outbox cross-resolution ──
        //   Two of the three outbox axes carry a closed candidate
        //   list (sorted statechart + worker `.inbox` set);
        //   suffix-invalid is deterministic (`{owner}.inbox` is the
        //   unique repair) and rides `NeutralOrDeterministic`
        //   below.
        | WorkerOutboxRefUnknown
        | WorkerOutboxTargetWrongKind
        // ── Bounded-collection cross-doc resolution ──
        //   Three of the four cross-doc codes carry a closed candidate
        //   list (sorted codec + procedure name union for element-
        //   type-not-a-kind; sorted field-name list for index-by-
        //   field-missing; sorted integer and enumeration field names
        //   for ordering-sorted-index-not-orderable). The fourth
        //   (multi-writer-without-atomics) has no useful closed set
        //   across the C4 baseline's atomic family and rides
        //   `NeutralOrDeterministic` below.
        | CollectionElementTypeNotAKind
        | CollectionIndexByFieldMissing
        | CollectionOrderingSortedIndexNotOrderable
        // Bounded-collection deploy-time capacity resolution: sorted set of
        // declared limit names under `machines.<machine>.limits:`
        // rides `Fix::ReplaceOneOf`. Mirrors the
        // `BufferPoolSectionConflict` precedent for sorted-
        // declared-name candidate sets.
        | CollectionCapacityUnresolved
        // Queue deploy-time capacity and participants: the same sorted
        // declared-limit candidate set, on the queue's own code.
        | QueueDeployLimitUnresolved
        // Queue cross-document resolution: the sorted codec + procedure
        // names for the element type.
        | QueueElementTypeNotAKind
        // Broadcast-log cross-document resolution (ADR 0062): the sorted
        // codec + procedure names for the element type.
        | BroadcastLogElementTypeNotAKind
        // Broadcast-log deploy-time retention: the same sorted
        // declared-limit candidate set as the queue's, on the log's own
        // code.
        | BroadcastLogDeployLimitUnresolved
        // C7-lowering algorithm-over-BC dispatch (RFC §synth-5-A
        // + §synth-5-L). Two of the six
        // codes carry a closed candidate set:
        //   - `algorithm/call-target-unknown`: sorted alias roster
        //     from the algorithm doc's `<sce:import>` list.
        //   - `algorithm/call-target-method-unknown`: the import's
        //     public-method roster per kind (BC = closed
        //     `{find_by_index, get, get_by_slot, len, capacity}`;
        //     algorithm = the imported algorithm name itself).
        // The other four sit in NeutralOrDeterministic below.
        | AlgorithmCallTargetUnknown
        | AlgorithmCallTargetMethodUnknown
        // §synth-5-K `links:` block cross-doc + driver-unknown
        // (RFC §synth-5-K). All three
        // ride `Fix::ReplaceOneOf`:
        //   - `deploy/link-driver-unknown`: closed candidate set =
        //     known-driver baseline + forge link-doc names (sorted).
        //   - `deploy/link-not-declared-in-deploy`: closed candidate
        //     set = deploy-side link-name set on the same machine.
        //   - `deploy/link-not-declared-in-forge`: closed candidate
        //     set = forge-side link-name set (across the build).
        // The other 6 `links:` block codes have multi-axis or
        // author-domain repairs and sit in NeutralOrDeterministic
        // below.
        | MeshDeployLinkDriverUnknown
        | MeshDeployLinkNotDeclaredInDeploy
        | MeshDeployLinkNotDeclaredInForge
        // `deploy/link-listener-not-declared`: closed candidate set = the
        // listeners the link's document names. A link that names none
        // offers no candidate and the record carries no fix.
        | MeshDeployLinkListenerNotDeclared
        // C11-WebSocket follow-up sibling — driver↔class
        // cross-validator. `Fix::ReplaceOneOf` 1-element
        // candidate set = the driver name whose KNOWN_DRIVERS
        // class matches the declared forge `<sce:link-class>`.
        // Single-axis deploy-side repair; the parallel forge-
        // side class swap is named in prose but stays out of
        // the structured Fix per non-overlap invariant.
        | MeshDeployLinkDriverClassMismatch
        // deploy/stage-copy-policy-unknown — closed set
        // {warn, error, forbid} (RFC §synth-5-K
        // verbatim, single source of truth at
        // `StageCopyPolicy::ALL`). FixCarriesCandidates over the
        // three values.
        | MeshDeployStageCopyPolicyUnknown
        // mesh/deploy-unknown-binding-field — closed set = the
        // transport's legal binding keys, ordered closest-first so
        // `candidates[0]` is the likely intent behind a typo.
        | MeshDeployUnknownBindingField
        // deploy/stateless-accept-extern-not-
        // whitelisted (RFC §synth-5-K). Closed set =
        // sorted union of §synth-5-I baseline intrinsics names + any
        // target-plugin-loaded symbol names; Fix::ReplaceOneOf
        // carries the union so authors get a single canonical
        // candidate list independent of which registry the
        // symbol originated in.
        | MeshDeployStatelessAcceptExternNotWhitelisted
        // ── §synth-5-O symbol collision dual-location report.
        //    The two `<file>:<line>` strings ride `Fix::ReplaceOneOf`
        //    as the closed candidate set; the consumer / author picks
        //    which site to rename to break the clash. Two-element
        //    closed set is the smallest legal FixCarriesCandidates
        //    case but the choice surface (which of two sites to
        //    rename) is real, not a degenerate dropdown.
        | TraceabilityStateIdCollision
        // ── RFC variant-default-overlay — closed set =
        //    the codec's declared `<sce:arm value=...>` values
        //    (sorted, hex-formatted). Author replaces their
        //    overlay entry with one of these or removes the
        //    entry. Degenerate empty-set case (codec has no
        //    variant) drops `fix` to `None` per-instance; the
        //    code-level class stays FixCarriesCandidates since
        //    the dominant case carries the closed set.
        | CodecVariantDefaultOverlayArmNotDeclared
        // ── Parent-tag dispatch — parent's own carrier or flag
        //    names form the closed-set candidate list for the
        //    dotted reference repair (carrier-missing case lists
        //    parent fields; flag-missing-on-carrier case lists
        //    flags on the resolved carrier).
        | CodecVariantDispatchFlagNotResolved
        // ── Flag inversion — `flag-bind-input-not-declared`
        //    carries the leaf-side declared input names as a
        //    closed-set candidate list for typo repair.
        //    `flag-input-unbound` rides `Fix::AddAttribute` with the
        //    canonical `<sce:flag-bind input="X" source="..."/>`
        //    repair shape, also closed-form (deterministic), but
        //    `AddAttribute` is not a candidate-list fix and thus
        //    routes to NeutralOrDeterministic below.
        | CodecFlagBindInputNotDeclared
        // NL→IR Mapping Roadmap Item 2 — cross-kind field-not-found
        // carries the imported kind's full member surface as a
        // sorted closed-set `Fix::ReplaceOneOf`. Type-mismatch and
        // circular-dependency siblings ride NeutralOrDeterministic
        // (deterministic repair = author edits a single declared
        // type / removes a cyclic import; no closed candidate set).
        | ValidationCrossKindFieldNotFound
        // NL→IR Mapping Roadmap Item C1 Path A (DL-4' send-side) —
        // the send-side payload field-unknown mirror of cross-kind
        // field-not-found. Carries the EventSchema's declared
        // field set as the same closed-form `Fix::ReplaceOneOf`
        // candidate list so `did_you_mean`-style typo repair
        // surfaces identically on `<send>/<param>` and on
        // `_event.data.<field>` use sites.
        | ValidationEventPayloadFieldUnknown
        // Buffer-pool slot-table layout — both carry the two
        // legal roundings as a closed candidate set, and which one is
        // right is the author's call: rounding down keeps the SRAM
        // budget, rounding up keeps the boundary or the payload
        // capacity. Naming one in prose would be picking for them.
        | MemAlignmentNotPowerOfTwo
        | MemSlotSizeNotAlignmentMultiple => FixCarriesCandidates,

        // ── `expected` carries non-repair metadata ────────
        // `algorithm/append-type-mismatch`: `expected` is the fixed
        // accepted RHS type set ("uint8 or bytes or string"); the narrowing
        // repair is author-domain, no structured `Fix`.
        // `expression/namespace-not-callable`: `expected` is the
        // namespace's callable members. A repair means choosing one
        // *and* the arguments it takes, which is the author's
        // decision, so the set documents the position rather than
        // proposing an edit.
        ExpressionParseMismatch
        | ExpressionNamespaceNotCallable
        // `expression/namespace-not-a-value`: the same, one position
        // over. There is no edit to propose — the name has to become
        // a member reach, and which member is the document's meaning.
        | ExpressionNamespaceNotAValue
        | MeshExternalAmbiguousEventGroup
        // NL→IR Mapping Roadmap Item 7 — `expected` is the compact
        // URI production `doc_id[@rev][#section[:page]]`, which
        // says what the position accepts and proposes nothing: the
        // only value that would repair the record is the document
        // this node actually came from, and SCE never reads spec
        // documents (RFC §4.3), so it cannot offer a candidate.
        | ValidationProvenanceMalformed
        // The identifier-grammar codes: `expected` is the production
        // the position is held to (`xs:ID`, `event descriptor`,
        // `code identifier`). No candidate set exists — a name is the
        // author's word for the thing, and inventing one would put
        // SCE's spelling into their document — so `fix` is absent
        // and the grammar rides `expected` as metadata.
        | ValidationMalformedIdentifier
        | ValidationEventNameGrammar
        | ValidationMalformedCodeIdentifier
        | ValidationReservedCodeIdentifier
        // The rule a legal value satisfies — "positive integer" —
        // describes the position and names no replacement, which is
        // exactly why it left `invalid-attribute`'s candidate list.
        | ValidationAttributeRuleViolated
        // The attributes an element takes one of describe the position;
        // which one the author meant is theirs to say, so none is
        // proposed as the edit.
        | ValidationExactlyOneAttribute
            // The fields a `<send>` of a typed event gives: which value each
            // of them takes is the author's to say.
            | ValidationEventPayloadFieldMissing
        // The same of a link's entry: `bind` and `listeners` are the two it
        // writes one of, and which the link needs is its document's to say.
        | MeshDeployLinkEndpointNotExactlyOne
        // The type a `<send>` operand may have is a rule, not a value
        // to put there: which expression is meant is the author's.
        | ValidationSendOperandType
        // The `<sce:flag-bind>` the import lacks is a child element,
        // which no `Fix` variant adds; it rides `expected` as what the
        // position requires. It used to ride `Fix::AddAttribute` with
        // the element's text as the attribute name.
        | CodecFlagInputUnbound
        // ⚠ The codes below were filed as NeutralOrDeterministic while
        // every one of them emits a bound, a threshold or a required
        // shape in `expected` and proposes no fix — exactly this
        // bucket. Nothing held a record to its bucket until
        // `every_golden_obeys_its_non_overlap_class` (2026-09-21).
        // Their repairs are author judgment (raise a limit, reorder,
        // rebalance), which is why none carries a fix.
        | XmlWrongRootElement
        | ValidationCrossKindTypeMismatch
        | ValidationEnumVariantValueOverflowsUnderlying
        | ValidationBytesComparisonNotEquality
        | ScxmlNullDatamodelForbidsConstruct
        | ScxmlStaticDatamodelRule
        // The values a `<log>` takes ride `expected`; which field of the
        // value, or its length, the author meant to log is theirs.
        | ScxmlStaticLogUnloggableValue
        // The rule a declared transition function holds the construct to
        // rides `expected`; removing the construct or withdrawing the
        // declaration is the author's choice, so no fix.
        | ScxmlTransitionFunctionRule
        | TimerPeriodBelowTickRate
        | TimerSlotOverflow
        | MemReassemblySlotSizeBelowDeclaredMtu
        | ReassemblyMaxFragmentsInsufficientForMtu
        | ReassemblyExpectedFragmentationRateHigh
        | ReassemblyStageCopyWcetExceedsSlotBudget
        | PoolStageCopyPolicyError
        | CodecVariantArmMidMismatch
        | CodecVariantArmInnerMidUndeclared
        | CodecVariantDispatchArmTagUnmatched
        | CodecConstraintOnDerivedElement
        | CodecPredicateOperandWidth
        | CodecVariantRefuseUnreachable
        | CodecVariantDefaultUnreachable
        | CodecRepeatUntilUnmatchedElement
        | CodecRepeatUntilUnmatchedAmbiguous
        | CodecChainAdmissionIncomplete
        | CodecChainKnownIdDuplicate
        | CodecChainMandatoryFlagNotCarrierBit
        | CodecChainKnownIdOutsideIdentity
        | CodecVariantDispatchBitWidthMismatch
        | CodecVariantDispatchArmsNotDistinguishableWithoutDefault
        | CodecVariantDispatchCarrierAfterEmbed
        | CodecFlagBindWidthMismatch
        | CodecFlagBindCarrierAfterEmbed
        | LinkConcurrentCountExceedsSchedulerSlots
        | LinkPerLinkBudgetExceedsTickPeriod
        | MeshPartitionWire21CustomTcpUnimplemented
        | MeshDeploySchedulerIncompatibleWithWorkerCount
        | MeshDeployLinkMtuBelowDriverFloor
        | MeshDeployLinkExpectedP99ExceedsMtu
        | MeshDeployLinkBurstAbsorptionInsufficient
        | MeshDeployLinkRxDispatchWorkerTickOnHighBurst
        | MeshDeployStatelessAcceptKeyRotationShorterThanLifetime
        | MeshDeploySessionArmingQuotaVsPeerTableInvariantViolated
        | MeshEventSchemaMismatch
        // `expression/type-mismatch`: `expected` is the declared type of
        // the place the value flows into; `expression/argument-count-
        // mismatch`: the number of arguments the callee takes;
        // `expression/literal-out-of-range`: the type the literal takes.
        // None proposes an edit — which value, or which argument, is the
        // author's.
        | ExpressionTypeMismatch
        | ExpressionArgumentCountMismatch
        | ExpressionLiteralOutOfRange
        // `expression/decimal-rounding-undeclared`: the operation that rounds;
        // its scale and its mode are the author's, so no fix.
        | ExpressionDecimalRoundingUndeclared
        // `expression/regexp-too-large`: the bound the automaton passed,
        // which `--limit` moves; no fix.
        | ExpressionRegexpTooLarge
        | AlgorithmAppendTypeMismatch
        // `queue/progress-unreachable`: `expected` is the strongest
        // progress the selected algorithm gives; `queue/storage-runtime-
        // missing`: the storage modes the language's runtime has.
        // Declaring the first is one repair among several (the other is
        // to change the cardinality or the storage), and the second is
        // a list to choose from, so neither is a `Fix`.
        | QueueProgressUnreachable
        // `worker/inbox-queue-not-single-consumer`: `expected` is the
        // cardinality a worker's inbox needs (`one`), `actual` the one the
        // queue declares. The repair is a choice between the queue
        // document and the worker, so it is not a `Fix`.
        | WorkerInboxQueueNotSingleConsumer
        | QueueProgressUnreachableOnBackend
        | QueueAtomicWidthUnstated
        | QueueNoAtomicsAcrossCores
        | QueueAtomicWidthContradictsTarget
        | QueueTargetAtomicsUnknown
        | QueueWrapBoundUnstated
        | QueueWrapBoundBelowDeployMinimum
        | QueueProgressInsufficientForIsr
        | QueueSegmentedNeedsAlloc
        | QueueStorageRuntimeMissing
        // `broadcast-log/progress-unreachable` and
        // `.../progress-unreachable-on-backend`: `expected` is the
        // strongest progress the selection row or the backend gives, as
        // for the queue's two; `.../wrap-bound-unstated` and
        // `.../wrap-bound-below-deploy-minimum`: `expected` is the log's
        // wrap bound, as for the queue's two. Each repair is a choice, so
        // none is a `Fix`.
        | BroadcastLogProgressUnreachable
        | BroadcastLogProgressUnreachableOnBackend
        | BroadcastLogWrapBoundUnstated
        | BroadcastLogWrapBoundBelowDeployMinimum
        // `deploy/scheduler-session-runtime-not-applicable`: `expected` is
        // the one scheduler kind the block applies to (`tokio`). Dropping
        // the block is the other repair, so it is not a `Fix`.
        | MeshDeploySchedulerSessionRuntimeNotApplicable
        // `validation/lower-count-past-bound`: `expected` is the rule the
        // range breaks (a lower count is at most its bound). Lowering the
        // count and raising the bound are both repairs, so neither is a
        // `Fix` (docs/adr/0086, section 15.13).
        | ValidationLowerCountPastBound
        // `type-param/class-not-held`: `expected` is the rule's condition,
        // the classes any one of which entails it, as `type-mismatch`'s is
        // the declared type of a place. Declaring a class and changing the
        // use are both repairs, so neither is a `Fix` (docs/adr/0166, D4).
        | TypeParamClassNotHeld
        // docs/adr/0192, D2: `expected` is the bound of the place a value
        // is held to, as `expression/type-mismatch`'s is the declared type
        // of a place. Which of the two expressions to rewrite is the
        // author's, so it is not a `Fix`.
        | BoundExprNotComparable
        // `validation/seam-type-unbounded`: `expected` is the types a seam
        // takes, as `expression/type-mismatch`'s is the declared type of a
        // place; several are patterns (`enum:<alias>`, `bytes[N]`) and no
        // literal to put in place of `actual`. Which type the value is
        // meant to be is the author's, so it is not a `Fix`
        // (docs/adr/0170, D1).
        | ValidationSeamTypeUnbounded
        // docs/adr/0165, D1 to D3 and D6: `expected` is the type an end of
        // an arc, the roots or a result must have, or the least bound a
        // result holds, as `expression/type-mismatch`'s is the declared
        // type of a place. Rewriting the expression and changing the
        // declaration are both repairs, so neither is a `Fix`.
        | GraphEndpointTypeMismatch
        | GraphRootsTypeMismatch
        | GraphResultTypeMismatch
        | GraphResultBoundBelowNodes => ExpectedIsMetadata,

        // ── Deterministic fix or no fix; expected=None ────
        XmlParse
        | XmlTooDeep
        // docs/adr/0109, D11: which step accounts for a name is the
        // author's to choose, so none carries a fix or an `expected`.
        | ValidationMigrationNotTotal
        | ValidationMigrationTypeChange
        | ValidationMigrationShapeUnreadable
        | ValidationMigrationChainBroken
        // docs/adr/0111, D3: which kind a scope should name is the
        // author's to choose.
        | ValidationHostHandleScope
        // docs/adr/0111, D3: which kind a handle is of, and which variable
        // an end names, are the author's to choose.
        | ValidationHostHandleType
        // docs/adr/0111, D1: which link a dial names, and how it is
        // written, are the author's to choose.
        | ValidationLinkDialInvoke
        // docs/adr/0111, D1: which type an event typed twice keeps is the
        // author's to choose.
        | ValidationLinkRowTypedTwice
        // docs/adr/0111, D1: which transition takes a link's open is the
        // author's to choose.
        | ValidationLinkOpenedUntaken
        | AlgorithmUndeclaredIntegerFailure
        | AlgorithmAppendPastCapacity
        | AlgorithmValuePastBound
        | AlgorithmRequireWithoutMayFail
        | AlgorithmCodecCallWithoutMayFail
        | AlgorithmInoutOnMayFail
        | AlgorithmStatementAfterElse
        | AlgorithmParamUnbounded
        | AlgorithmWhileUnbounded
        | ObligationCostOverBudget
        | ObligationExemptionWithoutReason
        | ObligationExemptionMatchesNothing
        | ObligationExemptionNotExemptible
        | ObligationBudgetOverUnboundedCost
        | ObligationStateUnbounded
        | CodecUndeclaredEncodeRefusal
        | CodecEncodeMayFailWithoutRefusal
        | CodecCapacityInvalid
        | CodecListCannotMove
        | GrammarEmptyToken
        | GrammarUnboundToken
        | GrammarNotLl1
        | GrammarRecursiveRule
        | GrammarTerminalsOverlap
        | GrammarScanTableTooLarge
        | GrammarTokensMerge
        | GrammarCanonicalSpellingNotRead
        | GrammarReadValueNotPrintable
        | GrammarScannerTooLarge
        | GrammarConversionMismatch
        | GrammarBindingMismatch
        | XmlSchemaValidation
        | XmlFileNotFound
        | XmlXIncludeMissingHref
        | XmlXIncludeNotFound
        | XmlXIncludeReadError
        | XmlXIncludeCycle
        | XmlXIncludeTooDeep
        | XmlXIncludeMalformed
        | XmlXIncludeUnsupported
        | XmlTemplateNotFound
        | XmlTemplateReadError
        | XmlTemplateMalformed
        | XmlTemplateMissingAttribute
        | XmlTemplateMissingParam
        | XmlTemplateUnknownParam
        | XmlTemplateCycle
        | XmlTemplateTooDeep
        | XmlPreprocessorNotRun
        | ValidationMissingElement
        | ValidationMissingAttribute
        | ValidationDuplicateId
        | ValidationDuplicateContextObject
        | ValidationReservedContextId
        | ValidationEmptyCollection
        | ValidationCountMismatch
        | ValidationIncompatibleAttributes
        | ValidationMissingContext
        | ValidationNumericParse
        | ValidationEmptyValue
        | ValidationSingletonViolation
        | ValidationWrongPipeline
        | ValidationDynamicFeatures
        | ValidationNativeActionPlacement
        | ValidationTypedInvokeSchema
        | ValidationTypedInvokeRequest
        | ValidationSecretRequestFieldUnmarked
        | ValidationLiftLocation
        | ValidationLiftText
        | ValidationLiftPathBound
        | ValidationPrintLocation
        | ValidationPrintRefusal
        | ValidationLowerCountMisplaced
        // One move, to the one element a reader asked for the name
        // under: deterministic, and `expected` stays absent.
        | ValidationMisplacedElement
        // The repair is the host's binding, which no edit of the
        // expression names: no fix, and no `expected`.
        | ExpressionInlineKindNotAValue
        | ValidationModelAnswerSchema
        | ValidationNativeActionArgument
        | ValidationNativeActionRelease
        | ValidationNativeActionSignatureConflict
        | ValidationTextTemplateHole
        | ValidationTextTemplateFence
        | ValidationRenderHoles
        | ValidationRenderBound
        | ValidationUnionCases
        | ValidationUnionTagCollision
        | ValidationMapKeyType
        | ValidationMapInWirePosition
        | ValidationMapOrderComparison
        | ValidationBlobReference
        | ValidationDeploymentValueAssigned
        | ValidationInputAssigned
        | ValidationInputInitialized
        | ValidationInputType
        | ValidationInputRange
        | ValidationInputUnread
        | ValidationOpenValueAssigned
        | ValidationOpenBoundMisplaced
        | ValidationOpenBoundUnproved
        | ValidationJournalValueAssigned
        | ValidationPrincipalRecord
        | ValidationQuoteRefused
        | ValidationAuditEntrySchema
        | ValidationPayloadRecordSchema
        | ValidationJournalReadSchema
        | ValidationEncodedSizeOverflow
        | TestProfileDatamodel
        | TestProfileMatcherType
        | TestProfileLiteral
        | TestProfileTemplateParameter
        | TestProfileTemplateFloat
        | TestProfileDuration
        | TestProfilePortConnection
        | TestProfileRecordFields
        | TestProfileMessageEventName
        | TestProfilePortLists
        | TestProfilePtcInvocation
        | TestProfileModuleParameter
        | TestProfileNativeCode
        | TestProfileScriptEngine
        | TestProfileComponentConstruct
        | TestProfileMessageRead
        | TestProfileCodecBinding
        | TestProfileSend
        | TestProfileInvoke
        | TestProfileBranch
        | TestProfileDoneBranch
        | TestProfileModuleParameterWritten
        | TestProfilePortDirection
        | TestProfileSpecificTemplate
        | TestProfileExportName
        | TestProfileTraceText
        | TestProfileTraceTestCase
        | TestProfileTracePort
        | TestProfileTraceType
        | TestProfileTraceValue
        | TestProfileTraceOctets
        | TestProfileOctetsMessage
        | TestProfileMapParameter
        | TestProfileHostOperation
        | TestProfileUnboundedMacrostep
        | ValidationMeshRpcReservedParam
        | ValidationMeshRpcMissingTarget
        | ValidationMeshRpcDuplicateTarget
        | ValidationRemovedAttribute
        | ValidationSceAttributeUnread
        // The rewrite is one deterministic edit of the document
        // (`Fix::RewriteCodecFormat`), so `expected` is absent.
        | ValidationCodecFormatSuperseded
        // The same of one declaration (`Fix::MoveBoundIntoType`).
        | ValidationBoundAttributeSuperseded
        | ValidationUnknownScxmlAttribute
        | ValidationBytesMaxSizeViolation
        | MemPoolTooLarge
        | MemInterPoolPaddingNotEmitted
        // C5 cache-maintenance + author-guard + codegen-invariant
        // (5 codes; the 6th — MemCachePolicyUnsupportedOnNoDcacheCore
        // — sits in FixCarriesCandidates above with `["none"]`):
        //   - alignment / slot-size: multi-axis author repair
        //     (raise alignment OR shrink slot OR adjust deploy
        //     dcache_line_size); the `MemPoolTooLarge` precedent
        //     argues `Fix::None`
        //   - cache-maintenance-misplaced: author removes the
        //     `<sce:extern>`; no closed candidate set
        //   - speculative-prefetch-flag-missing: author sets the
        //     deploy.yaml field per SoC datasheet; the message
        //     prose names both M7+/M3 axes
        //   - cache-pre-arm-invalidate-missing-on-speculative-core:
        //     codegen-invariant violation, no author repair
        | MemCacheLineAlignment
        | PoolCacheMaintenanceMisplaced
        | PoolSpeculativePrefetchFlagMissing
        | PoolCachePreArmInvalidateMissingOnSpeculativeCore
        | PoolSampleTypestateAttributesDisabled
        | PoolSampleCallbackSignatureNonBorrow
        // Worker kind shared-state encapsulation (RFC §synth-5-D):
        // author repair is "remove the offending
        // `<sce:import>` or refactor body XML to inbox-only access".
        // No closed candidate set — the foreign-namespace path is
        // arbitrary, so `fix: None` ⇒ NeutralOrDeterministic.
        | WorkerSharedMutableState
        // The inline `depth` / `ordering` of an inbox are removed: the
        // repair is a removal of exactly those attributes
        // (`Fix::RemoveFields`), deterministic, so `expected` is absent
        // and the queue document that replaces them rides the message.
        | WorkerInboxInlineRemoved
        // The `link-field` of an intrusive queue is removed (ADR 0088):
        // the repair is a removal of exactly that attribute
        // (`Fix::RemoveFields`), deterministic, so `expected` is absent.
        | QueueIntrusiveLinkFieldRemoved
        // Worker scheduler-capacity forge-side anchor
        // (RFC §synth-5-D). Author repair is either adding the
        // worker to `deploy.machines.<m>.workers` or removing the
        // Worker doc; no closed candidate list.
        | WorkerSchedulerUnsupported
        // Worker outbox suffix-invalid axis: spec
        // §synth-5-D fix the recipient queue name
        // to `inbox`, so the repair is deterministic
        // (`{owner}.inbox`) and rides `Fix::ReplaceWith`. The other
        // two outbox axes (unknown / wrong-kind) carry a closed
        // candidate set and live in FixCarriesCandidates above.
        | WorkerOutboxTargetSuffixInvalid
        // Bounded-collection parse-time structure validators
        // (RFC §synth-5-L). Neither carries a closed
        // candidate set:
        // - `ordering-sorted-requires-index-by`: the repair is to
        //   author an `<sce:index-by>` element naming a field of
        //   the element-type struct, but the field name is author-
        //   domain knowledge → no enumeration possible.
        // - `overflow-policy-oldest-wins-requires-ordering-insertion`:
        //   the repair is deterministic (`<sce:ordering>insertion`)
        //   so it could ride `Fix::ReplaceWith`, but per spec the
        //   author could also keep `ordering=sorted-by` and change
        //   the policy — two equally valid repair paths means no
        //   single canonical candidate → NeutralOrDeterministic.
        | CollectionOrderingSortedRequiresIndexBy
        | CollectionOverflowPolicyOldestWinsRequiresOrderingInsertion
        // Fragment-reassembly variant parse-time structure
        // validators (RFC §synth-5-M). Neither carries a
        // closed candidate set:
        // - `mem/reassembly-pool-variant-missing-max-fragments`: the
        //   repair is to add `<sce:max-fragments-per-message>N</sce:max-fragments-per-message>`
        //   but the concrete N is author-domain knowledge (depends
        //   on the wire framer's per-message maximum and the worst-
        //   case message size); no enumeration possible.
        // - `mem/reassembly-pool-variant-missing-timeout`: similar —
        //   the repair is to add `<sce:reassembly-timeout-ms>N</sce:reassembly-timeout-ms>`
        //   with N derived from link latency budget and acceptable
        //   hold time; author-domain knowledge.
        | MemReassemblyPoolVariantMissingMaxFragments
        | MemReassemblyPoolVariantMissingTimeout
        // Fragment-reassembly cross-doc validators
        // (RFC §synth-5-M). All
        // six ride NeutralOrDeterministic. Every code has multi-axis
        // repair (raise slot_size / lower expected_p99 / change
        // max-fragments-per-message / lower mtu_bytes / change
        // trust_class / raise worker_slot_budget_us); author picks
        // the appropriate axis based on the deployment's hot path.
        // `reassembly/untrusted-link-binding` could conceptually ride
        // `Fix::ReplaceWith` "established_session" (single-element
        // closed set), but the second repair "remove the pool
        // binding entirely" is equally valid per §synth-5-M,
        // so the two-path repair shape lives in
        // NeutralOrDeterministic alongside its siblings.
        | ReassemblyUntrustedLinkBinding
        | ReassemblyTrustClassMissingOnFragmentingLink
        // Reassembly codegen self-check (RFC §synth-5-M). Pure
        // template-regression guard with no author-domain repair —
        // "report the bug upstream" is the only path forward.
        // NeutralOrDeterministic mirrors the
        // `mem/inter-pool-padding-not-emitted` precedent for
        // codegen-internal invariants where author-side `actual` /
        // `expected` / `fix` carry no useful information.
        | ReassemblyPeerIdNotZidOnEstablishedSession
        // Listener-pair codegen self-check (RFC §synth-5-C).
        // Pure template-regression guard — mirrors
        // `reassembly/peer-id-not-zid-on-established-session`
        // shape. NeutralOrDeterministic.
        | LinkListenerLinkNotPairedWithEstablishedSibling
        // reassembly-binding-on-unpaired-listener (RFC §synth-5-M).
        // Two valid repair paths (add
        // `Accepting.*` substate vs remove the binding) — no
        // closed candidate set. NeutralOrDeterministic.
        | MeshDeployReassemblyBindingOnUnpairedListener
        // Multi-link concurrency codes (RFC §synth-5-N).
        // All three are multi-axis author-domain
        // repairs with no closed candidate sets:
        //   `concurrent-count-exceeds-scheduler-slots`: raise
        //   per_link_budget_us / lower tick_period_us / drop a
        //   link.
        //   `per-link-budget-exceeds-tick-period`: lower
        //   per_link_budget_us / raise tick_period_us.
        //   `inbound-event-queue-unsized`: add SCXML
        //   `sce:capacity="N"` per-instance OR
        //   `default_event_queue_capacity` per-machine.
        | LinkInboundEventQueueUnsized
        // Bounded-collection multi-writer without atomic imports: the item C4 baseline
        // atomic family spans 100+ symbols (load/store/cas/fetch ×
        // 5 widths × multiple orderings) so a `Fix::ReplaceOneOf`
        // candidate list would be neither useful nor compact —
        // author chooses width + ordering + op based on their use
        // case. `fix: None` ⇒ NeutralOrDeterministic.
        | CollectionMultiWriterWithoutAtomics
        // `<sce:extern>` signature and ABI mismatch: deterministic
        // `Fix::ReplaceWith` with the registry's value. The other two
        // codes sit in FixCarriesCandidates above.
        | ExternSignatureMismatch
        | ExternAbiMismatch
        // `<sce:extern>` target-plugin baseline-shadowing (§synth-5-I):
        // plugin author must rename the conflicting
        // entry; SCE cannot synthesize a candidate name. `fix: None`
        // ⇒ NeutralOrDeterministic non_overlap_class.
        | ExternTargetPluginSymbolConflict
        | AlgorithmLocalShadowsParam
        | AlgorithmLvalueUnsupported
        | AlgorithmReturnMissing
        // C7-lowering algorithm-over-BC dispatch — four of the six
        // codes ride `NeutralOrDeterministic`:
        //   - `algorithm/foreach-source-not-iterable`: multi-axis
        //     repair (rename source OR add BC import); `Fix::None`.
        //   - `algorithm/bc-mutation-forbidden`: repair is either
        //     move the mutation to a non-algorithm host or delete
        //     the call; both repairs sit outside the algorithm
        //     body so no `Fix::Replace` value applies.
        //   - `algorithm/foreach-source-bc-with-bytes-item-type`:
        //     repair is "delete the bytes-pattern <sce:var>"; a
        //     deletion, not a replacement.
        //   - `algorithm/call-arg-count-mismatch`: numeric arity
        //     mismatch; arg expressions are author-domain so no
        //     `Fix::Replace` candidate. Matches the
        //     `ValidationCountMismatch` precedent.
        | AlgorithmForeachSourceNotIterable
        | AlgorithmBcMutationForbidden
        | AlgorithmForeachSourceBcWithBytesItemType
        | AlgorithmCallArgCountMismatch
        // `algorithm/append-target-not-buffer`: multi-axis repair
        // (declare a bytes buffer OR retarget an existing one); the
        // visible buffer-name union rides `key_fragments`, no
        // single `Fix::Replace`. Mirrors `AlgorithmForeachSourceNotIterable`.
        | AlgorithmAppendTargetNotBuffer
        | ScxmlTopLevelScriptUnloaded
        // Two-axis repair: declare the data model the document
        // actually uses, or drop the construct. Neither is the
        // author's obvious intent from the code alone, so no single
        // `Fix` is offered.
        | ScxmlOnSampleInvalidParent
        | ScxmlOnSampleLinkDuplicateInState
        | ScxmlOnSampleEventNameConflict
        // ScxmlOnSampleLinkNotDeclared + ScxmlOnSampleLinkWrongKind
        // sit in FixCarriesCandidates above (cross-ref ride
        // `Fix::ReplaceOneOf` with the registry's name list).
        // Listener-role duplicate-declaration: repair
        // is single-axis (delete the duplicate); no closed
        // candidate list. NeutralOrDeterministic.
        | ScxmlDuplicateSessionRoleDeclaration
        // Listener-role partial-claim codes — all
        // three are NeutralOrDeterministic (2-axis repair,
        // no closed candidate set).
        | LinkDeployRoleListenerWithoutScxmlAcceptSideRole
        | ScxmlAcceptSideRoleWithoutListenerLink
        | LinkRoleListenerWithNonSessionArmingTrustClass
        // Listener-role migration-helper —
        // NeutralOrDeterministic (2-axis repair: add role or
        // rename states).
        | ScxmlAcceptSideStatesWithoutRoleDeclaration
        // Declared-consumption — 3-axis repair (raise
        // peer_table.capacity, raise per_peer_quota, or lower
        // slot_count); no closed candidate set.
        | ReassemblyPerPeerQuotaBuildInvariantViolated
        | ExpressionEmpty
        | ExpressionLex
        | ExpressionTooDeep
        // The escape as written rides `actual`; the character meant is
        // not known from it, so there is no fix and no `expected`.
        | ExpressionUnsupportedStringEscape
        // The regular expression as written rides `actual`; the language
        // meant is not known from it.
        | ExpressionInvalidRegexp
        | ExpressionUnsupportedConstruct
        // The callee was typed by having been written, and nothing
        // that could stand in its place follows from that — so no
        // fix, and `expected` stays absent with it.
        | ExpressionLiteralNotCallable
        // The declaration is a value; which record, call or plain read
        // the author meant does not follow from the member they wrote,
        // so no fix — and `expected` stays absent with it.
        | ExpressionMemberOfNonRecord
        // A test around the read and a default are the two repairs, and
        // which one is the author's choice: no fix, no `expected`.
        | ExpressionOptionalReadUnproven
        // Which case to test for is the author's choice: no fix, no
        // `expected` (docs/adr/0092, section 9).
        | ExpressionUnionReadUnproven
        | ExpressionStrictEquality
        // The name that was called is the name that repairs it, so
        // there is one replacement rather than a set — and none at
        // all when the call carried arguments, since dropping it
        // would discard them.
        | ExpressionPropertyNotCallable
        | ExpressionUnexpectedToken
        | ExpressionInvalidLvalue
        | ExpressionTypeCoercion
        | ExpressionGoTernaryUnsupported
        | ImportFileNotFound
        | ImportKindMismatch
        | ImportNotForge
        | ImportReadError
        | ManifestCircularDependency
        | ManifestIo
        | ManifestDuplicateDocumentName
        | ManifestArtifactPathCollision
        | ManifestCIdentifierCollision
        | ManifestChainSiteCollision
        | GenerateInvalidConfig
        | GenerateTemplateLoad
        | GenerateTemplateRender
        | GenerateUnsupportedFeature
        | GenerateSourceHashUnavailable
        | GenerateInlineChildUnreturnable
        | GenerateJournalFactsInChild
        | CodegenMcuClassKindOnNonMcuLanguage
        | CodegenGenericKindBackendEmitMissing
        // ADR 0057 §6: the repair names a variant, which is the build's
        // choice, not a closed candidate set.
        | CodegenFeatureSelectionRequired
        // ADR 0057 §9: the repair is the generator's, not the author's.
        | CodegenFeatureLiftingMismatch
        // ADR 0107, D8: the repair is the build's choice of lane or the
        // document's choice of operation, not a closed candidate set.
        | CodegenStandardHostTypeNotServed
        // ADR 0109, D17: the repair is a number the build is given, which
        // the message states; no candidate set and no fix.
        | CodegenStandardHostBoundRelation
        // ADR 0139: the repair is a build's argument, which no document
        // holds, so no `Fix` of a document spells it; the message names the
        // set's codecs.
        | CodegenInlineDecodeCodecNotInSet
        // ADR 0140: the same, and the message names the codecs the name
        // names.
        | CodegenInlineDecodeCodecAmbiguous
        // ADR 0225, D7: the same, and the message says what the chain lacks.
        | CodegenInlineChainNotWalkable
        // ADR 0185, D8: the repair is the build's choice of lane, not a closed
        // candidate set.
        | CodegenTextCodecNotServed
        // ADR 0149, D6: the same.
        | CodegenTextFacilityNotServed
        // ADR 0175, D11: the repair is where the author holds the value, a
        // local, an assignment or a return, which no closed set names.
        | CodegenC11UnkeptValueHasNoPlace
        | CodegenC11WideAssignmentAliasesArgument
        // ADR 0174, D3: the repair is a build's mapping, which no document
        // holds, so no `Fix` of a document spells it; the message names the
        // documents the build imports or what the path lacks.
        | GenerateExternNotImportable
        | GenerateExternUnused
        | GenerateExternPathMalformed
        // Queue (RFC §synth-5-P) document-level checks: the repair is
        // the author's choice among documents the selection table
        // allows (a storage element, an allocator's progress, a
        // participants count), which is a word or an open number and
        // never a `Fix`; `expected` stays absent. The two that report
        // what the table gives (`queue/progress-unreachable`) or what a
        // runtime has (`queue/storage-runtime-missing`) are metadata
        // and sit in `ExpectedIsMetadata`.
        | QueueStorageNotExactlyOne
        | QueueAllocatorProgressMissing
        | QueueAllocInIsr
        | QueueParticipantsUnresolved
        | QueueFullPolicyNotForStorage
        | QueueCloseNotForStorage
        | QueueOwnerQueueInTwoContexts
        // Broadcast-log (ADR 0062) refusals whose repair is the author's
        // choice and which report nothing a candidate list could hold:
        // a producer cardinality, an element that is not of a fixed size,
        // a retention that is not one less than a power of two for a
        // narrow stamp, and a language whose runtime has no row yet.
        | BroadcastLogElementSizeUnbounded
        | BroadcastLogProducersManyUnsupported
        | BroadcastLogSlotsNotADivisorOfTheStampSpace
        | BroadcastLogRuntimeMissing
        // Item C3 no_std rejections: author repair is
        // "drop --no-std" or "remove the offending construct"
        // (`<script>` / HTTP send / `<data src>` / `<invoke>`).
        // No closed candidate set, so `fix: None` ⇒
        // NeutralOrDeterministic.
        | CodegenNoStdScriptNotSupported
        | CodegenNoStdHttpNotSupported
        | CodegenNoStdFsLoadNotSupported
        | CodegenNoStdInvokeNotSupported
        | CodegenNoStdSchedulerUnbounded
        | CodegenNoStdInternalQueueUnbounded
        // docs/adr/0086, section 16.11: the repair is the author's (the
        // class, the bounds or the stack): no candidate list.
        | CodegenInlineValueOverStackBudget
        | AlgorithmConstNotFoldable
        | AlgorithmConstFoldBudgetExceeded
        | AlgorithmConstYieldTypeMismatch
        | AlgorithmConstIntegerFailure
        | CodecVariantArmUnreachable
        | CodecVariantDuplicateDefaultArm
        | CodecVariantNoDefaultArm
        | CodecVariantFeatureOnRequiredArm
        | CodecGroupFeatureShape
        | CodecVariantDispatchFlagHasStaticValue
        | CodecPresentIfRefsLaterField
        | CodecRepeatCountRefsLaterField
        | AlgorithmTestVectorUnsupportedKind
        | CodecDmaAlignmentUnsatisfiable
        | CodecPeekByteFlagLayoutMismatch
        | LinkFramerMissing
        | LinkBackpressureUndeclared
        | LinkPoolSlotSmallerThanFramerMax
        | LinkFramingLengthField
        | IoFilesystem
        | CliReadInput
        | CliWriteOutput
        | CliCreateOutputDir
        | CliScxmlGenerate
        | CliMissingMetadataField
        | CliNotADirectory
        | CliJsonSerialization
        | CliProjectRootNotFound
        | CliFormatStyleNotFound
        // The repair is a tool on the host or a different command line
        // (`--no-format`), and what was found is already named in the
        // message; there is no candidate set a fix could choose from.
        | CliFormatterUnavailable
        | CliFormatFailed
        // The refusal names one fact about the run — the backend
        // emits no suite name, or the name is unspellable, or the
        // tree is this repository's own. None of the three has a
        // candidate list to offer, and none carries an `expected`.
        | CliInvalidSuitePackage
        // The argument parser's message already carries the usage
        // line, and the repair is a different command line rather
        // than a substitution into this one — there is no token in
        // a record to replace.
        | CliUsage
        // Nothing was expected and nothing is offered: the query was
        // legal and the artifact simply holds no answer.
        | CliQueryNoMatch
        // The loader's refusal names one fact about one file, and the
        // repair is a different file — there is no candidate to offer.
        | CliClosureInputUnusable
        // A lapse lists what moved; the repair is a person accepting
        // again, which no candidate list can spell.
        | CliAcceptanceLapsed
        // The repair is a type name the host chooses, from no set SCE
        // knows; the reserved prefix is already named in the message.
        | CliReservedHostType
        // The repair is an edit to a manifest, or another manifest on
        // the command line; neither is a candidate from a known set.
        | CliRequirementClosureBroken
        // The repair is to teach the renderer that kind, which is
        // an SCE edit rather than a choice among names a fix could
        // offer.
        | CliPseudoUnavailable
        // Same: the repair is an SCE edit (render the construct,
        // measure the character) or a different page, and a page
        // is not a name a fix could offer.
        | CliDiagramUnavailable
        | CliDiagramDoesNotFit
        // The repair is an edit to the profile file, which no candidate
        // list can spell; the reader's own sentence names what is wrong.
        | CliProfileUnusable
        // A verdict of a formal judge lists what it found, and the repair is an
        // edit to a model, a manifest or the code it judges, or a tool installed:
        // none is a choice among candidates the judge knows.
        | FormalDeclaration
        | FormalVerdict
        // A refused commit is repaired by splitting it, or by naming its
        // reason: no candidate list spells either.
        | FormalIsolation
        | FormalToolUnavailable
        | FormalToolOutOfMemory
        | FormalToolUndecided
        // The repair is a document without the constructs the refusal names,
        // or a translation of them in the generator: no candidate list.
        | FormalNoTranslation
        // The repair is a property that says something: no candidate list.
        | FormalPropertyRefused
        // The repair is a machine with a row a path can take, an exploration
        // that reaches one, or a lane's runs recorded: no candidate list.
        | FormalNoPaths
        // The repair is a proof that takes nothing on trust, or a lemma and
        // a hint where a cell does not discharge: no candidate list.
        | FormalProofUnsound
        | FormalProofIncomplete
        // The repair is in the host, the generated world or the runtime
        // that wrote the schedule: no candidate list.
        | FormalScheduleNotABehaviour
        // The repair is a body that keeps D5's condition (docs/adr/0170):
        // no candidate list.
        | FormalSeamHarnessIncomplete
        // The repair is the downstream checkout's: write the file again
        // with the pinned generator, keep a body to the generator's
        // signatures, or give the exemption its reason: no candidate list.
        | FormalAllowlist
        // The repair of an import is an edit to a manifest (a path, a
        // module, a name) or a judgement recorded again: no candidate list.
        | FormalImportUnresolved
        | FormalImportUndeclared
        | FormalImportClash
        | FormalImportCycle
        | FormalImportChanged
        // The repair is the hand-written manifest's: name the obligation on
        // the entry that discharges it, or take the name off: no candidate
        // list.
        | FormalDischargeMismatch
        // The repair is the list's: fix the obligation, or introduce its
        // kind in a commit of its own: no candidate list.
        | FormalGrandfatherGrew
        // The repair is the list's: take the entry off: no candidate list.
        | FormalGrandfatherStale
        // The repair is the integrator's: discharge the obligation on one of
        // its executors: no candidate list.
        | FormalDischargeUnattested
        // The repair is the deriver's: derive the obligation again, or narrow
        // it in a commit of its own that gives its reason: no candidate list.
        | FormalDerivationNarrowed
        // The repair is the obligation's: discharge it, or change the document
        // so that it holds: no candidate list.
        | FormalObligationUndischarged
        // The repair is the repository's: a seam that judges the premise,
        // or an assumption that names it with its reason: no candidate list.
        | FormalPremiseUnjudged
        // The repair is the repository's: a seam that judges the premise,
        // and the assumption taken off: no candidate list.
        | FormalAssumptionGrew
        // docs/adr/0166: the repair of each is the author's (which
        // parameter to declare, use or give an argument): no candidate list.
        | TypeParamKindNotParametric
        | TypeParamUnknownParameter
        | TypeParamParameterUnused
        | TypeParamAlgorithmParamContract
        | TypeParamArgumentMissing
        | TypeParamArgumentUnknown
        | TypeParamArgumentFlagInASet
        | TypeParamArgumentOutsideClass
        | TypeParamAddedFieldWithoutDefault
        | TypeParamRevisionChangesParameters
        | TypeParamInstanceAsEvent
        | TypeParamArgumentCycle
        | TypeParamInstanceBreaksItsGeneric
        | TypeParamUninstantiated
        | TypeParamInstanceNameCollision
        // docs/adr/0209, D3: which of two arms to narrow is the author's,
        // and an arm to add or another record is too: no candidate list.
        | TypeParamShapeArmsOverlap
        | TypeParamFieldShapeUnmatched
        // docs/adr/0192, D1 and D4: the repair is the author's (an expression
        // that names a parameter, a number, an argument in range): no
        // candidate list.
        | BoundExprNoParameter
        | BoundExprConstant
        | BoundExprValueOutOfRange
        | MeshDeployRead
        | MeshDeployParse
        | MeshDeployDuplicateMachine
        // A child entry's repair is a section removed from it (shape), or
        // a name, an id or an entry the author writes: none is a choice
        // among candidates the build knows.
        | MeshDeployChildEntryShape
        | MeshDeployChildDuplicateSite
        | MeshDeployChildPooledParent
        | MeshDeployChildPartitioned
        | MeshDeployChildGeneratedId
        | MeshDeployChildUndeclared
        | MeshDeployInvalidOrderingTimings
        | MeshDeployInvalidDedupWindow
        | MeshDeployDeliveryConflict
        | MeshDeployInvalidCustomTcpSocket
        | MeshDeployInvalidDdsQos
        | MeshDeployInvalidLiveliness
        | MeshDeployInvalidServerResponseDeadline
        | MeshDeployInvalidOutboundBuffer
        | MeshDeployInvalidSessions
        | MeshDeployInvalidInstances
        | MeshDeployInvalidMembers
        | MeshDeployInvalidJournal
        | MeshDeployInvalidSubscribable
        | MeshDeploySubscribableAudienceNotOpen
        | MeshDeploySubscribableNotDurable
        | MeshDeploySubscribableUnsigned
        | MeshDeployInvalidServer
        | MeshDeploySessionsKeyNotInRequest
        | MeshDeployConfigMissing
        | MeshDeployConfigInvalid
        | MeshDeployInvalidReceipt
        | MeshDeployReceiptWithoutPersistence
        | MeshDeployInvalidStoreBinding
        | MeshDeployInvalidHttpApiBinding
        | MeshDeployDeadlineOnOneWayBinding
        | MeshDeployInvalidRetryPolicy
        | MeshDeployInvalidAuthPolicy
        | MeshDeployDiscoveryNotSupported
        | MeshDeployPoolNotSupportedByTransport
        | MeshDeployPoolMissingMemberList
        | MeshDeployPoolEmptyMemberList
        | MeshDeployPoolBindingFieldNotSupported
        | MeshDeployPoolDispatchWithoutMember
        | MeshDeployPoolInvalidPlaceholder
        | MeshDeployServerPoolNotSupported
        | MeshDeployCrossTargetReplyNotSupported
        | MeshDeployInvalidReplyFrom
        | MeshDeployStagePoolTransportMismatch
        | MeshDeployScxmlInvokeTargetConflict
        | MeshDeployPartitionDuplicateName
        | MeshDeployPartitionMultiDevice
        | MeshDeployPartitionUnitDuplicate
        | MeshDeployPartitionMachineNotListed
        | MeshDeployPartitionEmpty
        | MeshDeployPartitionNameNotIdentifier
        | MeshDeployPartitionSynthInfixCollision
        | MeshDeployPartitionUncoveredUnit
        | MeshDeployPartitionPartialCoverageRequiresDefault
        | MeshDeployPartitionPoolMachine
        | MeshDeployPartitionTransportBindingUnsupported
        | MeshDeployScxmlInvokeCrossDeviceTransport
        | MeshDeploySomeipScxmlInvokeServiceIdOverflow
        | MeshDeploySomeipScxmlInvokeServiceIdPinOutOfRange
        | MeshDeploySomeipScxmlInvokeServiceIdPinCollision
        | MeshDeploySomeipLivenessServiceIdOverflow
        | MeshDeploySomeipLivenessServiceIdPinOutOfRange
        | MeshDeploySomeipLivenessServiceIdPinCollision
        | MeshDeploySomeipMachineLivenessServiceIdOverflow
        | MeshDeploySomeipMachineLivenessServiceIdPinOutOfRange
        | MeshDeploySomeipMachineLivenessServiceIdPinCollision
        | MeshDeployPartitionBarrierTimeoutInvalid
        | MeshPartitionParallelRootUndesignated
        | MeshPartitionParallelRootAmbiguous
        | MeshPartitionParallelRootNotInMachines
        | MeshPartitionParallelRootNonHost
        | MeshPartitionBarrierTimeoutWithoutRoot
        | MeshDistributabilityR1SharedWrite
        | MeshDistributabilityR2CrossRegionTransition
        | MeshDeployPlatformClassOsMismatch
        | MeshDeploySchedulerCooperativeMissingStackBudget
        // Scheduler-capacity deploy-side anchors (RFC §synth-5-K).
        // Author repair = add the
        // missing field or rebalance worker count; no closed
        // candidate list, so `fix: None` ⇒ NeutralOrDeterministic.
        | MeshDeploySchedulerCooperativeMissingSlotBudget
        | MeshDeploySchedulerCooperativeMissingKeepaliveJitterBudget
        // Session runtime: the repair is a figure the author chooses or a
        // key dropped, with no closed candidate list.
        | MeshDeploySchedulerWorkerThreadsInvalid
        | MeshDeploySchedulerRxBusyPollInvalid
        // Queryables: the repair is a key, a name or a shape the author
        // writes, with no closed candidate list.
        | MeshDeployQueryableKeyInvalid
        | MeshDeployQueryableKeyDuplicate
        | MeshDeployQueryableNameInvalid
        | MeshDeployQueryableReplyInvalid
        | MeshDeployQueryableDocumentInvalid
        // §synth-5-K `links:` block parse-level + multi-axis repairs
        // (RFC §synth-5-K). 6 of the 9 `links:` block codes
        // carry author-domain or multi-axis repairs with no closed
        // candidate set — driver MTU floor is the LOWER bound (not
        // the exact author value), expected_p99 vs mtu has two
        // equally valid repair paths (lower p99 or raise mtu),
        // burst-absorption-insufficient has three structural fixes
        // (raise slot_count / lower tick_period_us / switch
        // dispatch), etc. The other 3 link codes carry closed
        // candidate sets and sit in FixCarriesCandidates above.
        | MeshDeployLinkMtuMissingOnFragmentingLink
        | MeshDeployLinkBurstPpsMissingOnIsrDispatch
        // A listener the link names with no endpoint: the endpoint is the
        // deployment's to say, so there is no value to propose.
        | MeshDeployLinkListenerNotBound
        // Stage-copy promotion + opt-out rejection. Both
        // ride NeutralOrDeterministic:
        //   - pool/stage-copy-policy-error: multi-axis repair
        //     (raise slot_size / lower expected_p99 / add
        //     accept-stage-copy-rate / change policy to warn).
        //   - pool/stage-copy-accept-rejected-under-forbid: two
        //     valid repair paths (remove the opt-out element vs
        //     change policy to error). Single-element closed-set
        //     repair would collapse to Fix::ReplaceWith but the
        //     two-path repair surface keeps it in
        //     NeutralOrDeterministic.
        | PoolStageCopyAcceptRejectedUnderForbid
        // Anti-flood + stateless_accept. All five ride
        // NeutralOrDeterministic — author-domain numeric values
        // for the *-missing codes; two-axis repair for the
        // key-rotation-shorter-than-lifetime invariant; remove-
        // or-change-trust-class repair for the
        // session-arming-fields-on-non-arming-link; full-block
        // authoring for the stateless-accept-required code.
        | MeshDeploySessionArmingQuotaMissing
        | MeshDeployAcceptRateConfigMissing
        | MeshDeploySessionArmingFieldsOnNonArmingLink
        | MeshDeployStatelessAcceptRequiredOnUntrustedSource
        | MeshExternalRead
        | MeshExternalParse
        | MeshExternalUnresolvedNames
        | MeshExternalEmptyEventGroup
        | MeshExternalNamedReferenceWithoutConfig
        | MeshExternalReservedSomeipIdKeys
        | MeshExternalSomeipFieldOnNonSomeipTransport
        | MeshExternalConflictingEventSchema
        | MeshExternalConflictingEventFieldKinds
        | MeshExternalEmptyEventEntry
        | MeshTopologyUnresolvedTargets
        | MeshTopologyReceiverNotDeclared
        | MeshTopologyAbsoluteSourcePath
        | MeshTopologyReceiverSourceRead
        | MeshTopologyReceiverSourceParse
        | MeshTopologyUncoveredEvents
        | MeshTopologyPatternCapabilityViolation
        | MeshTopologyMissingBindingField
        | MeshTopologyInvalidBindingField
        // ADR 0107, D2: the fix adds the key; the value is the
        // deployment's choice, named in the message.
        | MeshTopologyBindingWithoutAuthenticator
        | MeshTopologyRequestOverOneWayBinding
        | MeshTopologyEventBindingUnused
        | MeshTopologyOrderingCannotBeGuaranteed
        | MeshTopologyPoolParamNameMissing
        | MeshTopologyOpenMachineNamedLiterally
        | MeshTopologyOriginPastBound
        | MeshTopologyMachineLifetimeSubscriptionUnsupported
        | MeshCodegenTemplateRead
        | MeshCodegenTemplateRender
        | MeshCodegenEventNameCollision
        | MeshCodegenPoolWithRpcClientUnsupported
        | MeshCodegenHostCoreUnsupported
        | MeshCodegenCppRouterUnsupported
        | MeshCodegenKeyedPoolUnsupported
        | MeshCodegenDurableReceiptUnsupported
        | MeshCodegenOpenInstancesUnsupported
        | MeshCodegenPersistenceWithoutSavedState
        | MeshCodegenPersonProofUnsupported
        | MeshCodegenJournalMismatch
        | MeshCodegenJournalReadRefused
        | MeshCodegenPrincipalUnproved
        | MeshCodegenSubscriptionsUnsupported
        | MeshCodegenSubscribableMismatch
        | MeshCodegenSubscribableCursorsExceedBody
        | MeshCodegenServerUnsupported
        | MeshIo
        // ── §synth-6.2.6 generated-source drift (B9). Repair is the
        //    deterministic `sce-codegen <regen-command>` — no
        //    candidate set across multiple repair paths. ──
        | ForgeSourceHashMismatch
        // ── Generator content witness. Both repairs are single and
        //    deterministic — rebuild the binary, or build one from a
        //    tree it can read — so neither offers candidates, and the
        //    two digests ride `message` + `actual` rather than
        //    `expected`, which no CLI-family code carries. ──
        | CliGeneratorSourceDrift
        | CliGeneratorSourceUnverifiable
        // ── §synth-6.2.6 source-set coverage guard. One repair
        //    path — re-point `--input-root` at a directory that
        //    contains the input — so there is no candidate set. ──
        | ForgeSourceHashInputUncovered
        // ── §synth-6.2.6 source-set enumeration ceiling. One repair
        //    path — re-point `--input-root` below the directory-link
        //    aliasing, or remove it — so there is no candidate set. ──
        | ForgeSourceHashWalkUnbounded
        // ── §synth-6.2.6 content comparison. The repair is rerunning
        //    the same generation without the flag, or undoing the hand
        //    edit it exposed — the tool cannot tell those apart, so it
        //    offers neither as a candidate. ──
        | ForgeGeneratedOutputChanged
        // ── §synth-5-O IR provenance guard. Codegen-internal
        //    invariant: an empty source_location means the parser
        //    site that produced this node failed to attach a
        //    SourceLocation. No author repair — the fix lives in
        //    the parser site, not the document. ──
        | TraceabilityScxmlLineRangeMissing
        // ── §synth-5-O — three of the four sourcemap-contract codes ride
        //    NeutralOrDeterministic. Symbol-length: multi-axis
        //    repair (shorten any of three contributing names OR
        //    relax the strict flag). Sourcemap-source-hash drift:
        //    regenerate via `sce-codegen generate`. SCE-MAP-attribute-
        //    stripped: dual-emit fallback covers; the diagnostic is
        //    a heads-up not a hard repair. ──
        | TraceabilitySymbolNameExceedsCIdentifierLimit
        | TraceabilitySourcemapSourceHashMismatch
        | TraceabilitySceMapAttributeStripped
        // ── §synth-5-O — ownership-boundary walker.
        //    Codegen-internal invariant: no author repair, the
        //    fix is in the template that lost its SCE-MAP macro
        //    call. NeutralOrDeterministic since the diagnostic is
        //    informational toward upstream pipeline-bug repair. ──
        | TraceabilityMetaGeneratedSourceLineMarkerMissing
        // ── MCU driver/class boundary (SCE Protocol-Synthesis RFC §5.2)
        //    — both codes ride NeutralOrDeterministic.
        //    `mcu/driver-header-not-found`: author-domain repair
        //    (fix href / add file / set driver_root) — no closed
        //    candidate set. `mcu/section-attribute-on-non-mcu-target`:
        //    multi-axis repair (remove the section / switch backend
        //    to c11 / split deploys) — also open-ended. Both fall
        //    outside FixCarriesCandidates by design.
        | McuDriverHeaderNotFound
        | McuSectionAttributeOnNonMcuTarget
        | McuSectionAttributeNameInvalid
        // ── Flag inversion — flag-bind sibling codes that
        //    don't carry candidate lists:
        //   - `flag-bind-source-not-resolved`: open-ended repair
        //     (author edits the source attribute or adds a missing
        //     local input); no closed candidate set.
        //   - `flag-bind-width-mismatch`: invariant repair (v1
        //     fixes width=1); deterministic single repair, no
        //     candidate list.
        //   - `flag-bind-duplicate-input`: deterministic "delete
        //     one of the duplicates"; no candidate list.
        //   - `flag-bind-carrier-after-embed`: deterministic
        //     reorder repair (move carrier before embed); no
        //     candidate list. ──
        | CodecFlagBindSourceNotResolved
        | CodecFlagBindDuplicateInput
        // NL→IR Mapping Roadmap Item 1 — duplicate sce:req id.
        // Deterministic repair (drop the second occurrence); no
        // closed candidate set, opaque token by design.
        | ValidationDuplicateRequirementId
        // NL→IR Mapping Roadmap Item 7 — duplicate sce:provenance
        // doc id. Same shape as the sce:req duplicate above:
        // deterministic repair, no candidate set.
        | ValidationProvenanceDuplicate
        // `<sce:kind-basis>` — the repair is the author's statement
        // about the specification; no candidate set.
        | ValidationKindBasisMalformed
        // NL→IR Mapping Roadmap Item 5 — unresolved placeholder
        // under `--strict-unresolved`. Deterministic repair
        // (resolve the marker and replace the value); no closed
        // candidate set unless the author populated
        // `sce:unresolved-candidates`, which lives in the model
        // for IDE / linter consumers rather than the diagnostic
        // wire (`Fix::ReplaceOneOf` would inflate every record
        // even when no candidates were declared).
        | ValidationUnresolvedPlaceholder
        // NL→IR Mapping Roadmap Item 2 — type-mismatch repair is
        // deterministic per use site (edit the field's declared
        // type or the use-site's expected type, single axis the
        // author chooses); circular-dependency repair removes one
        // edge from the cycle (named in `cycle` but the choice of
        // which edge is author-domain). Neither carries a closed
        // candidate set on the diagnostic wire.
        | ValidationCrossKindCircularDependency
        // Same shape: breaking an output cycle means deleting one
        // dependency edge, and which edge is the author's call.
        | ValidationTransformOutputCycle
        // NL→IR Mapping Roadmap Item 3 — reachability codes
        // ship without a closed candidate set. Repair for an
        // unreachable state is author-domain (delete the orphan or
        // re-connect via a new transition); listing every reachable
        // state as a `ReplaceOneOf` candidate would mis-signal that
        // a rename is the expected fix, when the author almost
        // always meant to wire a transition rather than match an
        // existing state name. Same reasoning for dead-transition:
        // the source state's id is correct, the graph topology is
        // not.
        | ScxmlUnreachableState
        | ScxmlDeadTransition
        // Two repairs of different kinds — add the invoking document
        // to the set, or send somewhere that exists — so no closed
        // candidate set either.
        | ScxmlParentSendWithoutParent
        // The repair is a new name for one of the two, which only
        // the author can choose.
        | ScxmlGeneratedNameCollision
        // The same repair for two names of a forge document that a
        // backend spells as one.
        | ValidationCollidingCodeIdentifier
        // docs/adr/0213, D9: a rename, the deterministic repair a
        // duplicate id carries, with no candidate list: the new name is
        // the author's.
        | ValidationFoldedCodeIdentifier
        // Two repairs of different kinds — declare the event in a
        // schema, or use one declared — and the record names the
        // declared set in its message, so no closed candidate set.
        | ScxmlUndeclaredInterfaceEvent
        // A state no event leaves: make it a final, or give it a
        // transition. A descriptor that matches nothing: name the event
        // it meant, or remove it. Two repairs each, no candidate set.
        | ScxmlTransitionFunctionDeadEnd
        | ScxmlTransitionFunctionUnmatchedDescriptor
        // Two repairs — declare the interface closed, or use a profile
        // that does not require it — and the second is the owner's
        // decision, not a value a fix could offer.
        | ProfileInterfaceNotClosed
        // A rename of a definition and of everything that refers to it:
        // an edit at more than one place, which no single `Fix` locates,
        // and a name only the author can choose. The respelling a style
        // implies is in the message.
        | ProfileNameStyle
        | ProfileNameLimit
        | ProfileEventStructure
        | ProfileEventPrefixOfAnother
        // The anchor is a position in the owner's specification, which
        // SCE cannot name.
        | ProfileEvidenceUnanchored
        // Which requirement an element is there for is a reading of the
        // specification that only its author makes.
        | ProfileElementUntraced
        // NL→IR Mapping Roadmap Item 3 — non-exhaustive
        // event handling. Repair has three axes (add the
        // transition, add a parent-level fallthrough, or declare
        // the absence on the non-handling child with
        // `sce:unhandled`) none of which pick a fixed candidate
        // set; `ReplaceOneOf` would imply a rename when the author
        // almost always meant to add a missing handler or accept
        // the gap deliberately.
        | ScxmlNonExhaustiveEventHandling
        // The two declaration-hygiene codes: the repair is to
        // delete one of two things the document says, and which
        // one is the author's call, not a candidate list.
        | ScxmlContradictoryUnhandledDeclaration
        | ScxmlStaleUnhandledDeclaration
        // NL→IR Mapping Roadmap Item 3 — always-false
        // guards and shadowed transitions. Repair is deterministic
        // per use-site (remove the dead transition, rewrite the
        // guard, or reorder) with no closed candidate set the
        // validator can predict.
        | ScxmlAlwaysFalseGuard
        | ScxmlShadowedTransition
        // Same: record it in the descendant too, or move it into a
        // region — the author's choice, no candidate set to offer.
        | ScxmlRecordingIntercepted
        // Name the receiver or add the transition that takes it:
        // which receiver is the specification's, not a candidate set.
        | ScxmlSelfSendDiscarded
        // Write the unit: which one is the specification's, not a
        // candidate set.
        | ScxmlSendDelayInvalid
        // NL→IR Item C1 Path A: Enum kind invariants. The five
        // codes don't carry author-actionable closed candidate
        // lists (variant names/values are author-defined; the
        // overflow / duplicate diagnostics name the conflicting
        // pair without proposing a replacement). The unsupported-
        // underlying code could ride `Fix::ReplaceOneOf` with
        // the four legal carriers; that refinement stays out
        // until a consumer needs it.
        | ValidationEnumNoVariants
        | ValidationEnumVariantDuplicateName
        | ValidationEnumVariantDuplicateValue
        | ValidationEnumUnsupportedUnderlyingType
        // ADR 0057: a feature name, a requirement and a cycle are the
        // author's to repair; no closed candidate set names the repair.
        | ValidationFeatureNameInvalid
        | ValidationFeatureDeclaredTwice
        | ValidationFeatureRequirementUndeclared
        | ValidationFeatureModelCycle
        // ADR 0057: a condition's repair (rewrite it, move it, import the
        // model) is the author's; no closed candidate set names it.
        | ValidationFeatureModelImportedTwice
        | ValidationFeatureModelNotRead
        | ValidationFeatureConditionMalformed
        | ValidationFeatureUndeclared
        | ValidationFeatureGateUnsupported
        | ValidationFeatureConditionRedundant
        | ValidationFeatureGateEscapes
        | ValidationFeatureVariantIllFormed
        | ValidationFeatureSelectionWithoutModel
        | ValidationFeatureSelectionUndeclared
        | ValidationFeatureSelectionIncomplete
        // NL→IR Item C1 Path A: EventSchema built-in-
        // event schema rejection — repair is author-domain
        // (rename `sce:event-name` to a non-reserved value or
        // delete the schema document). Reserved-prefix list is
        // closed but the legal replacement event name is open,
        // so no `ReplaceOneOf` set fits — NeutralOrDeterministic.
        | ValidationEventSchemaOnBuiltinEvent
        // RFC `rfc-eventschema-bytes-guard.md` §bytesguard-3 B3: ordering
        // operator on a bytes payload. Repair is author-domain
        // (switch to `===`/`!==`, or compare a different field) —
        // deterministic, no closed candidate set the validator can
        // The two `sce:default-covers` claims whose repair is a
        // REMOVAL — one name out of the list, or the attribute
        // itself. `Fix::RemoveFields` names exactly what goes, so
        // both are deterministic; neither offers candidates, which
        // is what separates them from their sibling above.
        | ValidationDefaultCoversTestedVariant
        | ValidationDefaultCoversNotAValueSpace
        // docs/adr/0151, D12: each repair is the author's choice of a key,
        // an order, a type or a relation, and none is offered.
        | ViewResultKeyNotUnique
        | ViewBoundWithoutOrder
        | ViewCycle
        | ViewRelationCycleThroughExclusion
        | ViewTableWithoutVisibility
        | ViewViewerMismatch
        | ViewExpressionMayFail
        | ViewAggregateMayOverflow
        | ViewParameterUnused
        | ViewParameterNotKeyed
        | ViewParameterTypeMismatch
        | ViewPageMismatch
        | ViewParameterizedViewRead
        | ViewParameterizedViewSubscribed
        | ViewReadableMismatch
        | ViewBackendUnsupported
        | ViewBindingMismatch
        | ViewAssigned
        | ViewReadMismatch
        | ViewFilteredTableFlowsOut
        // docs/adr/0169, D3: the property is the author's to declare.
        | ObligationPropertyUndeclared
        // docs/adr/0165: each repair is the author's choice of a table, an
        // expression or a name, and none is offered; the four of a type or
        // a bound a place must have are with `expression/type-mismatch`.
        | GraphTableNotMap
        | GraphWeightNotUnsignedInteger
        | GraphExpressionMayFail
        | GraphDuplicateGraph
        | GraphUnknownGraph
        | GraphResultTarget
        | GraphResultAliasesInput
        | GraphNoResult
        | GraphUnweighted
        | GraphLabelMayOverflow
        // docs/adr/0164, D2 and D3: each repair is the author's choice of a
        // field, a case, a name or a bound, and none is offered.
        | InductiveMemberNotRecursive
        | InductiveUninhabited
        | InductiveMemberNameTaken
        | InductiveBoundBelowLeastValue => NeutralOrDeterministic,
        // docs/adr/0170, D1: each repair is the author's choice of a name or
        // a variant, and none is offered.
        ValidationSeamNameTaken
        | ValidationSeamOutcomeUndeclared
        | ValidationSeamInitSuccess => NeutralOrDeterministic,
        // docs/adr/0170, the amendment of order step 6: the repair is the
        // author's choice of an operation, a parameter or a type, and none
        // is offered.
        ValidationSeamCall => NeutralOrDeterministic,
        // docs/adr/0170, the amendment for the first seam written above
        // another, item 2: which import of the cycle to drop is the
        // author's choice, and none is offered.
        ValidationSeamBelowCycle => NeutralOrDeterministic,
        // docs/adr/0170, the amendment that states the frame, item 4:
        // whether to rename the field, declare it or drop the line is the
        // author's, and none is offered.
        ValidationSeamModifiesUndeclared
        | ValidationSeamModifiesNotAField
        | ValidationSeamModifiesRepeated => NeutralOrDeterministic,
        // docs/adr/0177, D4: the accepted set of operators is closed, and
        // its names are the candidates.
        TensorGraphOperatorNotAdmitted => FixCarriesCandidates,
        // docs/adr/0177, D2 and D5: each repair is the author's choice of a
        // type, a name, a shape, a file or a digest, and none is offered.
        TensorGraphProfileNotAdmitted
        | TensorGraphExtensionNotAdmitted
        | TensorGraphValueRedefined
        | TensorGraphGraphNotAcyclic
        | TensorGraphShapeMismatch
        | TensorGraphConstantDigestMismatch
        | TensorGraphArgumentNotConstant
        | TensorGraphUnpredictableReachable => NeutralOrDeterministic,
        // docs/adr/0158, D3: a message, its variables and its keys are the
        // translator's, and a case the author's, so none is offered.
        ValidationMessageCatalog | ValidationMessageSyntax | ValidationMessageArgument => {
            NeutralOrDeterministic
        }
    }
}

/// How the record `json` breaks the bucket its code declares, where it does:
/// `fix` and `expected` are disjoint (SCE_ERROR_CONTRACT.md §3.2).
pub(crate) fn overlap_breach(label: &str, json: &str) -> Option<String> {
    let record: serde_json::Value = serde_json::from_str(json).expect("golden record is JSON");
    let code_str = record["code"].as_str().expect("record carries a code");
    let code = *ALL_DIAGNOSTIC_CODES
        .iter()
        .find(|c| c.as_str() == code_str)
        .unwrap_or_else(|| panic!("{label}: unknown code {code_str}"));
    let has_expected = record.get("expected").is_some();
    let fix_kind = record.get("fix").and_then(|f| f["kind"].as_str());
    let is_choice = matches!(fix_kind, Some("replace_one_of") | Some("add_one_of"));
    let (broken, how) = match non_overlap_class(code) {
        NonOverlapClass::FixCarriesCandidates => {
            (has_expected, "expected present beside a candidate fix")
        }
        NonOverlapClass::ExpectedIsMetadata => {
            (fix_kind.is_some(), "a fix beside metadata in expected")
        }
        NonOverlapClass::NeutralOrDeterministic => {
            if has_expected {
                (true, "expected present in the neutral bucket")
            } else {
                (is_choice, "a choice fix in the neutral bucket")
            }
        }
    };
    broken.then(|| {
        format!(
            "{label} ({code_str}): {how} [expected={} fix={}]",
            record.get("expected").map_or("-".into(), |e| e.to_string()),
            record.get("fix").map_or("-".into(), |f| f.to_string()),
        )
    })
}

/// The published schema, compiled as draft-07.
pub(crate) fn diagnostic_schema() -> serde_json::Value {
    serde_json::from_str(include_str!(
        "../../../schemas/sce-diagnostic.v1.schema.json"
    ))
    .expect("diagnostic schema is valid JSON")
}

/// Schema violations for one record, as message strings.
///
/// The instance is bound before the validator runs and the error
/// iterator is drained into owned strings inside the match, so the
/// borrow it holds ends before the instance drops.
pub(crate) fn diagnostic_schema_violations(line: &str) -> Vec<String> {
    let instance: serde_json::Value =
        serde_json::from_str(line).expect("diagnostic record is JSON");
    let schema_value = diagnostic_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("diagnostic schema compiles as draft-07");
    let msgs: Vec<String> = match validator.validate(&instance) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    msgs
}

/// Markers bounding the generated code catalog in
/// `SCE_ERROR_CONTRACT.md` §5.
pub(crate) const CATALOG_BEGIN: &str = "<!-- BEGIN GENERATED: code catalog -->";
pub(crate) const CATALOG_END: &str = "<!-- END GENERATED: code catalog -->";

pub(crate) fn error_contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(crate::PACKAGE_DIR)
        .parent()
        .expect("sce-build's parent is the repo root")
        .join("SCE_ERROR_CONTRACT.md")
}

/// One catalog row, with every column taken from the record the
/// code actually produces.
///
/// `fix` and `stage` are collected as sets rather than single
/// values because neither is a property of the *code* — a code is
/// emitted from sites that may name different repairs. A row that
/// picked one and dropped the rest would be a claim the goldens do
/// not support, so a code with two answers renders both.
#[derive(Default)]
pub(crate) struct CatalogRow {
    stages: std::collections::BTreeSet<&'static str>,
    fixes: std::collections::BTreeSet<String>,
    specs: std::collections::BTreeSet<&'static str>,
}

pub(crate) fn fix_kind(fix: &Fix) -> String {
    let v = serde_json::to_value(fix).expect("Fix serialises");
    v.get("kind")
        .and_then(serde_json::Value::as_str)
        .expect("Fix is an internally tagged enum with a `kind`")
        .to_string()
}

pub(crate) fn catalog_rows(
    diags: impl IntoIterator<Item = Diagnostic>,
    into: &mut std::collections::BTreeMap<&'static str, CatalogRow>,
) {
    for d in diags {
        let row = into.entry(d.code.as_str()).or_default();
        row.stages.insert(d.stage.as_str());
        match &d.fix {
            Some(f) => {
                row.fixes.insert(format!("`{}`", fix_kind(f)));
            }
            None => {
                row.fixes.insert("no".to_string());
            }
        }
        if let Some(spec) = d.spec {
            row.specs.insert(spec);
        }
    }
}

pub(crate) fn render_catalog_table(
    rows: &std::collections::BTreeMap<&'static str, CatalogRow>,
) -> String {
    let mut out = String::from("| Code | Stage | Fix? | Spec |\n|---|---|---|---|\n");
    for (code, row) in rows {
        out.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            code,
            row.stages
                .iter()
                .map(|s| format!("`{s}`"))
                .collect::<Vec<_>>()
                .join(" / "),
            row.fixes.iter().cloned().collect::<Vec<_>>().join(" / "),
            row.specs.iter().copied().collect::<Vec<_>>().join(" / "),
        ));
    }
    out
}

/// The rows `doc`, the text of SCE_ERROR_CONTRACT.md, holds under the heading
/// `section` of the generated catalog, header and all, and where they stand.
pub(crate) fn catalog_section<'d>(
    doc: &'d str,
    section: &str,
) -> (std::ops::Range<usize>, &'d str) {
    let heading = format!("\n### {section}\n\n");
    let from = doc
        .find(&heading)
        .unwrap_or_else(|| panic!("the catalog has no section {section:?}"))
        + heading.len();
    let rows: usize = doc[from..]
        .split_inclusive('\n')
        .take_while(|line| line.starts_with('|'))
        .map(str::len)
        .sum();
    (from..from + rows, &doc[from..from + rows])
}

/// One golden record of a family raised above, and what made it.
pub(crate) struct Golden {
    /// What a failure names it by.
    label: &'static str,
    record: Diagnostic,
    /// What the error says of itself.
    said: String,
    /// The record's wire line, without the stamp of its writer.
    line: &'static str,
}

impl Golden {
    /// The one record `error` makes, pinned as `line`.
    pub(crate) fn of(
        label: &'static str,
        error: &impl SingleDiagnostic,
        line: &'static str,
    ) -> Self {
        Self {
            label,
            record: error.to_single_diagnostic(),
            said: error.to_string(),
            line,
        }
    }
}

/// Holds `goldens` to what the contract asks of the records of the family whose
/// catalog section is `section`, and names every breach at once:
///
/// - every code of the family has a record, and none is of another family raised
///   above;
/// - a record is pinned to the byte, so that a consumer that keeps one by its
///   `id` meets the same bytes for the same failure;
/// - its message is what the error says, which the command line prints;
/// - the published schema takes it;
/// - its repair and its expectation obey the bucket its code declares;
/// - the catalog lists the code with the stage, the repair and the anchor the
///   record shows. `UPDATE_EXPECT=1` writes the section anew.
pub(crate) fn hold_family(section: &str, goldens: &[Golden]) {
    let family = RAISED_ABOVE
        .iter()
        .find(|family| family.section == section)
        .unwrap_or_else(|| panic!("no family raised above has the section {section:?}"));
    let codes = family.raises();
    let mut breaches: Vec<String> = Vec::new();

    let mut covered: BTreeSet<&'static str> = BTreeSet::new();
    for golden in goldens {
        let Golden {
            label,
            record,
            said,
            line,
        } = golden;
        if !family.holds(&record.code) && raised_above(&record.code) {
            breaches.push(format!(
                "[{label}] `{}` is a code of another family raised above",
                record.code.as_str()
            ));
        }
        covered.insert(record.code.as_str());
        let written = line_of(record);
        let actual = without_generator_stamp(&written);
        if actual != *line {
            breaches.push(format!(
                "[{label}] the record moved\nexpected: {line}\n  actual: {actual}"
            ));
        }
        if record.message != *said {
            breaches.push(format!(
                "[{label}] the record says what its error does not\n error: {said}\nrecord: {}",
                record.message
            ));
        }
        for refusal in diagnostic_schema_violations(&written) {
            breaches.push(format!("[{label}] the schema refuses it: {refusal}"));
        }
        breaches.extend(overlap_breach(label, &written));
    }
    for code in codes.difference(&covered) {
        breaches.push(format!("`{code}` has no record here"));
    }

    let mut rows = BTreeMap::new();
    catalog_rows(
        goldens
            .iter()
            .filter(|golden| family.holds(&golden.record.code))
            .map(|golden| golden.record.clone()),
        &mut rows,
    );
    let table = render_catalog_table(&rows);
    let path = error_contract_path();
    let doc =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let (at, listed) = catalog_section(&doc, section);
    if listed != table {
        if breaches.is_empty() && std::env::var_os("UPDATE_EXPECT").is_some() {
            let next = format!("{}{table}{}", &doc[..at.start], &doc[at.end..]);
            std::fs::write(&path, next).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
        } else {
            breaches.push(format!(
                "SCE_ERROR_CONTRACT.md §{section} is out of sync with the records: run this test \
                 with UPDATE_EXPECT=1 and commit the section with the change that moved \
                 it\nlisted:\n{listed}\nrecorded:\n{table}"
            ));
        }
    }

    assert!(
        breaches.is_empty(),
        "{} breach(es) of the contract by the records of {section}. A record that moved on \
         purpose is updated here, and SCHEMA_VERSION with it where its shape changed:\n\n{}",
        breaches.len(),
        breaches.join("\n\n"),
    );
}
