// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge data model — kind-specific structures for Extended SCXML.
//
// Each `sce:kind` has a dedicated model struct that captures its semantics.
// These models are separate from SCXMLModel (statechart) because they
// represent fundamentally different patterns (formulas, mappings, codecs).
//
// Language-specific type mappings live in the generator, not here.
// The model is language-agnostic.

use crate::forge::error::SourceLocation;
use crate::forge::term::Term;
use serde::Serialize;

/// SCE Extension namespace URI (SCE_FORGE.md Section 3.5).
/// Shared by both SCE Forge (kind system) and SCE Mesh (distributed runtime).
pub const SCE_NAMESPACE: &str = "http://sce.dev/ext";

/// Runtime dependency tier — codifies SCE_FORGE.md §8 Kind Summary.
///
/// C1 (static linking only) and C2 (no stateful global services) are the two
/// non-negotiable embedded deployment constraints defined in §2.1. Every tier
/// satisfies both by construction: `None` has zero deps, `ForgeRuntime` is
/// header-only templates, `ForgeRuntimeHal` uses DI-injected interfaces, and
/// `SceRuntime` is the existing W3C engine (outside forge scope).
///
/// The predicates `satisfies_c1()`/`satisfies_c2()` exist as gates: adding a
/// new kind that violates either constraint forces an explicit policy decision
/// rather than a silent pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RuntimeDep {
    /// No runtime dependency. Pure inline code.
    None,
    /// Depends on `sce_forge_runtime` (header-only templates, static linking).
    ForgeRuntime,
    /// Depends on `sce_forge_runtime` HAL interface (user-injected DI).
    ForgeRuntimeHal,
    /// Depends on `sce_runtime` (W3C SCXML engine). Outside forge codegen scope.
    SceRuntime,
}

// C1/C2 compliance rationale per tier (SCE_FORGE.md §2.1):
//
//   None           — no dependency at all; trivially C1+C2.
//   ForgeRuntime   — header-only templates, static linking (C1),
//                    pure functions + class templates, no global state (C2).
//   ForgeRuntimeHal — abstract interface, user-injected DI (C1+C2).
//   SceRuntime     — W3C engine, static linking, own lifecycle (C1+C2).
//
// All current tiers satisfy both constraints by construction. If a future
// tier violates either, the Rust exhaustive match in max_runtime_dep() and
// runtime_dep() will force a conscious decision at the addition site.

impl std::fmt::Display for RuntimeDep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(f, "none"),
            Self::ForgeRuntime => write!(f, "sce_forge_runtime"),
            Self::ForgeRuntimeHal => write!(f, "sce_forge_runtime::hal"),
            Self::SceRuntime => write!(f, "sce_runtime"),
        }
    }
}

/// SCE Forge kind — declares what pattern an Extended SCXML document represents.
/// §scxml-3.1 allows foreign namespace attributes on any element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ForgeKind {
    /// Standard W3C SCXML state machine (default, existing pipeline).
    Statechart,
    /// Pure mathematical formula: input -> computation -> output.
    Transform,
    /// Discrete value mapping: enumerated input -> enumerated output.
    Lookup,
    /// Named boolean guard expression.
    Condition,
    /// Byte-level encode/decode with bit-field layout.
    Codec,
    /// Sequential procedure with branching: states + guarded transitions + run-to-completion.
    Procedure,
    /// Range/plausibility/rate-of-change validation.
    Validator,
    /// Signal filtering: moving average, low-pass, debounce.
    Filter,
    /// 1D/2D table interpolation.
    Interpolation,
    /// Periodic/delayed task timing.
    Timer,
    /// Threshold monitoring with hysteresis.
    Observer,
    /// Pure synchronous function with bounded loops and mutable locals
    /// — SCE Protocol-Synthesis RFC §synth-5-A (item A3). Free function emit on
    /// every backend (`#![no_std]`-clean on Rust when no bytes param).
    Algorithm,
    /// Byte-stream link endpoint — SCE Protocol-Synthesis RFC §synth-5-C. MCU-class
    /// kind (RFC §synth-5-J-4): emits only on `(rust, *)` and
    /// `(c11, bare_metal)`. SCE owns the `Link` trait surface in
    /// `sce-link-runtime`; per-OS impls (`sce_link_runtime_lwip`,
    /// `_tokio`, `_qnx`) live downstream.
    Link,
    /// SRAM-placed, DMA-aligned slot table — SCE Protocol-Synthesis RFC §synth-5-E.
    /// Second MCU-class kind (RFC §synth-5-J-4): emits only on `(rust, *)`
    /// and `(c11, bare_metal)`. The slot table carries the
    /// `<sce:slot-count>` / `<sce:slot-size>` / `<sce:section>` /
    /// `<sce:alignment>` / `<sce:dma-channel>` / `<sce:cache-policy>`
    /// schema, the 7-state lifecycle FSM (`free` / `cpu-mut` /
    /// `dma-armed-{tx,rx}` / `dma-busy-{tx,rx}` / `cpu-ref`), and
    /// cache-maintenance pinning routed through the §synth-5-I `<sce:call>`
    /// intrinsic registry.
    BufferPool,
    /// Concurrent execution context driven by a `<sce:link-rx>` source —
    /// SCE Protocol-Synthesis RFC §synth-5-D. Third MCU-class kind (RFC
    /// §synth-5-J-4): emits only on `(rust, *)` (tokio::spawn on AP, cooperative-
    /// scheduler slot on MCU) and `(c11, bare_metal)` (cooperative-
    /// scheduler slot, fixed ring-buffer inbox). The schema carries a
    /// parse-time author guard for `worker/shared-mutable-state`; codegen
    /// is Rust + C11 dual-emit (heapless::spsc / opaque sce_inbox_*
    /// types) with cross-resolution + ordering codes; deploy-aware
    /// `MachineSchedulerConfig` + worker-count validation runs against
    /// deploy.yaml.
    Worker,
    /// Typed container with build-time-declared capacity but runtime-varying
    /// occupancy — SCE Protocol-Synthesis RFC §synth-5-L. zenoh-pico parity
    /// (runtime subscription declare/undeclare + queryable + reassembly
    /// tables) requires this on MCU where heap is forbidden. Six-language
    /// emitter table per §synth-5-J-5 (Rust `heapless::Vec<T, N>` / C11 slot+bitmap
    /// struct / Cpp `std::array<T, N>` + `std::bitset<N>` / Kotlin
    /// `Array<T?>` + `BooleanArray` / Go fixed-array + mask / Python list +
    /// bytearray mask). Parse-time validators cover the two
    /// structure-only codes (`collection/ordering-sorted-requires-
    /// index-by` + `collection/overflow-policy-oldest-wins-requires-ordering-
    /// insertion`); cross-doc element-type resolution + index-by-field
    /// verification + the atomics-import check run as cross-doc
    /// validators; capacity resolves against deploy.yaml and all six
    /// backends emit.
    BoundedCollection,
    /// Closed set of named variants with 1:1 wire-key values.
    /// Distinct from [`Self::Lookup`]
    /// (many-to-one dispatch) by the bijectivity invariant: each
    /// variant's `value` is unique within the document, and the
    /// generated typed enum carries that wire byte verbatim. Surface
    /// form is a top-level `<scxml sce:kind="enum" sce:underlying-type="<int>">`
    /// document with one `<sce:variant name="…" value="…"/>` child per
    /// variant. Per-backend codegen lowers to `enum class : uint8_t`
    /// / `#[repr(u8)] enum` / `IntEnum` / etc. The inline form
    /// (`<sce:enum>` as child of `<scxml>`) is not implemented until a
    /// consumer needs it.
    Enum,
    /// Typed contract for `_event.data` of a named SCXML event (the
    /// 18th forge kind). Maps an event name
    /// (`job.completed`, `task.failed`, …) to a list of typed `<data>`
    /// declarations so the receive-side typecheck can validate
    /// `_event.data.<field>` expressions in transition `cond` attributes
    /// at parse time. Send-side payload validation
    /// (`<send>/<param name="F">`) and mesh cross-machine validation
    /// ride the same shape. Schemaless fallback: events
    /// without an imported EventSchema retain dynamic `_event.data`
    /// behavior. W3C built-in events (`error.*`, `done.invoke.*`,
    /// `done.state.*`) are explicitly excluded — declaring a schema for
    /// these raises `validation/event-schema-on-builtin-event`.
    /// Per-backend payload struct codegen emits a typed
    /// record per backend that references imported Enum kinds by
    /// qualified name via `LangCtx::type_name`; the Enum kind owns
    /// its emitted type, so EventSchema never re-emits enum variants
    /// (the Enum document is the single source of truth).
    EventSchema,
    /// FIFO that hands elements from one execution context to another —
    /// SCE Protocol-Synthesis RFC §synth-5-P. The document states the
    /// contract (element type, how many producers and consumers, the
    /// progress guarantee, and one of three storage modes) and names no
    /// algorithm; the algorithms live once per language in
    /// `sce_forge_runtime::queue`. Distinct from [`Self::BoundedCollection`]
    /// (a table addressed by position, not a FIFO handed between contexts)
    /// and from [`Self::Worker`] (an execution context that owns one inbox).
    /// Emits on Rust only until the other five runtimes land.
    Queue,
    /// The features of a product line and the *requires* order on them —
    /// ADR 0057 §2. A declaration, read by the statecharts that import it
    /// to resolve their `sce:requires` conditions; it emits nothing of its
    /// own on any backend ([`crate::forge::codegen_matrix::KindClass::Declaration`]).
    FeatureModel,
    /// A bounded log that one producer appends to and any number of readers
    /// read, each by a cursor of its own; a full log forgets its oldest entry
    /// and tells the reader that was too slow how many it missed — ADR 0062.
    /// The document states the contract (element type, producer cardinality,
    /// the progress guarantee, the retention) and names no algorithm.
    /// Distinct from [`Self::Queue`] (an entry is consumed by one reader, and a
    /// full queue refuses the writer) and from [`Self::BoundedCollection`] (a
    /// table addressed by position, not a sequence). Parsed and checked on every
    /// backend; no backend lowers it yet, so generation refuses it by name
    /// (`broadcast-log/runtime-missing`).
    BroadcastLog,
    /// A text with typed holes, rendered by one pure function on every
    /// backend — docs/adr/0087, section 3. A hole is a bounded text, a
    /// fixed-width integer or a value of a closed enum; a text hole says
    /// whether it is trusted, and an untrusted one is put between the
    /// document's two fence markers with every marker removed from its value.
    /// The build knows the longest text it renders (`MAX_LEN`), and a
    /// `sce-static` statechart renders it into a variable that holds it with
    /// `<sce:render>`.
    TextTemplate,
    /// A value that is exactly one of several shapes, told apart by a tag of
    /// a closed enum — docs/adr/0092, section 1. The document names the tag's
    /// key and its enum, and one case per variant of that enum, each case a
    /// record of an imported event schema or none. A type of the language
    /// (`union:<alias>`), read by the documents that import it; no backend
    /// lowers it yet, so generation refuses it by name
    /// (`generate/unsupported-feature`).
    Union,
    /// A template of the test profile — docs/adr/0091, section 2;
    /// docs/SCE_TEST_PROFILE.md §11.4. One matcher over a value of the
    /// template's type, with value parameters; a send names a specific one,
    /// a receive branch any one.
    TestTemplate,
    /// A port type of the test profile — docs/adr/0091, section 2;
    /// docs/SCE_TEST_PROFILE.md §11.3. The messages a port of the type
    /// carries, each an imported event schema with its direction.
    TestPortType,
    /// A component type of the test profile — docs/adr/0091, section 2;
    /// docs/SCE_TEST_PROFILE.md §11.5. A `sce-static` statechart, read by
    /// the statechart parser, that declares its ports, timers and module
    /// parameters, sends through its ports and branches on receives and
    /// timeouts.
    TestComponent,
    /// A test configuration — docs/adr/0091, answer 10;
    /// docs/SCE_TEST_PROFILE.md §11.6. The MTC, the PTCs, the ports of the
    /// test system interface, and the `connect` and `map` that join ports.
    TestConfiguration,
    /// A test case — docs/adr/0091, section 2; docs/SCE_TEST_PROFILE.md
    /// §11.7. Names the configuration it runs in; its body is the MTC.
    TestCase,
    /// A test suite — docs/adr/0091, answer 4; docs/SCE_TEST_PROFILE.md
    /// §11.8. Its test cases in run order, each with its guard and its
    /// selection, and the module parameters the components read.
    TestSuite,
    /// What one machine promises — docs/adr/0115, D15: the assumptions of its
    /// environment and the guarantees of the machine under them, each over the
    /// observations a user of the machine makes, with the observers that
    /// remember what a property needs. A declaration, read by `sce-codegen
    /// formal properties`; it emits nothing of its own on any backend
    /// ([`crate::forge::codegen_matrix::KindClass::Declaration`]).
    Properties,
    /// The finite values a search of one machine is made over — docs/adr/0115,
    /// D15: the events that may come from outside and the most that come. It
    /// claims nothing and is no part of the specification. A declaration, read
    /// by `sce-codegen formal properties`; it emits nothing of its own on any
    /// backend.
    Exploration,
    /// A read model — docs/adr/0151, D1: a relational query over bounded keyed
    /// tables (from, join, where, group, select, order) read into a typed plan
    /// the build makes before anything runs, its key inferred, its order total
    /// and every table read through the filter of the viewer's relations (D6);
    /// or a document of relations, the rewrites a viewer's relations are
    /// derived by (D5). Rust is its lane (D11); until the lane lands, and on
    /// every other backend, generation refuses it by name
    /// (`view/backend-unsupported`).
    View,
    /// A recursive group of types — docs/adr/0164, D1: records and unions,
    /// each a member, that may name each other and the types the document
    /// imports. Its meaning is the least fixed point of the equations its
    /// members state, so a value of a member is a finite tree; a use of a
    /// member outside its document states its node bound
    /// (`record:<alias>[B]`, `union:<alias>[B, depth D]`). Read and checked
    /// on every backend; no backend lowers it yet, so generation refuses it by
    /// name (`generate/unsupported-feature`).
    Inductive,
    /// A seam: the boundary below which code is neither generated nor written in
    /// a document — docs/adr/0170, D1: its operations, its abstract state, the
    /// world below it (opaque handles, a world state, the calls the body may
    /// make) and the contract of each, every type of them bounded. Rust and C11
    /// generate its interface (D2); every other backend reads and checks it and
    /// refuses to generate it by name (`generate/unsupported-feature`).
    Seam,
    /// An exact integer function written as TOSA's operator graph over tensors
    /// of static shapes — docs/adr/0177, D1 and D5: its inputs, its outputs and
    /// its operators, whose meaning is the function TOSA 1.1.0's integer
    /// profile defines (D2). Read and checked on every backend; no backend
    /// lowers it yet, so generation refuses it by name
    /// (`generate/unsupported-feature`).
    TensorGraph,
    /// The texts of one message set in one language — docs/adr/0158, D2: a
    /// message in MessageFormat 2 for each case of a union, or each variant of a
    /// closed enum, held to the grammar and to the arguments of its case when
    /// the document is read. Read and checked on every backend; Rust generates
    /// the catalogs of a deployment that states its languages, and every other
    /// backend refuses one by name (`generate/unsupported-feature`).
    MessageCatalog,
}

impl ForgeKind {
    /// The kinds of the test profile (docs/adr/0091, section 2), in
    /// declaration order.
    pub const TEST_PROFILE: &'static [ForgeKind] = &[
        Self::TestTemplate,
        Self::TestPortType,
        Self::TestComponent,
        Self::TestConfiguration,
        Self::TestCase,
        Self::TestSuite,
    ];

    /// Whether a document of this kind belongs to the test profile
    /// (docs/adr/0091): every document of it names `sce-static` as its data
    /// model, and a backend generates one of its kind only once the profile's
    /// runtime lands there for that kind (docs/SCE_TEST_PROFILE.md §11.9).
    pub const fn is_test_profile(&self) -> bool {
        matches!(
            self,
            Self::TestTemplate
                | Self::TestPortType
                | Self::TestComponent
                | Self::TestConfiguration
                | Self::TestCase
                | Self::TestSuite
        )
    }

    /// Whether a document of this kind is read by the statechart parser
    /// (`crate::parser::SCXMLParser`) rather than by a forge kind parser.
    /// A `test-component` is a statechart of the test profile
    /// (docs/SCE_TEST_PROFILE.md §11.5), so it takes the statechart's
    /// pipeline, and every routing question asks here rather than comparing
    /// with [`Self::Statechart`].
    pub const fn reads_as_statechart(&self) -> bool {
        matches!(self, Self::Statechart | Self::TestComponent)
    }

    /// Every legal `sce:kind` attribute value, in declaration order.
    /// Single source of truth for `from_attr()` and any diagnostic
    /// that needs to surface the closed enumeration (e.g. the
    /// `validation/unsupported-kind` candidate list).
    pub const ALL_ATTR_NAMES: &'static [&'static str] = &[
        "statechart",
        "transform",
        "lookup",
        "condition",
        "codec",
        "procedure",
        "validator",
        "filter",
        "interpolation",
        "timer",
        "observer",
        "algorithm",
        "link",
        "buffer-pool",
        "worker",
        "bounded-collection",
        "enum",
        "event-schema",
        "queue",
        "feature-model",
        "broadcast-log",
        "text-template",
        "union",
        "test-template",
        "test-port-type",
        "test-component",
        "test-configuration",
        "test-case",
        "test-suite",
        "properties",
        "exploration",
        "view",
        "inductive",
        "seam",
        "tensor-graph",
        "message-catalog",
    ];

    /// This kind's `sce:kind` attribute value — the inverse of
    /// [`Self::from_attr`].
    ///
    /// Every surface that has to name a kind to a human asks here: the
    /// pseudocode reader's coverage report, the pseudocode renderer's
    /// refusal, and any diagnostic that quotes the kind back. Written as
    /// one `match` on the enum rather than as a lookup into
    /// [`Self::ALL_ATTR_NAMES`], so a variant added to `ForgeKind` stops
    /// the build instead of silently taking its neighbour's name.
    /// `forge_kind_attr_names_round_trip` pins it against `from_attr`
    /// and against that list.
    pub fn as_attr(&self) -> &'static str {
        match self {
            Self::Statechart => "statechart",
            Self::Transform => "transform",
            Self::Lookup => "lookup",
            Self::Condition => "condition",
            Self::Codec => "codec",
            Self::Procedure => "procedure",
            Self::Validator => "validator",
            Self::Filter => "filter",
            Self::Interpolation => "interpolation",
            Self::Timer => "timer",
            Self::Observer => "observer",
            Self::Algorithm => "algorithm",
            Self::Link => "link",
            Self::BufferPool => "buffer-pool",
            Self::Worker => "worker",
            Self::BoundedCollection => "bounded-collection",
            Self::Enum => "enum",
            Self::EventSchema => "event-schema",
            Self::Queue => "queue",
            Self::FeatureModel => "feature-model",
            Self::BroadcastLog => "broadcast-log",
            Self::TextTemplate => "text-template",
            Self::Union => "union",
            Self::TestTemplate => "test-template",
            Self::TestPortType => "test-port-type",
            Self::TestComponent => "test-component",
            Self::TestConfiguration => "test-configuration",
            Self::TestCase => "test-case",
            Self::TestSuite => "test-suite",
            Self::Properties => "properties",
            Self::Exploration => "exploration",
            Self::View => "view",
            Self::Inductive => "inductive",
            Self::Seam => "seam",
            Self::TensorGraph => "tensor-graph",
            Self::MessageCatalog => "message-catalog",
        }
    }

    /// Parse from `sce:kind` attribute value. Returns `None` for unknown kinds.
    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "statechart" => Some(Self::Statechart),
            "transform" => Some(Self::Transform),
            "lookup" => Some(Self::Lookup),
            "condition" => Some(Self::Condition),
            "codec" => Some(Self::Codec),
            "procedure" => Some(Self::Procedure),
            "validator" => Some(Self::Validator),
            "filter" => Some(Self::Filter),
            "interpolation" => Some(Self::Interpolation),
            "timer" => Some(Self::Timer),
            "observer" => Some(Self::Observer),
            "algorithm" => Some(Self::Algorithm),
            "link" => Some(Self::Link),
            "buffer-pool" => Some(Self::BufferPool),
            "worker" => Some(Self::Worker),
            "bounded-collection" => Some(Self::BoundedCollection),
            "enum" => Some(Self::Enum),
            "event-schema" => Some(Self::EventSchema),
            "queue" => Some(Self::Queue),
            "feature-model" => Some(Self::FeatureModel),
            "broadcast-log" => Some(Self::BroadcastLog),
            "text-template" => Some(Self::TextTemplate),
            "union" => Some(Self::Union),
            "test-template" => Some(Self::TestTemplate),
            "test-port-type" => Some(Self::TestPortType),
            "test-component" => Some(Self::TestComponent),
            "test-configuration" => Some(Self::TestConfiguration),
            "test-case" => Some(Self::TestCase),
            "test-suite" => Some(Self::TestSuite),
            "properties" => Some(Self::Properties),
            "exploration" => Some(Self::Exploration),
            "view" => Some(Self::View),
            "inductive" => Some(Self::Inductive),
            "seam" => Some(Self::Seam),
            "tensor-graph" => Some(Self::TensorGraph),
            "message-catalog" => Some(Self::MessageCatalog),
            _ => None,
        }
    }

    /// Whether this kind can appear inline within a statechart `<data>` element.
    /// Only stateless kinds are inline-eligible.
    pub fn is_inline_eligible(&self) -> bool {
        // RFC §synth-5-A: Algorithm emits a free function (stateless) but is
        // a top-level kind imported via `<sce:import>` rather than
        // inlined into a statechart `<data>` element. Future RFC
        // revisions may flip this when an inline-Algorithm consumer
        // appears; today every fixture imports.
        matches!(
            self,
            Self::Transform | Self::Lookup | Self::Condition | Self::Codec
        )
    }

    /// Whether this kind generates a struct/class with instance methods.
    /// Struct-based kinds need member variables when imported cross-file.
    /// Pure-function kinds (transform, lookup, condition) generate free functions
    /// and only need include/import statements, not member declarations.
    pub fn needs_instance(&self) -> bool {
        match self {
            Self::Codec | Self::Validator | Self::Procedure => true,
            Self::Filter | Self::Observer | Self::Timer => true,
            Self::Transform | Self::Lookup | Self::Condition => false,
            Self::Interpolation => false,
            Self::Statechart => false,
            // RFC §synth-5-A: Algorithm is a free function — no instance state.
            Self::Algorithm => false,
            // RFC §synth-5-C: Link emits a struct that owns an `impl Link`
            // driver and routes RX/TX through the framer codec. The
            // generated module exposes a constructor that the consumer
            // wires to a downstream `sce_link_runtime_<os>` impl.
            Self::Link => true,
            // RFC §synth-5-E: BufferPool emits a struct owning a fixed-size
            // slot table with the 7-state lifecycle FSM, phantom-typed
            // `Slot<state>` API + IR-level borrow check.
            // Acquire/return surface lives
            // on the struct, not as free functions.
            Self::BufferPool => true,
            // RFC §synth-5-D: Worker emits a struct owning an SPSC inbox
            // (heapless::spsc on Rust; opaque sce_inbox_{producer,
            // consumer}_t handle pair on C11). The inbox storage + head/
            // tail indices are instance state of the generated struct.
            Self::Worker => true,
            // RFC §synth-5-L: BoundedCollection emits a typed
            // fixed-capacity container — Rust `heapless::Vec<T, N>` /
            // Cpp `std::array<T, N>` + `std::bitset<N>` / Kotlin
            // `Array<T?>` + `BooleanArray` / Go fixed array + mask /
            // Python list + bytearray mask / C11 slot+bitmap struct.
            // The slot table, occupancy mask, and generation counters
            // are instance state of the generated struct.
            Self::BoundedCollection => true,
            // Enum is a typed vocabulary
            // declaration — codegen emits a type definition
            // (`enum class` / `#[repr] enum` / `IntEnum` / etc.) not
            // a struct instance. No runtime state.
            Self::Enum => false,
            // EventSchema is parse-time metadata
            // — a typed contract for `_event.data` of a named event.
            // Codegen emits a per-backend payload struct
            // (`struct <Schema>Payload` etc.) that downstream consumers
            // construct or destructure at the `<send>/<param>` site;
            // the schema document itself carries no runtime instance.
            Self::EventSchema => false,
            // RFC §synth-5-P: a Queue is the storage and the two handles
            // that reach it, owned by whoever constructs it, so it has
            // instance state.
            Self::Queue => true,
            // A feature model emits nothing, so nothing of it is held.
            Self::FeatureModel => false,
            // ADR 0062: a log is the ring, the producer's handle and the
            // readers' cursors, owned by whoever constructs it, so it has
            // instance state.
            Self::BroadcastLog => true,
            // docs/adr/0087, section 3.1: a template is a pure function of its
            // holes, rendered anew on each call.
            Self::TextTemplate => false,
            // docs/adr/0092, section 7: a union is a value type, held by
            // whoever holds a value of it; the document has no instance.
            Self::Union => false,
            // docs/adr/0091: no importer holds a document of the test profile
            // as an instance: a template's unit is functions, a component is
            // created by the runtime (docs/SCE_TEST_PROFILE.md §4.9), and the
            // tables of the other kinds are functions that return data
            // (§12.2).
            Self::TestTemplate
            | Self::TestPortType
            | Self::TestComponent
            | Self::TestConfiguration
            | Self::TestCase
            | Self::TestSuite => false,
            // docs/adr/0115, D15: the documents of a formal judgement emit
            // nothing, so nothing of them is held.
            Self::Properties | Self::Exploration => false,
            // docs/adr/0151, D9: a view's value is held by the machine whose
            // variable it is, and its document is never held as an instance.
            Self::View => false,
            // docs/adr/0164, D5: a value of a member is held in an arena by
            // whoever holds the value; the document declares types and has no
            // instance.
            Self::Inductive => false,
            // docs/adr/0170, D2: a seam's implementation is a type of its
            // deployment's, held by whoever constructs it through `init`; the
            // document declares its interface and has no instance of its own.
            Self::Seam => false,
            // docs/adr/0177, D2: a tensor graph is a function, and its document
            // has no instance.
            Self::TensorGraph => false,
            // docs/adr/0158, D5: a catalog is data the host formats by.
            Self::MessageCatalog => false,
        }
    }

    /// Conservative (worst-case) runtime dependency for this kind.
    ///
    /// Returns the maximum `RuntimeDep` tier the kind can require. For kinds
    /// whose dependency varies by document content (e.g. Procedure L1 vs L2),
    /// this returns the upper bound. Use `ForgeDocument::runtime_dep()` for
    /// a precise answer after parsing.
    pub fn max_runtime_dep(&self) -> RuntimeDep {
        match self {
            Self::Transform | Self::Condition | Self::Codec | Self::Validator => RuntimeDep::None,
            // Lookup: string output = None (enum dispatch), numeric = ForgeRuntime.
            // Procedure: L1 = None, L2 = ForgeRuntime.
            // Upper bound for both is ForgeRuntime.
            Self::Lookup | Self::Procedure => RuntimeDep::ForgeRuntime,
            Self::Filter | Self::Interpolation | Self::Observer => RuntimeDep::ForgeRuntime,
            Self::Timer => RuntimeDep::ForgeRuntimeHal,
            Self::Statechart => RuntimeDep::SceRuntime,
            // RFC §synth-5-A: Algorithm bottom-outs to language-native loops
            // and locals, no helper crate. `#![no_std]`-clean on Rust
            // when no `bytes` parameter. The upper bound is ForgeRuntime:
            // a `may-fail` algorithm calls its checked arithmetic helpers
            // (SCE_FORGE.md §3.4.1), and one that returns a text its bound's.
            Self::Algorithm => RuntimeDep::ForgeRuntime,
            // RFC §synth-5-C: Link's generated code depends on the `Link`
            // trait surface owned by SCE's `sce-link-runtime` crate.
            // No SCE-side runtime dependency tier captures "downstream
            // crate" — the trait surface is contract, the impl lives
            // downstream. Tier `None` is honest at the SCE level.
            Self::Link => RuntimeDep::None,
            // RFC §synth-5-E: BufferPool ships a self-contained slot table
            // — no runtime helper crate dependency. The IR-level
            // borrow check is codegen-time; cache-maintenance pinning
            // routes through §synth-5-I
            // intrinsics, themselves contracts not runtime helpers.
            // SCE-side tier `None` matches Link's stance.
            Self::BufferPool => RuntimeDep::None,
            // RFC §synth-5-D: Worker uses `heapless::spsc` on Rust (third-party
            // crate, not SCE-side helper) and bare ring-buffer + atomics
            // intrinsics on C11. The atomic ordering intrinsics come
            // through §synth-5-I `<sce:extern>` whitelist (`sce_intrinsics_runtime`
            // baseline); the SCE-side helper-crate tier is `None`.
            Self::Worker => RuntimeDep::None,
            // RFC §synth-5-L: BoundedCollection lowers to a
            // self-contained slot table per backend (no SCE-side helper
            // crate) — `heapless` is a third-party Rust crate, the
            // C11/Cpp/Kotlin/Go/Python forms use language-builtin
            // primitives only. The cross-backend parity contract
            // (§synth-6.2.6) is codegen-time, not a runtime helper. Tier
            // `None` matches BufferPool's stance.
            Self::BoundedCollection => RuntimeDep::None,
            // Enum lowers to a pure type
            // declaration per backend — no helper crate dependency.
            Self::Enum => RuntimeDep::None,
            // EventSchema's codegen
            // emits a per-backend payload struct with primitive /
            // bool / string / bytes / typed-Enum fields. No SCE-side
            // runtime helper crate (the typed-Enum fields reference
            // the Enum kind's emitted type by qualified name; no
            // shared runtime). Tier `None` matches Enum's stance.
            Self::EventSchema => RuntimeDep::None,
            // RFC §synth-5-P: the algorithms live once per language in
            // `sce_forge_runtime::queue` (SCE_FORGE.md §2.1), so the
            // generated type names a runtime type.
            Self::Queue => RuntimeDep::ForgeRuntime,
            // A declaration emits nothing, so it depends on nothing.
            Self::FeatureModel => RuntimeDep::None,
            // ADR 0062: the algorithm lives once per language in that
            // language's forge runtime, as the queue's does.
            Self::BroadcastLog => RuntimeDep::ForgeRuntime,
            // docs/adr/0087, section 3.1: the removal of the fence markers from
            // an untrusted hole's value lives once per language in that
            // language's forge runtime; a template with no untrusted hole calls
            // nothing of it.
            Self::TextTemplate => RuntimeDep::ForgeRuntime,
            // docs/adr/0092, section 7: a union's unit is a sum type of the
            // language's own, which names nothing of a runtime.
            Self::Union => RuntimeDep::None,
            // docs/SCE_TEST_PROFILE.md §12.3: a test component's machine is a
            // statechart's, built on the SCE runtime as a statechart is; the
            // runtime that drives it (`sce/include/test/`,
            // `sce_rust_runtime::test` in Rust, `com.sce.runtime.test` in
            // Kotlin, the package `testprofile` of `sce-go-runtime` in Go,
            // `sce_runtime.testprofile` in Python, `sce/test/` of the C11
            // runtime and the library `SceTestProfile` of the Swift runtime)
            // ships with SCE's runtime and is no forge tier. The tables of a
            // configuration, a test case and a suite (§12.2) name the machines
            // of the components they run, and the profile's runtime and runner.
            Self::TestComponent | Self::TestConfiguration | Self::TestCase | Self::TestSuite => {
                RuntimeDep::SceRuntime
            }
            // docs/SCE_TEST_PROFILE.md §11.9, §12.2, §12.5: a template's unit
            // names the test profile's runtime, part of the SCE runtime: the
            // canonical form of a message in the test log, written by the unit
            // of a template over a record, and on C++ the length of a text
            // (`sce/include/test/`). The upper bound is therefore the SCE
            // runtime; a template over another type names none
            // (`ForgeDocument::runtime_dep`).
            Self::TestTemplate => RuntimeDep::SceRuntime,
            // A port type writes no file.
            Self::TestPortType => RuntimeDep::None,
            // A declaration emits nothing, so it depends on nothing.
            Self::Properties | Self::Exploration => RuntimeDep::None,
            // docs/adr/0151, D4: the operators are written once, in the forge
            // runtime's `view` module, and a view's code is the circuit that
            // connects them.
            Self::View => RuntimeDep::ForgeRuntime,
            // docs/adr/0164, D13: no backend lowers an inductive document yet,
            // so it emits nothing and depends on nothing.
            Self::Inductive => RuntimeDep::None,
            // docs/adr/0170, D2: an interface, its types and its prototypes, which
            // call nothing; a byte string's buffer is the one a `sce-static`
            // machine holds, as an event schema's is.
            Self::Seam => RuntimeDep::None,
            // docs/adr/0177, D7: a graph whose function checks its inputs at
            // its entry reports a refusal as the forge runtime's algorithm
            // failure; one that checks nothing computes on arrays alone
            // (`ForgeDocument::runtime_dep`).
            Self::TensorGraph => RuntimeDep::ForgeRuntime,
            // docs/adr/0158, D5: the unit of a message set holds plans the forge
            // runtime's `message_text` writes a text by.
            Self::MessageCatalog => RuntimeDep::ForgeRuntime,
        }
    }

    /// Whether this kind is currently implemented and supported.
    pub fn is_supported(&self) -> bool {
        matches!(
            self,
            Self::Statechart
                | Self::Transform
                | Self::Lookup
                | Self::Condition
                | Self::Codec
                | Self::Validator
                | Self::Procedure
                | Self::Filter
                | Self::Interpolation
                | Self::Timer
                | Self::Observer
                | Self::Algorithm
                | Self::Link
                | Self::BufferPool
                | Self::Worker
                | Self::BoundedCollection
                | Self::Enum
                | Self::EventSchema
                | Self::Queue
                | Self::FeatureModel
                | Self::BroadcastLog
                | Self::TextTemplate
                | Self::Union
                | Self::TestTemplate
                | Self::TestPortType
                | Self::TestComponent
                | Self::TestConfiguration
                | Self::TestCase
                | Self::TestSuite
                | Self::Properties
                | Self::Exploration
                | Self::View
                | Self::Inductive
                | Self::Seam
                | Self::TensorGraph
                | Self::MessageCatalog
        )
    }
}

impl std::fmt::Display for ForgeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Statechart => write!(f, "statechart"),
            Self::Transform => write!(f, "transform"),
            Self::Lookup => write!(f, "lookup"),
            Self::Condition => write!(f, "condition"),
            Self::Codec => write!(f, "codec"),
            Self::Procedure => write!(f, "procedure"),
            Self::Validator => write!(f, "validator"),
            Self::Filter => write!(f, "filter"),
            Self::Interpolation => write!(f, "interpolation"),
            Self::Timer => write!(f, "timer"),
            Self::Observer => write!(f, "observer"),
            Self::Algorithm => write!(f, "algorithm"),
            Self::Link => write!(f, "link"),
            Self::BufferPool => write!(f, "buffer-pool"),
            Self::Worker => write!(f, "worker"),
            Self::BoundedCollection => write!(f, "bounded-collection"),
            Self::Enum => write!(f, "enum"),
            Self::EventSchema => write!(f, "event-schema"),
            Self::Queue => write!(f, "queue"),
            Self::FeatureModel => write!(f, "feature-model"),
            Self::BroadcastLog => write!(f, "broadcast-log"),
            Self::TextTemplate => write!(f, "text-template"),
            Self::Union => write!(f, "union"),
            Self::TestTemplate => write!(f, "test-template"),
            Self::TestPortType => write!(f, "test-port-type"),
            Self::TestComponent => write!(f, "test-component"),
            Self::TestConfiguration => write!(f, "test-configuration"),
            Self::TestCase => write!(f, "test-case"),
            Self::TestSuite => write!(f, "test-suite"),
            Self::Properties => write!(f, "properties"),
            Self::Exploration => write!(f, "exploration"),
            Self::View => write!(f, "view"),
            Self::Inductive => write!(f, "inductive"),
            Self::Seam => write!(f, "seam"),
            Self::TensorGraph => write!(f, "tensor-graph"),
            Self::MessageCatalog => write!(f, "message-catalog"),
        }
    }
}

// ── Cross-language type system ─────────────────────────────────

/// Reference to an imported `sce:kind="enum"` document, carried as the
/// payload of [`SceType::Enum`].
/// Fields may declare `sce:type="enum:<alias>"`, which parses into
/// `SceType::Enum(EnumRef { alias: "<alias>".into() })`. The alias is
/// resolved against the surrounding document's `<sce:import>` table by
/// the cross-kind binding pass so the underlying integer type can be
/// looked up at validation / codegen time.
///
/// `EnumRef` is a named struct rather than a bare `String` so future
/// extensions (cached resolved underlying type, source-line tracking
/// for the `enum:` token, etc.) can be added without churning every
/// callsite that pattern-matches `SceType::Enum`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct EnumRef {
    /// Import alias declared on the surrounding document's
    /// `<sce:import alias="…">` element. Cross-kind binding pass
    /// resolves this against the imports table to find the underlying
    /// [`EnumModel`] and consult its `underlying_type`.
    pub alias: String,
}

/// Canonical SCE type — used in `sce:type` attributes.
/// Language-specific mappings are in the generator module (SRP).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SceType {
    Uint8,
    Uint16,
    Uint32,
    Uint64,
    Int8,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Bool,
    String,
    Bytes,
    /// Enum-typed value drawn from an imported `sce:kind="enum"`
    /// document. Surface form
    /// `sce:type="enum:<alias>"`. The lattice rule is:
    /// `Enum(E) ⊑ E.underlying_type` (e.g. `Enum(E) ⊑ Uint8` when E's
    /// `sce:underlying-type="uint8"`), and cross-type comparison
    /// `Enum(E) == 0x11` lowers to the underlying integer comparison
    /// after cross-kind resolution. Per-backend codegen
    /// emits language-native typed enums (`enum class : uint8_t`,
    /// `#[repr(u8)] enum`, `IntEnum`, …). At the IR level
    /// `is_unsigned()` / `int_bit_width()` / etc. return
    /// `false` / `None` and callers that need the underlying type
    /// must resolve via the cross-kind binding pass first.
    #[serde(rename = "enum")]
    Enum(EnumRef),
}

impl SceType {
    /// The type with its enum, if it is one, named by `name` in place of the
    /// alias it is written with ([`EntryType::naming_enums`]).
    pub fn naming_enum(&self, name: &dyn Fn(&str) -> String) -> SceType {
        match self {
            SceType::Enum(reference) => SceType::Enum(EnumRef {
                alias: name(&reference.alias),
            }),
            other => other.clone(),
        }
    }

    /// Every scalar `sce:type` value, in declaration order — the closed
    /// set a refusal of an unknown type offers as its candidates.
    ///
    /// `enum:<alias>` is legal too, but it is a form whose alias the
    /// document chooses, not a value that can be listed. ⚠ The refusal
    /// sites used to type this list out by hand, and two of them had lost
    /// `uint64` and `int64` (measured 2026-09-21).
    /// `sce_type_scalar_attr_names_round_trip` pins it against
    /// [`Self::from_attr`] and [`Self::as_attr`].
    pub const SCALAR_ATTR_NAMES: &'static [&'static str] = &[
        "uint8", "uint16", "uint32", "uint64", "int8", "int16", "int32", "int64", "float32",
        "float64", "bool", "string", "bytes",
    ];

    /// [`Self::SCALAR_ATTR_NAMES`] as owned strings, for a candidate list.
    pub fn scalar_attr_names() -> Vec<String> {
        Self::scalar_attr_names_where(|_| true)
    }

    /// The scalar `sce:type` values whose type satisfies `keep` — the
    /// candidates for a position that admits only some of them (a flags
    /// carrier's unsigned types, say). Derived from the one list, so a
    /// position's set cannot name a type the language lacks.
    pub fn scalar_attr_names_where(keep: impl Fn(&SceType) -> bool) -> Vec<String> {
        Self::SCALAR_ATTR_NAMES
            .iter()
            .filter(|name| Self::from_attr(name).is_some_and(|ty| keep(&ty)))
            .map(|s| (*s).to_string())
            .collect()
    }

    pub fn from_attr(s: &str) -> Option<Self> {
        // `sce:type="enum:<alias>"` parses to
        // `SceType::Enum(EnumRef { alias })`. The alias must be
        // non-empty; whitespace-only or empty payloads return None
        // here so the diagnostic surfaces as "unknown sce:type" rather
        // than as a downstream import-resolution failure with no
        // alias to dereference.
        if let Some(alias) = s.strip_prefix("enum:") {
            let alias = alias.trim();
            if alias.is_empty() {
                return None;
            }
            return Some(Self::Enum(EnumRef {
                alias: alias.to_string(),
            }));
        }
        match s {
            "uint8" => Some(Self::Uint8),
            "uint16" => Some(Self::Uint16),
            "uint32" => Some(Self::Uint32),
            "uint64" => Some(Self::Uint64),
            "int8" => Some(Self::Int8),
            "int16" => Some(Self::Int16),
            "int32" => Some(Self::Int32),
            "int64" => Some(Self::Int64),
            "float32" => Some(Self::Float32),
            "float64" => Some(Self::Float64),
            "bool" => Some(Self::Bool),
            "string" => Some(Self::String),
            "bytes" => Some(Self::Bytes),
            _ => None,
        }
    }

    /// The canonical `sce:type` spelling — the exact inverse of
    /// [`SceType::from_attr`], so a type read from a document and written
    /// back into a diagnostic reads the way the author typed it.
    ///
    /// ⚠ It lives HERE, next to `from_attr`, because the two must move
    /// together: a variant added to this enum is a variant `from_attr`
    /// must accept and this must spell, and the compiler says so for
    /// both only while they share a file. Two private copies had grown
    /// in `cross_kind_check` and `event_schema_check`, which is how a
    /// fourteenth variant gets three spellings and two of them are the
    /// one nobody updated.
    ///
    /// Returns `String` rather than `&'static str` for the
    /// `Enum(EnumRef)` arm, whose spelling carries the import alias.
    pub fn as_attr(&self) -> String {
        match self {
            Self::Uint8 => "uint8".to_string(),
            Self::Uint16 => "uint16".to_string(),
            Self::Uint32 => "uint32".to_string(),
            Self::Uint64 => "uint64".to_string(),
            Self::Int8 => "int8".to_string(),
            Self::Int16 => "int16".to_string(),
            Self::Int32 => "int32".to_string(),
            Self::Int64 => "int64".to_string(),
            Self::Float32 => "float32".to_string(),
            Self::Float64 => "float64".to_string(),
            Self::Bool => "bool".to_string(),
            Self::String => "string".to_string(),
            Self::Bytes => "bytes".to_string(),
            Self::Enum(r) => format!("enum:{}", r.alias),
        }
    }

    /// Unsigned integer types (uint8..uint64).
    pub fn is_unsigned(&self) -> bool {
        matches!(
            self,
            Self::Uint8 | Self::Uint16 | Self::Uint32 | Self::Uint64
        )
    }

    /// Signed integer types (int8..int64).
    pub fn is_signed(&self) -> bool {
        matches!(self, Self::Int8 | Self::Int16 | Self::Int32 | Self::Int64)
    }

    /// Floating-point types (float32, float64).
    pub fn is_float(&self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    /// Whether every backend orders two values of this type alike, by their
    /// value: an integer, and an enumeration by its underlying value. A float
    /// is not (a NaN is ordered by none), nor a boolean, a text or a byte
    /// string, which the backends order differently or not at all (a text by
    /// its UTF-8 bytes in one and by its UTF-16 units in another). A
    /// collection under `sorted-by(index-by)` is sorted by such a key
    /// (docs/adr/0154, item 7 of its amendment).
    pub fn is_ordered_alike_on_every_backend(&self) -> bool {
        match self {
            Self::Uint8
            | Self::Uint16
            | Self::Uint32
            | Self::Uint64
            | Self::Int8
            | Self::Int16
            | Self::Int32
            | Self::Int64
            | Self::Enum(_) => true,
            Self::Float32 | Self::Float64 | Self::Bool | Self::String | Self::Bytes => false,
        }
    }

    /// Bit width for fixed-width integer types — used by the RFC §synth-5-B
    /// flags primitive to bound `<sce:flag bit="N"/>` against the carrier
    /// type's domain. Returns `None` for non-integer types (float / bool /
    /// string / bytes), where bit-positioned flags have no meaning.
    pub fn int_bit_width(&self) -> Option<u32> {
        match self {
            Self::Uint8 | Self::Int8 => Some(8),
            Self::Uint16 | Self::Int16 => Some(16),
            Self::Uint32 | Self::Int32 => Some(32),
            Self::Uint64 | Self::Int64 => Some(64),
            _ => None,
        }
    }

    /// Inclusive `(min, max)` value range of a fixed-width integer type,
    /// as mathematical integers. `None` for non-integer types.
    ///
    /// The single place the Enum kind's admissible variant values are
    /// defined. `parser::parse_enum` range-checks each `<sce:variant>`
    /// against it at parse time and
    /// `event_schema_check::value_fits_underlying` narrows comparison
    /// literals against the same answer — two checks that must agree by
    /// construction, since a value the parser accepted and the narrowing
    /// layer then rejected would make a well-formed document
    /// un-comparable against its own variants.
    ///
    /// `i128` is the narrowest carrier holding both `u64::MAX` and
    /// `i64::MIN`, so no legal range is truncated here.
    pub fn int_value_range(&self) -> Option<(i128, i128)> {
        let bits = self.int_bit_width()?;
        Some(if self.is_signed() {
            let half = 1i128 << (bits - 1);
            (-half, half - 1)
        } else {
            (0, (1i128 << bits) - 1)
        })
    }

    /// Integer or floating-point — the types arithmetic, bounds and
    /// physical quantities are defined over.
    pub fn is_numeric(&self) -> bool {
        self.is_unsigned() || self.is_signed() || self.is_float()
    }

    /// `text` as a value this type holds, or the rule it breaks.
    ///
    /// ⚠ ONE reading of a typed numeric literal for every attribute that
    /// carries one — a validator bound, a retained initial value, a test
    /// vector's expected value. Four sites parsed integers their own way
    /// (hex here, binary there, decimal only in a third) and two of them
    /// never held the value to the type, so `value="300"` passed for a
    /// `uint8` and was narrowed to 44 downstream (measured 2026-09-21).
    ///
    /// The `Err` is the rule a legal value satisfies, phrased to stand as
    /// a diagnostic's `expected`.
    pub fn numeric_literal(&self, text: &str) -> Result<NumericLiteral, String> {
        if let Some((lo, hi)) = self.int_value_range() {
            let rule = || format!("an integer in {lo}..={hi} ({})", self.as_attr());
            return match parse_int_literal(text.trim()) {
                Some(n) if n >= lo && n <= hi => Ok(NumericLiteral::Int(n)),
                _ => Err(rule()),
            };
        }
        if self.is_float() {
            // A `float32` bound is emitted as an `f32` literal, and one past
            // `f32::MAX` is a compile error in Rust (`overflowing_literals`
            // is deny-by-default) — finite as an `f64` is not enough.
            let fits = |v: f64| match self {
                Self::Float32 => (v as f32).is_finite(),
                _ => v.is_finite(),
            };
            return match text.trim().parse::<f64>() {
                Ok(v) if fits(v) => Ok(NumericLiteral::Float(v)),
                _ => Err(format!(
                    "a finite decimal number within {}'s range",
                    self.as_attr()
                )),
            };
        }
        Err(format!(
            "a numeric type; this position is declared {}",
            self.as_attr()
        ))
    }
}

/// A numeric literal read against a declared type by
/// [`SceType::numeric_literal`] — already within that type's range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumericLiteral {
    /// An integer; `i128` holds every value of every integer type.
    Int(i128),
    /// A finite floating-point value.
    Float(f64),
}

impl NumericLiteral {
    /// The value spelled as source every backend reads the same way: an
    /// integer in decimal, a float always with a decimal point or an
    /// exponent — so `10` on a `float64` becomes `10.0`, which Rust accepts
    /// where it refuses an integer literal, and `0b101` becomes `5`, which
    /// C11 has no spelling for.
    pub fn to_source(self) -> String {
        match self {
            Self::Int(n) => n.to_string(),
            // `{:?}` is Rust's round-trip spelling of an f64, and it always
            // carries a `.` or an `e` (`10.0`, `0.1`, `1e21`).
            Self::Float(v) => format!("{v:?}"),
        }
    }

    /// Whether the value lies above zero.
    pub fn is_positive(self) -> bool {
        match self {
            Self::Int(n) => n > 0,
            Self::Float(v) => v > 0.0,
        }
    }
}

/// Two literals read against ONE type order exactly. ⚠ Comparing them as
/// `f64` does not: a `uint64` minimum of 2^53 + 1 and a maximum of 2^53
/// round to the same double, and the crossed pair read as equal. Literals
/// of different kinds were read against different types and have no order.
impl PartialOrd for NumericLiteral {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Self::Int(a), Self::Int(b)) => a.partial_cmp(b),
            (Self::Float(a), Self::Float(b)) => a.partial_cmp(b),
            _ => None,
        }
    }
}

/// An integer literal as an `sce:` attribute writes one: an optional `-`,
/// then a `0x` hex, `0b` binary or decimal magnitude. `None` when the text
/// is not an integer at all; whether the value fits a type is
/// [`SceType::numeric_literal`]'s question.
///
/// The sign is applied to the magnitude rather than parsed as part of it,
/// so `-0x80` reads the way an author writing an int8 boundary expects.
/// `i128` holds every legal carrier's range, so the parse itself cannot
/// overflow for any value a type could accept.
pub fn parse_int_literal(text: &str) -> Option<i128> {
    let (negative, magnitude) = match text.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, text),
    };
    let (radix, digits) = if let Some(hex) = magnitude
        .strip_prefix("0x")
        .or_else(|| magnitude.strip_prefix("0X"))
    {
        (16, hex)
    } else if let Some(bin) = magnitude
        .strip_prefix("0b")
        .or_else(|| magnitude.strip_prefix("0B"))
    {
        (2, bin)
    } else {
        (10, magnitude)
    };
    // `from_str_radix` reads a sign of its own, so a second one (`--1`,
    // `-+1`) and one behind a prefix (`0x-5`, `0x+5`) would slip through as
    // part of the digits. The only signs this grammar has are the leading
    // `-` above and a lone `+` on a decimal, which `parse::<i128>` has
    // always accepted and stays so.
    if digits.starts_with('-') || (digits.starts_with('+') && (negative || radix != 10)) {
        return None;
    }
    let parsed = i128::from_str_radix(digits, radix).ok()?;
    Some(if negative { -parsed } else { parsed })
}

// ── Cycle ──────────────────────────────────────────────────────

/// An ORDERED sequence of named alternatives, each present only when its
/// condition holds — `<sce:cycle id="…" of="<enum alias>">` with a
/// `<sce:step name="…" when="…"/>` per alternative.
///
/// ⚠ WHY THE ORDER LIVES HERE AND NOT IN THE ENUM. The obvious design
/// was to walk the imported enum's declaration order and skip the
/// unavailable variants — no new element, one intrinsic. It is wrong,
/// and measurably so. In surveyed material a prose specification and the
/// platform value space it draws on listed the SAME seven alternatives in
/// two different orders: they agreed on the first three, and one variant
/// that the specification put FOURTH the value space declared LAST. So
/// "the next alternative" would have been silently wrong in a way a
/// shallow fixture cannot see — the two orders share a prefix, which is
/// exactly the shape a small example fails to distinguish.
///
/// ⚠ The shape of the disagreement is the measurement and it stays; the
/// variant names are the surveyed document's identity and do not, the
/// same split `requirement_manifest` already draws when it keeps its
/// marker counts and withholds the standard they were counted over.
///
/// The two are different facts. A value space says WHICH values exist; a
/// cycle says IN WHAT ORDER a user walks them, and that order is the
/// specification's to state. Reading one off the other is a layer
/// confusion that happens to be invisible until the two disagree.
///
/// ⚠⚠ THE STEPS ARE A SUBSET, deliberately. A value space usually holds
/// values that are not stops on the cycle at all — an `OFF`, an
/// `INVALID`, a `MAX` sentinel. Requiring every variant to appear would
/// force an author to invent conditions for values that are not
/// alternatives.
///
/// ⚠⚠⚠ THE CONDITION SITS ON THE STEP because that is how the source
/// notation writes it: one table whose rows are the alternatives in
/// order, each row carrying the condition under which it is present. An
/// earlier design passed availability in as a bitmask built by the
/// caller, which made the author write bit positions by hand — positions
/// that only mean anything relative to this list, declared in another
/// file. Putting the condition on the step removes the mask, the
/// positions, and the chance for them to drift apart.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Cycle {
    /// Document-unique name. Expressions reach the cycle by this id, and
    /// one value space may carry SEVERAL cycles — the surveyed material
    /// has two lists over overlapping alternatives, with one name
    /// appearing on both.
    pub id: String,
    /// The `<sce:import kind="enum">` alias whose variants the steps
    /// draw from. Every step's `name` is checked against it, which is
    /// what makes a misspelled alternative a build failure rather than a
    /// stop nobody can reach.
    pub of: String,
    /// The alternatives, in the order the document states.
    pub steps: Vec<CycleStep>,
    /// 1-based source line of the `<sce:cycle>` element. Populated by
    /// `parse_cycles` so post-loop validators -- `cycle_check`, whose node
    /// is long out of scope by the time it runs -- can anchor a diagnostic
    /// at the offending element instead of at the document.
    ///
    /// ⚠ Without it the rejection names a file and no line, and a consumer
    /// holding `actual` has only a whole-file search left. On the corpus
    /// that found this the token occurred FOUR times, so the wire handed
    /// over a repair and four places it might belong. Skipped from
    /// serialization to keep the manifest wire byte-stable, the way every
    /// other `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// One stop on a [`Cycle`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CycleStep {
    /// A variant of the cycle's value space.
    pub name: String,
    /// The condition under which this stop is present, as an expression
    /// over the document's own fields. `None` means always present —
    /// the common case for a cycle whose membership is fixed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The `when` attribute as written and where, so a refusal of the
    /// condition — which reaches the checks spliced into a `cycle_*` call's
    /// expansion — is placed on the step that wrote it. Not part of the IR.
    #[serde(skip)]
    pub when_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

// ── Retention ──────────────────────────────────────────────────
//
// A field whose value OUTLIVES the program that computes it is written
// `sce:retain="<scope>"` with `sce:initial="<value>"`. The two are
// carried as two fields of [`ForgeField`], each the attribute as the
// author wrote it, rather than as one record: `sce:initial` is the
// field's value before anything has ever written it, which is a fact
// about the FIELD, and a store is only one of the things that can ask
// for it.
//
// ⚠ WHAT SCE DOES AND DOES NOT DO HERE. SCE cannot implement
// persistence: where a value is kept between runs is the host's
// business (an EEPROM page, a config file, a key-value store). What SCE
// does is DECLARE it, CHECK the one thing it can check, and CARRY it
// into the AST so the host knows what to provision. The same division
// `sce:quantity` already uses: the document states the physics, the
// tree checks the arithmetic, the platform supplies the sensor.
//
// ⚠⚠ THE SCOPE IS OPAQUE, AND THAT IS THE GENERAL PART. The
// measurement that prompted this surface is automotive — a value that
// survives ignition-off, and one that survives battery removal — but
// `sce:retain="battery"` would put one domain's vocabulary in a
// general tool. So SCE never interprets the scope: it records the
// label, and a domain adapter decides what labels mean, exactly as
// `sce:req` keeps requirement ids opaque because two spellings that
// normalise together are two requirements to the document that issued
// them.
//
// ⚠⚠⚠ THE PAIR IS REQUIRED IN BOTH DIRECTIONS, and that is the part
// worth the most. A retained field with no initial value has undefined
// behaviour on the first run, before anything has ever been stored —
// exactly the silent gap this tree refuses elsewhere. An initial value
// with no retention is meaningless: an ordinary field is computed
// afresh every cycle, so nothing ever reads it. Both orphans are
// refused, reusing `validation/attribute-rule-violated` rather than minting a
// code, which is what `parse_quantity_attrs` does for the same shape.

// ── Field direction ────────────────────────────────────────────

/// Data flow direction for kind fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    In,
    Out,
    Internal,
}

impl Direction {
    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "in" => Some(Self::In),
            "out" => Some(Self::Out),
            "internal" => Some(Self::Internal),
            _ => None,
        }
    }

    /// The `sce:direction` spelling [`Self::from_attr`] reads.
    pub fn as_attr(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Internal => "internal",
        }
    }
}

// ── Typed field ────────────────────────────────────────────────

/// A typed data field common to all kinds.
///
/// `T` is what its `sce:type` declares: a scalar ([`SceType`]) on every kind
/// but the event schema, whose field is of any value type ([`SchemaField`],
/// docs/adr/0086), and seen as one entry ([`EntryField`]) by a lowering that
/// holds no composition. A position that is scalar by contract keeps the
/// scalar type, so it never meets a case it would only have to refuse.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ForgeField<T = SceType> {
    pub id: String,
    pub sce_type: T,
    pub direction: Direction,
    /// ECMAScript expression (for computed/output fields).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<String>,
    /// The `expr` attribute as written and where — not the element's row,
    /// whose attributes may span lines — so a refusal names the row that
    /// holds the expression, and a refusal of a piece of it names that
    /// piece as the author spelled it. Skipped from serialization, as
    /// every position on this model is. See [`crate::attribute_spelling`].
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Where each piece of [`Self::expr`] was written, when a pass assembled
    /// it from pieces written in several places — `cycle_expand` splices a
    /// `cycle_*` call into conditionals over its steps' `when`s, and
    /// [`Self::expr_spelling`] then no longer spells the text. `None` for an
    /// expression nothing assembled. Not part of the IR.
    #[serde(skip)]
    pub expr_splices: Option<crate::forge::expression_site::SpliceMap>,
    /// Physical-quantity annotation (`sce:quantity`).
    /// `Some({ scale, offset, unit })` when the field carries a
    /// `sce:quantity="…"` attribute. Drives type checking (units that
    /// disagree across an arithmetic operator are rejected) and codegen
    /// (raw + physical accessor pair emitted on numeric fields).
    /// Absent quantity declarations preserve the dimensionless baseline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<crate::forge::quantity::Quantity>,
    /// Per-slot capacity for `bytes`-typed fields, declared via
    /// `sce:max-size="N"`. `None` ⇒ fall back to
    /// [`crate::forge::limits::BYTES_DEFAULT_MAX`]. Ignored for non-bytes
    /// types.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,
    /// `sce:limit` beside [`Self::max_size`]: the name of the bound a deployment
    /// gives a number (`crate::limits`), which [`Self::max_size`] already holds as
    /// the build resolved it. Kept so the generated code can name the bound and a
    /// statechart can read it by name (docs/adr/0050). `None` for a bound no name
    /// carries. The resolved number is the IR's; the name is not part of it.
    #[serde(skip)]
    pub limit: Option<String>,
    /// The variants of this field's value space that the author says
    /// reach the default branch ON PURPOSE — `sce:default-covers="A B C"`.
    ///
    /// This is the ANSWER half of [`crate::forge::coverage`]. That
    /// module reports which variants nothing in the document tests for;
    /// without a way to record "yes, I meant those", the report re-asks
    /// the same question on every run, and a list that never shrinks is
    /// a list nobody reads.
    ///
    /// ⚠ It is a CLAIM, not a suppression, and the difference is the
    /// whole design. The claim names the variants, so it stays true only
    /// while they are exactly the ones falling through: add a variant to
    /// the enum document and the new one is unacknowledged, so the
    /// question comes back — which is right, because a value space
    /// growing is precisely when the author must decide again. A boolean
    /// `sce:default-is-deliberate` would have gone silent forever on the
    /// day the platform added a value.
    ///
    /// ⚠⚠ A claim can be FALSE, and a false claim is refused rather than
    /// reported: naming a non-variant, or naming one the document's own
    /// conditions test for. See `coverage::check`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub default_covers: Vec<String>,
    /// `sce:retain` — this field's value outlives the program, kept by the
    /// host in the store this label names. The label is opaque: SCE
    /// compares scopes for equality and never interprets them, so what a
    /// label means is a domain adapter's to decide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retain: Option<String>,
    /// `sce:initial` — the value this field holds before anything has ever
    /// written it. Verbatim as the author wrote it; membership in the
    /// field's value space is checked by [`crate::forge::retention::check`],
    /// which is the one question SCE can answer about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<String>,
    /// Where `sce:initial` is written, so a refusal of it names the row
    /// that holds it rather than no row at all. Skipped from
    /// serialization, as every position on this model is. See
    /// [`crate::attribute_spelling`].
    #[serde(skip)]
    pub initial_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `sce:since` — on a field of an event schema, the revision of the
    /// schema that added the field, from 2 up to the schema's own
    /// revision. `None` for a field of the first revision, which every
    /// delivery carries, and for a field of any other kind.
    ///
    /// With [`Self::default`] it is what lets a schema grow without making
    /// an older delivery unreadable: a delivery written before the field
    /// existed lacks it, and takes the default instead of being refused.
    /// See [`crate::forge::schema_revision`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u32>,
    /// `sce:optional-since` — on an `optional<T>` field of an event schema,
    /// the revision of the schema that widened the field from `T`
    /// (docs/adr/0055, section 6): an integer past the revision that added
    /// the field and at most the schema's own. Before it the field is of
    /// `T`, from it on of `optional<T>`. `None` for a field that was
    /// optional from the revision that added it, for a field of `T` and for
    /// a field of any other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional_since: Option<u32>,
    /// `sce:default` — on a field that declares `sce:since`, the value a
    /// delivery that lacks the field takes. Verbatim as the author wrote
    /// it; a literal of the field's own type, held to its bounds where the
    /// schema is read ([`crate::forge::schema_revision`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// Where `sce:default` is written, so a refusal of it names the row
    /// that holds it. Skipped from serialization, as every position on
    /// this model is. See [`crate::attribute_spelling`].
    #[serde(skip)]
    pub default_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `sce:sensitivity` — on a field of an event schema, how a host that
    /// writes a record of the schema to a durable log redacts the field
    /// (docs/adr/0109, D14): never written, or written as its keyed digest.
    /// `None` for a field written as it is, and for a field of any other kind.
    /// The build writes a schema's marks into the request of an audit append
    /// (`crate::forge::audit_entry`), and a `<log>` of a value read from a
    /// marked field writes the mark's marker (`crate::forge::sensitivity`);
    /// not part of the IR this export writes.
    #[serde(skip)]
    pub sensitivity: Option<Sensitivity>,
    /// `sce:valid-time="from"` — on the one `int64` field of an event schema
    /// that says when a fact of the schema holds from in the world, in
    /// milliseconds since the Unix epoch (docs/adr/0114, D5): the valid time of
    /// an entry of the event journal, which a read as of a moment orders by.
    /// `false` for every other field, and for a field of any other kind; an
    /// entry of a schema that marks none holds from its recorded moment. Not
    /// part of the IR this export writes.
    #[serde(skip)]
    pub valid_time: bool,
    /// `sce:type="link:<alias>"` — on a field of an event schema, the alias of
    /// the link the schema imports whose handle the field holds (docs/adr/0111,
    /// amendment of 2026-12-14): its value type is then the record
    /// `sce:std/collection/slot_index.scxml` under the alias the schema holds it
    /// by, and the page writes its type as `link:<alias>`. `None` for every
    /// other field, and for a field of any other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// `sce:lent="true"` — on a `bytes[N]` field of an event schema, the field
    /// holds a view of bytes that lie in a slot a pool lent, which holds the
    /// slot by a hold of its own, in place of the bytes (docs/adr/0111, D7): a
    /// Rust `FrameBytes`, a C11 `sce_lent_bytes_t`. The machine reads it only
    /// to lend it on, by a `<sce:arg lent="true">` (`crate::forge::lent`).
    /// `false` for every other field, and for a field of any other kind.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lent: bool,
    /// The 1-based row the field's `<data>` element starts on, where a refusal
    /// of the field as a whole (its type and the bounds its type writes) is
    /// placed (SCE_ERROR_CONTRACT.md §2.2). `None` for a field no document row
    /// wrote: one a build derives, or one read back from a page. Skipped from
    /// serialization, as every position on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// How a field of an event schema is redacted where a record of the schema is
/// written to a durable log (`sce:sensitivity`, docs/adr/0109, D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sensitivity {
    /// Never written: a marker takes its place.
    Secret,
    /// Written as its HMAC-SHA-256 under the log's pseudonymisation key, so
    /// equal values still correlate; a text alone.
    Personal,
}

impl Sensitivity {
    /// Every mark, in the order of the enum.
    pub const ALL: [Sensitivity; 2] = [Sensitivity::Secret, Sensitivity::Personal];

    /// The name a document writes the mark as, and the request carries it as.
    pub const fn name(self) -> &'static str {
        match self {
            Sensitivity::Secret => "secret",
            Sensitivity::Personal => "personal",
        }
    }

    /// The mark `name` names, if it names one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mark| mark.name() == name)
    }

    /// The stronger of two marks: `secret` over `personal`, since a value
    /// computed from both is held to the rule that writes less of it.
    pub const fn stronger(self, other: Sensitivity) -> Sensitivity {
        match (self, other) {
            (Sensitivity::Personal, Sensitivity::Personal) => Sensitivity::Personal,
            _ => Sensitivity::Secret,
        }
    }

    /// The text a `<log>` writes in place of a value of a field of this mark,
    /// or of a value computed from one (docs/adr/0109, Open question 9):
    /// `sce-secret`, the marker an audit entry holds in place of a secret, and
    /// `sce-personal`, the prefix of a personal value's keyed digest without
    /// the digest, since a diagnostic log holds no pseudonymisation key.
    pub const fn log_marker(self) -> &'static str {
        match self {
            Sensitivity::Secret => "sce-secret",
            Sensitivity::Personal => "sce-personal",
        }
    }
}

/// A field of an event schema: of any type of the one type grammar, every
/// bound inside it (docs/adr/0086, section 1).
pub type SchemaField = ForgeField<crate::forge::value_type::ValueType>;

/// A field seen as one entry, a scalar or an optional scalar (docs/adr/0055),
/// its text's or byte string's bound in [`ForgeField::max_size`] and
/// [`ForgeField::limit`]: what a lowering that holds no list, record or nested
/// optional reads an event schema's field as ([`SchemaField::entry_field`]).
pub type EntryField = ForgeField<EntryType>;

impl SchemaField {
    /// The field as one entry, or the composition it is: what a lowering that
    /// holds no composition yet reads the field through, and refuses it by.
    ///
    /// The bound of a text or a byte string moves from the type to
    /// [`ForgeField::max_size`] and [`ForgeField::limit`], where the leaf
    /// lowerings read it; a legacy `sce:max-size` beside a type with no length
    /// stays where the parse left it.
    pub fn entry_field(&self) -> Result<EntryField, ComposedField> {
        let (entry, bound) = self.sce_type.entry().map_err(|composition| ComposedField {
            field: self.id.clone(),
            composition,
        })?;
        let mut field = self.with_type(entry);
        if let Some(bound) = bound {
            field.max_size = Some(bound.max);
            field.limit = bound.limit.clone();
        }
        Ok(field)
    }

    /// How the field starts where a statechart declares a `record:R` variable of
    /// the record that holds it, by definite assignment (docs/adr/0087, "Decided
    /// while landing item 8", decision 10): a field of one entry is given by its
    /// `<sce:set>`, a composed one starts at the one value its type has without a
    /// writer (absent, or empty for a list of no lower count, a map and a set,
    /// docs/adr/0108, D13 item 2), and a composed one with no such value has no
    /// start at all. The one
    /// reading of the rule, so the judge that refuses a field with no start and
    /// the lowering that spells each start cannot disagree.
    pub fn start(&self) -> FieldStart {
        FieldStart::of(&self.sce_type)
    }
}

/// How a field of a record that holds a composition starts where a `record:R`
/// variable of the record is declared ([`SchemaField::start`]).
#[derive(Debug, Clone)]
pub enum FieldStart {
    /// A field of one entry, a scalar or an optional scalar: given by one
    /// `<sce:set>`, judged as a field of a record of entries is
    /// ([`EventSchemaModel::given_fields`]).
    Given,
    /// `optional<T>` over a composition: it starts absent.
    Absent,
    /// A list whose type states no lower count, or one of 0, a map or a set
    /// (docs/adr/0108, D13 item 2): it starts empty.
    Empty,
    /// A union, a record, or a list whose type states a lower count above 0: no
    /// value of it exists without a writer, and no expression of the language
    /// builds one. Holds what it is, as a refusal names it ("a union").
    Unstarted(String),
}

impl FieldStart {
    /// How a field of the type `ty` starts where a record that holds it is
    /// declared with no writer of it ([`SchemaField::start`]): one entry is
    /// given, a composition starts at the one value its type has without a
    /// writer, or has no start. Read by the judge, by each lane's lowering and
    /// by the formal model of a `<data>` the record is held in, so none of
    /// them starts a field another does not.
    pub fn of(ty: &crate::forge::value_type::ValueType) -> Self {
        use crate::forge::value_type::ValueType;
        if ty.entry().is_ok() {
            return FieldStart::Given;
        }
        match ty {
            ValueType::Optional { .. } => FieldStart::Absent,
            ValueType::List { max, .. } if max.min == 0 => FieldStart::Empty,
            ValueType::List { max, .. } => FieldStart::Unstarted(format!(
                "a list of at least {} element{}",
                max.min,
                if max.min == 1 { "" } else { "s" }
            )),
            ValueType::Union { .. } => FieldStart::Unstarted("a union".to_string()),
            ValueType::Record { .. } => FieldStart::Unstarted("a record".to_string()),
            // docs/adr/0108, D13 item 2: a map or a set starts empty, as a
            // list of no lower count does, and is filled where a map holds the
            // record.
            ValueType::Map { .. } | ValueType::Set { .. } => FieldStart::Empty,
            // docs/adr/0162, D6: a decimal a later revision adds starts at the
            // default its revision states, which is read with its text.
            ValueType::Decimal(_) => FieldStart::Unstarted("a decimal".to_string()),
            // docs/adr/0163, "Amendment (2026-12-25)", A1: a value comes from a
            // text or from another value, so none starts a field; one a later
            // revision adds is optional.
            ValueType::JsonObject(_) => {
                FieldStart::Unstarted("a JSON object of no schema".to_string())
            }
            // A tree of a member of an inductive document is built where it is
            // declared only by a lowering that holds one (docs/adr/0164, D6).
            ValueType::Inductive { .. } => {
                FieldStart::Unstarted("a tree of a member of an inductive document".to_string())
            }
            // docs/adr/0166, D3: a value of a type parameter has no literal of
            // every type, so it starts as its instance's argument does.
            ValueType::Param { .. } => FieldStart::Unstarted("a type parameter".to_string()),
            // docs/adr/0149, D3: a regular expression is made only by its
            // check, so none exists without a writer.
            ValueType::Regexp { .. } => FieldStart::Unstarted("a regular expression".to_string()),
            // A scalar, a text and a byte string are one entry, taken above.
            ValueType::Scalar(_) | ValueType::Text { .. } | ValueType::Bytes { .. } => {
                unreachable!("a field of a scalar, a text or a byte string is one entry")
            }
        }
    }
}

/// A field of an event schema whose type is a composition a lowering does not
/// hold yet: the field and the part of its type that is composed. Refused by
/// name, with `generate/unsupported-feature`, where that lowering reads the
/// schema (docs/adr/0086, section 7.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposedField {
    /// The field's id.
    pub field: String,
    /// The composed part of its type.
    pub composition: crate::forge::value_type::Composition,
}

impl ComposedField {
    /// The refusal's sentence: the schema `schema`'s field and the composed
    /// part of its type, which `position` does not lower yet.
    pub fn sentence(&self, schema: &str, position: &str) -> String {
        format!(
            "{schema}: the field `{}` holds `{}`, a type of the language, and {position} does \
             not lower its {} yet (docs/adr/0086, section 7.3)",
            self.field, self.composition.place, self.composition.constructor
        )
    }
}

impl<T> ForgeField<T> {
    /// The same field declared `sce_type`: everything else it says is kept.
    pub fn with_type<U>(&self, sce_type: U) -> ForgeField<U> {
        ForgeField {
            id: self.id.clone(),
            sce_type,
            direction: self.direction,
            expr: self.expr.clone(),
            expr_spelling: self.expr_spelling.clone(),
            expr_splices: self.expr_splices.clone(),
            quantity: self.quantity,
            max_size: self.max_size,
            limit: self.limit.clone(),
            default_covers: self.default_covers.clone(),
            retain: self.retain.clone(),
            initial: self.initial.clone(),
            initial_spelling: self.initial_spelling.clone(),
            since: self.since,
            optional_since: self.optional_since,
            default: self.default.clone(),
            default_spelling: self.default_spelling.clone(),
            sensitivity: self.sensitivity,
            valid_time: self.valid_time,
            link: self.link.clone(),
            lent: self.lent,
            line: self.line,
        }
    }

    /// `source` — this field's expression as a pass hands it on — placed
    /// against where it was written: [`Self::expr_spelling`], and
    /// [`Self::expr_splices`] when a pass assembled the text. The one place
    /// a field's site is built, so a field assembled by some pass is placed
    /// the same way at every stage that refuses it.
    pub fn expr_site<'a>(
        &'a self,
        source: &'a str,
    ) -> crate::forge::expression_site::ExpressionSite<'a> {
        crate::forge::expression_site::ExpressionSite::new(source, self.expr_spelling.as_ref())
            .with_splices(self.expr_splices.as_ref())
    }
}

// ── Transform kind ─────────────────────────────────────────────

/// Transform: pure mathematical formula. Input -> computation -> output.
/// No state, no side effects. Generates an inline function.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TransformModel {
    pub name: String,
    pub inputs: Vec<ForgeField>,
    pub outputs: Vec<ForgeField>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="transform">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Lookup kind ────────────────────────────────────────────────

/// A single key-value entry in a lookup table.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LookupEntry {
    pub key: String,
    pub value: String,
    /// Requirement ids this row claims — `sce:req` on the
    /// `<sce:entry>`, NL→IR closure ledger row G3.
    ///
    /// Always serialised, even empty, for the reason
    /// [`ParsedForge::externs`] gives: a field that disappears when
    /// empty makes every consumer branch on presence-vs-empty before
    /// it can ask the question it actually has. An empty list is the
    /// answer "this row claims nothing", which is a finding rather
    /// than an absence — it is the `(none)` block of the review
    /// artefact, behaviour the specification never asked for.
    #[serde(default)]
    pub requirements: Vec<crate::provenance::RequirementId>,
}

/// Miss-handling policy for `sce:kind="lookup"`. Captured from the
/// `sce:on-miss` attribute on the mapping `<data>` element, with `sce:default`
/// implied as `Default`. These are two orthogonal codegen strategies, not two
/// different kinds — see SCE_FORGE.md Section 4.9.
///
/// `Default(fallback)`: total function — every input produces an output, and
/// the fallback string is the value returned when no entry key matches. Used
/// by symbolic dispatch (gear positions, engine status, etc.).
///
/// `Error`: partial function — the generated `lookup(x)` returns
/// `Option<V>` / `std::optional<V>` / `optional.Of[V]` / `V?` depending on the
/// target language. Callers must handle the miss case explicitly. Used by
/// numeric data tables where an unknown key is a bug, not a fallback case.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind", content = "value")]
pub enum MissPolicy {
    #[serde(rename = "default")]
    Default(String),
    #[serde(rename = "error")]
    Error,
}

impl MissPolicy {
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error)
    }
}

/// Lookup: finite key→value mapping with an explicit miss policy.
///
/// Two orthogonal codegen strategies are chosen by the generator based on
/// `output.sce_type`:
///   * `string` output → enum + switch/case (symbolic dispatch). Every
///     unique value becomes an enum variant; input matches select the
///     variant. The `Default` policy embeds a `default:` branch; the
///     `Error` policy wraps the return in the language's optional type.
///   * non-string output → parallel `KEYS[]` / `VALUES[]` constants plus a
///     call into `sce_forge_runtime::lookup::lookup()`. The `Default` policy
///     unwraps with `or(default)`; the `Error` policy forwards the optional.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LookupModel {
    pub name: String,
    pub input: ForgeField,
    pub output: ForgeField,
    pub entries: Vec<LookupEntry>,
    pub miss_policy: MissPolicy,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="lookup">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl LookupModel {
    /// The codegen strategy contract: string output → enum dispatch + switch/case;
    /// any non-string output → parallel const arrays + runtime helper. The two
    /// branches are *exclusive*, never combined. See `MissPolicy` for the
    /// orthogonal miss-handling axis. SCE_FORGE.md §4.9 documents the rationale.
    pub fn output_is_string(&self) -> bool {
        matches!(self.output.sce_type, SceType::String)
    }

    /// Collect unique output values (for enum generation), preserving insertion order.
    ///
    /// ⚠ The miss default is one of them. It is not an entry — that is the
    /// whole point of a default — but every backend emits it as
    /// `return <Enum>::<default>` on the miss arm, so a variant list built
    /// from `entries` alone yields code that names a member the enum does
    /// not have.
    ///
    /// This was invisible for as long as every fixture's default ALSO
    /// appeared as an entry value (`lookup_gear_position` defaults to
    /// `NEUTRAL`, which is key 2), so the missing variant was always
    /// supplied by accident. A table whose default is a value no key maps to
    /// — "everything listed is supported, anything else is not" — is the
    /// ordinary shape that exposes it, and it was accepted with exit 0 and
    /// emitted C++ that does not compile.
    pub fn unique_values(&self) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::new();
        let mut values = Vec::new();
        for entry in &self.entries {
            if seen.insert(entry.value.clone()) {
                values.push(entry.value.clone());
            }
        }
        // Appended, not prepended: the entries' order is the document's and
        // is what the emitted enum should read like. A default that is
        // already an entry value is skipped by `seen`.
        if let MissPolicy::Default(d) = &self.miss_policy {
            if seen.insert(d.clone()) {
                values.push(d.clone());
            }
        }
        values
    }

    /// Group entries by value (for combined switch cases).
    pub fn entries_by_value(&self) -> Vec<(String, Vec<String>)> {
        let mut map: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for entry in &self.entries {
            map.entry(entry.value.clone())
                .or_default()
                .push(entry.key.clone());
        }
        map.into_iter().collect()
    }
}

// ── Enum kind ──────────────────────────────────────────────────

/// A single named variant in an `sce:kind="enum"` document. Each variant
/// pairs a `name` (the source-level identifier authors reference as
/// `<EnumName>.<variant>`) with a `value` (the wire byte authors author
/// as the `value` attribute, parsed as an unsigned integer per the
/// declaring document's `sce:underlying-type`). Validation invariants
/// land at parse time:
///   * variant `name` must be unique within the document
///   * variant `value` must be unique within the document (bijectivity)
///   * variant `value` must fit within the declared `underlying_type`
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct EnumVariant {
    pub name: String,
    /// Parsed numeric value of the variant, as a mathematical integer.
    ///
    /// `i128` is the narrowest carrier that holds every legal value of
    /// every legal `underlying_type` without per-variant tagging: the
    /// unsigned carriers reach `u64::MAX` and the signed ones reach
    /// `i64::MIN`, and no smaller primitive spans both. The
    /// document-level `underlying_type` remains the size-of-record —
    /// this field never carries a value the parser did not first prove
    /// in range for it.
    pub value: i128,
    /// How the author spelled [`Self::value`], when a source document
    /// is where it came from.
    ///
    /// A wire key is written in hex wherever the protocol's own table
    /// is, and `value` alone puts `16` on the review surface where the
    /// author wrote `0x10` — see [`crate::source_literal`]. The
    /// seventh carrier to need this, and it surfaced only when the
    /// literal gate stopped sweeping three directories and swept the
    /// checkout: the fixture that exists to prove hex enums,
    /// `sce-build/tests/fixtures/enum/enum_hex_values.scxml`, was
    /// outside every list.
    ///
    /// `#[serde(skip)]` because this is the author's spelling and not
    /// a fact a consumer computes with; the `--emit-ast` wire format
    /// carries `value` and is unmoved.
    #[serde(skip, default)]
    pub value_text: String,
    /// `sce:text`: the text a codec of text lines writes and reads for this
    /// variant (docs/adr/0015). Absent, the declared [`Self::name`] is the text
    /// ([`Self::wire_text`]). It is the ASCII letters, digits and `-` of an RFC 5545
    /// `iana-token`, and unique in its enum under ASCII case folding, so a text
    /// read off the wire names at most one variant.
    ///
    /// It is the enum's, and not a codec's, because it says what a variant is
    /// called outside a program, which a second codec reads the same way.
    /// Nothing in an enum's generated type carries it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub text: Option<String>,
    /// `sce:since` — the revision of the enum that added this variant, from 2
    /// up to the enum's own revision. `None` for a variant of the first
    /// revision.
    ///
    /// An enum grows as an event schema does (docs/adr/0044): a variant added
    /// after the first revision says which revision added it, so two builds
    /// that hold two revisions of one enum are told apart from two enums, and a
    /// state saved at an earlier revision still restores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u32>,
    /// Source line of the `<sce:variant>` element, captured for
    /// duplicate-value / duplicate-name / overflow diagnostics that
    /// anchor on the specific variant. `#[serde(skip)]` keeps the
    /// AST-export wire format stable.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

impl EnumVariant {
    /// The text this variant has on a text line: its `sce:text`, else its
    /// declared name (docs/adr/0015).
    pub fn wire_text(&self) -> &str {
        self.text.as_deref().unwrap_or(&self.name)
    }

    /// The revision of its enum this variant belongs to: the one its
    /// `sce:since` names, and the first for a variant that declares none.
    pub fn added_at(&self) -> u32 {
        self.since.unwrap_or(1)
    }
}

impl EnumModel {
    /// The revision of the enum this document is: what `sce:revision`
    /// declares, and the first when it declares none.
    pub fn revision(&self) -> u32 {
        self.revision.unwrap_or(1)
    }

    /// Whether this is the enum a rounding of a decimal takes its mode from
    /// ([`crate::forge::expr::decimal::names_roundings`]).
    pub fn names_roundings(&self) -> bool {
        crate::forge::expr::decimal::names_roundings(
            &self.name,
            &self.underlying_type,
            self.strict_variants,
            self.variants.iter().map(|v| (v.name.as_str(), v.value)),
        )
    }
}

/// Enum: a closed set of named variants with 1:1 wire-key mapping.
/// Distinct from
/// [`LookupModel`] (many-to-one dispatch table) by the bijectivity
/// invariant on `variants[i].value`. Surface form:
///
/// ```xml
/// <scxml sce:kind="enum" name="result" sce:underlying-type="uint8">
///   <datamodel>
///     <data id="variants">
///       <sce:variant name="ok"      value="0"/>
///       <sce:variant name="error"   value="1"/>
///       <sce:variant name="timeout" value="2"/>
///     </data>
///   </datamodel>
/// </scxml>
/// ```
///
/// Per-backend codegen lowers to `enum class :
/// <int>`, `#[repr(<int>)] enum`, `IntEnum`, etc. — single source of
/// truth on the Enum document; importers reference the emitted type
/// by qualified name rather than re-emitting variants.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct EnumModel {
    pub name: String,
    /// Underlying integer carrier — one of `uint8`/`uint16`/`uint32`/
    /// `uint64`. Unsigned only — signed underlying types are not
    /// implemented until a consumer needs negative wire values. The
    /// parser rejects non-unsigned-integer `sce:underlying-type`
    /// values with `validation/enum-unsupported-underlying-type`.
    pub underlying_type: SceType,
    /// All variants in declaration order. Empty `variants` is
    /// rejected at parse time with `validation/enum-no-variants`.
    pub variants: Vec<EnumVariant>,
    /// Strict variant membership
    /// switch. When `true` (the default), integer literals compared
    /// against (receive-side) or assigned to (send-side) an
    /// `enum:<alias>`-typed field must be one of the values declared
    /// on this enum's `variants`. Set to `false` via
    /// `sce:strict-variants="false"` on the enum's `<scxml>` root for
    /// open-set status vocabularies (UDS NRC, OEM-extensible response
    /// codes) where wire-side values outside the declared set are
    /// legal. Width narrowing remains active regardless of this opt-
    /// out.
    ///
    /// It also decides what the generated code does with such a value.
    /// A closed set's `from_underlying` is partial, so a codec field of
    /// its type refuses an undeclared carrier value at decode; an open
    /// set's is total, and its generated type carries the value — which
    /// is why Rust and Kotlin, whose enums cannot hold an undeclared
    /// value, emit a value-carrying type for an open set.
    pub strict_variants: bool,
    /// `sce:revision` on the root: which revision of the enum this document
    /// is, a positive integer. `None` when the document declares none, which
    /// makes it the first.
    ///
    /// A variant added after the first revision says which revision added it
    /// (`EnumVariant::since`), so a variant may be added without making two
    /// builds that hold two revisions of the enum two enums (docs/adr/0044).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="enum">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── EventSchema kind ────────────────────────────────────────────

/// Typed contract for the `_event.data` payload of a named SCXML event.
/// Each schema names exactly one event (`job.completed`, `task.failed`,
/// …) and declares the typed fields authors may read via
/// `_event.data.<field>` in transition `cond` attributes and write via
/// `<send>/<param>` payloads.
///
/// Two surface forms produce identical models (inline lowering):
///   * Top-level form (primary):
///     `<scxml sce:kind="event-schema" sce:event-name="job.completed">`
///     parsed via the regular `sce:kind` dispatch.
///   * Inline form (sugar; not implemented until a consumer needs
///     it): `<sce:event-schema event-name="job.completed">` as a
///     child of `<scxml>` — parsed and lowered to an anonymous
///     top-level `EventSchemaModel` so downstream IR consumers see a
///     single shape.
///
/// Schemaless fallback: events without an imported EventSchema
/// retain the dynamic `_event.data` behavior (no diagnostic). W3C
/// built-in events (`error.*`, `done.invoke.*`, `done.state.*`) are
/// explicitly excluded — declaring a schema for these raises
/// `validation/event-schema-on-builtin-event`.
///
/// Each field uses [`ForgeField`] with `Direction::In` (payload is the
/// receiver's read-only view).
///
/// `T` is the type a field is read as: the one value type in the document
/// itself ([`SchemaField`]), and one entry ([`EntryField`]) in the view of a
/// lowering that holds no composition yet ([`EntrySchema`],
/// [`Self::entry_schema`]), which every such lowering takes at the place it
/// reads the schema, so that it refuses a composition there by name and no
/// reader past it meets a case it would only have to refuse.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct EventSchemaModel<T = crate::forge::value_type::ValueType> {
    /// Symbol name for the schema document — drives symbol mangling
    /// and import-table lookup. For the top-level surface form this is
    /// the document's basename (e.g. `job_completed_schema`); for the
    /// inline form, the parser synthesizes a deterministic name from
    /// the enclosing statechart name + event name so anonymous lowered
    /// schemas remain referenceable in diagnostics.
    pub name: String,
    /// SCXML event name this schema constrains (e.g. `"job.completed"`,
    /// `"task.failed"`). Treated case-sensitively per W3C SCXML 1.0
    /// §5.10 event-matching rules. Built-in event names (`error.*`,
    /// `done.invoke.*`, `done.state.*`) are rejected at parse time by
    /// the schema-on-builtin guard.
    pub event_name: String,
    /// Typed fields exposed via `_event.data.<field>`. Each field's
    /// `direction` is `Direction::In` (payload is the receiver's
    /// read-only view); the parser enforces this so authors cannot
    /// declare an `out`-direction field that would have no meaning on
    /// the receive side. `sce_type` is a type of the one type grammar
    /// (docs/adr/0086): a number, `bool`, an enum of an imported
    /// `sce:kind="enum"` document, a bounded text or byte string, a record of
    /// an imported event schema, a bounded list or an optional value of any of
    /// them.
    pub fields: Vec<ForgeField<T>>,
    /// `<datamodel sce:payload="none"/>`: the specification says the event
    /// carries no data, so the schema declares no field on purpose.
    ///
    /// ⚠ A statement, not an absence. A `<datamodel>` with no field and
    /// neither this nor an open marker is refused
    /// (`validation/empty-collection`): it reads the same as a field the
    /// author forgot. It only ever holds with `fields` empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub payload_none: bool,
    /// The `<datamodel>` element's own `sce:unresolved` / `sce:assumed`
    /// markers, in document order: the specification does not settle what,
    /// if anything, the event carries. Together with `payload_none`, what a
    /// schema with no field says about why it has none.
    ///
    /// ⚠ `location` is always `None` here. The page writes a marker as its
    /// id, reason and candidates and reads it back, so a position could not
    /// survive the round trip; the marker channel
    /// ([`crate::unresolved_check`]) reads the document itself and reports
    /// every marker where it was written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub datamodel_markers: Vec<crate::provenance::UnresolvedMarker>,
    /// `sce:revision` on the root: which revision of the schema this
    /// document is, a positive integer. `None` when the document declares
    /// none, which makes it the first.
    ///
    /// A field added after the first revision says which revision added it
    /// (`ForgeField::since`) and what a delivery that lacks it takes
    /// (`ForgeField::default`), so a delivery written against an earlier
    /// revision still reads as this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="event-schema">` root element
    /// (or the synthesized location of the lowered inline form).
    /// Drives the per-kind body function's SCE-MAP marker. Same
    /// convention as `EnumModel.source_location`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// An event schema as a lowering that holds no composition reads it: each field
/// one entry ([`EventSchemaModel::entry_schema`]).
pub type EntrySchema = EventSchemaModel<EntryType>;

/// The entry view ([`EventSchemaModel::entry_schema`]) of each schema of
/// `schemas` that holds no composition, under the key it is held by: what a
/// reader that holds one entry per field takes of a statechart's imports
/// ([`crate::model::SCXMLModel::entry_event_schemas`]).
pub fn entry_views(
    schemas: &std::collections::BTreeMap<String, EventSchemaModel>,
) -> std::collections::BTreeMap<String, EntrySchema> {
    schemas
        .iter()
        .filter_map(|(key, schema)| Some((key.clone(), schema.entry_schema().ok()?)))
        .collect()
}

impl EntrySchema {
    /// The first field that may be absent (docs/adr/0055), if any: what a
    /// lowering that does not hold an optional value yet refuses the schema by.
    pub fn first_optional_field(&self) -> Option<&EntryField> {
        self.fields
            .iter()
            .find(|f| f.sce_type.optional_elem().is_some())
    }
}

impl EventSchemaModel {
    /// The schema with each field seen as one entry, or the first field, in
    /// declaration order, whose type is a composition: the view a lowering
    /// that holds no list, record or nested optional yet takes where it reads
    /// the schema, refusing the composition there by name (docs/adr/0086,
    /// section 7.3).
    pub fn entry_schema(&self) -> Result<EntrySchema, ComposedField> {
        Ok(EventSchemaModel {
            name: self.name.clone(),
            event_name: self.event_name.clone(),
            fields: self
                .fields
                .iter()
                .map(SchemaField::entry_field)
                .collect::<Result<_, _>>()?,
            payload_none: self.payload_none,
            datamodel_markers: self.datamodel_markers.clone(),
            revision: self.revision,
            source_location: self.source_location.clone(),
        })
    }

    /// The fields of the schema that hold a JSON object of no schema, present
    /// or optional, where every field that is not one entry is one of those
    /// (docs/adr/0163, "Amendment (2027-01-01)"): what a record a statechart
    /// hands to a call carries beside its entries, copied whole and read by
    /// nothing in the algorithm. `None` for a schema whose every field is one
    /// entry, and for one with a composed field of any other kind.
    pub fn carried_json_objects(&self) -> Option<Vec<&SchemaField>> {
        let carried = self
            .fields
            .iter()
            .filter(|field| field.entry_field().is_err())
            .map(|field| field.sce_type.json_object().map(|_| field))
            .collect::<Option<Vec<_>>>()?;
        (!carried.is_empty()).then_some(carried)
    }

    /// The fields of the schema a `<sce:set>` gives where a statechart declares a
    /// `record:R` variable of it, each seen as one entry, in declaration order:
    /// every field of one entry, and none that holds a composition, which starts
    /// without one ([`SchemaField::start`]). For a schema of entries, its
    /// [`Self::entry_schema`] whole.
    pub fn given_fields(&self) -> EntrySchema {
        EventSchemaModel {
            name: self.name.clone(),
            event_name: self.event_name.clone(),
            fields: self
                .fields
                .iter()
                .filter_map(|field| field.entry_field().ok())
                .collect(),
            payload_none: self.payload_none,
            datamodel_markers: self.datamodel_markers.clone(),
            revision: self.revision,
            source_location: self.source_location.clone(),
        }
    }

    /// Whether a field of the schema may be absent anywhere inside its type
    /// (docs/adr/0055): what a unit that declares the backend's optional type
    /// asks.
    pub fn holds_optional(&self) -> bool {
        self.fields.iter().any(|f| f.sce_type.holds_optional())
    }

    /// Each field by its id, with its type of the one type grammar, in
    /// declaration order: the record the sizes of the payload
    /// (docs/adr/0086, section 2) and its grammar (docs/adr/0087, section 1)
    /// are computed over.
    pub fn typed_fields(&self) -> Vec<(String, crate::forge::value_type::ValueType)> {
        self.fields
            .iter()
            .map(|f| (f.id.clone(), f.sce_type.clone()))
            .collect()
    }
}

impl<T> EventSchemaModel<T> {
    /// Whether the schema declares a payload any consumer can name: a struct
    /// with fields, which a `record:<alias>` or a host-run request and
    /// result are made of.
    ///
    /// ⚠ One question with one answer. A schema without a field is a
    /// contract about an event that carries nothing, or nothing settled, and
    /// no backend emits a payload struct for it: an empty `data class` is
    /// not Kotlin and an empty `struct` is not ISO C. Every place that would
    /// name that struct asks this first and refuses in its own words.
    pub fn carries_payload(&self) -> bool {
        !self.fields.is_empty()
    }

    /// The revision of the schema this document is: what `sce:revision`
    /// declares, and the first when it declares none.
    pub fn revision(&self) -> u32 {
        self.revision.unwrap_or(1)
    }

    /// Whether the schema grew: it declares a revision past the first, or a
    /// field that says which later revision added it or what a delivery that
    /// lacks it takes. Only a `sce-static` machine reads such a schema, since
    /// only there is every read of a field the lift's.
    pub fn grew(&self) -> bool {
        self.revision() > 1
            || self
                .fields
                .iter()
                .any(|f| f.since.is_some() || f.default.is_some())
    }
}

impl EventSchemaModel {
    /// W3C SCXML built-in event-name prefixes that an EventSchema may
    /// not declare against. Centralised here so the parse-time guard
    /// and any cross-kind binding pass agree on the closed set without
    /// drift. Order is documentation only — callers test membership.
    pub const BUILTIN_EVENT_PREFIXES: &'static [&'static str] = &[
        // W3C SCXML 1.0 §5.10: error.* is the error event namespace.
        // The `error.execution`, `error.communication`, `error.platform`
        // sub-events are the most-named members but the prefix matches
        // any author-extended `error.*` event the platform may raise.
        "error.",
        // W3C SCXML 1.0 §6.4: completion of an `<invoke>` raises
        // `done.invoke.<invokeid>`.
        "done.invoke.",
        // W3C SCXML 1.0 §3.7: a `<final>` state in a compound state
        // raises `done.state.<id>`; in the document root, it raises
        // `done.state.<id>` on the root.
        "done.state.",
    ];

    /// Returns true when `event_name` is reserved for the W3C SCXML
    /// platform (matches one of [`Self::BUILTIN_EVENT_PREFIXES`]).
    /// Used by the parse-time guard that emits
    /// `validation/event-schema-on-builtin-event`. Exact match
    /// against a prefix-stripped tail is unnecessary — any event whose
    /// name *begins* with a built-in prefix lives in that namespace,
    /// even if the platform has not yet raised the specific
    /// `error.<author-defined>` variant.
    pub fn is_builtin_event_name(name: &str) -> bool {
        Self::BUILTIN_EVENT_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
    }
}

// ── Condition kind ─────────────────────────────────────────────

/// Condition: named boolean guard expression. Generates an inline bool function.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ConditionModel {
    pub name: String,
    pub inputs: Vec<ForgeField>,
    /// ECMAScript expression that evaluates to boolean.
    pub expr: String,
    /// The attribute `expr` was read from, as written and where, for the
    /// reason [`ForgeField::expr_spelling`] gives.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="condition">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Validator kind ─────────────────────────────────────────

/// Validator: range/rate-of-change/plausibility checks.
/// Has internal state (previous values for rate-of-change detection).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ValidatorModel {
    pub name: String,
    pub inputs: Vec<ForgeField>,
    pub rules: ValidatorRules,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="validator">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// Validation rules container.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ValidatorRules {
    pub ranges: Vec<RangeRule>,
    pub rate_of_changes: Vec<RateOfChangeRule>,
    pub plausibility: Option<String>,
    /// The `sce:plausibility` attribute as written and where, for the
    /// reason [`ForgeField::expr_spelling`] gives.
    #[serde(skip)]
    pub plausibility_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// Range check: field value must be within [min, max].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RangeRule {
    pub id: String,
    /// The bound as source every backend reads alike — decimal for an
    /// integer — which is what the generated check compares against.
    pub min: Option<String>,
    pub max: Option<String>,
    /// The bounds as the author wrote them — `0x00` where `min` holds `0` —
    /// for the review page, which a reviewer holds against the document
    /// they wrote. Empty when no document spelled one. `#[serde(skip)]`
    /// for the reason [`crate::source_literal`] gives.
    #[serde(skip, default)]
    pub min_text: String,
    #[serde(skip, default)]
    pub max_text: String,
}

/// Rate-of-change check: delta between successive calls must not exceed max_delta.
/// sample_interval_ms is informational (documents expected call frequency).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RateOfChangeRule {
    pub id: String,
    pub max_delta: String,
    pub sample_interval_ms: u32,
}

// ── Procedure kind ────────────────────────────────────────────

// ── Level 2 types (event-driven procedure) ───────────────────

/// A `<send>` action within `<onentry>` of a procedure state.
/// Dispatches a service request through the procedure's service handler.
/// §scxml-6.2 + SCE extensions (sce:service, sce:subfunc, sce:addr, sce:payload).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureSendAction {
    /// Service name (sce:service attribute). Required.
    pub service: String,
    /// Sub-function code (sce:subfunc attribute). Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subfunc: Option<String>,
    /// Address expression — typically a variable name (sce:addr attribute). Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addr: Option<String>,
    /// The `sce:addr` attribute as written and where, so a refusal of the
    /// address names it as the author spelled it, on its own row. Skipped
    /// from serialization, as every position on this model is.
    #[serde(skip)]
    pub addr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Payload expression (sce:payload attribute). Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    /// The `sce:payload` attribute as written and where, for the reason
    /// [`ProcedureSendAction::addr_spelling`] gives.
    #[serde(skip)]
    pub payload_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Cap on the bytes the service handler may return as `_event.data`,
    /// declared via `sce:response-max-size="N"`. `None` ⇒ fall back to
    /// [`crate::forge::limits::BYTES_DEFAULT_MAX`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_max_size: Option<u32>,
}

/// An `<assign>` action within a `<transition>` body.
/// Mutates internal state during transition execution.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureAssign {
    /// Target variable name (location attribute).
    pub location: String,
    /// The `location` attribute as written and where, so a refusal of the
    /// target names it on its own row — which an `<assign>` does not share
    /// with the `<transition>` around it. Skipped from serialization, as
    /// every position on this model is.
    #[serde(skip)]
    pub location_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Value expression (expr attribute).
    pub expr: String,
    /// The `expr` attribute as written and where, for the reason
    /// [`ProcedureAssign::location_spelling`] gives.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// A `<param>` within `<donedata>` on a `<final>` state.
/// Provides result data when the procedure completes.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureDoneParam {
    /// Parameter name.
    pub name: String,
    /// Value expression.
    pub expr: String,
    /// The `expr` attribute as written and where, so a refusal of the value
    /// names it on its own row. Skipped from serialization, as every
    /// position on this model is.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

// ── Shared types (Level 1 + Level 2) ─────────────────────────

/// A single transition within a procedure state.
/// Level 1: guard-only (cond + target).
/// Level 2: event-driven (event + cond + target + assigns).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureTransition {
    /// Target state id.
    pub target: String,
    /// Optional ECMAScript guard expression. `None` = unconditional (else branch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cond: Option<String>,
    /// The `cond` attribute as written and where. [`Self::line`] is the row
    /// the element STARTS on, which a start tag written over several rows
    /// need not share with its guard — so a refusal of the guard is placed
    /// from this, never from that. Skipped from serialization, as every
    /// position on this model is.
    #[serde(skip)]
    pub cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Event trigger (Level 2). `None` = eventless transition (guard-only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Assign actions executed during transition (Level 2). Empty for Level 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assigns: Vec<ProcedureAssign>,
    /// 1-based source line of the `<transition>` element. Populated by
    /// `parse_procedure_transitions` so post-loop validators (e.g. the
    /// transition target reference check) can anchor diagnostics at the
    /// offending element rather than its parent `<state>`. Skipped from
    /// serialization to preserve manifest wire-format byte-stability.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// A state within a procedure (either regular or final).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureState {
    pub id: String,
    /// Whether this is a `<final>` state (terminal — no outgoing transitions).
    pub is_final: bool,
    /// Ordered transitions (evaluated top-to-bottom). Empty for final states.
    pub transitions: Vec<ProcedureTransition>,
    /// Send actions in `<onentry>` (Level 2). Empty for Level 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_entry_sends: Vec<ProcedureSendAction>,
    /// Done data parameters (Level 2, final states only). Empty for Level 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub done_params: Vec<ProcedureDoneParam>,
    /// 1-based source line of the `<state>`/`<final>` element. Populated by
    /// `parse_procedure` so the post-loop "non-final state with no
    /// transitions" check can anchor at the offending element without
    /// requiring a twin `state_nodes` vector. Skipped from serialization
    /// to preserve manifest wire-format byte-stability.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// A user-declared helper function referenced by procedure expressions
/// (typically from `sce:payload` / `sce:addr` attributes). Declared as
/// `<sce:helper name="..." args="..." returns="..."/>` inside the procedure's
/// `<datamodel>`. The generator emits a typed closure member + setter per
/// helper, mirroring the existing `serviceHandler` dependency-injection
/// pattern — rather than emitting the user's identifier verbatim and relying
/// on it being in scope at compile time. The helper's signature seeds the
/// expression-pipeline type context so inference can propagate return types
/// through enclosing expressions.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureHelper {
    /// User-visible identifier as it appears in expressions
    /// (e.g. `computeKey` in `sce:payload="computeKey(seed)"`).
    pub name: String,
    /// Parameter types in positional order.
    pub args: Vec<SceType>,
    /// Return type.
    pub returns: SceType,
    /// Cap on the bytes the helper closure may return when `returns =
    /// bytes`, declared via `sce:returns-max-size="N"`. `None` ⇒ fall
    /// back to [`crate::forge::limits::BYTES_DEFAULT_MAX`]. Ignored
    /// when `returns` is non-bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_max_size: Option<u32>,
}

/// Procedure: sequential branching logic with states and guarded transitions.
/// Level 1 (guard-only): CRTP base + switch/case, stateless `execute()`.
/// Level 2 (event-driven): `StaticExecutionEngine<Policy>` + `runToCompletion()`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ProcedureModel {
    pub name: String,
    /// Input parameters (sce:direction="in").
    pub inputs: Vec<ForgeField>,
    /// Internal state variables (sce:direction="internal"). Level 2 only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub internals: Vec<ForgeField>,
    /// User-declared helper function DI points (see [`ProcedureHelper`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<ProcedureHelper>,
    /// Id of the initial state (from `initial` attribute on `<scxml>`).
    pub initial: String,
    /// All states in document order (regular + final).
    pub states: Vec<ProcedureState>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="procedure">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl ProcedureModel {
    /// Whether this procedure is Level 2 (event-driven).
    ///
    /// A procedure is L2 if it uses any feature that requires the
    /// `sce_forge_runtime::procedure` execution engine: internal state,
    /// helper DI points, `<send>` entry actions, or `<donedata>` on final
    /// states. L1 procedures are pure guard-only diamond flows with zero
    /// runtime dependency.
    pub fn is_l2(&self) -> bool {
        !self.internals.is_empty()
            || !self.helpers.is_empty()
            || self
                .states
                .iter()
                .any(|s| !s.on_entry_sends.is_empty() || !s.done_params.is_empty())
    }
}

// ── Codec kind ─────────────────────────────────────────────────

/// Endianness for byte-level operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum Endian {
    #[default]
    Big,
    Little,
    Native,
}

impl Endian {
    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "big" => Some(Self::Big),
            "little" => Some(Self::Little),
            "native" => Some(Self::Native),
            _ => None,
        }
    }
}

/// RFC §synth-5-B B2 repeat primitive — element count source for a
/// `BitSize::Repeat` field.
///
/// Three shapes:
///   - [`CountRef::LengthField`] — count comes from a sibling integer
///     field declared earlier in the same codec (the count value is
///     the decoded integer). Mirrors the `<sce:repeat count="<id>"/>`
///     authoring form.
///   - [`CountRef::UntilEof`] — count is implicit; the decoder consumes
///     elements until the cursor's remaining bytes are exhausted. The
///     last element MUST decode cleanly off a frame boundary; a partial
///     final element returns `NeedMoreBytes`. Mirrors `<sce:repeat
///     until-eof="true"/>`.
///   - [`CountRef::UntilUnmatched`] — count is implicit; the list ends before
///     the first byte its element's arms do not name (docs/adr/0100 §5).
///     Mirrors `<sce:repeat until="unmatched"/>`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
// ⚠ ADJACENTLY tagged, not internally. `LengthField` is a newtype
// variant carrying a string, and serde cannot represent that with
// `tag` alone — `to_value` and `to_writer` both refuse it. Measured
// 2026-09-20: six codec fixtures could not be exported AT ALL,
// `--emit-ast` failing on each with "cannot serialize tagged newtype
// variant" — `codec_repeat_basic`, `codec_nested_body`,
// `codec_nested_parent`, `codec_repeat_present_if_basic`,
// `codec_repeat_unconditional_count`, `codec_zenoh_hello`. Nothing in
// the tree noticed until the pseudocode round trip tried to serialise
// the same model. `content` is the shape [`TestVectorValue`] in this
// file already uses against the same limitation.
#[serde(tag = "type", content = "value")]
pub enum CountRef {
    /// Sibling integer field id whose decoded value names the count.
    /// Validated at parse time against forward references and against
    /// non-integer-typed targets.
    LengthField(String),
    /// Greedy consume-remaining; element count is whatever fits
    /// before cursor exhaustion.
    UntilEof,
    /// `until="unmatched"` (docs/adr/0100 §5.1): before each element the decode
    /// peeks one byte, and the list ends at the end of its scope or before a
    /// byte whose tag no arm of the element names and no refusal of it in force
    /// covers. The element is an imported codec whose variant dispatches on a
    /// peek-byte flag and has no `<sce:default>`.
    UntilUnmatched,
}

/// RFC §synth-5-B — TLV chain termination strategy. Names how the chain
/// decoder decides where the chain ends; pairs with the `max_depth` bound.
/// v1 has two shapes:
///
///   - [`TlvTerminateStrategy::ExhaustOrDepth`] (trunk default): the
///     chain consumes entries until the cursor exhausts or `max_depth`
///     is reached. Used by `codec_tlv_chain_basic` + the
///     `codec_zenoh_ext_envelope` demo. Acceptable when nothing
///     follows the chain on the wire — the trailing cursor IS the
///     chain's tail.
///
///   - [`TlvTerminateStrategy::EntryFlag`]: each entry's outer
///     header carries a "next-entry follows" boolean flag (zenoh-pico
///     `_Z_FLAG_Z_Z = 0x80` at bit 7 in every ext_msg header). The
///     chain decoder reads the flag *after* each entry and stops the
///     loop when it's clear, leaving the cursor at the start of
///     whatever follows the chain on the wire (e.g. zenoh-pico
///     request body's query/put/del variant after the ext chain).
///     Mirrors `_z_msg_ext_decode_iter` (ext.c:226-238) verbatim.
///     `flag_name` references a flag declared on the entry codec's
///     flags carrier (typically the entry's outer header byte). The
///     codec author guarantees the entry codec exposes a flags-bearing
///     carrier with that flag — codegen reads `entry.<flag_name>()`
///     after each decode.
///
/// `max_depth` applies uniformly across both strategies. A chain past it is
/// a list past its count, `TooManyElements` (docs/adr/0077 §4, §7). What
/// differs is the evidence each strategy has that the frame is past it:
///
///   - under `ExhaustOrDepth` the chain owns the codec's remaining wire,
///     so bytes left after the loop are themselves the excess;
///
///   - under `EntryFlag` other fields follow the chain, so leftover bytes
///     prove nothing and the evidence is the flag: the last entry
///     decoded declared a successor the loop did not take. That happens
///     for two disjoint reasons and they are different failures — with
///     bytes still on the cursor the frame carries an entry past the
///     depth; with the cursor empty the peer's frame simply ended
///     mid-chain, which is a short frame.
///
/// Neither is inferable from a downstream field's failure: whether the
/// next field's read happens to fail on a refused entry's bytes is a
/// property of the peer's wire, not of the codec.
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "type")]
pub enum TlvTerminateStrategy {
    /// Trunk default: chain ends on cursor exhaustion or `max_depth`.
    #[default]
    ExhaustOrDepth,
    /// Chain ends when the last-decoded entry's named flag bit is
    /// clear. Forward-compat with multi-ext zenoh wire format.
    EntryFlag { flag_name: String },
}

fn is_exhaust_or_depth(s: &TlvTerminateStrategy) -> bool {
    matches!(s, TlvTerminateStrategy::ExhaustOrDepth)
}

/// Where a decoded TLV-chain entry keeps the identifier that tells one
/// kind of entry from another.
///
/// A chain is a list of entries of one codec, and which kinds of entry a
/// message carries is itself information the rest of the message can depend
/// on: a later field may be laid out one way when an entry of a given kind
/// is present and another way when it is not, with nothing in any header
/// saying so. The chain therefore declares which part of its entry is the
/// identifier, once, and `sce:present-if="<chain>.has(<value>)"` reads it.
///
/// The two shapes mirror `sce:length-field`, so an author reads one grammar
/// for "a value inside another field":
///   - a flag of the entry codec's flags carrier — `carrier = Some("header")`,
///     `name = "ext_id"` — which must be multi-bit, since a one-bit flag
///     distinguishes two kinds at most and is a flag, not an identifier;
///   - an unsigned integer field of the entry codec — `carrier = None`,
///     `name = "entry_type"`.
///
/// An integer field that is itself a flags carrier is one byte of several
/// parts, and not all of them tell a kind: the continuation flag of a chain
/// whose entries end on one is set on every entry but the last, so two
/// entries of one kind would otherwise have two identifiers. `except` names
/// the flags of that field whose bits are not part of the identifier, and the
/// identifier is the field with those bits cleared. It is the author's
/// statement of the one thing the entry codec already declares — where the
/// flags sit — so the bits are read from that layout and not written down a
/// second time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TlvEntryId {
    /// The flags carrier on the entry codec when the identifier is one of
    /// its flags; `None` when the identifier is a plain integer field.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub carrier: Option<String>,
    /// The flag name when `carrier` is set, the field id otherwise.
    pub name: String,
    /// Flags of the field `name` whose bits the identifier leaves out, in the
    /// order the author wrote them. Empty unless `carrier` is `None` and the
    /// field is a flags carrier; absent from the serialized form when empty,
    /// so a document that does not use it keeps its AST.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub except: Vec<String>,
}

/// A flag-input of a chain's entry codec that the chain itself supplies, one
/// value per entry, from the entry decoded just before it.
///
/// The parent binds an entry codec's `<sce:flag-input>`s where it imports the
/// codec, and every value so bound is one value for the whole chain: a flag of
/// a carrier the parent has already read. Some wires lay an entry out by what
/// came before it instead — an extension that is a marker, followed by one
/// whose body is not the one it has without the marker. That value exists only
/// while the chain is being read, so it is the chain that names it:
/// `previous_entry_id` is the identifier (the chain's `entry-id`) the entry
/// decoded immediately before this one must have, and the input is 1 for an
/// entry that follows such an entry and 0 for every other, the first included.
/// "Immediately before" is adjacency, not membership: an entry two places
/// after the marker does not follow it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TlvEntryFlagBind {
    /// The entry codec's `<sce:flag-input>` this supplies.
    pub input: String,
    /// The identifier the entry before must have for the input to be 1.
    pub previous_entry_id: u64,
    /// How the author spelled [`Self::previous_entry_id`]: the value alone puts
    /// `4` on the pseudocode review surface where the author wrote `0x4` — see
    /// [`crate::source_literal`]. Empty when no source document is where the
    /// bind came from.
    #[serde(skip, default)]
    pub previous_entry_id_text: String,
    /// 1-based row of the `<sce:entry-flag-bind>` element, so a refusal of
    /// this bind names the row it is written on. Skipped from serialization,
    /// as every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// Which entries a chain admits (docs/adr/0173 decision 5): `<sce:tlv-chain
/// unknown-mandatory="refuse" mandatory-flag="<carrier>.<flag>">` with one `<sce:known>` per
/// identity it knows. An entry of an identity it does not know is refused where the flag marks it
/// mandatory and read past where it does not, and a second entry of a known identity whose repeat
/// is `refuse` is refused; a participant's read judges each entry so before it is shown to the
/// hook.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TlvAdmission {
    /// The flags carrier of the entry codec `mandatory-flag` names: the carrier the chain's
    /// `entry-id` reads.
    pub mandatory_carrier: String,
    /// The one-bit flag of that carrier that marks an entry mandatory.
    pub mandatory_flag: String,
    /// The identities the chain knows, in the order the author wrote them.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub known: Vec<TlvKnown>,
    /// The value of a flag of the carrier that is reserved (`reserved-flag="<carrier>.<flag>"
    /// reserved-value="V"`, docs/adr/0199, D2), which a set that refuses it refuses first, and the
    /// document's own rules where the chain refuses it ([`TlvReserved::refuse`]). Absent from the
    /// serialized form when `None`, so a document that does not use it keeps its AST.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reserved: Option<TlvReserved>,
    /// Whether the chain's parts are placed by identity (`place="by-identity"`, docs/adr/0199,
    /// D7): the codec's parts hold the entry of each known identity in a member of its own, named
    /// by its `keep`, and the entries the sender forwards unread, and its writer writes them in the
    /// order the document states the identities. `false`, the default, holds the chain as the list
    /// of its entries, and is absent from the serialized form.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub place_by_identity: bool,
    /// What the codec's parts hold of the chain beside the identities it keeps (`tail="list|none"`,
    /// docs/adr/0180, amendment of 2026-12-18): where it is stated, each identity the chain keeps
    /// is written from a field of its own of the codec's parts, in the order the document states
    /// them, and the chain's member of the parts holds the entries written after them, or is
    /// absent. Absent from the serialized form when `None`, the chain then held as the list of
    /// its entries, so a document that does not use it keeps its AST.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tail: Option<TlvTail>,
    /// 1-based row of the `<sce:tlv-chain>` that states it, so a refusal of it names the row.
    /// Skipped from serialization, as every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// One identity a chain knows (`<sce:known id="..." repeat="...">`, docs/adr/0173 decision 5).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TlvKnown {
    /// The identity the chain's `entry-id` reads, with the mandatory flag clear: the identity the
    /// chain knows is it and [`Self::mandatory`] together, whole, as the wire carries it
    /// (docs/adr/0199, amendment of 2026-12-10).
    pub id: u64,
    /// How the author spelled [`Self::id`] — see [`crate::source_literal`]. Empty when no source
    /// document is where it came from.
    #[serde(skip, default)]
    pub id_text: String,
    /// What a second entry of this identity does.
    pub repeat: TlvRepeat,
    /// The field the codec's view keeps the entry of this identity in
    /// (`keep="<field>"`, docs/adr/0180, D6): the last entry of it the chain
    /// holds, and none where it holds none. `None` where the view keeps none.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub keep: Option<String>,
    /// The build feature the identity is known under (`feature="<name>"`, docs/adr/0199, D3,
    /// spelled and read as an arm's of docs/adr/0072): in a build without it the identity is
    /// unknown. `None` where it is known in every build.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub feature: Option<String>,
    /// The import alias of the codec the entry's body is read by (`body="<alias>"`,
    /// docs/adr/0199, D4): the bytes the entry occupies past its identifier carrier, whose
    /// refusal by that codec is the entry's. `None` where no codec reads it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub body: Option<String>,
    /// The mandatory mark the identity's entries bear (`mandatory="true|false"`, required,
    /// docs/adr/0199, amendment of 2026-12-10), a bit of the identity the chain knows: an entry
    /// whose mandatory flag says otherwise is an entry of an identity the chain does not know.
    pub mandatory: bool,
    /// 1-based row of the `<sce:known>` element. Skipped from serialization, as every `line` on
    /// this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

impl TlvKnown {
    /// Whether the Rust view keeps the body of this identity as the view of the codec its body
    /// is read by, in place of its entry (docs/adr/0180, D6, amendment of 2026-12-22): it names
    /// a field to keep in and the codec of its body, and every build knows it. One known only
    /// under a feature keeps its entry: its body's codec is compiled only in a build with the
    /// feature (docs/adr/0072), and the field is one of every build.
    pub fn keeps_its_body(&self) -> bool {
        self.keep.is_some() && self.body.is_some() && self.feature.is_none()
    }
}

/// A value a chain reserves of a flag of its entries' identifier carrier (docs/adr/0199, D2).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TlvReserved {
    /// The flags carrier of the entry codec `reserved-flag` names: the carrier the chain's
    /// `entry-id` reads.
    pub carrier: String,
    /// The flag of that carrier, one bit or more, the reserved value is held in.
    pub flag: String,
    /// The reserved value of the flag.
    pub value: u64,
    /// How the author spelled [`Self::value`] — see [`crate::source_literal`]. Empty when no
    /// source document is where it came from.
    #[serde(skip, default)]
    pub value_text: String,
    /// Whether the chain's own rule refuses an entry of the value (`reserved="refuse"`,
    /// docs/adr/0199, D2, amendment of 2026-12-31): a read judged by the document's own rules
    /// refuses the frame with it. `false`, the default (`"read"`), judges the entry there as any
    /// other, and is absent from the serialized form. A set a document names keeps its own answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub refuse: bool,
}

/// A set of rules a read may judge the chains that state their admission by
/// (`<sce:admission-set>`, docs/adr/0199, D1): a child of a codec document's root, printed as a
/// `static` of the codec's module a reader names on the cursor of its read. Each rule's default is the
/// document's admission of docs/adr/0173 decision 5.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AdmissionSetDecl {
    /// The set's name, in a build feature's grammar (`[a-z][a-z0-9-]*`), distinct within its
    /// document.
    pub name: String,
    /// Whether an entry of an identity the chain does not know and marked mandatory refuses the
    /// frame (`unknown-mandatory="refuse"`, the default) or is read past (`"read-past"`).
    pub refuse_unknown_mandatory: bool,
    /// Whether an entry whose carrier holds the chain's reserved value refuses the frame
    /// (`reserved="refuse"`) or is judged as any other (`"read"`, the default), whatever the
    /// chain's own rule says of it ([`TlvReserved::refuse`]).
    pub refuse_reserved: bool,
    /// Whether the bytes a known identity's body leaves unread refuse the frame
    /// (`unread-body="refuse"`) or are read past (`"read-past"`, the default).
    pub refuse_unread_body: bool,
    /// The known identities whose body the set reads by a codec of its own (`<sce:body>`,
    /// docs/adr/0199, amendment of 2026-12-10), in the order the set names them. Empty for a set
    /// that reads every body by the document's codec, and then left out of the serialized model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bodies: Vec<SetBodyDecl>,
    /// 1-based row of the `<sce:admission-set>` element. Skipped from serialization, as every
    /// `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// A known identity whose body an admission set reads by a codec of its own (`<sce:body
/// chain="..." id="..." codec="..."/>` in an `<sce:admission-set>`, docs/adr/0199, amendment of
/// 2026-12-10): the chain of the document that knows it, the identity as that chain's
/// `<sce:known id>` states it, and the import alias of the codec the body is read by in place of
/// the document's.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SetBodyDecl {
    /// The id of the document's `<sce:tlv-chain>` that knows the identity.
    pub chain: String,
    /// The identity, as the chain's `<sce:known id>` states it.
    pub id: u64,
    /// How the author spelled [`Self::id`], see [`crate::source_literal`]. Empty when no source
    /// document is where it came from.
    #[serde(skip, default)]
    pub id_text: String,
    /// The import alias of the codec the body is read by.
    pub codec: String,
    /// 1-based row of the `<sce:body>` element. Skipped from serialization, as every `line` on
    /// this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// What the parts of a codec hold of a chain written from its kept identities beside them
/// (`tail="list|none"`, docs/adr/0180, amendment of 2026-12-18): each identity the chain keeps
/// (`keep`) in every build, other than one an `<sce:entry-flag-bind>` of the chain waits for, is
/// written from a field of its own of the codec's parts, its body's parts, before the entries
/// written after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub enum TlvTail {
    /// The entries written after the kept ones, held as a list.
    #[serde(rename = "list")]
    List,
    /// No list: the chain is written from its kept fields alone.
    #[serde(rename = "none")]
    Unlisted,
}

/// What a chain does with a second entry of an identity it knows: `last` (the default) shows every
/// occurrence in chain order, so a hook that keeps by identity holds the last; `refuse` refuses the
/// frame at the second occurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TlvRepeat {
    Last,
    Refuse,
}

/// Bit size specification for codec fields.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "type")]
pub enum BitSize {
    /// Fixed bit count: 8, 16, 24, 32, 64.
    Fixed { bits: u32 },
    /// Remaining bytes from byte offset to end of frame.
    Tail,
    /// Size held by another field, the one `sce:length-field` names: a
    /// sibling's id, or `<carrier>.<flag>`. The parser refuses a
    /// `length-ref` field that names none, so every length-ref field has the
    /// field its length is read from.
    LengthRef { length_field: String },
    /// Variable-length encoded integer (RFC §synth-5-B Appendix B). The
    /// `width_bits` cap (16/32/64) names the value-type max width; the
    /// wire occupies at most `ceil((width_bits - 1) / 7)` bytes — the
    /// canonical Zenoh ZInt cap, in which the final byte carries a full
    /// 8 data bits so a u64 tops out at 9 bytes (not 10). Canonical
    /// Zenoh ZInt is `Vle { width_bits: 64 }`.
    Vle { width_bits: u32 },
    /// QUIC variable-length integer (RFC 9000 §16, docs/adr/0198): the two
    /// highest bits of the first byte name a length of 1, 2, 4 or 8 bytes,
    /// and the rest of them hold the value, most significant first, so a
    /// value holds at most 62 bits ([`QUIC_VARINT_MAX`]). `width_bits`
    /// (8/16/32/64) is the width of the field's unsigned type, which bounds
    /// the value a decode accepts; an encode writes the shortest length that
    /// holds the value ([`quic_varint_cap_bytes`] at most), and a decode
    /// reads every length.
    QuicVarint { width_bits: u32 },
    /// RFC §synth-5-B B2 repeat primitive — list of imported-codec elements.
    /// The decoded host type is `Vec<T>` / `std::vector<T>` / ... where
    /// T is resolved via the field's [`CodecField::repeat_body_alias`].
    /// `count_ref` selects the loop termination strategy
    /// (length-field vs until-eof).
    Repeat { count_ref: CountRef },
    /// RFC §synth-5-B B3 TLV chain primitive — bounded extension list
    /// (Type-Length-Value). Iteratively decodes entries up to
    /// `max_depth` (RFC: "iterative, never recursive"); an entry past it
    /// is refused as `TooManyElements`. Entry body
    /// codec is resolved via [`CodecField::tlv_chain_body_alias`]
    /// (mirrors `repeat_body_alias`). MCU-class — emits only on Rust +
    /// C11; cpp/kotlin/go/python codecs containing this field type are
    /// rejected at codegen via `codegen/mcu-class-kind-on-non-mcu-language`
    /// (the existing kind-class diagnostic is repurposed at the
    /// codec-content granularity, see RFC §synth-5-B "MCU-only codec
    /// sub-features").
    TlvChain {
        /// The most entries a frame's chain holds, where the protocol bounds
        /// it; `None` where it states none (docs/adr/0077 §7). A walk reads
        /// each entry's header, so a chain with no depth still moves.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_depth: Option<u32>,
        /// RFC §synth-5-B — termination strategy. Defaults to
        /// `ExhaustOrDepth` for backward-compat with trunk fixtures
        /// (cursor-exhaust + max_depth). `EntryFlag(flag_name)` reads
        /// the entry's named flag after each decode and terminates
        /// the loop when the flag is clear — required when something
        /// follows the chain on the wire (zenoh-pico ext chains
        /// followed by message body variants).
        #[serde(skip_serializing_if = "is_exhaust_or_depth", default)]
        terminate_on: TlvTerminateStrategy,
        /// Which part of an entry identifies its kind. `None` for a chain
        /// no `sce:present-if` reads; required by the parser when one does
        /// (`<chain>.has(<value>)`). Absent from the serialized form when
        /// `None`, so a document that does not use it keeps its AST.
        #[serde(skip_serializing_if = "Option::is_none", default)]
        entry_id: Option<TlvEntryId>,
        /// The entry codec's flag-inputs this chain supplies entry by entry
        /// ([`TlvEntryFlagBind`]), in the order the author wrote them. Needs
        /// `entry_id`, which is what each value is read from. Absent from the
        /// serialized form when empty, so a document that does not use it keeps
        /// its AST.
        #[serde(skip_serializing_if = "Vec::is_empty", default)]
        entry_binds: Vec<TlvEntryFlagBind>,
        /// Which entries the chain admits ([`TlvAdmission`], docs/adr/0173 decision 5), where the
        /// document states it. Needs `entry_id`, whose values its known identities are. Absent from
        /// the serialized form when `None`, so a document that does not use it keeps its AST. Held
        /// behind a box, so a chain's admission does not size every other `BitSize`.
        #[serde(skip_serializing_if = "Option::is_none", default)]
        admission: Option<Box<TlvAdmission>>,
    },
    /// RFC §synth-5-B embed primitive — single imported-codec field embedded inline.
    /// The host language emits a nested struct of the imported codec's
    /// type; the streaming codec calls the imported codec's
    /// decode/encode for this position. No wire-level boundary bytes
    /// (no length prefix, no tag) — the embedded codec's own field
    /// layout consumes/produces bytes directly. Imported codec is
    /// resolved via [`CodecField::embed_body_alias`] (mirrors
    /// `repeat_body_alias`). RFC §synth-5-B parent-flag threading
    /// applies when the embedded codec declares
    /// `<sce:requires-parent-flags>`.
    ///
    /// First reachable consumer: zenoh-pico declare/undeclare bodies
    /// (decl_keyexpr, decl_subscriber, decl_queryable, decl_token)
    /// embed `codec_zenoh_wireexpr` after a VLE id field.
    Embed,
}

impl BitSize {
    /// How the document states this size, for a diagnostic that quotes it
    /// back: the `sce:bit-size` value where one was written (`tail`,
    /// `length-ref`, `vle`, a bit count), and the element that implies the
    /// size where none was (`<sce:repeat>`, `<sce:tlv-chain>`,
    /// `<sce:embed>`).
    pub fn as_attr(&self) -> String {
        match self {
            Self::Fixed { bits } => bits.to_string(),
            Self::Tail => "tail".into(),
            Self::LengthRef { .. } => "length-ref".into(),
            Self::Vle { .. } => "vle".into(),
            Self::QuicVarint { .. } => "quic-varint".into(),
            Self::Repeat { .. } => "<sce:repeat>".into(),
            Self::TlvChain { .. } => "<sce:tlv-chain>".into(),
            Self::Embed => "<sce:embed>".into(),
        }
    }

    /// The bits of the number a frame holds in a field of this size, the whole
    /// of it, or `None` for a size that is of no number: a fixed size its bits;
    /// a `vle` those of its type, since every backend's decode refuses a larger
    /// value (`VleWidthOverflow`); a `quic-varint` those of its type and
    /// sixty-two at most, the two highest bits of its first byte being its
    /// length ([`QUIC_VARINT_MAX`], docs/adr/0198). What a carrier's flags may
    /// name, what a record view holds a carrier's flags to, the domain of an
    /// integer field and the largest length or count the encode derives into
    /// one are read from it. Matched with no catch-all, so a new size states
    /// whether it is a number and of how many bits.
    pub(crate) fn number_bits(&self) -> Option<u32> {
        match self {
            Self::Fixed { bits } => Some(*bits),
            Self::Vle { width_bits } => Some(*width_bits),
            Self::QuicVarint { width_bits } => Some(quic_varint_value_bits(*width_bits)),
            Self::Tail
            | Self::LengthRef { .. }
            | Self::Repeat { .. }
            | Self::TlvChain { .. }
            | Self::Embed => None,
        }
    }
}

/// Canonical Zenoh ZInt byte cap for a `width_bits`-wide VLE field: the
/// final byte carries a full 8 data bits (the continuation flag is
/// reused as the high data bit), so a W-bit value occupies at most
/// `ceil((W - 1) / 7)` bytes — one fewer than naive base-128 when `W`
/// is a multiple of 8. u64 -> 9 (not 10), u32 -> 5, u16 -> 3 (RFC
/// §synth-5-B App. B). The single byte-count SSOT shared by the size of a
/// codec's largest frame ([`crate::forge::codec_size`]) and the generator's
/// VLE encode/`vle_max_bytes` emission, so worst-case sizing and the emitted
/// continuation-loop bound never diverge.
///
/// An encode bound only: it is the longest *minimal* encoding of a W-bit
/// value, which is what every encode writes. The wire of every width is a
/// ZInt64, and a decode reads every encoding of a value its type holds, the
/// padded ones included, up to nine bytes at every width; no decode-side
/// figure (what a peer may send, what a read may consume) is derived from
/// this one: that is [`ZINT_MAX_BYTES`] ([`FrameBound::Received`]).
pub fn vle_cap_bytes(width_bits: u32) -> u32 {
    (width_bits - 1).div_ceil(7)
}

/// The most bytes one ZInt takes on the wire, at every width: eight bytes of
/// seven data bits and a continuation flag, then one of eight data bits. A
/// decode reads a VLE field of any width as one ZInt and bounds its value, so
/// a peer may pad a narrow field's value to this many bytes and the decode
/// accepts it.
pub(crate) const ZINT_MAX_BYTES: u32 = 9;

/// The largest value a QUIC variable-length integer holds: 62 bits, the two
/// highest bits of its first byte naming its length (RFC 9000 §16). A value
/// of a 64-bit `quic-varint` field past it has no encoding (docs/adr/0198).
pub const QUIC_VARINT_MAX: u64 = (1 << 62) - 1;

/// The most bytes one QUIC variable-length integer takes on the wire, at
/// every width: eight. A decode reads every length the prefix names, so a peer
/// may pad a narrow field's value to this many bytes and the decode accepts it.
pub(crate) const QUIC_VARINT_MAX_BYTES: u32 = 8;

/// The bytes of the shortest QUIC variable-length integer of the largest
/// value a `width_bits`-wide field holds: what an encode of the field writes at
/// most. One byte holds 6 bits, two 14, four 30 and eight 62 (RFC 9000 §16),
/// so a `u8` is at most 2, a `u16` 4, a `u32` and a `u64` 8. An encode bound
/// only, as [`vle_cap_bytes`] is: a decode reads up to
/// [`QUIC_VARINT_MAX_BYTES`] at every width.
pub(crate) fn quic_varint_cap_bytes(width_bits: u32) -> u32 {
    match width_bits {
        0..=6 => 1,
        7..=14 => 2,
        15..=30 => 4,
        _ => QUIC_VARINT_MAX_BYTES,
    }
}

/// The bits of the value a `quic-varint` field of `width_bits` carries: its
/// type's width, and 62 for a 64-bit one, the most the encoding holds
/// (docs/adr/0198).
pub(crate) fn quic_varint_value_bits(width_bits: u32) -> u32 {
    width_bits.min(62)
}

/// Which side of the wire a codec's largest frame is counted for. The two
/// differ in one place, a VLE field: an encode writes the minimal ZInt of its
/// value ([`vle_cap_bytes`] at most), and a decode accepts any encoding of a
/// value the field holds, so a frame a peer sends and the decode accepts can
/// be longer than any frame the encode writes ([`ZINT_MAX_BYTES`] per VLE).
/// Every other field is bounded alike on both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameBound {
    /// The largest frame an encode writes: what sizes an encode buffer, a
    /// transmit slot, a broadcast-log entry.
    Written,
    /// The largest frame a decode accepts: what sizes a buffer a received
    /// frame is held in before it is decoded.
    Received,
}

impl FrameBound {
    /// The most bytes a VLE field of `width_bits` takes on this side.
    pub fn vle_bytes(self, width_bits: u32) -> u32 {
        match self {
            FrameBound::Written => vle_cap_bytes(width_bits),
            FrameBound::Received => ZINT_MAX_BYTES,
        }
    }

    /// The most bytes a `quic-varint` field of `width_bits` takes on this
    /// side: the shortest encoding of its largest value written, any of the
    /// four lengths received (docs/adr/0198).
    pub fn quic_varint_bytes(self, width_bits: u32) -> u32 {
        match self {
            FrameBound::Written => quic_varint_cap_bytes(width_bits),
            FrameBound::Received => QUIC_VARINT_MAX_BYTES,
        }
    }
}

/// Whether `bytes`, a codec's largest frame
/// ([`crate::forge::codec_size::largest_frame_bytes`]), is a size every target
/// the generated code builds for can state: one that
/// fits `u32`, the narrowest `usize` and `size_t` among them. A larger frame has
/// no buffer one could reserve for it, so a backend states no constant of it and
/// reserves nothing for it, and a buffer grows to what is written.
pub fn frame_bytes_fit_every_target(bytes: u64) -> bool {
    bytes <= u64::from(u32::MAX)
}

/// A single named bit-range on a `<sce:flags>` carrier field — RFC §synth-5-B
/// flags primitive. `bit` is the LSB position within the carrier's number
/// (0 = LSB), validated at parse time against the bits a frame holds of it
/// ([`BitSize::number_bits`]). `width` is the contiguous
/// bit-range size (defaults to 1 for the single-bit shape; >1 for
/// multi-bit accessors like Zenoh's `_z_n_qos_t._val.priority:3`).
/// `bit + width` within those bits is parser-enforced; per-flag
/// bit-ranges within the same carrier may not overlap.
///
/// `value` is the optional wire-constant baked into the carrier's
/// `Default::default()` (variant default-arm uniformity).
/// Authors declare this on an inner codec's MID flag so the codec's
/// default instance is wire-valid for its own dispatch tag — required
/// for round-trip uniformity when the codec is referenced as the
/// declared default arm of an outer `<sce:variant>`. The masked
/// constant `(value & ((1 << width) - 1)) << bit` ORs into the
/// carrier's Default. `None` ⇒ no constant, Default zero-fills the
/// bit-range (back-compat with goldens that predate the attribute). Stored as
/// `u64` to fit any carrier width up to uint64.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FlagDef {
    pub name: String,
    pub bit: u32,
    pub width: u32,
    /// Optional wire-constant — see field doc. Skipped from
    /// serialization when `None` so goldens that predate this
    /// attribute keep their on-disk shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u64>,
    /// How the author spelled [`Self::value`], when a source document
    /// is where it came from.
    ///
    /// A wire constant is written in hex, and the value alone puts `1`
    /// on the pseudocode review surface where the author wrote `0x01`
    /// — see [`crate::source_literal`]. `#[serde(skip)]` because this
    /// is the author's spelling, not a fact a consumer computes with.
    #[serde(skip, default)]
    pub value_text: String,
    /// The one value the frame holds in this flag (`fixed="0x1D"`,
    /// docs/adr/0100 §3): the encode writes it, the decode refuses any other,
    /// and no backend holds a member of it. `None` for a flag the value
    /// states. Never beside `value`, which seeds the default and is held by
    /// no decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<u64>,
    /// How the author spelled [`Self::fixed`], as [`Self::value_text`] is
    /// how they spelled `value`.
    #[serde(skip, default)]
    pub fixed_text: String,
    /// 1-based row of the `<sce:flag>` element, so a refusal of this flag
    /// names the row it is declared on. Skipped from serialization, as
    /// every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

impl FlagDef {
    /// The constant the document states of this flag's bits, by whichever
    /// attribute states it: `fixed`, which every decode holds a frame to, or
    /// `value`, which seeds the default alone (docs/adr/0100 §3). What a
    /// default instance holds in the bits, and what the tag of a peek-byte
    /// parent's arm is held equal to.
    pub fn constant(&self) -> Option<u64> {
        self.fixed.or(self.value)
    }
}

/// RFC §synth-5-B present-if predicate scope —
/// distinguishes the local form (carrier in same codec) from the
/// flag-input form (bare name resolves to a declared
/// `<sce:flag-input>`, passed as a positional typed parameter).
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum PresentIfScope {
    /// `<field_id>.<flag_name>` — local form. Carrier is a
    /// flags-bearing sibling field declared earlier in the same
    /// codec; predicate reads `(self.<carrier> & mask) != 0`.
    ///
    /// `#[default]` (Local) matches the existing `is_local_scope`
    /// skip predicate so the schema-vs-wire alignment holds: when
    /// scope is Local, emit skips; when emit skips, deserialise
    /// rehydrates to Local.
    #[default]
    Local,
    /// `<name>` (bare, no dot) — flag-input form. Resolves to a
    /// declared `<sce:flag-input name="X">` on the codec itself; the
    /// input arrives as a typed positional parameter (`X: u8` for a
    /// one-bit input). Predicate reads `(X & ((1<<width)-1)) != 0` against
    /// the parameter directly — no carrier-byte threading, no struct
    /// prefix.
    Input,
    /// `<chain_id>.has(<value>)` — chain-membership form. `field_id` names
    /// a `<sce:tlv-chain>` declared earlier in the same codec, and the
    /// predicate is true iff one of the entries that chain decoded carries
    /// the identifier `entry_id`. What counts as an entry's identifier is
    /// the chain's own `entry-id` declaration ([`TlvEntryId`]), so the
    /// predicate says which kind to look for and the chain says where to
    /// look. A chain that is itself gated off holds no entries, so the
    /// predicate is false for it and `!<chain>.has(<value>)` is true.
    Chain,
}

/// One test a gate reads (docs/adr/0100 §1.3): a flag of a flags-bearing
/// sibling field declared earlier in the same codec (Local scope), a declared
/// `<sce:flag-input>` on the codec itself (Input scope), or the entries an
/// earlier `<sce:tlv-chain>` decoded (Chain scope).
///
/// The author writes each form as:
///   - `<field_id>.<flag_name>` (Local) — the named bits of the carrier;
///   - `<name>` (Input) — the named flag input; `field_id` is empty, the
///     carrier being the codec's own parameter;
///   - `<chain_id>.has(<value>)` (Chain) — whether an entry of the chain
///     carries the identifier `value`; `flag_name` is empty, since the chain,
///     not a flag, is what is tested.
///
/// As a truth value a one-bit flag or input holds where it is set, and a
/// chain's test where the chain holds such an entry; a flag or an input wider
/// than one bit is read only through a [`PresentIfComparison`].
///
/// Equality is by what the atom reads: the author's spelling of `entry_id`
/// (`0x2` against `2`) is not part of it, because the co-gating check asks
/// whether two predicates say the same thing.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PresentIfAtom {
    /// Atom scope. Defaults to `Local`; serialized only for non-Local scopes
    /// (`Input`, `Chain`), so a local atom keeps the shape it had.
    #[serde(default, skip_serializing_if = "is_local_scope")]
    pub scope: PresentIfScope,
    /// Carrier field id when `scope = Local`; the chain's field id when
    /// `scope = Chain`. Empty when `scope = Input` (the carrier is the
    /// codec's own `<sce:flag-input>` parameter named by `flag_name`).
    pub field_id: String,
    /// The flag of the carrier when `scope = Local`, the flag input when
    /// `scope = Input`; empty when `scope = Chain`.
    pub flag_name: String,
    /// The identifier a `Chain`-scope atom looks for among the chain's
    /// decoded entries. `None` for every other scope, and absent from the
    /// serialized form then.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub entry_id: Option<u64>,
    /// How the author spelled [`Self::entry_id`]. The value alone puts `2`
    /// on the pseudocode review surface where the author wrote `0x2` — see
    /// [`crate::source_literal`]. Empty when no source document is where
    /// the atom came from.
    #[serde(skip, default)]
    pub entry_id_text: String,
}

impl PartialEq for PresentIfAtom {
    /// Every field but [`PresentIfAtom::entry_id_text`]: two atoms that test
    /// the same thing are equal however their numbers were written.
    fn eq(&self, other: &Self) -> bool {
        self.scope == other.scope
            && self.field_id == other.field_id
            && self.flag_name == other.flag_name
            && self.entry_id == other.entry_id
    }
}

impl Eq for PresentIfAtom {}

impl PresentIfAtom {
    /// The flag `flag` of the carrier `carrier`, a field of the codec.
    pub fn local(carrier: &str, flag: &str) -> Self {
        PresentIfAtom {
            scope: PresentIfScope::Local,
            field_id: carrier.to_string(),
            flag_name: flag.to_string(),
            entry_id: None,
            entry_id_text: String::new(),
        }
    }

    /// The flag input `name` of the codec.
    pub fn input(name: &str) -> Self {
        PresentIfAtom {
            scope: PresentIfScope::Input,
            field_id: String::new(),
            flag_name: name.to_string(),
            entry_id: None,
            entry_id_text: String::new(),
        }
    }

    /// Whether the chain `chain` holds an entry of the identifier `id`, which
    /// the author spelled `text`.
    pub fn chain(chain: &str, id: u64, text: &str) -> Self {
        PresentIfAtom {
            scope: PresentIfScope::Chain,
            field_id: chain.to_string(),
            flag_name: String::new(),
            entry_id: Some(id),
            entry_id_text: text.to_string(),
        }
    }
}

impl std::fmt::Display for PresentIfAtom {
    /// The atom as the author writes it: `carrier.flag`, `input`, or
    /// `chain.has(value)`, the value as it was written.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.scope {
            PresentIfScope::Local => write!(f, "{}.{}", self.field_id, self.flag_name),
            PresentIfScope::Input => f.write_str(&self.flag_name),
            PresentIfScope::Chain => write!(
                f,
                "{}.has({})",
                self.field_id,
                crate::source_literal::as_written(
                    &self.entry_id_text,
                    self.entry_id.unwrap_or_default()
                )
            ),
        }
    }
}

/// The test a comparison of a gate makes of its operand (docs/adr/0100 §1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum PresentIfOp {
    /// `==`: the operand holds the constant.
    Eq,
    /// `!=`: the operand holds a value other than the constant.
    Ne,
}

impl PresentIfOp {
    /// The operator as the author writes it.
    pub fn spelled(self) -> &'static str {
        match self {
            PresentIfOp::Eq => "==",
            PresentIfOp::Ne => "!=",
        }
    }

    /// Whether `operand` passes the test against `constant`.
    pub fn holds(self, operand: u64, constant: u64) -> bool {
        match self {
            PresentIfOp::Eq => operand == constant,
            PresentIfOp::Ne => operand != constant,
        }
    }
}

/// A comparison of a gate (docs/adr/0100 §1.3): a flag of a carrier or a flag
/// input wider than one bit, tested against a constant its width holds.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PresentIfComparison {
    /// The flag or input compared: an atom of the Local or the Input scope.
    pub operand: PresentIfAtom,
    /// The test.
    pub op: PresentIfOp,
    /// The constant.
    pub value: u64,
    /// How the author spelled [`Self::value`]; empty when no source document
    /// is where the comparison came from.
    #[serde(skip, default)]
    pub value_text: String,
}

impl PartialEq for PresentIfComparison {
    /// Every field but [`PresentIfComparison::value_text`].
    fn eq(&self, other: &Self) -> bool {
        self.operand == other.operand && self.op == other.op && self.value == other.value
    }
}

impl Eq for PresentIfComparison {}

/// The condition of `sce:present-if` (docs/adr/0100 §1.3): a formula of the
/// propositional calculus over the atoms a codec reads, a one-bit flag, a
/// one-bit flag input or a chain's membership, and the comparisons of a wider
/// flag or input with a constant.
///
/// The author writes it with `!`, `&&`, `||` and parentheses, `!` binding
/// tightest, then a comparison, then `&&`, then `||`. The parser keeps a
/// conjunction and a disjunction of two operands or more flat
/// (`a || b || c` is one [`PresentIfPredicate::Or`] of three), and a double
/// negation as what it negates, so the grammar of a disjunction of atoms, each
/// negated or not, which every gate before this one was written in, is read as
/// the [`PresentIfPredicate::clauses`] it was.
///
/// Two predicates are the same predicate for the co-gating rules when they have
/// the same truth table over the atoms they read
/// ([`PresentIfPredicate::same_meaning`]).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum PresentIfPredicate {
    /// One atom, read as a truth value.
    Atom(PresentIfAtom),
    /// The negation of a formula.
    Not(Box<PresentIfPredicate>),
    /// The conjunction of two formulas or more.
    And(Vec<PresentIfPredicate>),
    /// The disjunction of two formulas or more.
    Or(Vec<PresentIfPredicate>),
    /// A comparison of a multi-bit flag or input with a constant.
    Cmp(PresentIfComparison),
}

/// A clause of a gate written in the grammar of a disjunction of atoms
/// ([`PresentIfPredicate::clauses`]): an atom, negated or not.
#[derive(Debug, Clone, Copy)]
pub struct PresentIfLiteral<'a> {
    /// The atom.
    pub atom: &'a PresentIfAtom,
    /// Whether the clause holds where the atom does not.
    pub negate: bool,
}

impl std::ops::Deref for PresentIfLiteral<'_> {
    type Target = PresentIfAtom;

    fn deref(&self) -> &PresentIfAtom {
        self.atom
    }
}

/// The most rows [`PresentIfPredicate::same_meaning`] writes of a truth
/// table; two predicates whose table is larger are the same predicate only
/// where they are written alike.
const MOST_TRUTH_TABLE_ROWS: usize = 1 << 16;

impl PresentIfPredicate {
    /// The clause `atom`, negated where `negate` is.
    pub fn literal(atom: PresentIfAtom, negate: bool) -> Self {
        if negate {
            PresentIfPredicate::Not(Box::new(PresentIfPredicate::Atom(atom)))
        } else {
            PresentIfPredicate::Atom(atom)
        }
    }

    /// The formula as one clause, an atom negated or not, or `None` where it
    /// is another formula.
    pub fn as_literal(&self) -> Option<PresentIfLiteral<'_>> {
        match self {
            PresentIfPredicate::Atom(atom) => Some(PresentIfLiteral {
                atom,
                negate: false,
            }),
            PresentIfPredicate::Not(inner) => match inner.as_ref() {
                PresentIfPredicate::Atom(atom) => Some(PresentIfLiteral { atom, negate: true }),
                _ => None,
            },
            _ => None,
        }
    }

    /// The clauses of the formula, in the order its author joined them, where
    /// it is a disjunction of clauses or one clause: the grammar every
    /// backend prints (docs/adr/0100, Landing order step 1). `None` for any
    /// other formula, a conjunction, a negated group or a comparison among
    /// them, which a backend refuses by name until it prints one
    /// (`codec_construct_refusal`).
    pub fn clauses(&self) -> Option<Vec<PresentIfLiteral<'_>>> {
        match self {
            PresentIfPredicate::Or(each) => each.iter().map(Self::as_literal).collect(),
            other => other.as_literal().map(|literal| vec![literal]),
        }
    }

    /// Whether the formula is a disjunction of clauses or one clause
    /// ([`Self::clauses`]).
    pub fn is_clause_list(&self) -> bool {
        self.clauses().is_some()
    }

    /// Every atom the formula reads, a comparison's operand among them, in the
    /// order its author wrote them, as often as it is written.
    pub fn atoms(&self) -> Vec<&PresentIfAtom> {
        let mut out = Vec::new();
        self.collect_atoms(&mut out);
        out
    }

    fn collect_atoms<'a>(&'a self, out: &mut Vec<&'a PresentIfAtom>) {
        match self {
            PresentIfPredicate::Atom(atom) => out.push(atom),
            PresentIfPredicate::Cmp(cmp) => out.push(&cmp.operand),
            PresentIfPredicate::Not(inner) => inner.collect_atoms(out),
            PresentIfPredicate::And(each) | PresentIfPredicate::Or(each) => {
                for p in each {
                    p.collect_atoms(out);
                }
            }
        }
    }

    /// Every atom the formula reads as a truth value, not a comparison's
    /// operand, in the order its author wrote them.
    pub fn truth_atoms(&self) -> Vec<&PresentIfAtom> {
        let mut out = Vec::new();
        self.collect_truth_atoms(&mut out);
        out
    }

    fn collect_truth_atoms<'a>(&'a self, out: &mut Vec<&'a PresentIfAtom>) {
        match self {
            PresentIfPredicate::Atom(atom) => out.push(atom),
            PresentIfPredicate::Cmp(_) => {}
            PresentIfPredicate::Not(inner) => inner.collect_truth_atoms(out),
            PresentIfPredicate::And(each) | PresentIfPredicate::Or(each) => {
                for p in each {
                    p.collect_truth_atoms(out);
                }
            }
        }
    }

    /// Every comparison of the formula, in the order its author wrote them.
    pub fn comparisons(&self) -> Vec<&PresentIfComparison> {
        let mut out = Vec::new();
        self.collect_comparisons(&mut out);
        out
    }

    fn collect_comparisons<'a>(&'a self, out: &mut Vec<&'a PresentIfComparison>) {
        match self {
            PresentIfPredicate::Atom(_) => {}
            PresentIfPredicate::Cmp(cmp) => out.push(cmp),
            PresentIfPredicate::Not(inner) => inner.collect_comparisons(out),
            PresentIfPredicate::And(each) | PresentIfPredicate::Or(each) => {
                for p in each {
                    p.collect_comparisons(out);
                }
            }
        }
    }

    /// The formula that holds exactly where this one does not: the operand
    /// of a negation, or the negation of this formula.
    pub fn negation(&self) -> Self {
        match self {
            PresentIfPredicate::Not(inner) => inner.as_ref().clone(),
            other => PresentIfPredicate::Not(Box::new(other.clone())),
        }
    }

    /// Whether the formula holds where `value` gives the number each atom
    /// reads: a flag's bits, an input's value, or 1 where a chain holds an
    /// entry of the identifier and 0 where it does not. An atom read as a
    /// truth value holds where its number is not 0.
    pub fn holds(&self, value: &mut dyn FnMut(&PresentIfAtom) -> u64) -> bool {
        match self {
            PresentIfPredicate::Atom(atom) => value(atom) != 0,
            PresentIfPredicate::Cmp(cmp) => cmp.op.holds(value(&cmp.operand), cmp.value),
            PresentIfPredicate::Not(inner) => !inner.holds(value),
            PresentIfPredicate::And(each) => {
                for p in each {
                    if !p.holds(value) {
                        return false;
                    }
                }
                true
            }
            PresentIfPredicate::Or(each) => {
                for p in each {
                    if p.holds(value) {
                        return true;
                    }
                }
                false
            }
        }
    }

    /// Whether the two formulas have the same truth table over the atoms they
    /// read (docs/adr/0100 §1.3): each atom ranges over 0, 1, every constant
    /// either compares it with, and one value none of those is, which tells
    /// apart every test the two make of it. Two formulas whose table would
    /// hold more than [`MOST_TRUTH_TABLE_ROWS`] rows are the same only where
    /// they are written alike.
    pub fn same_meaning(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }
        let mut atoms: Vec<(&PresentIfAtom, Vec<u64>)> = Vec::new();
        for p in [self, other] {
            for atom in p.atoms() {
                if !atoms.iter().any(|(known, _)| *known == atom) {
                    atoms.push((atom, vec![0, 1]));
                }
            }
            for cmp in p.comparisons() {
                if let Some((_, values)) =
                    atoms.iter_mut().find(|(known, _)| *known == &cmp.operand)
                {
                    if !values.contains(&cmp.value) {
                        values.push(cmp.value);
                    }
                }
            }
        }
        for (_, values) in &mut atoms {
            if let Some(fresh) = (0u64..).find(|v| !values.contains(v)) {
                values.push(fresh);
            }
        }
        let rows = atoms
            .iter()
            .try_fold(1usize, |rows, (_, values)| rows.checked_mul(values.len()));
        let Some(rows) = rows.filter(|rows| *rows <= MOST_TRUTH_TABLE_ROWS) else {
            return false;
        };
        (0..rows).all(|row| {
            let mut rest = row;
            let assignment: Vec<u64> = atoms
                .iter()
                .map(|(_, values)| {
                    let value = values[rest % values.len()];
                    rest /= values.len();
                    value
                })
                .collect();
            let mut value = |atom: &PresentIfAtom| {
                atoms
                    .iter()
                    .position(|(known, _)| *known == atom)
                    .map_or(0, |at| assignment[at])
            };
            self.holds(&mut value) == other.holds(&mut value)
        })
    }
}

impl std::fmt::Display for PresentIfPredicate {
    /// The formula as the author writes it: a disjunction of clauses reads as
    /// the grammar before the formula read it (`!a.X || b.Y`), and a
    /// conjunction or a disjunction inside another operator is parenthesised
    /// where the precedence of the operators would read it otherwise.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PresentIfPredicate::Atom(atom) => write!(f, "{atom}"),
            PresentIfPredicate::Cmp(cmp) => write!(
                f,
                "{} {} {}",
                cmp.operand,
                cmp.op.spelled(),
                crate::source_literal::as_written(&cmp.value_text, cmp.value)
            ),
            PresentIfPredicate::Not(inner) => match inner.as_ref() {
                PresentIfPredicate::Atom(atom) => write!(f, "!{atom}"),
                other => write!(f, "!({other})"),
            },
            PresentIfPredicate::And(each) => write_joined(f, each, " && ", |p| {
                matches!(p, PresentIfPredicate::And(_) | PresentIfPredicate::Or(_))
            }),
            PresentIfPredicate::Or(each) => {
                write_joined(f, each, " || ", |p| matches!(p, PresentIfPredicate::Or(_)))
            }
        }
    }
}

/// The operands `each` of a conjunction or a disjunction joined by `join`,
/// each one `grouped` answers for in parentheses.
fn write_joined(
    f: &mut std::fmt::Formatter<'_>,
    each: &[PresentIfPredicate],
    join: &str,
    grouped: fn(&PresentIfPredicate) -> bool,
) -> std::fmt::Result {
    for (at, p) in each.iter().enumerate() {
        if at > 0 {
            f.write_str(join)?;
        }
        if grouped(p) {
            write!(f, "({p})")?;
        } else {
            write!(f, "{p}")?;
        }
    }
    Ok(())
}

fn is_local_scope(scope: &PresentIfScope) -> bool {
    matches!(scope, PresentIfScope::Local)
}

/// Caller-supplied flag input — a named flag-shaped input the codec receives
/// from its caller. Replaces the legacy `<sce:requires-parent-flags>`
/// shape: leaf declares logical input names + bit widths only,
/// with no claim about the parent's carrier name or bit position.
///
/// Authored as `<sce:flag-inputs><sce:flag-input name="X" width="N"/>
/// </sce:flag-inputs>` under `<scxml sce:kind="codec">`. The leaf's
/// `decode`/`encode` signature gains one typed parameter per declared
/// input (positional order = declaration order). Predicates inside the
/// leaf body reference the input by bare name (e.g.
/// `sce:present-if="X"`), evaluating `X != 0` on the local typed
/// parameter — no carrier-byte threading, no shift+mask.
///
/// The parent codec, at its `<sce:import>` site, supplies values via
/// `<sce:flag-bind input="X" source="Y.Z"/>` directives — see
/// [`FlagBind`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FlagInput {
    /// Logical input name. Author-visible in predicates
    /// (`present-if="<name>"`) and as a positional parameter in the
    /// generated `decode`/`encode` signatures.
    pub name: String,
    /// Bit-width of the input value, 1 to 64 (docs/adr/0100 §1.4). A one-bit
    /// input is a truth value of a gate; a wider one is read in a gate only
    /// through a comparison, and its value is its low `width` bits.
    pub width: u32,
}

/// Parent-side flag binding — a parent codec's binding of one of its own
/// flags to a leaf's declared flag-input. Lives on `<sce:import>` as a
/// child element: `<sce:import src="..." as="..."><sce:flag-bind
/// input="X" source="Y.Z"/></sce:import>`.
///
/// `source` resolves via the standard dotted-form rule:
///   - `<carrier>.<flag>` ⇒ parent has a local `<sce:flags id="<carrier>">`
///     declaring `<sce:flag name="<flag>" bit=... width=.../>`. Codegen
///     extracts `(carrier_value >> bit) & ((1 << width) - 1)` at the
///     embed call-site and threads it as the leaf's named parameter.
///   - `<name>` (no dot) ⇒ parent has a local `<sce:flag-input name=
///     "<name>" width=.../>` of its own (chain-forwarder pattern). The
///     parent's own input is threaded into the leaf's input by name.
///
/// Cross-doc validator (`validate_cross_codec_flag_bind`, parent-local)
/// confirms each `<sce:flag-bind>` resolves to a parent-side flag-input
/// or carrier+flag; every leaf-declared input is bound exactly once;
/// widths agree.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FlagBind {
    /// Leaf-side input name being supplied.
    pub input: String,
    /// Parent-side source kind, resolved at parse time.
    pub source: FlagBindSource,
    /// 1-based row of the `<sce:flag-bind>` element, so a refusal of this
    /// bind names the row it is written on. Skipped from serialization, as
    /// every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// Resolved flag-bind source. Two variants per the
/// dotted-form rule documented on [`FlagBind`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FlagBindSource {
    /// `source="<carrier>.<flag>"` — parent's local flags-carrier.
    Carrier { carrier: String, flag: String },
    /// `source="<input>"` — parent's own flag-input (chain forwarder).
    Input { name: String },
}

/// The values a frame may hold in an integer field, as `sce:range="min..max"`
/// states them (docs/adr/0100 §6): each end inclusive, an end left out the
/// least or the most value the field holds. A decode refuses a value outside
/// the range (`ValueOutOfRange`), and an encode refuses the same value before
/// it writes a byte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ValueRange {
    /// The least value the range admits; `None` where it leaves the end out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i128>,
    /// The most value the range admits; `None` where it leaves the end out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i128>,
}

impl ValueRange {
    /// The range `text` writes: `min..max`, either end left out, each end an
    /// integer as every `sce:` attribute writes one ([`parse_int_literal`]).
    /// `None` where `text` is no range; whether it is a range of a field is
    /// the parser's question.
    pub fn read(text: &str) -> Option<Self> {
        let (min, max) = text.trim().split_once("..")?;
        let end = |written: &str| -> Option<Option<i128>> {
            let written = written.trim();
            if written.is_empty() {
                Some(None)
            } else {
                parse_int_literal(written).map(Some)
            }
        };
        Some(Self {
            min: end(min)?,
            max: end(max)?,
        })
    }

    /// Whether the range admits `value`.
    pub fn admits(&self, value: i128) -> bool {
        self.min.is_none_or(|min| value >= min) && self.max.is_none_or(|max| value <= max)
    }

    /// The ends a check of a value of `ty` compares with: each end the range
    /// states that is not the least or the most value of `ty`. Every value of
    /// the type lies within those already, so a comparison with one is always
    /// true, which the compilers of the backends say.
    pub fn checked_ends(&self, ty: &SceType) -> (Option<i128>, Option<i128>) {
        let (least, most) = ty.int_value_range().unwrap_or((i128::MIN, i128::MAX));
        (
            self.min.filter(|&min| min != least),
            self.max.filter(|&max| max != most),
        )
    }
}

/// The values a frame can hold in an integer field of the type `sce_type`
/// and the size `bit_size` ([`CodecField::value_domain`]), read before the
/// field is: the numbers of the bits the size has, two's complement where the
/// type is signed, that the type holds.
pub fn value_domain_of(sce_type: &SceType, bit_size: &BitSize) -> Option<(i128, i128)> {
    let (least, most) = sce_type.int_value_range()?;
    let Some(bits) = bit_size.number_bits() else {
        return Some((least, most));
    };
    let numbers = 1i128 << bits.clamp(1, 64);
    let (low, high) = if sce_type.is_signed() {
        (-(numbers / 2), numbers / 2 - 1)
    } else {
        (0, numbers - 1)
    };
    Some((least.max(low), most.min(high)))
}

/// The values a frame holds in an integer field of the type `sce_type` and
/// the size `bit_size`, as the range an encode holds the field's value to
/// (docs/adr/0095, amendment of 2026-12-25): both ends of
/// [`value_domain_of`], the 0 of an unsigned field among them, which the type
/// holds a value to already and no check compares with
/// ([`ValueRange::checked_ends`]). `None` where the bits hold every value of the
/// type, and for a size whose encode writes no fixed number of bits: a `vle`
/// holds its type, and a `quic-varint` refuses what its encoding has no room
/// for itself ([`CodecField::varint_narrower_than_type`]). Matched with no
/// catch-all, so a new size states which it is.
pub(crate) fn range_of_bits(sce_type: &SceType, bit_size: &BitSize) -> Option<ValueRange> {
    match bit_size {
        BitSize::Fixed { .. } => {}
        BitSize::Vle { .. }
        | BitSize::QuicVarint { .. }
        | BitSize::Tail
        | BitSize::LengthRef { .. }
        | BitSize::Repeat { .. }
        | BitSize::TlvChain { .. }
        | BitSize::Embed => return None,
    }
    let (low, high) = value_domain_of(sce_type, bit_size)?;
    (sce_type.int_value_range()? != (low, high)).then_some(ValueRange {
        min: Some(low),
        max: Some(high),
    })
}

/// The range as `sce:range` writes it, in decimal, an end left out written
/// as nothing.
impl std::fmt::Display for ValueRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(min) = self.min {
            write!(f, "{min}")?;
        }
        f.write_str("..")?;
        if let Some(max) = self.max {
            write!(f, "{max}")?;
        }
        Ok(())
    }
}

/// A single field in a codec's byte layout.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CodecField {
    pub id: String,
    /// 1-based row of the element that declares the field, so a refusal
    /// about the field — its place in the declaration order, say — names
    /// the row it is declared on. Skipped from serialization, as every
    /// `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
    pub sce_type: SceType,
    /// Byte offset within the frame.
    pub byte_offset: u32,
    /// Bit offset within the byte (for sub-byte fields).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_offset: Option<u32>,
    /// Bit size of this field.
    pub bit_size: BitSize,
    /// Per-field endianness override.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endian: Option<Endian>,
    /// Maximum size for variable-length fields (tail, length-ref).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,
    /// The limit `sce:max-size` names, written `name=N` (docs/adr/0077, section
    /// 8): `max_size` is the number a build gives the name, or `N` where it gives
    /// none. `None` for a bare number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size_limit: Option<String>,
    /// Whether the limit [`Self::max_size_limit`] names is one the document
    /// declares fixed by the build that compiles the generated tree
    /// (`<sce:build-limit>`, docs/adr/0222): the bound is then the constant that
    /// build supplies, `max_size` is its default, and no analysis reads the
    /// default as the bound ([`Self::bound_at_build`]). Set by
    /// [`CodecModel::mark_bounds_at_build`]. `false` serializes as nothing, so
    /// a document that declares no build limit keeps its `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub max_size_at_build: bool,
    /// Named bits — RFC §synth-5-B flags primitive. Empty for plain
    /// fields; populated when the field was authored as a `<sce:flags>`
    /// container with `<sce:flag name=... bit=N/>` children. Codegen
    /// emits per-flag get/set accessors after the encode/decode methods
    /// without changing the wire layout (the field still occupies the
    /// same bytes as a regular unsigned-int).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub flags: Vec<FlagDef>,
    /// RFC §synth-5-B present-if primitive. `Some(predicate)` when the
    /// field carries a `sce:present-if` attribute, a formula over the flags,
    /// inputs and chains the codec reads (docs/adr/0100 §1.3);
    /// the field's host-language type is wrapped as a per-language
    /// optional (`Option<T>` / `std::optional<T>` / `T?` / `*T` /
    /// `Optional[T]` / `bool has_<id>; T <id>` paired in C11) and the
    /// streaming decode/encode skips the field's bytes when the
    /// predicate is false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub present_if: Option<PresentIfPredicate>,
    /// The build feature this field is compiled under (docs/adr/0201): the
    /// `feature="<name>"` of a field of the arm one gate holds set, which
    /// every field gated into that arm names. A build without the feature has
    /// no such arm, and its decode refuses a frame whose gate selects it.
    /// `None` for a field every build holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// RFC §synth-5-B B2 repeat primitive — imported codec alias whose
    /// decode/encode handles each element. `Some(alias)` only when
    /// `bit_size = BitSize::Repeat`. Resolved against `<sce:import>`
    /// aliases at codegen time (mirrors variant arm body_alias
    /// resolution).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_body_alias: Option<String>,
    /// RFC §synth-5-B B2 maximum element count for `BitSize::Repeat` fields,
    /// as the document states it. `None` where the protocol states none; the
    /// list's bound is then the width of its count, or nothing
    /// ([`CodecField::bound`], docs/adr/0077 §7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_count: Option<u32>,
    /// The limit a repeat's `max-count` names, written `name=N` (docs/adr/0077,
    /// section 8): `max_count` is the number a build gives the name, or `N` where
    /// it gives none. `None` for a bare number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_count_limit: Option<String>,
    /// The limit a chain's `max-depth` names, written `name=N` (docs/adr/0077,
    /// section 8): the chain's `max_depth` is the number a build gives the name, or
    /// `N` where it gives none. `None` for a bare number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_depth_limit: Option<String>,
    /// RFC §synth-5-B B3 TLV chain primitive — imported codec alias whose
    /// decode/encode handles each entry. `Some(alias)` only when
    /// `bit_size = BitSize::TlvChain`. Resolved against `<sce:import>`
    /// aliases at codegen time (mirrors `repeat_body_alias`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tlv_chain_body_alias: Option<String>,
    /// RFC §synth-5-B B3 DMA alignment primitive — `sce:dma-burst-align="N"`
    /// declares this field's start offset within the encoded buffer is
    /// constrained to an N-byte boundary (typical N: 16, 32, 64). The
    /// constraint is build-time: codegen verifies `byte_offset % N == 0`
    /// (rejects with `codec/dma-alignment-unsatisfiable` otherwise) AND
    /// validates that every preceding field is Fixed bit-size (so the
    /// post-padding layout is statically computable). Codegen emits
    /// language-level alignment assertions (`_Static_assert` / `const _:
    /// () = assert!`) on the literal offset for drift protection.
    /// MCU-class — codecs containing this attribute emit only on Rust +
    /// C11. TLV chain is no longer MCU-only (Zenoh
    /// extension envelopes ship on server-class peers too); DMA align
    /// is the only remaining codec sub-feature gated to MCU backends.
    /// `None` when no alignment constraint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dma_burst_align: Option<u32>,
    /// RFC §synth-5-B — embedded imported-codec alias for
    /// `BitSize::Embed` fields. `Some(alias)` only when bit_size is
    /// Embed; mirrors `repeat_body_alias` / `tlv_chain_body_alias`
    /// for the single-codec inline case. Resolved against
    /// `<sce:import>` aliases at codegen time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embed_body_alias: Option<String>,
    /// RFC §synth-5-B — `sce:length-from="<id>"` on a `BitSize::Embed`
    /// field bounds the embedded codec's decode-time cursor scope to
    /// the named sibling field's decoded value (a prior-position
    /// integer field — typically a VLE total-length prefix). The
    /// embedded codec is read from exactly that many bytes via an
    /// inner-cursor sub-window. The sibling is a derived element
    /// (docs/adr/0058 §1, `codec_roles::Derivation::EncodedLengthOf`):
    /// the encode computes it as the length of the body's frame, and a
    /// value states it only where a gate leaves the body out, as with a
    /// `LengthRef` field's length.
    ///
    /// First reachable consumer: zenoh-pico
    /// `_z_decl_ext_keyexpr_encode` (declarations.c:38-50) where the
    /// outer envelope's VLE total-length prefix bounds the inner
    /// `wireexpr`-shaped body (inner_header + VLE id + suffix-Tail).
    /// `None` for the always-present always-cursor-direct embed shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embed_length_from: Option<String>,
    /// RFC §synth-5-B — arithmetic offset on the
    /// `length-field` source value. Authored as `sce:length-arith="+1"`
    /// or `sce:length-arith="-1"` paired with `sce:bit-size="length-ref"` +
    /// `sce:length-field="..."`. Effective payload length is
    /// `sibling_value + length_arith` bytes.
    ///
    /// First reachable consumer: zenoh-pico Scout/Hello/Init `zid`,
    /// where the wire stores `zid_len_m1 = actual_len - 1` to pack the
    /// length into 4 bits, and decode reconstructs `actual_len =
    /// zid_len_m1 + 1`.
    ///
    /// v1 grammar restricts the offset to `±1` (parser rejects 0 and
    /// `|x| > 1`). Widening defers to a reachable consumer.
    /// `length-arith` requires `length-field`; standalone `length-arith`
    /// without a sibling reference is rejected at parse time. The encode
    /// derives the sibling from the payload, `len(payload) - arith`, and
    /// never takes it from the value (docs/adr/0058 §1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_arith: Option<i32>,
    /// Physical-quantity annotation on
    /// codec fields. ARXML COMPU-METHOD blocks map onto this layer:
    /// the raw wire-level integer carries a linear `physical = raw *
    /// scale + offset` conversion in a named unit. Codegen emits a
    /// physical accessor (`<field>_phys()` / `set_<field>_phys()`)
    /// alongside the existing raw field. Absent annotation preserves
    /// the legacy byte-identical codec emission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<crate::forge::quantity::Quantity>,
    /// The one value the frame holds in this field (`sce:fixed="0x1D"`,
    /// docs/adr/0100 §3), a field of an unsigned integer or an enum whose
    /// size is a number of bits or `vle`: the encode writes it, the decode
    /// refuses any other, and no backend holds a member of it. `None` for a
    /// field the value states.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed: Option<u64>,
    /// How the author spelled [`Self::fixed`], when a source document is
    /// where it came from. The author's spelling is no fact a consumer
    /// computes with, so the document's AST does not carry it.
    #[serde(skip, default)]
    pub fixed_text: String,
    /// The values a frame may hold in this integer field
    /// (`sce:range="1..100"`, docs/adr/0100 §6), a `<sce:flags>` carrier
    /// included: a decode refuses a value outside it and an encode refuses the
    /// same value before it writes a byte. `None` for a field that states no
    /// range. Never beside `fixed`, and never on an element the encode derives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<ValueRange>,
    /// How the author spelled [`Self::range`], as [`Self::fixed_text`] is how
    /// they spelled `fixed`.
    #[serde(skip, default)]
    pub range_text: String,
    /// Whether the byte string has a byte that is not zero
    /// (`sce:nonzero="true"`, docs/adr/0100 §6), a `tail` or a `length-ref`
    /// one: a decode refuses an all-zero or an empty value, and an encode
    /// refuses the same value before it writes a byte. `false` serializes as
    /// nothing, so a document that states it of no field keeps its AST.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nonzero: bool,
    /// What a form that stores this field holds where the deployment says:
    /// bytes of a byte or text field, entries of a list (docs/adr/0077 §7).
    /// `None` leaves it to the field's bound. It is no fact of the document,
    /// so the parser leaves it `None` and the document's AST does not carry
    /// it; [`CodecModel::take_capacities`] reads it from the deploy input.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub capacity: Option<u32>,
}

impl CodecField {
    /// The values a frame can hold in this integer field, as mathematical
    /// integers: its type's, narrowed to what its size holds (a number of bits,
    /// two's complement where the type is signed, a ZInt's width, or a QUIC
    /// integer's 62 bits). What a range of it is held within (docs/adr/0100
    /// §6). `None` for a field that is no integer.
    pub fn value_domain(&self) -> Option<(i128, i128)> {
        value_domain_of(&self.sce_type, &self.bit_size)
    }

    /// Effective endianness (field override or document default).
    pub fn effective_endian(&self, default: Endian) -> Endian {
        self.endian.unwrap_or(default)
    }

    /// Whether this is a variable-length field.
    pub fn is_variable_length(&self) -> bool {
        matches!(
            self.bit_size,
            BitSize::Tail
                | BitSize::LengthRef { .. }
                | BitSize::Vle { .. }
                | BitSize::QuicVarint { .. }
                | BitSize::Repeat { .. }
                | BitSize::TlvChain { .. }
                | BitSize::Embed
        )
    }

    /// Whether this field uses VLE encoding (consumes a streaming
    /// 1..=ceil(N/7) bytes from the cursor instead of a fixed window).
    pub fn is_vle(&self) -> bool {
        matches!(self.bit_size, BitSize::Vle { .. })
    }

    /// Whether this field is a QUIC variable-length integer (RFC 9000 §16,
    /// docs/adr/0198): one to eight bytes read from the cursor, the length
    /// named by the first byte's two highest bits.
    pub fn is_quic_varint(&self) -> bool {
        matches!(self.bit_size, BitSize::QuicVarint { .. })
    }

    /// Whether this field is a variable-length integer of either wire, a ZInt
    /// or a QUIC one: a number streamed from the cursor, not a fixed window.
    pub fn is_varint(&self) -> bool {
        self.is_vle() || self.is_quic_varint()
    }

    /// How many bits a frame holds of this integer field, the sign of a signed
    /// one among them: those of its size ([`BitSize::number_bits`]), which may
    /// be fewer than its type's (SCE_FORGE.md, "Where a fixed field's bits
    /// lie"; docs/adr/0198 D5). What the encode derives into the field is held
    /// to them, and so is what is read off the whole of it, a variant's tag or
    /// an identifier of a chain's entry. `None` for a field of another type.
    pub(crate) fn held_bits(&self) -> Option<u32> {
        let of_type = self.sce_type.int_bit_width()?;
        Some(self.bit_size.number_bits()?.min(of_type))
    }

    /// Whether the encode of this field can be handed a value it has no
    /// encoding for: a 64-bit `quic-varint`, whose encoding holds 62 bits
    /// (docs/adr/0198).
    pub fn varint_narrower_than_type(&self) -> bool {
        matches!(self.bit_size, BitSize::QuicVarint { width_bits: 64 })
    }

    /// Whether this field is a repeat-of-imported-codec list (RFC §synth-5-B
    /// B2). The host language emits `Vec<T>` / `std::vector<T>` / etc.
    /// and the streaming codec iterates element decode/encode according
    /// to [`CountRef`].
    pub fn is_repeat(&self) -> bool {
        matches!(self.bit_size, BitSize::Repeat { .. })
    }

    /// Whether this field is a TLV chain (RFC §synth-5-B B3). The host
    /// language emits `Vec<T>` (Rust) / fixed-array + len pair (C11)
    /// and the streaming codec iterates element decode/encode up to
    /// `max_depth`. MCU-class
    /// — codecs containing this field type emit only on Rust + C11.
    pub fn is_tlv_chain(&self) -> bool {
        matches!(self.bit_size, BitSize::TlvChain { .. })
    }

    /// Whether this field is a single-codec embed (RFC §synth-5-B).
    /// The host language emits a nested struct of the imported codec's
    /// type; the streaming codec calls the imported codec's
    /// decode/encode for this position with no wire-level boundary.
    pub fn is_embed(&self) -> bool {
        matches!(self.bit_size, BitSize::Embed)
    }

    /// Whether this field carries a `<sce:flag>` set (RFC §synth-5-B).
    /// Used by the present-if validator to verify a predicate's
    /// LHS resolves to a flags-bearing carrier.
    pub fn is_flags_carrier(&self) -> bool {
        !self.flags.is_empty()
    }

    /// Whether this field is a UTF-8 string (RFC §synth-5-B).
    /// Wire shape mirrors a length-prefixed bytes field; the host-
    /// language type is `String` / `std::string` / `kotlin.String` /
    /// `string` / `str`. Decode validates UTF-8 and refuses malformed
    /// input with the typed `CodecError::InvalidUtf8` on every backend
    /// (docs/adr/0099, amendment of 2026-11-16). Parser
    /// constrains String fields to `BitSize::LengthRef` only.
    pub fn is_string(&self) -> bool {
        matches!(self.sce_type, SceType::String)
    }

    /// The field that carries this field's length on the wire, as
    /// `sce:length-field` names it: a sibling's id, or `<carrier>.<flag>`.
    /// `Some` exactly for a `length-ref` field.
    pub fn length_field(&self) -> Option<&str> {
        match &self.bit_size {
            BitSize::LengthRef { length_field } => Some(length_field.as_str()),
            BitSize::Fixed { .. }
            | BitSize::Tail
            | BitSize::Vle { .. }
            | BitSize::QuicVarint { .. }
            | BitSize::Repeat { .. }
            | BitSize::TlvChain { .. }
            | BitSize::Embed => None,
        }
    }

    /// Fixed bit count, or None for variable-length.
    pub fn fixed_bits(&self) -> Option<u32> {
        match &self.bit_size {
            BitSize::Fixed { bits } => Some(*bits),
            _ => None,
        }
    }

    /// The bound the document states for this field's length or count:
    /// `sce:max-size` on a `tail` or `length-ref` field, `max-count` on a
    /// `<sce:repeat>`, `max-depth` on a `<sce:tlv-chain>`. `None` where the
    /// document states none. What storage is sized from (docs/adr/0077 §5).
    pub fn declared_bound(&self) -> Option<u64> {
        match &self.bit_size {
            BitSize::Tail | BitSize::LengthRef { .. } => self.max_size.map(u64::from),
            BitSize::Repeat { .. } => self.max_count.map(u64::from),
            BitSize::TlvChain { max_depth, .. } => max_depth.map(u64::from),
            BitSize::Fixed { .. }
            | BitSize::Vle { .. }
            | BitSize::QuicVarint { .. }
            | BitSize::Embed => None,
        }
    }

    /// The bound of the language on this field's length or count: the most
    /// bytes of a `tail` or `length-ref` field, or the most entries of a list,
    /// that a frame of the protocol can hold. It is what the document states
    /// ([`Self::declared_bound`]) met with what the field that carries the
    /// length or count can say, since the width of a length field is a bound of
    /// the language too (docs/adr/0077 §1, §7): a `u8` length with no
    /// `sce:max-size` is 255, and not unbounded. `fields` is the codec's field
    /// list. `None` where neither bounds it, and where the bound is past
    /// `u32::MAX`, which no generated type or array states on every target, so
    /// such a field is held as one with no bound; and `None` for a field whose
    /// size is not a length.
    ///
    /// `None` too for a field whose bound the build that compiles the tree
    /// fixes ([`Self::bound_at_build`], docs/adr/0222): no number states it at
    /// generation, so nothing sized by a number is sized by it, and what is
    /// (a frame's size, a buffer held in place) says so or names the constant.
    pub fn bound(&self, fields: &[CodecField]) -> Option<u64> {
        if self.bound_at_build().is_some() {
            return None;
        }
        self.length_bound(fields)
            .and_then(|b| b.max)
            .filter(|max| *max <= u64::from(u32::MAX))
    }

    /// How many bytes a form that stores this byte or text field holds: a C11
    /// array, an inline owned buffer, a broadcast-log slot. It is the capacity
    /// the deployment gives the field, or its bound ([`Self::bound`],
    /// docs/adr/0077 §7). `None` for a field with neither: no fixed buffer
    /// holds it, so it is stored only by a profile whose bytes grow, and a
    /// backend that stores in arrays refuses it, naming the field. A form that
    /// stores nothing, a borrowed decode or a view, reads the bound and not
    /// this.
    pub fn storage_bytes(&self, fields: &[CodecField]) -> Option<u32> {
        self.storage_held(fields)
    }

    /// How many entries a form that stores this list holds: a C11 array, an
    /// inline owned list, a list decoded eagerly. It is the capacity the
    /// deployment gives the field, or its bound ([`Self::bound`],
    /// docs/adr/0077 §7). `None` for a list with neither: no fixed container
    /// holds it, so it is stored only by a profile whose list grows, and a
    /// backend that stores in arrays refuses it, naming the field.
    pub fn storage_entries(&self, fields: &[CodecField]) -> Option<u32> {
        self.storage_held(fields)
    }

    /// What a form that stores this field holds of it, in the field's unit:
    /// bytes of a byte string or text, entries of a list. The capacity, or the
    /// bound where the deployment states none: the one answer
    /// [`Self::storage_bytes`] and [`Self::storage_entries`] give. `None` for a
    /// field with neither, and for a field that has nothing to size
    /// ([`Self::takes_capacity`]).
    pub fn storage_held(&self, fields: &[CodecField]) -> Option<u32> {
        self.capacity
            .or_else(|| self.bound(fields).and_then(|b| u32::try_from(b).ok()))
    }

    /// The limit the document names [`Self::declared_bound`] by (`name=N`,
    /// docs/adr/0077 section 8): `sce:max-size`'s, `max-count`'s or
    /// `max-depth`'s, as the field's size is. `None` for a bare number.
    pub fn declared_limit(&self) -> Option<&str> {
        match &self.bit_size {
            BitSize::Tail | BitSize::LengthRef { .. } => self.max_size_limit.as_deref(),
            BitSize::Repeat { .. } => self.max_count_limit.as_deref(),
            BitSize::TlvChain { .. } => self.max_depth_limit.as_deref(),
            BitSize::Fixed { .. }
            | BitSize::Vle { .. }
            | BitSize::QuicVarint { .. }
            | BitSize::Embed => None,
        }
    }

    /// [`Self::bound`] as a term of the limit the document names the declared
    /// bound by (docs/adr/0118, D2): the least of what the field that carries
    /// the length can say and the limit, or the limit alone where no carrier
    /// bounds it; the number itself where the declaration names no limit. Its
    /// value at this build's limits is [`Self::bound`]; `None` where that is
    /// `None`.
    pub fn bound_term(&self, fields: &[CodecField]) -> Option<Term> {
        let max = self.bound(fields)?;
        let (Some(declared), Some(name)) = (self.declared_bound(), self.declared_limit()) else {
            return Some(Term::constant(u128::from(max)));
        };
        let named = Term::bound(Some(name), declared);
        Some(match self.length_bound(fields)?.carried_max() {
            Some(carried) => Term::constant(u128::from(carried)).min(&named),
            None => named,
        })
    }

    /// [`Self::storage_held`] as a term (docs/adr/0118, D2): the capacity the
    /// deployment gives, a number, or [`Self::bound_term`] where it gives none.
    pub fn storage_term(&self, fields: &[CodecField]) -> Option<Term> {
        match self.capacity {
            Some(capacity) => Some(Term::constant(u128::from(capacity))),
            None => self.bound_term(fields),
        }
    }

    /// Whether a form that stores this field has anything to size: a byte or
    /// text field of variable length, or a list.
    pub fn takes_capacity(&self) -> bool {
        matches!(
            self.bit_size,
            BitSize::Tail
                | BitSize::LengthRef { .. }
                | BitSize::Repeat { .. }
                | BitSize::TlvChain { .. }
        )
    }

    /// The lengths (bytes of a `tail` or `length-ref` field) or counts
    /// (entries of a `<sce:repeat>` or `<sce:tlv-chain>`) this field's value
    /// may have: the declared bound intersected with what the field that
    /// carries the length can say, after its `sce:length-arith`
    /// (docs/adr/0077 §1). `fields` is the codec's field list, which holds
    /// the length or count field. `None` for a field whose size is not a
    /// length (a number, an embedded body).
    pub fn length_bound(&self, fields: &[CodecField]) -> Option<LengthBound> {
        let carried = |name: &str| LengthCarrier::resolve(name, fields);
        // docs/adr/0222: a bound the build fixes is held, for every proof, at
        // the most the build may give it, and names the constant it is.
        let late = self.bound_at_build();
        let declared = match late {
            Some(_) => Some(u64::from(u32::MAX)),
            None => self.declared_bound(),
        };
        let at_build = |bound: LengthBound| LengthBound { late, ..bound };
        match &self.bit_size {
            BitSize::LengthRef { length_field } => {
                let carrier = carried(length_field.as_str());
                Some(at_build(LengthBound::of(
                    carrier,
                    self.length_arith.unwrap_or(0),
                    declared,
                )))
            }
            BitSize::Repeat {
                count_ref: CountRef::LengthField(count),
            } => Some(LengthBound::of(carried(count), 0, self.declared_bound())),
            BitSize::Tail
            | BitSize::Repeat {
                count_ref: CountRef::UntilEof | CountRef::UntilUnmatched,
            }
            | BitSize::TlvChain { .. } => Some(at_build(LengthBound::of(None, 0, declared))),
            BitSize::Fixed { .. }
            | BitSize::Vle { .. }
            | BitSize::QuicVarint { .. }
            | BitSize::Embed => None,
        }
    }

    /// The build limit this field's bound is, where the document declares the
    /// limit its `sce:max-size` names fixed by the build that compiles the tree
    /// (docs/adr/0222): only a `tail` or `length-ref` byte string or text
    /// carries one. `None` for every other field.
    pub fn bound_at_build(&self) -> Option<LateLimit> {
        match self.bit_size {
            BitSize::Tail | BitSize::LengthRef { .. } if self.max_size_at_build => {
                self.max_size_limit.as_deref().map(LateLimit::named)
            }
            _ => None,
        }
    }
}

/// A limit the document declares fixed by the build that compiles the
/// generated tree (`<sce:build-limit>`, docs/adr/0222), by its name.
///
/// It is held as a name interned for the life of the process, so a bound
/// that carries one ([`LengthBound`], `encode_plan::Bound`) stays `Copy`:
/// the names are the few a document declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LateLimit(&'static str);

impl LateLimit {
    /// The limit named `name`.
    pub fn named(name: &str) -> Self {
        use std::collections::BTreeSet;
        use std::sync::{Mutex, OnceLock};
        static NAMES: OnceLock<Mutex<BTreeSet<&'static str>>> = OnceLock::new();
        let mut names = NAMES
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(held) = names.get(name) {
            return Self(held);
        }
        let held: &'static str = Box::leak(name.to_owned().into_boxed_str());
        names.insert(held);
        Self(held)
    }

    /// The name, as the document writes it.
    pub fn name(self) -> &'static str {
        self.0
    }

    /// The name of the constant generated code reads the limit from: the name
    /// in upper case (`schema_max` is `SCHEMA_MAX`).
    pub fn constant(self) -> String {
        self.0.to_ascii_uppercase()
    }

    /// The Rust path of the constant the crate that compiles the tree supplies:
    /// `super::limits::<NAME>`, beside the tree's modules.
    pub fn rust_path(self) -> String {
        format!("super::limits::{}", self.constant())
    }
}

/// The field that carries a length or a count on the wire, as far as its
/// bound goes: how many bits it has. A sibling integer field has the bits of
/// its `sce:bit-size` ([`BitSize::number_bits`]), and a dotted
/// `<carrier>.<flag>` reference the width of the flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthCarrier {
    /// Bits of the unsigned value the carrier holds, 1 to 64.
    pub bits: u32,
}

impl LengthCarrier {
    /// The carrier `name` names among `fields`: a sibling's id, or
    /// `<carrier>.<flag>`. `None` where it names nothing the parser would have
    /// admitted, which leaves the bound to the declaration alone.
    pub fn resolve(name: &str, fields: &[CodecField]) -> Option<Self> {
        let bits = match name.split_once('.') {
            Some((carrier, flag)) => {
                fields
                    .iter()
                    .find(|f| f.id == carrier.trim())?
                    .flags
                    .iter()
                    .find(|d| d.name == flag.trim())?
                    .width
            }
            None => fields
                .iter()
                .find(|f| f.id == name)?
                .bit_size
                .number_bits()?,
        };
        (1..=64).contains(&bits).then_some(Self { bits })
    }

    /// The largest value the carrier holds.
    pub fn largest(self) -> u64 {
        u64::MAX >> (64 - self.bits)
    }
}

/// The lengths a field's value may have, `min..=max`, and how the value of
/// the field that carries it on the wire maps onto them (docs/adr/0077 §1).
///
/// A length is the carried value plus `arith` (`sce:length-arith`, `-1`, `0`
/// or `+1`). `max` is `None` where nothing bounds the length: no declaration,
/// and a carrier (or a `tail`, which has none) whose largest value plus
/// `arith` is past `u64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthBound {
    pub min: u64,
    pub max: Option<u64>,
    /// `sce:length-arith`: the length is the carried value plus this.
    pub arith: i32,
    /// The carrier's largest value, where the length has one.
    pub carrier_largest: Option<u64>,
    /// The build limit the length is bounded by, where the build that compiles
    /// the tree fixes the bound (docs/adr/0222): the generated code compares
    /// with that constant, and `max` is the largest value the build may give
    /// it, the most the carrier says and at most `u32::MAX`, so every proof
    /// made with `max` holds whatever the build gives.
    pub late: Option<LateLimit>,
}

impl LengthBound {
    fn of(carrier: Option<LengthCarrier>, arith: i32, declared: Option<u64>) -> Self {
        let carried = Self {
            min: u64::try_from(arith.max(0)).unwrap_or(0),
            max: None,
            arith,
            carrier_largest: carrier.map(LengthCarrier::largest),
            late: None,
        };
        let max = match (carried.carried_max(), declared) {
            (Some(c), Some(d)) => Some(c.min(d)),
            (Some(c), None) => Some(c),
            (None, d) => d,
        };
        Self { max, ..carried }
    }

    /// What the carrier can say, as a length: its largest value plus the
    /// offset, which is past `u64` only for a 64-bit carrier and `+1`.
    /// `None` where no field carries the length.
    pub fn carried_max(&self) -> Option<u64> {
        self.carrier_largest
            .and_then(|largest| largest.checked_add_signed(i64::from(self.arith)))
    }

    /// The carried values a decode accepts, `lo..=hi`, where a check can
    /// fail: `lo` is `Some` where a carried value below it has no length (a
    /// zero under `-1`), and `hi` is `Some` where a value the carrier can say
    /// is past the bound. A `tail` has no carrier, and its `hi` is the bound
    /// on the bytes that remain.
    pub fn carried_range(&self) -> (Option<u64>, Option<u64>) {
        let lo = (self.arith < 0).then(|| u64::from(self.arith.unsigned_abs()));
        let hi = self.max.and_then(|max| {
            // The carried value whose length is `max`.
            let hi = max.checked_add_signed(-i64::from(self.arith))?;
            match self.carrier_largest {
                Some(largest) if hi >= largest => None,
                _ => Some(hi),
            }
        });
        (lo, hi)
    }

    /// Whether every accepted length is at most `i32::MAX`, so a host's
    /// narrowest length type (a 32-bit `usize`, a Kotlin `Int`) holds it
    /// without a check of its own.
    pub fn fits_i32(&self) -> bool {
        self.max.is_some_and(|max| max <= i32::MAX as u64)
    }
}

/// One arm of a discriminated-union variant suffix on a codec.
/// `body_alias` references an `<sce:import>` alias whose imported codec
/// type provides the arm's body. RFC §synth-5-B "Discriminated union":
/// `<sce:arm value="0x01" type="SessionOpen"/>` where `SessionOpen` is
/// an imported codec alias (v1 limits arm bodies to imported codec
/// kinds; primitive arm bodies and `<sce:default>` body inheritance
/// arrive when their first reachable consumer ships).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct VariantArm {
    /// Discriminator value (matches the tag field's read value).
    /// Held as `u64` to fit any unsigned tag width up to uint64.
    pub value: u64,
    /// How the author spelled [`Self::value`], when a source document
    /// is where it came from.
    ///
    /// A discriminator is written in hex in every fixture in this tree,
    /// and `value` alone puts `26` on the pseudocode review surface
    /// where the author wrote `0x1a` — see [`crate::source_literal`].
    /// `#[serde(skip)]` because this is the author's spelling and not a
    /// fact a consumer computes with; the `--emit-ast` wire format
    /// carries `value` and is unmoved.
    #[serde(skip, default)]
    pub value_text: String,
    /// Import alias naming the body codec for this arm.
    pub body_alias: String,
    /// `default="true"` marker — declares this arm as the default
    /// chosen by the outer codec's `Default::default()` (variant
    /// default-arm uniformity). Distinct from the
    /// catch-all `<sce:default>` arm (`CodecVariant::default_arm`) —
    /// that one fires on decode for unknown tag values; this flag
    /// only picks which `<sce:arm>`'s body type becomes the
    /// Default-trait starting value. At most one arm per variant
    /// may set this (parser-enforced via
    /// `codec/variant-duplicate-default-arm`). `false` ⇒ not the
    /// default arm; serialized only when `true` to keep
    /// goldens that predate the attribute byte-identical.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_default: bool,
    /// The build feature the arm is compiled under (`feature="<name>"`, docs/adr/0072), in Cargo's kebab case `[a-z][a-z0-9-]*`; a build that leaves the feature off has no such arm, and its decode refuses the arm's tag rather than read the frame as another arm, or crosses it where [`Self::crosses`] says so. Set on the catch-all or on the `default="true"` arm only where it crosses: every build holds those, as the arm or as its crossing. `None` serializes as nothing, so a document that names no feature keeps its `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// Whether a build that leaves [`Self::feature`] off crosses the arm (`unbuilt="cross"`, docs/adr/0072, amendment of 2026-12-15): its decode reads past the body by its framing alone and hands over the tag and the body's bytes, where `false` (`unbuilt="refuse"`, the default) refuses the tag. Set only with a feature; the catch-all and the `default="true"` arm may name a feature only where they cross. `false` serializes as nothing, so a document that crosses no arm keeps its `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub crosses: bool,
    /// 1-based row of the `<sce:arm>` / `<sce:default>` element, so a
    /// refusal of the arm names the row that holds its `type=`. Skipped
    /// from serialization, as every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// A `<sce:refuse mask="M" value="V" [feature="name"]/>` of a variant
/// (docs/adr/0100 §2.1): it covers the tags `t` with `t & M == V`. A decode
/// refuses a tag no arm names that a refusal in force covers, before the
/// `<sce:default>` is reached, and no value holds a covered tag in its default
/// arm (§2.3).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct VariantRefusal {
    /// The bits of the tag the refusal reads.
    pub mask: u64,
    /// How the author spelled [`Self::mask`]; empty when no source document is
    /// where the refusal came from.
    #[serde(skip, default)]
    pub mask_text: String,
    /// The value those bits hold in a tag the refusal covers.
    pub value: u64,
    /// How the author spelled [`Self::value`]; empty when no source document
    /// is where the refusal came from.
    #[serde(skip, default)]
    pub value_text: String,
    /// The build feature the refusal is in force under (`feature="<name>"`,
    /// docs/adr/0100 §2.4), in Cargo's kebab case: a build that leaves it off
    /// hands the covered tags to the `<sce:default>`. `None` for a refusal in
    /// force in every build, and then serialized as nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature: Option<String>,
    /// 1-based row of the `<sce:refuse>` element. Skipped from
    /// serialization, as every `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

/// The most refusals a variant states: a refused frame carries the ordinal of
/// its rule in one byte (docs/adr/0100 §2.2).
pub const MAX_REFUSALS: usize = 256;

impl VariantRefusal {
    /// Whether the refusal covers `tag`.
    pub fn covers(&self, tag: u64) -> bool {
        tag & self.mask == self.value
    }
}

/// RFC §synth-5-B peek-byte — peek-byte dispatch shape on a
/// `<sce:variant>`. When `Some` on `CodecVariant.peek_byte`, the tag
/// reads the cursor's NEXT byte without advancing; the arm body codec
/// then reads that same byte as its own header. Models Zenoh
/// response/request body dispatch where the next-byte MID identifies
/// the inner body codec (per `network.c:347-364` + `220-235` —
/// `_z_uint8_decode(&inner_header, ...)` consumed by outer decoder
/// then passed by VALUE to arm body decoder).
///
/// `id` names the peek slot — referenced by the variant's
/// `tag="<id>.<flag>"` dotted form (parser-enforced — peek mode tag
/// MUST be dotted, MUST equal `peek_byte.id` for the carrier half).
///
/// `flags` mirrors `<sce:flags>`-style children: `<sce:flag name="X"
/// bit="N" width="W"/>`. v1 fixes the peeked width at uint8 (Zenoh
/// single-byte network dispatch); future widening to peek-multi-byte
/// is a separate primitive (peek-bytes) when a reachable consumer
/// surfaces, NOT a `sce:type` widening on this element.
///
/// Cross-codec validator confirms the dispatch flag (the one named
/// in the variant's tag) matches every arm body codec's own first
/// flag-bearing field's `<sce:flag>` declaration of the same
/// (name, bit, width) — the peeked byte == arm body's own header
/// byte, so the flag layout must agree on the dispatch bit-range.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PeekByteSpec {
    /// Logical name for the peek slot. Used as the carrier half of
    /// the variant's `tag="<id>.<flag>"` dotted form. Not a wire
    /// field — the byte stays on the cursor for the arm body to read.
    pub id: String,
    /// Per-flag bit-range layout on the peeked byte. Mirrors
    /// `<sce:flags>` semantics — unique flag names + non-overlapping
    /// bit-ranges within `[0, 8)` (peek width is uint8).
    pub flags: Vec<FlagDef>,
}

/// RFC §synth-5-B — variant tag scope. Determines whether the tag
/// field reference is resolved within the codec itself (`Local` —
/// own-field / multi-bit-flag / peek-byte) or against the codec's
/// `<sce:requires-parent-flags>` carrier (`Parent`).
///
/// `Local` is the back-compat default and skips serialization so
/// Discriminated-union suffix on a codec — RFC §synth-5-B Codec DSL.
///
/// Decode reads the named tag field (or named flag bit-range within it,
/// when `tag_flag` is set), then dispatches into the matching arm's
/// body codec. Encode writes the tag bytes followed by the active
/// arm's body bytes. The optional `<sce:default>` arm catches any tag
/// value not enumerated; absent default + non-exhaustive arm coverage
/// fires `codec/variant-arm-unreachable` at build time (see RFC §synth-5-B).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CodecVariant {
    /// `id` of the field whose decoded value (or named bit-range,
    /// see `tag_flag`) selects an arm. Must reference an unsigned-int
    /// field — enforced at parse time. `tag_field` resolves to a
    /// field in the codec's own `fields` (whole-field
    /// or multi-bit-flag dispatch), or equals `peek_byte.id` when
    /// peek-byte mode is active.
    ///
    /// `None` ⇒ caller-tag shape: `<sce:variant>`
    /// element with no `tag=` attribute. The leaf has no own carrier
    /// field; the dispatch value is supplied by the caller as the
    /// `tag: u8` decode parameter. Encode signature unchanged
    /// (active arm comes from the language-level enum discriminant).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_field: Option<String>,
    /// RFC §synth-5-B multi-bit-flag dispatch: when `Some(name)`, the
    /// `tag_field` MUST be a `<sce:flags>`-bearing carrier and `name`
    /// names one of its `<sce:flag>` bit-ranges. The dispatch value is
    /// `(carrier >> bit) & ((1 << width) - 1)` — the bit-range's
    /// shifted-and-masked unsigned scalar. When `None`, the dispatch
    /// reads the field's whole value (whole-field form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag_flag: Option<String>,
    /// `tag-except` (docs/adr/0100 §1.1): the flags of the tag's own field,
    /// a `<sce:flags>` carrier, that the tag leaves out, by name, in the
    /// order listed. The discriminant is the field with their bits cleared;
    /// [`crate::forge::codec_constraints::TagPartition`] resolves the bits.
    /// Empty for a variant that dispatches on its whole tag, and then left out
    /// of the serialized model, so a document that does not use it keeps its
    /// `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tag_except: Vec<String>,
    /// Enumerated arms in document order.
    pub arms: Vec<VariantArm>,
    /// Catch-all arm for tag values outside the enumerated set.
    /// `None` ⇒ build-time `codec/variant-arm-unreachable` when the
    /// tag domain isn't fully covered by `arms`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_arm: Option<VariantArm>,
    /// The refusals of the variant (`<sce:refuse>`, docs/adr/0100 §2), in
    /// document order: a decode refuses a tag no arm names and a refusal in
    /// force covers, with the ordinal of the first such refusal. Empty for a
    /// variant that refuses no tag, and then left out of the serialized model,
    /// so a document that does not use it keeps its `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refusals: Vec<VariantRefusal>,
    /// RFC §synth-5-B peek-byte — peek-byte mode dispatch
    /// (Zenoh response/request body MID). `Some` ⇒ variant tag reads
    /// `peek_byte`'s next-byte view (carrier is the cursor's next
    /// byte without advancing); arm body codec reads same byte as
    /// own header. `None` ⇒ own-field mode (back-compat:
    /// existing variant goldens omit this field via
    /// skip_serializing_if).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peek_byte: Option<PeekByteSpec>,
}

impl CodecVariant {
    /// The tag the variant reads from its own bytes, as `tag=` spells it: a
    /// field, or `field.flag` for a flag of one or of the byte it peeks. `None`
    /// for a variant whose tag its caller supplies.
    pub fn own_tag(&self) -> Option<String> {
        let field = self.tag_field.as_ref()?;
        Some(match &self.tag_flag {
            Some(flag) => format!("{field}.{flag}"),
            None => field.clone(),
        })
    }

    /// The refusals in force in every build: those that name no feature
    /// (docs/adr/0100 §2.2), with their ordinals.
    pub fn unconditional_refusals(&self) -> impl Iterator<Item = (usize, &VariantRefusal)> {
        self.refusals
            .iter()
            .enumerate()
            .filter(|(_, refusal)| refusal.feature.is_none())
    }

    /// Whether the variant dispatches on a flag of the byte it peeks
    /// (`<sce:peek-byte>`) and has no `<sce:default>`: the element an
    /// `until="unmatched"` list reads (docs/adr/0100 §5.1), whose own decode
    /// answers a tag no arm names and no refusal covers with `TagUnmatched`.
    pub fn is_peek_without_default(&self) -> bool {
        self.peek_byte.is_some() && self.default_arm.is_none()
    }

    /// The arms a build without their feature crosses (docs/adr/0072,
    /// amendment of 2026-12-15), the catch-all last where it is one.
    pub fn crossed_arms(&self) -> impl Iterator<Item = &VariantArm> {
        self.arms
            .iter()
            .chain(self.default_arm.iter())
            .filter(|arm| arm.crosses)
    }

    /// Whether a build may cross an arm of the variant, so that its value has
    /// the alternative that holds a crossed arm in every build.
    pub fn crosses_any(&self) -> bool {
        self.crossed_arms().next().is_some()
    }
}

/// Codec: byte-level encode/decode. Generates struct with decode/encode methods.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CodecModel {
    pub name: String,
    /// Document-level default endianness.
    pub default_endian: Endian,
    /// Expected input frame length (from `sce:length` on input data).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_length: Option<u32>,
    /// Ordered list of fields in the codec.
    pub fields: Vec<CodecField>,
    /// Optional discriminated-union suffix — RFC §synth-5-B variant primitive.
    /// When present the codec emits a sum type per language
    /// (Rust enum, Kotlin sealed class, C11 tagged union, etc.) rather
    /// than a flat struct.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<CodecVariant>,
    /// Declared flag-shaped inputs the codec
    /// receives from its caller. Empty when the codec needs no caller-
    /// supplied flags. Each [`FlagInput`] becomes a positional typed
    /// parameter on the generated `decode`/`encode` signatures (in
    /// declaration order), addressable by bare name in
    /// `sce:present-if="<name>"` predicates. See [`FlagInput`] for the
    /// per-input shape and [`FlagBind`] for the parent-side binding
    /// directive at import-site.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub flag_inputs: Vec<FlagInput>,
    /// RFC §synth-5-B inline test vectors. Each row carries one wire
    /// `hex` byte sequence + the expected decoded field-value tree.
    /// Generates a per-backend round-trip sidecar (`<fixture>_test.{rs,h}`)
    /// next to the codec header — symmetric with the algorithm
    /// `<sce:test-vector>` machinery (RFC §synth-5-B item B2). The sidecar
    /// ships on Rust + C11 with plain (non-variant, non-TLV-chain,
    /// non-parent-flags) codecs only; variant + recursive-variant +
    /// TLV-chain + parent-flags codecs reject through the per-language
    /// gate in `render_codec_test_vector_sidecar` — wider coverage is
    /// not implemented until a consumer needs it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_vectors: Vec<CodecTestVector>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="codec">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// How the fields are laid on the wire (SCE_FORGE.md §4.6). Every
    /// positional member above — `fields`, `variant`, `flag_inputs`,
    /// `test_vectors`, `input_length` — is empty for a CBOR codec, whose
    /// fields are [`Self::cbor_entries`].
    #[serde(default, skip_serializing_if = "CodecEncoding::is_positional")]
    pub encoding: CodecEncoding,
    /// The entries of a CBOR codec's map, in declaration order. Empty for a
    /// positional codec.
    ///
    /// ⚠ A list of its own rather than a second placement on
    /// [`CodecField`]: nothing a positional field carries — a byte offset, a
    /// bit size, endianness, flags, `present-if`, repeat, TLV, DMA alignment —
    /// means anything in a CBOR map, and every generator reads those members
    /// directly. A CBOR entry on that struct would reach each of them as a
    /// field with an offset of zero.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cbor_entries: Vec<CborEntry>,
    /// The component and the property entries of a `sce:encoding="content-line"`
    /// codec (SCE_FORGE.md §4.6.4, docs/adr/0010). `None` for every other
    /// encoding.
    ///
    /// ⚠ One field and not two (a component name beside a list of entries), so
    /// that a codec of another encoding has nothing of this shape to carry and
    /// the pair cannot be half set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_line: Option<ContentLineModel>,
    /// `sce:encode-may-fail` on the root (SCE_FORGE.md §4.6, docs/adr/0065 §1):
    /// the codec's statement that its encode can refuse a value. `false`, the
    /// default, states that it cannot. The build holds the statement to
    /// [`crate::forge::codec_totality`] before any backend renders.
    #[serde(default)]
    pub encode_may_fail: bool,
    /// `sce:frequency` on the root (docs/adr/0137, amendment of 2026-12-13):
    /// how often a frame of the codec is exchanged. `per-message`, the
    /// default, is left out of the serialized model, so a document that states
    /// none serializes as before.
    #[serde(default, skip_serializing_if = "CodecFrequency::is_per_message")]
    pub frequency: CodecFrequency,
    /// `sce:source` on the root (docs/adr/0232): what the Rust writer of the
    /// codec reads a value from. `parts`, the default, is left out of the
    /// serialized model, so a document that states none serializes as before.
    #[serde(default, skip_serializing_if = "CodecSource::is_parts")]
    pub source: CodecSource,
    /// The tokens and the rules of a `sce:encoding="grammar"` codec (docs/adr/0163, D1 to D3).
    /// `None` for every other encoding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grammar: Option<GrammarModel>,
    /// The admission sets the document names (`<sce:admission-set>`, docs/adr/0199, D1), in the
    /// order it names them. Empty for a document that names none, which keeps its AST.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admission_sets: Vec<AdmissionSetDecl>,
    /// The limits the document declares fixed by the build that compiles the
    /// generated tree (`<sce:build-limit name="..."/>`, docs/adr/0222), in the
    /// order it declares them: each is named by the `sce:max-size="name=N"` of a
    /// byte string or a text, whose bound is the constant that build supplies,
    /// `N` where it supplies none. Empty for a document that declares none, which
    /// keeps its AST.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub build_limits: Vec<String>,
    /// The arms of gate groups this build leaves out (docs/adr/0201). It is no
    /// fact of the document: the parser leaves it empty, and
    /// [`CodecModel::without_feature`] fills it in the model of the build
    /// without a feature, whose fields hold none of the arm's.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub unbuilt: Vec<UnbuiltArm>,
}

/// An arm of a gate group a build leaves out (docs/adr/0201): the gate its
/// fields are present under, and the build feature they name.
#[derive(Debug, Clone)]
pub struct UnbuiltArm {
    /// The predicate every field of the arm is gated by.
    pub gate: PresentIfPredicate,
    /// The build feature every field of the arm names.
    pub feature: String,
}

/// How often a frame of a codec is exchanged, as its document states it
/// (`sce:frequency`, docs/adr/0137, amendment of 2026-12-13): a fact of the
/// protocol, which places the code that reads the frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum CodecFrequency {
    /// With the messages a link carries: every codec that states none.
    #[default]
    PerMessage,
    /// A bounded number of times over the life of a link, as its opening, its
    /// handshake or its closing, and never with each message: the read of a
    /// whole frame of it is one function out of line, marked cold.
    PerLink,
}

impl CodecFrequency {
    /// Whether this is the default, left out of the serialized model.
    pub fn is_per_message(&self) -> bool {
        *self == CodecFrequency::PerMessage
    }

    /// Whether a frame of the codec is exchanged a bounded number of times
    /// over a link's life, so that each Rust entry point that reads a whole
    /// frame of it is one function out of line, marked cold.
    pub fn is_per_link(self) -> bool {
        self == CodecFrequency::PerLink
    }
}

/// What the Rust writer of a codec reads a value from, as its document states
/// it (`sce:source`, docs/adr/0232): a fact of the interface a consumer writes
/// against, which moves no byte of the wire.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum CodecSource {
    /// The consumer's own value where the build prints the codec, and the
    /// codec's parts, which that value is read into first, where the build
    /// reads the codec by its table: every codec that states none.
    #[default]
    Parts,
    /// The consumer's own value, read where it lies in every build: its type
    /// implements the codec's source trait, and the writer reads each accessor
    /// once and builds no parts.
    InPlace,
}

impl CodecSource {
    /// Whether this is the default, left out of the serialized model.
    pub fn is_parts(&self) -> bool {
        *self == CodecSource::Parts
    }

    /// Whether the codec's writer reads a consumer's value where it lies.
    pub fn is_in_place(self) -> bool {
        self == CodecSource::InPlace
    }
}

/// How a codec lays its fields on the wire (SCE_FORGE.md §4.6).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum CodecEncoding {
    /// Fields at declared byte and bit positions (`sce:byte`,
    /// `sce:bit-size`) — every codec before this one.
    #[default]
    Positional,
    /// One CBOR map (RFC 8949) whose entries are keyed by small unsigned
    /// integers (`sce:key`): order-free on decode, unknown keys skipped,
    /// written in ascending key order with the shortest heads on encode
    /// (RFC 8949 §4.2.1).
    Cbor,
    /// One RFC 5545 component of content lines (`BEGIN:`, properties,
    /// `END:`), folded at 75 octets, with TEXT escapes and `;`-separated
    /// parameters (docs/adr/0010).
    ContentLine,
    /// A text read and printed by the grammar the document declares: tokens, rules and the value
    /// each binds (docs/adr/0163).
    Grammar,
}

impl CodecEncoding {
    /// Whether this is the positional encoding — the default, left out of
    /// the serialized model so every positional codec serializes as before.
    pub fn is_positional(&self) -> bool {
        *self == CodecEncoding::Positional
    }
}

/// One entry of a CBOR codec's map (SCE_FORGE.md §4.6).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CborEntry {
    pub id: String,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
    /// The map key, `0..=255`: one byte of the map up to 23, and two past it.
    pub key: u8,
    /// A type of the one type grammar, every bound inside it (docs/adr/0101, section 1): a bare type is an entry a decode of a map without this key refuses, and `optional<T>` one that may be absent (docs/adr/0055, section 8).
    pub sce_type: crate::forge::value_type::ValueType,
    /// `sce:length`: the exact byte length of a `bytes` entry, which is also the bound its type states; any other length is refused on decode and on encode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
    /// The bytes a form that stores this entry holds, as the deployment gives
    /// them (docs/adr/0077 §7); `None` where it gives none, and a storing form
    /// holds the entry's bound. Never written by the parser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
}

impl CborEntry {
    /// Whether a form that stores this entry has a length to size: a string or
    /// a byte string of no exact length. A list of records is held at its
    /// bound, which its type states, so no deployment sizes it.
    pub fn takes_capacity(&self) -> bool {
        matches!(self.leaf_type(), Some(SceType::String | SceType::Bytes)) && self.length.is_none()
    }

    /// How many bytes a form that stores this string or byte string holds: the
    /// capacity the deployment gives it, or the bound its type states, which is
    /// its exact length where it has one; `None` for an entry that is no string
    /// or byte string. Every text and byte string states its bound
    /// (docs/adr/0101, section 1.3), so a container of a fixed size holds each.
    pub fn storage_bytes(&self) -> Option<u32> {
        let bound = self.text_bound()?;
        Some(self.capacity.unwrap_or(bound))
    }

    /// Whether a decode of a map without this entry's key is refused: the entry
    /// is of a bare type (docs/adr/0055, section 8). An `optional<T>` entry may
    /// be absent, in every language.
    pub fn is_required(&self) -> bool {
        self.sce_type.optional_elem().is_none()
    }

    /// The type a present value of the entry is: the bare type itself, or the
    /// element of an `optional<T>` one. The codec writes an absent entry by
    /// leaving its key out (docs/adr/0101, section 2.1), so what is written
    /// under the key is a value of this type.
    pub fn present_type(&self) -> &crate::forge::value_type::ValueType {
        self.sce_type.optional_elem().unwrap_or(&self.sce_type)
    }

    /// The scalar a present value of the entry is, a text read as `string` and
    /// a byte string as `bytes`; `None` for an entry whose present value is a
    /// record, a union or a list. What a reader that spells the wire kind of a
    /// leaf asks; one that holds the value matches [`Self::sce_type`] instead.
    pub fn leaf_type(&self) -> Option<&SceType> {
        self.present_type().scalar()
    }

    /// The bound of a top-level text or byte string, the most bytes it holds
    /// (its exact length for an entry that states one); `None` for an entry
    /// that is no text or byte string.
    pub fn text_bound(&self) -> Option<u32> {
        use crate::forge::value_type::ValueType;
        match self.present_type() {
            ValueType::Text { max } | ValueType::Regexp { max } | ValueType::Bytes { max } => {
                Some(max.max)
            }
            ValueType::Scalar(_)
            | ValueType::Optional { .. }
            | ValueType::Record { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Decimal(_)
            | ValueType::Param { .. }
            | ValueType::JsonObject(_)
            | ValueType::Inductive { .. } => None,
        }
    }

    /// The bound a text or byte string of no exact length is held to, the
    /// bracket of its type; `None` for an exact byte string, whose length is
    /// both its most and its fewest bytes ([`Self::length`]), and for an entry
    /// that is no text or byte string.
    pub fn size_bound(&self) -> Option<u32> {
        self.text_bound().filter(|_| self.length.is_none())
    }
}

/// A `sce:encoding="content-line"` codec's wire shape (SCE_FORGE.md §4.6.4).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ContentLineModel {
    /// `sce:component`: the name between `BEGIN:` and `END:` (`VEVENT`).
    pub component: String,
    /// The entries, in declaration order: the order a property's line is
    /// written in, and a property's parameters after its name.
    pub entries: Vec<ContentLineEntry>,
}

/// The grammar of a `sce:encoding="grammar"` codec (docs/adr/0163, D1 to D3): the tokens its texts
/// are cut into and the rules that read them into a value of the codec's type and print one back.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GrammarModel {
    /// `sce:type` on the root: the type a text is read into and printed from, of which the first
    /// rule is.
    pub sce_type: crate::forge::value_type::ValueType,
    /// The tokens, `<sce:token>`, in declaration order.
    pub tokens: Vec<GrammarToken>,
    /// The rules, `<sce:rule>`, in declaration order: the first is the root, which reads the whole
    /// text.
    pub rules: Vec<GrammarRule>,
}

/// A token of a grammar, `<sce:token name regexp value>` (docs/adr/0163, D2): a regular language
/// whose lexeme one conversion turns into a value.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GrammarToken {
    pub name: String,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
    /// `regexp`: the token's language, an I-Regexp (RFC 9485).
    pub regexp: String,
    /// `value`: the conversion of a lexeme into the value it binds.
    pub value: GrammarTokenValue,
    /// `case="ascii-lower"` on a `text` token: read in either case of its ASCII letters and held in
    /// lower case.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lower: bool,
    /// `over`: the tokens this one wins over where both read one text at one point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<String>,
}

/// How a token's lexeme is turned into a value, and a value printed back (docs/adr/0163, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum GrammarTokenValue {
    /// The lexeme itself, into a `string[N]`.
    Text,
    /// A decimal numeral, into an integer, printed with no leading zero and a `-` below zero.
    Decimal,
    /// A hexadecimal numeral of either case, into an integer, printed in lower case with no leading
    /// zero and a `-` below zero.
    Hex,
}

/// A rule of a grammar, `<sce:rule name type>`: the parts that read a value of its type.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GrammarRule {
    pub name: String,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
    /// `type`: a record, a union or an enum, which the parts bind.
    pub sce_type: crate::forge::value_type::ValueType,
    /// The parts, in the order they are read and printed.
    pub body: Vec<GrammarPart>,
}

/// One part of a rule's body or of a case (docs/adr/0163, D3).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "part", rename_all = "kebab-case")]
pub enum GrammarPart {
    /// `<sce:literal>`: a fixed text, read and printed, which binds nothing.
    Literal { literal: GrammarLiteral },
    /// `<sce:field name token|rule>`: the field `name` of the rule's record, read by a token or a
    /// rule.
    Field { name: String, read: GrammarRead },
    /// `<sce:option field>`: an optional field, present when its value is read, after an optional
    /// prefix.
    #[serde(rename = "option")]
    Optional {
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix: Option<GrammarLiteral>,
        value: GrammarRead,
    },
    /// `<sce:list field>`: a list field, its elements read while one begins, after an optional
    /// prefix and between optional separators.
    List {
        field: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix: Option<GrammarLiteral>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        separator: Option<GrammarLiteral>,
        element: GrammarRead,
    },
    /// `<sce:cases>`: the alternatives of a union's cases or an enum's variants, one taken by the
    /// next token.
    Cases { cases: Vec<GrammarCase> },
}

/// A fixed text of a grammar: `<sce:literal>`, an option's or a list's `<sce:prefix>`, or a list's
/// `<sce:separator>`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GrammarLiteral {
    /// The text, matched as written and printed as written.
    pub text: String,
    /// `case="ascii-insensitive"`: matched in either case of its ASCII letters.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub insensitive: bool,
    /// `over`: the tokens this text wins over where both read one text at one point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<String>,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
}

/// What reads a value bound by a part: a token or a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "read", content = "name", rename_all = "kebab-case")]
pub enum GrammarRead {
    /// The token of this name, its lexeme converted by its `value`.
    Token(String),
    /// The rule of this name, inlined where it is read.
    Rule(String),
}

/// `<sce:case name>`: the alternative of one case of a union or one variant of an enum.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GrammarCase {
    /// The variant the case is for.
    pub name: String,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
    /// The parts of the alternative, which bind the case's record.
    pub body: Vec<GrammarPart>,
}

/// One entry of a content-line codec: a property's value, or one of its
/// parameters (SCE_FORGE.md §4.6.4).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ContentLineEntry {
    pub id: String,
    /// 1-based row of the declaring element, as on [`CodecField`].
    #[serde(skip)]
    pub line: Option<u32>,
    /// `sce:property`: the property name, matched case-insensitively on
    /// decode and written as declared.
    pub property: String,
    /// `sce:param`: when set, this entry is the named parameter of
    /// [`Self::property`] and not its value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    /// `string`, an integer, `bool` or `enum:<alias>`, or `optional<T>` of one of them (docs/adr/0055, section 8); a parameter is a `string` or an `enum:<alias>`, or `optional<T>` of one. A bare type is an entry a decode of a component without it refuses, and `optional<T>` one that may be absent; of each line that exists, for a parameter of a repeated property.
    pub sce_type: EntryType,
    /// `sce:value="text"` on a `string` value: an RFC 5545 TEXT, so `\\`,
    /// `\;`, `\,` and `\n` are escapes on both sides.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text: bool,
    /// `sce:max-size`: the most bytes a `string` entry holds, after unescaping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,
    /// The limit `sce:max-size` names, written `name=N` (docs/adr/0077, section
    /// 8): [`Self::max_size`] is the number a build gives the name, or `N` where it
    /// gives none. `None` for a bare number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size_limit: Option<String>,
    /// `sce:repeated="true"`: the property may occur on several lines of a
    /// component, and the entry is a list of them (docs/adr/0014, 0077 §7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeated: bool,
    /// `sce:max-count` (at least 2), beside [`Self::repeated`]: the most lines
    /// of the property the protocol lets a component hold; `None` where it
    /// states none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_count: Option<u32>,
    /// The limit `sce:max-count` names, written `name=N` (docs/adr/0077, section
    /// 8), as [`Self::max_size_limit`] is for its bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_count_limit: Option<String>,
    /// `sce:separator` (`,` or `;`): the value of one line is a list of values
    /// cut at it (docs/adr/0014). Requires [`Self::max_values`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub separator: Option<String>,
    /// `sce:max-values` (at least 2): the most values one line holds when it
    /// has a [`Self::separator`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u32>,
    /// The limit `sce:max-values` names, written `name=N` (docs/adr/0077, section
    /// 8), as [`Self::max_size_limit`] is for its bound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values_limit: Option<String>,
    /// What a form that stores this entry holds, as the deployment gives it
    /// (docs/adr/0077 §7). It is no fact of the document, so the parser leaves
    /// it empty and the document's AST does not carry it;
    /// [`CodecModel::take_capacities`] reads it from the deploy input.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub capacity: LineCapacity,
}

/// What the largest encoding of a codec is measured at (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measured {
    /// The protocol's bounds: the largest frame of the language, on every node.
    /// What a broadcast log's element is sized by.
    Bound,
    /// What this node's storing form holds: the deployment's capacity, or the
    /// bound where it gives none. A node's encode writes no more than it holds,
    /// so this is what a C11 caller sizes an `encode_to_buf` buffer by.
    Held,
}

/// What a content-line entry holds a variable number of, each bounded by a
/// declaration of its own and each sized by a capacity of its own
/// (docs/adr/0077 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineHeld {
    /// The bytes of a text, after unescaping: `sce:max-size`.
    Text,
    /// The values of one line cut at a separator: `sce:max-values`.
    Values,
    /// The lines of a repeated property: `sce:max-count`.
    Lines,
}

impl LineHeld {
    /// The declaration that bounds it.
    pub fn declaration(self) -> &'static str {
        match self {
            LineHeld::Text => "sce:max-size",
            LineHeld::Values => "sce:max-values",
            LineHeld::Lines => "sce:max-count",
        }
    }
}

/// What a deployment gives a content-line entry: a capacity of each
/// [`LineHeld`], `None` where it gives none and a storing form holds the bound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LineCapacity {
    pub text: Option<u32>,
    pub values: Option<u32>,
    pub lines: Option<u32>,
}

impl LineCapacity {
    /// The capacity given of `held`.
    pub fn of(&self, held: LineHeld) -> Option<u32> {
        match held {
            LineHeld::Text => self.text,
            LineHeld::Values => self.values,
            LineHeld::Lines => self.lines,
        }
    }

    fn set(&mut self, held: LineHeld, capacity: u32) {
        let at = match held {
            LineHeld::Text => &mut self.text,
            LineHeld::Values => &mut self.values,
            LineHeld::Lines => &mut self.lines,
        };
        *at = Some(capacity);
    }
}

/// One container a storing form of a content-line codec holds: what it holds of
/// which entry, and the id that names it, by which a storage profile's tag and
/// a deployment's capacity name it (docs/adr/0077 §7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineSlot {
    /// The entry's id where the container is the entry's own: its text, its
    /// lines, or the values of its one line. `<id>_value` for the text of one
    /// value of a list, and `<id>_values` for the values of one line record.
    pub id: String,
    /// The entry, by its index in [`ContentLineModel::entries`].
    pub entry: usize,
    pub held: LineHeld,
}

impl ContentLineEntry {
    /// What the entry holds a variable number of: a text's bytes, the values
    /// of a line cut at a separator, a repeated property's lines.
    pub fn held(&self) -> impl Iterator<Item = LineHeld> {
        let text = self.present_type() == &SceType::String;
        [
            (text, LineHeld::Text),
            (self.separator.is_some(), LineHeld::Values),
            (self.param.is_none() && self.repeated, LineHeld::Lines),
        ]
        .into_iter()
        .filter_map(|(holds, held)| holds.then_some(held))
    }

    /// The bound the protocol states of `held`, or `None` where it states none.
    pub fn bound(&self, held: LineHeld) -> Option<u32> {
        match held {
            LineHeld::Text => self.max_size,
            LineHeld::Values => self.max_values,
            LineHeld::Lines => self.max_count,
        }
    }

    /// What a form that stores the entry holds of `held`: the deployment's
    /// capacity, or the bound where it gives none. `None` for neither: no
    /// container of a fixed size holds it.
    pub fn storage(&self, held: LineHeld) -> Option<u32> {
        self.capacity.of(held).or(self.bound(held))
    }

    /// The limit the document names the bound of `held` by (`name=N`,
    /// docs/adr/0077 section 8), `None` for a bare number.
    pub fn bound_limit(&self, held: LineHeld) -> Option<&str> {
        match held {
            LineHeld::Text => self.max_size_limit.as_deref(),
            LineHeld::Values => self.max_values_limit.as_deref(),
            LineHeld::Lines => self.max_count_limit.as_deref(),
        }
    }

    /// [`Self::bound`] as a term (docs/adr/0118, D2): the limit it names, or
    /// the number where it names none.
    pub fn bound_term(&self, held: LineHeld) -> Option<Term> {
        Some(Term::bound(
            self.bound_limit(held),
            u64::from(self.bound(held)?),
        ))
    }

    /// [`Self::storage`] as a term (docs/adr/0118, D2): the capacity the
    /// deployment gives, a number, or [`Self::bound_term`] where it gives none.
    pub fn storage_term(&self, held: LineHeld) -> Option<Term> {
        match self.capacity.of(held) {
            Some(capacity) => Some(Term::constant(u128::from(capacity))),
            None => self.bound_term(held),
        }
    }

    /// The id of the container of the text of one value of this entry's list.
    pub fn value_slot_id(&self) -> String {
        format!("{}_value", self.id)
    }

    /// The id of the container of the values of one line record of this entry.
    pub fn values_slot_id(&self) -> String {
        format!("{}_values", self.id)
    }
    /// Whether a decode of a component without this entry is refused: the entry
    /// is of a bare type (docs/adr/0055, section 8). An `optional<T>` entry may
    /// be absent, in every language; for a parameter of a repeated property, of
    /// each line that exists.
    pub fn is_required(&self) -> bool {
        self.sce_type.optional_elem().is_none()
    }

    /// The type a present value of the entry is: the bare type itself, or the
    /// element of an `optional<T>` one. What a reader that spells a bound or the
    /// wire kind of the value asks; one that holds the value matches
    /// [`Self::sce_type`] instead.
    pub fn present_type(&self) -> &SceType {
        self.sce_type.present_type()
    }

    /// The declaration the protocol leaves out of this entry, where it states no
    /// bound of something the entry holds a variable number of (docs/adr/0077
    /// §7): `sce:max-size` of a text, `sce:max-values` of a line cut at a
    /// separator, `sce:max-count` of a repeated property. `None` where every
    /// such thing has its bound.
    pub fn unbounded(&self) -> Option<&'static str> {
        self.uncounted(Measured::Bound).map(LineHeld::declaration)
    }

    /// The first thing this entry holds a variable number of that `measured`
    /// counts at nothing: one the protocol states no bound of, or one a storing
    /// form holds no number of, the deployment giving it no capacity either
    /// (docs/adr/0077 §7). `None` where each is counted. The largest frame of
    /// a codec, and a broadcast log's element, read this.
    pub fn uncounted(&self, measured: Measured) -> Option<LineHeld> {
        self.held().find(|held| {
            match measured {
                Measured::Bound => self.bound(*held),
                Measured::Held => self.storage(*held),
            }
            .is_none()
        })
    }
}

impl ContentLineModel {
    /// Whether the codec has an entry that is an enum — a property's value or a
    /// parameter written and read by the text of a variant (docs/adr/0015), the
    /// shape a content-line generator must give a table of texts. One answer,
    /// read by the generator's refusal and by every backend that learns the shape.
    pub fn uses_enums(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry.present_type(), SceType::Enum(_)))
    }

    /// Whether the codec has an entry whose lines are records — a repeated
    /// property that declares a parameter, or any entry whose line holds a list of
    /// values — the shape a content-line generator must give a unit of its own
    /// (docs/adr/0014). One answer, read by the generator's refusal and by every
    /// backend that learns the shape.
    pub fn uses_line_records(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| self.reads_records(entry) || self.reads_values(entry))
    }

    /// Whether the lines of `entry` are read as records: a repeated property that
    /// declares a parameter, or whose line holds a list of values. The field is
    /// then a list of records (docs/adr/0014, decision 1), and the parameters of
    /// the property are members of each record, not members of the codec.
    pub fn reads_records(&self, entry: &ContentLineEntry) -> bool {
        entry.param.is_none()
            && entry.repeated
            && (entry.separator.is_some() || self.parameters_of(entry).next().is_some())
    }

    /// Whether `entry` is one line holding a list of values: a separator on a
    /// property that occurs once (docs/adr/0014, decision 2). The field is a list
    /// of values, and the parameters of the property stay members of the codec.
    pub fn reads_values(&self, entry: &ContentLineEntry) -> bool {
        entry.param.is_none() && !entry.repeated && entry.separator.is_some()
    }

    /// Every container a storing form of the codec holds, in declaration order
    /// ([`LineSlot`]): what a storage profile has a tag for and a deployment
    /// gives a capacity of. A list of lines or of values holds the text of each
    /// value in a container of its own, apart from the list's.
    pub fn slots(&self) -> Vec<LineSlot> {
        let mut slots = Vec::new();
        for (at, e) in self.entries.iter().enumerate() {
            let slot = |id: String, held: LineHeld| LineSlot {
                id,
                entry: at,
                held,
            };
            let text = e.present_type() == &SceType::String;
            if e.param.is_some() {
                if text {
                    slots.push(slot(e.id.clone(), LineHeld::Text));
                }
            } else if self.reads_records(e) {
                slots.push(slot(e.id.clone(), LineHeld::Lines));
                if e.separator.is_some() {
                    slots.push(slot(e.values_slot_id(), LineHeld::Values));
                }
                if text {
                    slots.push(slot(e.value_slot_id(), LineHeld::Text));
                }
            } else if self.reads_values(e) {
                slots.push(slot(e.id.clone(), LineHeld::Values));
                slots.push(slot(e.value_slot_id(), LineHeld::Text));
            } else if e.repeated {
                slots.push(slot(e.id.clone(), LineHeld::Lines));
                if text {
                    slots.push(slot(e.value_slot_id(), LineHeld::Text));
                }
            } else if text {
                slots.push(slot(e.id.clone(), LineHeld::Text));
            }
        }
        slots
    }

    /// The parameter entries declared for `entry`'s property, in declaration order.
    pub fn parameters_of<'a>(
        &'a self,
        entry: &'a ContentLineEntry,
    ) -> impl Iterator<Item = &'a ContentLineEntry> + 'a {
        self.entries
            .iter()
            .filter(|p| p.param.is_some() && p.property.eq_ignore_ascii_case(&entry.property))
    }
}

/// What a deployment's storing forms hold (docs/adr/0077 §7): for each codec by
/// name, for each of its fields by id, how many bytes or entries.
pub type CodecCapacities =
    std::collections::BTreeMap<String, std::collections::BTreeMap<String, u32>>;

/// Where a codec holds what a capacity sizes: a positional field or a CBOR map
/// entry, by its index, or what a content-line entry holds of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HeldAt {
    Field(usize),
    Entry(usize),
    Line(usize, LineHeld),
}

/// Whether a codec of `fields` lays them out by byte: the positional path
/// ([`CodecModel::positional_layout_is_valid`]), asked of the fields alone so
/// the parser can ask it before the model exists.
pub fn fields_lay_out_by_byte(fields: &[CodecField]) -> bool {
    // The positional path has no conditional read (present-if) and no
    // UTF-8 decode (string); both require the streaming form.
    if fields
        .iter()
        .any(|f| f.present_if.is_some() || f.is_string())
    {
        return false;
    }
    let last = fields.len().saturating_sub(1);
    fields.iter().enumerate().all(|(i, f)| match f.bit_size {
        // Fixed fields have a statically-known offset and width.
        BitSize::Fixed { .. } => true,
        // The positional path implements only `tail` / `length-ref`
        // among the variable bit-sizes, and only as the final field
        // (a field after a variable payload has a runtime offset).
        // `tail` not-last is rejected upstream
        // (`validate_codec_tail_is_last`); the bound here keeps the
        // predicate self-contained.
        BitSize::Tail | BitSize::LengthRef { .. } => i == last,
        // VLE / repeat / TLV-chain / embed have no positional form at
        // all — they always stream.
        BitSize::Vle { .. }
        | BitSize::QuicVarint { .. }
        | BitSize::Repeat { .. }
        | BitSize::TlvChain { .. }
        | BitSize::Embed => false,
    })
}

impl CodecModel {
    /// Mark each field whose `sce:max-size` names a limit of
    /// [`Self::build_limits`] as bounded by the build that compiles the tree
    /// (docs/adr/0222), and clear the mark of every other. The one reading of
    /// which bounds are fixed at the build: the parser and the reader of the
    /// review page both call it, so the two cannot disagree.
    pub fn mark_bounds_at_build(&mut self) {
        let declared = &self.build_limits;
        for field in &mut self.fields {
            field.max_size_at_build = field
                .max_size_limit
                .as_deref()
                .is_some_and(|name| declared.iter().any(|limit| limit == name));
        }
    }

    /// Take from `capacities` what the deployment says of this codec's fields
    /// (docs/adr/0077 §7). A capacity is refused where it names no field of the
    /// codec, a field a form stores nothing of, nothing at all, or more than the
    /// field's bound lets a frame say: the bound is the language, so what lies
    /// past it needs no room.
    pub fn take_capacities(
        &mut self,
        capacities: &CodecCapacities,
    ) -> Result<(), crate::forge::error::ForgeError> {
        for (at, capacity) in self.capacities_held(capacities)? {
            match at {
                HeldAt::Field(at) => self.fields[at].capacity = Some(capacity),
                HeldAt::Entry(at) => self.cbor_entries[at].capacity = Some(capacity),
                HeldAt::Line(at, held) => {
                    if let Some(lines) = self.content_line.as_mut() {
                        lines.entries[at].capacity.set(held, capacity);
                    }
                }
            }
        }
        Ok(())
    }

    /// Refuse what [`Self::take_capacities`] refuses, and take nothing: what a
    /// tree checks of a deployment it is not sized by. A Rust tree takes a
    /// storage profile, and a deployment answers for it from a file of its own
    /// (docs/adr/0077 §7), so a capacity that names no field is still refused
    /// where the tree is generated.
    pub fn check_capacities(
        &self,
        capacities: &CodecCapacities,
    ) -> Result<(), crate::forge::error::ForgeError> {
        self.capacities_held(capacities).map(drop)
    }

    /// Each field or CBOR entry `capacities` gives this codec a capacity of, by
    /// where it is held here, with the capacity; or the refusal of the first one
    /// no form can hold.
    fn capacities_held(
        &self,
        capacities: &CodecCapacities,
    ) -> Result<Vec<(HeldAt, u32)>, crate::forge::error::ForgeError> {
        let Some(declared) = capacities.get(&self.name) else {
            return Ok(Vec::new());
        };
        let invalid = |field: &str, rule: String| -> crate::forge::error::ForgeError {
            crate::forge::error::ValidationError::CodecCapacityInvalid {
                codec: self.name.clone(),
                field: field.to_string(),
                rule,
            }
            .into()
        };
        let mut taken: Vec<(HeldAt, u32)> = Vec::with_capacity(declared.len());
        for (id, capacity) in declared {
            // Where the field is held, whether a form stores a variable length
            // of it, and the most the language lets a frame say of it.
            let (at, varies, bound) = if let Some(lines) = &self.content_line {
                // A content-line entry is sized by what it holds of each kind,
                // each named as a storage profile names its container.
                let Some(slot) = lines.slots().into_iter().find(|s| &s.id == id) else {
                    return Err(invalid(
                        id,
                        "the codec holds no text or list of this name".to_string(),
                    ));
                };
                (
                    HeldAt::Line(slot.entry, slot.held),
                    true,
                    lines.entries[slot.entry].bound(slot.held).map(u64::from),
                )
            } else if self.encoding == CodecEncoding::Cbor {
                let Some(at) = self.cbor_entries.iter().position(|e| &e.id == id) else {
                    return Err(invalid(id, "the codec has no such entry".to_string()));
                };
                let entry = &self.cbor_entries[at];
                (
                    HeldAt::Entry(at),
                    entry.takes_capacity(),
                    entry.size_bound().map(u64::from),
                )
            } else {
                let Some(at) = self.fields.iter().position(|f| &f.id == id) else {
                    return Err(invalid(id, "the codec has no such field".to_string()));
                };
                let field = &self.fields[at];
                (
                    HeldAt::Field(at),
                    field.takes_capacity(),
                    field.length_bound(&self.fields).and_then(|b| b.max),
                )
            };
            if !varies {
                return Err(invalid(
                    id,
                    "a form stores no variable length of this field".to_string(),
                ));
            }
            if *capacity == 0 {
                return Err(invalid(id, "a capacity holds at least one".to_string()));
            }
            if let Some(bound) = bound.filter(|bound| u64::from(*capacity) > *bound) {
                return Err(invalid(
                    id,
                    format!("capacity {capacity} is past the field's bound {bound}"),
                ));
            }
            taken.push((at, *capacity));
        }
        Ok(taken)
    }

    /// Minimum required frame bytes for decode (from the end of each fixed
    /// field's word, docs/adr/0095 §1, and from the start of a burst-aligned
    /// field: the padding before it is on the wire).
    pub fn min_frame_bytes(&self) -> u32 {
        let mut max_end = 0u32;
        for field in &self.fields {
            if let Some(span) = crate::forge::bit_layout::BitSpan::of(field, self.default_endian) {
                max_end = max_end.max(span.end());
            } else if field.dma_burst_align.is_some() && field.present_if.is_none() {
                max_end = max_end.max(field.byte_offset);
            }
        }
        max_end
    }

    /// Whether the codec has any variable-length field. Drives the
    /// per-backend encode-template branch (initializer-list literal for
    /// fixed-only fixtures vs builder-pattern for variable-length).
    pub fn has_variable_fields(&self) -> bool {
        self.fields.iter().any(|f| f.is_variable_length())
    }

    /// SSOT for codec path selection: whether the positional codec path
    /// can correctly express this codec's wire layout. Its negation is
    /// "this codec must use the streaming cursor path".
    ///
    /// The positional path (`generate_decode_expr` / `generate_encode_exprs`)
    /// reads every field at a compile-time-fixed `raw[byte_off]` and appends
    /// the single variable-length field last. That is correct only for the
    /// exact shape below; everything else streams.
    ///
    /// Stated as an *allowlist of what positional supports* rather than a
    /// denylist of streaming-forcing features. This is deliberate and
    /// fail-safe: a `BitSize` added to the enum later defaults to the
    /// streaming path (the general, always-correct one) unless it is
    /// explicitly proven positional-expressible here — so a new variant
    /// cannot silently fall through to a positional emit that mis-places
    /// it. (The two historical mis-routings this guards against —
    /// `sce:type="string"` length-ref payloads and a fixed field after a
    /// length-ref payload — were both denylist omissions.)
    pub fn positional_layout_is_valid(&self) -> bool {
        fields_lay_out_by_byte(&self.fields)
    }

    /// The byte string a C11 decode of this codec lends where it read it
    /// (docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte
    /// string it reads"): the last field of a codec laid out by position
    /// ([`Self::positional_layout_is_valid`]) that dispatches to no variant, a
    /// `tail` or a `length-ref` of bytes, which every field before it leaves at
    /// a constant offset from the frame's start. Such a codec has a
    /// `<codec>_decode_borrowed` into a `<codec>_borrowed_t` beside its decode;
    /// `None` for every other, whose one value owns its bytes.
    ///
    /// It is the one rule the codec's own generation, a link that decodes a
    /// row's value by the codec and a machine that receives the row read, so
    /// the three agree on which value a row hands on.
    pub fn c11_lent_bytes(&self) -> Option<&CodecField> {
        if self.encoding != CodecEncoding::Positional
            || self.variant.is_some()
            || !self.positional_layout_is_valid()
        {
            return None;
        }
        self.fields.last().filter(|field| {
            matches!(field.bit_size, BitSize::Tail | BitSize::LengthRef { .. })
                && matches!(field.sce_type, SceType::Bytes)
        })
    }

    /// Borrowed zero-copy round — SSOT for "does this codec's generated
    /// Rust struct need a `<'a>` lifetime parameter?". True iff it holds
    /// a scalar `Bytes` / `String` field (decoded as a zero-copy
    /// `&'a [u8]` / `&'a str` view per the `SceCursor::peek_slice ->
    /// &'a [u8]` borrow contract) OR it embeds / repeats / tlv-chains /
    /// variant-dispatches a body codec that is itself borrowed.
    ///
    /// The body-codec query is the caller's responsibility via
    /// `body_borrowed(alias)` because the two call sites resolve it from
    /// different sources: the enrichment-time recursion
    /// (`lib.rs::codec_is_borrowed_recursive`) re-parses the import file
    /// graph, while the codegen-time check
    /// (`generator.rs::codec_self_borrowed`) reads the already-enriched
    /// `ImportContext::codec_is_borrowed` flags. Both share THIS
    /// structural predicate — the scalar-field rule and the
    /// embed/repeat/tlv/variant traversal live in exactly one place.
    ///
    /// A list counts whatever its entries are: what holds one is the storage
    /// profile's to say (docs/adr/0077 §7), so a codec with a list has the
    /// profile parameter a codec that borrows has.
    ///
    /// Embed fields carry a `SceType::Bytes` *sentinel* (their real type is
    /// the body codec), so the scalar check excludes them; their borrowed-ness
    /// flows through `body_borrowed` instead.
    pub fn is_borrowed_with(&self, mut body_borrowed: impl FnMut(&str) -> bool) -> bool {
        // A list, and a direct scalar Bytes / String view.
        if self.fields.iter().any(|f| {
            f.is_repeat()
                || f.is_tlv_chain()
                || (!f.is_embed() && matches!(f.sce_type, SceType::Bytes | SceType::String))
        }) {
            return true;
        }
        // Variant arm bodies (incl. the default arm), and the bytes of an arm a
        // build crosses, which a view and `Lent` borrow from the frame in every
        // build (docs/adr/0072, amendment of 2026-12-15).
        if let Some(v) = &self.variant {
            if v.crosses_any()
                || v.arms
                    .iter()
                    .chain(v.default_arm.iter())
                    .any(|arm| body_borrowed(&arm.body_alias))
            {
                return true;
            }
        }
        // Embedded body codecs.
        self.fields.iter().any(|f| {
            f.is_embed()
                && f.embed_body_alias
                    .as_deref()
                    .is_some_and(&mut body_borrowed)
        })
    }

    /// Whether a profile that holds every field in a container of the size the
    /// tree states, the Rust tree's `Inline`, holds this codec (docs/adr/0077
    /// §7): each list, byte string and text of it and of every codec it holds
    /// has a bound or a capacity. `body_holds` answers the same of the codec an
    /// alias imports. A codec this is false of is held only by a profile whose
    /// containers grow or by a deployment that gives such a field a capacity,
    /// so no item of the generated tree names it at `Inline`, the default
    /// profile of the heap-free tier.
    pub fn inline_holds_with(&self, mut body_holds: impl FnMut(&str) -> bool) -> bool {
        // A CBOR entry states every bound in its type, a text's and a byte
        // string's as a list's (docs/adr/0101, section 1.3), so each is held
        // at its bound or at the capacity the deployment gives it.
        let own = if self.encoding == CodecEncoding::Cbor {
            true
        } else if let Some(lines) = &self.content_line {
            // Each text has its size, each repeated property its count, and
            // each line of values its count of values.
            lines
                .slots()
                .iter()
                .all(|s| lines.entries[s.entry].storage(s.held).is_some())
        } else {
            self.fields
                .iter()
                .all(|f| !f.takes_capacity() || f.storage_held(&self.fields).is_some())
        };
        own && self.held_codecs().all(&mut body_holds)
    }

    /// Whether the eager form at the default profile, `{Codec}In<Lent<'a>>`,
    /// holds this positional codec (docs/adr/0077 §7): `Lent` borrows bytes
    /// and text from the frame and holds each list as `Inline` does, so every
    /// list of it and of every codec it holds has a bound or a capacity.
    /// `body_holds` answers the same of the codec an alias imports. Where this
    /// is false the tree names no `{Codec}<'a>`: a caller names the eager form
    /// at a profile that holds its lists, `{Codec}In<Lent<'a, D>>`.
    pub fn lent_holds_with(&self, mut body_holds: impl FnMut(&str) -> bool) -> bool {
        let own = self.fields.iter().all(|f| {
            !(f.is_repeat() || f.is_tlv_chain()) || f.storage_held(&self.fields).is_some()
        });
        own && self.held_codecs().all(&mut body_holds)
    }

    /// The import alias of each codec this one holds: the body of each variant
    /// arm, embedded body, list and chain.
    fn held_codecs(&self) -> impl Iterator<Item = &str> {
        let arms = self
            .variant
            .iter()
            .flat_map(|v| v.arms.iter().chain(v.default_arm.iter()))
            .map(|arm| arm.body_alias.as_str());
        let bodies = self.fields.iter().filter_map(|f| {
            f.embed_body_alias
                .as_deref()
                .or(f.repeat_body_alias.as_deref())
                .or(f.tlv_chain_body_alias.as_deref())
        });
        arms.chain(bodies)
    }

    /// Whether this codec's generated Rust view (`{Codec}View`, ADR 0049)
    /// needs a `<'a>` lifetime parameter: [`Self::is_borrowed_with`], asked of
    /// each embedded or dispatched body's view. A bounded list
    /// (`<sce:repeat>` / `<sce:tlv-chain>`) is held as the span of wire bytes
    /// its entries occupy.
    pub fn is_view_borrowed_with(&self, body_view_borrowed: impl FnMut(&str) -> bool) -> bool {
        self.is_borrowed_with(body_view_borrowed)
    }

    /// Whether a read of this codec's Rust view reaches a `<sce:tlv-chain>`,
    /// whose entries it shows its hook (docs/adr/0171): a chain of its own, or
    /// one a codec it holds reaches, which `body_reaches` answers of the codec
    /// an alias imports. A view whose read reaches none shows its hook nothing,
    /// so its read is one body whatever hook it is handed (docs/adr/0195).
    ///
    /// The body-codec query is the caller's, as [`Self::is_borrowed_with`]'s
    /// is: the enrichment-time walk
    /// (`lib.rs::codec_view_reaches_chain_recursive`) re-parses the import
    /// file graph, and the codegen-time check
    /// (`generator.rs::codec_self_view_reaches_chain`) reads the enriched
    /// `ImportContext::codec_view_reaches_no_chain`; both share this predicate.
    pub fn reaches_chain_with(&self, mut body_reaches: impl FnMut(&str) -> bool) -> bool {
        self.fields.iter().any(|f| f.is_tlv_chain()) || self.held_codecs().any(&mut body_reaches)
    }

    /// Whether this codec has a generated Rust view of its own, as against
    /// the alias `{Codec}View = {Codec}` every other codec gets: it holds a
    /// bounded list, an embedded body or a variant, the three shapes whose
    /// eager value is larger than the wire it was read from.
    pub fn has_own_view(&self) -> bool {
        self.variant.is_some()
            || self
                .fields
                .iter()
                .any(|f| f.is_repeat() || f.is_tlv_chain() || f.is_embed())
    }

    /// Owned→borrowed projection round — SSOT for "must this codec's
    /// `{Codec}Owned::as_borrowed` projection be fallible
    /// (`try_as_borrowed -> Result`) rather than infallible (`as_borrowed
    /// -> {Codec}<'_>`)?". True iff it holds a bounded list field
    /// (`<sce:repeat>` / `<sce:tlv-chain>`): the borrowed view spells the
    /// list `BoundedList<_, N, Inline>` while the owned mirror is an unbounded
    /// `Vec`, so projecting owned back to borrowed can exceed `N` and
    /// raises `CodecError::TooManyElements` (same bound, same error decode
    /// enforces — the system invariant is `<= N` end-to-end). It is also
    /// fallible if it embeds / variant-dispatches a body codec whose own
    /// projection is fallible.
    ///
    /// Mirrors [`Self::is_borrowed_with`]: the body-codec query is the caller's
    /// responsibility via `body_fallible(alias)` because the enrichment-
    /// time recursion (`lib.rs::codec_as_borrowed_fallible_recursive`) and
    /// the codegen-time check
    /// (`generator.rs::codec_self_as_borrowed_fallible`) resolve it from
    /// different sources but share THIS structural predicate so they can
    /// never diverge. `body_fallible(alias)` is the body's *contribution*
    /// — true only when the body is itself borrowed (else it is cloned
    /// wholesale by the projection, which never fails) AND its own
    /// projection is fallible.
    ///
    /// A scalar-only / string / option / embed-of-infallible-body codec
    /// stays infallible — a uniform-`Result` API would graft a spurious
    /// `Result` onto a projection that can never fail (the `TryFrom` /
    /// `From` distinction; §4 policy).
    pub fn is_as_borrowed_fallible_with(
        &self,
        mut body_fallible: impl FnMut(&str) -> bool,
    ) -> bool {
        // Direct bounded list field: owned `Vec` -> borrowed
        // `BoundedList<_, N, Inline>` can overflow `N` at projection time.
        if self.has_repeat_fields() || self.has_tlv_chain_fields() {
            return true;
        }
        // Variant arm bodies (incl. the default arm).
        if let Some(v) = &self.variant {
            if v.arms
                .iter()
                .chain(v.default_arm.iter())
                .any(|arm| body_fallible(&arm.body_alias))
            {
                return true;
            }
        }
        // Embed body codecs (repeat / tlv-chain already short-circuited
        // above; their fallibility is the bounded-list rule, not the body).
        self.fields.iter().any(|f| {
            f.is_embed()
                && f.embed_body_alias
                    .as_deref()
                    .is_some_and(&mut body_fallible)
        })
    }

    /// Whether the codec has any repeat field (RFC §synth-5-B B2). Forces
    /// the streaming decode/encode path because a repeat field's wire
    /// length is runtime-determined (count_ref or until-eof) and the
    /// per-element body invokes the imported codec's encode/decode.
    pub fn has_repeat_fields(&self) -> bool {
        self.fields.iter().any(|f| f.is_repeat())
    }

    /// Whether the codec has any present-if-gated field (RFC §synth-5-B
    /// present-if primitive). Forces the streaming decode/encode path because a
    /// gated field's start offset depends on the runtime predicate
    /// value, and per-language type wraps the field as an optional.
    pub fn has_present_if_fields(&self) -> bool {
        self.fields.iter().any(|f| f.present_if.is_some())
    }

    /// Whether a body of a known identity of the chain field `chain` is read by
    /// a codec: one the chain's document names (docs/adr/0199, D4), or one an
    /// admission set of the document names (amendment of 2026-12-10). Such a
    /// chain's bodies are read by a type of the codec's own module
    /// (docs/adr/0225, D7, amendment of 2026-12-20).
    pub fn reads_a_body_of(&self, chain: &str) -> bool {
        let by_document = self.fields.iter().any(|f| {
            f.id == chain
                && matches!(
                    &f.bit_size,
                    BitSize::TlvChain { admission: Some(admission), .. }
                        if admission.known.iter().any(|known| known.body.is_some())
                )
        });
        by_document
            || self
                .admission_sets
                .iter()
                .flat_map(|set| &set.bodies)
                .any(|body| body.chain == chain)
    }

    /// Whether the codec has any TLV chain field (RFC §synth-5-B B3). Forces
    /// the streaming decode/encode path (same machinery as repeat) and
    /// classifies the codec as MCU-class.
    pub fn has_tlv_chain_fields(&self) -> bool {
        self.fields.iter().any(|f| f.is_tlv_chain())
    }

    /// Whether the codec's view keeps an entry of one of its chains in a field
    /// of its own (`<sce:known keep="<field>">`, docs/adr/0180, D6): a chain
    /// that reads its entries' identity and states an admission that keeps an
    /// identity it knows. Such a view holds a body of an entry for each kept
    /// identity, and is read into the place its caller names where it stands
    /// (docs/adr/0227, amendment of 2026-12-22).
    pub fn keeps_chain_entries(&self) -> bool {
        self.fields.iter().any(|f| match &f.bit_size {
            BitSize::TlvChain {
                entry_id: Some(_),
                admission: Some(admission),
                ..
            } => admission.known.iter().any(|known| known.keep.is_some()),
            _ => false,
        })
    }

    /// Whether the codec's Rust view is read by its value read, so that a read
    /// into a place stores that value there whole: a view of its own that holds
    /// no variant and no embedded body (docs/adr/0227, amendment of
    /// 2026-12-13) and keeps no entry of a chain in a field of its own
    /// (amendment of 2026-12-22), or a codec that is its own view and is read
    /// as a value, one laid out by position or with no field. Whatever holds
    /// such a body where it stands stores that value and makes no default of
    /// it first (docs/adr/0227, amendment of 2026-12-18; docs/adr/0225, D7,
    /// eleventh amendment).
    ///
    /// The same rule the codec's own generation reads its view by
    /// (`view_read_in_place` of `forge/rust/codec.rs.jinja2`, the decode of a
    /// codec that is its own view), from its model alone. A view that rule
    /// reads by its value read only for a fact of its set, a table
    /// (docs/adr/0180, D4), is answered `false` here, since the model says
    /// nothing of its set, and a body read into its place without that answer
    /// is read soundly, as every view is. That views read alike share a body is
    /// no such fact: one that holds a body or keeps an entry hands the shared
    /// read their places, and any other is answered `true` by its model
    /// (docs/adr/0225, D4, amendment of 2026-12-28).
    pub fn view_is_read_by_value(&self) -> bool {
        if self.has_own_view() {
            self.variant.is_none()
                && !self.fields.iter().any(|f| f.is_embed())
                && !self.keeps_chain_entries()
        } else {
            self.fields.is_empty() || self.positional_layout_is_valid()
        }
    }

    /// The build feature the fields of a gated arm are compiled under
    /// (docs/adr/0201): the one the codec's fields name, the parser holding a
    /// codec to one. `None` where no field names one.
    pub fn group_feature(&self) -> Option<&str> {
        self.fields.iter().find_map(|f| f.feature.as_deref())
    }

    /// The model of the build without `feature` (docs/adr/0201): the fields
    /// that name it left out, and the gate of their arm recorded as an arm the
    /// build does not hold ([`Self::unbuilt`]). The group the gate decides
    /// keeps its other arm, and the decode refuses a frame whose gate selects
    /// the arm left out.
    pub fn without_feature(&self, feature: &str) -> CodecModel {
        let named = |f: &CodecField| f.feature.as_deref() == Some(feature);
        let mut model = self.clone();
        for gate in self
            .fields
            .iter()
            .filter(|f| named(f))
            .filter_map(|f| f.present_if.as_ref())
        {
            if !model.unbuilt.iter().any(|arm| arm.gate == *gate) {
                model.unbuilt.push(UnbuiltArm {
                    gate: gate.clone(),
                    feature: feature.to_string(),
                });
            }
        }
        model.fields.retain(|f| !named(f));
        model
    }

    /// Whether a field gated by `gate` is absent only where the value would
    /// hold an arm this build leaves out ([`Self::unbuilt`]): `gate` is the
    /// negation of the gate of such an arm, so every value the build holds
    /// holds the field.
    pub fn absent_only_unbuilt(&self, gate: &PresentIfPredicate) -> bool {
        self.unbuilt.iter().any(|arm| *gate == arm.gate.negation())
    }

    /// Whether the codec has any single-codec embed field (RFC §synth-5-B).
    /// Forces the streaming decode/encode path (same machinery as
    /// repeat / TLV chain). The streaming codec calls the embedded
    /// codec's decode/encode with optional parent-flag threading.
    pub fn has_embed_fields(&self) -> bool {
        self.fields.iter().any(|f| f.is_embed())
    }

    /// Whether the codec has any UTF-8 string field (RFC §synth-5-B).
    /// Forces the streaming decode/encode path so the
    /// String dispatch in `present_if_decode_length_ref` /
    /// `present_if_encode_length_ref` always runs (any String field is
    /// guaranteed `BitSize::LengthRef` by parser validation; a String-
    /// bearing codec without VLE / present-if / repeat siblings would
    /// otherwise route through `generate_decode_expr` and silently
    /// emit bytes-shape into a String field). Bytes-only codecs stay
    /// byte-stable — the rollup only flips when at least one field
    /// declares `sce:type="string"`.
    pub fn has_string_fields(&self) -> bool {
        self.fields.iter().any(|f| f.is_string())
    }

    /// Whether the codec has any field with `sce:dma-burst-align` (RFC
    /// §synth-5-B B3). Forces the encode buffer to be zero-initialised so
    /// padding bytes between fields land as deterministic zeros on the
    /// wire (peer interop), and triggers per-field language-level
    /// alignment assertions in the generated code. MCU-class.
    pub fn has_dma_aligned_fields(&self) -> bool {
        self.fields.iter().any(|f| f.dma_burst_align.is_some())
    }

    /// Whether the codec has any tail-bytes field (`<sce:field
    /// sce:bit-size="tail">`). A tail field by definition consumes
    /// to the end of the frame, so the codec's decode cannot be
    /// stream-correct (it must consume the entire cursor remaining).
    /// Codecs WITHOUT tail can stream-correctly advance only the
    /// bytes they actually decoded — used by RFC §synth-5-B B3 to make
    /// length-ref entry codecs decode-iterable inside a TLV chain
    /// (length-ref entry codecs used to consume the entire remaining
    /// cursor; the TLV chain is the first multi-frame consumer that
    /// required stream-correct advancement).
    pub fn has_tail_fields(&self) -> bool {
        self.fields
            .iter()
            .any(|f| matches!(f.bit_size, BitSize::Tail))
    }

    /// RFC §synth-5-B "MCU-only codec sub-features" — whether the codec
    /// contains any feature that emits only on Rust + C11. Drives the
    /// codec-content classification used by `render_codec` to typed-
    /// reject cpp/kotlin/go/python via the existing kind-class
    /// diagnostic (`codegen/mcu-class-kind-on-non-mcu-language`,
    /// repurposed at codec-content granularity).
    ///
    /// DMA alignment is the only sub-feature that genuinely needs
    /// MCU-class hardware (DMA controllers, fixed-offset wire layout
    /// invariants tied to memory-mapped peripherals). TLV chain
    /// was originally bundled here as a conservative scope choice; it
    /// is in fact server-class-relevant too (Zenoh extension envelopes
    /// land on zenoh-rs / zenoh-cpp / zenoh-kotlin server peers, not
    /// just zenoh-pico MCU). The cpp/kotlin/go/python TLV-chain
    /// emitters lifted that gating; only DMA align stays MCU-only.
    pub fn has_mcu_only_features(&self) -> bool {
        self.has_dma_aligned_fields()
    }
}

// ── Codec test vectors (RFC §synth-5-B) ──────────────────────────────

/// One `<sce:test-vector hex="...">` row on a codec. Captures the
/// wire-byte form (`hex`) and the expected decoded field-value tree
/// (`decoded`) so the per-backend sidecar can render a single
/// round-trip oracle (encode → bytes parity, decode → field parity).
///
/// Trunk shape (`Plain` only) covers codecs whose decoded form is a
/// flat list of named fields. Variant / recursive-variant / TLV-chain
/// expansions reuse the same `CodecTestVector` envelope and only add
/// new arms to `DecodedValue` — keeps the parser + codegen surface
/// uniform as coverage widens.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CodecTestVector {
    /// Decoded wire bytes (parsed from the `hex=` attribute).
    pub hex: Vec<u8>,
    /// The `hex=` attribute as the author wrote it, when a source
    /// document is where it came from. See [`crate::source_literal`].
    ///
    /// ⚠ Empty when the author's spelling carries whitespace. The
    /// grammar allows `hex="01 02 03"` — `strip_hex_whitespace` exists
    /// for it — and the pseudocode grammar puts `@line <n>` after this
    /// value on the same line, so a spelling with a space in it would
    /// decide where that line breaks. The canonical form is printed
    /// instead, and `a_rendering_shows_the_literal_the_author_wrote`
    /// reports it as a respelling rather than letting it pass, which is
    /// the right prompt to move `@line` off the line.
    #[serde(skip, default)]
    pub hex_text: String,
    /// Expected decoded value tree.
    pub decoded: DecodedValue,
    /// 1-based source line of the `<sce:test-vector>` element.
    /// Round-tripped to per-backend test-function naming so a failing
    /// row is locatable in the SCXML source from the test output.
    pub source_line: usize,
}

/// Decoded value tree for a `<sce:test-vector>` row. Trunk only
/// emits `Plain` (flat field list); variant / TLV-chain coverage
/// adds `Variant` and `Chain` arms additively.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "shape", rename_all = "kebab-case")]
pub enum DecodedValue {
    /// Plain codec: ordered list of named field assignments. Field
    /// names + value types validated against the codec's `fields`
    /// list at parse time.
    Plain { fields: Vec<DecodedField> },
}

/// One `<sce:decoded field="..." value|hex|string="..."/>` row inside
/// a `<sce:test-vector>`. Field name is matched against
/// `CodecModel.fields` at parse time; value carries the typed scalar
/// / bytes / string literal compatible with that field's `sce_type`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct DecodedField {
    pub name: String,
    pub value: DecodedFieldValue,
    /// How the author spelled a NUMERIC [`Self::value`], when a source
    /// document is where it came from.
    ///
    /// A test vector's expected value is written in hex — `0xCAFEBABE`
    /// — and the number alone puts `3405691582` on the pseudocode
    /// review surface. See [`crate::source_literal`].
    ///
    /// ⚠ Empty for every non-numeric variant. A `Bytes` payload's
    /// spelling is the `hex=` attribute and a `String`'s is its own
    /// text; neither is a number, and giving one field two jobs is how
    /// the next reader learns the wrong rule. The companion sits on the
    /// containing struct rather than inside
    /// [`DecodedFieldValue`]
    /// because that enum is a wire shape — `SCE_WIRE_CONTRACTS.md`
    /// §8.1 governs its form, and a spelling is not a thing a consumer
    /// computes with.
    #[serde(skip, default)]
    pub value_text: String,
}

/// Typed value literal for one `<sce:decoded>` row. Variant chosen
/// at parse time from the matching codec field's `SceType`:
/// integer types → `Uint` / `Int`, `Bool` → `Bool`, `Bytes` → `Bytes`,
/// `String` → `String`. Float fields are not yet supported (no codec
/// field uses them; support lands alongside the first consumer).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "type", content = "value", rename_all = "kebab-case")]
pub enum DecodedFieldValue {
    Bool(bool),
    /// Unsigned integer literal — narrowed at codegen time against
    /// the field's declared SceType (uint8/uint16/uint32/uint64).
    Uint(u64),
    /// Signed integer literal — narrowed at codegen time against
    /// the field's declared SceType (int8/int16/int32/int64).
    Int(i64),
    /// Byte sequence (parsed from the `hex=` attribute).
    Bytes(Vec<u8>),
    /// UTF-8 string (parsed from the `string=` attribute). Decode
    /// validates UTF-8 invariant per the codec string contract; the
    /// test-vector value is stored as canonical Rust `String`.
    String(String),
}

// ── Filter kind ───────────────────────────────────────────────

/// Filter type: algorithm used for signal filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FilterType {
    MovingAverage,
    LowPass,
    Debounce,
}

impl FilterType {
    /// Every legal `sce:filter` value, in declaration order — the set a
    /// refusal offers. `closed_attr_sets_round_trip` pins it against
    /// [`Self::from_attr`].
    pub const ALL_NAMES: &'static [&'static str] = &["moving-average", "low-pass", "debounce"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "moving-average" => Some(Self::MovingAverage),
            "low-pass" => Some(Self::LowPass),
            "debounce" => Some(Self::Debounce),
            _ => None,
        }
    }

    /// Template-safe identifier (snake_case, no hyphens).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::MovingAverage => "moving_average",
            Self::LowPass => "low_pass",
            Self::Debounce => "debounce",
        }
    }
}

/// Filter: signal filtering with internal state (moving average, low-pass, debounce).
/// Generates a struct with `update()` and `reset()` methods.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FilterModel {
    pub name: String,
    pub input: ForgeField,
    pub output: ForgeField,
    pub filter_type: FilterType,
    /// Window size for moving-average and debounce.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u32>,
    /// Smoothing factor (0..1) for low-pass filter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="filter">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Interpolation kind ────────────────────────────────────────

/// Interpolation method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum InterpolationMethod {
    Linear,
    Bilinear,
}

impl InterpolationMethod {
    /// Every legal `sce:interpolation` value, in declaration order.
    pub const ALL_NAMES: &'static [&'static str] = &["linear", "bilinear"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "linear" => Some(Self::Linear),
            "bilinear" => Some(Self::Bilinear),
            _ => None,
        }
    }
}

/// Out-of-bounds handling for interpolation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum OutOfBounds {
    #[default]
    Clamp,
    Extrapolate,
    Error,
}

impl OutOfBounds {
    /// Every legal `sce:out-of-bounds` value, in declaration order.
    pub const ALL_NAMES: &'static [&'static str] = &["clamp", "extrapolate", "error"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "clamp" => Some(Self::Clamp),
            "extrapolate" => Some(Self::Extrapolate),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Clamp => "clamp",
            Self::Extrapolate => "extrapolate",
            Self::Error => "error",
        }
    }
}

/// Axis definition for interpolation (breakpoints for one dimension).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InterpolationAxis {
    /// Input field id this axis corresponds to.
    pub input_id: String,
    /// Breakpoint values (monotonically increasing).
    pub breakpoints: Vec<f64>,
}

/// Interpolation: 1D/2D table lookup with linear/bilinear interpolation.
/// Generates a struct with static tables and a `lookup()` method.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InterpolationModel {
    pub name: String,
    pub inputs: Vec<ForgeField>,
    pub output: ForgeField,
    pub method: InterpolationMethod,
    pub out_of_bounds: OutOfBounds,
    /// Axes in order (1 for linear, 2 for bilinear). First = rows, second = columns.
    pub axes: Vec<InterpolationAxis>,
    /// Table values (flat, row-major for 2D).
    pub values: Vec<f64>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="interpolation">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Timer kind ────────────────────────────────────────────────

/// Timer kind shape per SCE Protocol-Synthesis RFC §synth-5-D.
///
/// One timer per forge doc — keepalive, retry, watchdog, etc. The
/// timer self-manages its lifecycle through `reset_on` (event-driven
/// restart) and `cancel_on_state_exit` (state-exit-driven cancel),
/// and emits `fire_event` when the period elapses.
///
/// **Pre-C1 legacy shape removed.** Before 2026-05-12, this kind
/// declared multiple `TimerEntry` records under `<datamodel>` with
/// `sce:timer="periodic|timeout|delayed"` + integer-millisecond
/// attributes. The legacy shape did not cover the §synth-5-D semantics
/// (event-driven reset, state-exit cancel, single named timer per
/// doc); C1 migrates SCE to the spec-mandated shape per
/// `feedback_spec_mirror_parity.md` and
/// `feedback_pre_release_no_compat.md` (pre-1.0 rename permitted).
///
/// Codegen contract (RFC §synth-5-D):
/// - AP: deadline tracker on top of generic event queue
///   (e.g. `tokio::time::interval` for Rust, `ScheduledExecutorService`
///   for Kotlin, `time.AfterFunc` for Go, `asyncio.sleep` for Python)
/// - MCU: compile-time slot in a static timer wheel
///
/// Diagnostics (RFC §synth-5-D):
/// - `timer/period-below-tick-rate` — `period_us` declared shorter
///   than `scheduler.tick_period_us`; cooperative scheduler cannot
///   dispatch faster than its tick rate.
/// - `timer/slot-overflow` — total timer doc count for a machine
///   exceeds `scheduler.timer_wheel_depth`; the static wheel cannot
///   hold any more.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TimerModel {
    /// Timer name from `<scxml sce:kind="timer" name="...">`. Used
    /// as the codegen struct prefix (`<Name>Timer` / `<name>_timer`).
    pub name: String,
    /// Timer period in microseconds (parsed from `<sce:period>` body
    /// text with unit suffix — `5s` / `100ms` / `30us` / `2m`). u64
    /// chosen because periods up to ~5800 years fit; u32 microseconds
    /// would cap at ~71 minutes.
    pub period_us: u64,
    /// Event name that resets the timer's deadline when raised.
    /// `<sce:reset-on event="..."/>` (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reset_on_event: Option<String>,
    /// State id whose exit cancels the timer.
    /// `<sce:cancel-on state-exit="..."/>` (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancel_on_state_exit: Option<String>,
    /// Event name raised when the timer fires.
    /// `<sce:fire-event>...</sce:fire-event>` (required).
    pub fire_event: String,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="timer">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Observer kind ─────────────────────────────────────────────

/// A single threshold monitor within an observer kind.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ThresholdMonitor {
    pub id: String,
    /// ECMAScript expression for entering the active state.
    pub enter_expr: String,
    /// The attribute `enter_expr` was read from, as written and where, so a
    /// refusal of the expression names it on its own row. Skipped from
    /// serialization, as every position on this model is.
    #[serde(skip)]
    pub enter_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// ECMAScript expression for leaving the active state. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leave_expr: Option<String>,
    /// The attribute `leave_expr` was read from, for the reason
    /// [`ThresholdMonitor::enter_spelling`] gives.
    #[serde(skip)]
    pub leave_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// Event name emitted on entering active state.
    pub on_enter: String,
    /// Event name emitted on leaving active state. Optional.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_leave: Option<String>,
}

/// Observer: threshold monitoring with hysteresis.
/// Generates a struct with per-monitor boolean state and an `update()` method
/// returning a collection of triggered events.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ObserverModel {
    pub name: String,
    pub inputs: Vec<ForgeField>,
    pub monitors: Vec<ThresholdMonitor>,
    /// Optional event domain tag declared via `sce:event-domain` on the
    /// `<scxml>` root. When present, generated code emits events of type
    /// `SCE::Forge::Event<Domain>`, enabling cross-file observer composition.
    /// When absent, the observer falls back to a file-local enum and cannot
    /// be composed with other observers (see SCE_FORGE.md §4.11).
    pub event_domain: Option<String>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="observer">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Cross-file import ─────────────────────────────────────────

/// A cross-file kind import declared via `<sce:import>` in an Extended SCXML document.
/// Enables kind composition: e.g., a procedure referencing a codec's encode/decode.
///
/// ```xml
/// <sce:import src="can_frame.scxml" kind="codec" as="frame"/>
/// ```
///
/// The `alias` is used in expressions to access the imported kind's API:
/// - Codec: `frame.encode(...)`, `frame.decode(...)`
/// - Transform: `keygen.compute(...)`
/// - Condition: `check.evaluate(...)`
/// - Lookup: `table.lookup(...)`
/// - Validator: `val.validate(...)`
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ForgeImport {
    /// Relative path to the imported SCXML file.
    pub src: String,
    /// Kind of the imported document (for validation and API generation).
    pub kind: ForgeKind,
    /// Alias used in expressions to reference the imported kind.
    pub alias: String,
    /// `member=` on an import of an inductive document (docs/adr/0164, D1):
    /// the one member of the document the alias names. Present exactly on an
    /// import of `kind="inductive"`, which the parser holds every import to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<String>,
    /// 1-based source line of the `<sce:import>` element in the
    /// importing document. Populated by `parse_imports` so later
    /// passes (e.g. `validate_and_enrich_imports`) can anchor their
    /// diagnostics at the exact element rather than at the document
    /// root. Skipped from serialization so existing manifest JSON
    /// output stays byte-stable.
    #[serde(skip)]
    pub line: Option<u32>,
    /// RFC §synth-5-B variant-dispatch — when the importing
    /// parent codec declares `<sce:variant-dispatch flag="X.Y"/>` as a
    /// child of this `<sce:import>`, the imported variant codec's arm
    /// choice drives a bit value into the parent's named flag carrier
    /// at encode time. `None` for imports with no dispatch declaration
    /// (either the imported codec has no variant, or the parent author
    /// selects the arm explicitly without wire-level
    /// dispatch). Cross-doc validator confirms the
    /// named carrier + flag exist in the parent's own model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embed_dispatch: Option<EmbedDispatch>,
    /// Parent-side bindings supplying values for
    /// the imported leaf codec's declared `<sce:flag-inputs>`. Each
    /// [`FlagBind`] names one leaf-side input and a source on the
    /// parent (either a local flags-carrier flag in dotted form, or
    /// one of the parent's own [`FlagInput`]s by bare name for the
    /// chain-forwarder pattern). Empty when the import declares no
    /// `<sce:flag-bind>` children — valid only when the imported leaf
    /// declares no `<sce:flag-inputs>` (cross-doc validator enforces
    /// the binding-completeness invariant).
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub flag_binds: Vec<FlagBind>,
    /// The arguments the import passes the parameters of a generic document
    /// (`<sce:type-arg>`, `<sce:bound-arg>`, `<sce:algorithm-arg>`,
    /// docs/adr/0166, D3). Empty for an import of a document that declares
    /// none, and left out of the manifest then, so its JSON stays as it was.
    #[serde(
        skip_serializing_if = "crate::forge::type_param::Arguments::is_empty",
        default
    )]
    pub arguments: crate::forge::type_param::Arguments,
    /// The condition under which this import is present, in a statechart
    /// written against a feature model (ADR 0057 §7); see
    /// [`crate::model::State::presence`]. `None` in a forge document, which is
    /// written against none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence: Option<crate::presence_condition::CanonicalCondition>,
    /// The condition this `<sce:import>` carries itself; see
    /// [`crate::model::State::requires`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<crate::presence_condition::CanonicalCondition>,
}

impl ForgeImport {
    /// An import of the document `src` of the kind `kind` under `alias`, as
    /// `<sce:import kind=".." src=".." as=".."/>` writes it and nothing more:
    /// how the build names a document no document imports, a standard seam a
    /// host feature is the call of among them
    /// (`crate::forge::seam_call::read_standard`).
    pub fn written(kind: ForgeKind, src: &str, alias: &str) -> Self {
        Self {
            src: src.to_string(),
            kind,
            alias: alias.to_string(),
            member: None,
            line: None,
            embed_dispatch: None,
            flag_binds: Vec::new(),
            arguments: crate::forge::type_param::Arguments::default(),
            presence: None,
            requires: None,
        }
    }
}

/// RFC §synth-5-B variant-dispatch — parent-side declaration
/// of which of its own flags drives an imported variant codec's arm
/// dispatch. Attached to a `ForgeImport` via the `<sce:variant-dispatch>`
/// child of `<sce:import>`.
///
/// The dotted `flag_source` value names the parent's own carrier and
/// flag (e.g. `"header.M"` means "the M flag bit of the `header` field
/// in this codec"). Cross-doc validator confirms the named carrier
/// field exists, the named flag exists on it, the flag has no
/// conflicting `value=` constant, the flag's width fits the imported
/// codec's arm count, and the carrier appears before the embed field
/// in declaration order.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct EmbedDispatch {
    /// Dotted `<carrier>.<flag>` reference into the parent codec's
    /// own flag space. Parser splits on the dot; cross-doc validator
    /// resolves both halves against the parent's `fields` list.
    pub flag_source: String,
    /// 1-based source line of the `<sce:variant-dispatch>` element
    /// for diagnostic anchoring.
    #[serde(skip)]
    pub line: Option<u32>,
}

// ── Build manifest ────────────────────────────────────────────

/// A single entry in a forge build manifest.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ManifestEntry {
    pub src: String,
    pub name: String,
    pub kind: ForgeKind,
    /// Conservative (upper-bound) runtime dependency derived from `kind`.
    /// Precise value requires parsing the document (see `ForgeDocument::runtime_dep()`).
    pub runtime_dep: RuntimeDep,
    pub imports: Vec<ForgeImport>,
}

/// Forge build manifest — dependency graph for a set of forge SCXML files.
/// Includes topological build order (leaves first).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ForgeManifest {
    pub entries: Vec<ManifestEntry>,
    pub build_order: Vec<String>,
}

// ── Inline kind (within statechart) ────────────────────────────

/// A kind declared in place, inside a statechart's `<data>` element.
///
/// ⚠ IT IS A STANDALONE KIND, AND THE MODEL SAYS SO. The owner's
/// decision (2026-09-22) is that the `<data>` element takes the role a
/// `<scxml>` root takes in a standalone document, so this carries the
/// same [`ParsedForge`] a file would — the same per-kind parsers, the
/// same validators, the same renderers, and a sibling artifact named
/// `<machine>_<id>`.
///
/// What it replaced was an `InlineKindData` enum understanding four of
/// the eighteen kinds, filled by a 200-line reader beside the document
/// one and emitted by 750 lines of hand-written code beside the
/// templates. Measured 2026-09-22: those two readers disagreed about
/// three of the four kinds they both claimed to support, and the hand
/// emitters covered one backend of six.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InlineKind {
    /// The `<data id>`, which is what a guard or action names and what
    /// the sibling artifact's name is built from.
    pub id: String,
    /// The kind as a document, parsed by the standalone path.
    pub forge: ParsedForge,
}

// ── Algorithm kind (RFC §synth-5-A) ──────────────────────────────────

/// The type of an algorithm parameter, local or return, and of a `sce-static`
/// statechart's variable: a type of the one type grammar (docs/adr/0086,
/// section 1), as written ([`crate::forge::value_type::WrittenType`]).
///
/// Written, not [`crate::forge::value_type::ValueType`]: a parameter is a view
/// of its argument and holds the argument's bound, so its outermost bound is
/// not written (section 1, the bound-polymorphic parameter). The lowerings of
/// a slot hold the compositions [`crate::forge::value_type::WrittenType::slot_view`]
/// admits and refuse any other by name.
pub type AlgorithmValueType = crate::forge::value_type::WrittenType;

/// The type of an entry: a scalar or an optional scalar (docs/adr/0055,
/// docs/adr/0086 section 1.7). An entry of a content-line codec is typed by it,
/// since RFC 5545's content lines describe a foreign protocol's frame and not a
/// value of the language (a CBOR codec's entry is a value of the language,
/// docs/adr/0101 section 1.4); so is a value of the language seen as one leaf, the
/// view a lowering that holds no list, record or nested optional reads an
/// event schema's field through (a native action's argument, a host's
/// parameter). Neither has record or list members, so neither is a case here
/// for a reader to refuse.
///
/// A constructor, never a flag beside the scalar: every reader of an entry
/// matches it, so the compiler names each one that has not said what it does
/// with a value that may be absent.
///
/// Serialized untagged, as [`AlgorithmValueType`] is: a scalar entry keeps the
/// bare string it always was (`"int64"`), and an optional one is
/// `{"optional": "int64"}`, the spelling a variable of the same type has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum EntryType {
    /// A scalar: a fixed-width number, `bool`, `string`, `bytes` or a value of
    /// an enum. Every value of the field is present.
    Scalar(SceType),
    /// `optional<T>` over a scalar: a value that is either absent or a value
    /// of `T`.
    Optional {
        #[serde(rename = "optional")]
        elem: SceType,
    },
}

impl EntryType {
    /// The type with its enum, if it holds one, named by `name` in place of the
    /// alias it is written with: what a reader in another document, whose aliases
    /// are its own, reads it as.
    pub fn naming_enums(&self, name: &dyn Fn(&str) -> String) -> EntryType {
        match self {
            Self::Scalar(ty) => Self::Scalar(ty.naming_enum(name)),
            Self::Optional { elem } => Self::Optional {
                elem: elem.naming_enum(name),
            },
        }
    }

    /// The scalar type, or `None` for an optional one: an optional scalar is
    /// not a scalar, since a value of it may be absent.
    pub fn scalar(&self) -> Option<&SceType> {
        match self {
            Self::Scalar(t) => Some(t),
            Self::Optional { .. } => None,
        }
    }

    /// The element of an optional field, or `None` for a scalar one.
    pub fn optional_elem(&self) -> Option<&SceType> {
        match self {
            Self::Optional { elem } => Some(elem),
            Self::Scalar(_) => None,
        }
    }

    /// The type a present value of the field is: the scalar itself, or the
    /// element of an optional one. What a reader that spells a bound, a wire
    /// default or the enum a field holds asks; a reader that holds or lowers
    /// the field's value matches the constructor instead, since an optional
    /// value is not a value of its element.
    pub fn present_type(&self) -> &SceType {
        match self {
            Self::Scalar(t) | Self::Optional { elem: t } => t,
        }
    }

    /// The `sce:type` spelling: `int64` or `optional<int64>`.
    pub fn as_attr(&self) -> String {
        match self {
            Self::Scalar(t) => t.as_attr(),
            Self::Optional { elem } => {
                format!("{}{}>", AlgorithmValueType::OPTIONAL_PREFIX, elem.as_attr())
            }
        }
    }

    /// Read the spelling [`Self::as_attr`] writes: a scalar keyword or
    /// `enum:<alias>`, or `optional<T>` over one. `None` for anything else, a
    /// list, a record and a nested optional among them. The plain inverse for
    /// text SCE wrote itself; a document's `sce:type` is read by
    /// `parser::read_entry_type` for a codec's entry, which adds the refusals a
    /// document needs.
    pub fn from_attr(s: &str) -> Option<Self> {
        match AlgorithmValueType::optional_inner(s) {
            Some(inner) => SceType::from_attr(inner.trim()).map(|elem| Self::Optional { elem }),
            None => SceType::from_attr(s.trim()).map(Self::Scalar),
        }
    }

    /// The same type as the value type a variable declares, so a field and a
    /// variable are judged by one reading of what may stand in them.
    pub fn value_type(&self) -> AlgorithmValueType {
        match self {
            Self::Scalar(t) => AlgorithmValueType::of_scalar(t.clone()),
            Self::Optional { elem } => AlgorithmValueType::Optional {
                elem: Box::new(AlgorithmValueType::of_scalar(elem.clone())),
            },
        }
    }
}

/// One parameter of an algorithm signature. Parameters are by-value
/// scalars, by-reference slices for `bytes`, by-value records
/// (`record:<alias>`, SCE_FORGE.md §4.12), or read-only views of a
/// `list<T>`. Read-only in v1 (assigning to a parameter raises
/// `algorithm/lvalue-unsupported`).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmParam {
    pub name: String,
    #[serde(rename = "type")]
    pub sce_type: AlgorithmValueType,
    /// The `type` attribute as written — where a refusal of the type is
    /// placed once the import it names is resolved (a record whose schema
    /// the algorithm cannot take).
    #[serde(skip)]
    pub type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `<sce:param inout="true">` (docs/adr/0108, D6 item 2): a map or a set
    /// the algorithm writes in place with `<sce:put>`, `<sce:remove>` and
    /// `<sce:clear>`, each write seen by the caller when the call returns.
    /// Only a map or a set is written so, and only by an algorithm that does
    /// not declare `may-fail`, which the parser holds; every other parameter
    /// is a read-only view of its argument.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inout: bool,
    /// The `inout` attribute as written — where a refusal of the declaration
    /// is placed.
    #[serde(skip)]
    pub inout_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// The bound the parameter states of the value it takes, its `type`'s
    /// outermost (`<sce:param type="bytes[$N]">`, docs/adr/0192, D3): a call
    /// passes only an argument that fits it, and the range analysis reads
    /// `len` of the parameter as at most it. The parameter is still a view of
    /// its argument, so [`Self::sce_type`] writes no outermost bound and is
    /// passed as it always was. Every parameter of a list, a map, a set, a
    /// text or a byte string states one (docs/adr/0169, D2.4), which the
    /// document's reader holds; `None` for a parameter of a type with no
    /// length, and for a walk's item in a form of a generic, which stands for
    /// a field whose record states its bound (docs/adr/0209, D5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bound: Option<crate::forge::value_type::Bound>,
}

impl AlgorithmParam {
    /// The parameter's type as its `type` attribute writes it: [`Self::sce_type`]
    /// with the bound it states, where it states one, as its outermost bound
    /// (docs/adr/0192, D3).
    pub fn written_type(&self) -> AlgorithmValueType {
        match &self.bound {
            Some(bound) => self
                .sce_type
                .clone()
                .with_outer_bound(bound.clone())
                .expect("a stated bound is read off the outermost bound of this type"),
            None => self.sce_type.clone(),
        }
    }

    /// Whether the parameter is a map or a set the algorithm writes in place
    /// ([`Self::inout`]).
    pub fn written_in_place(&self) -> bool {
        self.inout && self.sce_type.map_key().is_some()
    }
}

/// Algorithm signature — parameters and return type. `return_type =
/// None` denotes void (no `<sce:return type=...>`); a body without a
/// terminal `<sce:return>` raises `algorithm/return-missing` only when
/// `return_type` is Some.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmSignature {
    pub params: Vec<AlgorithmParam>,
    /// The return's type, its bound inside it (docs/adr/0086, section 1.2): a
    /// return holds its value, so a text, byte string or list it returns states
    /// the most it holds ([`Self::returns_max_size`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_type: Option<AlgorithmValueType>,
    /// `<sce:return may-fail="true">`: the algorithm's integer arithmetic can
    /// fail — an overflow, a division by zero, a signed `MIN / -1` — and its
    /// callers receive the failure (SCE_FORGE.md §3.4.1, the integer
    /// arithmetic contract). `false` for an algorithm whose every such
    /// operation is proven safe ([`crate::forge::int_ranges`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_fail: bool,
    /// `<sce:signature evaluated-at-build="true">` (docs/adr/0231, D1): the
    /// algorithm is evaluated where its caller is built as well as where it
    /// runs, so the Rust backend declares it a `const fn` its caller's constant
    /// may call, and holds its body to the constructs a constant evaluates,
    /// refusing every other one by name (D5). The other backends print it as
    /// they print any algorithm. `false` for an algorithm that says nothing,
    /// whose function is evaluated where it runs alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub evaluated_at_build: bool,
    /// `<sce:ensure cond>` inside `<sce:signature>`, after the parameters and
    /// the return (docs/adr/0170, D1 and its amendment of order step 2, item
    /// 8): what the algorithm promises when it returns, over its parameters,
    /// `result` (the return) and `old(e)`. A contract the generated code does
    /// not execute (docs/adr/0115, D10): typed where the document is read
    /// ([`crate::forge::contract::check_algorithm`]) and judged by the checks
    /// that read contracts. The one form a seam's contract is written in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensures: Vec<ContractClause>,
    /// `<sce:budget ticks>` inside `<sce:signature>` (docs/adr/0169, D2 item
    /// 5): the most ticks a call of the algorithm may cost, a number or a term
    /// of named limits, which its cost term at the build's limits is held to
    /// ([`crate::forge::cost_term::check`]). `None` where the document
    /// declares none, and the default budget of a call holds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<crate::forge::budget::DeclaredBudget>,
    /// `<sce:exempt obligation reason>` inside `<sce:signature>`
    /// (docs/adr/0169, D4): the obligations of a call of the algorithm the
    /// document waives, each with its reason, in document order. A `cost`
    /// exemption waives the budget a call is held to
    /// ([`crate::forge::cost_term::check`]) where its cost passes it, and is
    /// refused where it does not.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exemptions: Vec<crate::forge::exemption::Exemption>,
}

/// One clause of a contract (docs/adr/0170, D1; docs/adr/0115, D10): a
/// `<sce:require cond>` or an `<sce:ensure cond>` of a seam's operation, of
/// its init, of a world call, or an algorithm's `<sce:ensure>`. `cond` is an
/// expression of the forge expression language, extended in a postcondition by
/// `old(e)`, and read in the scope its place gives it
/// ([`crate::forge::contract`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ContractClause {
    pub cond: String,
    // Where `cond` was written, so a refusal of the condition is placed at
    // the token it names. (A `//` comment, not `///`: a field's doc is the
    // public AST schema's description.)
    #[serde(skip)]
    pub cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

impl AlgorithmSignature {
    /// The parameter `name` names, a map or a set the algorithm writes in
    /// place (docs/adr/0108, D6 item 2), if one is.
    pub fn inout_param(&self, name: &str) -> Option<&AlgorithmParam> {
        self.params
            .iter()
            .find(|p| p.name == name.trim() && p.written_in_place())
    }

    /// Whether any parameter is written in place ([`Self::inout_param`]): a
    /// call of the algorithm is a statement, never a value of an expression.
    pub fn writes_in_place(&self) -> bool {
        self.params.iter().any(AlgorithmParam::written_in_place)
    }

    /// Whether the algorithm returns a text, a `string[M]` or a `regexp[M]`,
    /// that is always there: one that may be absent is an optional value, whose
    /// every text is proven within the bound where it is returned
    /// ([`crate::forge::int_ranges::check`]).
    pub fn returns_text(&self) -> bool {
        self.return_type
            .as_ref()
            .is_some_and(|ty| ty.scalar() == Some(&SceType::String))
    }

    /// The most bytes or elements the return holds: the bound of its
    /// outermost text, byte string or list, at the number the build gave its
    /// limit name. `None` for a return of no length, and for none.
    pub fn returns_max_size(&self) -> Option<u32> {
        self.return_bound().map(|bound| bound.max)
    }

    /// The name a build gives the return's bound another number by
    /// (`[name=N]`, docs/adr/0050), if it names one.
    pub fn returns_limit(&self) -> Option<&str> {
        self.return_bound()?.limit.as_deref()
    }

    fn return_bound(&self) -> Option<&crate::forge::value_type::Bound> {
        self.return_type.as_ref()?.stated_outer_bound()
    }
}

/// Type carried by an `<sce:const>` declaration. Scalar form is the
/// only shape produced by hand-authored algorithm bodies (RFC §synth-5-A);
/// the array form is reserved for `sce:compute-at="build"` consts
/// whose body is an `<sce:fold>` block (RFC §synth-5-F build-time const-fold).
/// Keeping array out of [`SceType`] keeps the parameter / var / field
/// surfaces scalar-only, which is the v1 contract everywhere else.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum AlgorithmConstType {
    /// Scalar form (any `SceType`). Emitted as a language-native const.
    Scalar(SceType),
    /// Array form `array<T, N>` — emitted as a language-native static
    /// array literal via §synth-5-F const-fold. Length is the fixed
    /// element count; element type is one of the scalar `SceType`s.
    Array { elem: SceType, len: u32 },
    /// A decimal `decimal(P, S)` (docs/adr/0162, D6), written as a slot of one is:
    /// `{"decimal": {"precision": P, "scale": S}}`. Emitted as a constant of the
    /// type its runtime gives a decimal.
    Decimal {
        decimal: crate::forge::value_type::DecimalType,
    },
}

impl AlgorithmConstType {
    /// The type as the `type=` attribute spells it, an array's element by its long
    /// name.
    pub fn as_attr(&self) -> String {
        match self {
            Self::Scalar(ty) => ty.as_attr(),
            Self::Array { elem, len } => format!("array<{}, {len}>", elem.as_attr()),
            Self::Decimal { decimal } => decimal.to_string(),
        }
    }

    /// Parse the textual `type=` attribute of `<sce:const>`. Accepts
    /// any scalar [`SceType`] keyword, a `decimal(P, S)` (docs/adr/0162, D6), and the
    /// `array<<elem>, <len>>` form (e.g. `array<u16, 256>`,
    /// `array<uint16, 256>`). `<elem>` accepts both Rust-style
    /// (`u8`..`u64`, `i8`..`i64`, `f32`/`f64`) and SCXML-style
    /// (`uint8`..`uint64`, `int8`..`int64`, `float32`/`float64`)
    /// spellings; the alias map mirrors RFC §synth-5-F's example which uses
    /// `array<u16, 256>` while the rest of the schema uses the
    /// long-form spelling. Returns `None` on any other input — caller
    /// raises a `ValidationError::AttributeRuleViolated` whose rule names
    /// both forms (the array form is a pattern, so no list of values can
    /// stand in for it).
    pub fn from_attr(s: &str) -> Option<Self> {
        let s = s.trim();
        if let Some(rest) = s.strip_prefix("array<").and_then(|t| t.strip_suffix('>')) {
            let (elem_str, len_str) = rest.split_once(',')?;
            let elem = parse_scetype_with_aliases(elem_str.trim())?;
            let len: u32 = len_str.trim().parse().ok()?;
            return Some(Self::Array { elem, len });
        }
        if let Some(AlgorithmValueType::Decimal(decimal)) =
            AlgorithmValueType::algorithm_from_attr(s)
        {
            return Some(Self::Decimal { decimal });
        }
        SceType::from_attr(s).map(Self::Scalar)
    }
}

/// Recognises both SCXML-style (`uint16`) and Rust-style (`u16`)
/// scalar type spellings. RFC §synth-5-F's worked example uses the short
/// form (`array<u16, 256>`) while the rest of the IR speaks the long
/// form — accepting both keeps authoring fluent without forking the
/// canonical `SceType` enum.
fn parse_scetype_with_aliases(s: &str) -> Option<SceType> {
    if let Some(t) = SceType::from_attr(s) {
        return Some(t);
    }
    Some(match s {
        "u8" => SceType::Uint8,
        "u16" => SceType::Uint16,
        "u32" => SceType::Uint32,
        "u64" => SceType::Uint64,
        "i8" => SceType::Int8,
        "i16" => SceType::Int16,
        "i32" => SceType::Int32,
        "i64" => SceType::Int64,
        "f32" => SceType::Float32,
        "f64" => SceType::Float64,
        _ => return None,
    })
}

/// Body of an `<sce:fold>` element — RFC §synth-5-F build-time evaluation.
///
/// Iterates `iter_var` over `[range_start, range_end)`, executing
/// `body` against a fresh local scope per iteration and emitting
/// `yield_expr` (typed at `elem_type`) as one element of the produced
/// array.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FoldBody {
    /// Inclusive lower bound of the integer range driving the fold.
    pub range_start: u32,
    /// Exclusive upper bound of the integer range driving the fold.
    pub range_end: u32,
    /// Loop-variable name visible inside the fold body.
    pub iter_var: String,
    /// Element type — must match the array shape's `elem` and the
    /// static type of `yield_expr` (validated by the
    /// `algorithm/const-yield-type-mismatch` diagnostic).
    pub elem_type: SceType,
    /// Statements executed per iteration before `yield_expr`. Re-uses
    /// the algorithm-body statement vocabulary (Var / Assign / If /
    /// While / Foreach). `Return` and `Call` are forbidden inside a
    /// fold body (the host interpreter rejects them with
    /// `algorithm/const-not-foldable`).
    pub body: Vec<AlgorithmStmt>,
    /// Per-iteration yielded expression — its evaluated value at
    /// `elem_type` becomes the next array element.
    pub yield_expr: String,
    /// The `<sce:yield expr>` attribute as written and where. Skipped from
    /// serialization, as every position on this model is.
    #[serde(skip)]
    pub yield_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// Build-time const inside an algorithm body. RFC §synth-5-A v1 admits the
/// scalar literal form (`<sce:const name=... type=... init="..."/>`).
/// The `<sce:const sce:compute-at="build">` form with an `<sce:fold>`
/// body resolves through RFC §synth-5-F build-time const-fold; the parser +
/// model own the IR shape, and the host interpreter plus per-language
/// emit lower it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmConst {
    pub name: String,
    #[serde(rename = "type")]
    pub sce_type: AlgorithmConstType,
    /// Literal init expression for scalar consts. Lowered at codegen
    /// time via the typed expression pipeline (`forge::expr`). `None`
    /// when the const carries a `<sce:fold>` body instead — the
    /// parser enforces "exactly one of `init` / `fold`".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init: Option<String>,
    /// The `init` attribute as written and where. Skipped from
    /// serialization, as every position on this model is.
    #[serde(skip)]
    pub init_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `<sce:fold>` body for `sce:compute-at="build"` consts. `None`
    /// for scalar consts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fold: Option<FoldBody>,
    /// `sce:compute-at="build"` flag (§synth-5-F hook). Required to be
    /// `true` when [`AlgorithmConst::fold`] is `Some`, and required
    /// to be `false` otherwise. The parser enforces this invariant.
    #[serde(default, skip_serializing_if = "is_false")]
    pub compute_at_build: bool,
    /// 1-based source line of the `<sce:const>` element, so a fold that
    /// fails at code generation names the row it came from. Skipped from
    /// serialization so the AST wire stays byte-stable, the way every
    /// other `line` on this model is.
    #[serde(skip)]
    pub line: Option<u32>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// One statement in an algorithm body. Lowered to language-idiomatic
/// constructs by each backend (RFC §synth-5-J-5 emitter table).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "stmt", rename_all = "snake_case")]
pub enum AlgorithmStmt {
    /// `<sce:var name=... type=... init=.../>` — local mutable binding. A
    /// buffer local (`bytes[N]`, `list<T>[N]`) that `<sce:append>`
    /// ([`AlgorithmStmt::Append`]) fills (SCE byte-buffer-build, SCE_FORGE.md
    /// §4.12), and a text, state their bound in `sce_type`
    /// (docs/adr/0086, section 1.2), the legacy `capacity=` read as that
    /// bracket ([`crate::forge::value_type::WrittenType::stated_outer_bound`]).
    ///
    /// `init` is the other half of the same split, the other way round: a
    /// scalar local starts at its initializer, so the parser requires one,
    /// and a bytes buffer starts empty, so the parser refuses one — absent
    /// on a bytes buffer, present on every other local. A text local takes
    /// either: with an `init` it is a value, and without one it is a text
    /// buffer, empty and filled by `<sce:append>` (docs/adr/0184, D3;
    /// [`is_text_buffer`]).
    Var {
        name: String,
        /// The `name` attribute as written and where — what a refusal that
        /// names the local is placed at. Every `*_spelling` on a statement
        /// is the same: the attribute a refusal of it names, as written, so
        /// the refusal lands on the row and column of the token rather than
        /// on the row its element starts on. Skipped from serialization, as
        /// every position on this model is.
        #[serde(skip)]
        name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(rename = "type")]
        sce_type: AlgorithmValueType,
        /// The `type` attribute as written: what a refusal of the bound the
        /// type states is placed at, where no legacy `capacity` states it.
        #[serde(skip)]
        type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        // ⚠ This was an empty string for "no initializer", which gave the
        // absence and a value one type: every reader had to know to branch
        // on `sce_type` first, and one that did not read `""` as an
        // expression and refused a valid document on every backend
        // (measured 2026-09-22, `algorithm_cobs_encode`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        init: Option<String>,
        #[serde(skip)]
        init_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        /// The legacy `capacity` attribute as written, where one states the
        /// local's bound: what a refusal of that bound is placed at.
        #[serde(skip)]
        capacity_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:var name=... type="record:<alias>">` with one
    /// `<sce:set name=... expr=.../>` per field of the schema — a record
    /// local, built whole (SCE_FORGE.md §4.12). Every field is given, none
    /// twice, and none the schema does not declare; those rules need the
    /// schema and are judged where the import is resolved. Afterwards a field
    /// is updated with `<sce:assign target="r.field">`.
    ///
    /// A variant of its own rather than a `Var` with a field list: a record
    /// local takes no `init` and no `capacity`, and every reader of `Var`
    /// would otherwise have to know to look for a third shape.
    RecordVar {
        name: String,
        #[serde(skip)]
        name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        /// The import alias of the event-schema the record is typed by.
        #[serde(rename = "record")]
        alias: String,
        #[serde(skip)]
        type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        fields: Vec<RecordFieldInit>,
    },
    /// `<sce:var name=... type="record:<alias>" init="f(...)"/>` — a record
    /// local received whole from a call of an imported algorithm that
    /// returns a record of the same schema (SCE_FORGE.md §4.12). The one
    /// place a record-returning call stands; its fields are updated
    /// afterwards like a built record's. Or, `init="xs[i]"`, copied whole
    /// from the element of a list of its record at an index, in a body that
    /// declares `may-fail` (`crate::forge::expr::judge_record_element_copy`):
    /// the one place such an element stands whole.
    ///
    /// A variant of its own, not an `init` on [`Self::RecordVar`]: every
    /// reader of a record local's fields would otherwise walk an empty field
    /// list here and say nothing about the value it was given.
    RecordFromCall {
        name: String,
        #[serde(skip)]
        name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(rename = "record")]
        alias: String,
        #[serde(skip)]
        type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        init: String,
        #[serde(skip)]
        init_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:var name=... type="union:<alias>">` with one `<sce:set>` that
    /// names the tag with a variant of its enum and one per field of that
    /// case's record — a union local, built whole (docs/adr/0092, section 6.1
    /// item 5). Which case the tag names, and whether the other fields are
    /// exactly that case's, need the union and are judged where the import is
    /// resolved.
    ///
    /// A variant of its own rather than a `RecordVar`: a union names a union
    /// document, not an event-schema, and its fields depend on its tag.
    UnionVar {
        name: String,
        #[serde(skip)]
        name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        /// The import alias of the union the local is a value of.
        #[serde(rename = "union")]
        alias: String,
        #[serde(skip)]
        type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        fields: Vec<RecordFieldInit>,
    },
    /// `<sce:var name=... type="union:<alias>" init="xs[i]"/>` — a union local
    /// copied whole from the element of a list of its union at an index
    /// (docs/adr/0099, section 5.2 and "Still open" item 2): the element is read
    /// by the backend's checked read, so an index outside the list fails
    /// `out-of-range` and declares nothing, and the local is the subject a test
    /// of its tag narrows, which the element itself is not.
    ///
    /// A variant of its own, not an `init` on [`Self::UnionVar`], as
    /// [`Self::RecordFromCall`] is beside [`Self::RecordVar`]: every reader of a
    /// built union's `<sce:set>`s would otherwise walk an empty list here.
    UnionCopied {
        name: String,
        #[serde(skip)]
        name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(rename = "union")]
        alias: String,
        #[serde(skip)]
        type_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        init: String,
        #[serde(skip)]
        init_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:assign target="lvalue" expr="..."/>` — mutates an existing
    /// l-value. SCE's `validate_lvalue_shape` accepts an identifier or a
    /// one-level member access only; a computed index (`buf[i]`) is rejected
    /// because it is not a statically-known storage location. Byte buffers are
    /// built forward-only via `<sce:append>` ([`AlgorithmStmt::Append`]), never
    /// index writes. Stored as a raw string and validated by the parser.
    Assign {
        target: String,
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        expr: String,
        #[serde(skip)]
        expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:append target="buf" expr="..."/>` — append to a `bytes` local
    /// buffer (SCE byte-buffer-build, SCE_FORGE.md §4.12). `target` is the
    /// identifier of a `type="bytes"` local; `expr` lowers by its static type:
    /// a `uint8` appends one byte, a `bytes` value extends the buffer. The
    /// append is bounds-checked against the buffer's declared `capacity`;
    /// overflow surfaces fallibly (the codec's `CapacityExceeded` model),
    /// never silent truncation. This is the only buffer-mutation statement —
    /// index writes are deliberately excluded (see `Assign`).
    Append {
        target: String,
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        expr: String,
        #[serde(skip)]
        expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:if cond="..."> ... <sce:else>...</sce:else></sce:if>`.
    If {
        cond: String,
        #[serde(skip)]
        cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        then_body: Vec<AlgorithmStmt>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        else_body: Option<Vec<AlgorithmStmt>>,
        /// Where the `<sce:else>` stands, at which a refusal of what it holds
        /// is placed. Not part of the IR.
        #[serde(skip)]
        else_location: Option<crate::forge::error::SourceLocation>,
    },
    /// `<sce:while cond="..." max-iter="N">...</sce:while>`: a loop of at
    /// most `max_iter` passes (docs/adr/0169, D2). The bound is a number, a
    /// term of named limits and numbers (docs/adr/0118, D2; docs/adr/0050), or
    /// in a generic an expression of its bound parameters (docs/adr/0192, D1),
    /// which each instance writes as its number (D4). Every loop states one: a
    /// loop that states none is refused where it is read
    /// (`algorithm/while-unbounded`).
    While {
        cond: String,
        #[serde(skip)]
        cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        body: Vec<AlgorithmStmt>,
        max_iter: crate::forge::iteration_bound::IterationBound,
    },
    /// `<sce:foreach item="b" in="data">...</sce:foreach>` — iterate
    /// over a collection. Lowers to a counted byte-loop on `bytes`-typed
    /// sources. Over a map, `item` is each value and `key` each key, in the
    /// order the keys were first put; over a set, `item` is each key and no
    /// `key` is bound (docs/adr/0108, D5).
    Foreach {
        item: String,
        source: String,
        /// The `in` attribute `source` was read from.
        #[serde(skip)]
        source_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        /// `key`: the name each entry's key of a map is bound to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(skip)]
        key_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        body: Vec<AlgorithmStmt>,
    },
    /// `<sce:put target="m" key="k" expr="v" outcome="o"/>` — set the value
    /// at `key` of the map local or `inout` map parameter `target`, putting
    /// the key last where it is absent; on a set, `expr` is absent
    /// (docs/adr/0108, D3 and D5). `outcome` names a local of the standard
    /// enum `sce:std/collection/put_outcome.scxml` the put writes what it did
    /// to, `full` among it, which leaves the map as it was; a put with no
    /// `outcome` fails on a full map, so an algorithm that does not declare
    /// `may-fail` names one on every put (D6 item 2).
    Put {
        target: String,
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        key: String,
        #[serde(skip)]
        key_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expr: Option<String>,
        #[serde(skip)]
        expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<String>,
        #[serde(skip)]
        outcome_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:remove target="m" key="k" outcome="o"/>` — remove the entry at
    /// `key` of the map local or `inout` map parameter `target`
    /// (docs/adr/0108, D3); `outcome` names a local of the standard enum
    /// `sce:std/collection/remove_outcome.scxml`. A remove of an absent key
    /// with no `outcome` does nothing.
    Remove {
        target: String,
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        key: String,
        #[serde(skip)]
        key_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<String>,
        #[serde(skip)]
        outcome_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:clear target="m"/>` — empty the map local or `inout` map
    /// parameter `target` (docs/adr/0108, D3).
    Clear {
        target: String,
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:return expr=".../>"` — terminate body with an optional
    /// expression. Required at the body terminus when the signature
    /// declares a non-void `return_type`.
    Return {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expr: Option<String>,
        #[serde(skip)]
        expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:call target="other_algo" args="a, b"/>` — invoke another
    /// algorithm kind imported via `<sce:import>`. v1 forbids
    /// recursion; the dedicated `algorithm/call-cycle` diagnostic is
    /// not implemented until a consumer needs it.
    Call {
        target: String,
        // ⚠ The call carried its own ROW until 2026-09-23, and every refusal
        // of it was placed there — the row the start tag begins on, one row
        // above a target written on the tag's second row. Each refusal now
        // names a piece of `target` or the whole of `args` and is placed at
        // that. (A `//` comment, not `///`: the variant's doc is the public
        // AST schema's description.)
        #[serde(skip)]
        target_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
        args: Vec<CallArg>,
        #[serde(skip)]
        args_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:require cond="..."/>` — a precondition of a `may-fail`
    /// algorithm (SCE_FORGE.md §3.4.1): the body goes on only where `cond`
    /// holds and fails `precondition` where it does not, so an input outside
    /// the algorithm's domain is refused rather than answered. Every
    /// statement after it is judged knowing `cond`.
    Require {
        cond: String,
        #[serde(skip)]
        cond_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
    /// `<sce:graph id nodes edges tail head [weight] [symmetric]/>` at the top
    /// of the body (docs/adr/0165, amendment of 2026-12-22): a name for the
    /// relation the build reads off two of the algorithm's map or set
    /// parameters or locals, as a statechart's graph is. It holds no value:
    /// each statement after it that names it reads its two tables where the
    /// statement runs.
    Graph(crate::model::GraphDecl),
    /// `<sce:reach>`, `<sce:breadth-first>`, `<sce:shortest-paths>`,
    /// `<sce:topological-order>` or `<sce:prune>` over a graph the body
    /// declares before it (docs/adr/0165, D3, amendment of 2026-12-22): the
    /// search of the library a statechart's statement runs, each result
    /// written whole to a local of the body.
    GraphSearch(GraphSearchStmt),
    /// A static statement of a generic over a `product` record
    /// (docs/adr/0209): `<sce:fields>`, `<sce:shape>`, `<sce:build>` or
    /// `<sce:give>`. An instance writes each as the statements its record
    /// makes, so a written document holds none and no lane meets one.
    Static(StaticStmt),
}

/// A statement over a graph an algorithm's body holds
/// ([`AlgorithmStmt::GraphSearch`]): which of the five it is and what it
/// names, as a statechart's statement names it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct GraphSearchStmt {
    /// Which statement it is, by its element's local name.
    pub search: crate::forge::graph::Search,
    /// The graph it reads, its roots and each result it names.
    pub statement: crate::model::GraphStatement,
    /// The element's attributes as written and where, for a refusal placed on
    /// one of them. Not part of the IR.
    #[serde(skip)]
    pub spellings: crate::attribute_spelling::AttributeSpellings,
    /// The element's position, where a refusal of an attribute it does not
    /// write is placed. Not part of the IR.
    #[serde(skip)]
    pub source_location: Option<crate::forge::error::SourceLocation>,
}

impl GraphSearchStmt {
    /// Each place the statement writes, as written: the local of each result
    /// it names, and for a `<sce:prune>` each table of its graph
    /// ([`crate::model::GraphStatement::pruned`]).
    pub fn written(&self) -> impl Iterator<Item = &str> {
        self.statement
            .results
            .iter()
            .map(|result| result.variable.trim())
            .chain(self.statement.pruned.iter().map(|table| table.trim()))
    }
}

impl AlgorithmStmt {
    /// Where the statement is written, as far as the model holds it: at an
    /// attribute its element cannot do without, and at a search over a graph at
    /// the element. None for a statement no document wrote, for a static one,
    /// which no lane meets, and for a `<sce:return>` of no value.
    pub fn written_at(&self) -> Option<SourceLocation> {
        let attribute = match self {
            AlgorithmStmt::Var { name_spelling, .. }
            | AlgorithmStmt::RecordVar { name_spelling, .. }
            | AlgorithmStmt::RecordFromCall { name_spelling, .. }
            | AlgorithmStmt::UnionVar { name_spelling, .. }
            | AlgorithmStmt::UnionCopied { name_spelling, .. } => name_spelling,
            AlgorithmStmt::Assign {
                target_spelling, ..
            }
            | AlgorithmStmt::Append {
                target_spelling, ..
            }
            | AlgorithmStmt::Put {
                target_spelling, ..
            }
            | AlgorithmStmt::Remove {
                target_spelling, ..
            }
            | AlgorithmStmt::Clear {
                target_spelling, ..
            }
            | AlgorithmStmt::Call {
                target_spelling, ..
            } => target_spelling,
            AlgorithmStmt::If { cond_spelling, .. }
            | AlgorithmStmt::While { cond_spelling, .. }
            | AlgorithmStmt::Require { cond_spelling, .. } => cond_spelling,
            AlgorithmStmt::Foreach {
                source_spelling, ..
            } => source_spelling,
            AlgorithmStmt::Return { expr_spelling, .. } => expr_spelling,
            AlgorithmStmt::Graph(graph) => return graph.source_location.clone(),
            AlgorithmStmt::GraphSearch(search) => return search.source_location.clone(),
            AlgorithmStmt::Static(_) => return None,
        };
        let attribute = attribute.as_ref()?;
        Some(SourceLocation {
            // The compile boundary names the file.
            file: String::new(),
            line: Some(attribute.row()),
            col: Some(attribute.col()),
        })
    }

    /// The statement lists this statement holds, in document order, each with
    /// where the element stands whose content it is, when that is one within the
    /// statement's own: a `<sce:else>`.
    fn bodies(&self) -> Vec<(&[AlgorithmStmt], Option<&SourceLocation>)> {
        let own = |body| (body, None);
        match self {
            AlgorithmStmt::If {
                then_body,
                else_body,
                else_location,
                ..
            } => std::iter::once(own(then_body.as_slice()))
                .chain(
                    else_body
                        .iter()
                        .map(|body| (body.as_slice(), else_location.as_ref())),
                )
                .collect(),
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                vec![own(body.as_slice())]
            }
            AlgorithmStmt::Static(_) => self.static_bodies().into_iter().map(own).collect(),
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            | AlgorithmStmt::Graph(_)
            | AlgorithmStmt::GraphSearch(_) => Vec::new(),
        }
    }

    /// [`AlgorithmModel::too_deep_at`] where the statement at `at` is one of
    /// `statements`, which the element at `within` holds, or one within them.
    fn too_deep_at(
        statements: &[AlgorithmStmt],
        at: &SourceLocation,
        within: Option<&SourceLocation>,
    ) -> Option<SourceLocation> {
        statements.iter().find_map(|statement| {
            let own = statement.written_at();
            let mut bodies = statement.bodies().into_iter();
            if own.as_ref() == Some(at) {
                let holds = bodies.any(|(body, _)| !body.is_empty());
                let within = within.filter(|_| !holds);
                return Some(within.unwrap_or(at).clone());
            }
            bodies.find_map(|(body, holder)| {
                AlgorithmStmt::too_deep_at(body, at, holder.or(own.as_ref()))
            })
        })
    }

    /// The statement lists a static statement holds: the body of a walk or of
    /// a build, and the statements of each arm of a shape. None for any other
    /// statement, a `<sce:give>` among them.
    pub fn static_bodies(&self) -> Vec<&[AlgorithmStmt]> {
        match self {
            AlgorithmStmt::Static(
                StaticStmt::Fields { body, .. } | StaticStmt::Build { body, .. },
            ) => vec![body.as_slice()],
            AlgorithmStmt::Static(StaticStmt::Shape { arms, .. }) => {
                arms.iter().map(|arm| arm.body.as_slice()).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Why a reader of a written document meets no static statement: what a
/// lowering that is handed one says (docs/adr/0209, D2 and D10).
pub const NO_LANE_MEETS_A_STATIC_STATEMENT: &str =
    "a static statement (<sce:fields>, <sce:shape>, <sce:build>, <sce:give>) stands only in a \
     generic, which generates nothing of its own; an instance holds the statements its record \
     makes in its place (docs/adr/0209, D2)";

/// A statement an instance decides (docs/adr/0209, D2): it reads the fields of
/// the record a `product` type parameter is given, which only an instance
/// knows.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "static", rename_all = "snake_case")]
pub enum StaticStmt {
    /// `<sce:fields of item field-type>`: the body written once for each
    /// field of the record the parameter `of` holds, in the schema's order.
    /// `item` names the field's value and `field_type` its type, each read
    /// only by a `<sce:shape>` of the body and inside its arms.
    Fields {
        of: String,
        item: String,
        field_type: String,
        body: Vec<AlgorithmStmt>,
    },
    /// `<sce:shape of="$F">`: of its arms, the one whose pattern the field's
    /// type has. `of` is the field type's name, without its sigil.
    Shape { of: String, arms: Vec<ShapeArm> },
    /// `<sce:build name type="$R" field-type>`: a record local made by
    /// giving each field once, in the schema's order. The body is one
    /// `<sce:shape>` whose every arm holds one `<sce:give>`.
    Build {
        name: String,
        #[serde(rename = "type")]
        ty: AlgorithmValueType,
        field_type: String,
        body: Vec<AlgorithmStmt>,
    },
    /// `<sce:give expr>`: the value of the field an arm of a build's shape
    /// stands for.
    Give {
        expr: String,
        #[serde(skip)]
        expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    },
}

/// `<sce:when type>`, one arm of a `<sce:shape>` (docs/adr/0209, D3): the
/// pattern a field's type has, the variables the pattern is written over, the
/// imports an instance holds as its own at what the field makes of them, and
/// the statements the field is written as.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ShapeArm {
    #[serde(rename = "type")]
    pub pattern: AlgorithmValueType,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<crate::forge::type_param::TypeParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bounds: Vec<crate::forge::type_param::BoundParameter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<ForgeImport>,
    pub body: Vec<AlgorithmStmt>,
    #[serde(skip)]
    pub line: Option<u32>,
}

/// One argument of `<sce:call args>`, as the call's argument grammar
/// separates it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct CallArg {
    // ⚠ `expr` must stay the FIRST field: schemars 0.8 takes a transparent
    // struct's schema from its first field, and the public AST schema says
    // an argument is a string. `schema_drift` holds that.
    pub expr: String,
    /// Where the argument is written inside `args` — `None` for a model no
    /// document produced.
    #[serde(skip)]
    pub spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// One `<sce:set name=... expr=.../>` of a record local
/// ([`AlgorithmStmt::RecordVar`]): the schema field it gives and the
/// expression that gives it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RecordFieldInit {
    pub name: String,
    #[serde(skip)]
    pub name_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    pub expr: String,
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// A name an algorithm body introduces.
#[derive(Debug, Clone, Copy)]
pub enum AlgorithmBinding<'a> {
    /// `<sce:var name type init>` — a typed local.
    Local {
        name: &'a str,
        sce_type: &'a AlgorithmValueType,
    },
    /// `<sce:foreach item in>` — the loop variable, typed by what `source`
    /// names: a byte of a `bytes` value, an element of a `list<T>` value, or
    /// an element of a bounded collection. Which one is a question about the
    /// signature and the imports, so the model carries the name and the
    /// generator answers it.
    ForeachItem { name: &'a str, source: &'a str },
    /// `<sce:foreach key in>` over a map — the name each entry's key is
    /// bound to, typed by the key of the map `source` names (docs/adr/0108,
    /// D5).
    ForeachKey { name: &'a str, source: &'a str },
    /// `<sce:var name type="record:<alias>">` — a record local, typed by the
    /// imported event-schema `alias` names.
    RecordLocal { name: &'a str, alias: &'a str },
    /// `<sce:var name type="union:<alias>">` — a union local, typed by the
    /// imported union `alias` names (docs/adr/0092, section 6.1 item 5).
    UnionLocal { name: &'a str, alias: &'a str },
}

impl<'a> AlgorithmBinding<'a> {
    /// The introduced name, borrowed for as long as the model lives.
    pub fn name(self) -> &'a str {
        match self {
            AlgorithmBinding::Local { name, .. }
            | AlgorithmBinding::ForeachItem { name, .. }
            | AlgorithmBinding::ForeachKey { name, .. }
            | AlgorithmBinding::RecordLocal { name, .. }
            | AlgorithmBinding::UnionLocal { name, .. } => name,
        }
    }
}

/// Whether the algorithm whose signature is `signature` and whose body is
/// `body` holds a value a chain of tests may take apart variant by variant, so
/// that its body may end where no variant is left (docs/adr/0092, section 6.1
/// item 4, and its amendment of 2026-12-14): a parameter or a local whose type
/// names an enum, a union, whose tag is a value of one, or a record, whose
/// field may be one, a member of an inductive document among them. Which value a test leaves no variant of is known only
/// where the imports resolve ([`crate::forge::algorithm_end::check_algorithm`]);
/// one answer for the parser, which leaves the end of such a body to that
/// judge. A loop's item is no such value here: a test of it holds inside the
/// loop's body, and a path that skips the loop reaches what follows.
pub fn algorithm_holds_cases(signature: &AlgorithmSignature, body: &[AlgorithmStmt]) -> bool {
    let cased = |ty: &AlgorithmValueType| {
        !ty.enum_aliases().is_empty()
            || !ty.union_aliases().is_empty()
            || !ty.record_aliases().is_empty()
            || !ty.member_uses().is_empty()
    };
    let mut bindings = Vec::new();
    collect_algorithm_bindings(body, &mut bindings);
    signature.params.iter().any(|p| cased(&p.sce_type))
        || bindings.into_iter().any(|binding| match binding {
            AlgorithmBinding::Local { sce_type, .. } => cased(sce_type),
            AlgorithmBinding::RecordLocal { .. } | AlgorithmBinding::UnionLocal { .. } => true,
            AlgorithmBinding::ForeachItem { .. } | AlgorithmBinding::ForeachKey { .. } => false,
        })
}

/// Each parameter, local and loop item of `union:<alias>` of the algorithm
/// whose signature is `signature` and whose body is `body`, by name, with the
/// alias of its union, parameters first and then locals and loop items in
/// source order (docs/adr/0092, Landing order step 5). A loop item over a
/// `list<union:<alias>>` parameter or local is a value of that union, the
/// subject a test of its tag narrows as a parameter's (docs/adr/0099, section
/// 5.2). One answer for the parser, which leaves a body that holds one to the
/// judge of its returns, and for every reader that types or lowers one.
pub fn algorithm_unions<'a>(
    signature: &'a AlgorithmSignature,
    body: &'a [AlgorithmStmt],
) -> Vec<(&'a str, &'a str)> {
    let mut bindings = Vec::new();
    collect_algorithm_bindings(body, &mut bindings);
    let listed = algorithm_union_lists(signature, body);
    signature
        .params
        .iter()
        .filter_map(|p| {
            p.sce_type
                .union_alias()
                .map(|alias| (p.name.as_str(), alias))
        })
        .chain(bindings.into_iter().filter_map(|binding| {
            match binding {
                AlgorithmBinding::UnionLocal { name, alias } => Some((name, alias)),
                AlgorithmBinding::ForeachItem { name, source } => listed
                    .iter()
                    .find(|(list, _)| *list == source.trim())
                    .map(|&(_, alias)| (name, alias)),
                AlgorithmBinding::Local { .. }
                | AlgorithmBinding::ForeachKey { .. }
                | AlgorithmBinding::RecordLocal { .. } => None,
            }
        }))
        .collect()
}

/// The alias of the union each `list<union:<alias>>` parameter and local of
/// the algorithm whose signature is `signature` and whose body is `body` holds
/// values of, by the list's name (docs/adr/0099, "Still open" item 2): what a
/// union local copied from an element of one is held to, and what a backend
/// names the element's type by.
pub fn algorithm_union_lists<'a>(
    signature: &'a AlgorithmSignature,
    body: &'a [AlgorithmStmt],
) -> Vec<(&'a str, &'a str)> {
    let mut bindings = Vec::new();
    collect_algorithm_bindings(body, &mut bindings);
    signature
        .params
        .iter()
        .map(|p| (p.name.as_str(), &p.sce_type))
        .chain(bindings.into_iter().filter_map(|binding| match binding {
            AlgorithmBinding::Local { name, sce_type } => Some((name, sce_type)),
            AlgorithmBinding::ForeachItem { .. }
            | AlgorithmBinding::ForeachKey { .. }
            | AlgorithmBinding::RecordLocal { .. }
            | AlgorithmBinding::UnionLocal { .. } => None,
        }))
        .filter_map(|(name, ty)| {
            ty.list_elem()
                .and_then(AlgorithmValueType::union_alias)
                .map(|alias| (name, alias))
        })
        .collect()
}

/// Every name `stmts` introduces, in source order, nested bodies included.
///
/// ⚠ ONE walk. The generator (building an algorithm's type context) and the
/// namespace check (refusing a name declared twice) both need exactly this
/// list, and a second copy of the traversal is how one of them would learn
/// about a new statement kind and the other would not. The match is
/// exhaustive on purpose: a statement added later must say whether it binds.
pub(crate) fn collect_algorithm_bindings<'a>(
    stmts: &'a [AlgorithmStmt],
    out: &mut Vec<AlgorithmBinding<'a>>,
) {
    for s in stmts {
        match s {
            AlgorithmStmt::Var { name, sce_type, .. } => {
                out.push(AlgorithmBinding::Local { name, sce_type });
            }
            AlgorithmStmt::RecordVar { name, alias, .. }
            | AlgorithmStmt::RecordFromCall { name, alias, .. } => {
                out.push(AlgorithmBinding::RecordLocal { name, alias });
            }
            AlgorithmStmt::UnionVar { name, alias, .. }
            | AlgorithmStmt::UnionCopied { name, alias, .. } => {
                out.push(AlgorithmBinding::UnionLocal { name, alias });
            }
            AlgorithmStmt::Foreach {
                item,
                source,
                key,
                body,
                ..
            } => {
                out.push(AlgorithmBinding::ForeachItem { name: item, source });
                if let Some(key) = key {
                    out.push(AlgorithmBinding::ForeachKey { name: key, source });
                }
                collect_algorithm_bindings(body, out);
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_algorithm_bindings(then_body, out);
                if let Some(eb) = else_body {
                    collect_algorithm_bindings(eb, out);
                }
            }
            AlgorithmStmt::While { body, .. } => collect_algorithm_bindings(body, out),
            // `<sce:append>` mutates an existing buffer, and a map's
            // statements an existing map; `<sce:assign>`, `<sce:return>`,
            // `<sce:call>` and `<sce:require>` bind nothing.
            AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. } => {}
            // docs/adr/0209, D5: the names a static statement holds are its
            // forms', each arm a scope of its own, and an instance holds the
            // statements in its place.
            AlgorithmStmt::Static(_) => {}
            // A graph's id names no value, and the names its expressions read
            // an entry by are bound only there (docs/adr/0165, D1); a
            // statement over one writes locals declared before it.
            AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => {}
        }
    }
}

/// Algorithm document — pure synchronous function (RFC §synth-5-A).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct AlgorithmModel {
    pub name: String,
    pub signature: AlgorithmSignature,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consts: Vec<AlgorithmConst>,
    pub body: Vec<AlgorithmStmt>,
    /// RFC §synth-5-B "Test vector": inline `<sce:test-vector hex value/>`
    /// reference oracles. Each entry generates a per-backend round-trip
    /// test that runs the algorithm on `hex` and asserts the return
    /// value equals `value`. This shape covers the algorithm kind with
    /// scalar return; codec documents carry their own multi-field
    /// `<sce:test-vector>` form (see [`CodecTestVector`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub test_vectors: Vec<TestVector>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="algorithm">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// Every import an arm of a `<sce:shape>` holds, at any depth of `stmts`, in
/// the order the arms are written (docs/adr/0209, D3).
fn collect_arm_imports<'a>(stmts: &'a [AlgorithmStmt], out: &mut Vec<&'a ForgeImport>) {
    for stmt in stmts {
        match stmt {
            AlgorithmStmt::Static(StaticStmt::Shape { arms, .. }) => {
                for arm in arms {
                    out.extend(&arm.imports);
                    collect_arm_imports(&arm.body, out);
                }
            }
            AlgorithmStmt::Static(
                StaticStmt::Fields { body, .. } | StaticStmt::Build { body, .. },
            )
            | AlgorithmStmt::While { body, .. }
            | AlgorithmStmt::Foreach { body, .. } => collect_arm_imports(body, out),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_arm_imports(then_body, out);
                if let Some(else_body) = else_body {
                    collect_arm_imports(else_body, out);
                }
            }
            _ => {}
        }
    }
}

impl AlgorithmModel {
    /// Where a refusal of a body that goes too deep is placed, in every language:
    /// at the statement whose content no longer fits, as in the content of a
    /// statechart ([`crate::model::SCXMLModel::too_deep_at`]).
    ///
    /// `at` is where the statement stands whose code goes past what can be read.
    /// One that holds others is it itself, and one that holds none, a
    /// `<sce:assign>` say, is content of the statement it stands in, or of the
    /// `<sce:else>` it stands in.
    pub fn too_deep_at(&self, at: &SourceLocation) -> Option<SourceLocation> {
        AlgorithmStmt::too_deep_at(&self.body, at, None)
    }

    /// Every import an arm of a `<sce:shape>` of the body holds, in the
    /// order the arms are written (docs/adr/0209, D3): what a generic that
    /// holds a static statement imports beside its document's own imports.
    pub fn arm_imports(&self) -> Vec<&ForgeImport> {
        let mut out = Vec::new();
        collect_arm_imports(&self.body, &mut out);
        out
    }

    /// Every name the body introduces — `<sce:var>` locals and
    /// `<sce:foreach item>` loop variables — in source order.
    pub fn body_bindings(&self) -> Vec<AlgorithmBinding<'_>> {
        let mut out = Vec::new();
        collect_algorithm_bindings(&self.body, &mut out);
        out
    }

    /// The buffer local the algorithm returns, its output
    /// ([`output_buffer_of`]).
    pub fn output_buffer(&self) -> Option<&str> {
        output_buffer_of(&self.signature, &self.body)
    }

    /// Every working buffer the body declares (SCE_FORGE.md §4.12, v2): each
    /// buffer local but the output, by its name, once, in document order, and
    /// every buffer local of a body whose signature returns no buffer. C11
    /// holds them in a struct of their own its caller hands the call
    /// (docs/adr/0082, sections 7 and 8), which a body that declares none takes
    /// no parameter for; a conformance harness and a machine ask the same
    /// question to hand it.
    pub fn working_buffers(&self) -> Vec<&str> {
        let output = self.output_buffer();
        let mut buffers = Vec::new();
        let mut returned = Vec::new();
        collect_buffers_and_returns(&self.body, &mut buffers, &mut returned);
        let mut working: Vec<&str> = Vec::new();
        for (name, _) in buffers {
            if Some(name) != output && !working.contains(&name) {
                working.push(name);
            }
        }
        working
    }

    /// The alias of each algorithm whose list the body takes whole into a list
    /// local, `<sce:assign target="xs" expr="Tail(given)"/>` (SCE_FORGE.md §4.12,
    /// "Where a list crosses"), once each, in document order. A list local
    /// takes a value whole from a call alone, which the judge of the body holds
    /// it to. C11 holds the callee's destination, and the working lists the
    /// callee builds beside it, in the struct of the caller's own working lists
    /// (docs/adr/0082, section 7).
    pub fn lists_taken_whole(&self) -> Vec<&str> {
        let mut buffers = Vec::new();
        let mut returned = Vec::new();
        collect_buffers_and_returns(&self.body, &mut buffers, &mut returned);
        let lists: Vec<&str> = buffers
            .iter()
            .filter(|(_, ty)| ty.list_elem().is_some())
            .map(|(name, _)| *name)
            .collect();
        let mut callees = Vec::new();
        collect_lists_taken_whole(&self.body, &lists, &mut callees);
        callees
    }

    /// Whether the body itself holds storage a C11 caller hands it in a struct
    /// (docs/adr/0082, sections 7 and 8): its working lists
    /// ([`Self::working_buffers`]) and what each list it takes whole from a
    /// call is built in ([`Self::lists_taken_whole`]). The work of an algorithm
    /// it calls is held in that struct too, which this body alone cannot answer:
    /// [`crate::forge::static_imports::holds_work`] is the whole answer, which a
    /// caller, a conformance harness and a machine hand the struct by.
    pub fn holds_work(&self) -> bool {
        !self.working_buffers().is_empty() || !self.lists_taken_whole().is_empty()
    }

    /// Every text buffer the body declares, at any depth, in document order
    /// ([`is_text_buffer`], docs/adr/0184, D3): what a lane that builds no
    /// text in a buffer refuses the algorithm by, and what the body's scope
    /// types as a buffer and not as a text.
    pub fn text_buffers(&self) -> Vec<&str> {
        let mut buffers = Vec::new();
        let mut returned = Vec::new();
        collect_buffers_and_returns(&self.body, &mut buffers, &mut returned);
        buffers
            .into_iter()
            .filter(|(_, ty)| matches!(ty, AlgorithmValueType::Text { .. }))
            .map(|(name, _)| name)
            .collect()
    }

    /// Each parameter and local of `union:<alias>`, by name, with its union's
    /// alias ([`algorithm_unions`]).
    pub fn unions(&self) -> Vec<(&str, &str)> {
        algorithm_unions(&self.signature, &self.body)
    }

    /// Each `list<union:<alias>>` parameter and local, by name, with its
    /// union's alias ([`algorithm_union_lists`]).
    pub fn union_lists(&self) -> Vec<(&str, &str)> {
        algorithm_union_lists(&self.signature, &self.body)
    }

    /// The first map or set the algorithm holds, by the name of the parameter
    /// or local that holds it, or `"return"` for its return, with its type
    /// (docs/adr/0108, D5): what a backend that lowers no algorithm's map
    /// refuses it by. `None` for an algorithm that holds none.
    pub fn first_map(&self) -> Option<(&str, &AlgorithmValueType)> {
        self.first_held(|ty| ty.map_key().is_some())
    }

    /// The first parameter, local or return whose type holds a map or a set
    /// that names the comparison its keys are walked in (docs/adr/0207, D1),
    /// at any depth, named as [`Self::first_map`] names a map, with its type:
    /// what a lane that walks no algorithm's map in an order refuses it by
    /// ([`crate::forge::codegen_matrix::ALGORITHM_MAP_ORDER_BACKENDS`]). `None`
    /// for an algorithm that holds none.
    pub fn first_ordered_map(&self) -> Option<(&str, &AlgorithmValueType)> {
        self.first_held(|ty| ty.ordered_map().is_some())
    }

    /// The first parameter, local or return whose type holds a map or a set of
    /// the sorted lookup (docs/adr/0263, D1), at any depth, named as
    /// [`Self::first_map`] names a map, with its type: what a lane that keeps no
    /// such map in an algorithm refuses it by
    /// ([`crate::forge::codegen_matrix::ALGORITHM_MAP_LOOKUP_BACKENDS`]).
    /// `None` for an algorithm that holds none.
    pub fn first_sorted_map(&self) -> Option<(&str, &AlgorithmValueType)> {
        self.first_held(|ty| ty.sorted_map().is_some())
    }

    /// Each type the algorithm declares a value of, with the element that
    /// declares it: each parameter's, each local's and its return's, in that
    /// order. What a rule of a type is judged at, where the rule reads the
    /// algorithm's imports and so cannot be judged where the type is read
    /// ([`crate::forge::map_order::check_algorithm`]).
    pub fn declared_types(&self) -> Vec<(String, &AlgorithmValueType)> {
        let params = self
            .signature
            .params
            .iter()
            .map(|p| (format!("<sce:param name=\"{}\">", p.name), &p.sce_type));
        let locals = self
            .body_bindings()
            .into_iter()
            .filter_map(|binding| match binding {
                AlgorithmBinding::Local { name, sce_type } => {
                    Some((format!("<sce:var name=\"{name}\">"), sce_type))
                }
                AlgorithmBinding::ForeachItem { .. }
                | AlgorithmBinding::ForeachKey { .. }
                | AlgorithmBinding::RecordLocal { .. }
                | AlgorithmBinding::UnionLocal { .. } => None,
            });
        let returned = self
            .signature
            .return_type
            .iter()
            .map(|ty| ("<sce:return>".to_string(), ty));
        params.chain(locals).chain(returned).collect()
    }

    /// The first decimal the algorithm holds, at any depth of a parameter, a
    /// local or its return, named as [`Self::first_map`] names a map, with its
    /// type: what a lane that serves no decimal refuses it by (docs/adr/0162,
    /// D12). `None` for an algorithm that holds none.
    pub fn first_decimal(&self) -> Option<(&str, &AlgorithmValueType)> {
        self.first_held(|ty| ty.decimal_inside().is_some())
    }

    /// The first list of the values of an enum the algorithm holds, named as
    /// [`Self::first_map`] names a map, with its type: what a backend that
    /// lowers none refuses it by. `None` for an algorithm that holds none.
    pub fn first_enum_list(&self) -> Option<(&str, &AlgorithmValueType)> {
        self.first_held(|ty| ty.list_enum_alias().is_some())
    }

    /// The first type `sought` answers for among the algorithm's parameters,
    /// its locals and its return, in that order, by the name of the parameter
    /// or local, or `"return"` for the return.
    fn first_held(
        &self,
        sought: impl Fn(&AlgorithmValueType) -> bool,
    ) -> Option<(&str, &AlgorithmValueType)> {
        let params = self
            .signature
            .params
            .iter()
            .map(|p| (p.name.as_str(), &p.sce_type));
        let locals = self
            .body_bindings()
            .into_iter()
            .filter_map(|binding| match binding {
                AlgorithmBinding::Local { name, sce_type } => Some((name, sce_type)),
                AlgorithmBinding::ForeachItem { .. }
                | AlgorithmBinding::ForeachKey { .. }
                | AlgorithmBinding::RecordLocal { .. }
                | AlgorithmBinding::UnionLocal { .. } => None,
            });
        let returned = self.signature.return_type.iter().map(|ty| ("return", ty));
        params
            .chain(locals)
            .chain(returned)
            .find(|(_, ty)| sought(ty))
    }

    /// Whether a map the algorithm is lent or returns carries a seed its own
    /// maps' seeds are derived from (docs/adr/0108, D8): the seed of the
    /// caller's map, or of the destination it builds its map return in.
    pub fn holds_map_seed(&self) -> bool {
        self.signature
            .params
            .iter()
            .any(|p| p.sce_type.map_key().is_some())
            || self
                .signature
                .return_type
                .as_ref()
                .is_some_and(|ty| ty.map_key().is_some())
    }

    /// Whether the body builds a map or a set local, which is keyed under a
    /// seed of its own, as the copy a walk of it takes is (docs/adr/0108, D8).
    pub fn builds_map(&self) -> bool {
        self.body_bindings()
            .into_iter()
            .any(|binding| match binding {
                AlgorithmBinding::Local { sce_type, .. } => sce_type.map_key().is_some(),
                AlgorithmBinding::ForeachItem { .. }
                | AlgorithmBinding::ForeachKey { .. }
                | AlgorithmBinding::RecordLocal { .. }
                | AlgorithmBinding::UnionLocal { .. } => false,
            })
    }

    /// Whether the algorithm takes the seed its own maps are keyed under from
    /// its caller (docs/adr/0108, D8): nothing it is lent or returns carries
    /// one ([`Self::holds_map_seed`]), and it builds a map
    /// ([`Self::builds_map`]) or calls an algorithm that takes one, which
    /// `calls_one_that_takes` answers from its callees' own answers and is asked
    /// only where the rest does not decide. Over the algorithms a call reaches
    /// this is a fixed point, which
    /// [`crate::forge::static_imports::takes_map_seed`] reaches by answering
    /// each callee before its caller; a caller hands such an algorithm a seed
    /// derived from its own, and a machine one drawn from the seed its maps are
    /// started under, as a host hands a machine the seed of its maps on a lane
    /// with no entropy of its own.
    pub fn takes_map_seed(&self, calls_one_that_takes: impl FnOnce() -> bool) -> bool {
        !self.holds_map_seed() && (self.builds_map() || calls_one_that_takes())
    }

    /// The names each `<sce:return>` of the body, at any depth, is a whole call
    /// of, in the order they are first returned: the algorithms a lane that
    /// writes the value an algorithm returns where its caller's place stands
    /// hands that place on to (docs/adr/0175, D11). A name may be an import's
    /// alias or no callable at all; the caller asks of the ones it imports.
    pub fn returned_calls(&self) -> Vec<String> {
        fn walk(stmts: &[AlgorithmStmt], into: &mut Vec<String>) {
            for stmt in stmts {
                match stmt {
                    AlgorithmStmt::Return {
                        expr: Some(expr), ..
                    } => {
                        if let Some(callee) = crate::forge::expr::whole_call_callee(expr) {
                            if !into.contains(&callee) {
                                into.push(callee);
                            }
                        }
                    }
                    AlgorithmStmt::If {
                        then_body,
                        else_body,
                        ..
                    } => {
                        walk(then_body, into);
                        if let Some(else_body) = else_body {
                            walk(else_body, into);
                        }
                    }
                    AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                        walk(body, into);
                    }
                    AlgorithmStmt::Var { .. }
                    | AlgorithmStmt::RecordVar { .. }
                    | AlgorithmStmt::RecordFromCall { .. }
                    | AlgorithmStmt::UnionVar { .. }
                    | AlgorithmStmt::UnionCopied { .. }
                    | AlgorithmStmt::Assign { .. }
                    | AlgorithmStmt::Append { .. }
                    | AlgorithmStmt::Put { .. }
                    | AlgorithmStmt::Remove { .. }
                    | AlgorithmStmt::Clear { .. }
                    | AlgorithmStmt::Return { expr: None, .. }
                    | AlgorithmStmt::Call { .. }
                    | AlgorithmStmt::Require { .. }
                    | AlgorithmStmt::Graph(_)
                    | AlgorithmStmt::GraphSearch(_) => {}
                    AlgorithmStmt::Static(_) => {
                        for body in stmt.static_bodies() {
                            walk(body, into);
                        }
                    }
                }
            }
        }
        let mut calls = Vec::new();
        walk(&self.body, &mut calls);
        calls
    }

    /// Whether the algorithm holds a union anywhere: a parameter, a local, a
    /// list of them or its return (docs/adr/0092, Landing order step 5;
    /// docs/adr/0099, "Still open" item 2).
    pub fn holds_union(&self) -> bool {
        !self.unions().is_empty()
            || !self.union_lists().is_empty()
            || self
                .signature
                .return_type
                .as_ref()
                .is_some_and(|ty| !ty.union_aliases().is_empty())
    }
}

/// Whether a `<sce:var>` of `sce_type` that states `init`, or none, declares a
/// buffer the body fills by `<sce:append>` (SCE_FORGE.md §4.12): a byte string
/// or a list local, which takes no `init`, or a text buffer
/// ([`is_text_buffer`]).
pub fn is_buffer_local(sce_type: &AlgorithmValueType, init: Option<&str>) -> bool {
    sce_type.is_append_buffer() || is_text_buffer(sce_type, init)
}

/// Whether a `<sce:var>` of `sce_type` that states `init`, or none, is a text
/// buffer (docs/adr/0184, D3): a text local that states no `init`, which starts
/// empty and is filled only by `<sce:append>`, as a byte buffer is. A text local
/// with an `init` is a value. A local of `regexp[N]` is no buffer, whatever it
/// states: a text filled an append at a time is held to no check of a regular
/// expression, so one is a value, its `init` a regular expression
/// (docs/adr/0149, D3).
pub fn is_text_buffer(sce_type: &AlgorithmValueType, init: Option<&str>) -> bool {
    matches!(sce_type, AlgorithmValueType::Text { .. }) && init.is_none()
}

/// SCE byte-buffer-build (SCE_FORGE.md §4.12): the buffer local an algorithm
/// whose signature returns `bytes` or a `list<T>` returns, its output; every
/// other buffer local of the body is a working buffer of its own. It is the
/// buffer the first `<sce:return>` that names a buffer names, or, where no
/// return names one, the first buffer the body declares, which the rules that
/// relate the output to the signature then judge. `None` for an algorithm that
/// returns no buffer.
///
/// An algorithm that returns a text builds it in a text buffer when its body
/// declares one (docs/adr/0184, D3): the output is then chosen the same way
/// among its text buffers, and it is `None` for a body that declares none,
/// whose returns write their text whole. One that returns a `regexp[N]` builds it
/// in no buffer ([`is_text_buffer`]), so each of its returns writes it whole.
///
/// ⚠ One answer for the parser, which judges the output against the
/// signature, and every backend, which writes it into the caller's destination
/// on Rust and C11: two selections could pick two buffers.
pub fn output_buffer_of<'a>(
    signature: &AlgorithmSignature,
    body: &'a [AlgorithmStmt],
) -> Option<&'a str> {
    let returns_text = match signature.return_type.as_ref() {
        Some(ty) if ty.is_append_buffer() => false,
        Some(AlgorithmValueType::Text { .. }) => true,
        _ => return None,
    };
    let mut buffers = Vec::new();
    let mut returned = Vec::new();
    collect_buffers_and_returns(body, &mut buffers, &mut returned);
    let candidates: Vec<&str> = buffers
        .into_iter()
        .filter(|(_, ty)| !returns_text || matches!(ty, AlgorithmValueType::Text { .. }))
        .map(|(name, _)| name)
        .collect();
    returned
        .into_iter()
        .find(|name| candidates.contains(name))
        .or_else(|| candidates.first().copied())
}

/// The alias each `<sce:assign>` of `stmts` calls whose target is one of the
/// list locals `lists`, onto `into` once each, in document order, nested
/// bodies included ([`AlgorithmModel::lists_taken_whole`]).
fn collect_lists_taken_whole<'a>(
    stmts: &'a [AlgorithmStmt],
    lists: &[&str],
    into: &mut Vec<&'a str>,
) {
    for s in stmts {
        match s {
            AlgorithmStmt::Assign { target, expr, .. } if lists.contains(&target.trim()) => {
                if let Some(callee) = called_alias(expr) {
                    if !into.contains(&callee) {
                        into.push(callee);
                    }
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_lists_taken_whole(then_body, lists, into);
                if let Some(else_body) = else_body {
                    collect_lists_taken_whole(else_body, lists, into);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                collect_lists_taken_whole(body, lists, into);
            }
            _ => {}
        }
    }
}

/// The name `expr` calls when it is, whole, a call of a bare name,
/// `<name>(...)`, read by the parser every lane reads the call with
/// (`whole_list_call` in `crate::forge::generator`); `None` for any other
/// expression.
fn called_alias(expr: &str) -> Option<&str> {
    let written = expr.trim();
    let ast = crate::forge::expr::parse_to_ast(written).ok()?;
    let crate::forge::expr::ExprKind::Call { callee, .. } = &ast.kind else {
        return None;
    };
    let crate::forge::expr::ExprKind::Ident(_) = &callee.kind else {
        return None;
    };
    written.get(callee.span.clone()?)
}

/// Every buffer local `stmts` declares, with its type, and every name a
/// `<sce:return>` of it returns, each in document order, nested bodies
/// included.
fn collect_buffers_and_returns<'a>(
    stmts: &'a [AlgorithmStmt],
    buffers: &mut Vec<(&'a str, &'a AlgorithmValueType)>,
    returned: &mut Vec<&'a str>,
) {
    for s in stmts {
        match s {
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                ..
            } if is_buffer_local(sce_type, init.as_deref()) => {
                buffers.push((name.as_str(), sce_type));
            }
            AlgorithmStmt::Return {
                expr: Some(expr), ..
            } => returned.push(expr.trim()),
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_buffers_and_returns(then_body, buffers, returned);
                if let Some(eb) = else_body {
                    collect_buffers_and_returns(eb, buffers, returned);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                collect_buffers_and_returns(body, buffers, returned);
            }
            AlgorithmStmt::Var { .. }
            | AlgorithmStmt::RecordVar { .. }
            | AlgorithmStmt::RecordFromCall { .. }
            | AlgorithmStmt::UnionVar { .. }
            | AlgorithmStmt::UnionCopied { .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Return { expr: None, .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            | AlgorithmStmt::Graph(_)
            | AlgorithmStmt::GraphSearch(_)
            // docs/adr/0209, D5: a buffer an arm declares is its form's.
            | AlgorithmStmt::Static(_) => {}
        }
    }
}

/// RFC §synth-5-B test-vector value literal: an argument a row hands the
/// algorithm or the value it expects back. A number, a `bool`, a text or a
/// byte string, each read against the type the signature declares for it; a
/// type no single literal spells (a float, an enum, a list, a record, a
/// union, an optional, a map, a set, a decimal) is refused where the row is
/// read, and checked through the conformance harness instead. The
/// child-element form for multi-field codec results lives on the codec kind
/// (see [`DecodedValue`]).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "type", content = "value")]
pub enum TestVectorValue {
    /// Boolean literal (`true` / `false`).
    #[serde(rename = "bool")]
    Bool(bool),
    /// Unsigned integer literal (`0x29B1`, `42`). Source preserved as
    /// `u64` and narrowed at codegen time against the algorithm's
    /// declared return type.
    #[serde(rename = "uint")]
    Uint(u64),
    /// Signed integer literal (`-1`, `-127`). Distinct from `Uint` so
    /// the per-backend emitter can pick the correct signed integer
    /// type without inference.
    #[serde(rename = "int")]
    Int(i64),
    /// A text, as written (`K-A.`), within the bound its type states.
    #[serde(rename = "text")]
    Text(String),
    /// A byte string, written in hex (`027E00AA`), within the bound its
    /// type states.
    #[serde(rename = "bytes")]
    Bytes(Vec<u8>),
}

impl TestVectorValue {
    /// The author's spelling of the value to keep beside it: the literal of
    /// a number, which is written in hex as often as not, and nothing for
    /// any other value, which the value itself spells.
    pub fn kept_spelling(&self, written: &str) -> String {
        match self {
            Self::Uint(_) | Self::Int(_) => written.trim().to_string(),
            Self::Bool(_) | Self::Text(_) | Self::Bytes(_) => String::new(),
        }
    }
}

/// One argument of a test-vector row: the value the row hands the parameter
/// `param` of the algorithm.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestVectorArg {
    /// The parameter's declared name.
    pub param: String,
    /// The value handed to it.
    pub value: TestVectorValue,
    /// How the author spelled a NUMERIC [`Self::value`], as
    /// [`TestVector::value_text`] keeps the expected one's.
    #[serde(skip, default)]
    pub value_text: String,
}

/// Single `<sce:test-vector>` row (RFC §synth-5-B). Captures the arguments
/// the row hands the algorithm and the value it expects back; the emitter
/// pairs these with the algorithm's signature to render an idiomatic
/// per-backend test function.
///
/// A row writes its arguments as one `<sce:given param value/>` child per
/// parameter, or, for an algorithm whose one parameter is a byte string, as
/// the `hex` attribute alone. Either way the model holds one argument per
/// parameter, in the signature's order.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestVector {
    /// The arguments, one per parameter, in the signature's order.
    pub args: Vec<TestVectorArg>,
    /// Expected return value.
    pub value: TestVectorValue,
    /// How the author spelled a NUMERIC [`Self::value`], when a source
    /// document is where it came from.
    ///
    /// An expected result is written in hex — `0x29B1` — and the number
    /// alone puts `10673` on the pseudocode review surface. See
    /// [`crate::source_literal`]; empty for a value that is not a number.
    #[serde(skip, default)]
    pub value_text: String,
    /// 1-based source line of the `<sce:test-vector>` element.
    /// Round-tripped to per-backend test-function naming so authors
    /// reading a failing test can find the SCXML row that produced it.
    pub source_line: usize,
}

// ── Link kind (RFC §synth-5-C) ───────────────────────────────────────

/// `<sce:link-class>` enumeration — RFC §synth-5-C "Link-class enumeration"
/// table. Five strings shipped today; OS-specific classes (e.g.
/// `unix_socket`, `qnx_msg`) land additively when wired.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum LinkClass {
    /// Datagram, byte-stream framer (RFC §synth-5-C row 1; A on MCU lwIP).
    Udp,
    /// Stream, byte-stream framer (RFC §synth-5-C row 2; B on MCU).
    Tcp,
    /// UART (RFC §synth-5-C row 3; C on MCU).
    Serial,
    /// TCP + WebSocket framing (RFC §synth-5-C row 4; C on MCU).
    Websocket,
    /// L2 frames, target-plugin only (RFC §synth-5-C row 5; C MCU plugin).
    RawEth,
}

impl LinkClass {
    /// Every legal `<sce:link-class>` value, in declaration order.
    pub const ALL_NAMES: &'static [&'static str] =
        &["udp", "tcp", "serial", "websocket", "raw_eth"];

    /// Parse from `<sce:link-class>` body text. Returns `None` for
    /// unknown classes — the parser raises `link/link-class-unknown`.
    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "udp" => Some(Self::Udp),
            "tcp" => Some(Self::Tcp),
            "serial" => Some(Self::Serial),
            "websocket" => Some(Self::Websocket),
            "raw_eth" => Some(Self::RawEth),
            _ => None,
        }
    }

    /// Returns `true` iff this link class admits the given target OS
    /// per RFC §synth-5-C "Link-class enumeration" table.
    /// Strict-literal reading per RFC §synth-5-C "additive"
    /// policy: classes are added when wired, not pre-reserved as
    /// namespace placeholder. Anything off the table fires
    /// `link/class-unsupported-on-target` at validate-time.
    ///
    /// Single source of truth for [`crate::forge::validate`]'s link-class × OS
    /// admissibility check.
    /// Future OS-specific classes (e.g. `unix_socket`, `qnx_msg`) land
    /// additively as new enum rows when the corresponding OS support
    /// is wired.
    pub fn admits_os(self, os: crate::platform_class::OsKind) -> bool {
        use crate::platform_class::OsKind;
        match self {
            // RFC §synth-5-C row 1: A (MCU lwIP) | D.1 (AP linux) | D.2 (AP qnx).
            Self::Udp | Self::Tcp => {
                matches!(os, OsKind::BareMetal | OsKind::Linux | OsKind::Qnx)
            }
            // RFC §synth-5-C rows 3-5: C (MCU) only.
            Self::Serial | Self::Websocket | Self::RawEth => {
                matches!(os, OsKind::BareMetal)
            }
        }
    }

    /// Lists every `OsKind` variant this class admits — used by the
    /// `link/class-unsupported-on-target` diagnostic to populate the
    /// `Fix::ReplaceOneOf` candidate axis (author can change either
    /// the class or the deployment target).
    pub fn admitted_os_names(self) -> Vec<&'static str> {
        use crate::platform_class::OsKind;
        const ALL: &[OsKind] = &[
            OsKind::BareMetal,
            OsKind::Rtos,
            OsKind::Linux,
            OsKind::Qnx,
            OsKind::Macos,
            OsKind::Freebsd,
            OsKind::Windows,
        ];
        ALL.iter()
            .copied()
            .filter(|&os| self.admits_os(os))
            .map(|os| os.as_str())
            .collect()
    }
}

impl std::fmt::Display for LinkClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Udp => write!(f, "udp"),
            Self::Tcp => write!(f, "tcp"),
            Self::Serial => write!(f, "serial"),
            Self::Websocket => write!(f, "websocket"),
            Self::RawEth => write!(f, "raw_eth"),
        }
    }
}

/// `<sce:backpressure>` policy (docs/adr/0111, D2): what becomes of an event
/// of a link's receive path the inbox of the machine that imports the link has
/// no room for. The policies are those of a bounded inbox, a C11 machine's;
/// the inbox a Rust machine's link is pumped into takes every event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum BackpressurePolicy {
    /// The event is lost, and counted as a post the inbox refused.
    Drop,
    /// The link's pump stops at the event, keeps its frame, and hands the
    /// event on again at its next pump.
    Block,
    /// The event is lost and counted, and the event `<sce:backpressure event>`
    /// names tells the machine how many were, once its inbox has room.
    SignalEvent,
}

impl BackpressurePolicy {
    /// Every legal `<sce:backpressure>` value, in declaration order.
    pub const ALL_NAMES: &'static [&'static str] = &["drop", "block", "signal-event"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "drop" => Some(Self::Drop),
            "block" => Some(Self::Block),
            "signal-event" => Some(Self::SignalEvent),
            _ => None,
        }
    }
}

impl std::fmt::Display for BackpressurePolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Drop => write!(f, "drop"),
            Self::Block => write!(f, "block"),
            Self::SignalEvent => write!(f, "signal-event"),
        }
    }
}

/// Where a stream link its framer's header frames reads the frame's length
/// (`<sce:framer length-field="F" length-counts="...">`, docs/adr/0111,
/// amendment of 2026-12-07). A link that names none frames a stream by a
/// prefix of its own; a datagram link reads one frame per datagram either way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FramerLength {
    /// The framer's field whose value states the frame's length: an unsigned
    /// integer of whole bytes its header alone places.
    pub field: String,
    /// What the length counts.
    #[serde(default, skip_serializing_if = "LengthCounts::is_following")]
    pub counts: LengthCounts,
}

/// What a framer's length field counts (`length-counts`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LengthCounts {
    /// The bytes that follow the framer's header: the frame is the header and
    /// that many bytes more.
    #[default]
    Following,
    /// The whole frame, the header among them, as an IPv4 total length does.
    Frame,
}

impl LengthCounts {
    /// Every legal `length-counts` value, in declaration order.
    pub const ALL_NAMES: &'static [&'static str] = &["following", "frame"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "following" => Some(Self::Following),
            "frame" => Some(Self::Frame),
            _ => None,
        }
    }

    /// Whether this is the default, which the AST leaves out.
    pub fn is_following(&self) -> bool {
        *self == Self::Following
    }
}

impl std::fmt::Display for LengthCounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Following => write!(f, "following"),
            Self::Frame => write!(f, "frame"),
        }
    }
}

/// `<sce:inbound>` — RX byte-stream → SCXML event injection contract.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkInboundEvent {
    /// SCXML event name to inject when the framer decode + `when`
    /// predicate succeed.
    pub event: String,
    /// Optional decode-side predicate (`when="decoded.msg_id === 0x02"`).
    /// `None` means inject every successful decode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The `when` attribute as written and where, so a refusal of the
    /// predicate names the row and the piece of it the author wrote. Not
    /// part of the IR. See [`crate::attribute_spelling`].
    #[serde(skip)]
    pub when_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
    /// `decode="C"`: the codec the row's event carries the value of, which
    /// reads the bytes of the frame after those the framer read
    /// (docs/adr/0111, D1). `None` for a row whose event carries the framer's
    /// value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decode: Option<String>,
    /// `each="F"`: the list field of the row's value each entry of which is
    /// an event of its own (docs/adr/0111, D1). `None` for a row whose event
    /// carries its value whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<String>,
    /// The `<sce:input>` children: each flag input of the `decode` codec,
    /// bound from the framer's decoded frame (docs/adr/0111, D1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<LinkRowInput>,
}

/// `<sce:input name expr>` of an `<sce:inbound>` row: the value a flag input
/// of the row's codec takes, read from the framer's decoded frame
/// (docs/adr/0111, D1).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkRowInput {
    /// The flag input of the row's codec it binds.
    pub name: String,
    /// The value, an expression over `decoded`, the framer's decoded frame.
    pub expr: String,
    /// The `expr` attribute as written and where, so a refusal of it names
    /// the row. Not part of the IR.
    #[serde(skip)]
    pub expr_spelling: Option<crate::attribute_spelling::AttributeSpelling>,
}

/// `<sce:outbound>` — SCXML event → framer encode + driver send contract.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkOutboundEvent {
    /// SCXML event name that triggers TX.
    pub event: String,
    /// Encoder codec reference — same `<sce:framer ref>` namespace.
    pub encode: String,
}

/// What a link declares of its batching transmit side (docs/adr/0111, D3 and
/// D4): a machine builds its batches in slots of the link's transmit pool, one
/// open batch per stage at a time, and the driver takes what it armed in strict
/// priority of the stage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkTransmit {
    /// `<sce:stages count="N"/>`: how many stages an instance holds a batch
    /// open on, `1..=255`; a stage is a `uint8` below it. `None` for a link
    /// that declares none, which batches nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stages: Option<u8>,
    /// `<sce:tx-pool headroom="H">`: the bytes a lent slot keeps in front of
    /// its frame, into which the driver writes the link's prefix (a stream's
    /// length) when it takes the slot. 0 for a datagram link.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub headroom: u32,
    /// `<sce:tx-room event="E"/>`: posted for an instance once a slot returns
    /// to the pool after an operation of it answered `poolExhausted`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_room: Option<String>,
    /// `<sce:tx-idle event="E"/>`: posted once for an instance when the driver
    /// has taken every slot it armed and the instance holds an open batch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_idle: Option<String>,
}

impl LinkTransmit {
    /// The link declares nothing of a batching transmit side.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a link declares of the table a machine keeps of its instances
/// (docs/adr/0111, D1): how many it holds at once, and the event the host's own
/// open of one posts. A machine that imports the link keeps one table of it,
/// whose handles are of the type `link:<alias>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkInstances {
    /// `<sce:instances capacity="N"/>`: how many instances of the link a machine
    /// holds open at once, the number of entries of its table (a positive `u32`).
    /// `None` for a link that declares none, which no machine imports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<u32>,
    /// `<sce:opened event="E"/>`: posted for an instance the host opened on its
    /// own, with the record `sce:std/link/opened.scxml`, before any other event of
    /// the instance. A link that names its listeners ([`Self::listeners`])
    /// posts it with the one the instance came in on beside that record's
    /// fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<String>,
    /// `<sce:closed event="E"/>`: posted when the instance is closed by either
    /// side, with the record `sce:std/link/closed.scxml`, as its last event.
    /// An event of every instance, a dialed or an opened one, a batching one or
    /// not, so it is no part of the transmit side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed: Option<String>,
    /// `<sce:refused event="E"/>`: posted for each frame, or value of one, an
    /// instance received and its framer, a row's codec or every row refused
    /// (docs/adr/0111, D2), with the record `sce:std/link/link_refusal.scxml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// `<sce:backpressure event="E">signal-event</sce:backpressure>`: posted once
    /// the inbox of the machine has room again, for the events of the instance
    /// it had no room for (docs/adr/0111, D2), with the record
    /// `sce:std/link/backpressure.scxml`, which says how many were lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backpressure_event: Option<String>,
    /// `<sce:listeners><sce:listener name="N"/></sce:listeners>`: the name of
    /// each endpoint the host accepts instances of the link on, in the order
    /// the link declares them (docs/adr/0111, D1, as amended 2026-12-08). The
    /// host's accept of an instance names the one it came in on, and
    /// `<sce:opened>`'s event carries it as `listener`, a value of the enum of
    /// these names. Empty for a link that names none, whose `<sce:opened>`
    /// carries the record `sce:std/link/opened.scxml` alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listeners: Vec<String>,
}

impl LinkInstances {
    /// The link declares nothing of a machine's table of its instances.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

/// Link document — RFC §synth-5-C byte-stream link endpoint.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct LinkModel {
    pub name: String,
    /// `<sce:link-class>` body text, parsed into the closed enum.
    pub class: LinkClass,
    /// `<sce:framer ref="...">` — the §synth-5-B codec that decodes/encodes
    /// wire bytes. Required; absence raises
    /// `link/framer-missing` (parser).
    pub framer: String,
    /// `<sce:framer length-field length-counts>`: the framer's field that states
    /// a frame's length, where the link frames a stream by its framer's header;
    /// `None` for a link that frames a stream by a prefix of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub framer_length: Option<FramerLength>,
    /// `<sce:backpressure>` policy. Required; absence raises the
    /// `link/backpressure-undeclared` diagnostic at parse time so
    /// authors declare `drop` / `block` / `signal-event` explicitly.
    pub backpressure: BackpressurePolicy,
    /// `<sce:events><sce:inbound .../></sce:events>` rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inbound: Vec<LinkInboundEvent>,
    /// `<sce:events><sce:outbound .../></sce:events>` rows.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outbound: Vec<LinkOutboundEvent>,
    /// `<sce:rx-pool ref="...">` — RX buffer-pool name (RFC §synth-5-C body +
    /// §synth-5-E). Authors who want zero-copy RX path
    /// declare a `<scxml sce:kind="buffer-pool" name="...">` document
    /// and bind it here. The parser accepts the element and
    /// emits the ref as a `pub const` on the generated wrapper; the
    /// cross-resolution validator
    /// (`link/pool-slot-smaller-than-framer-max`) wires pool ↔ framer
    /// at `compile_forge_with_imports`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rx_pool: Option<String>,
    /// `<sce:tx-pool ref="...">` — TX buffer-pool counterpart. Same
    /// shape as `rx_pool`, including the slot-size cross-resolution
    /// validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tx_pool: Option<String>,
    /// `<sce:stage-pool ref="...">` — stage-copy destination pool.
    /// Single source of truth for `Sample::take()`'s copy target,
    /// per SCE Protocol-Synthesis RFC §synth-5-E (schema locality
    /// belongs on the link kind, not on the deploy.yaml binding —
    /// rx_pool/tx_pool precedent). When a SCXML state declares
    /// `<sce:on-sample link="X">`, the on-sample validator looks up link X
    /// in the [`super::cross_doc_registry::SceCrossDocRegistry`]; the link's
    /// `stage_pool` field decides whether `take()` is wired (resolves
    /// to a buffer-pool kind whose slots back the owned-copy
    /// destination) or whether `take()` will panic at runtime
    /// (`PanicOnTakeHook` default). Absence is legal for
    /// borrow-only callbacks that never call `take()`; presence + a
    /// missing on-sample subscriber is fine too (the field is link-
    /// declared, not on-sample-coupled). The SCXML-side enforcement
    /// raises `pool/sample-take-without-stage-pool` only when an
    /// on-sample subscriber exists for a link without `stage_pool`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_pool: Option<String>,
    /// `<sce:accept-stage-copy-rate/>` — SCE Protocol-Synthesis RFC §synth-5-K
    /// per-link opt-out for the §synth-5-M /
    /// ARCHITECTURE §9.3 stage-copy-rate gate. Presence of the
    /// element (presence-only: no body / no attribute
    /// parsing) suppresses
    /// `reassembly/expected-fragmentation-rate-high` under
    /// `pool_defaults.stage_copy_policy: warn` and
    /// `pool/stage-copy-policy-error` under `error`. Under `forbid`
    /// (§synth-5-K) the opt-out itself is rejected via
    /// `pool/stage-copy-accept-rejected-under-forbid`.
    ///
    /// Default `false` so existing fixtures without the opt-out
    /// preserve their prior behavior verbatim.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub accept_stage_copy_rate: bool,
    /// The link's batching transmit side (docs/adr/0111, D3): its stages,
    /// the headroom its framing keeps in front of a frame, and the events
    /// its instances post. Empty for a link that sends one message per
    /// frame.
    #[serde(default, skip_serializing_if = "LinkTransmit::is_empty")]
    pub tx: LinkTransmit,
    /// The table a machine keeps of the link's instances (docs/adr/0111, D1): its
    /// bound and the event the host's own open posts. Empty for a link that declares
    /// neither.
    #[serde(default, skip_serializing_if = "LinkInstances::is_empty")]
    pub instances: LinkInstances,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="link">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// SCE Protocol-Synthesis RFC §synth-5-C — listener-link sibling-pair
/// role discriminator. A `<sce:link>` whose deploy-resolved
/// `domain_attrs.trust_class` is `session_arming` and whose machine
/// source SCXML carries any `Accepting.*` substate (RFC §synth-5-C +
/// `docs/session-fsm.md` §2.6) is modeled by codegen as TWO logical
/// link-instances sharing one physical socket: the `Listener` half
/// receives bytes pre-handshake (`session_arming` trust), the
/// `Sibling` half receives them post-handshake (`established_session`
/// trust). RFC §synth-5-C + §synth-5-M mandate the
/// codegen-time split so `reassembly/untrusted-link-binding` retains
/// its static semantics (the runtime per-peer `Established` flag is
/// out of reach at validate-time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum LinkInstanceRole {
    /// Pre-handshake half. Receives bytes while the per-peer session
    /// FSM is in `Accepting.*`. Inherits the §synth-5-K accept-side hardening
    /// fields (`session_arming_quota`, `accept_rate_*`,
    /// `accepting_inactivity_timeout_ms`, `stateless_accept`). For a
    /// non-listener `<sce:link>` (no synthesized sibling), this is the
    /// only role emitted and the role is implicit.
    Listener,
    /// Post-handshake half. Synthesized — NOT author-declared. Receives
    /// bytes when the per-peer session FSM has transitioned out of
    /// `Accepting.*`. Inherits `bind`, `driver`, `mtu_bytes`,
    /// `expected_p99_bytes`, `burst_pps`, `rx_dispatch` from the
    /// Listener entry (RFC §synth-5-C); deliberately does NOT
    /// inherit the §synth-5-K accept-side hardening fields per RFC §synth-5-C
    /// (those are meaningful only on the `session_arming`
    /// half).
    Sibling,
}

impl LinkInstanceRole {
    /// Canonical wire form used by diagnostic `key_fragments` and the
    /// downstream type-name suffix on the Sibling half.
    pub fn as_str(&self) -> &'static str {
        match self {
            LinkInstanceRole::Listener => "listener",
            LinkInstanceRole::Sibling => "established-session",
        }
    }
}

/// SCE Protocol-Synthesis RFC §synth-5-C + §synth-5-M
/// — resolved link-instance produced by the orchestrator's
/// listener-pair walker. For a non-listener `<sce:link>` the
/// orchestrator emits a single `Listener`-role instance; for a
/// listener (trust_class `session_arming` + machine SCXML carries
/// `Accepting.*`), it emits BOTH a `Listener` (pre-handshake) and a
/// `Sibling` (post-handshake) instance keyed by the same source link
/// name.
///
/// **Consumers** (IR-level synthesis, codegen-time split):
/// - `mesh::deploy::validate_reassembly_cross_doc` reads the
///   per-link Sibling presence flag to gate
///   `reassembly/binding-on-unpaired-listener`.
/// - The per-language `render_link_*` templates emit the Sibling half
///   under a distinct type-name suffix when the link is a listener;
///   the post-render substring self-check
///   (`link/listener-link-not-paired-with-established-sibling`)
///   fires when the suffix is missing.
///
/// The inherited 6 fields are carried by VALUE rather than holding a
/// reference to the source `LinkConfig` so the orchestrator's
/// downstream consumers can iterate without re-joining against the
/// deploy schema. The Listener role echoes the source link's fields
/// verbatim; the Sibling role echoes the same six values (per RFC
/// §synth-5-C the sibling is field-by-field identical on
/// these axes), and the validator + template never reach for the
/// hardening fields on a Sibling instance.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ResolvedLinkInstance {
    /// Deploy `machines.<name>` that owns the source link declaration.
    /// The orchestrator preserves the original machine name so the
    /// diagnostic `key_fragments` for
    /// `reassembly/binding-on-unpaired-listener` quote the same
    /// `(machine, link_name)` shape the existing reassembly codes use.
    pub machine: String,
    /// `<sce:link name="X">` body name. The Listener + Sibling pair
    /// share this name; the role discriminator separates them.
    pub link_name: String,
    /// Listener vs Sibling. See [`LinkInstanceRole`].
    pub role: LinkInstanceRole,
    /// RFC §synth-5-C — `bind`.
    pub bind: String,
    /// RFC §synth-5-C — `driver`.
    pub driver: String,
    /// RFC §synth-5-C — `mtu_bytes`.
    pub mtu_bytes: Option<u32>,
    /// RFC §synth-5-C — `expected_p99_bytes`.
    pub expected_p99_bytes: Option<u32>,
    /// RFC §synth-5-C — `burst_pps`.
    pub burst_pps: Option<u32>,
    /// RFC §synth-5-C — `rx_dispatch` (resolved per
    /// `mesh::deploy::LinkConfig::resolved_rx_dispatch`).
    /// Carried by value so downstream consumers don't re-resolve the
    /// default. Wire form is the kebab-case `as_str` of `RxDispatch`.
    pub rx_dispatch: String,
}

/// `<sce:cache-policy>` enum — RFC §synth-5-E. Three policies
/// determine how codegen positions cache-maintenance ops on FSM edges:
/// `maintain` emits clean/invalidate around DMA boundaries;
/// `non-cacheable` declares MPU non-cacheable region (deploy.yaml
/// `attr: [non_cacheable]`); `none` targets without D-cache.
///
/// The parser carries the enum on `BufferPoolModel`; the cache-
/// maintenance pinning that uses this field routes through the
/// §synth-5-I `<sce:call>` intrinsic registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum CachePolicy {
    /// Codegen inserts `cache_clean` before DMA TX, `cache_invalidate`
    /// after DMA RX. Pool MUST live in a `cacheable` region.
    Maintain,
    /// Pool MUST live in a `non_cacheable` MPU region; no maintenance
    /// ops emitted. CPU access pays the uncached-load penalty.
    NonCacheable,
    /// Target has no D-cache (e.g. Cortex-M0/M3/M4). No maintenance
    /// ops, no MPU setup. `cache-policy: maintain` on a `has_dcache:
    /// false` target raises `mem/cache-policy-unsupported-on-no-dcache-core`.
    None,
}

impl CachePolicy {
    pub const ALL_NAMES: &'static [&'static str] = &["maintain", "non-cacheable", "none"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "maintain" => Some(Self::Maintain),
            "non-cacheable" => Some(Self::NonCacheable),
            "none" => Some(Self::None),
            _ => None,
        }
    }
}

impl std::fmt::Display for CachePolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Maintain => write!(f, "maintain"),
            Self::NonCacheable => write!(f, "non-cacheable"),
            Self::None => write!(f, "none"),
        }
    }
}

/// `<sce:sharing>` on `<scxml sce:kind="buffer-pool">`: who moves the pool's
/// slots, which decides what its state book is made of (docs/adr/0111 D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum PoolSharing {
    /// Whoever holds the drive uses the pool alone: the book is plain cells,
    /// a transition is a load and a store, and the pool is not shared
    /// between threads.
    Owner,
    /// The drive and a driver context (another thread, an interrupt) both
    /// move slots: each transition is a compare-and-swap from the state it
    /// leaves, or runs inside the deployment's critical section on a target
    /// with none.
    Shared,
}

impl PoolSharing {
    pub const ALL_NAMES: &'static [&'static str] = &["owner", "shared"];

    pub fn from_attr(s: &str) -> Option<Self> {
        match s {
            "owner" => Some(Self::Owner),
            "shared" => Some(Self::Shared),
            _ => None,
        }
    }

    /// The body text `<sce:sharing>` spells this with.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Shared => "shared",
        }
    }
}

/// `<sce:variant>` on `<scxml sce:kind="buffer-pool">` — RFC §synth-5-M.
/// The reassembly variant of §synth-5-E carries three additional
/// fields (`max-fragments-per-message`, `reassembly-timeout-ms`,
/// `per-peer-quota`) bundled on the `Reassembly` arm via the
/// [`ReassemblyConfig`] payload. The `Default` arm covers the absence
/// of `<sce:variant>` (regular RX/TX/stage pool) — the plain
/// buffer-pool behavior of `<scxml sce:kind="buffer-pool">`.
///
/// **Why a sum type**: the three reassembly-specific
/// fields are cross-field-coupled — all three required when
/// `variant=Reassembly`, all three forbidden when `variant=Default`.
/// Lifting the discriminator + payload into a single enum makes that
/// invariant type-system-enforced at every consumer; flat
/// `Option<u32>` fields would spread the coupling across the
/// `BufferPoolModel` struct.
///
/// Future variants per spec §synth-5-E "FSM extension
/// policy" (TX-only, crypto-DMA, etc.) add new arms additively — the
/// existing `Default` / `Reassembly` arms are stable.
///
/// **Backend coverage (§synth-5-M)**: reassembly variant
/// inherits §synth-5-E backend coverage — emits only on `(rust, *)` and
/// `(c11, bare_metal)`. The existing
/// `codegen/mcu-class-kind-on-non-mcu-language` diagnostic on the
/// `ForgeKind::BufferPool` axis gates non-MCU targets;
/// no reassembly-specific MCU-class diagnostic exists.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "variant", rename_all = "kebab-case")]
pub enum BufferPoolVariant {
    /// No `<sce:variant>` element (or the explicit form
    /// `<sce:variant>default</sce:variant>`). Regular RX / TX / stage
    /// pool semantics; carries no extra fields.
    Default,
    /// `<sce:variant>reassembly</sce:variant>` (RFC §synth-5-M).
    /// Per-slot fragment-index bitmap + deadline + peer-id
    /// emission (codegen contract per RFC §synth-5-M). Parse-time enforces
    /// the three sibling elements `<sce:max-fragments-per-message>`,
    /// `<sce:reassembly-timeout-ms>`, `<sce:per-peer-quota>` are all
    /// present (single-arm payload).
    Reassembly(ReassemblyConfig),
}

/// Reassembly-variant configuration — RFC §synth-5-M.
///
/// Bundles the three required fields a reassembly-variant buffer pool
/// declares beyond the base §synth-5-E shape. The shape is validated at
/// parse time (all three required, all `> 0`); cross-doc invariants
/// reference `links.<name>.{mtu_bytes, expected_p99_bytes,
/// domain_attrs.trust_class}` and enforce the peer-table-capacity
/// build-time invariant against the §synth-5-K `links:` block.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ReassemblyConfig {
    /// `<sce:max-fragments-per-message>` (RFC §synth-5-M) — fragment-
    /// index bitmap width per slot; bounds the worst-case fragment count
    /// per reassembled message. Parse rejection: missing element
    /// (`mem/reassembly-pool-variant-missing-max-fragments`) or
    /// value == 0 (`<sce:max-fragments-per-message> body text: 0`
    /// generic `InvalidAttribute`).
    pub max_fragments_per_message: u32,
    /// `<sce:reassembly-timeout-ms>` (RFC §synth-5-M) — per-slot
    /// deadline emitted at codegen time. Parse rejection: missing
    /// element (`mem/reassembly-pool-variant-missing-timeout`) or
    /// value == 0 (generic `InvalidAttribute`).
    pub reassembly_timeout_ms: u32,
    /// `<sce:per-peer-quota>` (RFC §synth-5-M) — caps
    /// the in-flight reassembly slots a single peer may hold. The
    /// `peer_table.capacity × per-peer-quota ≥ slot_count` invariant
    /// is enforced build-time against the §synth-5-K `peer_table.capacity`
    /// source. Parse rejection: missing element (we reuse the
    /// generic `MissingElement` rather than minting a third
    /// reassembly-specific code — the
    /// two spec-named codes are reserved for the cases the spec
    /// explicitly names in §synth-5-M) or value == 0 (generic).
    pub per_peer_quota: u32,
}

/// Buffer-pool document — RFC §synth-5-E SRAM-placed, DMA-aligned slot table.
///
/// Schema (per `<scxml sce:kind="buffer-pool">` body):
/// - `<sce:slot-count>` (u32, > 0) — number of slots in the pool
/// - `<sce:slot-size>` (u32, > 0) — bytes per slot
/// - `<sce:section>` (string) — SRAM region name (matches deploy.yaml
///   `machines.<m>.memory.sram_regions.<name>`); the deploy-aware
///   second-consumer validator `mem/pool-section-conflict` fires when the section is
///   declared but absent from the resolved machine's memory map
/// - `<sce:alignment>` (u32, power of 2, > 0) — DMA alignment requirement
/// - `<sce:dma-channel>` (string, optional) — DMA channel binding
///   (matches deploy.yaml `machines.<m>.memory.dma_channels` entry);
///   the `mem/dma-channel-collision` cross-check is not implemented
///   until a consumer needs it
/// - `<sce:cache-policy>` ([`CachePolicy`]) — `maintain` /
///   `non-cacheable` / `none`; cache-maintenance pinning rides the
///   lifecycle-FSM edges
/// - `<sce:variant>` (optional, RFC §synth-5-M) — `default` (no
///   `<sce:variant>` element; plain buffer-pool behavior) OR
///   `reassembly` ([`ReassemblyConfig`] payload).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BufferPoolModel {
    pub name: String,
    /// `<sce:slot-count>` — slot count in the pool. Parser rejects 0.
    pub slot_count: u32,
    /// `<sce:slot-size>` — bytes per slot. Parser rejects 0.
    pub slot_size: u32,
    /// `<sce:section>` — SRAM region name. Validated against deploy.yaml
    /// `memory.sram_regions` via `compile_forge_with_deploy`.
    pub section: String,
    /// `<sce:alignment>` — DMA alignment. Parser rejects 0; the
    /// power-of-2 check happens at linker-fragment emission.
    pub alignment: u32,
    /// `<sce:dma-channel>` — DMA channel name (optional). Empty when
    /// the pool is purely CPU-managed. Cross-resolution against
    /// deploy.yaml `dma_channels` is not implemented until a consumer
    /// needs it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dma_channel: Option<String>,
    /// `<sce:cache-policy>` — `maintain` / `non-cacheable` / `none`.
    pub cache_policy: CachePolicy,
    /// `<sce:sharing>` — who moves the pool's slots: `owner` (the
    /// default, when the element is absent) or `shared` (docs/adr/0111 D4).
    pub sharing: PoolSharing,
    /// `<sce:variant>` discriminator (RFC §synth-5-M). The
    /// `Default` arm covers the absence of `<sce:variant>` —
    /// regular RX/TX/stage pool behavior. `Reassembly` carries the
    /// three reassembly-specific fields (max-fragments-per-message,
    /// reassembly-timeout-ms, per-peer-quota).
    pub variant: BufferPoolVariant,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="buffer-pool">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Worker kind ────────────────────────────────────────────────

/// `<sce:inbox>` configuration — RFC §synth-5-D + §synth-5-P *Migration*. The
/// inbox is a queue the worker imports (`<sce:import kind="queue">`), named by
/// its alias: the queue document owns the element type, the capacity and the
/// algorithm, so the worker states none of them. The imported queue must
/// declare `consumers` `one` (`worker/inbox-queue-not-single-consumer`); a
/// worker is the one context that pops its inbox.
///
/// The inline `depth` and `ordering` attributes this replaced are refused with
/// `worker/inbox-inline-removed`, whose fix names the queue document that is
/// exactly what the old ring held.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InboxConfig {
    /// `<sce:inbox ref="..."/>` — alias of the `<sce:import kind="queue">`
    /// that is this worker's inbox. Resolved against the document's imports
    /// by `worker/inbox-ref-unknown`.
    pub queue_ref: String,
}

// ── Bounded-collection kind (RFC §synth-5-L) ─────────────────────────

/// `<sce:capacity>` source — RFC §synth-5-L.
///
/// Either resolved from `deploy.yaml` at codegen time
/// (`<sce:capacity source="deploy" key="machines.X.limits.Y"/>`) or a
/// build-time constant (`<sce:capacity const="N"/>`). §synth-5-L
/// fixes the lowering: both shapes resolve to a per-language compile-time
/// constant in the emitted code. The cross-backend parity contract
/// (§synth-6.2.6) verifies that the same insertion sequence produces the same
/// iterator order on every backend.
///
/// The parser validates the XML attribute structure (exactly one of
/// `source="deploy" key=...` or `const="..."`); deploy-key
/// resolution against `MachineDeployConfig.limits` raises
/// `collection/capacity-unresolved` when the key does not resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CapacitySource {
    /// `<sce:capacity source="deploy" key="machines.X.limits.Y"/>` — key
    /// path against deploy.yaml resolved at codegen time. Empty / missing
    /// `key` attribute parse-rejects.
    DeployKey { key: String },
    /// `<sce:capacity const="N"/>` — build-time constant. Positive `u32`
    /// only; `0` or non-numeric parse-rejects.
    CompileConst { value: u32 },
}

/// `<sce:on-overflow>` policy — RFC §synth-5-L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum OverflowPolicy {
    /// `<sce:on-overflow>diagnostic-event</sce:on-overflow>` — emit a
    /// runtime diagnostic event when the table is full (default per §synth-5-L).
    DiagnosticEvent,
    /// `<sce:on-overflow>reject</sce:on-overflow>` — return
    /// `Err(OverflowError)` from `insert`; caller decides.
    Reject,
    /// `<sce:on-overflow>oldest-wins</sce:on-overflow>` — drop the
    /// oldest entry to make room. Requires `<sce:ordering>insertion`
    /// (validated by
    /// [`crate::forge::diagnostic::DiagnosticCode::CollectionOverflowPolicyOldestWinsRequiresOrderingInsertion`]).
    OldestWins,
}

/// `<sce:ordering>` mode — RFC §synth-5-L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum CollectionOrdering {
    /// `<sce:ordering>insertion</sce:ordering>` — iterator yields entries
    /// in insertion order (default per §synth-5-L).
    Insertion,
    /// `<sce:ordering>sorted-by(index-by)</sce:ordering>` — iterator
    /// yields entries sorted by the `<sce:index-by field="...">` field.
    /// Requires `<sce:index-by>` to be present (validated by
    /// [`crate::forge::diagnostic::DiagnosticCode::CollectionOrderingSortedRequiresIndexBy`]).
    SortedByIndex,
}

/// `<sce:concurrency>` mode — RFC §synth-5-L.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ConcurrencyMode {
    /// `<sce:concurrency>single-writer</sce:concurrency>` — exactly one
    /// task may call mutating ops. Default per §synth-5-L.
    SingleWriter,
    /// `<sce:concurrency>multi-writer</sce:concurrency>` — multiple
    /// tasks may call mutating ops. Requires §synth-5-I `<sce:call>` atomic
    /// intrinsics imported (validated cross-doc by
    /// `collection/multi-writer-without-atomics`).
    MultiWriter,
}

/// Bounded-collection document — RFC §synth-5-L.
///
/// Typed container with build-time-declared capacity but runtime-varying
/// occupancy. The MCU use case (zenoh-pico parity) requires runtime
/// subscription declare/undeclare + queryable + in-flight reassembly
/// tables without a heap allocator.
///
/// Schema (per `<scxml sce:kind="bounded-collection">` body):
/// - `<sce:element-type>NAME</sce:element-type>` (required, body text)
///   — references another forge kind by name (codec-kind struct or
///   procedure-kind state record per §synth-5-L). Stored
///   as opaque `String` at parse time; cross-doc resolution against
///   `SceCrossDocRegistry` (verifying the name resolves AND is a
///   codec/procedure kind) raises
///   `collection/element-type-not-a-kind`.
/// - `<sce:capacity .../>` (required, exactly one attribute form) — see
///   [`CapacitySource`] doc.
/// - `<sce:index-by field="FIELD"/>` (optional) — enables `find_by_index`
///   API per §synth-5-L. Stores the field name as
///   `Option<String>`; cross-doc verification that the field exists in
///   the element-type struct raises
///   `collection/index-by-field-missing`.
/// - `<sce:on-overflow>POLICY</sce:on-overflow>` (optional, default
///   `diagnostic-event`) — see [`OverflowPolicy`].
/// - `<sce:ordering>MODE</sce:ordering>` (optional, default `insertion`)
///   — see [`CollectionOrdering`].
/// - `<sce:concurrency>MODE</sce:concurrency>` (optional, default
///   `single-writer`) — see [`ConcurrencyMode`].
///
/// Parse-time validators:
/// - `collection/ordering-sorted-requires-index-by` — if `ordering` is
///   `SortedByIndex`, `<sce:index-by>` must be present.
/// - `collection/overflow-policy-oldest-wins-requires-ordering-insertion`
///   — if `on_overflow` is `OldestWins`, `ordering` must be `Insertion`
///   (§synth-5-L).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BoundedCollectionModel {
    pub name: String,
    /// `<sce:element-type>` body text — references another forge kind by
    /// name. Opaque `String` at parse time; resolved cross-doc.
    pub element_type: String,
    /// `<sce:capacity .../>` — deploy-key or compile-time constant.
    pub capacity: CapacitySource,
    /// `<sce:index-by field="...">` — optional index field for
    /// `find_by_index`. Opaque `Option<String>` at parse time; cross-doc
    /// element-struct field verification raises
    /// `collection/index-by-field-missing`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index_by: Option<String>,
    /// `<sce:on-overflow>` — default `DiagnosticEvent` per §synth-5-L.
    pub on_overflow: OverflowPolicy,
    /// `<sce:ordering>` — default `Insertion` per §synth-5-L.
    pub ordering: CollectionOrdering,
    /// `<sce:concurrency>` — default `SingleWriter` per §synth-5-L.
    pub concurrency: ConcurrencyMode,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="bounded-collection">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// How many execution contexts work one side of a [`QueueModel`] —
/// `<sce:producers>` and `<sce:consumers>`, RFC §synth-5-P. Required and
/// without a default: each one selects the algorithm, so a default would
/// choose one the author never saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueCardinality {
    /// `<sce:producers>one</sce:producers>` — exactly one context.
    One,
    /// `<sce:producers>many</sce:producers>` — any number.
    Many,
}

/// The progress guarantee a [`QueueModel`] requires of its push and pop —
/// `<sce:progress>`, RFC §synth-5-P. Declared, checked against the
/// selection table, and never silently weakened: a declaration the selected
/// algorithm cannot meet on the selected backend is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueProgress {
    /// Some participant is blocked by a stalled one. The weakest guarantee,
    /// and the one a lock gives.
    Blocking,
    /// Some operation completes in a bounded number of steps whatever the
    /// other participants do.
    LockFree,
    /// Every operation completes in a bounded number of steps. The
    /// strongest guarantee; declaring it asks the most of the algorithm.
    WaitFree,
}

/// What a push into a full queue does — `<sce:on-full>`, ADR 0157 D2. The
/// policy is the document's, so a loss is always something a document wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueOnFull {
    /// `refuse`, the default: the push is refused and keeps its element.
    #[default]
    Refuse,
    /// `drop-newest`: the push's own element is handed back and counted as lost.
    DropNewest,
    /// `evict-oldest`: the oldest element is handed back and counted as lost, and the push
    /// takes its place.
    EvictOldest,
}

impl QueueOnFull {
    /// Whether the policy is the default, which the wire leaves out.
    pub fn is_refuse(&self) -> bool {
        matches!(self, Self::Refuse)
    }

    /// The policy as a document spells it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::DropNewest => "drop-newest",
            Self::EvictOldest => "evict-oldest",
        }
    }

    /// The policy a document's word spells, a queue's `<sce:on-full>` or a
    /// statechart's `<sce:append on-full>` (docs/adr/0157, D4), which are the
    /// three words of one table; `None` for any other word.
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Refuse, Self::DropNewest, Self::EvictOldest]
            .into_iter()
            .find(|policy| policy.word() == word)
    }
}

/// When a [`QueueModel`] is full for a push that is refused or dropped — the
/// `fullness` of `<sce:on-full>`, ADR 0157 D2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueFullness {
    /// `exact`: only when it holds its capacity, so no row whose refusal is excused by slots
    /// other participants hold serves it.
    Exact,
    /// `at-rest`, what an absent fullness means: the capacity is exact when nothing is running,
    /// and a row may also refuse while other participants hold slots.
    AtRest,
}

impl QueueFullness {
    /// The fullness as a document spells it.
    pub fn word(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::AtRest => "at-rest",
        }
    }
}

/// Whether one context runs every producer and every consumer of a
/// [`QueueModel`] — `<sce:sharing>`, ADR 0157 D2, the word ADR 0111 D4 gives a
/// pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueSharing {
    /// `shared`, the default: the producers and consumers may run in different contexts.
    #[default]
    Shared,
    /// `owner`: one context, a thread or whoever holds the drive, runs every producer and every
    /// consumer.
    Owner,
}

impl QueueSharing {
    /// Whether the sharing is the default, which the wire leaves out.
    pub fn is_shared(&self) -> bool {
        matches!(self, Self::Shared)
    }
}

/// Where a [`QueueModel`] keeps its elements — exactly one of
/// `<sce:bounded>`, `<sce:segmented>`, `<sce:intrusive>`, RFC §synth-5-P.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "storage", rename_all = "snake_case")]
pub enum QueueStorage {
    /// `<sce:bounded capacity="N"/>` — the declared capacity bounds
    /// occupancy and the instance owns a fixed array.
    Bounded { capacity: CapacitySource },
    /// `<sce:segmented segment="N" allocator-progress="…"/>` — the injected
    /// allocator bounds occupancy. Refused on the no-alloc profile.
    Segmented {
        segment: u32,
        allocator_progress: QueueProgress,
    },
    /// `<sce:intrusive/>` — the caller owns every node, so push cannot fail.
    /// A node is of a type the target's runtime defines: it holds the
    /// element as its value and the list's link beside it, so the element
    /// declares no link (ADR 0088).
    Intrusive,
}

/// Queue document — RFC §synth-5-P FIFO handed from one execution context
/// to another.
///
/// Schema (per `<scxml sce:kind="queue">` body): `<sce:element-type>`,
/// `<sce:producers>`, `<sce:consumers>` and `<sce:progress>` are required
/// and have no default; exactly one storage element; `<sce:participants>`
/// when the selected algorithm needs a ring size or a reclamation domain.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct QueueModel {
    pub name: String,
    /// `<sce:element-type>` body text — references another forge kind by
    /// name. Opaque `String` at parse time; resolved cross-doc as for a
    /// bounded collection.
    pub element_type: String,
    pub producers: QueueCardinality,
    pub consumers: QueueCardinality,
    pub progress: QueueProgress,
    pub storage: QueueStorage,
    /// `<sce:participants .../>` — the most contexts that hold a handle on
    /// one side at the same time. It sets an SCQ ring's size and sizes a
    /// reclamation domain; same forms as a capacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participants: Option<CapacitySource>,
    /// `<sce:on-full>` — what a push into a full queue does (ADR 0157 D2). Absent means `refuse`.
    #[serde(default, skip_serializing_if = "QueueOnFull::is_refuse")]
    pub on_full: QueueOnFull,
    /// `<sce:on-full fullness>` — when the queue is full for a push it refuses or drops (ADR
    /// 0157 D2). Absent means `at-rest`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fullness: Option<QueueFullness>,
    /// `<sce:closable/>` — the queue has a close, and its push and pop answer that it is closed
    /// (ADR 0157 D2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closable: bool,
    /// `<sce:sharing>` — whether one context runs every producer and every consumer (ADR 0157
    /// D2). Absent means `shared`.
    #[serde(default, skip_serializing_if = "QueueSharing::is_shared")]
    pub sharing: QueueSharing,
    /// Post-preprocessor source position of the `<scxml sce:kind="queue">`
    /// root element (RFC §synth-5-O), for the SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// Row of the storage element (`<sce:bounded>`, `<sce:segmented>` or
    /// `<sce:intrusive>`), so a refusal about the storage mode is placed on
    /// the row that spells it. Skipped from serialization to keep the wire
    /// byte-stable, the way every other `line` on this model is.
    #[serde(skip)]
    pub storage_line: Option<u32>,
    /// Row of `<sce:element-type>`, for the refusals that name the element
    /// document. Skipped from serialization for the same reason.
    #[serde(skip)]
    pub element_type_line: Option<u32>,
    /// Row of `<sce:progress>`, for the refusal that a backend cannot keep the
    /// progress it declares. Skipped from serialization for the same reason.
    #[serde(skip)]
    pub progress_line: Option<u32>,
    /// Row of `<sce:on-full>`, for the refusals of a policy or a fullness no row
    /// serves. Skipped from serialization for the same reason.
    #[serde(skip)]
    pub on_full_line: Option<u32>,
    /// Row of `<sce:closable/>`, for the refusal of a close no row holds.
    /// Skipped from serialization for the same reason.
    #[serde(skip)]
    pub closable_line: Option<u32>,
    /// Row of `<sce:sharing>`, for the refusal of an owner queue that names a
    /// second context. Skipped from serialization for the same reason.
    #[serde(skip)]
    pub sharing_line: Option<u32>,
}

/// Feature-model document — ADR 0057 §2: the features of a product line and
/// what each requires.
///
/// Schema (per `<scxml sce:kind="feature-model">` body): `<sce:feature
/// name="…" requires="…"/>` children only. `name` is a feature name
/// ([`crate::feature_model::is_feature_name`]), `requires` a space-separated
/// list of features of the same model. The parser holds the list to every
/// rule of [`crate::feature_model::FeatureModel::new`], so a parsed document
/// is a model.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FeaturesModel {
    pub name: String,
    /// The `<sce:feature>` elements in document order.
    pub features: Vec<FeatureEntry>,
    /// Post-preprocessor source position of the `<scxml
    /// sce:kind="feature-model">` root element (RFC §synth-5-O).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One `<sce:feature>` of a [`FeaturesModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct FeatureEntry {
    pub name: String,
    /// The features this one requires, as written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

impl FeaturesModel {
    /// The model the document declares.
    pub fn feature_model(&self) -> crate::feature_model::FeatureModel {
        crate::feature_model::FeatureModel::new(&self.declarations())
            .expect("the parser admits only a list that is a model")
    }

    /// The declarations in document order.
    pub fn declarations(&self) -> Vec<crate::feature_model::FeatureDeclaration> {
        self.features
            .iter()
            .map(|entry| crate::feature_model::FeatureDeclaration {
                name: entry.name.clone(),
                requires: entry.requires.clone(),
            })
            .collect()
    }
}

/// The algorithm a queue document selects — one row of the RFC §synth-5-P
/// selection table. The document names none; this is what the generator
/// picks from the storage mode and the two cardinalities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum QueueAlgorithm {
    /// Lamport ring, indices over two laps. `bounded`, one producer, one consumer.
    LamportRing,
    /// SCQ data queue (Nikolaev, DISC 2019). `bounded`, any other cardinality.
    Scq,
    /// Linked Lamport rings. `segmented`, one producer, one consumer.
    LinkedLamportRings,
    /// LSCQ: a list of SCQ rings. `segmented`, any other cardinality.
    Lscq,
    /// Vyukov intrusive MPSC. `intrusive`, one consumer and any producers. A
    /// single producer is the case of one: the consumer returns the last node
    /// by putting a stub on the tail through the producers' own exchange, so
    /// the producer cannot run without it, and the window in which a pop
    /// answers empty is the same one.
    VyukovMpsc,
    /// Vyukov intrusive list, consumers serialised by a test-and-set flag.
    /// `intrusive`, any producers, many consumers.
    VyukovListWithConsumerFlag,
    /// ADR 0157 D1's table run as written over a ring, with no atomic access:
    /// a start, a length, the loss count and the close as plain fields.
    /// `bounded`, `owner` sharing, one producer and one consumer in one context.
    SequentialRing,
    /// The same ring under one lock (ADR 0157 D3): `bounded` and `shared`, any
    /// producers and consumers, a queue that drops, evicts or closes, or one
    /// that declares an exact fullness for several producers or consumers.
    LockedRing,
}

impl QueueAlgorithm {
    /// The algorithm as the RFC names it, for a diagnostic to quote.
    pub fn name(self) -> &'static str {
        match self {
            Self::LamportRing => "Lamport ring",
            Self::Scq => "SCQ data queue",
            Self::LinkedLamportRings => "linked Lamport rings",
            Self::Lscq => "LSCQ (a list of SCQ rings)",
            Self::VyukovMpsc => "Vyukov intrusive MPSC",
            Self::VyukovListWithConsumerFlag => {
                "Vyukov intrusive list with a consumer test-and-set flag"
            }
            Self::SequentialRing => "sequential ring",
            Self::LockedRing => "locked ring",
        }
    }

    /// Whether its correctness depends on a ring that has at least as many
    /// slots as there are participants on a side (Nikolaev 2019 §5.1), so
    /// the ring is sized from `<sce:participants>`.
    pub fn needs_ring_sized_by_participants(self) -> bool {
        matches!(self, Self::Scq | Self::Lscq)
    }
}

/// The algorithm a queue selects and the progress it gives each operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueSelection {
    pub algorithm: QueueAlgorithm,
    pub push: QueueProgress,
    pub pop: QueueProgress,
}

impl QueueSelection {
    /// The strongest progress that both push and pop give: what a
    /// `<sce:progress>` declaration is checked against.
    pub fn reachable(self) -> QueueProgress {
        self.push.min(self.pop)
    }
}

/// Why the selection table has no row for a queue (ADR 0157 D2). Each is
/// refused by name, and none is lowered to a row that gives other outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueNoRow {
    /// A full policy other than `refuse`, or a fullness, that no row of the
    /// storage mode serves: any of them on `intrusive`, a policy other than
    /// `refuse` on `segmented`, and an exact fullness on `segmented` for
    /// several producers or consumers.
    FullPolicyNotForStorage,
    /// `<sce:closable/>` on a storage mode no row of which holds a close:
    /// `intrusive` and `segmented`.
    CloseNotForStorage,
    /// `owner` sharing with `many` on a side: one context cannot be several.
    OwnerQueueInTwoContexts,
}

impl QueueModel {
    /// The RFC §synth-5-P selection table as ADR 0157 D2 gives it: the first
    /// row that matches the storage mode, the sharing, the cardinalities, the
    /// full policy, the close and the fullness. A segmented queue's push is no
    /// stronger than the allocator it is injected with.
    ///
    /// The published rows (the Lamport ring, SCQ, the linked rings, LSCQ, the
    /// Vyukov list) serve a queue that refuses and does not close, as they are
    /// published; a `bounded` queue that drops, evicts or closes, or that
    /// declares an exact fullness the SCQ row cannot keep, takes the locked
    /// ring, and an `owner` one the sequential ring. An `owner` queue of
    /// another storage mode takes that mode's row: a row correct for several
    /// contexts is correct for one, and no sequential row of it exists.
    pub fn selection(&self) -> Result<QueueSelection, QueueNoRow> {
        use QueueAlgorithm as A;
        use QueueCardinality::{Many, One};
        use QueueProgress::{Blocking, LockFree, WaitFree};
        let one_to_one = self.producers == One && self.consumers == One;
        let changes_full = !self.on_full.is_refuse();
        let exact = self.fullness == Some(QueueFullness::Exact);
        match &self.storage {
            QueueStorage::Intrusive if changes_full || self.fullness.is_some() => {
                return Err(QueueNoRow::FullPolicyNotForStorage)
            }
            QueueStorage::Segmented { .. } if changes_full || (exact && !one_to_one) => {
                return Err(QueueNoRow::FullPolicyNotForStorage)
            }
            QueueStorage::Intrusive | QueueStorage::Segmented { .. } if self.closable => {
                return Err(QueueNoRow::CloseNotForStorage)
            }
            _ => {}
        }
        if self.sharing == QueueSharing::Owner && !one_to_one {
            return Err(QueueNoRow::OwnerQueueInTwoContexts);
        }
        // What the published rows serve: a queue that refuses and does not close.
        let published = !changes_full && !self.closable;
        let owner = self.sharing == QueueSharing::Owner;
        let (algorithm, push, pop) = match (&self.storage, self.producers, self.consumers) {
            (QueueStorage::Bounded { .. }, One, One) if owner => {
                (A::SequentialRing, WaitFree, WaitFree)
            }
            (QueueStorage::Bounded { .. }, One, One) if published => {
                (A::LamportRing, WaitFree, WaitFree)
            }
            // SCQ refuses while other participants hold slots, so it keeps a
            // fullness at rest and not an exact one.
            (QueueStorage::Bounded { .. }, _, _) if published && !exact => {
                (A::Scq, LockFree, LockFree)
            }
            (QueueStorage::Bounded { .. }, _, _) => (A::LockedRing, Blocking, Blocking),
            (
                QueueStorage::Segmented {
                    allocator_progress, ..
                },
                One,
                One,
            ) => (
                A::LinkedLamportRings,
                WaitFree.min(*allocator_progress),
                WaitFree,
            ),
            (
                QueueStorage::Segmented {
                    allocator_progress, ..
                },
                _,
                _,
            ) => (A::Lscq, LockFree.min(*allocator_progress), LockFree),
            // One producer is no cheaper than many: the consumer returns the
            // last node by swapping a stub onto the tail, which is the
            // producers' own exchange, so the pop's window is the same.
            (QueueStorage::Intrusive, _, One) => (A::VyukovMpsc, WaitFree, Blocking),
            (QueueStorage::Intrusive, _, Many) => {
                (A::VyukovListWithConsumerFlag, WaitFree, Blocking)
            }
        };
        Ok(QueueSelection {
            algorithm,
            push,
            pop,
        })
    }
}

/// Broadcast-log document — ADR 0062: a bounded log that one producer appends
/// to and any number of readers read, each by a cursor it owns; a full log
/// forgets its oldest entry, and a reader that was too slow is told how many it
/// missed.
///
/// Schema (per `<scxml sce:kind="broadcast-log">` body): `<sce:element-type>`,
/// `<sce:producers>`, `<sce:progress>` and `<sce:retention>` are required and
/// have no default, as for a queue: a reader of the document learns the
/// contract from the document. The producer cardinality and the progress are
/// the queue's own words ([`QueueCardinality`], [`QueueProgress`]); the
/// retention is a count written the two ways a capacity is
/// ([`CapacitySource`]). The log keeps `retention + 1` slots (ADR 0062 §2): the
/// slot being overwritten cannot be promised to a reader.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct BroadcastLogModel {
    pub name: String,
    /// `<sce:element-type>` body text — references another forge kind by
    /// name. Opaque `String` at parse time; resolved cross-doc as a queue's
    /// is.
    pub element_type: String,
    /// `<sce:producers>`. `many` parses and is refused
    /// (`broadcast-log/producers-many-unsupported`, ADR 0062 §8).
    pub producers: QueueCardinality,
    pub progress: QueueProgress,
    /// `<sce:retention entries="N"/>` or `<sce:retention source="deploy"
    /// key="..."/>` — how many of the latest entries a reader may rely on.
    pub retention: CapacitySource,
    /// Post-preprocessor source position of the `<scxml
    /// sce:kind="broadcast-log">` root element (RFC §synth-5-O), for the
    /// SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
    /// Row of `<sce:element-type>`, for the refusals that name the element
    /// document. Skipped from serialization to keep the wire byte-stable, the
    /// way every other `line` on a model is.
    #[serde(skip)]
    pub element_type_line: Option<u32>,
    /// Row of `<sce:progress>`, for the refusals about the progress it
    /// declares. Skipped from serialization for the same reason.
    #[serde(skip)]
    pub progress_line: Option<u32>,
    /// Row of `<sce:retention>`, for the refusals about the slot count.
    /// Skipped from serialization for the same reason.
    #[serde(skip)]
    pub retention_line: Option<u32>,
}

/// The progress a broadcast log's two operations give — one row of the ADR 0062
/// §4 selection table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastLogSelection {
    pub publish: QueueProgress,
    pub read: QueueProgress,
}

impl BroadcastLogSelection {
    /// The strongest progress that both publish and read give: what a
    /// `<sce:progress>` declaration is checked against.
    pub fn reachable(self) -> QueueProgress {
        self.publish.min(self.read)
    }
}

/// The widest stamp a broadcast log keeps, in bits: the target has atomic loads
/// and stores of this width (ADR 0062 §4). A narrower stamp is a concrete
/// obligation the document alone cannot discharge.
pub const BROADCAST_LOG_FULL_STAMP_BITS: u32 = 64;

/// How many publishes a stamp of `stamp_bits` bits tells apart, as the longest
/// delay in operations a reader may be stopped for before it can mistake a later
/// lap for its own: `2^(stamp_bits - 1)`, the top bit being the sequence's sign
/// (ADR 0062 §4: a 32-bit stamp wraps after `2^31` publishes, a 64-bit one stays
/// below `2^63`). A width of 0 is taken as 1 and a width above 64 as 64.
pub const fn broadcast_log_wrap_bound_ops(stamp_bits: u32) -> u64 {
    let exponent = if stamp_bits == 0 {
        0
    } else if stamp_bits > BROADCAST_LOG_FULL_STAMP_BITS {
        BROADCAST_LOG_FULL_STAMP_BITS - 1
    } else {
        stamp_bits - 1
    };
    1u64 << exponent
}

/// Whether the slot count `retention + 1` divides the stamp space `2^stamp_bits`,
/// which is what keeps the slot index `n mod (retention + 1)` continuous across
/// the stamp's wrap (ADR 0062 §4). Only a narrow stamp wraps, so only a narrow
/// stamp asks for it; a full-width stamp is never asked.
pub const fn broadcast_log_slots_divide_the_stamp_space(retention: u32) -> bool {
    (retention as u64 + 1).is_power_of_two()
}

/// The stamp width, in bits, of the Rust runtime's narrow row
/// (`sce_forge_runtime::broadcast_log_narrow::STAMP_BITS`): the row a target
/// without 64-bit atomics gets, in 32-bit stamps held in pointer-width atomics.
/// A test reads the runtime's constant and holds the two equal; the C11 runtime's
/// narrow row keeps the same width (`SCE_BLOGN_STAMP_BITS` in
/// `backends/c/forge-runtime/include/sce/c/forge/broadcast_log_narrow.h`), held equal by
/// a test as well.
pub const BROADCAST_LOG_NARROW_STAMP_BITS: u32 = 32;

/// The longest pause, in publishes, a deploy may rely on for a log of `retention`
/// whose stamp is `stamp_bits` wide: `2^(stamp_bits - 1) - (retention + 1)`, and 0
/// when the slots alone fill that (ADR 0062 §4, "Stamp width").
///
/// The stamp tells `K = 2^(stamp_bits - 1)` publishes of one slot apart, and a
/// reader gets the answers of the specification while the newest publish begun is
/// at most `K` entries past its cursor during each read
/// (`backends/rust/forge-runtime/src/broadcast_log_core.rs` states and proves it). A
/// read leaves the cursor within `retention` of the head it loaded and one publish
/// may be in flight, so the newest begun is at most `P + (retention + 1)` past the
/// cursor of the next read when `P` publishes are begun between that head load and
/// the last access of the next read: the hypothesis holds exactly when
/// `P <= K - (retention + 1)`. That `P` is what a deploy's `min_wrap_ops` states for a
/// log, and what this is the bound of. A width of 0 or 1 is taken as 2, and a width
/// above 64 as 64.
pub const fn broadcast_log_longest_pause_ops(stamp_bits: u32, retention: u32) -> u64 {
    let half = broadcast_log_wrap_bound_ops(if stamp_bits < 2 { 2 } else { stamp_bits });
    half.saturating_sub(retention as u64 + 1)
}

impl BroadcastLogModel {
    /// The ADR 0062 §4 selection table. The one row is a single producer: its
    /// publish and every read are wait-free on loads and stores alone. `None`
    /// for `producers` `many`, which no row serves (ADR 0062 §8): a claimed but
    /// unpublished sequence number is a hole that readers can neither return
    /// nor skip.
    pub fn selection(&self) -> Option<BroadcastLogSelection> {
        match self.producers {
            QueueCardinality::One => Some(BroadcastLogSelection {
                publish: QueueProgress::WaitFree,
                read: QueueProgress::WaitFree,
            }),
            QueueCardinality::Many => None,
        }
    }
}

/// Worker document — RFC §synth-5-D concurrent execution context driven
/// by a `<sce:link-rx>` source.
///
/// Schema (per `<scxml sce:kind="worker">` body):
/// - `<sce:link-rx ref="...">` (required) — `<scxml sce:kind="link">`
///   document that drives this worker. Cross-resolution validator:
///   `worker/link-rx-ref-unknown`.
/// - `<sce:inbox ref="..."/>` (required) — alias of an imported
///   `<sce:import kind="queue">` with one consumer. The worker's producer
///   and consumer halves are that queue's handles.
/// - `<sce:outbox ref="...">` (optional) — recipient worker/state-
///   machine inbox for emitted events. Three cross-resolution
///   validators (`worker/outbox-ref-unknown` +
///   `worker/outbox-target-wrong-kind` +
///   `worker/outbox-target-suffix-invalid`) live in
///   `validate_worker_outbox_references`.
///   Parser keeps `outbox` as an opaque
///   `Option<String>`; semantic resolution against statechart +
///   worker recipients happens against the
///   [`crate::forge::cross_doc_registry::SceCrossDocRegistry`] in
///   the orchestrator pass.
/// - `<sce:body>` (optional, usually empty per §synth-5-D) — SCXML
///   actions. The parser scans for `worker/shared-mutable-state` violations
///   (any `<sce:import kind="worker">` in the document, plus body
///   SCXML data-refs to foreign namespaces).
///
/// MCU-class kind (RFC §synth-5-J-4): Rust + C11 emitters only. cpp/kotlin/
/// go/python rejection via the existing `codegen/mcu-class-kind-on-non-
/// mcu-language` family.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct WorkerModel {
    pub name: String,
    /// `<sce:link-rx ref="...">` — required driver source. §synth-5-D
    /// phrasing "drives this worker" → required. Empty-ref parse
    /// rejects; cross-ref resolution against `SceCrossDocRegistry`
    /// raises `worker/link-rx-ref-unknown`.
    pub link_rx: String,
    /// `<sce:inbox ref="..."/>` — required typed event queue.
    pub inbox: InboxConfig,
    /// `<sce:outbox ref="...">` — optional recipient inbox. When
    /// absent, the worker only injects events into the parent state
    /// machine via `<sce:link-rx>`-driven event mapping.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outbox: Option<String>,
    /// SCE Protocol-Synthesis RFC §synth-5-O: post-preprocessor source
    /// position of the `<scxml sce:kind="worker">` root element.
    /// Drives the per-kind body function's SCE-MAP marker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

// ── Forge document ─────────────────────────────────────────────

/// Top-level forge document — dispatched by `sce:kind` on `<scxml>` root.
///
/// `Statechart(Box<SCXMLModel>)` is the W3C SCXML arm — added with
/// AST-export v1 to close the internal symmetry left
/// open by the Forge-only first cut. The `Box` keeps the enum size
/// bounded by the largest forge variant: `size_of::<SCXMLModel>() ==
/// 816` bytes (measured at landing), while the largest forge model
/// (CodecModel) is 312 bytes. Inlining SCXMLModel would inflate
/// every `ForgeDocument` allocation by ~500 bytes regardless of
/// which variant carries data — boxing pays one indirection on the
/// statechart arm only.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "kind")]
pub enum ForgeDocument {
    #[serde(rename = "statechart")]
    Statechart(Box<crate::model::SCXMLModel>),
    #[serde(rename = "transform")]
    Transform(TransformModel),
    #[serde(rename = "lookup")]
    Lookup(LookupModel),
    #[serde(rename = "condition")]
    Condition(ConditionModel),
    #[serde(rename = "codec")]
    Codec(CodecModel),
    #[serde(rename = "validator")]
    Validator(ValidatorModel),
    #[serde(rename = "procedure")]
    Procedure(ProcedureModel),
    #[serde(rename = "filter")]
    Filter(FilterModel),
    #[serde(rename = "interpolation")]
    Interpolation(InterpolationModel),
    #[serde(rename = "timer")]
    Timer(TimerModel),
    #[serde(rename = "observer")]
    Observer(ObserverModel),
    #[serde(rename = "algorithm")]
    Algorithm(AlgorithmModel),
    #[serde(rename = "link")]
    Link(LinkModel),
    #[serde(rename = "buffer-pool")]
    BufferPool(BufferPoolModel),
    #[serde(rename = "worker")]
    Worker(WorkerModel),
    #[serde(rename = "bounded-collection")]
    BoundedCollection(BoundedCollectionModel),
    #[serde(rename = "enum")]
    Enum(EnumModel),
    /// Typed `_event.data` payload contract.
    /// Parse-time metadata plus per-backend payload struct
    /// codegen. See [`EventSchemaModel`].
    #[serde(rename = "event-schema")]
    EventSchema(EventSchemaModel),
    /// FIFO handed between execution contexts. See [`QueueModel`].
    #[serde(rename = "queue")]
    Queue(QueueModel),
    /// The features of a product line. See [`FeaturesModel`].
    #[serde(rename = "feature-model")]
    FeatureModel(FeaturesModel),
    /// A bounded log read by cursors its readers own. See [`BroadcastLogModel`].
    #[serde(rename = "broadcast-log")]
    BroadcastLog(BroadcastLogModel),
    /// A text with typed holes. See [`TextTemplateModel`].
    #[serde(rename = "text-template")]
    TextTemplate(TextTemplateModel),
    /// A value that is one of several shapes, told by its tag. See
    /// [`UnionModel`].
    #[serde(rename = "union")]
    Union(UnionModel),
    /// A template of the test profile. See [`TestTemplateModel`].
    #[serde(rename = "test-template")]
    TestTemplate(TestTemplateModel),
    /// A port type of the test profile. See [`TestPortTypeModel`].
    #[serde(rename = "test-port-type")]
    TestPortType(TestPortTypeModel),
    /// A test configuration. See [`TestConfigurationModel`].
    #[serde(rename = "test-configuration")]
    TestConfiguration(TestConfigurationModel),
    /// A test case. See [`TestCaseModel`].
    #[serde(rename = "test-case")]
    TestCase(TestCaseModel),
    /// A test suite. See [`TestSuiteModel`].
    #[serde(rename = "test-suite")]
    TestSuite(TestSuiteModel),
    /// What one machine, or a deployment of machines, promises. See
    /// [`PropertiesModel`].
    #[serde(rename = "properties")]
    Properties(PropertiesModel),
    /// The finite values a search of one machine, or of a deployment of
    /// machines, is made over. See [`ExplorationModel`].
    #[serde(rename = "exploration")]
    Exploration(ExplorationModel),
    /// A read model, or a document of relations. See [`ViewModel`].
    #[serde(rename = "view")]
    View(ViewModel),
    /// A recursive group of types, records and unions that name each other.
    /// See [`InductiveModel`].
    #[serde(rename = "inductive")]
    Inductive(InductiveModel),
    /// The boundary below which code is neither generated nor written in a
    /// document, and its contracts. See [`SeamModel`].
    #[serde(rename = "seam")]
    Seam(SeamModel),
    /// An exact integer function written as TOSA's operator graph. See
    /// [`TensorGraphModel`].
    #[serde(rename = "tensor-graph")]
    TensorGraph(TensorGraphModel),
    /// The texts of one message set in one language. See
    /// [`MessageCatalogModel`].
    #[serde(rename = "message-catalog")]
    MessageCatalog(MessageCatalogModel),
}

impl ForgeDocument {
    pub fn name(&self) -> &str {
        match self {
            Self::Statechart(m) => &m.name,
            Self::Transform(m) => &m.name,
            Self::Lookup(m) => &m.name,
            Self::Condition(m) => &m.name,
            Self::Codec(m) => &m.name,
            Self::Validator(m) => &m.name,
            Self::Procedure(m) => &m.name,
            Self::Filter(m) => &m.name,
            Self::Interpolation(m) => &m.name,
            Self::Timer(m) => &m.name,
            Self::Observer(m) => &m.name,
            Self::Algorithm(m) => &m.name,
            Self::Link(m) => &m.name,
            Self::BufferPool(m) => &m.name,
            Self::Worker(m) => &m.name,
            Self::BoundedCollection(m) => &m.name,
            Self::Enum(m) => &m.name,
            Self::EventSchema(m) => &m.name,
            Self::Queue(m) => &m.name,
            Self::FeatureModel(m) => &m.name,
            Self::BroadcastLog(m) => &m.name,
            Self::TextTemplate(m) => &m.name,
            Self::Union(m) => &m.name,
            Self::TestTemplate(m) => &m.name,
            Self::TestPortType(m) => &m.name,
            Self::TestConfiguration(m) => &m.name,
            Self::TestCase(m) => &m.name,
            Self::TestSuite(m) => &m.name,
            Self::Properties(m) => &m.name,
            Self::Exploration(m) => &m.name,
            Self::View(m) => &m.name,
            Self::Inductive(m) => &m.name,
            Self::Seam(m) => &m.name,
            Self::TensorGraph(m) => &m.name,
            Self::MessageCatalog(m) => &m.name,
        }
    }

    pub fn kind(&self) -> ForgeKind {
        match self {
            // A `test-component` is a statechart the statechart parser read
            // (docs/SCE_TEST_PROFILE.md §11.5), and its model says which.
            Self::Statechart(m) => m.kind(),
            Self::Transform(_) => ForgeKind::Transform,
            Self::Lookup(_) => ForgeKind::Lookup,
            Self::Condition(_) => ForgeKind::Condition,
            Self::Codec(_) => ForgeKind::Codec,
            Self::Validator(_) => ForgeKind::Validator,
            Self::Procedure(_) => ForgeKind::Procedure,
            Self::Filter(_) => ForgeKind::Filter,
            Self::Interpolation(_) => ForgeKind::Interpolation,
            Self::Timer(_) => ForgeKind::Timer,
            Self::Observer(_) => ForgeKind::Observer,
            Self::Algorithm(_) => ForgeKind::Algorithm,
            Self::Link(_) => ForgeKind::Link,
            Self::BufferPool(_) => ForgeKind::BufferPool,
            Self::Worker(_) => ForgeKind::Worker,
            Self::BoundedCollection(_) => ForgeKind::BoundedCollection,
            Self::Enum(_) => ForgeKind::Enum,
            Self::EventSchema(_) => ForgeKind::EventSchema,
            Self::Queue(_) => ForgeKind::Queue,
            Self::FeatureModel(_) => ForgeKind::FeatureModel,
            Self::BroadcastLog(_) => ForgeKind::BroadcastLog,
            Self::TextTemplate(_) => ForgeKind::TextTemplate,
            Self::Union(_) => ForgeKind::Union,
            Self::TestTemplate(_) => ForgeKind::TestTemplate,
            Self::TestPortType(_) => ForgeKind::TestPortType,
            Self::TestConfiguration(_) => ForgeKind::TestConfiguration,
            Self::TestCase(_) => ForgeKind::TestCase,
            Self::TestSuite(_) => ForgeKind::TestSuite,
            Self::Properties(_) => ForgeKind::Properties,
            Self::Exploration(_) => ForgeKind::Exploration,
            Self::View(_) => ForgeKind::View,
            Self::Inductive(_) => ForgeKind::Inductive,
            Self::Seam(_) => ForgeKind::Seam,
            Self::TensorGraph(_) => ForgeKind::TensorGraph,
            Self::MessageCatalog(_) => ForgeKind::MessageCatalog,
        }
    }

    /// The typed fields this document exposes as a record, in declaration
    /// order — read by an importing document as `alias.field`, and by a
    /// bounded collection's `index-by` as a field of its element — or
    /// `None` for a kind that is not read as a record.
    ///
    /// ⚠ `None` and an empty list are different answers. An empty list
    /// says the document IS read as a record and declares nothing there,
    /// so any `alias.x` is refused; `None` says `alias.x` is not a field
    /// read at all — a stateless kind is called as `alias(…)`, a
    /// method-only stateful kind as `alias.method(…)`, and a vocabulary is
    /// reached another way. Refusing `pool.free_count()` as an unknown
    /// field would be wrong, which is why the method-only kinds are `None`.
    ///
    /// ⚠ One answer for every reader: the import enrichment that registers
    /// an alias's members for the expression layer, and the collection
    /// `index-by` check. Three copies of this match existed, two of them
    /// "mirrored 1:1", and they had already begun to differ on what a
    /// timer was.
    pub fn record_fields(&self) -> Option<Vec<(String, SceType)>> {
        let fields = |fs: &[ForgeField]| {
            fs.iter()
                .map(|f| (f.id.clone(), f.sce_type.clone()))
                .collect::<Vec<_>>()
        };
        Some(match self {
            Self::Codec(m) => m
                .fields
                .iter()
                .map(|f| (f.id.clone(), f.sce_type.clone()))
                .collect(),
            // A validator exposes the validated inputs; its previous
            // values are internal.
            Self::Validator(m) => fields(&m.inputs),
            Self::Filter(m) => vec![
                (m.output.id.clone(), m.output.sce_type.clone()),
                (m.input.id.clone(), m.input.sce_type.clone()),
            ],
            Self::Observer(m) => fields(&m.inputs),
            Self::Procedure(m) => {
                let mut out = fields(&m.inputs);
                out.extend(fields(&m.internals));
                out
            }
            // The alias of a bounded collection is read as `alias.x` and
            // declares nothing there: an element's fields are reached
            // through the foreach item, not through the collection.
            Self::BoundedCollection(_) => Vec::new(),
            // Method-only stateful kinds: their state is reached through
            // methods emitted at codegen time.
            Self::Timer(_) | Self::Link(_) | Self::BufferPool(_) | Self::Worker(_) => return None,
            // A queue is reached through its handles' methods, not through
            // fields of a record.
            Self::Queue(_) => return None,
            // Stateless kinds are called as `alias(…)`.
            Self::Statechart(_)
            | Self::Transform(_)
            | Self::Condition(_)
            | Self::Lookup(_)
            | Self::Interpolation(_)
            | Self::Algorithm(_) => return None,
            // An enum's variants are read as `<alias>.<variant>` through
            // the cross-kind binding pass, and an event schema's fields as
            // `_event.data.<field>` by event name — neither through the
            // alias as a record.
            Self::Enum(_) | Self::EventSchema(_) => return None,
            // A feature model is read by its importer's conditions, by
            // feature name, never through its alias.
            Self::FeatureModel(_) => return None,
            // A log is reached through its producer handle and its readers'
            // cursors, not through fields of a record.
            Self::BroadcastLog(_) => return None,
            // A template is rendered by `<sce:render>`, which names its holes;
            // none of them is read through the alias as a field.
            Self::TextTemplate(_) => return None,
            // A union is a type a field, a variable or a slot holds; its
            // document is not read through its alias as a record.
            Self::Union(_) => return None,
            // The documents of the test profile are named by the documents
            // that import them (a template by a send or a receive, a port
            // type by a port, a configuration by a test case, a test case by
            // a suite), never read through an alias as a record
            // (docs/SCE_TEST_PROFILE.md §11).
            Self::TestTemplate(_)
            | Self::TestPortType(_)
            | Self::TestConfiguration(_)
            | Self::TestCase(_)
            | Self::TestSuite(_) => return None,
            // The documents of a formal judgement name a machine by its file
            // and are read by the judge, never through an alias
            // (docs/adr/0115, D15).
            Self::Properties(_) | Self::Exploration(_) => return None,
            // A view's value is read where a machine holds it (docs/adr/0151,
            // D9), never through the alias of its document as a record.
            Self::View(_) => return None,
            // An inductive document declares types, each imported one member at
            // a time (docs/adr/0164, D1); its alias is never read as a record.
            Self::Inductive(_) => return None,
            // A seam is implemented by a deployment and named by the documents
            // that call it (docs/adr/0170, D8); its alias is never read as a
            // record.
            Self::Seam(_) => return None,
            // A tensor graph's values are tensors, read where its function is
            // called (docs/adr/0177, D5), never through its alias as a record.
            Self::TensorGraph(_) => return None,
            // A catalog holds the texts of its message set's cases, which no
            // expression reads (docs/adr/0158, D5).
            Self::MessageCatalog(_) => return None,
        })
    }

    /// Precise runtime dependency for this parsed document.
    ///
    /// Unlike `ForgeKind::max_runtime_dep()` which returns the conservative
    /// upper bound, this inspects the actual parsed model to determine the
    /// exact tier. Content-dependent kinds:
    ///   - Procedure: L1 (guard-only) = None, L2 (event-driven) = ForgeRuntime.
    ///   - Lookup: string output (enum dispatch) = None, numeric = ForgeRuntime.
    pub fn runtime_dep(&self) -> RuntimeDep {
        match self {
            // W3C SCXML statechart — built on the SCE runtime
            // (sce_runtime). Matches `ForgeKind::Statechart`'s
            // conservative upper bound; AST export does not change
            // the runtime tier semantics. A `test-component`'s tier is its
            // kind's, a statechart's (docs/SCE_TEST_PROFILE.md §12.3).
            Self::Statechart(m) => m.kind().max_runtime_dep(),
            Self::Transform(_) | Self::Condition(_) | Self::Codec(_) | Self::Validator(_) => {
                RuntimeDep::None
            }
            Self::Lookup(m) => {
                if m.output_is_string() {
                    RuntimeDep::None
                } else {
                    RuntimeDep::ForgeRuntime
                }
            }
            Self::Filter(_) | Self::Interpolation(_) | Self::Observer(_) => {
                RuntimeDep::ForgeRuntime
            }
            Self::Timer(_) => RuntimeDep::ForgeRuntimeHal,
            Self::Procedure(m) => {
                if m.is_l2() {
                    RuntimeDep::ForgeRuntime
                } else {
                    RuntimeDep::None
                }
            }
            // RFC §synth-5-A: free function over language-native loops/locals —
            // and, when it declares `may-fail`, the runtime's checked
            // arithmetic helpers (SCE_FORGE.md §3.4.1), or, when it returns a
            // text, the runtime's hold of it to the return's bound
            // (docs/adr/0184, D1).
            Self::Algorithm(m) => {
                if m.signature.may_fail || m.signature.returns_text() {
                    RuntimeDep::ForgeRuntime
                } else {
                    RuntimeDep::None
                }
            }
            // RFC §synth-5-C: trait surface owned by SCE's `sce-link-runtime`;
            // per-OS impls live downstream. SCE-side tier `None`.
            Self::Link(_) => RuntimeDep::None,
            // RFC §synth-5-E: self-contained slot table
            // — no SCE-side runtime helper crate. Cache maintenance ops
            // route through §synth-5-I intrinsics; tier `None`.
            Self::BufferPool(_) => RuntimeDep::None,
            // RFC §synth-5-D: heapless::spsc on Rust + bare ring-buffer on C11
            // with §synth-5-I atomic intrinsics. No SCE-side runtime helper.
            Self::Worker(_) => RuntimeDep::None,
            // RFC §synth-5-L: self-contained slot table per
            // backend (heapless::Vec / std::array / Array+BooleanArray /
            // fixed array + mask / list + bytearray / C array + bitmap).
            // No SCE-side runtime helper crate. Cross-backend parity is
            // codegen-time (§synth-6.2.6).
            Self::BoundedCollection(_) => RuntimeDep::None,
            // Enum is a pure type declaration —
            // codegen lowers to a backend-native typed enum without
            // any SCE-side runtime helper.
            Self::Enum(_) => RuntimeDep::None,
            // EventSchema's codegen
            // emits a per-backend payload struct (typed fields only,
            // typed-Enum fields reference the Enum kind's emitted
            // type by qualified name). No SCE-side runtime helper —
            // matches Enum's stance.
            Self::EventSchema(_) => RuntimeDep::None,
            // The queue types live in `sce_forge_runtime::queue`.
            Self::Queue(_) => RuntimeDep::ForgeRuntime,
            // A declaration emits nothing, so it depends on nothing.
            Self::FeatureModel(_) => RuntimeDep::None,
            // The log's algorithm lives in the language's forge runtime.
            Self::BroadcastLog(_) => RuntimeDep::ForgeRuntime,
            // An untrusted hole's markers are removed by the forge runtime's
            // one function for it; a template with none calls nothing of it.
            Self::TextTemplate(m) => {
                if m.fence.is_some() {
                    RuntimeDep::ForgeRuntime
                } else {
                    RuntimeDep::None
                }
            }
            // A union's unit is a sum type of the language's own.
            Self::Union(_) => RuntimeDep::None,
            // The unit of a template over a record, the type of a message,
            // writes the message's type name and canonical form in the test
            // log with the SCE runtime's test module (docs/SCE_TEST_PROFILE.md
            // §12.5); a template over another type names no runtime. A port
            // type writes no file. The tables of a configuration, a test case
            // and a suite are their kinds', on the SCE runtime.
            Self::TestTemplate(m) => {
                if m.is_over_record() {
                    RuntimeDep::SceRuntime
                } else {
                    RuntimeDep::None
                }
            }
            Self::TestPortType(_) => RuntimeDep::None,
            Self::TestConfiguration(_) | Self::TestCase(_) | Self::TestSuite(_) => {
                self.kind().max_runtime_dep()
            }
            // A declaration emits nothing, so it depends on nothing.
            Self::Properties(_) | Self::Exploration(_) => RuntimeDep::None,
            Self::View(_) => self.kind().max_runtime_dep(),
            // No backend lowers an inductive document yet (docs/adr/0164, D13).
            Self::Inductive(_) => RuntimeDep::None,
            Self::Seam(_) => self.kind().max_runtime_dep(),
            // A graph's function names the forge runtime's algorithm failure
            // only where it checks its inputs at its entry (docs/adr/0177, D7).
            Self::TensorGraph(m) => {
                if crate::forge::tensor_graph::checks_its_domain(m) {
                    RuntimeDep::ForgeRuntime
                } else {
                    RuntimeDep::None
                }
            }
            Self::MessageCatalog(_) => self.kind().max_runtime_dep(),
        }
    }
}

// ── Properties and exploration kinds ───────────────────────────

/// Properties document — docs/adr/0115, D15: what one machine promises, over
/// the observations a user of it makes, one at the end of each macrostep.
///
/// Schema (per `<scxml sce:kind="properties">` body): one `<sce:machine
/// src>`, the document the properties are of; any number of `<sce:observer id
/// src>`, each a statechart that takes every observation as its event and
/// remembers what a property needs; at most one `<sce:assume>`, what the
/// machine assumes of its environment, which may also hold one `<sce:arrival
/// when="settled"/>`; one `<sce:guarantee>`, what the machine guarantees
/// under it; and at most one `<sce:refines>`, a promise module the machine
/// refines (docs/adr/0156, D6), without which the guarantee is required. The
/// blocks hold properties in the five forms of D15
/// ([`PropertyForm`]), each named by the `sce:req` token it states. The
/// parser holds the document to its shape; what a condition reads, and which
/// forms the model has a translation for, are judged where the machine is in
/// hand (`sce_gen_formal::formal::properties`).
///
/// A properties document may be of a deployment of machines in place of one
/// machine (docs/adr/0214, D8): one `<sce:deployment src>` where the
/// `<sce:machine src>` would stand, the deployment's YAML, and conditions
/// that read each machine of it by its name there. Exactly one of the two is
/// written ([`PropertiesModel::subject`]). The properties of a deployment may
/// also hold the argument by which they follow from each machine's own
/// (docs/adr/0214, D9): a `<sce:contract machine properties>` for a machine,
/// its own properties document, and a `<sce:discharge assume of by from>`
/// for each assumption of one machine a guarantee of another discharges.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertiesModel {
    pub name: String,
    /// The `src` of `<sce:machine>`, as written: the document the
    /// properties are of, relative to this one. None where the properties
    /// are of a deployment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The `src` of `<sce:deployment>`, as written: the deployment the
    /// properties are of, relative to this one (docs/adr/0214, D8). None
    /// where they are of one machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// The `<sce:contract>` elements of the properties of a deployment, in
    /// document order (docs/adr/0214, D9): for a machine of it, the
    /// properties that machine is judged alone by.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<PropertyContract>,
    /// The `<sce:discharge>` elements of the properties of a deployment, in
    /// document order (docs/adr/0214, D9): each names an assumption of one
    /// machine and the guarantee of another that discharges it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discharges: Vec<PropertyDischarge>,
    /// The `<sce:observer>` elements in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub observers: Vec<PropertyObserver>,
    /// The properties of `<sce:assume>` in document order: what the machine
    /// assumes of the events that come to it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumptions: Vec<Property>,
    /// `<sce:arrival when="settled"/>` in `<sce:assume>`: the host gives the
    /// machine its next event from outside only when it is settled, running
    /// with its macrostep ended and its external queue empty. A form of its
    /// own, written only as an assumption, since no observation shows it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub arrives_settled: bool,
    /// The properties of `<sce:guarantee>` in document order: what the machine
    /// guarantees while its assumptions hold. Empty only where the document
    /// declares a refinement or a statement of two runs, which is then all it
    /// guarantees.
    pub guarantees: Vec<Property>,
    /// The `<sce:invariant>` elements in document order (docs/adr/0115, D16):
    /// what the machine keeps true of its own state, judged with its
    /// properties and no part of what it guarantees.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<PropertyInvariant>,
    /// The `<sce:noninterference>` statements of `<sce:guarantee>`, in
    /// document order (docs/adr/0151, D7 and D10): properties of two runs of
    /// the machine, judged on its self-composition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub noninterference: Vec<PropertyNoninterference>,
    /// `<sce:refines>`: the promise module the machine refines, and the map
    /// of each of its constants and variables (docs/adr/0156, D6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refinement: Option<PropertyRefinement>,
    /// Post-preprocessor source position of the `<scxml sce:kind="properties">`
    /// root element, which a refusal of the document as a whole names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// What a properties or an exploration document is of: one machine, by its
/// document, or a deployment of machines, by its YAML (docs/adr/0214, D7 and
/// D8), each as the document writes its `src`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgedSubject<'a> {
    Machine(&'a str),
    Deployment(&'a str),
}

impl<'a> JudgedSubject<'a> {
    /// The subject a document names by its `machine` and its `deployment`,
    /// exactly one of which the parser reads; none where neither is written,
    /// which no document the parser read is.
    fn of(machine: &'a Option<String>, deployment: &'a Option<String>) -> Option<Self> {
        match (machine, deployment) {
            (Some(machine), None) => Some(Self::Machine(machine)),
            (None, Some(deployment)) => Some(Self::Deployment(deployment)),
            _ => None,
        }
    }

    /// The `src` as written, of either.
    pub fn src(self) -> &'a str {
        match self {
            Self::Machine(src) | Self::Deployment(src) => src,
        }
    }
}

impl PropertiesModel {
    /// What the properties are of.
    pub fn subject(&self) -> Option<JudgedSubject<'_>> {
        JudgedSubject::of(&self.machine, &self.deployment)
    }
}

/// One `<sce:contract machine properties>` of the properties of a deployment
/// (docs/adr/0214, D9): the properties one machine of it is judged alone by,
/// what it assumes of its peers and what it guarantees them.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyContract {
    /// The machine's name in the deployment.
    pub machine: String,
    /// The machine's own properties document, relative to this one.
    pub properties: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:discharge assume of by from>` of the properties of a deployment
/// (docs/adr/0214, D9): the assumption `assume` of the machine `of` is
/// discharged by the guarantee `by` of the machine `from`, over the wire
/// from the one to the other. Whether the guarantee implies the assumption,
/// and whether it holds, are judged where the machines are in hand
/// (`sce_gen_formal::formal::properties::composition`).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyDischarge {
    /// The `sce:req` token of the assumption discharged.
    pub assume: String,
    /// The machine that assumes it, by its name in the deployment.
    pub of: String,
    /// The `sce:req` token of the guarantee that discharges it.
    pub by: String,
    /// The machine that keeps the guarantee, by its name in the deployment.
    pub from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:noninterference req view>` of the guarantee of a
/// [`PropertiesModel`] (docs/adr/0151, D7 and D10), a property of two runs of
/// the machine: with `view`, what each viewer is shown of the view the
/// machine imports under that alias is the same in two runs whose rows that
/// viewer may read are the same (D7); without it, what leaves the machine is
/// the same in two runs that differ only in its filtered tables (D10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyNoninterference {
    /// The `sce:req` token the statement states, which names it.
    pub req: String,
    /// The alias the machine imports the view under, as `sce:view` names it;
    /// none for the statement of the machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:observer>` of a [`PropertiesModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyObserver {
    /// The name a condition reads the observer by (`id.In('s')`).
    pub id: String,
    /// The observer's document, relative to the properties document.
    pub src: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:invariant id cond>` of a [`PropertiesModel`] (docs/adr/0115,
/// D16): a condition of the machine's states and of every `<data>` it holds,
/// whether it publishes it or not, that holds of every observation.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyInvariant {
    /// The identifier that names it, taken by no `sce:req` of the document.
    pub id: String,
    /// The condition, as the document writes it.
    pub cond: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One property of a [`PropertiesModel`], an assumption or a guarantee.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct Property {
    /// The `sce:req` token the property states, which names it.
    pub req: String,
    /// What the property says.
    #[serde(flatten)]
    pub form: PropertyForm,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The forms of a property (docs/adr/0115, D15). Each condition is an
/// expression of the last observation and of the observers' states, written
/// as the document writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "form", rename_all = "kebab-case")]
pub enum PropertyForm {
    /// `<sce:always cond>`: the condition holds of every observation.
    Always { cond: String },
    /// `<sce:step cond>`: the condition holds between an observation and the
    /// one before it, which the condition reads through `previous(...)`.
    Step { cond: String },
    /// `<sce:recurs cond unless>`: the condition holds again and again,
    /// unless from some moment `unless` always does.
    Recurs {
        cond: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unless: Option<String>,
    },
    /// `<sce:leads-to from to>`: after an observation where `from` holds, one
    /// comes where `to` does.
    LeadsTo { from: String, to: String },
    /// `<sce:possible cond from>`: from every reachable state a state where the
    /// condition holds can still be reached; with `from`, from every
    /// reachable state where `from` holds.
    Possible {
        cond: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
}

impl PropertyForm {
    /// The element the form is written as, without its prefix.
    pub fn element(&self) -> &'static str {
        match self {
            PropertyForm::Always { .. } => "always",
            PropertyForm::Step { .. } => "step",
            PropertyForm::Recurs { .. } => "recurs",
            PropertyForm::LeadsTo { .. } => "leads-to",
            PropertyForm::Possible { .. } => "possible",
        }
    }
}

/// `<sce:refines req src spec>` of a [`PropertiesModel`] (docs/adr/0156, D6):
/// the machine refines a promise module its user writes, under a map of each
/// of the promise's constants and variables (Abadi and Lamport 1991). Which
/// names the promise declares, and what a map reads, are judged where the
/// promise is in hand (`sce_gen_formal::formal::properties`).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct PropertyRefinement {
    /// The `sce:req` token the refinement states, which names it.
    pub req: String,
    /// The promise module, relative to the properties document.
    pub src: String,
    /// The definition of the promise that is its specification.
    pub spec: String,
    /// The `<sce:map>` elements in document order.
    pub maps: Vec<RefinementMap>,
    /// The `<sce:prophecy>` elements in document order: the prophecy
    /// variables a map may read.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prophecies: Vec<RefinementProphecy>,
    /// The `<sce:clause>` elements in document order: the actions of the
    /// promise whose steps of the mapped state are exported (D16).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clauses: Vec<RefinementClause>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:map name>` of a [`PropertyRefinement`]: the value a constant or a
/// variable of the promise takes, the value of the first case whose condition
/// holds, else `otherwise`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RefinementMap {
    /// The constant or variable of the promise it gives.
    pub name: String,
    /// The `<sce:case>` elements in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cases: Vec<RefinementCase>,
    /// The value where no case holds: the map's own `expr` or `value`, or
    /// its `<sce:otherwise>`.
    pub otherwise: RefinementValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:case when>` of a [`RefinementMap`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RefinementCase {
    /// The condition under which the case gives its value.
    pub when: String,
    /// The value it gives.
    pub then: RefinementValue,
}

/// A value of a [`RefinementMap`], as the document writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RefinementValue {
    /// `expr`: an expression of the observation, the observers and the
    /// prophecies.
    Expr(String),
    /// `value`: a text, which the promise reads as a text, its code points.
    Text(String),
}

/// One `<sce:prophecy id predicts when>` of a [`PropertyRefinement`]: a
/// boolean that guesses the value `predicts` has at the next observation where
/// `when` holds, or at the next observation where `when` is absent
/// (Lamport and Merz 2022).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RefinementProphecy {
    /// The name a map reads it by (`prophecy('id')`).
    pub id: String,
    /// The condition it predicts.
    pub predicts: String,
    /// The condition of the observation it predicts; every observation where
    /// absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:clause action>` of a [`PropertyRefinement`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RefinementClause {
    /// The action of the promise, a definition that takes no parameter.
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// Exploration document — docs/adr/0115, D15: the finite values a search of
/// one machine is made over. It claims nothing and is no part of the
/// specification, and a build never reads it.
///
/// Schema (per `<scxml sce:kind="exploration">` body): one `<sce:machine
/// src features>`, the document explored and, where it carries feature
/// conditions (ADR 0057), the features the machine is built with; and at most
/// one `<sce:outside most>` holding one `<sce:event name>` per event that may
/// come from outside, with `most` the most of them that come in one run,
/// written exactly where the properties do not assume `<sce:arrival
/// when="settled"/>`. A document with no `<sce:outside>` lets none come. What
/// comes to a child session the machine's model composes, where the child
/// talks to a peer, is named the same way in an `<sce:outside invoke most>` of
/// its own (docs/adr/0261, D4).
///
/// What the environment gives beside the events is made finite the same way,
/// each set by the `<sce:value>` elements that name its values, a JSON value
/// each (a byte string written `{"hex": "..."}`): the data an event from
/// outside may carry, one set per `<sce:event>`; the value a `<data
/// sce:from="deployment">` holds, chosen once when the session starts, one
/// `<sce:deployed data>` each; the value an input of the host's
/// (`sce:direction="in"`) holds, chosen anew as each turn opens, one
/// `<sce:sampled data>` each; and the records a payload a host verifies may
/// read as, one `<sce:decoded schema>` per schema a `sce:payload` names.
///
/// An exploration may be of a deployment of machines in place of one machine
/// (docs/adr/0214, D7): one `<sce:deployment src>` where the `<sce:machine
/// src>` would stand, one `<sce:member machine exploration>` for each
/// machine of the product, at most one `<sce:wire most>`, at most one
/// `<sce:journal most>` (D5) and at most one `<sce:group most>` (D6), or in
/// their place one `<sce:composed/>`, which searches no product (D9). It
/// names no event and no value itself: each member's exploration names what
/// the environment gives that member. Exactly one of the machine and the
/// deployment is written ([`ExplorationModel::subject`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExplorationModel {
    pub name: String,
    /// The `src` of `<sce:machine>`, as written: the document explored,
    /// relative to this one. None where a deployment is explored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    /// The `src` of `<sce:deployment>`, as written: the deployment
    /// explored, relative to this one (docs/adr/0214, D7). None where one
    /// machine is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// The `<sce:member>` elements of an exploration of a deployment, in
    /// document order: the machines of the product.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<ExploredMember>,
    /// The `most` of `<sce:wire>`: the most events a wire of the product
    /// holds at once; none where the exploration writes no `<sce:wire>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire: Option<u32>,
    /// The `most` of `<sce:journal>`: the most entries a journal a member of
    /// the product follows holds (docs/adr/0214, D5 and D7); none where the
    /// exploration writes no `<sce:journal>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal: Option<u32>,
    /// The `most` of `<sce:group>`: the most changes a causal group of the
    /// product holds (docs/adr/0214, D6 and D7); none where the exploration
    /// writes no `<sce:group>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// `<sce:composed/>` in an exploration of a deployment (docs/adr/0214,
    /// D9): no product is searched, each member is judged alone within its
    /// own exploration, and the contracts and the discharges its properties
    /// name compose the verdicts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub composed: bool,
    /// The `features` of `<sce:machine>`, in the order written: the features
    /// the machine is built with, empty for the variant with no feature on,
    /// and none where the exploration names no variant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<Vec<String>>,
    /// The `host-processors` of `<sce:machine>`, in the order written: the
    /// `type` of each Event I/O Processor the build's host is declared to
    /// serve (docs/adr/0214, D2), as `generate --host-processor` names each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub host_processors: Vec<String>,
    /// The names of the events that may come from outside, in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<String>,
    /// The data each event from outside that names values may carry, by the
    /// event's name, in document order; an event that names none carries
    /// none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payloads: Vec<ExploredValues>,
    /// The origins each event from outside that names some may come with
    /// (`<sce:origin>`), by the event's name, in document order
    /// (docs/adr/0214, the amendment of 2026-12-09, S14); an event that names
    /// none has no origin named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub origins: Vec<ExploredOrigins>,
    /// The values each `<data sce:from="deployment">` of the machine may
    /// hold, by its id, in document order: one is chosen when the session
    /// starts and held throughout.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deployed: Vec<ExploredValues>,
    /// The values each input of the machine (`sce:direction="in"`) may hold,
    /// by its id, in document order: one is chosen as each turn opens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sampled: Vec<ExploredValues>,
    /// The records each payload a host-run `<invoke>` verifies may read as,
    /// by the alias of the schema its `sce:payload` names, in document order:
    /// what the bytes read as is a function of them, each reading no record
    /// or one of these (docs/adr/0170, the amendment of 2026-12-09, item 9).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decoded: Vec<ExploredValues>,
    /// The most events that come from outside in one run; none where the
    /// properties assume that the environment waits for the machine to
    /// settle (`<sce:arrival when="settled"/>`), which counts no arrival.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u32>,
    /// What may come to each child session an `<sce:outside invoke>` names, in
    /// document order (docs/adr/0261, D4).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ExploredChild>,
    /// Post-preprocessor source position of the `<scxml
    /// sce:kind="exploration">` root element, which a refusal of the document
    /// as a whole names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl ExplorationModel {
    /// What is explored.
    pub fn subject(&self) -> Option<JudgedSubject<'_>> {
        JudgedSubject::of(&self.machine, &self.deployment)
    }
}

/// One `<sce:member machine exploration>` of an exploration of a deployment
/// (docs/adr/0214, D7): a machine of the product.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExploredMember {
    /// The machine's name in the deployment, which a condition reads the
    /// member by.
    pub machine: String,
    /// The exploration the member is judged alone with, relative to this
    /// document: the events and the values its environment gives it, and the
    /// most events that arrive at it.
    pub exploration: String,
    /// How many sessions of the machine the product holds, where the
    /// deployment runs it as a keyed pool or an open machine (docs/adr/0214,
    /// the amendment of 2026-12-09, S1); none where the product holds the one
    /// session of D6.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sessions: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:outside invoke most>` of an exploration (docs/adr/0261, D4): the
/// events that may come from outside to a child session the machine's model
/// composes.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExploredChild {
    /// The child, by the ids of the `<invoke>`s from the machine to it, joined
    /// by `/`, as a scenario names one.
    pub invoke: String,
    /// The names of the events that may come to it, in document order.
    pub outside: Vec<String>,
    /// The data each of them that names values may carry, by the event's
    /// name, in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub payloads: Vec<ExploredValues>,
    /// The most of them that come in one session of the child; none where the
    /// properties assume that the environment waits for the machine to settle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The values an exploration names for one thing the environment gives
/// (docs/adr/0115, D15): the data of an event from outside, a value the
/// deployment supplies, or an input of the host's, by its name.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExploredValues {
    /// The event's name, or the id of the `<data>`.
    pub name: String,
    /// Each `<sce:value>` as written, a JSON value, in document order.
    pub values: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The origins an exploration names for one event from outside
/// (docs/adr/0214, the amendment of 2026-12-09, S14): each text its
/// `_event.origin` may read, by the event's name.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExploredOrigins {
    /// The event's name.
    pub name: String,
    /// Each `<sce:origin>` as written, in document order, the empty text for
    /// `<sce:origin/>`.
    pub origins: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

// ── View kind ──────────────────────────────────────────────────

/// View document — docs/adr/0151, D1 and D5: a read model, a relational query
/// over bounded keyed tables, or a document of relations, the rewrites a
/// viewer's relations are derived by.
///
/// Schema (per `<scxml sce:kind="view">` body): at most one `<sce:viewer of>`
/// (D6); one `<sce:table name>` per input table, of a `type` (a `map<K, V>[B]` or a
/// `set<K>[B]`) or of another `view` (D3), each saying who may read a row by one
/// `<sce:visible relations relation object at>` or `public="true"`; then either one
/// `<sce:query>` and one `<sce:result>`, or one `<sce:relation>` per derived relation. The
/// parser holds the document to its shape; what needs the documents it imports
/// (the keys, the total order, the filter of each table, the bounds and the
/// refusals of D12) is judged where its plan is made ([`crate::forge::view`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewModel {
    pub name: String,
    /// The `<sce:viewer of>`, when the view's value is a value per viewer (D6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<ViewViewer>,
    /// The `<sce:param name type>` elements in document order: the values a
    /// read supplies (docs/adr/0194, D1), each used as `$name` in a
    /// `<sce:where>` (D2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ViewParam>,
    /// The `<sce:table>` elements in document order.
    pub tables: Vec<ViewTable>,
    /// The query and its result, or the relations.
    pub body: ViewBody,
    /// Post-preprocessor source position of the `<scxml sce:kind="view">` root
    /// element, which a refusal of the document as a whole names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl ViewModel {
    /// The table named `name`.
    pub fn table(&self, name: &str) -> Option<&ViewTable> {
        self.tables.iter().find(|t| t.name == name)
    }
}

/// One `<sce:param name type>` of a [`ViewModel`] (docs/adr/0194, D1): a value a
/// read supplies, of the one type grammar, named `$name` where it is used, and
/// who may name a value of it, where it says so.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewParam {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: crate::forge::value_type::ValueType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<ViewParamVisible>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The `<sce:visible relations relation>` of a parameter (docs/adr/0194, the
/// amendment of 2026-12-27, A4): a viewer that does not stand in the relation
/// `relation` of the document of relations `relations` to the value a read
/// supplies is shown no row.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewParamVisible {
    pub relations: String,
    pub relation: String,
}

/// The `<sce:page type after examines>` of a query (docs/adr/0194, D4): the
/// record a page is, the record of the seek key a page is read after, and the
/// most rows a read looks at, where the view searches the members of a JSON
/// object.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewPage {
    /// The alias of the event schema whose record a page is: `rows`, `total`
    /// and `next`; and no `total` where the page states `examines`.
    pub record: String,
    /// The alias of the event schema whose record a seek key is.
    pub after: String,
    /// The most rows a read looks at, by name (docs/adr/0194, the amendment of
    /// 2026-12-31, B2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub examines: Option<crate::forge::value_type::Bound>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The `<sce:viewer>` of a [`ViewModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewViewer {
    pub of: ViewerOf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// Who a viewer is (docs/adr/0151, D6): the person a delegation names
/// (docs/adr/0116, D1), the instance a request comes from (docs/adr/0113, D1),
/// or a principal of one of several kinds (docs/adr/0194, the amendment of
/// 2026-12-27, A2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ViewerOf {
    Person,
    Instance,
    /// A principal by its kind and its identity, the pair a tuple's subject is.
    /// The kinds are a set: in whatever order two views name them, theirs are
    /// one viewer.
    Principal {
        kinds: std::collections::BTreeSet<String>,
    },
}

impl ViewerOf {
    /// Every value `of` takes, as written.
    pub const ALL_NAMES: &'static [&'static str] = &["person", "instance", "principal"];

    /// The value as `<sce:viewer of>` writes it.
    pub fn as_attr(&self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Instance => "instance",
            Self::Principal { .. } => "principal",
        }
    }

    /// The viewer `of` names, of the kinds `kinds` where it is of several, or
    /// `None` for a value it does not take.
    pub fn from_attr(of: &str, kinds: std::collections::BTreeSet<String>) -> Option<Self> {
        match of {
            "person" => Some(Self::Person),
            "instance" => Some(Self::Instance),
            "principal" => Some(Self::Principal { kinds }),
            _ => None,
        }
    }
}

/// Who a viewer is, as a sentence says it.
impl std::fmt::Display for ViewerOf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_attr())?;
        if let Self::Principal { kinds } = self {
            f.write_str(" of the kinds")?;
            for kind in kinds {
                write!(f, " {kind}")?;
            }
        }
        Ok(())
    }
}

/// One `<sce:table>` of a [`ViewModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewTable {
    /// The name the query reads the table by and a machine binds it by.
    pub name: String,
    pub source: ViewTableSource,
    /// Who may read a row; `None` where the document says neither, which
    /// the plan refuses for a table of a type (D6) and takes for a table of a
    /// view, whose rows are already its viewer's (D3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<ViewVisibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// What a table's rows are.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ViewTableSource {
    /// `type`: a map or a set of the machine that binds it (docs/adr/0108).
    Type(crate::forge::value_type::ValueType),
    /// `view`: the result of the view imported under this alias (D3).
    View(String),
}

/// Who may read a row of a table (docs/adr/0151, D6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "visible", rename_all = "kebab-case")]
pub enum ViewVisibility {
    /// `public="true"`: every viewer may read it all.
    Public,
    /// `<sce:visible relations relation object at>`: a row may be read by the
    /// viewers that stand in `relation` to the object `object` names, the relation
    /// derived by the document of relations imported as `relations`. `object` is
    /// an expression over the row's `key` and `row`; `at`, where written, the
    /// position of the relations' stream the row's writer read (D6, D9).
    Relation {
        relations: String,
        relation: String,
        object: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<String>,
    },
}

/// The body of a view document: a query, or relations (D5).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "body", rename_all = "kebab-case")]
pub enum ViewBody {
    Query(Box<ViewQuery>),
    Relations { relations: Vec<ViewRelation> },
}

/// The `<sce:query>` and the `<sce:result>` of a view (docs/adr/0151, D1 and D2).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewQuery {
    pub from: ViewSource,
    /// The `<sce:join>` and `<sce:where>` elements in document order, each over
    /// the rows of the ones before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<ViewStep>,
    pub shape: ViewShape,
    /// The `<sce:order by>` keys as written; the build appends the result's key
    /// (D2). Empty where no `<sce:order>` is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<ViewOrderKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_line: Option<u32>,
    pub result: ViewResult,
    /// The `<sce:page>`, where the view is read by pages (docs/adr/0194, D4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<ViewPage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// The table a `<sce:from>` reads and the alias its rows are named by.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewSource {
    pub table: String,
    pub alias: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// A `<sce:join>` or a `<sce:where>` of a query.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "step", rename_all = "kebab-case")]
pub enum ViewStep {
    Join(ViewJoin),
    Where(ViewWhere),
}

/// `<sce:join table as on kind>`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewJoin {
    pub table: String,
    pub alias: String,
    /// The condition a pair of rows joins on, an expression over the aliases
    /// before it and this one.
    pub on: String,
    pub kind: ViewJoinKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// An inner join, or a left join, whose right side is of an optional type
/// (docs/adr/0151, D1; docs/adr/0055).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ViewJoinKind {
    Inner,
    Left,
}

/// `<sce:where cond>`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewWhere {
    pub cond: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// What a query's rows are projected to: one row per group, or one row per
/// row.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "shape", rename_all = "kebab-case")]
pub enum ViewShape {
    Group(ViewGroup),
    Select(ViewSelect),
}

/// `<sce:group by>` and what each group gives.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewGroup {
    /// The expressions the rows are grouped by, as `by` lists them.
    pub by: Vec<String>,
    pub outputs: Vec<ViewGroupOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One column a group gives.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "output", rename_all = "kebab-case")]
pub enum ViewGroupOutput {
    /// `<sce:field name expr>`: a value the group's `by` determines.
    Field(ViewOutputField),
    /// `<sce:count name>`: the rows of the group.
    Count {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<u32>,
    },
    /// `<sce:sum name expr>`.
    Sum(ViewOutputField),
    /// `<sce:min name expr>`.
    Min(ViewOutputField),
    /// `<sce:max name expr>`.
    Max(ViewOutputField),
    /// `<sce:nest name row order bound>`: the group's rows, cut by their order,
    /// and the count of them all.
    Nest(ViewNest),
}

impl ViewGroupOutput {
    /// The column's name.
    pub fn name(&self) -> &str {
        match self {
            Self::Field(f) | Self::Sum(f) | Self::Min(f) | Self::Max(f) => &f.name,
            Self::Count { name, .. } => name,
            Self::Nest(n) => &n.name,
        }
    }

    /// The element it is written as, without its prefix.
    pub fn element(&self) -> &'static str {
        match self {
            Self::Field(_) => "field",
            Self::Count { .. } => "count",
            Self::Sum(_) => "sum",
            Self::Min(_) => "min",
            Self::Max(_) => "max",
            Self::Nest(_) => "nest",
        }
    }

    /// The row the element is written on.
    pub fn line(&self) -> Option<u32> {
        match self {
            Self::Field(f) | Self::Sum(f) | Self::Min(f) | Self::Max(f) => f.line,
            Self::Count { line, .. } => *line,
            Self::Nest(n) => n.line,
        }
    }
}

/// A named column and the expression it is computed by.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewOutputField {
    pub name: String,
    pub expr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// `<sce:select>`: one row per row, of the fields it names.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewSelect {
    pub fields: Vec<ViewOutputField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// `<sce:nest name row order bound>` and its fields.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewNest {
    pub name: String,
    /// The alias of the event schema whose record each of its rows is.
    pub row: String,
    /// The most rows it holds, cut by its order (D2), by name (D8).
    pub bound: crate::forge::value_type::Bound,
    /// The order its rows are held in, as written; the build completes it by
    /// the key of the rows it holds (D2).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<ViewOrderKey>,
    pub fields: Vec<ViewOutputField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One key of an order: an expression, ascending unless `desc` is written,
/// and where an absent value stands when `absent first` or `absent last` says
/// so (docs/adr/0151, D2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewOrderKey {
    pub expr: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub absent: Option<AbsentPlace>,
}

/// Where an order term puts an absent value (docs/adr/0151, D2; SQL's `NULLS
/// FIRST` and `NULLS LAST`). Unwritten, an absent value is before every present
/// one, so first under `asc` and last under `desc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum AbsentPlace {
    First,
    Last,
}

/// `<sce:result type key bound>` (docs/adr/0151, D2).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewResult {
    /// The alias of the event schema whose record a row of the result is.
    pub record: String,
    /// The fields of that record the result is keyed by.
    pub key: Vec<String>,
    /// The most rows the value holds, cut by the order (D2), by name (D8).
    pub bound: crate::forge::value_type::Bound,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// One `<sce:relation name object>` of a document of relations (docs/adr/0151,
/// D5): the relation `name` of an object of the type `object`, as Zanzibar's
/// namespace rewrites derive it.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ViewRelation {
    pub name: String,
    pub object: String,
    pub rewrite: RelationRewrite,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

/// A rewrite: its terms combined, less what its `<sce:but-not>` excludes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct RelationRewrite {
    pub combine: RewriteCombine,
    pub terms: Vec<RewriteTerm>,
    /// The `<sce:but-not>`: the subjects its own rewrite derives are taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub excluded: Option<Box<RelationRewrite>>,
}

/// How a rewrite's terms are combined: the children of a relation and of a
/// `<sce:but-not>` are united, those of an `<sce:all>` intersected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum RewriteCombine {
    Union,
    Intersection,
}

/// One term of a rewrite (Zanzibar's `_this`, computed userset and tuple to
/// userset, and an intersection of terms).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "term", rename_all = "kebab-case")]
pub enum RewriteTerm {
    /// `<sce:direct subjects everyone>`: the subjects of the tuples of this
    /// relation on the object, a principal, or a set of principals expanded
    /// through one of the relations `subjects` names; and, where `everyone`,
    /// every principal there is, of a tuple whose subject says so
    /// (docs/adr/0194, the amendment of 2026-12-27, A3).
    Direct {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        subjects: Vec<SubjectSet>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        everyone: bool,
    },
    /// `<sce:computed relation>`: the subjects of another relation of the
    /// same object.
    Computed { relation: String },
    /// `<sce:through relation then>`: the subjects of the relation `then` of each
    /// object the tuples of `relation` on this object name.
    Through { relation: String, then: String },
    /// `<sce:all>`: the subjects every one of its terms derives.
    All(RelationRewrite),
}

/// A set of principals a tuple's subject may name, `object#relation`: the
/// subjects of `relation` of an object of the type `object`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SubjectSet {
    pub object: String,
    pub relation: String,
}

// ── Union kind ─────────────────────────────────────────────────

/// Union document — docs/adr/0092, section 1.1: a value that is exactly one of
/// several cases, told apart by a tag of a closed enum.
///
/// Schema (per `<scxml sce:kind="union">` body): a `<datamodel>` holding
/// exactly one `<data id sce:type="enum:<alias>">`, the tag, whose `id` is the
/// key a value's tag is written under; under it one `<sce:case variant
/// [record]>` per variant of the tag's enum, the case holding the record of the
/// imported event schema `record` names, or nothing. The parser holds the
/// document to every rule it states alone; whether the cases and the enum's
/// variants are one to one, whether the enum is closed, and whether a case's
/// record declares the tag's key need the imported documents, and are asked
/// where the imports are read ([`crate::forge::union_check`]).
///
/// A union declares no revision of its own: its revision is its tag enum's
/// (docs/adr/0092, section 8).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UnionModel {
    pub name: String,
    /// The tag's key: the `id` of the one `<data>`, the key a value's tag is
    /// written under beside the case's fields.
    pub tag: String,
    /// The alias of the imported enum the tag is a value of.
    pub tag_enum: String,
    /// The cases in document order.
    pub cases: Vec<UnionCase>,
    /// Source line of the tag's `<data>`, where a refusal of the tag or of the
    /// cases as a whole anchors.
    #[serde(skip, default)]
    pub tag_line: Option<u32>,
    /// Post-preprocessor source position of the `<scxml sce:kind="union">`
    /// root element, where a refusal of the whole document anchors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One `<sce:case>` of a [`UnionModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct UnionCase {
    /// The variant of the tag's enum the case is for.
    pub variant: String,
    /// The alias of the imported event schema whose record the case holds;
    /// `None` for an empty case, the tag alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub record: Option<String>,
    /// Source line of the `<sce:case>` element, where a refusal of the case
    /// anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

impl UnionModel {
    /// The case for `variant`, if the document gives it one.
    pub fn case(&self, variant: &str) -> Option<&UnionCase> {
        self.cases.iter().find(|case| case.variant == variant)
    }
}

// ── Inductive kind ─────────────────────────────────────────────

/// Inductive document — docs/adr/0164, D1: a recursive group of types, one
/// recursive scope, whose meaning is the least fixed point of the equations its
/// members state (D2).
///
/// Schema (per `<scxml sce:kind="inductive">` body): one `<sce:record name>`
/// per record member, holding a `<datamodel>` of fields written as an event
/// schema's are, and one `<sce:union name>` per union member, holding a
/// `<datamodel>` of one tag written as a union document's is. Inside the
/// document a member is named `record:<name>` or `union:<name>`, with no
/// import and no bracket; anything else is imported. The parser holds the
/// document to every rule it states alone (each member on a cycle of the
/// document, each with a finite value, no two of one name and none named as
/// an import's alias: [`crate::forge::inductive`]); what needs the imported
/// documents, a union member's cases against its tag's enum, is asked where the
/// imports are read.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InductiveModel {
    pub name: String,
    /// `sce:revision` on the root: which revision of the document this is, a
    /// positive integer, the first when absent. A record member's field added
    /// after the first says which revision added it (`ForgeField::since`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// The members in document order.
    pub members: Vec<InductiveMember>,
    /// Post-preprocessor source position of the `<scxml sce:kind="inductive">`
    /// root element, where a refusal of the whole document anchors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One member of an [`InductiveModel`]: a `<sce:record>` or a `<sce:union>`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct InductiveMember {
    /// The member's name, unique in its document: what a use names it by,
    /// `record:<name>` or `union:<name>` inside the document and through an
    /// import's `member` outside it.
    pub name: String,
    pub body: MemberBody,
    /// Source line of the `<sce:record>` or `<sce:union>` element, where a
    /// refusal of the member anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// What a member of an inductive document declares (docs/adr/0164, D1): a
/// record's fields, or a union's tag and cases. Nothing in a member is written
/// in a way a record or a union is not.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "sort", rename_all = "lowercase")]
pub enum MemberBody {
    /// A record member: its fields, read as an event schema's are, each of a
    /// type that may name a member of its own document.
    Record { fields: Vec<SchemaField> },
    /// A union member: its tag and its cases, read as a union document's are,
    /// a case's `record` a record member of its document or an imported event
    /// schema. Its `name` is the member's.
    Union(UnionModel),
}

impl InductiveMember {
    /// Which constructor the member is.
    pub fn sort(&self) -> crate::forge::value_type::MemberSort {
        match self.body {
            MemberBody::Record { .. } => crate::forge::value_type::MemberSort::Record,
            MemberBody::Union(_) => crate::forge::value_type::MemberSort::Union,
        }
    }
}

impl InductiveModel {
    /// The member named `name`, if the document declares one.
    pub fn member(&self, name: &str) -> Option<&InductiveMember> {
        self.members.iter().find(|member| member.name == name)
    }

    /// The revision of the document this is: what `sce:revision` declares,
    /// and the first when it declares none.
    pub fn revision(&self) -> u32 {
        self.revision.unwrap_or(1)
    }
}

// ── Seam kind ──────────────────────────────────────────────────

/// Seam document — docs/adr/0170, D1: the boundary below which code is
/// neither generated nor written in a document, declared once and read by every
/// place that names it.
///
/// Schema (per `<scxml sce:kind="seam">` body): an optional `<sce:world>` of
/// the opaque handles the world gives and takes back, its `<sce:world-state>`
/// and the `<sce:call>`s a body may make, each with its contract; an optional
/// `<sce:state>`, the abstract state; an optional `<sce:init>`; and one
/// `<sce:operation>` or more, each with its parameters, its result, its
/// declared failures, its eventual return and its contract. Every type is
/// bounded ([`SeamType`]), so every contract module is finite. The parser
/// holds the document to every rule it states alone (the bounded types, the
/// names of each scope, a declared failure on a result that is no
/// enumeration); what needs the imported enumerations (each failure a variant,
/// the init's one success, each initial variant) and the typing of every
/// contract is asked where the imports are read ([`crate::forge::seam`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamModel {
    pub name: String,
    /// What the body may use below the seam.
    pub world: SeamWorld,
    /// The abstract state's fields, in document order; none for a seam that
    /// has no state.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state: Vec<SeamField>,
    /// The initialisation; `None` for a seam with no state to establish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init: Option<SeamInit>,
    /// The operations, in document order: at least one.
    pub operations: Vec<SeamOperation>,
    /// The seams below this one, each an `<sce:import kind="seam">` of the
    /// document, in document order (docs/adr/0170, the amendment for the first
    /// seam written above another, item 2): each operation of one is a world
    /// call of this seam, and its abstract state and its world state are world
    /// state of this seam, read as `world.<alias>.<field>` and
    /// `world.<alias>.world.<field>`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub below: Vec<SeamBelow>,
    /// Post-preprocessor source position of the `<scxml sce:kind="seam">`
    /// root element, where a refusal of the whole document anchors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// The world below a seam (docs/adr/0170, D1): an environment whose contracts
/// the body keeps and may assume (Abadi and Lamport, "Conjoining
/// specifications", 1995).
#[derive(Debug, Clone, Default, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamWorld {
    /// The opaque handle types, each a value the world gives and takes back
    /// with no operation of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handles: Vec<SeamHandle>,
    /// The world state's fields, which the world's contracts speak of.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub state: Vec<SeamField>,
    /// The calls a body may make, in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calls: Vec<SeamCall>,
}

/// A seam below a seam: the alias its `<sce:import kind="seam">` names it by
/// (docs/adr/0170, the amendment for the first seam written above another,
/// item 2). The seam itself is read where the imports are read
/// ([`crate::forge::seam::belows`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamBelow {
    pub alias: String,
    /// Source line of the `<sce:import>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:handle name>` of a seam's world.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamHandle {
    pub name: String,
    /// Source line of the `<sce:handle>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:field name type initial>` of an abstract state or a world state.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamField {
    pub name: String,
    /// Its type, one of the bounded types of a seam ([`SeamType::Value`]).
    pub sce_type: crate::forge::value_type::ValueType,
    /// Its value before the first operation (docs/adr/0170, D1).
    pub initial: SeamLiteral,
    /// Source line of the `<sce:field>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// A literal of a bounded type, as an `initial` writes it (docs/adr/0170,
/// amendment of order step 2, item 3): a truth value, an integer in its type's
/// range, the name of a variant of its enumeration, the empty byte string, the
/// empty text, or the literals of a fixed array's elements. A byte string and
/// a text name no other constant: a contract only copies, slices and compares
/// one, which is what lets a checker explore it over a small domain (Wolper,
/// POPL 1986).
///
/// A value that may be absent starts at `null`, no value, or at a literal of
/// the value it holds, and a list of a count at the literals of the values it
/// starts with, none for the empty list (the amendment for a value that may be
/// absent, item 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SeamLiteral {
    Bool(bool),
    Int(i128),
    Variant(String),
    EmptyBytes,
    EmptyText,
    Null,
    Array(Vec<SeamLiteral>),
}

/// The type of a seam's field, parameter or result (docs/adr/0170, D1 and its
/// amendment of order step 2, item 2): a bounded value type — `bool`, a
/// fixed-width integer, `enum:<alias>`, `bytes[N]`, `string[N]`,
/// `list<T>[N..N]` of the first three, or `optional<T>` or `list<T>[N]` of
/// the first five (the amendment for a value that may be absent, item 1) —
/// or, in a world call's parameters and result alone, a
/// handle the world gives and takes back. Serialized as the value type is, and
/// a handle as `{"handle": name}` or `{"optional_handle": name}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(untagged)]
pub enum SeamType {
    /// A bounded value type.
    Value(crate::forge::value_type::ValueType),
    /// `handle:<name>`: a handle of the world's `<sce:handle name>`.
    Handle { handle: String },
    /// `optional<handle:<name>>`: such a handle, or none.
    OptionalHandle { optional_handle: String },
}

impl SeamType {
    /// The prefix a handle type is written with.
    pub const HANDLE_PREFIX: &'static str = "handle:";

    /// The value type, when this is one.
    pub fn value(&self) -> Option<&crate::forge::value_type::ValueType> {
        match self {
            Self::Value(ty) => Some(ty),
            Self::Handle { .. } | Self::OptionalHandle { .. } => None,
        }
    }

    /// The handle this names, present or optional.
    pub fn handle(&self) -> Option<&str> {
        match self {
            Self::Value(_) => None,
            Self::Handle { handle } => Some(handle),
            Self::OptionalHandle { optional_handle } => Some(optional_handle),
        }
    }

    /// The alias of the enumeration a value of this type is of, when it is
    /// `enum:<alias>`.
    pub fn enum_alias(&self) -> Option<&str> {
        match self.value()? {
            crate::forge::value_type::ValueType::Scalar(SceType::Enum(reference)) => {
                Some(&reference.alias)
            }
            _ => None,
        }
    }

    /// The alias of the record a value of this type is, when it is
    /// `record:<alias>`, which an operation's result alone may be
    /// (docs/adr/0170, the amendment in order step 5).
    pub fn record_alias(&self) -> Option<&str> {
        match self.value()? {
            crate::forge::value_type::ValueType::Record { alias } => Some(alias),
            _ => None,
        }
    }
}

impl std::fmt::Display for SeamType {
    /// The type as the document writes it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Value(ty) => write!(f, "{ty}"),
            Self::Handle { handle } => write!(f, "{}{handle}", Self::HANDLE_PREFIX),
            Self::OptionalHandle { optional_handle } => {
                write!(f, "optional<{}{optional_handle}>", Self::HANDLE_PREFIX)
            }
        }
    }
}

/// One `<sce:param name type>` of a world call, the init or an operation.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamParam {
    pub name: String,
    pub sce_type: SeamType,
    /// Source line of the `<sce:param>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:fails outcome>`: a variant of the result's enumeration the
/// caller must handle (docs/adr/0170, D1).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamFailure {
    pub outcome: String,
    /// Source line of the `<sce:fails>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// What an operation that pulls writes beside its result (docs/adr/0243, D2):
/// the records a change of its page may be.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamPull {
    /// `page="<alias> ..."`: each record a change of the page may be, by the
    /// alias of the event schema the seam imports it as, in the order written,
    /// each once. A deployment holds them to the schemas of the stream the
    /// call observes.
    pub page: Vec<String>,
}

/// One `<sce:modifies field>`: a field a world call, the init or an operation
/// may change, named as its contracts name it (docs/adr/0170, D1).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamModifies {
    pub field: String,
    /// Source line of the `<sce:modifies>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// The frame of a world call, the init or an operation, as every check reads
/// it (docs/adr/0170, the amendment that states the frame, item 3): the fields
/// its `<sce:modifies>` list, each of which it may change, and every other
/// keeps its value. A list that is absent is empty, and changes nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeamFrame {
    /// The fields named bare: of the world state in a world call's frame, of
    /// the abstract state in an operation's.
    pub bare: std::collections::BTreeSet<String>,
    /// The fields named `world.<path>`, each by its path below `world`:
    /// `sent` for `world.sent`, and `link.open` and `link.world.sent` for the
    /// fields of the seam below imported as `link`.
    pub world: std::collections::BTreeSet<String>,
}

impl SeamFrame {
    /// The prefix a field of the world is named by in a frame.
    pub const WORLD_PREFIX: &'static str = "world.";

    /// The frame `modifies` list.
    pub fn of(modifies: &[SeamModifies]) -> Self {
        let mut frame = Self::default();
        for named in modifies {
            match named.field.strip_prefix(Self::WORLD_PREFIX) {
                Some(path) => frame.world.insert(path.to_string()),
                None => frame.bare.insert(named.field.clone()),
            };
        }
        frame
    }
}

/// One `<sce:call>` of a seam's world (docs/adr/0170, D1): its precondition is
/// an obligation of the body, its postcondition what the body may assume. Its
/// contract reads its parameters, `result` and the world state's fields by
/// their names. A `<sce:function>` of the world is read as a call too, one of
/// no contract and no frame whose answer is a function of its arguments
/// ([`SeamCall::function`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamCall {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<SeamParam>,
    /// The result; `None` for a call that answers nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<SeamType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<ContractClause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensures: Vec<ContractClause>,
    /// Its frame, the fields it may change, in document order: every field it
    /// does not list keeps its value (docs/adr/0170, D1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifies: Vec<SeamModifies>,
    /// Whether it is a function of the world, a `<sce:function>`
    /// (docs/adr/0170, the amendment of 2026-12-07): an uninterpreted function
    /// that answers the same for the same arguments and changes nothing, which
    /// a body calls as it calls any call and the contracts of the init and the
    /// operations apply by its name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub function: bool,
    /// Source line of the `<sce:call>` or the `<sce:function>`, where a
    /// refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// The `<sce:init>` of a seam (docs/adr/0170, D1): an operation that makes
/// the implementation's state, whose result is an enumeration whose variants
/// but one are declared failures, the one its success stands for. Its
/// contract reads its parameters, `result` and `world.<field>`.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamInit {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<SeamParam>,
    pub result: SeamType,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fails: Vec<SeamFailure>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<ContractClause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensures: Vec<ContractClause>,
    /// Its frame, the fields it may change, in document order: every field it
    /// does not list keeps its value (docs/adr/0170, D1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifies: Vec<SeamModifies>,
    /// Source line of the `<sce:init>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:operation>` of a seam (docs/adr/0170, D1). Its precondition reads
/// its parameters and the abstract state's fields by their names; its
/// postcondition those, `result`, `world.<field>` and `old(e)`. It changes the
/// fields its frame lists and keeps every other (the frame condition, Borgida,
/// Mylopoulos and Reiter 1995).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct SeamOperation {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<SeamParam>,
    /// The result; `None` for an operation that answers nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<SeamType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fails: Vec<SeamFailure>,
    /// `<sce:returns within>`, in microseconds: the longest the operation
    /// takes to return, which a deployment may tighten and never loosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_within_us: Option<u64>,
    /// `waits="true"`: a call of the operation ends off the engine's thread
    /// (docs/adr/0243, D1). A statechart's call of it is a host-run invocation
    /// the host's runner runs, which a saved state holds and a restore starts
    /// again, its `<sce:returns within>` the invocation's deadline, and its
    /// body is handed the call's identity as the world's handle `call`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
    /// `pull="true"`: the operation pulls the changes of another system
    /// (docs/adr/0243, D2). It waits, answers the library record
    /// `sce:std/journal/pulled.scxml`, takes the cursor as its first
    /// parameter, and its body writes the page of changes, each a value of
    /// one of the records this names. `None` for an operation that does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<SeamPull>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<ContractClause>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ensures: Vec<ContractClause>,
    /// Its frame, the fields it may change, in document order: every field it
    /// does not list keeps its value (docs/adr/0170, D1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifies: Vec<SeamModifies>,
    /// Source line of the `<sce:operation>`, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

impl SeamCall {
    /// The frame the call declares: the world state's fields it may change.
    pub fn frame(&self) -> SeamFrame {
        SeamFrame::of(&self.modifies)
    }
}

impl SeamInit {
    /// The frame the init declares: the world's fields it may change.
    pub fn frame(&self) -> SeamFrame {
        SeamFrame::of(&self.modifies)
    }
}

impl SeamOperation {
    /// The frame the operation declares: the abstract state's and the
    /// world's fields it may change.
    pub fn frame(&self) -> SeamFrame {
        SeamFrame::of(&self.modifies)
    }
}

impl SeamModel {
    /// The function of the world named `name` (docs/adr/0170, the amendment of
    /// 2026-12-07), which a contract of the init or of an operation applies.
    pub fn function(&self, name: &str) -> Option<&SeamCall> {
        self.world
            .calls
            .iter()
            .find(|call| call.function && call.name == name)
    }

    /// The functions of the world, in document order.
    pub fn functions(&self) -> impl Iterator<Item = &SeamCall> {
        self.world.calls.iter().filter(|call| call.function)
    }

    /// Whether an operation of the seam waits (docs/adr/0243, D1): its world
    /// then holds the handle `call` and makes it of a call's identity.
    pub fn waits(&self) -> bool {
        self.operations.iter().any(|op| op.waits)
    }

    /// Whether the seam is pure (docs/adr/0170, D4, and the amendment in order
    /// step 7): no abstract state and no init to establish one, and no world,
    /// no handle, no world state, no call and no seam below, so each operation
    /// is a function of its arguments alone. Its Kani harness is obligation 2
    /// alone, and its body is verified by Verus against its contracts too.
    pub fn is_pure(&self) -> bool {
        self.state.is_empty()
            && self.init.is_none()
            && self.world.handles.is_empty()
            && self.world.state.is_empty()
            && self.world.calls.is_empty()
            && self.below.is_empty()
    }

    /// The alias of every enumeration a type of the document names, each
    /// once, in the order the document first names it.
    pub fn enum_aliases(&self) -> Vec<&str> {
        let mut aliases: Vec<&str> = Vec::new();
        for alias in self
            .value_types()
            .into_iter()
            .flat_map(|ty| ty.enum_aliases())
        {
            if !aliases.contains(&alias) {
                aliases.push(alias);
            }
        }
        aliases
    }

    /// Every value type the document writes, borrowed from it, in the order
    /// of [`Self::types`]; a handle is no value type.
    pub fn value_types(&self) -> Vec<&crate::forge::value_type::ValueType> {
        let mut all: Vec<&crate::forge::value_type::ValueType> =
            self.world.state.iter().map(|f| &f.sce_type).collect();
        for call in &self.world.calls {
            all.extend(Self::slot_values(&call.params, call.result.as_ref()));
        }
        all.extend(self.state.iter().map(|f| &f.sce_type));
        if let Some(init) = &self.init {
            all.extend(Self::slot_values(&init.params, Some(&init.result)));
        }
        for op in &self.operations {
            all.extend(Self::slot_values(&op.params, op.result.as_ref()));
        }
        all
    }

    /// The value types of the parameters `params` and the result `result` of
    /// one call, in that order.
    fn slot_values<'m>(
        params: &'m [SeamParam],
        result: Option<&'m SeamType>,
    ) -> impl Iterator<Item = &'m crate::forge::value_type::ValueType> {
        params
            .iter()
            .map(|p| &p.sce_type)
            .chain(result)
            .filter_map(SeamType::value)
    }

    /// Every type the document writes, in document order: the world state's
    /// fields, each world call's parameters and result, the abstract state's
    /// fields, the init's, then each operation's.
    pub fn types(&self) -> Vec<SeamType> {
        let fields = |fields: &[SeamField]| -> Vec<SeamType> {
            fields
                .iter()
                .map(|f| SeamType::Value(f.sce_type.clone()))
                .collect()
        };
        let slots = |params: &[SeamParam], result: Option<&SeamType>| -> Vec<SeamType> {
            params
                .iter()
                .map(|p| p.sce_type.clone())
                .chain(result.cloned())
                .collect()
        };
        let mut all = fields(&self.world.state);
        for call in &self.world.calls {
            all.extend(slots(&call.params, call.result.as_ref()));
        }
        all.extend(fields(&self.state));
        if let Some(init) = &self.init {
            all.extend(slots(&init.params, Some(&init.result)));
        }
        for op in &self.operations {
            all.extend(slots(&op.params, op.result.as_ref()));
        }
        all
    }
}

// ── Message-catalog kind ───────────────────────────────────────

/// Message-catalog document — docs/adr/0158, D2: the texts of one message set
/// in one language.
///
/// Schema (per `<scxml sce:kind="message-catalog" xml:lang="…">` body): one
/// `<sce:messages of>` naming the message set, an imported union or closed
/// enum, which holds one `<sce:message case>` per case of it, each one message
/// of MessageFormat 2 as its character data, nothing trimmed. The parser holds
/// the language tag to its canonical form and no case to two messages; each
/// message's grammar, its arguments and whether every case has one are asked
/// where the message set is read ([`crate::forge::message_catalog::check`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct MessageCatalogModel {
    pub name: String,
    /// The language the messages are in, `xml:lang`: a Unicode language
    /// identifier in its canonical form.
    pub language: String,
    /// The alias of the imported union or closed enum the messages are of.
    pub of: String,
    /// The messages, in document order, no two of one case.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<CatalogMessage>,
    /// Post-preprocessor source position of the
    /// `<scxml sce:kind="message-catalog">` root element, where a refusal of
    /// the whole document anchors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One message of a catalog: the case it is the text of, and the text.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct CatalogMessage {
    /// The case of the union, or the variant of the enum.
    pub case: String,
    /// The message in MessageFormat 2, as written.
    pub text: String,
    /// Row of the `<sce:message>` element, where a refusal of it as a whole
    /// anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
    /// Where each run of the element's character data begins: its place in
    /// [`Self::text`] and its row, in order. A comment inside the element parts
    /// two runs.
    #[serde(skip, default)]
    pub runs: Vec<TextRun>,
}

impl CatalogMessage {
    /// The row of the byte `at` of [`Self::text`]: the row its run begins in
    /// and the line breaks between, a line break written as a character
    /// reference counted as one.
    pub fn line_at(&self, at: usize) -> Option<u32> {
        let Some(run) = self.runs.iter().rev().find(|run| run.at <= at) else {
            return self.source_line;
        };
        let breaks = self.text.bytes().take(at).skip(run.at);
        let below = breaks.filter(|byte| *byte == b'\n').count();
        Some(
            run.line
                .saturating_add(u32::try_from(below).unwrap_or(u32::MAX)),
        )
    }
}

/// Where one run of a message's character data begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRun {
    /// The run's first byte in the message's text.
    pub at: usize,
    /// The row it is written in.
    pub line: u32,
}

// ── Tensor-graph kind ──────────────────────────────────────────

/// Tensor-graph document — docs/adr/0177, D5: one exact integer function,
/// written as TOSA's operator graph over tensors of static shapes, whose
/// meaning is the function TOSA 1.1.0's integer profile defines for it (D2).
///
/// Schema (per `<scxml sce:kind="tensor-graph" sce:tosa-profile="PRO-INT">`
/// body): a `<datamodel>` of the graph's inputs and outputs, each a `<data
/// id sce:direction sce:type="tensor" sce:dtype sce:shape>`, an input's
/// narrowed by one `<sce:requires least most>` (D7), and one
/// `<sce:op operator output dtype shape>` or more, in static single
/// assignment form, each naming the values it reads and writing its attributes
/// by their names in the specification; a CONST writes its values as its text
/// or names the file of their bytes with its SHA-256. The parser holds the
/// document to every rule it states alone (the admitted profile, data types,
/// operators and rounding modes, one definition per value, every value read
/// after it is defined, every compile time constant the output of a CONST, and
/// each graph output of the type and shape of the value it names); what needs
/// a constant's values, the digest of a constant's file and each operator's
/// check, is asked where the document's directory is known
/// ([`crate::forge::tensor_graph`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TensorGraphModel {
    pub name: String,
    /// The TOSA profile the document declares: `PRO-INT`, the one admitted
    /// (D2).
    pub profile: String,
    /// The extensions of PRO-INT the graph's operators require, deduced from
    /// the types of their modes and their rounding modes, in name order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extensions: Vec<String>,
    /// The graph's inputs, in document order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<TensorPort>,
    /// The graph's outputs, in document order: at least one.
    pub outputs: Vec<TensorPort>,
    /// The operators, in document order, each reading only the inputs and the
    /// outputs of the operators above it: at least one.
    pub ops: Vec<TensorOp>,
    /// Post-preprocessor source position of the
    /// `<scxml sce:kind="tensor-graph">` root element, where a refusal of the
    /// whole document anchors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// An input or an output of a tensor graph: the value it is, its data type as
/// TOSA names it and its static shape.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TensorPort {
    pub name: String,
    pub dtype: String,
    pub shape: Vec<usize>,
    /// The domain an input's `<sce:requires>` narrows it to; `None` where it
    /// is every value of its data type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<TensorDomain>,
    /// Row of the `<data>` element, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// The domain `<sce:requires>` narrows a graph input to (docs/adr/0177, D7):
/// the least and the most value of its elements, both included, each list one
/// bound every element takes or one per element in row-major order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TensorDomain {
    /// The least value of each element; the data type's least where `least`
    /// is not written.
    pub least: Vec<i64>,
    /// The most value of each element; the data type's most where `most` is
    /// not written.
    pub most: Vec<i64>,
}

/// One operator of a tensor graph: the TOSA operator, the value it defines,
/// that value's data type and shape, and its arguments, in the order the
/// operator's argument table states them.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TensorOp {
    /// The operator's name in the specification (`MATMUL`).
    pub operator: String,
    /// The value the operator defines.
    pub output: String,
    pub dtype: String,
    pub shape: Vec<usize>,
    /// Every argument but CONST's values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<TensorArgument>,
    /// A CONST's values; `None` for every other operator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constant: Option<TensorConstant>,
    /// Row of the `<sce:op>` element, where a refusal of it anchors.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

impl TensorOp {
    /// The argument `name`, which the parser held every argument the
    /// operator's table states to be written.
    pub fn argument(&self, name: &str) -> Option<&TensorArgumentValue> {
        self.arguments
            .iter()
            .find(|argument| argument.name == name)
            .map(|argument| &argument.value)
    }
}

/// An argument of an operator, by its name in the specification.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TensorArgument {
    pub name: String,
    pub value: TensorArgumentValue,
}

/// What an argument holds: the name of a value it reads, for an input, or the
/// value of an attribute, of the type the operator's table states.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TensorArgumentValue {
    /// An input, the name of the value it reads.
    Value(String),
    /// A list of inputs (`tensor_list_t`), the names of the values it reads,
    /// in order.
    Values(Vec<String>),
    /// A `bool_t` attribute.
    Bool(bool),
    /// An attribute of an integer type (`i32_t`, or the operator's
    /// `in_out_t`).
    Integer(i64),
    /// An attribute of a tensor of `i32_t` of rank 1, its elements in order.
    Integers(Vec<i64>),
    /// A `rounding_mode_t` attribute, as the specification names it.
    RoundingMode(String),
    /// A `resize_mode_t` attribute, as the specification names it.
    ResizeMode(String),
}

/// The values of a CONST: written in the document, or the bytes of a file
/// held to their digest (docs/adr/0177, D5).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "form", rename_all = "lowercase")]
pub enum TensorConstant {
    /// The elements in row-major order, as written.
    Inline { values: Vec<i64> },
    /// The file `src`, relative to the document, in TOSA's layout of the
    /// declared type and shape, and the lowercase hex SHA-256 of its bytes.
    File { src: String, sha256: String },
}

// ── Test profile kinds ─────────────────────────────────────────
//
// docs/adr/0091 and docs/SCE_TEST_PROFILE.md §11. Each model holds what one
// document says, read and held by the parser to every rule the document
// states alone. A rule that needs an imported document (a field name against
// its record, a port's direction against a template's type, the PTC tree of a
// configuration, a module parameter against the components that read it, a
// cycle of template references) is asked where the imports are read, and each
// name an import gives is kept here as written so that check can find it.

/// Which way a message of a port type travels, seen from the component that
/// owns a port of the type (docs/SCE_TEST_PROFILE.md §11.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum TestMessageDirection {
    In,
    Out,
    Inout,
}

impl TestMessageDirection {
    /// Every direction, in the order the attribute's values are listed.
    pub const ALL: [Self; 3] = [Self::In, Self::Out, Self::Inout];

    /// The `direction` attribute's value.
    pub fn as_attr(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
            Self::Inout => "inout",
        }
    }

    /// The direction `value` names, if it names one.
    pub fn from_attr(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.as_attr() == value)
    }

    /// Whether a message of this direction is on the port type's `in` list.
    pub fn is_in(self) -> bool {
        matches!(self, Self::In | Self::Inout)
    }

    /// Whether a message of this direction is on the port type's `out` list.
    pub fn is_out(self) -> bool {
        matches!(self, Self::Out | Self::Inout)
    }
}

/// Test-port-type document — docs/SCE_TEST_PROFILE.md §11.3: the messages a
/// port of the type carries, each an imported event schema with its
/// direction.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestPortTypeModel {
    pub name: String,
    /// The `<sce:message>` children, in document order.
    pub messages: Vec<TestPortMessage>,
    /// The `<sce:map-parameter>` children, in document order: what the system
    /// adapter is handed with a system port of the type (docs/adr/0247, D12).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub map_parameters: Vec<TestMapParameter>,
    /// Post-preprocessor source position of the root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl TestPortTypeModel {
    /// The octets message of the port type, where it has one: a port type
    /// lists a type once.
    pub fn octets(&self) -> Option<&TestPortMessage> {
        self.messages.iter().find(|m| m.octets().is_some())
    }

    /// The aliases of the event schemas on the port type's `in` list.
    pub fn in_list(&self) -> impl Iterator<Item = &str> {
        self.messages
            .iter()
            .filter(|m| m.direction.is_in())
            .map(|m| m.schema.as_str())
    }

    /// The aliases of the event schemas on the port type's `out` list.
    pub fn out_list(&self) -> impl Iterator<Item = &str> {
        self.messages
            .iter()
            .filter(|m| m.direction.is_out())
            .map(|m| m.schema.as_str())
    }
}

/// One `<sce:message type direction>` of a [`TestPortTypeModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestPortMessage {
    /// The alias of the imported event schema or codec the message is a value
    /// of, or [`OCTETS_MESSAGE`] for the octets message type.
    pub schema: String,
    pub direction: TestMessageDirection,
    /// `max-size`: the most octets a message of the octets message type
    /// holds (docs/adr/0102, amendment of 2026-12-23); `None` for every other
    /// message type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<u32>,
    /// Source line of the `<sce:message>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:map-parameter id type>` of a [`TestPortTypeModel`]: a value the
/// system adapter is handed with a system port of the type, which each map of
/// such a port gives (docs/adr/0247, D12).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestMapParameter {
    pub id: String,
    pub parameter_type: crate::forge::value_type::ValueType,
    /// Source line of the `<sce:map-parameter>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// The `type` of the octets message type of a port type (docs/adr/0102,
/// amendment of 2026-12-23): a message that is its octets, which the system
/// adapter hands on as they are written and which no codec reads.
pub const OCTETS_MESSAGE: &str = "octets";

/// The name of the octets message type of at most `max` octets: its type in
/// the test log and in the types module of the TTCN-3 export, and the event its
/// messages travel under. A port type's message list names a type and no
/// subtype of one (ES 201 873-1 §6.2.9), so the bound is a named type.
pub fn octets_type_name(max: u32) -> String {
    format!("{OCTETS_MESSAGE}_{max}")
}

impl TestPortMessage {
    /// The bound of the message, where it is of the octets message type.
    pub fn octets(&self) -> Option<u32> {
        (self.schema == OCTETS_MESSAGE)
            .then_some(self.max_size)
            .flatten()
    }
}

/// Test-template document — docs/SCE_TEST_PROFILE.md §11.4: one matcher over
/// a value of the template's type, and the value parameters it reads.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestTemplateModel {
    pub name: String,
    /// The root's `sce:type`, in the type grammar of an event schema's
    /// fields.
    pub template_type: crate::forge::value_type::ValueType,
    /// The formal parameters (`<data sce:direction="in">`), in document
    /// order: value parameters, bound in order by a reference's arguments.
    pub parameters: Vec<TestTemplateParameter>,
    /// The template's one matcher.
    pub matcher: TestMatcher,
    /// Post-preprocessor source position of the root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl TestTemplateModel {
    /// The formal parameter `id`, if the template declares one.
    pub fn parameter(&self, id: &str) -> Option<&TestTemplateParameter> {
        self.parameters.iter().find(|p| p.id == id)
    }

    /// Whether the template is specific (docs/SCE_TEST_PROFILE.md §6.2): its
    /// own matchers are values alone. A reference to another template is
    /// specific when that template is, which is asked where the imports are
    /// read ([`crate::forge::test_template_check::is_specific`]); here it
    /// counts as specific.
    pub fn is_specific(&self) -> bool {
        self.matcher.is_specific()
    }

    /// Whether the template is over a record (`sce:type="record:<alias>"`),
    /// the type of a message (docs/SCE_TEST_PROFILE.md §11.3): the template
    /// whose unit writes a message's type name and canonical form in the test
    /// log (§12.5).
    pub fn is_over_record(&self) -> bool {
        matches!(
            self.template_type,
            crate::forge::value_type::TypeOf::Record { .. }
        )
    }
}

/// One formal parameter of a [`TestTemplateModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestTemplateParameter {
    pub id: String,
    pub parameter_type: crate::forge::value_type::ValueType,
    /// Source line of the `<data>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One matcher of a [`TestTemplateModel`] (docs/SCE_TEST_PROFILE.md §11.4):
/// its form, and the attributes every matcher may carry.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestMatcher {
    pub form: TestMatcherForm,
    /// `field`: the field of the enclosing `record-match` this matcher is
    /// for. Present exactly on a child of a `record-match`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// `length-min`: the fewest characters, octets or elements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_min: Option<u32>,
    /// `length-max`: the most characters, octets or elements.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_max: Option<u32>,
    /// `ifpresent="true"`: an absent optional field matches too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ifpresent: bool,
    /// Source line of the matcher's element.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

impl TestMatcher {
    /// Whether this matcher and every matcher inside it is a value
    /// (docs/SCE_TEST_PROFILE.md §6.2): `specific`, `record-match`,
    /// `list-match`, `union-match`, `omit` and `template-ref`, with no length
    /// restriction and no `ifpresent`.
    pub fn is_specific(&self) -> bool {
        if self.length_min.is_some() || self.length_max.is_some() || self.ifpresent {
            return false;
        }
        match &self.form {
            TestMatcherForm::Specific { .. }
            | TestMatcherForm::Replace { .. }
            | TestMatcherForm::Omit
            | TestMatcherForm::TemplateRef { .. } => true,
            TestMatcherForm::RecordMatch { fields } => fields.iter().all(Self::is_specific),
            TestMatcherForm::ListMatch { elements } => elements.iter().all(Self::is_specific),
            TestMatcherForm::UnionMatch { case, .. } => {
                case.as_deref().is_none_or(Self::is_specific)
            }
            TestMatcherForm::ValueList { .. }
            | TestMatcherForm::Complement { .. }
            | TestMatcherForm::AnyValue
            | TestMatcherForm::AnyValueOrNone
            | TestMatcherForm::ValueRange { .. } => false,
        }
    }

    /// The matchers directly inside this one, in document order.
    pub fn children(&self) -> &[TestMatcher] {
        match &self.form {
            TestMatcherForm::RecordMatch { fields } => fields.as_slice(),
            TestMatcherForm::ListMatch { elements } => elements.as_slice(),
            TestMatcherForm::ValueList { items } | TestMatcherForm::Complement { items } => {
                items.as_slice()
            }
            TestMatcherForm::UnionMatch { case, .. } => match case {
                Some(case) => std::slice::from_ref(&**case),
                None => &[],
            },
            TestMatcherForm::Specific { .. }
            | TestMatcherForm::Replace { .. }
            | TestMatcherForm::AnyValue
            | TestMatcherForm::AnyValueOrNone
            | TestMatcherForm::ValueRange { .. }
            | TestMatcherForm::Omit
            | TestMatcherForm::TemplateRef { .. } => &[],
        }
    }
}

/// What a matcher matches with: one variant per element of
/// docs/SCE_TEST_PROFILE.md §11.4, named by the element's local name.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(tag = "matcher", rename_all = "kebab-case")]
pub enum TestMatcherForm {
    /// `<sce:specific>`: one value, a literal or a formal parameter.
    Specific { value: TestValue },
    /// `<sce:replace param index value>`: the byte string the formal
    /// parameter `param` holds, with the octets from `index` on replaced by
    /// those `value` writes in hex, as TTCN-3's
    /// `replace(param, index, lengthof(value), value)` makes it (ES 201 873-1
    /// Annex C). One value, so a template that holds it is specific; a value
    /// shorter than `index` and the octets written is a dynamic error where
    /// the template is sent (P13).
    Replace {
        param: String,
        index: u32,
        value: String,
    },
    /// `<sce:record-match>`: one matcher per field of the record, each named
    /// by its `field`.
    RecordMatch { fields: Vec<TestMatcher> },
    /// `<sce:list-match>`: one matcher per element of the list, in order.
    ListMatch { elements: Vec<TestMatcher> },
    /// `<sce:union-match variant>`: the case `variant`, and the matcher of its
    /// record when the case holds one.
    UnionMatch {
        variant: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        case: Option<Box<TestMatcher>>,
    },
    /// `<sce:value-list>`: the value matches one of the items.
    ValueList { items: Vec<TestMatcher> },
    /// `<sce:complement>`: the value matches none of the items.
    Complement { items: Vec<TestMatcher> },
    /// `<sce:any-value/>`: any value.
    AnyValue,
    /// `<sce:any-value-or-none/>`: any value of an optional field, or none.
    AnyValueOrNone,
    /// `<sce:value-range>`: an integer within the bounds, each inclusive, a
    /// missing bound unbounded.
    ValueRange {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lower: Option<TestValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        upper: Option<TestValue>,
        /// Source line of the `<sce:lower>`, where a refusal of the bound
        /// stands.
        #[serde(skip, default)]
        lower_line: Option<u32>,
        /// Source line of the `<sce:upper>`.
        #[serde(skip, default)]
        upper_line: Option<u32>,
    },
    /// `<sce:omit/>`: the optional field is absent.
    Omit,
    /// `<sce:template-ref template args>`: the imported template, its formal
    /// parameters bound in order to this template's own parameters.
    TemplateRef { template: String, args: Vec<String> },
}

impl TestMatcherForm {
    /// The element's local name.
    pub fn element(&self) -> &'static str {
        match self {
            Self::Specific { .. } => "specific",
            Self::Replace { .. } => "replace",
            Self::RecordMatch { .. } => "record-match",
            Self::ListMatch { .. } => "list-match",
            Self::UnionMatch { .. } => "union-match",
            Self::ValueList { .. } => "value-list",
            Self::Complement { .. } => "complement",
            Self::AnyValue => "any-value",
            Self::AnyValueOrNone => "any-value-or-none",
            Self::ValueRange { .. } => "value-range",
            Self::Omit => "omit",
            Self::TemplateRef { .. } => "template-ref",
        }
    }
}

/// A value a matcher names (docs/SCE_TEST_PROFILE.md §11.4): a literal as
/// written, which its position's type reads, or a formal parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum TestValue {
    Value(String),
    Param(String),
}

/// Test-configuration document — docs/SCE_TEST_PROFILE.md §11.6: the
/// components of a test case and how their ports are joined.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestConfigurationModel {
    pub name: String,
    /// The alias of the imported `test-component` the MTC is.
    pub mtc: String,
    /// Source line of the `<sce:mtc>`.
    #[serde(skip, default)]
    pub mtc_source_line: Option<u32>,
    /// The `<sce:ptc>` children, in document order.
    pub ptcs: Vec<TestPtc>,
    /// The `<sce:system-port>` children: the ports of the test system
    /// interface.
    pub system_ports: Vec<TestSystemPort>,
    /// The `<sce:map>` children.
    pub maps: Vec<TestMap>,
    /// The `<sce:connect>` children.
    pub connects: Vec<TestConnect>,
    /// Post-preprocessor source position of the root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl TestConfigurationModel {
    /// The name the MTC is known by in `component` attributes.
    pub const MTC: &'static str = "mtc";

    /// Whether `component` names a component of the configuration: the MTC
    /// or a declared PTC.
    pub fn names_component(&self, component: &str) -> bool {
        component == Self::MTC || self.ptcs.iter().any(|p| p.id == component)
    }
}

/// One `<sce:ptc id type>` of a [`TestConfigurationModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestPtc {
    /// The PTC's name, the `id` of the `<invoke>` that creates it.
    pub id: String,
    /// The alias of the imported `test-component` the PTC is.
    pub component: String,
    /// Source line of the `<sce:ptc>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:system-port id type>` of a [`TestConfigurationModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestSystemPort {
    pub id: String,
    /// The alias of the imported `test-port-type` the port is of.
    pub port_type: String,
    /// Source line of the `<sce:system-port>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:map component port system-port>` of a
/// [`TestConfigurationModel`]: a component port joined to a port of the
/// test system interface.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestMap {
    pub component: String,
    pub port: String,
    pub system_port: String,
    /// The `<sce:map-param>` children, in document order: what the system
    /// adapter is handed with the system port.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<TestMapParam>,
    /// Source line of the `<sce:map>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:map-param name>` of a [`TestMap`]: the value of one parameter the
/// type of the system port declares ([`TestMapParameter`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestMapParam {
    /// The `id` of the `<sce:map-parameter>` it gives.
    pub name: String,
    pub given: TestMapValue,
    /// Source line of the `<sce:map-param>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// Where the value of a [`TestMapParam`] is from: a literal the document fixes,
/// as written, which the parameter's type reads, or a module parameter of the
/// suite, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum TestMapValue {
    Value(String),
    ModuleParameter(String),
}

/// One `<sce:connect>` of a [`TestConfigurationModel`]: two component ports
/// joined to each other.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestConnect {
    /// The two `<sce:endpoint>` children, in document order.
    pub endpoints: Vec<TestEndpoint>,
    /// Source line of the `<sce:connect>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:endpoint component port>` of a [`TestConnect`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestEndpoint {
    pub component: String,
    pub port: String,
    /// Source line of the `<sce:endpoint>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// Test-case document — docs/SCE_TEST_PROFILE.md §11.7: a test case and the
/// configuration it runs in.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestCaseModel {
    pub name: String,
    /// The root's `sce:configuration`: the alias of the imported
    /// `test-configuration`.
    pub configuration: String,
    /// The root's `sce:description`: the test purpose, one sentence on what
    /// the test case is to show, for the person who picks it
    /// (docs/adr/0247, D12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Post-preprocessor source position of the root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// Test-suite document — docs/SCE_TEST_PROFILE.md §11.8: the test cases in
/// run order, and the module parameters their components read.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestSuiteModel {
    pub name: String,
    /// The root's `sce:suite-version`: the author's version of the suite
    /// (docs/adr/0247, D12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// The alias of the one imported `feature-model` the selections are
    /// over, when the suite imports one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<String>,
    /// The `<sce:module-parameter>` children, in document order.
    pub module_parameters: Vec<TestModuleParameter>,
    /// The `<sce:execute>` children, in run order.
    pub executes: Vec<TestExecute>,
    /// The `<sce:codec-binding>` children, in document order (docs/adr/0102,
    /// section 1.3). Left out of the serialized model where there is none, so
    /// a suite that binds no codec keeps its `--emit-ast` bytes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub codec_bindings: Vec<TestCodecBinding>,
    /// Post-preprocessor source position of the root element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

/// One `<sce:codec-binding type ttcn3-module canonical>` of a
/// [`TestSuiteModel`] (docs/adr/0102, section 1.3): a codec message type a
/// system port of the suite carries, bound to the consumer's TTCN-3 module
/// that defines it and its codec functions.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestCodecBinding {
    /// The alias of the imported codec, the message type bound.
    pub codec_type: String,
    /// The consumer's module, which defines the type, every type it reaches
    /// but the integer types, and the type's codec functions.
    pub ttcn3_module: String,
    /// Whether the module's encode writes the one encoding the codec
    /// document writes (`canonical`, false where it is not written).
    pub canonical: bool,
    /// Source line of the `<sce:codec-binding>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
}

/// One `<sce:module-parameter id type value description secret>` of a
/// [`TestSuiteModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestModuleParameter {
    pub id: String,
    pub parameter_type: crate::forge::value_type::ValueType,
    /// The default, a literal of `parameter_type` as written; none for a
    /// parameter whoever runs a test case that reads it gives its value
    /// (docs/adr/0247, D12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// What the value is, for the person who gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the value is a secret, which has no default, since a default
    /// stands in the document (docs/adr/0247, D4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secret: bool,
    /// Source line of the `<sce:module-parameter>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
    /// Its column there.
    #[serde(skip, default)]
    pub source_col: Option<u32>,
}

/// One `<sce:execute test-case guard max-rounds requires>` of a
/// [`TestSuiteModel`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TestExecute {
    /// The alias of the imported `test-case`.
    pub test_case: String,
    /// The guard: the test case's time limit, in microseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard_us: Option<u64>,
    /// The most rounds one instant of the test case takes, if it states a
    /// bound (docs/adr/0242, D7).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_rounds: Option<u32>,
    /// The selection: a feature condition over the suite's feature model,
    /// as written (ADR 0057 §3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<String>,
    /// Source line of the `<sce:execute>`.
    #[serde(skip, default)]
    pub source_line: Option<u32>,
    /// Its column there.
    #[serde(skip, default)]
    pub source_col: Option<u32>,
}

// ── Text-template kind ─────────────────────────────────────────

/// Text-template document — docs/adr/0087, section 3: a text with typed
/// holes, rendered by one pure function on every backend.
///
/// Schema (per `<scxml sce:kind="text-template">` body): a `<datamodel>` of
/// `<data id sce:type [sce:trust]>` holes, read by the type grammar an event
/// schema's fields are read by; at most one `<sce:fence open close>`; and one
/// `<sce:text>` whose character data is the text, each `<sce:put hole>`
/// standing where a hole's text goes. The parser holds the document to every
/// rule of section 3.1 but one, whether an enum hole's enum is a closed set,
/// which needs the enum document and is asked where the imports are read
/// ([`crate::forge::text_template`]).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TextTemplateModel {
    pub name: String,
    /// `sce:revision` on the root: which revision of the template this
    /// document is. `None` when the document declares none, which makes it
    /// the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<u32>,
    /// The holes in declaration order, which is the order the generated
    /// `render` takes them in.
    pub holes: Vec<TemplateHole>,
    /// The two markers an untrusted hole's text is put between. Present
    /// exactly when a hole is untrusted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fence: Option<TemplateFence>,
    /// The text, in order: its literal parts and the holes put between them.
    pub parts: Vec<TemplatePart>,
    /// Post-preprocessor source position of the `<scxml
    /// sce:kind="text-template">` root element (RFC §synth-5-O).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_location: Option<SourceLocation>,
}

impl TextTemplateModel {
    /// The revision of the template this document is: what `sce:revision`
    /// declares, and the first when it declares none.
    pub fn revision(&self) -> u32 {
        self.revision.unwrap_or(1)
    }

    /// The hole declared as `id`.
    pub fn hole(&self, id: &str) -> Option<&TemplateHole> {
        self.holes.iter().find(|h| h.id == id)
    }
}

/// One hole of a [`TextTemplateModel`]: a `<data>` of its `<datamodel>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TemplateHole {
    pub id: String,
    /// What the hole holds, and so how its value is put into the text.
    pub kind: HoleKind,
}

/// What a hole of a text template holds: the values whose text is the same on
/// every backend (docs/adr/0087, section 3.1, item 1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum HoleKind {
    /// `string[B]`: a text of at most `max` UTF-8 bytes, put as it is when
    /// trusted and between the fence markers, every marker removed, when not.
    Text {
        max: crate::forge::value_type::Bound,
        trust: HoleTrust,
    },
    /// A fixed-width integer, put as its decimal digits, `-` before a
    /// negative one.
    Integer(SceType),
    /// A value of the closed enum the template imports as `alias`, put as its
    /// variant's declared name.
    Enum(EnumRef),
}

/// Whether a text hole's value is the program's own (`trusted`) or came from
/// outside it (`untrusted`), which the fence marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum HoleTrust {
    Trusted,
    Untrusted,
}

impl HoleTrust {
    /// The value of `sce:trust` that says it.
    pub fn as_attr(self) -> &'static str {
        match self {
            Self::Trusted => "trusted",
            Self::Untrusted => "untrusted",
        }
    }
}

/// The `<sce:fence open close>` of a text template: two texts of printable
/// ASCII, each of 1 to 32 bytes, neither inside the other, neither in the
/// template's own text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct TemplateFence {
    pub open: String,
    pub close: String,
}

/// One piece of a text template's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum TemplatePart {
    /// Character data, put as its UTF-8 bytes.
    Literal(String),
    /// A `<sce:put hole>`: the id of the hole whose text goes here.
    Put(String),
}

/// Parsed forge result — combines the document model with cross-file imports.
/// The `imports` field is empty for standalone documents (no `<sce:import>` elements).
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ParsedForge {
    pub document: ForgeDocument,
    pub imports: Vec<ForgeImport>,
    /// `<sce:extern>` declarations parsed from the document root
    /// (SCE Protocol-Synthesis RFC §synth-5-I). Empty for documents that
    /// do not declare any externs. Each entry has already been
    /// validated against the §synth-5-I baseline registry — wire-format
    /// rejection (4-code family `extern/symbol-not-in-whitelist` /
    /// `extern/abi-mismatch` / `extern/signature-mismatch` /
    /// `extern/ordering-unspecified`) raises during parsing, so a
    /// `ParsedForge` carrying any externs is guaranteed registry-clean.
    /// The parser produces this list; downstream codegen consumes it
    /// for per-language `extern "..." {}` emission (see
    /// [`crate::forge::extern_emit`]).
    ///
    /// Wire shape: always emitted (even as `[]`) so consumers see a
    /// uniform schema. `imports` follows the same rule. Earlier
    /// `skip_serializing_if = "Vec::is_empty"` forced consumers to
    /// branch on presence-vs-empty, a paper cut the AST export's
    /// long-term-correctness review surfaced.
    #[serde(default)]
    pub externs: Vec<ExternDeclaration>,
    /// `<sce:cycle>` declarations — an ORDERED sequence of named
    /// alternatives drawn from a value space, each with a condition
    /// saying whether it is currently present. Always emitted, even
    /// empty, for the reason `externs` gives one field up.
    #[serde(default)]
    pub cycles: Vec<Cycle>,
    /// `<sce:kind-basis>` — why the document is the kind it declares
    /// ([`crate::forge::kind_basis`]). `null` when the document states
    /// none. A statechart's is carried here too on the AST export
    /// ([`statechart_parsed_forge`]), so one
    /// field answers for every kind.
    #[serde(default)]
    pub kind_basis: Option<crate::forge::kind_basis::KindBasis>,
    /// `sce:req` on the document's root: the requirement ids the document
    /// as a whole claims, verbatim and in document order (docs/adr/0106,
    /// item G3). Always emitted, even empty, for the reason `externs` gives.
    #[serde(default)]
    pub requirements: Vec<crate::provenance::RequirementId>,
    /// The type, bound and algorithm parameters the document declares
    /// (docs/adr/0166, D1): a generic document, which generates nothing of its
    /// own, each instance being the document its arguments make. Left out of
    /// the export of a document that declares none, which is every document
    /// written before the facility, so their export stays as it was.
    #[serde(
        default,
        skip_serializing_if = "crate::forge::type_param::Parameters::is_empty"
    )]
    pub parameters: crate::forge::type_param::Parameters,
    /// What makes the document an instance of a generic (docs/adr/0166, D5),
    /// where it is the parse of one ([`crate::forge::instance::read`]): its
    /// identity and the imports it adds, which a walk of its imports takes by
    /// the identity of the document each names
    /// ([`crate::forge::cross_kind_check`]). `None` for a written document.
    /// The reader's own record of how the document came to be, written
    /// nowhere, so it does not cross the forge-AST.
    #[serde(skip)]
    #[cfg_attr(test, schemars(skip))]
    pub instance: Option<crate::forge::instance::InstanceOf>,
}

/// Wrap a parsed-and-analyzed `SCXMLModel` in the `ParsedForge`
/// envelope shape so the v1 AST export pipeline (`write_envelope` /
/// `write_envelope_to_path`) handles it identically to a forge
/// document. W3C SCXML carries no `<sce:import>` cross-doc references
/// and no `<sce:extern>` declarations of its own (those live on
/// forge kinds), so `imports` and `externs` are always empty for
/// statechart documents — the wire schema's `oneOf` discriminator on
/// `ast.document.kind` is the single signal that distinguishes the
/// statechart arm from the forge arms.
///
/// Takes the model by value (consuming) because `ForgeDocument::Statechart`
/// owns a `Box<SCXMLModel>`. Callers retaining the model for downstream
/// codegen must clone first — typically a one-off cost on the
/// `--emit-ast` path that is not in the hot loop.
///
/// Every `source_location` the envelope carries names where the author
/// wrote the node ([`crate::model::SCXMLModel::into_artifact_coordinates`]):
/// the line and column are what an IDE consumer jumps to (§10), and the
/// model records them against the expanded text.
///
/// ⚠ The envelope carried the expanded text's rows until 2026-09-24: a
/// state an `<xi:include>` spliced in was placed in the including file at
/// the row the splice put it on, and every node after the include rows
/// past its own.
pub fn statechart_parsed_forge(mut model: crate::model::SCXMLModel) -> ParsedForge {
    model.into_artifact_coordinates();
    // One home per envelope: the forge kinds carry the basis on the
    // envelope, so the statechart's moves there instead of appearing twice.
    let kind_basis = model.kind_basis.take();
    ParsedForge {
        kind_basis,
        document: ForgeDocument::Statechart(Box::new(model)),
        imports: Vec::new(),
        externs: Vec::new(),
        // A statechart carries no `<sce:cycle>`: the element is parsed
        // from a forge root, and `parse_forge` returns before it for the
        // statechart kind.
        cycles: Vec::new(),
        // A statechart's claims are its nodes', its root's among them, and
        // stay in its model, where its own walk reads them.
        requirements: Vec::new(),
        parameters: Default::default(),
        instance: None,
    }
}

/// One `<sce:extern>` declaration after parse-time validation has
/// matched it against the §synth-5-I baseline registry. Carried through
/// `ParsedForge` so codegen can emit per-language
/// `extern "C" { fn ... }` blocks without re-walking the XML.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ExternDeclaration {
    /// Symbol name as authored — guaranteed to exactly match a
    /// registry entry's `name` (closed-set lookup at parse time).
    pub name: String,
    /// Signature as authored — guaranteed to byte-match the registry
    /// entry's `sig`.
    pub sig: String,
    /// ABI as authored, normalized to lowercase. One of `c` / `rust`.
    pub abi: String,
    /// `crate=` attribute value. Defaults to the registry entry's
    /// `crate_name` (today, `sce_intrinsics_runtime`) when the
    /// author omits the attribute. Stored rather than always-defaulted
    /// so a future plugin extension that overrides `crate` per-symbol
    /// surfaces here directly.
    pub crate_name: String,
    /// Source line of the `<sce:extern>` element, captured for
    /// downstream diagnostics that anchor on the declaration site.
    /// `#[serde(skip)]` for byte-stable wire format (mirrors
    /// `ForgeImport.line`).
    #[serde(skip)]
    pub line: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// docs/adr/0087, "Decided while landing item 8", decision 10: a field of a
    /// record a `<data>` declares with no writer of it starts as its type says,
    /// by the one rule the judge, every lane's lowering and the formal model
    /// read (`FieldStart::of`): one entry is given by its `<sce:set>`, an
    /// optional composition starts absent, a list of no lower count, a map and
    /// a set start empty, and a list of a lower count above 0, a record and a
    /// union have no start, named as a refusal names them. Turns red where an
    /// arm of `FieldStart::of` starts a field otherwise.
    #[test]
    fn a_field_with_no_writer_starts_as_its_type_says() {
        use crate::forge::value_type::{Bound, MapLookup, MapOrder, ValueType};
        let number = || ValueType::Scalar(SceType::Uint8);
        let list = |min: u32| ValueType::List {
            elem: Box::new(number()),
            max: Bound::of(4).at_least(min),
        };
        for given in [
            number(),
            ValueType::Text { max: Bound::of(8) },
            ValueType::Bytes { max: Bound::of(8) },
            ValueType::Optional {
                elem: Box::new(number()),
            },
        ] {
            assert!(
                matches!(FieldStart::of(&given), FieldStart::Given),
                "{given:?} is one entry, given by its <sce:set>"
            );
        }
        let absent = ValueType::Optional {
            elem: Box::new(list(0)),
        };
        assert!(
            matches!(FieldStart::of(&absent), FieldStart::Absent),
            "an optional list starts absent"
        );
        for empty in [
            list(0),
            ValueType::Map {
                key: Box::new(number()),
                value: Box::new(number()),
                max: Bound::of(4),
                order: MapOrder::Put,
                lookup: MapLookup::Hashed,
            },
            ValueType::Set {
                key: Box::new(number()),
                max: Bound::of(4),
                order: MapOrder::Put,
                lookup: MapLookup::Hashed,
            },
        ] {
            assert!(
                matches!(FieldStart::of(&empty), FieldStart::Empty),
                "{empty:?} starts empty"
            );
        }
        let unstarted = |ty: ValueType| match FieldStart::of(&ty) {
            FieldStart::Unstarted(what) => what,
            other => panic!("{ty:?} starts as {other:?}"),
        };
        assert_eq!(unstarted(list(1)), "a list of at least 1 element");
        assert_eq!(unstarted(list(2)), "a list of at least 2 elements");
        assert_eq!(
            unstarted(ValueType::Record {
                alias: "Kept".to_string()
            }),
            "a record"
        );
        assert_eq!(
            unstarted(ValueType::Union {
                alias: "Shape".to_string()
            }),
            "a union"
        );
    }

    /// `as_attr` and `from_attr` are inverses, and `ALL_ATTR_NAMES` is
    /// the same set.
    ///
    /// Three spellings of the kind vocabulary sit next to each other,
    /// and nothing but this test makes them one. Driving it from
    /// `ALL_ATTR_NAMES` rather than from a list written here is what
    /// makes it catch a variant whose `as_attr` arm was copied from its
    /// neighbour: the name would parse to a different kind and come
    /// back spelled differently.
    #[test]
    fn forge_kind_attr_names_round_trip() {
        assert_eq!(
            ForgeKind::ALL_ATTR_NAMES.len(),
            36,
            "the kind vocabulary changed size — every arm below counts it"
        );
        let mut seen: BTreeSet<&'static str> = BTreeSet::new();
        for name in ForgeKind::ALL_ATTR_NAMES {
            let kind = ForgeKind::from_attr(name)
                .unwrap_or_else(|| panic!("`{name}` is listed and does not parse"));
            assert_eq!(
                kind.as_attr(),
                *name,
                "`{name}` parsed to a kind that names itself differently"
            );
            assert!(seen.insert(kind.as_attr()), "`{name}` is named twice");
        }
        assert_eq!(seen.len(), ForgeKind::ALL_ATTR_NAMES.len());
    }

    /// Every closed attribute set a refusal offers parses back, member by
    /// member, through the `from_attr` it describes. A set that names a
    /// value the parser refuses would offer the author a repair that is
    /// itself refused.
    #[test]
    fn closed_attr_sets_round_trip() {
        fn all_parse<T>(set: &[&str], from_attr: fn(&str) -> Option<T>) {
            let mut seen = BTreeSet::new();
            for name in set {
                assert!(
                    from_attr(name).is_some(),
                    "`{name}` is listed and does not parse"
                );
                assert!(seen.insert(*name), "`{name}` is listed twice");
            }
        }
        all_parse(FilterType::ALL_NAMES, FilterType::from_attr);
        all_parse(
            InterpolationMethod::ALL_NAMES,
            InterpolationMethod::from_attr,
        );
        all_parse(OutOfBounds::ALL_NAMES, OutOfBounds::from_attr);
        all_parse(LinkClass::ALL_NAMES, LinkClass::from_attr);
        all_parse(CachePolicy::ALL_NAMES, CachePolicy::from_attr);
        all_parse(BackpressurePolicy::ALL_NAMES, BackpressurePolicy::from_attr);
        // Each list is also the whole set: every enum variant is named.
        assert_eq!(FilterType::ALL_NAMES.len(), 3);
        assert_eq!(InterpolationMethod::ALL_NAMES.len(), 2);
        assert_eq!(OutOfBounds::ALL_NAMES.len(), 3);
    }

    #[test]
    fn sce_type_scalar_attr_names_round_trip() {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for name in SceType::SCALAR_ATTR_NAMES {
            let ty = SceType::from_attr(name)
                .unwrap_or_else(|| panic!("`{name}` is listed and does not parse"));
            assert_eq!(ty.as_attr(), *name);
            assert!(seen.insert(ty.as_attr()), "`{name}` is listed twice");
        }
        // Every variant but the enum form is listed: the match fails to
        // compile when a variant is added, and the assertion names it.
        for ty in seen.iter().filter_map(|n| SceType::from_attr(n)) {
            match ty {
                SceType::Uint8
                | SceType::Uint16
                | SceType::Uint32
                | SceType::Uint64
                | SceType::Int8
                | SceType::Int16
                | SceType::Int32
                | SceType::Int64
                | SceType::Float32
                | SceType::Float64
                | SceType::Bool
                | SceType::String
                | SceType::Bytes => {}
                SceType::Enum(_) => panic!("the enum form is not a listable value"),
            }
        }
        assert_eq!(seen.len(), 13, "a scalar sce:type was added or dropped");
    }

    #[test]
    fn forge_import_serialization_omits_line_field() {
        let imp = ForgeImport {
            src: "a.scxml".into(),
            kind: ForgeKind::Codec,
            alias: "a".into(),
            member: None,
            line: Some(42),
            embed_dispatch: None,
            flag_binds: Vec::new(),
            presence: None,
            requires: None,
            arguments: Default::default(),
        };
        let json = serde_json::to_value(&imp).expect("serialize ForgeImport");
        assert!(
            json.get("line").is_none(),
            "ForgeImport.line must be #[serde(skip)] for manifest byte-stability; got {json}"
        );
        let actual: BTreeSet<&str> = json
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        let expected: BTreeSet<&str> = ["src", "kind", "alias"].into_iter().collect();
        assert_eq!(actual, expected, "wire-format keys must remain stable");
    }

    #[test]
    fn procedure_transition_serialization_omits_line_field() {
        let tr = ProcedureTransition {
            target: "B".into(),
            cond: None,
            cond_spelling: None,
            event: None,
            assigns: Vec::new(),
            line: Some(7),
        };
        let json = serde_json::to_value(&tr).expect("serialize ProcedureTransition");
        assert!(
            json.get("line").is_none(),
            "ProcedureTransition.line must be #[serde(skip)] for byte-stability; got {json}"
        );
    }

    #[test]
    fn procedure_state_serialization_omits_line_field() {
        let st = ProcedureState {
            id: "A".into(),
            is_final: false,
            transitions: Vec::new(),
            on_entry_sends: Vec::new(),
            done_params: Vec::new(),
            line: Some(11),
        };
        let json = serde_json::to_value(&st).expect("serialize ProcedureState");
        assert!(
            json.get("line").is_none(),
            "ProcedureState.line must be #[serde(skip)] for byte-stability; got {json}"
        );
    }

    /// The integer grammar: one leading `-`, a `0x` / `0b` / decimal
    /// magnitude, and a lone `+` on a decimal only.
    #[test]
    fn an_integer_literal_has_one_sign_and_it_leads() {
        let accepted = [
            ("0", 0),
            ("255", 255),
            ("+7", 7),
            ("-1", -1),
            ("0xFF", 255),
            ("0XfF", 255),
            ("-0x80", -128),
            ("0b101", 5),
            ("-0B1", -1),
        ];
        for (text, want) in accepted {
            assert_eq!(parse_int_literal(text), Some(want), "{text}");
        }
        for text in [
            "", "-", "--1", "-+1", "0x", "0x-5", "0x+5", "-0x+5", "0b+1", "0b2", "1.0", "ten",
        ] {
            assert_eq!(parse_int_literal(text), None, "{text:?} must not parse");
        }
    }

    /// A literal is read against the type it annotates: an integer type
    /// takes an integer inside its range, a float type a finite decimal, and
    /// anything else no number at all.
    #[test]
    fn a_numeric_literal_is_held_to_its_type() {
        assert_eq!(
            SceType::Uint8.numeric_literal("0xFF"),
            Ok(NumericLiteral::Int(255))
        );
        assert_eq!(
            SceType::Int8.numeric_literal("-0x80"),
            Ok(NumericLiteral::Int(-128))
        );
        assert_eq!(
            SceType::Uint64.numeric_literal("18446744073709551615"),
            Ok(NumericLiteral::Int(i128::from(u64::MAX)))
        );
        assert_eq!(
            SceType::Float64.numeric_literal("1e300"),
            Ok(NumericLiteral::Float(1e300))
        );
        for (ty, text) in [
            (SceType::Uint8, "256"),
            (SceType::Uint8, "-1"),
            (SceType::Int8, "128"),
            (SceType::Uint16, "1.5"),
            (SceType::Float64, "NaN"),
            (SceType::Float32, "inf"),
            (SceType::Float32, "1e300"),
            (SceType::Bool, "0"),
            (SceType::String, "1"),
        ] {
            assert!(
                ty.numeric_literal(text).is_err(),
                "{text} must be refused for {}",
                ty.as_attr()
            );
        }
    }

    /// The carried values a decode accepts are bounded only where a check can
    /// fail: from below where `sce:length-arith` is `-1`, whose zero says a
    /// length of -1, and from above where the carrier says more than the bound.
    /// Every backend but Rust applies the offset unchecked to what the check
    /// let through, so without the lower end the length would wrap there.
    #[test]
    fn a_carried_length_is_bounded_where_a_check_can_fail() {
        let range = |arith: i32, declared: Option<u64>| {
            LengthBound::of(Some(LengthCarrier { bits: 8 }), arith, declared).carried_range()
        };
        assert_eq!(range(0, None), (None, None));
        assert_eq!(range(0, Some(4)), (None, Some(4)));
        assert_eq!(range(1, Some(4)), (None, Some(3)));
        assert_eq!(range(-1, Some(4)), (Some(1), Some(5)));
        assert_eq!(range(-1, None), (Some(1), None));
        assert_eq!(range(0, Some(255)), (None, None));
    }

    /// Two bounds of one type order exactly, including where `f64` cannot
    /// tell them apart.
    #[test]
    fn two_bounds_order_without_rounding() {
        let above = NumericLiteral::Int((1_i128 << 53) + 1);
        let below = NumericLiteral::Int(1_i128 << 53);
        assert!(above > below);
        assert_eq!(above.partial_cmp(&NumericLiteral::Float(1.0)), None);
        assert!(NumericLiteral::Float(0.5).is_positive());
        assert!(!NumericLiteral::Int(0).is_positive());
        assert!(!NumericLiteral::Float(-0.0).is_positive());
    }

    /// The emitted spelling: an integer in decimal, a float with a point or
    /// an exponent.
    #[test]
    fn a_literal_is_emitted_in_one_spelling() {
        assert_eq!(NumericLiteral::Int(255).to_source(), "255");
        assert_eq!(NumericLiteral::Int(-128).to_source(), "-128");
        assert_eq!(NumericLiteral::Float(10.0).to_source(), "10.0");
        assert_eq!(NumericLiteral::Float(-40.5).to_source(), "-40.5");
        assert_eq!(NumericLiteral::Float(1e21).to_source(), "1e21");
    }

    /// Turns red if a body that goes too deep is refused anywhere but at the
    /// element that holds what does: a statement that holds others at itself, and
    /// one that holds none at the statement or the `<sce:else>` it stands in.
    #[test]
    fn what_goes_too_deep_is_placed_at_the_statement_that_holds_it() {
        let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="algorithm" name="deep">
<sce:signature><sce:param name="a" type="uint32"/><sce:return type="uint32"/></sce:signature>
<sce:body>
<sce:var name="b" type="uint32" init="0"/>
<sce:if cond="a == 1">
<sce:assign target="b" expr="1"/>
<sce:else>
<sce:while cond="b == 0" max-iter="2">
<sce:assign target="b" expr="2"/>
</sce:while>
<sce:assign target="b" expr="3"/>
</sce:else>
</sce:if>
<sce:return expr="b"/>
</sce:body>
</scxml>"#;
        let label = crate::document_source::DocumentLabel::symmetric("deep.scxml");
        let parsed = crate::forge::parser::parse_forge_with_imports(document, label)
            .expect("the algorithm parses")
            .expect("it is a forge document");
        let ForgeDocument::Algorithm(algorithm) = parsed.document else {
            panic!("the document is an algorithm");
        };
        let row_of = |written: &str| {
            let row = document.lines().position(|line| line.contains(written));
            row.expect("a row of the document") as u32 + 1
        };
        let mut standing = Vec::new();
        let mut open: Vec<&AlgorithmStmt> = algorithm.body.iter().collect();
        while let Some(statement) = open.pop() {
            standing.extend(statement.written_at());
            open.extend(statement.bodies().into_iter().flat_map(|(body, _)| body));
        }
        for (written, statement) in [
            ("<sce:var", "<sce:var"),
            ("<sce:if", "<sce:if"),
            ("expr=\"1\"", "<sce:if"),
            ("<sce:while", "<sce:while"),
            ("expr=\"2\"", "<sce:while"),
            ("expr=\"3\"", "<sce:else"),
            ("<sce:return expr", "<sce:return expr"),
        ] {
            let row = Some(row_of(written));
            let at = standing.iter().find(|at| at.line == row);
            let at = at.unwrap_or_else(|| panic!("a statement stands at {written}"));
            assert_eq!(
                algorithm.too_deep_at(at).and_then(|at| at.line),
                Some(row_of(statement)),
                "{written}"
            );
        }
    }
}
