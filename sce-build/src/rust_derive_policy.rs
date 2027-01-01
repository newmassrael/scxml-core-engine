// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! Single source of truth for `#[derive(...)]` attributes on every
//! Rust type the codegen emits.
//!
//! Two engines emit Rust with derive attributes: the statechart
//! codegen (`generator`, `tools/codegen/templates/rust/*.rs.jinja2`)
//! and the forge codegen (`forge::generator`,
//! `tools/codegen/templates/forge/rust/*.rs.jinja2`). Before this
//! module, each template hardcoded its own derive list inline.
//! Cross-cutting policy changes (adding `Debug` everywhere, adding
//! `#[non_exhaustive]`, gating on a new cargo feature) had to be
//! applied in N places, with no compile-time check that N stayed in
//! sync. Drift was silent: a missed template still rendered and
//! compiled. This module lives at the crate root (not under `forge/`)
//! so neither engine reaches into the other's namespace for the
//! shared policy.
//!
//! The categories here cover every contract-bearing type the Rust
//! templates emit — types whose derive set is a cross-boundary
//! concern: wire-typed payloads (codec borrowed + owned, event
//! schema), repr-tagged / cross-language enums (forge enum, lookup,
//! observer, buffer-pool slot-state, bounded-collection handle), the
//! link-bus envelope, the validator result, and the consumer-injectable
//! statechart / procedure lifecycle enums. Each render function injects
//! [`RustDeriveCategory::derives_attr`] for its category into the jinja context under a
//! category-named key (e.g. `codec_struct_derives_attr`,
//! `state_derives_attr`), and the template renders the result verbatim
//! — templates carry no policy of their own.
//!
//! Deliberately NOT centralized: types whose derive set is a local
//! concern with no cross-boundary contract — the `History` enum in
//! `state_machine.rs.jinja2`, which only the runtime's Appendix D entry
//! procedures read (a host never holds one), and the zero-sized `Slot<S>`
//! phantom-marker structs and the private `SlotIndex` enum (one variant
//! per slot, read by nothing outside the pool) in `buffer_pool.rs.jinja2`.
//! Centralizing their derives into a global policy would trade locality
//! for uniformity with no drift-contract to protect. Their derives stay
//! inline by design.
//!
//! Callers may APPEND extra derives to a category without changing the
//! SSOT default via [`render_derives_attr`] (defaults + caller extras,
//! deduped). This is how a downstream consumer opts a generated enum
//! into `serde` or its own `#[derive(...)]` proc-macro without SCE
//! taking on the dependency: the extra paths are passed through
//! verbatim and resolve in the consuming crate at its compile time.
//!
//! Adding a new emitted struct/enum:
//!   1. Add a [`RustDeriveCategory`] variant with the textbook derive
//!      list for that shape (mirror existing wire-typed payload policy
//!      when the shape is plain data).
//!   2. Inject `<key>_derives_attr` into the matching render function's
//!      jinja context (Rust language arm only).
//!   3. Replace the template's hardcoded `#[derive(...)]` line with
//!      `{{ <key>_derives_attr }}`.
//!   4. Extend `sce-build/tests/rust_derive_ssot.rs` to lock the new
//!      category.

/// Category of forge-emitted Rust struct or enum, partitioned by wire
/// role rather than by template file (one template may emit multiple
/// categories, e.g. `codec.rs.jinja2` emits both [`Self::CodecStruct`]
/// and [`Self::CodecVariantEnum`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RustDeriveCategory {
    /// `codec.rs.jinja2` — `pub struct {{ struct_name }}`. Wire-typed
    /// payload over `SceCursor` / `SceSink`. The `Default` derive is
    /// handled separately per-instance (gated on `has_flag_default`
    /// per the variant-default-uniformity rollup), so this slot
    /// carries the category-uniform derives only.
    CodecStruct,
    /// `codec.rs.jinja2` — `pub enum {{ struct_name }}Variant`.
    /// Discriminated union over variant-arm bodies. The body field
    /// of [`Self::CodecStruct`] holds this enum, so its derive set
    /// must be the transitive prefix of CodecStruct's derives.
    CodecVariantEnum,
    /// `codec.rs.jinja2` — `pub struct {{ struct_name }}UnknownTag`, the tag
    /// a default arm holds (docs/adr/0065 §6 R3). Every variant enum holds
    /// one, so its derives include theirs; a tag is a plain number, so `Copy`,
    /// `Eq` and `Hash` besides.
    CodecUnknownTag,
    /// `event_schema.rs.jinja2` — `pub struct {{ payload_struct_name }}`.
    /// §scxml-5.10 event payload, equivalent wire-typed role.
    EventSchemaPayload,
    /// `event_schema.rs.jinja2` — the same payload when every field is a
    /// fixed-width number, a `bool` or an enum: plain data, so `Copy`
    /// besides. That is the schema an algorithm takes as a record
    /// (SCE_FORGE.md §4.12), and a list of records needs it — the owned
    /// list and a foreach item copy an element out, as they do a scalar. A
    /// payload holding a `String` or bytes cannot be `Copy`, which is why
    /// this is a category of its own rather than a change to
    /// [`Self::EventSchemaPayload`].
    EventSchemaPlainPayload,
    /// Repr-tagged C-like forge enum (no payload arms), so `Copy` +
    /// `Eq` are natural. One policy for one shape: covers every forge
    /// repr-tagged enum — `enum.rs.jinja2`'s `pub enum {{ enum_name }}`,
    /// `lookup.rs.jinja2`'s string-output enum, `observer.rs.jinja2`'s
    /// `ForgeDomainTag`, and `buffer_pool.rs.jinja2`'s `SlotState`.
    ForgeEnum,
    /// `enum.rs.jinja2`'s closed set — a `sce:kind="enum"` document whose
    /// variants are the only values. [`Self::ForgeEnum`] plus `Default`,
    /// marked `#[default]` on the variant the document declares first: a
    /// holder is default-constructed only to be filled by a decode, and a
    /// closed set may only hold a value it declares. Derived rather than
    /// written out because a hand-written `impl Default` returning a unit
    /// variant is exactly what `clippy::derivable_impls` refuses. The OPEN
    /// set stays on [`Self::ForgeEnum`] with its impl: its type carries the
    /// raw value, and a derived default would be the carrier's zero, which
    /// that set may not declare.
    ForgeDeclaredEnum,
    /// `bounded_collection.rs.jinja2` — `pub struct {{ pascal }}OverflowError`.
    /// Zero-sized unit error returned by `insert()`.
    BoundedCollectionOverflowError,
    /// `link_bus.rs.jinja2` — `pub enum LinkBusEvent`. Outbound
    /// envelope enum carrying `Vec<u8>` per declared `<sce:link>`.
    LinkBusEvent,
    /// `session_runtime.rs.jinja2` — `pub enum SessionDrive` and
    /// `pub struct SessionRuntime`. How a `tokio` host configures the
    /// machine's session runtime, read by the host from a generated const.
    /// Plain data a host copies out of the const and compares, so `Copy` and
    /// `Eq` besides.
    SessionRuntime,
    /// `queryables.rs.jinja2` — `pub enum Leg`, `pub struct LegSet` and the
    /// `pub struct {{ Leg }}Doc…` types a host fills in to have a reply
    /// written. Plain data made of copyable fields (integers, `bool`, `&str`,
    /// slices, `Option` and other documents), so it is `Copy` and `Eq`
    /// besides.
    QueryableData,
    /// `rust/state_machine.rs.jinja2` — `pub enum {{ machine_name }}State`.
    /// Statechart lifecycle enum: `#[repr(u8)]` while its variants number at
    /// most 256 and `#[repr(u16)]` past that (docs/adr/0130), declared in
    /// document order with explicit discriminants, each the number the
    /// runtime's tables know the state by (docs/adr/0064). Used as a
    /// `HashMap` key across the generated transition tables, so `Hash`
    /// is carried in addition to the Copy-trivial set. Distinct from
    /// [`Self::ProcedureState`] precisely because of that `Hash` — the
    /// two must not be collapsed.
    ///
    /// Also carries `Default`: a generated statechart's `Default` IS its
    /// initial state (`<scxml initial="...">`), which the template marks
    /// with `#[default]` on the initial variant. This is a structural,
    /// consumer-agnostic fact — the idiomatic Rust default for any
    /// statechart — and the one derive that distinguishes this category
    /// from [`Self::StatechartEvent`] (an event enum has no "default
    /// event"; its `Null` sentinel is not a meaningful `Default`).
    StatechartState,
    /// `rust/state_machine.rs.jinja2` — `pub enum {{ machine_name }}Event`.
    /// Statechart trigger enum. Same smallest repr, `Hash`-keyed shape as
    /// [`Self::StatechartState`], numbered in the order of the policy's
    /// `EVENTS` with the `Null` sentinel last, but WITHOUT `Default` — there is no
    /// default event (the `Null` eventless sentinel is a dispatch marker,
    /// not a sensible `Default::default()`), and a name-parsing consumer
    /// rejects unknown / non-external names rather than defaulting.
    StatechartEvent,
    /// `forge/rust/procedure.rs.jinja2` — `pub enum State`. Forge
    /// procedure lifecycle enum. Repr-tagged C-like enum (explicit
    /// `= index` discriminants, no payload arms). Carries no `Hash`
    /// today — procedures do not key maps on state — so it stays
    /// separate from [`Self::StatechartState`].
    ProcedureState,
    /// `forge/rust/procedure.rs.jinja2` — `pub enum Event`. Forge
    /// procedure trigger enum. Same shape as [`Self::ProcedureState`].
    ProcedureEvent,
    /// `validator.rs.jinja2` — `pub struct ValidationResult`. Forge
    /// validator's pub-API result (SCE_FORGE.md §7). Not wire-typed
    /// and not `Copy` (owns a `String reason`), so `Debug` alone is
    /// the natural set; a consumer that needs more derives it locally.
    ValidatorResult,
    /// `transform.rs.jinja2` — the holder a transform reading `previous()`
    /// keeps its cells in between activations (named by
    /// `forge_transform_holder_symbols`). `Clone` lets a host snapshot it,
    /// `PartialEq` lets a test compare two; not `Copy`, because a string
    /// cell owns its `String`.
    TransformHolder,
    /// `transform.rs.jinja2` — the record of every output of one
    /// activation, returned by the holder's `update`. The same set as the
    /// holder, for the same reasons.
    TransformOutputs,
    /// `union.rs.jinja2` — `pub enum {{ union_type }}`, a union document's sum
    /// (docs/adr/0092, section 7, the Rust row): one variant per case, each
    /// holding its case's record, an event-schema payload. The wire-typed
    /// payload trio, the set a payload it holds derives at least, so the sum
    /// is compared and cloned case by case; not `Copy`, since a case's record
    /// may own a buffer.
    UnionSum,
    /// `seam.rs.jinja2` — `pub struct <Seam>State`, the abstract state of a
    /// seam (docs/adr/0170, D1 and D2): what its contracts read of an
    /// implementation's state, and what `<Seam>Abstraction::abstract_state`
    /// answers. A proof compares the state an operation leaves with the one
    /// its postcondition admits (D3), so it is compared exactly (`Eq`) and
    /// cloned; not `Copy`, since a `bytes[N]` field holds its buffer.
    SeamAbstractState,
    /// `view.rs.jinja2` — `pub struct <View>Value`, the value of a view
    /// (docs/adr/0151, D2): its first rows, each an event-schema payload, and
    /// the count of all of them. The wire-typed payload trio, the set the rows
    /// it holds derive, so a value is compared and cloned as they are; not
    /// `Copy`, since its list holds a buffer.
    ViewValue,
    /// `view.rs.jinja2` — `pub struct <View>`, the circuit that maintains a
    /// view (docs/adr/0151, D4). `Clone` lets a host keep a circuit beside the
    /// one it drives; not `PartialEq`, since two circuits of one value may hold
    /// their state apart (a cut's rows past the bound, a group's values in
    /// another order of change), and a value is what is compared.
    ViewCircuit,
    /// `tensor_graph.rs.jinja2` — `pub struct <Graph>Outputs`, the outputs of
    /// the function a tensor graph is (docs/adr/0177, D9): one array of exact
    /// integers per graph output, so compared and hashed exactly, and copied as
    /// its arrays are.
    TensorGraphOutputs,
    /// `languages.rs.jinja2` — `pub enum Language`, the languages a deployment
    /// supports (docs/adr/0158, D5). An application holds the one it shows and
    /// keys what it keeps of each by it, so `Copy`, `Eq` and `Hash`; no
    /// `Default`, since the one shown where no preference reaches another is
    /// `Languages::DEFAULT`, which a lookup answers.
    SupportedLanguage,
}

impl RustDeriveCategory {
    /// SSOT trait list for this category. The returned slice contains
    /// the verbatim derive arguments — callers wrap with
    /// `#[derive(...)]` via [`Self::derives_attr`] for jinja injection.
    ///
    /// The wire-typed payload trio (`Debug`, `Clone`, `PartialEq`) is
    /// shared by [`Self::CodecStruct`], [`Self::CodecVariantEnum`],
    /// and [`Self::EventSchemaPayload`]: locked at this single site so
    /// the three stay byte-equivalent. [`Self::CodecStruct`] is
    /// load-bearing for downstream consumers that wrap codec types in
    /// their own `#[derive(Debug)]` enums; a
    /// missing `Debug` here forces every such wrap site to write a
    /// manual `core::fmt::Debug` impl that recurses opaquely.
    pub fn derives(self) -> &'static [&'static str] {
        match self {
            Self::CodecStruct => &["Debug", "Clone", "PartialEq"],
            Self::CodecVariantEnum => &["Debug", "Clone", "PartialEq"],
            Self::CodecUnknownTag => &["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"],
            Self::EventSchemaPayload => &["Debug", "Clone", "PartialEq"],
            Self::EventSchemaPlainPayload => &["Debug", "Clone", "Copy", "PartialEq"],
            Self::ForgeEnum => &["Debug", "Clone", "Copy", "PartialEq", "Eq"],
            Self::ForgeDeclaredEnum => &["Debug", "Clone", "Copy", "PartialEq", "Eq", "Default"],
            Self::BoundedCollectionOverflowError => &["Clone", "Copy", "PartialEq", "Eq", "Debug"],
            Self::LinkBusEvent => &["Debug", "Clone"],
            Self::SessionRuntime => &["Debug", "Clone", "Copy", "PartialEq", "Eq"],
            Self::QueryableData => &["Debug", "Clone", "Copy", "PartialEq", "Eq"],
            // `Default` marks the initial-state variant (`#[default]`) so a
            // generated statechart's `Default` is its `<scxml initial>` state.
            // The event enum deliberately omits it (no default event).
            Self::StatechartState => &[
                "Debug",
                "Clone",
                "Copy",
                "PartialEq",
                "Eq",
                "Hash",
                "Default",
            ],
            Self::StatechartEvent => &["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"],
            Self::ProcedureState | Self::ProcedureEvent => {
                &["Debug", "Clone", "Copy", "PartialEq", "Eq"]
            }
            Self::ValidatorResult => &["Debug"],
            Self::TransformHolder | Self::TransformOutputs => &["Debug", "Clone", "PartialEq"],
            Self::UnionSum => &["Debug", "Clone", "PartialEq"],
            Self::SeamAbstractState => &["Debug", "Clone", "PartialEq", "Eq"],
            Self::ViewValue => &["Debug", "Clone", "PartialEq"],
            Self::ViewCircuit => &["Debug", "Clone"],
            Self::TensorGraphOutputs | Self::SupportedLanguage => {
                &["Debug", "Clone", "Copy", "PartialEq", "Eq", "Hash"]
            }
        }
    }

    /// Render-ready `#[derive(...)]` attribute line for jinja
    /// injection, defaults only. Delegates to [`render_derives_attr`]
    /// with no caller extras so the formatting stays identical between
    /// the defaults-only and extras paths.
    pub fn derives_attr(self) -> String {
        render_derives_attr(self.derives(), &[])
    }

    /// Whether a type of this category derives `Copy`: what a printer that
    /// takes a value of it out of a place asks, so it copies a `Copy` value
    /// and clones only one that is not, by the derives the type is declared
    /// with and no rule of its own.
    pub fn is_copy(self) -> bool {
        self.derives().contains(&"Copy")
    }
}

/// Build a `#[derive(...)]` attribute line from a category's default
/// trait list plus caller-supplied extra derive arguments, appended
/// verbatim and deduped (first occurrence wins, preserving order).
///
/// Extras are passed through unresolved — a caller may name a
/// fully-qualified path (`serde::Serialize`, `my_crate::MyDerive`)
/// and it renders as written; resolution happens in the consuming
/// crate at its compile time, so SCE takes on no dependency for a
/// derive it merely forwards. Dedup is by exact string, so a bare
/// `Serialize` and a qualified `serde::Serialize` are treated as
/// distinct (they are, to the Rust compiler).
///
/// An empty result (empty defaults and empty extras) renders the empty
/// string so a zero-derive category emits no attribute — the shape
/// stays uniform for a future such category.
pub fn render_derives_attr(defaults: &[&str], extras: &[String]) -> String {
    let mut traits: Vec<&str> = Vec::with_capacity(defaults.len() + extras.len());
    for &d in defaults {
        if !traits.contains(&d) {
            traits.push(d);
        }
    }
    for e in extras {
        let e = e.as_str();
        if !traits.contains(&e) {
            traits.push(e);
        }
    }
    if traits.is_empty() {
        String::new()
    } else {
        format!("#[derive({})]", traits.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_typed_payload_categories_share_baseline() {
        // CodecStruct, CodecVariantEnum, and EventSchemaPayload all
        // model plain wire-typed data — locking them to identical
        // derives at the SSOT prevents the three from drifting apart
        // under future policy edits.
        let baseline = RustDeriveCategory::CodecStruct.derives();
        assert_eq!(baseline, RustDeriveCategory::CodecVariantEnum.derives());
        assert_eq!(baseline, RustDeriveCategory::EventSchemaPayload.derives());
    }

    #[test]
    fn plain_payload_is_the_payload_plus_copy() {
        // The plain payload differs from the wire-typed baseline by
        // exactly `Copy`, placed where the Copy-trivial categories put it.
        let payload = RustDeriveCategory::EventSchemaPayload.derives();
        let plain = RustDeriveCategory::EventSchemaPlainPayload.derives();
        assert_eq!(plain, &["Debug", "Clone", "Copy", "PartialEq"]);
        assert_eq!(
            plain
                .iter()
                .filter(|d| **d != "Copy")
                .copied()
                .collect::<Vec<_>>(),
            payload
        );
    }

    #[test]
    fn a_category_is_copy_exactly_where_it_derives_copy() {
        // The plain payload and every forge enum are copied; a payload that
        // may own a buffer and a union's sum are cloned.
        assert!(RustDeriveCategory::EventSchemaPlainPayload.is_copy());
        assert!(RustDeriveCategory::ForgeEnum.is_copy());
        assert!(RustDeriveCategory::ForgeDeclaredEnum.is_copy());
        assert!(!RustDeriveCategory::EventSchemaPayload.is_copy());
        assert!(!RustDeriveCategory::UnionSum.is_copy());
        assert!(!RustDeriveCategory::SeamAbstractState.is_copy());
    }

    #[test]
    fn a_view_value_derives_what_its_rows_do_and_its_circuit_is_not_compared() {
        // The value holds event-schema payloads, so it derives their set; a
        // circuit is cloned but not compared, since its state is not its value.
        assert_eq!(
            RustDeriveCategory::ViewValue.derives(),
            RustDeriveCategory::EventSchemaPayload.derives()
        );
        assert_eq!(
            RustDeriveCategory::ViewCircuit.derives(),
            &["Debug", "Clone"]
        );
        assert!(!RustDeriveCategory::ViewValue.is_copy());
    }

    #[test]
    fn codec_struct_includes_debug() {
        // Consumer signal (2026-05-28): downstream crates wrap
        // codec types in `#[derive(Debug)]` enums, so
        // CodecStruct must carry Debug.
        assert!(RustDeriveCategory::CodecStruct.derives().contains(&"Debug"));
    }

    #[test]
    fn codec_variant_enum_includes_debug() {
        // CodecStruct's `body: NameVariant` field forces the variant
        // enum to satisfy the same derive set transitively.
        assert!(RustDeriveCategory::CodecVariantEnum
            .derives()
            .contains(&"Debug"));
    }

    #[test]
    fn an_unknown_tag_derives_what_the_variant_holding_it_does() {
        // A variant enum's default arm holds the tag, so each derive of the
        // enum needs it of the tag.
        let tag = RustDeriveCategory::CodecUnknownTag.derives();
        for derive in RustDeriveCategory::CodecVariantEnum.derives() {
            assert!(
                tag.contains(derive),
                "the unknown tag does not derive {derive}"
            );
        }
    }

    #[test]
    fn derives_attr_wraps_in_derive_macro() {
        assert_eq!(
            RustDeriveCategory::CodecStruct.derives_attr(),
            "#[derive(Debug, Clone, PartialEq)]"
        );
        assert_eq!(
            RustDeriveCategory::ForgeEnum.derives_attr(),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]"
        );
        assert_eq!(
            RustDeriveCategory::BoundedCollectionOverflowError.derives_attr(),
            "#[derive(Clone, Copy, PartialEq, Eq, Debug)]"
        );
    }

    #[test]
    fn every_category_emits_at_least_debug() {
        // Every wire-typed Rust struct/enum SCE forge emits should be
        // diagnostable via `{:?}`. If a future category genuinely
        // can't derive Debug (e.g. it owns a non-Debug FFI handle),
        // delete this test together with the new variant in the same
        // commit so the divergence is reviewed explicitly.
        for cat in [
            RustDeriveCategory::CodecStruct,
            RustDeriveCategory::CodecVariantEnum,
            RustDeriveCategory::EventSchemaPayload,
            RustDeriveCategory::EventSchemaPlainPayload,
            RustDeriveCategory::ForgeEnum,
            RustDeriveCategory::ForgeDeclaredEnum,
            RustDeriveCategory::BoundedCollectionOverflowError,
            RustDeriveCategory::LinkBusEvent,
            RustDeriveCategory::SessionRuntime,
            RustDeriveCategory::QueryableData,
            RustDeriveCategory::StatechartState,
            RustDeriveCategory::StatechartEvent,
            RustDeriveCategory::ProcedureState,
            RustDeriveCategory::ProcedureEvent,
            RustDeriveCategory::ValidatorResult,
            RustDeriveCategory::TransformHolder,
            RustDeriveCategory::TransformOutputs,
            RustDeriveCategory::UnionSum,
            RustDeriveCategory::SeamAbstractState,
            RustDeriveCategory::ViewValue,
            RustDeriveCategory::ViewCircuit,
            RustDeriveCategory::TensorGraphOutputs,
        ] {
            assert!(
                cat.derives().contains(&"Debug"),
                "category {cat:?} missing Debug — see test docstring"
            );
        }
    }

    #[test]
    fn statechart_enums_carry_hash_but_procedure_enums_do_not() {
        // The two Rust enum-emitting engines emit different derive
        // sets: the statechart transition tables key HashMaps on the
        // State enum (so `Hash`), while forge procedures do not. This
        // divergence is the concrete reason the categories are distinct
        // rather than a shared repr-tagged-enum category. If a future
        // change unifies them, delete this test in the same commit.
        assert!(RustDeriveCategory::StatechartState
            .derives()
            .contains(&"Hash"));
        assert!(RustDeriveCategory::StatechartEvent
            .derives()
            .contains(&"Hash"));
        assert!(!RustDeriveCategory::ProcedureState
            .derives()
            .contains(&"Hash"));
        assert!(!RustDeriveCategory::ProcedureEvent
            .derives()
            .contains(&"Hash"));
    }

    #[test]
    fn statechart_event_derives_attr_matches_pre_ssot_hardcoded_line() {
        // The event enum keeps byte-for-byte the string the statechart
        // template hardcoded before joining the SSOT — no default event.
        assert_eq!(
            RustDeriveCategory::StatechartEvent.derives_attr(),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]"
        );
    }

    #[test]
    fn statechart_state_derives_attr_adds_default_over_event() {
        // The state enum is the event enum's derive set plus `Default`:
        // the initial-state default marker. The two categories differ by
        // exactly that one derive.
        assert_eq!(
            RustDeriveCategory::StatechartState.derives_attr(),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]"
        );
        let state = RustDeriveCategory::StatechartState.derives();
        let event = RustDeriveCategory::StatechartEvent.derives();
        assert_eq!(&state[..event.len()], event);
        assert_eq!(state.last(), Some(&"Default"));
        assert!(!event.contains(&"Default"));
    }

    #[test]
    fn a_declared_forge_enum_is_the_forge_enum_plus_default() {
        // The closed set derives `Default` (its `#[default]` is the first
        // declared variant); every other forge enum shape does not, since
        // the open set's derived default would be a value it never declared.
        let declared = RustDeriveCategory::ForgeDeclaredEnum.derives();
        let forge = RustDeriveCategory::ForgeEnum.derives();
        assert_eq!(&declared[..forge.len()], forge);
        assert_eq!(declared.last(), Some(&"Default"));
        assert_eq!(declared.len(), forge.len() + 1);
        assert!(!forge.contains(&"Default"));
    }

    #[test]
    fn session_runtime_is_plain_copyable_data() {
        // The host copies the runtime profile out of a const and compares it,
        // so the category is the forge enum's set: the derive set of every
        // plain, Copy-field value SCE emits.
        assert_eq!(
            RustDeriveCategory::SessionRuntime.derives(),
            RustDeriveCategory::ForgeEnum.derives()
        );
    }

    #[test]
    fn queryable_data_is_plain_copyable_data() {
        // A host fills a document in on the stack and hands it to a writer, so
        // the category is the derive set of every plain, Copy-field value.
        assert_eq!(
            RustDeriveCategory::QueryableData.derives(),
            RustDeriveCategory::ForgeEnum.derives()
        );
    }

    #[test]
    fn procedure_derives_attr_matches_pre_ssot_hardcoded_line() {
        // Byte-for-byte the string the forge procedure template
        // hardcoded before joining the SSOT.
        assert_eq!(
            RustDeriveCategory::ProcedureState.derives_attr(),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq)]"
        );
    }

    /// A seam's abstract state is compared exactly where a proof holds the
    /// state an operation leaves to its postcondition (docs/adr/0170, D3).
    #[test]
    fn a_seam_abstract_state_is_compared_exactly() {
        assert_eq!(
            RustDeriveCategory::SeamAbstractState.derives(),
            &["Debug", "Clone", "PartialEq", "Eq"]
        );
    }

    #[test]
    fn validator_result_is_debug_only() {
        // `ValidationResult` owns a `String reason`, so it is not `Copy`
        // and carries `Debug` alone — a consumer needing Clone/PartialEq
        // derives them locally. Locks the minimal set.
        assert_eq!(
            RustDeriveCategory::ValidatorResult.derives_attr(),
            "#[derive(Debug)]"
        );
    }

    #[test]
    fn render_derives_attr_empty_defaults_and_extras_is_empty_string() {
        assert_eq!(render_derives_attr(&[], &[]), "");
    }

    #[test]
    fn render_derives_attr_appends_extras_after_defaults() {
        let extras = vec![
            "serde::Serialize".to_string(),
            "serde::Deserialize".to_string(),
        ];
        assert_eq!(
            render_derives_attr(RustDeriveCategory::StatechartState.derives(), &extras),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]"
        );
    }

    #[test]
    fn render_derives_attr_dedups_extra_that_repeats_a_default() {
        // A caller re-listing a default trait is harmless — deduped,
        // first occurrence (the default) wins, order preserved.
        let extras = vec!["Debug".to_string(), "Hash".to_string()];
        assert_eq!(
            render_derives_attr(RustDeriveCategory::StatechartState.derives(), &extras),
            "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]"
        );
    }

    #[test]
    fn render_derives_attr_only_extras_when_defaults_empty() {
        let extras = vec!["Foo".to_string(), "Bar".to_string()];
        assert_eq!(render_derives_attr(&[], &extras), "#[derive(Foo, Bar)]");
    }
}
