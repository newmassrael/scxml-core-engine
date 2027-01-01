// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! SCE Forge — codegen kind × language matrix (RFC §synth-5-J-4 / §synth-5-J-5).
//!
//! Single source of truth for which `(ForgeKind, Language)` pairs are
//! emit-eligible per the SCE Protocol-Synthesis RFC §synth-5-J-4 matrix. Two
//! invariants live here:
//!
//! 1. Every `ForgeKind` declares a `KindClass` (`Generic` or
//!    `McuClass`). Compile-time exhaustive over the enum — adding a
//!    kind variant without classifying it fails `cargo check`.
//! 2. Every emit-eligible `(kind, lang)` pair has a shipped Jinja2
//!    template in `tools/codegen/templates/forge/<lang>/`. Generic
//!    kinds list every backend explicitly so a missing template is a
//!    matrix edit, never a silent skip.
//!
//! The walker turns matrix violations into the two A1 diagnostics:
//! - `codegen/mcu-class-kind-on-non-mcu-language` — MCU-class kind
//!   targeting `{cpp, kotlin, go, python}`.
//! - `codegen/generic-kind-backend-emit-missing` — generic-class kind
//!   whose backend template has not yet shipped.
//!
//! Trust-boundary rationale: SCE owns the contract, so this matrix
//! is declared in SCE code (X form). It extends the existing
//! `SIX_BACKENDS` const at
//! `sce-build/tests/forge_conformance.rs` from a backend-only list to
//! a `(kind, backend)` pair set.

use crate::forge::error::GenerateError;
use crate::forge::model::{ForgeKind, QueueAlgorithm, QueueProgress};
use crate::language::Language;

/// Class of a kind per RFC §synth-5-J-4. Drives which `(kind, language)`
/// pairs are reachable; combined with `template_ships` it determines
/// which A1 diagnostic fires when an unreachable pair is requested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindClass {
    /// Emits on all six backends. Missing template is an SCE bug
    /// (`codegen/generic-kind-backend-emit-missing`).
    Generic,
    /// Protocol-synthesis primitive whose emitter shape is meaningful on the
    /// languages [`serves_mcu_class`] names: Rust and C11 for every one, and C++
    /// for a link and the buffer pool it receives into (docs/adr/0233, D4 and
    /// D5). Authoring against any other language is
    /// `codegen/mcu-class-kind-on-non-mcu-language`.
    McuClass,
    /// A document read by the documents that import it, with nothing of its
    /// own to emit on any backend: generating one writes no file, and that
    /// is not a missing template. The feature model of ADR 0057 §2 is one:
    /// its importers' conditions read it, and the code that relies on its
    /// *requires* edges carries their check itself.
    Declaration,
}

/// Outcome of `lookup` for a `(kind, language)` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitOutcome {
    /// Template ships on this backend and the pair is on-policy.
    Emit,
    /// Generic-class kind whose backend template is absent.
    TemplateMissing,
    /// MCU-class kind targeting a non-MCU language.
    McuClassOnNonMcuLanguage,
    /// A [`KindClass::Declaration`]: generation succeeds and writes nothing.
    Declaration,
    /// A kind whose document is valid on every backend and whose runtime row has
    /// not landed on this one ([`awaits_runtime`]): [`check`] lets it through to
    /// the dispatch, which refuses the document by name with the kind's own code
    /// (`broadcast-log/runtime-missing`; for a union, which no backend lowers yet,
    /// `generate/unsupported-feature`). Not an emitting backend, so
    /// [`emitting`] and the catalog's `backends` leave it out. A backend whose
    /// row and template have landed answers [`EmitOutcome::Emit`] for the same
    /// kind.
    RuntimeMissing,
}

/// Classify a kind per the §synth-5-J-4 matrix.
///
/// Exhaustive over `ForgeKind` so a new variant fails `cargo check`
/// until classified — same lock-in pattern as `ForgeKind::ALL_ATTR_NAMES`.
pub const fn kind_class(kind: ForgeKind) -> KindClass {
    match kind {
        ForgeKind::Statechart
        | ForgeKind::Transform
        | ForgeKind::Lookup
        | ForgeKind::Condition
        | ForgeKind::Codec
        | ForgeKind::Procedure
        | ForgeKind::Validator
        | ForgeKind::Filter
        | ForgeKind::Interpolation
        | ForgeKind::Timer
        | ForgeKind::Observer
        | ForgeKind::Algorithm
        // RFC §synth-5-L: BoundedCollection ships on all 6
        // backends with language-builtin primitives (no MCU-specific
        // hardware constraint like DMA section/cache for BufferPool, no
        // cross-core atomics constraint like Worker). Generic class.
        | ForgeKind::BoundedCollection
        // Enum lowers to a backend-native typed
        // enum on every language (`enum class : <int>` / `#[repr(<int>)]
        // enum` / `IntEnum` / etc.) — no MCU-specific constraint.
        // Generic class.
        | ForgeKind::Enum
        // EventSchema lowers to a backend-native
        // payload struct on every language (`struct <S>Payload` /
        // `pub struct <S>Payload` / `data class <S>Payload` / etc.) —
        // typed-Enum fields resolve through the Enum kind's emitted
        // type via the import context. No MCU-specific hardware
        // constraint; Generic class matches Enum's stance.
        | ForgeKind::EventSchema
        // RFC §synth-5-P: a Queue is specified for all six backends (Python
        // at `blocking` only). It is Generic, so a backend whose runtime has
        // not landed yet is `codegen/generic-kind-backend-emit-missing`.
        | ForgeKind::Queue
        // RFC §synth-5-S, ADR 0062: a broadcast log is specified for all six
        // backends (Python at `blocking` only). A backend whose runtime row or template has not
        // landed yet is `broadcast-log/runtime-missing`, not a missing
        // template ([`awaits_runtime`]).
        | ForgeKind::BroadcastLog
        // docs/adr/0087, section 7.1: a text template is a pure function of
        // its holes, generated on every backend.
        | ForgeKind::TextTemplate
        // docs/adr/0092, section 7: a union is a sum type on every backend.
        // No backend lowers one yet, so each refuses it by name
        // ([`awaits_runtime`]), not as a missing template.
        | ForgeKind::Union
        // docs/SCE_TEST_PROFILE.md §11.9: the test profile is generated on
        // every backend once its runtime lands there. Until then each refuses
        // a document of it by name ([`awaits_runtime`]).
        | ForgeKind::TestTemplate
        | ForgeKind::TestPortType
        | ForgeKind::TestComponent
        | ForgeKind::TestConfiguration
        | ForgeKind::TestCase
        | ForgeKind::TestSuite => KindClass::Generic,
        // RFC §synth-5-C / §synth-5-J-4: Link is the first MCU-class kind.
        // Authoring it on kotlin/go/python/swift raises
        // `codegen/mcu-class-kind-on-non-mcu-language`. The (rust, *)
        // and (c11, bare_metal) substrate is in `sce-link-runtime`
        // (rust trait + per-OS downstream impls) and the c11 lower; a C++
        // link wraps the C11 driver (docs/adr/0233, D5).
        ForgeKind::Link => KindClass::McuClass,
        // RFC §synth-5-E / §synth-5-J-4: BufferPool is the second MCU-class kind.
        // Same matrix as Link: `(rust, *)` + `(c11, bare_metal)`, and C++,
        // which writes the C11 pool a C++ link receives into (docs/adr/0233,
        // D5); kotlin/go/python rejected via the same diagnostic.
        ForgeKind::BufferPool => KindClass::McuClass,
        // RFC §synth-5-D / §synth-5-J-4: Worker is the third MCU-class kind.
        // Same matrix as Link + BufferPool: `(rust, *)` + `(c11, bare_metal)`
        // only; cpp/kotlin/go/python rejected via the same diagnostic;
        // Worker dual-emits rust + c11 codegen.
        ForgeKind::Worker => KindClass::McuClass,
        // ADR 0057 §2: the feature model is read by its importers' conditions.
        ForgeKind::FeatureModel => KindClass::Declaration,
        // docs/adr/0115, D15: the properties of a machine and the values a
        // search of it is made over are read by `sce-codegen formal`.
        ForgeKind::Properties | ForgeKind::Exploration => KindClass::Declaration,
        // docs/adr/0151, D11: a view is read and checked into its plan on
        // every backend, and lowered by the lane of [`VIEW_BACKENDS`]; every
        // other backend refuses it by name ([`awaits_runtime`]), not as a
        // missing template.
        ForgeKind::View => KindClass::Generic,
        // docs/adr/0164, D13: an inductive document is read and checked on
        // every backend and lowered by the lanes of [`INDUCTIVE_BACKENDS`];
        // every other backend refuses it by name ([`awaits_runtime`]), not as
        // a missing template.
        ForgeKind::Inductive => KindClass::Generic,
        // docs/adr/0170, D2: a seam document is read and checked on every
        // backend, and its interface generated by the lanes of
        // [`SEAM_BACKENDS`]; every other backend refuses it by name
        // ([`awaits_runtime`]), not as a missing template.
        ForgeKind::Seam => KindClass::Generic,
        // docs/adr/0177, D9: a tensor graph is read and checked on every
        // backend and lowered by the lanes of [`TENSOR_GRAPH_BACKENDS`], every
        // backend's.
        ForgeKind::TensorGraph => KindClass::Generic,
        // docs/adr/0158, D5 and D8: a message catalog is read and checked on
        // every backend, and generated by the lanes of
        // [`MESSAGE_CATALOG_BACKENDS`]; every other backend refuses it by name
        // ([`awaits_runtime`]), not as a missing template.
        ForgeKind::MessageCatalog => KindClass::Generic,
    }
}

/// Whether the per-`(kind, language)` Jinja2 template has shipped.
///
/// Exhaustive over both axes. The 11 baseline kinds shipped on all 6
/// backends at `758aea3f` (commit "close C11 byte-golden parity with
/// 5 backends"). When a new kind variant lands in `ForgeKind`, a new
/// outer `match` arm must list every `Language` arm — silent
/// fall-through to a default branch is forbidden, otherwise a kind
/// can ship a template on backend A while the matrix records it as
/// missing on A.
pub const fn template_ships(kind: ForgeKind, lang: Language) -> bool {
    match kind {
        // A codec ships on every backend, Swift the last. What Swift's codec
        // (`forge::generator::swift_codec`) refuses by name is a shape no codec
        // of the repository holds, as with the C++ printer (docs/adr/0081 step
        // 4): `sce-build/tests/a_swift_codec_is_written_wherever_rust_writes_one.rs`
        // holds every codec of the repository that Rust writes to being written
        // on Swift as well, but for those only an MCU-class backend writes.
        ForgeKind::Codec => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11
            | Language::Swift => true,
        },
        ForgeKind::Statechart
        | ForgeKind::Transform
        | ForgeKind::Lookup
        | ForgeKind::Condition
        | ForgeKind::Procedure
        | ForgeKind::Validator
        | ForgeKind::Filter
        | ForgeKind::Interpolation
        | ForgeKind::Timer
        | ForgeKind::Observer => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11 => true,
            Language::Swift => false,
        },
        // RFC §synth-5-A Algorithm: closed across all six backends.
        // Item A3 landed Rust + Cpp; item A5 closed C11 (RFC §synth-7);
        // a follow-up trio added Go + Kotlin + Python
        // in three independent commits.
        ForgeKind::Algorithm => match lang {
            Language::Rust
            | Language::Cpp
            | Language::C11
            | Language::Go
            | Language::Kotlin
            | Language::Python => true,
            Language::Swift => false,
        },
        // RFC §synth-5-C Link: rust, c11 and cpp templates ship (C++:
        // docs/adr/0233, D4). kotlin/go/python/swift are MCU-class-rejected
        // by `kind_class` ahead of this lookup, so their `template_ships`
        // value never enters the diagnostic flow — `false` here documents
        // "no shipped template" without falsely claiming emission.
        ForgeKind::Link => match lang {
            Language::Rust | Language::C11 | Language::Cpp => true,
            Language::Kotlin | Language::Go | Language::Python | Language::Swift => false,
        },
        // RFC §synth-5-E BufferPool: rust and c11 templates ship (c11:
        // `__attribute__((section, aligned))` storage table +
        // sidecar linker fragment + section attribute round-trip). C++ writes
        // the c11 template's pool, which a C++ link calls as C (docs/adr/0233,
        // D5). kotlin/go/python are MCU-class-rejected by `kind_class`
        // ahead of this lookup — `false` documents "no shipped
        // template" without falsely claiming emission.
        ForgeKind::BufferPool => match lang {
            Language::Rust | Language::C11 | Language::Cpp => true,
            Language::Kotlin | Language::Go | Language::Python | Language::Swift => false,
        },
        // RFC §synth-5-D Worker: dual-emit codegen on Rust + C11. The worker's
        // inbox is the queue it imports (`<sce:inbox ref>`, RFC §synth-5-P
        // Migration): the Rust template re-exports that queue's type as the
        // worker's inbox, and the C11 template includes the queue's header and
        // names its type, so neither carries a ring of its own and the memory
        // ordering is the queue algorithm's. cpp/kotlin/go/python remain
        // MCU-class-rejected by `kind_class` ahead of this lookup.
        ForgeKind::Worker => match lang {
            Language::Rust | Language::C11 => true,
            Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::Swift => false,
        },
        // RFC §synth-5-L BoundedCollection: the 6-backend codegen matrix is
        // closed per §synth-5-L. `Rust` ships (heapless::Vec
        // <T, N> std / no_std + SlotIndex Handle + insert/remove/
        // get/find_by_index/iter/len/capacity per §synth-5-L),
        // `Cpp` (std::array + std::bitset + uint64_t generation
        // + forward-iterator begin/end per §synth-5-L) + `Kotlin`
        // (Array<T?>(N) + BooleanArray + LongArray generation + Iterable<T>
        // per §synth-5-L), `Go` ([N]T + [N]bool + [N]uint64
        // + ForEach callback per §synth-5-L) + `Python` (list[Optional
        // [T]] + bytearray mask + list[int] gen + __iter__ + Optional[H]
        // overflow per §synth-5-L) + `C11` (struct slots[N] +
        // generation[N] + bitmap[(N+31)/32] + count with snake_case
        // _insert/_remove/_get/_find_by_index/_foreach API per §synth-5-L).
        // All 6 backends emit; the §synth-5-L matrix is
        // entirely closed. Swift has no emitter yet.
        ForgeKind::BoundedCollection => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11 => true,
            Language::Swift => false,
        },
        // Enum ships on all 6 backends
        // via `tools/codegen/templates/forge/<lang>/enum.<ext>.jinja2`
        // — `generator.rs::render_enum` lowers `EnumModel` to a typed
        // backend-native enum. Matches the
        // §synth-5-J-4 Generic-class contract; matrix dispatch lets every
        // `(Enum, lang)` pair through to the per-language render arm. Swift writes
        // the kind in part ([`ships_in_part`]): a closed enum.
        ForgeKind::Enum => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11 => true,
            Language::Swift => false,
        },
        // EventSchema ships on all 6
        // backends via `tools/codegen/templates/forge/<lang>/event_schema.<ext>.jinja2`
        // — `generator.rs::render_event_schema` lowers
        // `EventSchemaModel` to a per-backend payload struct
        // (`struct <Schema>Payload` / `data class <Schema>Payload` /
        // `@dataclass` / `typedef struct ... <Schema>Payload_t`).
        // Matches the §synth-5-J-4 Generic-class contract; matrix dispatch
        // lets every `(EventSchema, lang)`
        // pair through to the per-language render arm. Swift writes the kind in
        // part ([`ships_in_part`]): a struct of scalar fields.
        ForgeKind::EventSchema => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11 => true,
            Language::Swift => false,
        },
        // RFC §synth-5-P Queue: the algorithms live once per language in
        // that language's forge runtime (SCE_FORGE.md §2.1), so a backend
        // can emit a queue only once its runtime has them. Rust's has
        // (`sce_forge_runtime::queue`: the Lamport ring and SCQ) and so has
        // C++'s (`sce/forge/queue.h`: the same two), Go's
        // (`sce-forge-runtime/queue`: the same two) and Kotlin's
        // (`com.sce.forge.runtime.queue`: the same two) and Python's
        // (`sce_forge_runtime.queue`: one ring under one lock, `blocking`) and
        // C11's (`sce/c/forge/queue.h`: the Lamport ring and SCQ over 64-bit and
        // 32-bit entries, and `queue_irq.h` for a target with no
        // read-modify-write atomic). Swift's (`SceForgeRuntime`: the same two and
        // the two segmented rows) writes a queue in part ([`ships_in_part`]): the
        // intrusive storage is refused by name, so the matrix does not say it
        // ships in whole.
        ForgeKind::Queue => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Go
            | Language::Kotlin
            | Language::Python
            | Language::C11 => true,
            Language::Swift => false,
        },
        // A declaration has no template on any backend: there is nothing to render.
        ForgeKind::FeatureModel | ForgeKind::Properties | ForgeKind::Exploration => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Go
            | Language::Kotlin
            | Language::Python
            | Language::C11
            | Language::Swift => false,
        },
        // ADR 0062 BroadcastLog: the algorithm lives once per language in that
        // language's forge runtime, and the template that stores a document's
        // element over it ships per language. Which languages have landed is
        // [`BROADCAST_LOG_BACKENDS`], the one list both this answer and
        // [`awaits_runtime`] read.
        ForgeKind::BroadcastLog => lists(BROADCAST_LOG_BACKENDS, lang),
        // docs/adr/0087, section 3.1, item 7: a unit with `REVISION`, `MAX_LEN`
        // and `render` on every backend (`forge/<language>/text_template.*`).
        ForgeKind::TextTemplate => match lang {
            Language::Rust
            | Language::Cpp
            | Language::Go
            | Language::Kotlin
            | Language::Python
            | Language::C11
            | Language::Swift => true,
        },
        // docs/adr/0092, section 7: the generated sum type of a union lands one
        // backend at a time. Which have landed is [`UNION_BACKENDS`], the one
        // list both this answer and [`awaits_runtime`] read.
        ForgeKind::Union => lists(UNION_BACKENDS, lang),
        // docs/SCE_TEST_PROFILE.md §12.6, slices 3 and 6: a template's matcher
        // and a specific template's value land one backend at a time, C++
        // first, then Rust, Kotlin, Go, Python, C11 and Swift.
        // Which have landed is [`TEST_TEMPLATE_BACKENDS`], the one list both
        // this answer and [`awaits_runtime`] read.
        ForgeKind::TestTemplate => lists(TEST_TEMPLATE_BACKENDS, lang),
        // docs/SCE_TEST_PROFILE.md §12.6, slices 4 and 6: a test component's
        // machine, driven by the profile's runtime through the doors of §12.3,
        // lands one backend at a time, C++ first, then Rust, Kotlin, Go, Python,
        // C11 and Swift. Which have landed is [`TEST_COMPONENT_BACKENDS`], the
        // one list both this answer and [`awaits_runtime`] read.
        ForgeKind::TestComponent => lists(TEST_COMPONENT_BACKENDS, lang),
        // docs/SCE_TEST_PROFILE.md §12.6, slices 5 and 6: the tables of a
        // configuration, a test case and a suite, which the profile's runner
        // reads, land one backend at a time, C++ first, then Rust, Kotlin, Go,
        // Python, C11 and Swift; a port type, read by the units of the
        // components and configurations that name it, lands with them. Which
        // have landed is [`TEST_SUITE_BACKENDS`], the one list both this answer
        // and [`awaits_runtime`] read.
        ForgeKind::TestPortType
        | ForgeKind::TestConfiguration
        | ForgeKind::TestCase
        | ForgeKind::TestSuite => lists(TEST_SUITE_BACKENDS, lang),
        // docs/adr/0151, D11: the circuit a view's plan prints, over the
        // operators of the forge runtime, ships on the backends of
        // [`VIEW_BACKENDS`], the one list both this answer and
        // [`awaits_runtime`] read.
        ForgeKind::View => lists(VIEW_BACKENDS, lang),
        // docs/adr/0164, D5 and D13: the node type and the arena of an
        // inductive document ship on the backends of [`INDUCTIVE_BACKENDS`],
        // the one list both this answer and [`awaits_runtime`] read.
        ForgeKind::Inductive => lists(INDUCTIVE_BACKENDS, lang),
        // docs/adr/0170, D2: the interface of a seam ships on the backends of
        // [`SEAM_BACKENDS`], the one list both this answer and
        // [`awaits_runtime`] read.
        ForgeKind::Seam => lists(SEAM_BACKENDS, lang),
        // docs/adr/0177, D9: the function a tensor graph is ships on the
        // backends of [`TENSOR_GRAPH_BACKENDS`], the one list both this answer
        // and [`awaits_runtime`] read.
        ForgeKind::TensorGraph => lists(TENSOR_GRAPH_BACKENDS, lang),
        // docs/adr/0158, D5: the plans of a catalog's messages ship on the
        // backends of [`MESSAGE_CATALOG_BACKENDS`], the one list both this
        // answer and [`awaits_runtime`] read.
        ForgeKind::MessageCatalog => lists(MESSAGE_CATALOG_BACKENDS, lang),
    }
}

/// The backends that generate a message catalog (docs/adr/0158, D5 and D8):
/// the plan of each message, which the host's formatter reads over the pinned
/// Unicode and CLDR data. Rust, native and on `wasm32-unknown-unknown`, is its
/// lane: it has the formatter (`backends/rust/text`) and the templates of the
/// units of a deployment's languages and of a message set in them
/// (`forge::generator::rust_message_text`). No other backend joins it: each, and the Interpreter,
/// refuses a catalog by name (`codegen/text-facility-not-served`,
/// [`crate::forge::message_catalog::document_ungenerated`]).
pub const MESSAGE_CATALOG_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower an inductive document (docs/adr/0164, D13): the
/// node type the generator writes for the document and the arena its values
/// are held in. Rust, native, `no_std` and on `wasm32-unknown-unknown`, and
/// C11 are its lanes, and each joins this list in the change that gives it the
/// arena of its runtime, the template of the node type and the dispatch arm
/// that renders it, and in no other change. No other backend joins it: each,
/// and the Interpreter, refuses an inductive document by name
/// (`generate/unsupported-feature`, [`crate::forge::inductive::document_unlowered`]).
pub const INDUCTIVE_BACKENDS: &[Language] = &[];

/// The backends that generate the interface of a seam (docs/adr/0170, D2 and
/// the amendment of order step 2, item 9): the operations trait or prototypes,
/// the world's, the handle types, the abstract state's type and the
/// abstraction. Rust and C11, the languages of the checkers that prove a
/// seam's body (Kani, CBMC), are its lanes: each has the template of the
/// interface (`forge/rust/seam.rs.jinja2`, `forge/c/seam.h.jinja2`) and the
/// dispatch arm that renders it (`forge::generator::seam_interface`). No other
/// backend joins it: each, and the Interpreter, refuses a seam by name
/// (`generate/unsupported-feature`, [`crate::forge::seam::document_ungenerated`]).
pub const SEAM_BACKENDS: &[Language] = &[Language::Rust, Language::C11];

/// The backends that lower a tensor graph (docs/adr/0177, D9): the function
/// its operators compute, held bit for bit to the oracle of the numerical
/// harness, which the reference evaluator computes. Every lane prints the one
/// lowering (`crate::forge::tensor_graph::lowering`), which decides what the
/// function computes, through its own template of the function
/// (`forge/<lane>/tensor_graph.<ext>.jinja2`), which spells it; a lane is its
/// template, its fragment of the numerical harness held to the same oracle,
/// and the dispatch arm that renders it (the order of work, step 6). Rust is
/// its first lane, then C11, C++, Go, Kotlin, Python and Swift, so every
/// backend lowers a tensor graph; a backend added later joins this list in the
/// change that gives it the same, and in no other change.
pub const TENSOR_GRAPH_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::C11,
    Language::Cpp,
    Language::Go,
    Language::Kotlin,
    Language::Python,
    Language::Swift,
];

/// The backends that lower a view (docs/adr/0151, D11): Rust, native and on
/// `wasm32-unknown-unknown`, is the lane, with the operators of its forge
/// runtime (`sce_forge_runtime::view_maintenance`), the template of the circuit
/// (`forge/rust/view.rs.jinja2`) and the dispatch arm that renders it
/// (`crate::forge::view::rust`). No other backend joins it: each, and the
/// Interpreter, refuses a view by name (`view/backend-unsupported`,
/// [`crate::forge::view::backend_unsupported`]).
pub const VIEW_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that generate a union (docs/adr/0092, section 7): the unit of a
/// union document, its sum type, and a field of an event schema's unit that
/// holds a union at any depth. A backend joins this list in the change that
/// gives it the template (`tools/codegen/templates/forge/<language>/union.*.jinja2`),
/// the dispatch arm that renders it and the spelling of a union in a schema
/// unit's field ([`crate::forge::schema_unit_type::unit_type`]), and in no
/// other change, for the reason [`BROADCAST_LOG_BACKENDS`] gives. A backend
/// not listed refuses a union document and a union field by name
/// (`generate/unsupported-feature`, [`crate::forge::union_check`]).
///
/// What a statechart and an algorithm hold of a union is not decided here: a
/// statechart's variable, a read of a payload that holds one and a send of
/// that payload are composed values, which a backend lowers where its composed
/// lowering does ([`crate::forge::event_schema_check::ComposedLowering`]).
pub const UNION_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::C11,
    Language::Swift,
];

/// The backends that serve a decimal, `decimal(P, S)` (docs/adr/0162, D12): the
/// lanes whose runtime holds its value and its arithmetic, and whose generator
/// prints it wherever the type stands. A backend joins this list in the change
/// that gives it the runtime and every printer of the type, and in no other
/// change. A backend not listed refuses every document that holds a decimal by
/// name (`generate/unsupported-feature`,
/// [`crate::forge::value_type::decimal_unserved`]), naming the place, the type
/// and the lanes listed here; so do the Interpreter and the TTCN-3 export, which
/// are no [`Language`]. The conformance kit runs a decimal fixture exactly where
/// this list says it generates (`conformance`).
///
/// A lane listed here lowers a decimal place by place, as that record's order
/// of work lands each; a place it does not lower yet refuses a decimal by name,
/// naming the order of work ([`crate::forge::value_type::DECIMAL_LANDING`]).
pub const DECIMAL_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that serve a JSON object of no schema, `json_object[B, depth D,
/// members K]` (docs/adr/0163, "Amendment (2026-12-25)", A5): the lanes whose
/// runtime reads one into its canonical text by the one reader of the type and
/// whose generator holds it wherever the type may stand. A backend joins this
/// list in the change that lands its reader and its run of the type's shared
/// table, `tests/json_text/json_object.json`, and in no other change. A backend
/// not listed refuses every document that holds one by name
/// (`generate/unsupported-feature`,
/// [`crate::forge::json_object_lanes::refusal`]), naming the place, the type and
/// the lanes listed here; so do the Interpreter and the TTCN-3 export, which are
/// no [`Language`].
pub const JSON_OBJECT_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that open a machine with an open value, `<data sce:from="open">`
/// (docs/adr/0206, D7): the lanes whose generated constructor takes the values
/// and, with no heap, the storage the bounds that name them hold. A backend
/// joins this list in the change that lands its constructor and its storage,
/// and in no other change. A backend not listed refuses every statechart that
/// declares an open value by name (`generate/unsupported-feature`,
/// [`crate::forge::open_value_lanes::refusal`]), naming the value and the lanes
/// listed here, before it reads the document's imports; so does the lowering
/// every target shares, the Interpreter's among them, before it reads a
/// variable.
pub const OPEN_VALUE_BACKENDS: &[Language] = &[Language::Rust];

/// The backends of [`UNION_BACKENDS`] whose test profile (docs/SCE_TEST_PROFILE.md
/// §11.9, §12.3) matches a union: a test template whose type reaches one,
/// with its canonical form, and a test component that receives through such
/// a template. A backend joins this list in the change that gives its
/// template walk the spelling of a union's case
/// (`generator::test_template_walk::TemplateSpelling::case`) and its runtime the
/// canonical form of one, and only after it is in [`UNION_BACKENDS`], whose
/// unit the template names. A backend of [`UNION_BACKENDS`] not listed here
/// generates the union's unit and refuses such a template and such a
/// component by the union's name (`generate/unsupported-feature`), as a step of
/// the landing (docs/adr/0092, section 7, last paragraph).
pub const TEST_PROFILE_UNION_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Kotlin,
    Language::Go,
    Language::Swift,
    Language::Python,
    Language::Cpp,
    Language::C11,
];

/// The backends that generate a codec message type (docs/adr/0102, section
/// 1.1 and section 2.2): the record view of a codec a port type names, as
/// native units of its own (`<codec unit>_message`, with the union and the
/// enum of its variant), a template over it, a test component that receives
/// through such a template, and a configuration whose system port carries
/// one, its codec door decoding the received octets with the codec's own
/// generated decoder into the view and encoding a sent view with the codec's
/// encoder. A backend joins this list in the change that lands its message
/// units and its codec door, and in no other change. A backend not listed
/// refuses each of them by name (`generate/unsupported-feature`), as a step
/// of the landing (docs/adr/0102, Landing order, steps 5 and 6).
pub const CODEC_MESSAGE_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that generate a test configuration one of whose maps hands the
/// system adapter a value (docs/adr/0247, D12): the tables hold what each
/// system port is mapped with, a literal the configuration fixes or a module
/// parameter of the suite, and the runtime gives the maker of the port's
/// adapter the values of the test case it makes one for. A backend joins this
/// list in the change that lands both, and in no other change. A backend not
/// listed refuses such a configuration by name (`generate/unsupported-feature`):
/// tables that left the values out would start an adapter that was told
/// nothing.
pub const MAP_PARAMETER_BACKENDS: &[Language] = &[Language::Rust, Language::Cpp];

/// The backends that lower an algorithm over a union (docs/adr/0092, Landing
/// order step 5): a parameter, a local and a return of `union:U`, each the
/// type the union's own unit declares, its tag and its cases' fields read where
/// the narrowing proves them, a union local built as the case its tag names,
/// and the end of a body no path reaches closed as the backend says it is not
/// reached; and a statechart's call of such an algorithm, its union handed over
/// and taken back case by case between the machine's own sum and the unit's
/// (section 6.1 item 7). A backend joins this list in the change that gives it
/// those spellings, and only after it is in [`UNION_BACKENDS`], whose unit the
/// algorithm names. A backend not listed refuses such an algorithm by name
/// (`generate/unsupported-feature`) where it renders it, and a statechart that
/// calls one where it renders the statechart; the algorithm is judged alike on
/// every backend before that.
pub const ALGORITHM_UNION_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Swift,
    Language::Python,
    Language::C11,
];

/// The backends on which an algorithm calls another algorithm that takes or
/// returns a list (SCE_FORGE.md section 4.12): a list parameter of the callee is
/// lent a list the caller holds, by the place that holds it (a list parameter, a
/// list local, the list field of a record parameter), of any bound, since a
/// parameter is a view of its argument, and of an element that fits the one the
/// parameter declares (docs/adr/0086, section 5.1); and a
/// list the callee returns is taken whole by an `<sce:assign>` to a list local
/// whose type it fits, in a body that receives the failure of a callee that
/// declares `may-fail`. Each backend lends a list the way its parameter holds
/// one (`expr::handed_list`) and takes a returned one whole into the local it
/// declares (`lower_whole_list_call`): Rust and C11 through a destination the
/// caller holds for the call (docs/adr/0082, section 7, C11's in the struct of
/// the caller's own working storage), every other backend as the value the
/// call answers. The Interpreter, whose imports are read in Kotlin's words
/// (`static_js_algorithm`), hands a list as Kotlin does. A backend joins this
/// list in the change that gives it those spellings. On a backend not listed,
/// such a call is refused where it is written, naming the list slot
/// (`expression/unsupported-construct`).
pub const ALGORITHM_LIST_CALL_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Swift,
    Language::Python,
    Language::C11,
];

/// The backends on which an algorithm takes a record whose schema holds a list
/// of numbers, `bool`s or records (docs/adr/0086, section 7.3), as a parameter
/// it reads and does not write, lent by reference in the type the schema's unit
/// declares (Rust: `&Payload`, its list a `BoundedList<T, N>`): read by `len`,
/// a `<sce:foreach>` and, for a number or a `bool`, an index, and lent whole to
/// another algorithm's list parameter.
/// A backend not listed refuses such a record by name
/// (`generate/unsupported-feature`), naming the schema and the field.
pub const ALGORITHM_LISTED_RECORD_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower an algorithm over a map or a set (docs/adr/0108,
/// D5, D6 and "Order of work" step 7): a parameter that views the caller's map
/// with no copy, one declared `inout` and written in place, a local and a
/// return, read by `len`, `has` and `m[k]`, written by `<sce:put>`,
/// `<sce:remove>` and `<sce:clear>` and walked by `<sce:foreach key>`. A
/// backend joins this list in the change that gives it those spellings; a
/// backend not listed refuses such an algorithm by name
/// (`generate/unsupported-feature`) where it renders it, before any statement
/// of its body is lowered, and the algorithm is judged alike on every backend
/// before that, where its document is read.
///
/// A statechart on a backend listed here lends an imported algorithm its map
/// (`StaticTarget::lends_maps`, the `<sce:call>` statement of D6 item 2); on
/// any other the call is refused by name first
/// (`static_lowering::lent_map_unlowered`). The Interpreter's ECMAScript
/// lowering lowers both, the first lane to (D10), and is no [`Language`]: its
/// target answers for itself.
///
/// Rust lends a map by `&` or `&mut` the caller's, and holds a map local and
/// a writing walk's copy in the frame, as it holds a buffer. C11 reaches every
/// map through an address in its caller's storage: a map lent, a map returned,
/// built in the caller's destination, and a map local or the copy a writing
/// walk walks, held where the caller holds a call's storage (docs/adr/0108, D4
/// "Storage"), so no frame holds more than one entry.
pub const ALGORITHM_MAP_BACKENDS: &[Language] = &[Language::Rust, Language::C11];

/// The backends that lower an algorithm over a map or a set whose type names
/// the comparison its keys are walked in (docs/adr/0207, D6 and "Order of
/// work", step 7): a parameter lent such a map, one written in place, a local
/// and a return, each walked in its order and a put of an absent key placed by
/// the comparison. Each is among [`ALGORITHM_MAP_BACKENDS`], which lower the
/// map itself. A backend joins this list in the change that gives it those
/// spellings; one not listed refuses such an algorithm by name
/// (`generate/unsupported-feature`) where it renders it, and a statechart's
/// call that lends such a map or takes one back where the statechart is
/// lowered (`static_lowering::lent_map_order_unlowered`), so that no lane
/// walks one in the order each key was first put. The Interpreter's ECMAScript
/// lowering lowers both and is no [`Language`]: its target answers for itself.
/// Rust holds a lent map and the destination of a returned one in the caller's
/// order, a type parameter of the function, and a map the body builds in a
/// unit type its own unit declares (`crate::forge::rust_algorithm_map`). C11
/// reaches a lent map and the destination through the address of the caller's
/// map, whose layout carries its comparison, and holds a map the body builds
/// in the type a machine names for one of the same parts, bound and
/// comparison (`static_lowering::c11_ordered_map_type_decl`).
pub const ALGORITHM_MAP_ORDER_BACKENDS: &[Language] = &[Language::Rust, Language::C11];

/// The backends that lower an algorithm over a map or a set whose type names
/// the sorted lookup, `lookup:sorted` (docs/adr/0263, D4 and D6), each among
/// [`ALGORITHM_MAP_BACKENDS`]. One not listed refuses such an algorithm by name
/// (`generate/unsupported-feature`) where it renders it, and a statechart's
/// call that lends such a map or takes one back where the statechart is
/// lowered (`static_lowering::lent_map_lookup_unlowered`), so that no lane
/// finds a key by a scan whose worst case the type does not declare. The
/// Interpreter's ECMAScript lowering lowers both and is no [`Language`]: its
/// target answers for itself.
pub const ALGORITHM_MAP_LOOKUP_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower a graph and the statements over one
/// (docs/adr/0165, D7): `<sce:graph>` and `<sce:reach>`,
/// `<sce:breadth-first>`, `<sce:shortest-paths>`,
/// `<sce:topological-order>` and `<sce:prune>`, each a call of the one
/// library whose answer depends only on the contents of the graph's two
/// tables. Rust lowers them: each statement a call of the runtime's adapter
/// (`sce_forge_runtime::graph`) over the machine's own tables, in a working
/// storage the machine keeps (`StaticTarget::graph_store`). A backend joins
/// this list in the change that gives it the library,
/// held to the library's cases; a backend not listed refuses a document that
/// holds a graph or a statement over one by the element's name
/// (`generate/unsupported-feature`, [`crate::forge::graph::unlowered`]) where
/// it renders the document, after the document was judged as it is on every
/// backend and before the backend reads the document's maps. The Interpreter's
/// ECMAScript lowering is no [`Language`] and is not listed: it refuses the
/// same way (`StaticTarget::lowers_graphs`).
pub const GRAPH_BACKENDS: &[Language] = &[Language::Rust];

/// The backends on which a `sce-static` statechart calls an imported algorithm
/// that returns a text or a byte string, `string[N]` or `bytes[N]`, or takes a
/// byte string. A text or a byte string returned is taken whole by an
/// `<assign>` into a variable of its type that holds its bound, as a list
/// returned is (docs/adr/0082); a byte string handed over is lent as the view
/// the algorithm's parameter takes, as a text is. A backend joins this list in
/// the change that gives its machine those spellings; on any other the
/// document that makes such a call is refused by name first
/// (`static_lowering::text_call_unlowered`, `generate/unsupported-feature`).
/// The Interpreter's ECMAScript lowering is no [`Language`] and is not listed:
/// it refuses such a call the same way.
///
/// Rust hands the algorithm an empty `SceString<M, SceStorage>` or
/// `SceBytes<M, SceStorage>` of the return's bound, which the algorithm writes,
/// and the variable takes the text whole from it once the call has answered
/// that it was written; a byte string is lent by `&` as the `&[u8]` the
/// parameter takes (docs/adr/0184, D1 and D2).
pub const ALGORITHM_TEXT_CALL_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower a call of an imported algorithm that returns a
/// byte string, or takes one, on the plain call path: an algorithm whose
/// slots are all scalars, which the statechart calls by its own name and no
/// adapter of its own (`StaticValueSignature::adapted`).
/// Every backend of [`ALGORITHM_TEXT_CALL_BACKENDS`] is one, since it lowers
/// every such call on both paths; a backend listed here alone refuses by name
/// a call of an algorithm that returns a text, and one of an algorithm with a
/// byte string slot that is called through an adapter
/// (`static_lowering::text_call_unlowered`, `generate/unsupported-feature`).
///
/// C11 hands the algorithm the destination of the return's bound its machine
/// holds for the call, a member of its `scratch` of the algorithm's own
/// `<symbol>_bytes_t`, and reads what was written as the view the variable
/// is copied from once the call has answered that it was; a byte string is
/// lent as the `sce_forge_bytes_view_t` the parameter takes, the pointer and
/// the length the machine's byte string is made of (docs/adr/0187, D3).
///
/// C++ takes the `OwnedBytes` of the return's bound the algorithm answers and
/// holds it to the variable's bound as any byte string is held, the call failing
/// only where the algorithm declares `may-fail`; a byte string is lent as the
/// `SCE::Forge::Span<const std::uint8_t>` the parameter takes, a view of the
/// bytes where the machine holds them (docs/adr/0187, D3 as amended).
pub const ALGORITHM_BYTES_CALL_BACKENDS: &[Language] =
    &[Language::Rust, Language::C11, Language::Cpp];

/// The backends that lower an algorithm whose body calls the decode or the
/// encode of a codec it imports (docs/adr/0205, D2 to D4): `Frame.decode(b)` as
/// the init of a record local of `record:Frame`, and `Frame.encode(v)` as the
/// value appended to a byte buffer, a failure of either carried to the caller as
/// the algorithm's own. The call is judged alike on every backend, where the
/// document is read (`crate::forge::codec_call`); a backend not listed refuses
/// the algorithm by name (`generate/unsupported-feature`) after that judgment
/// and before any judge that types the body, and so does the Interpreter's
/// ECMAScript lowering, which is no [`Language`].
///
/// A backend joins this list in the change that gives it the lowering of D7:
/// the codec's value held in the type the codec's own unit declares, its bytes
/// read from and written into the algorithm's byte strings, and the codec's
/// failure carried as the algorithm's.
///
/// Rust has it (`crate::forge::rust_codec_call`): the value lent to a parameter
/// by reference, the decode held to the whole byte string, the encode written
/// through the algorithm's byte buffer as its sink, and either failure the
/// `AlgorithmError::Codec` of its runtime. The value a backend listed here
/// holds is said in one place (`crate::forge::codec_call::held_value`): today
/// that of a positional codec whose every field is a number or a `bool`.
pub const CODEC_CALL_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower an algorithm whose body appends to a buffer the
/// text or the byte string an algorithm it imports returns (docs/adr/0210):
/// `<sce:append target="out" expr="Callee(a, b)"/>`, the callee's value
/// written after what the buffer held. The call is judged alike on every
/// backend, where the document is read (`crate::forge::buffer_call`); a
/// backend not listed refuses the algorithm by name
/// (`generate/unsupported-feature`) after that judgment and before any judge
/// that types the body, and so does the Interpreter's ECMAScript lowering,
/// which is no [`Language`].
///
/// A backend joins this list in the change that gives it the lowering of D8
/// and a test that runs it. Rust hands the callee's body, `<symbol>_into`, the
/// room the buffer has left (`sce_portable_bytes::Destination`), so the value
/// is written once, where it stays, with and without an allocator.
pub const ALGORITHM_BUFFER_CALL_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower an algorithm that builds the text it returns in a
/// text buffer, a `string[N]` local that states no `init` (docs/adr/0184, D3):
/// appended to by a text, whole, and by the code point an unsigned integer of at
/// most 32 bits names, encoded as UTF-8, read back by `len` and returned by
/// name. A backend joins this list in the change that gives it those
/// spellings; a backend not listed refuses such an algorithm by name
/// (`generate/unsupported-feature`) where it renders it, before any statement
/// of its body is lowered, and the algorithm is judged alike on every backend
/// before that, where its document is read. Every backend is listed: none
/// refuses such an algorithm. The Interpreter's ECMAScript lowering, no
/// [`Language`], holds the buffer as the string it builds, appended to through
/// the library's `$SceStatic.appendText`.
///
/// Rust builds the text in the caller's destination itself, the
/// `&mut SceString<M, SceStorage>` a text return is written into (D1), a
/// parameter of the buffer's own name, emptied where the body declares it.
/// C11 builds it in the caller's `<symbol>_text_t`, `{ char text[M + 1];
/// size_t len; }`, behind a pointer of the buffer's name, terminated after
/// every append, and answers `bool` as a byte string's destination does; the
/// runtime's `sce_forge_algorithm_text_append` family appends a text or a code
/// point whole or not at all. C++ builds it in an `OwnedText` of the body's own
/// that holds the bound's room in itself (docs/adr/0086, section 16.12), and
/// answers it in a result as Rust does; the runtime's
/// `SCE::Forge::Checked::appendText` and `appendCodePoint` append whole or not
/// at all, in a body that declares `may-fail` and in one that does not.
/// Go, Kotlin, Python and Swift build it in the buffer each builds a byte
/// string in, whose type states no bound: the runtime is handed the bound with
/// each append and makes it whole or not at all, and the text is answered
/// beside its failure whether or not the algorithm declares `may-fail`. Go
/// builds it in a `[]byte`, through `scealgorithm.AppendBytes` and
/// `AppendCodePoint`, and returns its bytes as a `string`. Kotlin builds it in a
/// `SceByteBuf`, through `SceChecked.addText` and `addCodePoint`, and returns it
/// by `SceByteBuf.toText`. Python builds it in a `bytearray`, through
/// `sce_algorithm.append_text` and `append_code_point`, and returns its bytes
/// decoded. Swift builds it in a `[UInt8]`, through `Checked.appendText` and
/// `appendCodePoint`, and returns the `String` its bytes decode to.
pub const ALGORITHM_TEXT_BUFFER_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::C11,
    Language::Cpp,
    Language::Go,
    Language::Kotlin,
    Language::Python,
    Language::Swift,
];

/// The backends that lower a byte of a text an algorithm reads at an index,
/// `text[i]`: the `uint8` at `i` of the text's UTF-8, the bytes `len` of the
/// text counts (docs/adr/0187, D1), read through the byte view a text handed to
/// a byte string parameter is read through, and checked or proved as any index
/// is. A backend joins this list in the change that gives it that read; a
/// backend not listed, and the Interpreter's ECMAScript lowering, refuse the
/// read by name where its expression is lowered
/// (`expression/unsupported-construct`), since a text there is no array of its
/// UTF-8 bytes and an index of it would read a code unit or a character.
///
/// Rust reads the byte from `str::as_bytes`, the view the text already is.
pub const ALGORITHM_TEXT_BYTE_READ_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that lower an algorithm over a list of the values of an enum,
/// `list<enum:E>` (SCE_FORGE.md §4.12): a read-only parameter, a buffer local
/// and a return, each element in the type the enum's own document declares,
/// read by `len`, an index and `<sce:foreach>`, and appended to. A backend joins
/// this list in the change that gives it those spellings; a backend not listed
/// refuses such an algorithm by name (`generate/unsupported-feature`) where it
/// renders it, before any statement of its body is lowered, and the algorithm
/// is judged alike on every backend before that
/// ([`crate::forge::static_enum`]).
///
/// The Interpreter's ECMAScript lowering holds such a list as the array of its
/// elements' declared names, as it holds one of them, and is no [`Language`]:
/// its target answers for itself. A statechart's variable is no list of enum
/// values on any backend
/// ([`crate::forge::value_type::WrittenType::slot_view`]), so no call of a
/// statechart hands an algorithm one or takes one from it.
pub const ALGORITHM_ENUM_LIST_BACKENDS: &[Language] = &[Language::Rust];

/// The backends that generate a test template (docs/SCE_TEST_PROFILE.md
/// §11.9, §12.6): a unit that declares the template's `match` and, for a
/// specific template, its `value`, over the record types the backend's event
/// schema unit declares. A backend joins this list in the change that gives it
/// the template (`tools/codegen/templates/forge/<language>/test_template.*.jinja2`)
/// and the dispatch arm that renders it, its spelling of the walk every backend
/// shares, and in no other change, for the reason [`BROADCAST_LOG_BACKENDS`]
/// gives. A backend not listed refuses a template by name
/// (`generate/unsupported-feature`,
/// [`crate::forge::test_profile::document_not_generated`]). One that lowers no
/// union ([`UNION_BACKENDS`]) refuses a template whose type reaches one.
pub const TEST_TEMPLATE_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::C11,
    Language::Swift,
];

/// The backends that generate a test component (docs/SCE_TEST_PROFILE.md
/// §11.9, §12.6): the backend's statechart machine of the component, lowered
/// through the doors of §12.3 ([`crate::test_component::snapshot::lower`]),
/// and beside it the component the profile's runtime drives. A backend joins
/// this list in the change that gives its static lowering the spellings of a
/// branch, its statements and a send's value
/// ([`crate::forge::static_lowering::StaticTarget::snapshot_match`] and its
/// siblings) and its templates the component, and in no other change, for the
/// reason [`BROADCAST_LOG_BACKENDS`] gives. A backend not listed refuses a test
/// component by name where a machine is written (`generate/unsupported-feature`,
/// [`crate::forge::test_profile::document_not_generated`]).
///
/// A listed backend that does not generate the suite's tables
/// ([`TEST_SUITE_BACKENDS`]) refuses a component that declares a module
/// parameter by name, since the value is the suite's
/// ([`crate::test_component::snapshot::lower`]); it reads one in the change
/// that joins it to that list, as C++, Rust, Kotlin, Go, Python, C11 and Swift
/// do.
pub const TEST_COMPONENT_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::C11,
    Language::Swift,
];

/// The backends that run a test suite (docs/SCE_TEST_PROFILE.md §11.9,
/// §12.6): a unit of the tables of each test configuration, test case and test
/// suite, over the profile's runtime and its runner, and a test port type that
/// writes no file, since the units that read it hold what they need of it by
/// name. A backend joins this list in the change that gives it the templates of
/// the three tables and the dispatch arms that render the four kinds, and in no
/// other change, for the reason [`BROADCAST_LOG_BACKENDS`] gives.
///
/// One list for the four kinds rather than one each: the tables are one
/// runtime's input, which a backend reads whole or not at all, so no backend
/// lands one of them without the others. The template and the component keep
/// their own lists, since a backend generates and tests each of them before
/// any suite runs. A backend not listed refuses each of the four by name
/// (`generate/unsupported-feature`,
/// [`crate::forge::test_profile::document_not_generated`]).
pub const TEST_SUITE_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Cpp,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::C11,
    Language::Swift,
];

/// The backends whose broadcast-log template has landed (ADR 0062, "Order of
/// landing"). A backend joins this list in the change that gives it the
/// template (`tools/codegen/templates/forge/<language>/broadcast_log.*.jinja2`)
/// and the dispatch arm that renders it, and in no other change: a backend
/// listed without them would be asked to emit what nothing writes, and one with
/// them and not listed would refuse a document it can generate.
///
/// It is not [`Language::ALL`] on purpose, for the reason
/// `STATIC_DATAMODEL_BACKENDS` is not: a new backend must not be admitted to a
/// capability it does not have. [`template_ships`] and [`awaits_runtime`] are
/// derived from it, so the two cannot disagree, and every test that holds the
/// kind to the backends that ship it reads it, so a landing is this one line and
/// the files that make it true.
///
/// A broadcast-log template stores the context of an element (ADR 0062 section 4,
/// "Caller inputs are part of the element"): the flag inputs and the variant tag
/// its codec asks its caller for, kept in the slot beside the bytes so that every
/// reader decodes an entry under what it was published under. That is part of
/// what a template is, for a language that writes every log and for one that
/// writes the log in part ([`ships_in_part`]), so no list says which templates
/// store it: a template without it does not land.
pub const BROADCAST_LOG_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Kotlin,
    Language::Python,
    Language::Go,
    Language::C11,
    Language::Cpp,
];

/// Whether `lang` is in `list`, as a `const fn` can ask it. Compared by
/// discriminant: `Language` derives `PartialEq`, which is not callable in a
/// constant expression.
const fn lists(list: &[Language], lang: Language) -> bool {
    let mut i = 0;
    while i < list.len() {
        if list[i] as u8 == lang as u8 {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether `kind` is a valid kind whose absence of a template on `lang` is a
/// runtime row that has not landed there yet, and not a defect of the generator.
///
/// A [`KindClass::Generic`] kind with no template on a backend is, by default,
/// `codegen/generic-kind-backend-emit-missing`: the matrix says the backend
/// should have emitted it, and none does. A kind that is parsed and checked
/// before a language's runtime has its row is not that: its document is valid
/// and the refusal is the kind's own code, which names the document and the
/// language (`broadcast-log/runtime-missing`, ADR 0062). [`lookup`] answers
/// [`EmitOutcome::RuntimeMissing`] for it, and the generator's dispatch builds
/// the refusal where the document is in hand.
///
/// The answer is per language because the rows land one language at a time: a
/// language whose template ships ([`template_ships`]) or is written in part
/// ([`ships_in_part`]) is out of it. No language awaits the broadcast log's runtime
/// today: the answer is what a language added to [`Language::ALL`] gets until its row
/// lands, and its dispatch arm builds
/// `GenerateError::BroadcastLogRuntimeMissing` where the document is in hand.
///
/// A language not in [`UNION_BACKENDS`] awaits the union's lowering
/// (docs/adr/0092, landing order): a union document is valid and checked, and
/// that language's dispatch arm refuses it by name with
/// `generate/unsupported-feature`
/// ([`crate::forge::union_check::document_unlowered`]).
pub const fn awaits_runtime(kind: ForgeKind, lang: Language) -> bool {
    match kind {
        // A language that writes the log in part ([`ships_in_part`]) has its row: Swift's
        // runtime is `BroadcastLog.swift`, and what it does not write is the elements its
        // codec does not lower, which it refuses by the construct and not as a missing row.
        ForgeKind::BroadcastLog => {
            !lists(BROADCAST_LOG_BACKENDS, lang) && !ships_in_part(ForgeKind::BroadcastLog, lang)
        }
        // docs/adr/0092: a union document is read and checked on every backend,
        // and a backend that does not lower a union yet refuses it by name in
        // its dispatch (`generate/unsupported-feature`, `crate::forge::union_check`).
        ForgeKind::Union => !lists(UNION_BACKENDS, lang),
        // docs/SCE_TEST_PROFILE.md §11.9: a document of the test profile is
        // read and checked on every backend, and each refuses to generate it
        // by name (`generate/unsupported-feature`,
        // `crate::forge::test_profile::document_not_generated`) until the
        // profile's runtime lands there.
        kind @ (ForgeKind::TestTemplate
        | ForgeKind::TestPortType
        | ForgeKind::TestComponent
        | ForgeKind::TestConfiguration
        | ForgeKind::TestCase
        | ForgeKind::TestSuite) => !template_ships(kind, lang),
        // docs/adr/0151, D11: a view document is read and checked into its
        // plan on every backend, and a backend that does not lower one refuses
        // it by name in its dispatch (`view/backend-unsupported`).
        ForgeKind::View => !lists(VIEW_BACKENDS, lang),
        // docs/adr/0164, D13: an inductive document is read and checked on
        // every backend, and a backend that does not lower one refuses it by
        // name in its dispatch (`generate/unsupported-feature`).
        ForgeKind::Inductive => !lists(INDUCTIVE_BACKENDS, lang),
        // docs/adr/0170, D2: a seam is read and checked on every backend, and
        // a backend that does not generate its interface refuses it by name in
        // its dispatch (`generate/unsupported-feature`).
        ForgeKind::Seam => !lists(SEAM_BACKENDS, lang),
        // docs/adr/0177, D9: a tensor graph is read and checked on every
        // backend, and lowered by the lanes of [`TENSOR_GRAPH_BACKENDS`].
        ForgeKind::TensorGraph => !lists(TENSOR_GRAPH_BACKENDS, lang),
        // docs/adr/0158, D8: a message catalog is read and checked on every
        // backend, and a backend that does not generate one refuses it by name
        // in its dispatch (`codegen/text-facility-not-served`).
        ForgeKind::MessageCatalog => !lists(MESSAGE_CATALOG_BACKENDS, lang),
        _ => false,
    }
}

/// Whether the template for `(kind, lang)` ships but lowers only part of what the
/// kind admits, refusing the rest by name: a backend on its way to
/// [`template_ships`], that already writes what it lowers.
///
/// Kept apart from [`template_ships`] on purpose. That one is the claim that a
/// backend writes the kind the way every other does, and a check that holds every
/// backend to what one of them writes ([`emitting`]) is right to include the
/// backend only when the claim is true: a partial backend refusing a document the
/// others accept would turn every such check red for a reason that is not a defect.
/// What a partial backend does lower is held by the checks written for it
/// ([`emitting_in_part`]), and a backend moves to [`template_ships`] when nothing
/// it refuses is left.
///
/// Swift's statechart lowers `datamodel="null"` and `sce-static` documents and the
/// `ecmascript` ones whose only uses of the Lua engine are `<data>` initialisers and
/// guards (`generator::reject_swift_unsupported_features` names each construct it does
/// not yet), its algorithm a body of scalars
/// (`swift_unlowered::swift_algorithm_unlowered` names each construct past
/// those), and its event schema a struct of scalar fields
/// (`forge::generator::swift_event_schema_unlowered` names each field past those), and
/// its enum a closed one (`swift_unlowered::swift_enum_unlowered` names an open enum
/// and a variant named for a reserved word), and its observer one whose events are cases Swift can spell
/// (`forge::generator::swift_observer_unlowered`), and its procedure one whose imports are the
/// functions of stateless kinds (`forge::generator::swift_procedure_unlowered`), and its broadcast
/// log one over an element whose codec Swift writes
/// (`BroadcastLogElementFacts::refusal_for` refuses every other element by the codec's own
/// refusal, and the narrow row of a deploy whose target has no 64-bit atomic is refused by
/// name), and its bounded collection one over an element codec Swift writes
/// (`BoundedCollectionResolution::element_swift_unlowered` refuses every other element), and its
/// queue one over an element codec Swift writes, in the four rows the selection table has for a
/// `bounded` or `segmented` storage (`QueueResolution::element_swift_unlowered` refuses every other
/// element; the `intrusive` storage is refused by name for the reason the resolver gives).
pub const fn ships_in_part(kind: ForgeKind, lang: Language) -> bool {
    matches!(
        (kind, lang),
        (ForgeKind::Statechart, Language::Swift)
            | (ForgeKind::Algorithm, Language::Swift)
            | (ForgeKind::EventSchema, Language::Swift)
            | (ForgeKind::Enum, Language::Swift)
            | (ForgeKind::Condition, Language::Swift)
            | (ForgeKind::Lookup, Language::Swift)
            | (ForgeKind::Interpolation, Language::Swift)
            | (ForgeKind::Filter, Language::Swift)
            | (ForgeKind::Transform, Language::Swift)
            | (ForgeKind::Validator, Language::Swift)
            | (ForgeKind::Timer, Language::Swift)
            | (ForgeKind::Observer, Language::Swift)
            | (ForgeKind::Procedure, Language::Swift)
            | (ForgeKind::BroadcastLog, Language::Swift)
            | (ForgeKind::BoundedCollection, Language::Swift)
            | (ForgeKind::Queue, Language::Swift)
    )
}

/// The backends that write `kind` in whole or in part, in [`Language::ALL`] order:
/// [`emitting`] and the backends [`ships_in_part`] names.
pub fn emitting_in_part(kind: ForgeKind) -> impl Iterator<Item = Language> {
    Language::ALL.iter().copied().filter(move |lang| {
        matches!(lookup(kind, *lang), EmitOutcome::Emit) || ships_in_part(kind, *lang)
    })
}

/// Whether `lang` is a language the MCU-class `kind` is printed in: Rust and
/// C11 print every one, and C++ prints a link, whose C++ machine wraps the C11
/// driver and reads the plans the other two read (docs/adr/0233, D4 and D5),
/// and the buffer pool a link receives into, which is the C11 pool, called as
/// C (D5). A worker stays the two MCU lanes'.
pub const fn serves_mcu_class(kind: ForgeKind, lang: Language) -> bool {
    match lang {
        Language::Rust | Language::C11 => true,
        Language::Cpp => matches!(kind, ForgeKind::Link | ForgeKind::BufferPool),
        Language::Kotlin | Language::Go | Language::Python | Language::Swift => false,
    }
}

/// Walk the matrix for `(kind, language)`. Returns `EmitOutcome::Emit`
/// when the template ships and the pair is on-policy; otherwise the
/// outcome names the §synth-5-J-4 violation.
pub const fn lookup(kind: ForgeKind, lang: Language) -> EmitOutcome {
    match kind_class(kind) {
        KindClass::McuClass => {
            if !serves_mcu_class(kind, lang) {
                EmitOutcome::McuClassOnNonMcuLanguage
            } else if template_ships(kind, lang) {
                EmitOutcome::Emit
            } else {
                EmitOutcome::TemplateMissing
            }
        }
        KindClass::Generic => {
            if template_ships(kind, lang) {
                EmitOutcome::Emit
            } else if awaits_runtime(kind, lang) {
                EmitOutcome::RuntimeMissing
            } else {
                EmitOutcome::TemplateMissing
            }
        }
        KindClass::Declaration => EmitOutcome::Declaration,
    }
}

/// The backends that emit `kind`, in [`Language::ALL`] order: the ones
/// [`lookup`] answers [`EmitOutcome::Emit`] for.
///
/// A check that holds every backend to what one of them writes iterates this,
/// not [`Language::ALL`]: a backend with no emitter yet is not one of the
/// backends that write it, and is refused by [`check`] instead, which is a
/// check of its own over the backends this leaves out.
pub fn emitting(kind: ForgeKind) -> impl Iterator<Item = Language> {
    Language::ALL
        .iter()
        .copied()
        .filter(move |lang| matches!(lookup(kind, *lang), EmitOutcome::Emit))
}

/// Whether `lang` emits at least one kind: the backends a run that sweeps "every
/// backend" means, in [`Language::ALL`] order, as opposed to the ones that are
/// known and render nothing yet.
pub fn emits_anything(lang: Language) -> bool {
    emitting(ForgeKind::Statechart).any(|emits| emits == lang)
        || ForgeKind::ALL_ATTR_NAMES
            .iter()
            .filter_map(|name| ForgeKind::from_attr(name))
            .any(|kind| matches!(lookup(kind, lang), EmitOutcome::Emit))
}

/// Whether a sweep over "every backend" asks `lang`: it emits something
/// ([`emits_anything`]) and writes no kind in part ([`ships_in_part`]).
///
/// A backend that writes some kind in whole and another in part (Swift writes a
/// text template and a test template whole, and its statechart in part) is
/// asked by name, where it refuses by the construct what it does not lower; a
/// sweep that included it would end the verdict of every document it lowers only
/// in part with a refusal that says nothing about the document. It joins the
/// sweep in the change that leaves it nothing in part.
pub fn sweeps(lang: Language) -> bool {
    emits_anything(lang)
        && !ForgeKind::ALL_ATTR_NAMES
            .iter()
            .filter_map(|name| ForgeKind::from_attr(name))
            .any(|kind| ships_in_part(kind, lang))
}

/// Whether `lang` writes anything at all, in whole or in part: [`emits_anything`],
/// or a kind in part ([`ships_in_part`]).
///
/// What a route that writes files serves, and what a refusal means by a backend
/// that "emits nothing yet": a backend that writes a statechart in part is asked
/// to generate one, and refuses by the construct what it does not lower. A sweep
/// over "every backend" ([`emits_anything`]) leaves it out until nothing it
/// refuses is left, since a verdict that refuses most documents says nothing
/// about the document.
pub fn writes_something(lang: Language) -> bool {
    emits_anything(lang)
        || ForgeKind::ALL_ATTR_NAMES
            .iter()
            .filter_map(|name| ForgeKind::from_attr(name))
            .any(|kind| ships_in_part(kind, lang))
}

/// Reject `(kind, lang)` with the matching `GenerateError` if the
/// matrix walker says the pair is unreachable; return `Ok(())` when
/// emit-eligible. Dispatch sites in `forge/generator.rs` call this
/// before routing to the per-kind `render_*` helper.
///
/// A kind a backend writes in part ([`ships_in_part`]) passes: its renderer
/// refuses by name, with the document in hand, what it does not lower yet.
pub fn check(kind: ForgeKind, lang: Language) -> Result<(), GenerateError> {
    if ships_in_part(kind, lang) {
        return Ok(());
    }
    match lookup(kind, lang) {
        // A declaration passes: each dispatcher's arm for it writes no file.
        // A kind that awaits its runtime passes too: each dispatcher's arm for
        // it refuses the document by name, which only the dispatcher can do,
        // since the document is not in hand here.
        EmitOutcome::Emit | EmitOutcome::Declaration | EmitOutcome::RuntimeMissing => Ok(()),
        EmitOutcome::TemplateMissing => Err(emit_missing(kind, lang)),
        EmitOutcome::McuClassOnNonMcuLanguage => {
            Err(GenerateError::CodegenMcuClassKindOnNonMcuLanguage {
                kind: kind.to_string(),
                language: language_wire_name(lang).to_string(),
            })
        }
    }
}

/// The refusal a dispatch site answers with for a backend that has no emitter
/// for `kind` at all: `codegen/generic-kind-backend-emit-missing`.
///
/// [`check`] builds it from the matrix. A dispatch `match` over `Language`
/// whose arm for a backend with no emitter yet has nothing to route to builds
/// it here instead, so the refusal is the diagnostic the matrix gives and not a
/// panic; the arm is replaced by the real route in the commit that makes
/// [`template_ships`] answer `true` for the pair.
pub fn emit_missing(kind: ForgeKind, lang: Language) -> GenerateError {
    GenerateError::CodegenGenericKindBackendEmitMissing {
        kind: kind.to_string(),
        language: language_wire_name(lang).to_string(),
    }
}

/// What an arm for Swift inside a renderer's helper answers.
///
/// Swift emits no kind whole yet ([`template_ships`] is `false` for every
/// kind). [`check`] refuses each kind it does not write at all at the dispatch
/// site, and a kind it writes in part ([`ships_in_part`]) is refused by name,
/// construct by construct, before its renderer reaches a helper for one it does
/// not lower. Those helpers are therefore never handed Swift, but each is a
/// `match` the compiler makes name the backend, so the arm exists and says why
/// it is not a route. A helper that is handed Swift is a dispatch site, or an
/// in-part refusal, that let a construct through, and the panic names it.
///
/// The arms are replaced by real ones as the Swift emitters land, one construct
/// at a time.
pub fn no_swift_emitter(site: &str) -> ! {
    unreachable!(
        "{site}: swift has no lowering here, and codegen_matrix::check or the kind's \
         in-part refusal names what reaches it before a renderer runs"
    )
}

/// SCE Protocol-Synthesis RFC §5.2 MCU section-attribute reject: when
/// `deploy.yaml`'s `platform.c11_section_attribute` is present but the
/// target codegen backend is not C11, surface
/// `mcu/section-attribute-on-non-mcu-target`. The section attribute
/// injects `__attribute__((section("...")))` which has no equivalent
/// emit on the non-MCU backends (cpp / rust / kotlin / go / python);
/// silently dropping it would let the directive vanish on a non-C11
/// compile, matching the §synth-5-I extern-sidecar non-MCU reject pattern.
///
/// Caller-supplied flag: the section attribute lives on `deploy.yaml`
/// not on `ForgeKind`, so this helper takes a boolean rather than a
/// kind. Co-located with `check` so the codegen-matrix module owns
/// every "this target rejects feature X" gate in one place.
///
/// `class` is the declared section name when the block carries one. It
/// is validated here rather than at deploy-parse time because this is
/// the gate the C11 emission path already runs through, and the name's
/// constraint comes from how the emitter spells it — see
/// [`GenerateError::McuSectionAttributeNameInvalid`].
pub fn check_c11_section_attribute(
    section_attribute_present: bool,
    class: Option<&str>,
    lang: Language,
) -> Result<(), GenerateError> {
    if !section_attribute_present {
        return Ok(());
    }
    if !matches!(lang, Language::C11) {
        return Err(GenerateError::McuSectionAttributeOnNonMcuTarget {
            backend: language_wire_name(lang).to_string(),
        });
    }
    if let Some(name) = class {
        if let Some(reason) = section_name_rejection(name) {
            return Err(GenerateError::McuSectionAttributeNameInvalid {
                name: name.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Why `name` cannot be emitted as a section name, or `None` when it
/// can. Named per-character so the author sees which one to remove
/// rather than a blanket "invalid".
fn section_name_rejection(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("the name is empty".to_string());
    }
    for c in name.chars() {
        let ok = c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '$' | '-');
        if !ok {
            return Some(match c {
                '"' => "it contains a double quote, which would close the \
                        string literal the name is emitted into"
                    .to_string(),
                '\\' => "it contains a backslash, which would start an escape \
                         sequence in the string literal the name is emitted into"
                    .to_string(),
                c if c.is_whitespace() => {
                    format!("it contains whitespace (U+{:04X})", c as u32)
                }
                c if c.is_control() => {
                    format!("it contains a control character (U+{:04X})", c as u32)
                }
                c => format!("it contains `{c}`"),
            });
        }
    }
    None
}

/// Stable wire-name for a `Language`, matching `Language::from_str`
/// accept-set so diagnostic `actual` values round-trip cleanly.
/// Wire-format name for a backend.
///
/// The single spelling table for the six backends: the codegen matrix's
/// own diagnostics, `lib.rs`'s `codegen/mcu-class-kind-on-non-mcu-language`
/// family, and the stdout manifest's per-language verdict all read it
/// here. A second table would be free to disagree — and did, until this
/// one absorbed it.
pub const fn language_wire_name(lang: Language) -> &'static str {
    match lang {
        Language::Rust => "rust",
        Language::Cpp => "cpp",
        Language::Kotlin => "kotlin",
        Language::Go => "go",
        Language::Python => "python",
        Language::C11 => "c11",
        Language::Swift => "swift",
    }
}

/// The strongest progress a target can give any `queue` document (SCE
/// Protocol-Synthesis RFC §synth-5-P, Backends), and why it gives no more when it
/// gives less than the selection table's strongest. The selection table judges a
/// document against the algorithm its storage and cardinality pick
/// (`queue/progress-unreachable`); this is the judgement against the platform,
/// which no choice of storage can lift:
///
/// - Python has no compare-and-swap primitive, so its queue is one ring under one
///   lock and gives `blocking`.
/// - A C11 target whose `platform.atomic_rmw_width` is 0 has no read-modify-write
///   atomic, so every row runs in an interrupt-masked critical section and gives
///   `blocking`.
///
/// Rust, C++, Kotlin and Go take nothing from the platform here, because none of
/// them lowers a row on the deploy's width: C11 alone has a critical-section form,
/// chosen when `platform.atomic_rmw_width` is 0. Their output checks the atomics a
/// row needs where the target is built or run (the RFC's Backends paragraph), so
/// a row they give is the row the selection table already judged. A Rust row its
/// target has no atomic for is refused at generation by
/// [`rust_runtime_row_atomics`] (`queue/storage-runtime-missing`), not weakened
/// here.
///
/// `atomic_rmw_width` is the deploy's `platform.atomic_rmw_width` in bits, `None`
/// when the deploy states none (or there is no deploy), and only C11 lowers on it.
pub const fn queue_progress_ceiling(
    lang: Language,
    atomic_rmw_width: Option<u32>,
) -> (QueueProgress, &'static str) {
    match lang {
        Language::Python => (
            QueueProgress::Blocking,
            "it has no compare-and-swap primitive",
        ),
        Language::C11 => match atomic_rmw_width {
            Some(0) => (
                QueueProgress::Blocking,
                "platform.atomic_rmw_width is 0, so every row runs in an interrupt-masked critical section",
            ),
            _ => (QueueProgress::WaitFree, ""),
        },
        // Swift's rows are built from `Synchronization`'s atomics, and the platforms that have
        // them have 64-bit read-modify-write ones (the runtime refuses to compile elsewhere), so
        // the deploy's width does not enter, as it does not for the backends below.
        Language::Rust | Language::Cpp | Language::Kotlin | Language::Go | Language::Swift => {
            (QueueProgress::WaitFree, "")
        }
    }
}

/// The strongest progress a target can give any `broadcast-log` document (ADR 0062
/// §4, Per backend). The selection table judges a document against the row its
/// producer cardinality picks (`broadcast-log/progress-unreachable`); this is the
/// judgement against the language, which no document can lift:
///
/// - Python keeps one ring under one lock, so its log gives `blocking`, the ceiling
///   [`queue_progress_ceiling`] gives it too.
/// - Every other backend's row is built from atomic loads and stores of one stamp
///   and one word, with no read-modify-write atomic, so a target with only those
///   (a C11 target whose `platform.atomic_rmw_width` is 0 included) gives
///   `wait-free`. A deploy's width does not enter, unlike the queue's.
///
/// Swift's row is the 64-bit one (`Atomic<UInt64>` loads and stores with fences, one
/// exchange to take the publisher), which gives `wait-free` on a target that has 64-bit
/// atomics; a deploy whose target has none selects the narrow row Swift does not have,
/// and is refused for that by the renderer, not by this ceiling.
pub const fn broadcast_log_progress_ceiling(lang: Language) -> (QueueProgress, &'static str) {
    match lang {
        Language::Python => (
            QueueProgress::Blocking,
            "its log is one ring under one lock",
        ),
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::C11
        | Language::Swift => (QueueProgress::WaitFree, ""),
    }
}

/// The read-modify-write atomic a row of the Rust forge runtime needs, as the
/// widest `platform.atomic_rmw_width` the deploy can state that has it, and what the
/// row does with it. The Rust runtime has no critical-section form of any row (C11 has
/// one, for a single core), so a row it cannot build for a target is refused when the
/// deploy states the target, and not left to be found as a module that is not there:
///
/// - the Lamport ring loads and stores, and is on every target;
/// - the Vyukov list swaps the tail of a `u32` link, and the linked Lamport rings
///   compare-and-swap the flag that hands out each of their two handles, which a target
///   whose atomics are loads and stores alone (ARMv6-M, width 0) has neither of;
/// - SCQ and LSCQ keep 64-bit entries, which a 32-bit target does not have.
///
/// A deploy that states no width says nothing about the target, and the generated Rust
/// carries a `compile_error!` for each of these where the target lacks the atomic.
pub const fn rust_runtime_row_atomics(algorithm: QueueAlgorithm) -> (u32, &'static str) {
    match algorithm {
        QueueAlgorithm::LamportRing => (0, ""),
        QueueAlgorithm::VyukovMpsc | QueueAlgorithm::VyukovListWithConsumerFlag => (
            32,
            "the list swaps the tail of its 32-bit links, and a target whose atomics are loads and stores alone has no swap",
        ),
        QueueAlgorithm::LinkedLamportRings => (
            32,
            "the rings' two handles are each taken once by a compare-and-swap of a flag, which a target whose atomics are loads and stores alone does not have",
        ),
        QueueAlgorithm::Scq | QueueAlgorithm::Lscq => (
            64,
            "the ring's entries are 64-bit atomics, which a target whose widest read-modify-write atomic is smaller does not have",
        ),
        // The sequential ring makes no atomic access, and the locked ring's
        // lock is `std`'s mutex or the `critical-section` crate's section,
        // neither of which this row asks the target for (ADR 0157 D3).
        QueueAlgorithm::SequentialRing | QueueAlgorithm::LockedRing => (0, ""),
    }
}

/// Whether a language's forge runtime has the two rings ADR 0157 D3 adds, the
/// sequential ring and the locked ring, with the full policies, the close, the
/// loss count, the drain and the lent storage they carry. They landed language
/// by language (ADR 0157, Order of work), and every runtime has them now; the
/// match names each language, so one added later answers for itself, and a
/// language without them refuses a queue that selects one by name
/// (`queue/storage-runtime-missing`).
pub const fn queue_ring_rows_in_runtime(lang: Language) -> bool {
    match lang {
        Language::Rust
        | Language::C11
        | Language::Cpp
        | Language::Go
        | Language::Kotlin
        | Language::Python
        | Language::Swift => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Rust runtime's rows against the widths a deploy can state: every row but the Lamport
    /// ring needs a read-modify-write atomic, and the ring-based rows need 64 bits.
    #[test]
    fn the_rust_runtime_says_what_atomic_each_row_needs() {
        for width in [0u32, 32, 64] {
            let ring = rust_runtime_row_atomics(QueueAlgorithm::LamportRing);
            assert_eq!(ring.0, 0, "the Lamport ring loads and stores");
            assert!(width >= ring.0, "{width}");
        }
        for algorithm in [
            QueueAlgorithm::VyukovMpsc,
            QueueAlgorithm::VyukovListWithConsumerFlag,
            QueueAlgorithm::LinkedLamportRings,
        ] {
            let (needs, why) = rust_runtime_row_atomics(algorithm);
            assert_eq!(needs, 32, "{algorithm:?}");
            assert!(!why.is_empty(), "{algorithm:?}");
        }
        for algorithm in [QueueAlgorithm::Scq, QueueAlgorithm::Lscq] {
            let (needs, why) = rust_runtime_row_atomics(algorithm);
            assert_eq!(needs, 64, "{algorithm:?}");
            assert!(!why.is_empty(), "{algorithm:?}");
        }
    }

    /// All 11 baseline kinds are written by every backend that writes any of
    /// them (all six at `758aea3f`), each in whole ([`template_ships`]) or, on
    /// a backend on its way there, in part ([`ships_in_part`]), which refuses
    /// by name what it does not lower yet. A backend writes the baseline or
    /// none of it: one that had no emitter at all for some kinds and had one
    /// for others would be a half-shipped backend, and is the shape this
    /// refuses. A backend that writes every baseline kind in whole writes none
    /// in part, and Swift, which writes a codec in whole and the rest in part,
    /// is the backend on its way.
    #[test]
    fn baseline_kinds_emit_on_all_backends() {
        // `Language::ALL` rather than a local restatement: a new backend
        // joins this coverage claim automatically.
        const ALL_LANGS: &[Language] = Language::ALL;
        const BASELINE_KINDS: &[ForgeKind] = &[
            ForgeKind::Statechart,
            ForgeKind::Transform,
            ForgeKind::Lookup,
            ForgeKind::Condition,
            ForgeKind::Codec,
            ForgeKind::Procedure,
            ForgeKind::Validator,
            ForgeKind::Filter,
            ForgeKind::Interpolation,
            ForgeKind::Timer,
            ForgeKind::Observer,
        ];
        for &k in BASELINE_KINDS {
            assert_eq!(kind_class(k), KindClass::Generic, "kind {k:?} class");
        }
        let mut whole = 0usize;
        for &l in ALL_LANGS {
            let emits: Vec<bool> = BASELINE_KINDS
                .iter()
                .map(|&k| lookup(k, l) == EmitOutcome::Emit)
                .collect();
            let writes: Vec<bool> = BASELINE_KINDS
                .iter()
                .zip(&emits)
                .map(|(&k, &emitted)| emitted || ships_in_part(k, l))
                .collect();
            assert!(
                writes.iter().all(|w| *w) || writes.iter().all(|w| !*w),
                "{l:?} writes only some of the baseline kinds: {writes:?}"
            );
            for (&k, &written) in BASELINE_KINDS.iter().zip(&writes) {
                // A kind the backend writes in part is refused by its renderer,
                // construct by construct, and not by the matrix.
                if written {
                    assert!(check(k, l).is_ok(), "check({k:?}, {l:?})");
                } else {
                    assert!(check(k, l).is_err(), "check({k:?}, {l:?}) admitted");
                }
                assert!(
                    !(emits.iter().all(|e| *e) && ships_in_part(k, l)),
                    "{l:?} writes every baseline kind whole and {k:?} in part"
                );
            }
            whole += usize::from(emits.iter().all(|e| *e));
        }
        assert!(whole > 0, "no backend emits the baseline");
        assert_eq!(
            lookup(ForgeKind::Codec, Language::Swift),
            EmitOutcome::Emit,
            "Swift writes a codec whole"
        );
        assert!(!ships_in_part(ForgeKind::Codec, Language::Swift));
    }

    /// RFC §synth-5-A §synth-5-J-4 matrix closure: Algorithm ships on every
    /// backend that emits a machine, after the post-A6 Go / Kotlin / Python
    /// follow-up trio. No such backend remains gated by
    /// `codegen/generic-kind-backend-emit-missing`.
    #[test]
    fn algorithm_kind_ships_on_all_backends() {
        assert_eq!(kind_class(ForgeKind::Algorithm), KindClass::Generic);
        for lang in emitting(ForgeKind::Statechart) {
            assert_eq!(
                lookup(ForgeKind::Algorithm, lang),
                EmitOutcome::Emit,
                "({:?}, {:?}) should emit",
                ForgeKind::Algorithm,
                lang,
            );
            assert!(
                check(ForgeKind::Algorithm, lang).is_ok(),
                "check({:?}, {:?}) should succeed",
                ForgeKind::Algorithm,
                lang,
            );
        }
    }

    /// ADR 0062: a broadcast log is emitted by the backends of
    /// [`BROADCAST_LOG_BACKENDS`], whose template has landed, and written in part
    /// by the backends [`ships_in_part`] names (Swift); every other language would
    /// still await its runtime. The per-language answer of `awaits_runtime` and the
    /// matrix's `template_ships` are never both true for one pair, a pair that ships
    /// or ships in part is never the missing-runtime one, and a pair that ships in
    /// part is not one that ships whole.
    #[test]
    fn a_broadcast_log_is_emitted_by_the_registered_backends_alone() {
        assert!(
            !BROADCAST_LOG_BACKENDS.is_empty(),
            "a registry with no backend holds nothing"
        );
        for &lang in Language::ALL {
            let landed = BROADCAST_LOG_BACKENDS.contains(&lang);
            let in_part = ships_in_part(ForgeKind::BroadcastLog, lang);
            assert!(!(landed && in_part), "{lang:?} ships whole and in part");
            assert_eq!(
                lookup(ForgeKind::BroadcastLog, lang),
                if landed {
                    EmitOutcome::Emit
                } else if in_part {
                    EmitOutcome::TemplateMissing
                } else {
                    EmitOutcome::RuntimeMissing
                },
                "{lang:?}"
            );
            assert_eq!(
                template_ships(ForgeKind::BroadcastLog, lang),
                landed,
                "{lang:?}"
            );
            assert_eq!(
                awaits_runtime(ForgeKind::BroadcastLog, lang),
                !landed && !in_part,
                "{lang:?}"
            );
            assert!(check(ForgeKind::BroadcastLog, lang).is_ok(), "{lang:?}");
        }
        assert_eq!(
            Language::ALL
                .iter()
                .copied()
                .filter(|lang| ships_in_part(ForgeKind::BroadcastLog, *lang))
                .collect::<Vec<_>>(),
            [Language::Swift],
            "Swift writes the log in part, for the elements its codec lowers"
        );
        // `emitting` answers in the order of `Language::ALL`, whatever order the
        // registry is written in.
        assert_eq!(
            emitting(ForgeKind::BroadcastLog).collect::<Vec<_>>(),
            Language::ALL
                .iter()
                .copied()
                .filter(|lang| BROADCAST_LOG_BACKENDS.contains(lang))
                .collect::<Vec<_>>()
        );
    }

    /// The registry holds a backend once, and holds only backends there are.
    #[test]
    fn the_broadcast_log_registry_lists_each_backend_once() {
        for &lang in BROADCAST_LOG_BACKENDS {
            let times = BROADCAST_LOG_BACKENDS
                .iter()
                .filter(|l| **l == lang)
                .count();
            assert_eq!(times, 1, "{lang:?}");
            assert!(Language::ALL.contains(&lang), "{lang:?}");
        }
    }

    /// No kind but the broadcast log, the union and the kinds of the test
    /// profile awaits a runtime, and no pair that ships a template awaits one.
    #[test]
    fn only_a_pair_with_no_template_awaits_its_runtime() {
        for name in ForgeKind::ALL_ATTR_NAMES {
            let kind = ForgeKind::from_attr(name).expect("every attribute name parses");
            for &lang in Language::ALL {
                if awaits_runtime(kind, lang) {
                    assert!(
                        matches!(
                            kind,
                            ForgeKind::BroadcastLog
                                | ForgeKind::Union
                                | ForgeKind::View
                                | ForgeKind::Inductive
                                | ForgeKind::Seam
                                | ForgeKind::TensorGraph
                                | ForgeKind::MessageCatalog
                        ) || kind.is_test_profile(),
                        "{kind:?} on {lang:?}"
                    );
                    assert!(!template_ships(kind, lang), "{kind:?} on {lang:?}");
                }
            }
        }
    }

    /// docs/SCE_TEST_PROFILE.md §11.9, §12.6: every backend generates every
    /// kind of the test profile, Swift the last to land the tables of a test,
    /// so no pair of a backend and a kind of the profile awaits the profile's
    /// runtime, and each lists every backend in [`Language::ALL`]'s order.
    #[test]
    fn every_backend_emits_every_kind_of_the_test_profile() {
        assert_eq!(ForgeKind::TEST_PROFILE.len(), 6);
        assert_eq!(TEST_TEMPLATE_BACKENDS, Language::ALL);
        assert_eq!(TEST_COMPONENT_BACKENDS, Language::ALL);
        assert_eq!(TEST_SUITE_BACKENDS, Language::ALL);
        for &kind in ForgeKind::TEST_PROFILE {
            assert!(kind.is_test_profile(), "{kind:?}");
            assert_eq!(kind_class(kind), KindClass::Generic, "{kind:?}");
            for &lang in Language::ALL {
                assert_eq!(
                    lookup(kind, lang),
                    EmitOutcome::Emit,
                    "{kind:?} on {lang:?}"
                );
                assert!(!awaits_runtime(kind, lang), "{kind:?} on {lang:?}");
                assert!(check(kind, lang).is_ok(), "{kind:?} on {lang:?}");
            }
            let emitted: Vec<Language> = emitting(kind).collect();
            assert_eq!(emitted, Language::ALL, "{kind:?}");
        }
        for list in [
            TEST_TEMPLATE_BACKENDS,
            TEST_COMPONENT_BACKENDS,
            TEST_SUITE_BACKENDS,
        ] {
            for &lang in list {
                let times = list.iter().filter(|l| **l == lang).count();
                assert_eq!(times, 1, "{lang:?}");
            }
        }
    }

    /// docs/adr/0092, landing order: a backend of [`UNION_BACKENDS`] emits a
    /// union, and every other awaits it, letting it through the matrix to the
    /// dispatch that refuses the document by name. Every backend of
    /// [`Language::ALL`] emits one, in its order.
    #[test]
    fn a_union_is_emitted_by_its_backends_and_awaited_by_the_rest() {
        for &lang in Language::ALL {
            let want = if UNION_BACKENDS.contains(&lang) {
                EmitOutcome::Emit
            } else {
                EmitOutcome::RuntimeMissing
            };
            assert_eq!(lookup(ForgeKind::Union, lang), want, "{lang:?}");
            assert!(check(ForgeKind::Union, lang).is_ok(), "{lang:?}");
        }
        assert_eq!(
            emitting(ForgeKind::Union).collect::<Vec<_>>(),
            Language::ALL
        );
        for &lang in UNION_BACKENDS {
            let times = UNION_BACKENDS.iter().filter(|l| **l == lang).count();
            assert_eq!(times, 1, "{lang:?}");
        }
    }

    /// docs/adr/0092, section 7, last paragraph: a backend's test profile
    /// matches a union only where the backend generates the union's unit the
    /// template names, and names it once. Every backend that generates a
    /// template matches a union in one, so the test profile is whole on each.
    #[test]
    fn a_test_profile_matches_a_union_only_where_its_unit_is_generated() {
        for &lang in TEST_PROFILE_UNION_BACKENDS {
            assert!(UNION_BACKENDS.contains(&lang), "{lang:?}");
            let times = TEST_PROFILE_UNION_BACKENDS
                .iter()
                .filter(|l| **l == lang)
                .count();
            assert_eq!(times, 1, "{lang:?}");
        }
        for lang in TEST_TEMPLATE_BACKENDS {
            assert!(TEST_PROFILE_UNION_BACKENDS.contains(lang), "{lang:?}");
        }
    }

    /// docs/adr/0092, Landing order step 5: a backend lowers an algorithm over a
    /// union only where it generates the union's unit the algorithm names, and
    /// names it once. Every backend of [`Language::ALL`] lowers one; the list
    /// keeps the order each landed in.
    #[test]
    fn an_algorithm_over_a_union_is_lowered_where_its_unit_is_generated() {
        for &lang in ALGORITHM_UNION_BACKENDS {
            assert!(UNION_BACKENDS.contains(&lang), "{lang:?}");
            let times = ALGORITHM_UNION_BACKENDS
                .iter()
                .filter(|l| **l == lang)
                .count();
            assert_eq!(times, 1, "{lang:?}");
        }
        // Every backend lowers one: a backend added to `Language` is held here
        // until it joins the list or is excepted beside this loop with why.
        for &lang in Language::ALL {
            assert!(
                ALGORITHM_UNION_BACKENDS.contains(&lang),
                "{lang:?} lowers no algorithm over a union"
            );
        }
        assert_eq!(ALGORITHM_UNION_BACKENDS.len(), Language::ALL.len());
    }

    /// A sweep over every backend asks the ones that emit something and write
    /// nothing in part: a backend that writes a kind whole and another in part
    /// ([`ships_in_part`]) is asked by name alone.
    #[test]
    fn a_sweep_asks_no_backend_that_writes_a_kind_in_part() {
        for &lang in Language::ALL {
            let in_part = ForgeKind::ALL_ATTR_NAMES
                .iter()
                .filter_map(|name| ForgeKind::from_attr(name))
                .any(|kind| ships_in_part(kind, lang));
            assert_eq!(sweeps(lang), emits_anything(lang) && !in_part, "{lang:?}");
            // Whatever a sweep leaves out, a named backend is still asked.
            if emits_anything(lang) || in_part {
                assert!(writes_something(lang), "{lang:?}");
            }
        }
        assert!(emits_anything(Language::Swift) && !sweeps(Language::Swift));
        assert_eq!(
            Language::ALL
                .iter()
                .copied()
                .filter(|lang| sweeps(*lang))
                .collect::<Vec<_>>(),
            emitting(ForgeKind::Statechart).collect::<Vec<_>>()
        );
    }

    /// docs/adr/0151, D11: a view is read and checked on every backend and
    /// lowered by Rust alone, so Rust emits it and every other backend lets it
    /// through the matrix to the dispatch that refuses it by name.
    #[test]
    fn a_view_is_lowered_by_rust_alone_and_refused_by_name_elsewhere() {
        assert_eq!(kind_class(ForgeKind::View), KindClass::Generic);
        for &lang in Language::ALL {
            let landed = VIEW_BACKENDS.contains(&lang);
            assert_eq!(
                lookup(ForgeKind::View, lang),
                if landed {
                    EmitOutcome::Emit
                } else {
                    EmitOutcome::RuntimeMissing
                },
                "{lang:?}"
            );
            assert!(check(ForgeKind::View, lang).is_ok(), "{lang:?}");
            assert!(!ships_in_part(ForgeKind::View, lang), "{lang:?}");
        }
        assert_eq!(
            VIEW_BACKENDS,
            &[Language::Rust],
            "a view is lowered by the Rust lane alone (docs/adr/0151, D11)"
        );
    }

    /// docs/adr/0164, D13: an inductive document is read and checked on every
    /// backend and lowered by none until its lanes land, so every backend lets
    /// it through the matrix to the dispatch that refuses it by name, and none
    /// emits it; the lanes that join are Rust and C11 alone.
    #[test]
    fn an_inductive_document_is_refused_by_name_on_every_backend_until_its_lanes_land() {
        assert_eq!(kind_class(ForgeKind::Inductive), KindClass::Generic);
        for &lang in Language::ALL {
            let landed = INDUCTIVE_BACKENDS.contains(&lang);
            assert_eq!(
                lookup(ForgeKind::Inductive, lang),
                if landed {
                    EmitOutcome::Emit
                } else {
                    EmitOutcome::RuntimeMissing
                },
                "{lang:?}"
            );
            assert!(check(ForgeKind::Inductive, lang).is_ok(), "{lang:?}");
            assert!(!ships_in_part(ForgeKind::Inductive, lang), "{lang:?}");
        }
        assert!(
            INDUCTIVE_BACKENDS
                .iter()
                .all(|lang| matches!(lang, Language::Rust | Language::C11)),
            "an inductive document is lowered by the Rust and C11 lanes alone \
             (docs/adr/0164, D13)"
        );
    }

    /// docs/adr/0170, D2: a seam is read and checked on every backend and
    /// generated by the lanes of [`SEAM_BACKENDS`] alone, Rust and C11; every
    /// other backend lets it through the matrix to the dispatch that refuses
    /// it by name.
    #[test]
    fn a_seam_is_generated_by_its_lanes_and_refused_by_name_elsewhere() {
        assert_eq!(kind_class(ForgeKind::Seam), KindClass::Generic);
        for &lang in Language::ALL {
            let landed = SEAM_BACKENDS.contains(&lang);
            assert_eq!(
                lookup(ForgeKind::Seam, lang),
                if landed {
                    EmitOutcome::Emit
                } else {
                    EmitOutcome::RuntimeMissing
                },
                "{lang:?}"
            );
            assert!(check(ForgeKind::Seam, lang).is_ok(), "{lang:?}");
            assert!(!ships_in_part(ForgeKind::Seam, lang), "{lang:?}");
        }
        assert!(
            SEAM_BACKENDS
                .iter()
                .all(|lang| matches!(lang, Language::Rust | Language::C11)),
            "a seam's interface is generated by the Rust and C11 lanes alone \
             (docs/adr/0170, D2)"
        );
    }

    /// docs/adr/0158, D5 and D8: a message catalog is read and checked on every
    /// backend and generated by the Rust lane alone, so every other backend lets
    /// it through the matrix to the dispatch that refuses it by name.
    #[test]
    fn a_message_catalog_is_generated_by_the_rust_lane_alone() {
        assert_eq!(kind_class(ForgeKind::MessageCatalog), KindClass::Generic);
        for &lang in Language::ALL {
            assert_eq!(
                lookup(ForgeKind::MessageCatalog, lang),
                match lang {
                    Language::Rust => EmitOutcome::Emit,
                    Language::Cpp
                    | Language::Kotlin
                    | Language::Go
                    | Language::Python
                    | Language::C11
                    | Language::Swift => EmitOutcome::RuntimeMissing,
                },
                "{lang:?}"
            );
            assert!(check(ForgeKind::MessageCatalog, lang).is_ok(), "{lang:?}");
            assert!(!ships_in_part(ForgeKind::MessageCatalog, lang), "{lang:?}");
        }
    }

    /// docs/adr/0177, D9: a tensor graph is read and checked on every backend
    /// and lowered by the lanes of [`TENSOR_GRAPH_BACKENDS`], Rust first, and
    /// every backend has its lane.
    #[test]
    fn every_backend_lowers_a_tensor_graph() {
        assert_eq!(kind_class(ForgeKind::TensorGraph), KindClass::Generic);
        for &lang in Language::ALL {
            assert!(TENSOR_GRAPH_BACKENDS.contains(&lang), "{lang:?}");
            assert_eq!(
                lookup(ForgeKind::TensorGraph, lang),
                EmitOutcome::Emit,
                "{lang:?}"
            );
            assert!(check(ForgeKind::TensorGraph, lang).is_ok(), "{lang:?}");
            assert!(!ships_in_part(ForgeKind::TensorGraph, lang), "{lang:?}");
        }
        assert_eq!(
            TENSOR_GRAPH_BACKENDS.first(),
            Some(&Language::Rust),
            "a tensor graph is lowered by the Rust lane first (docs/adr/0177, D9)"
        );
        for (at, lang) in TENSOR_GRAPH_BACKENDS.iter().enumerate() {
            assert!(
                !TENSOR_GRAPH_BACKENDS[..at].contains(lang),
                "{lang:?} is listed once"
            );
        }
    }

    #[test]
    fn language_wire_names_match_from_str_accept_set() {
        use std::str::FromStr;
        let cases = [
            (Language::Rust, "rust"),
            (Language::Cpp, "cpp"),
            (Language::Kotlin, "kotlin"),
            (Language::Go, "go"),
            (Language::Python, "python"),
            (Language::C11, "c11"),
            (Language::Swift, "swift"),
        ];
        for (lang, name) in cases {
            assert_eq!(language_wire_name(lang), name);
            assert_eq!(Language::from_str(name).unwrap(), lang);
        }
    }
}
