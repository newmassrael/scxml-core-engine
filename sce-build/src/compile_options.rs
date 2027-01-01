// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a caller of the generator decides of one compile, and what a compile of a
//! document set resolved for the document it is generating.

use std::path::PathBuf;

/// Whether the design-time lints (`lint_statechart`) refuse a statechart
/// a run compiles.
///
/// The library's entry points hold every statechart they compile to the
/// lints, and keep doing so by default. The command line asks for them
/// (`--lint`), because they refuse legal SCXML. A document set the command
/// line compiles (`orchestrate`, and `check` over a set) is compiled by
/// `compile_set`, so the command line's answer has to reach inside it:
/// the set compile asked the lints whatever the flag said, and
/// `orchestrate --deploy` refused documents `generate --deploy` accepted.
///
/// A `sce:unhandled` declaration is judged either way: whether it is true is
/// not a lint (`unhandled_declaration_findings`).
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignLints {
    /// Every statechart is held to the lints: the library's entry points,
    /// and the command line under `--lint`.
    #[default]
    Refuse,
    /// The lints are not asked: the command line without `--lint`.
    NotAsked,
}

impl DesignLints {
    /// The answer of a command line's `--lint` flag.
    pub fn of_flag(lint: bool) -> Self {
        if lint {
            Self::Refuse
        } else {
            Self::NotAsked
        }
    }

    /// Whether the lints refuse.
    pub fn asked(self) -> bool {
        self == Self::Refuse
    }
}

/// Item C7 keyexpr support: one element-type's field schema, in
/// declaration order. Each entry is `(field_id, SceType, length_field)`,
/// where `length_field` is the codec's explicit `sce:length-field` — the
/// C11 borrowed-byte-view length sibling SSOT — or `None` for a tail/fixed
/// `bytes` field (auto `<field>_len`) or a procedure field. A field of an enum
/// names it by the identity of the enum's document, which no alias of a document
/// equals: the element's own alias means nothing to what reads the schema.
pub type ElementFieldSchema = Vec<(String, crate::forge::model::SceType, Option<String>)>;

/// Options that steer forge cross-file codegen beyond the plain
/// `(content, name, language, base_dir)` tuple. New language-specific
/// knobs get added as fields here so `compile_forge_with_imports`
/// itself never grows a second parameter.
#[derive(Default, Clone, Debug)]
pub struct ForgeCompileOptions {
    /// Render from the compiled-in template registry without reading template files.
    pub embedded_templates: bool,
    /// Whether the design-time lints refuse a statechart the set compiles
    /// ([`DesignLints`]); the library's default holds every statechart to
    /// them.
    pub design_lints: DesignLints,
    /// §scxml-6.2.5: Event I/O Processor `type` values this build's host
    /// serves, mirroring `generate --host-processor`.
    ///
    /// It lives here for the reason [`Self::include_dirs`] does: the
    /// declaration has to reach a pass INSIDE
    /// `compile_scxml_with_imports` — the per-document analyze step —
    /// and a caller holding only paths cannot reach it.
    ///
    /// Empty (the default) leaves every `<send type>` naming a
    /// non-standard processor as the §scxml-6.2 refusal, which is what a
    /// document set compiled before this field existed always got: a mesh
    /// deployment could not declare a host act at all, because the only
    /// commands that took the declaration were the single-document ones.
    pub host_processor_types: Vec<String>,
    /// §scxml-6.4.1: `<invoke type="...">` values this build's host can
    /// run, mirroring `generate --host-invoker`.
    ///
    /// A separate list from [`Self::host_processor_types`] for the reason
    /// the two flags are separate: delivering an event is not the same
    /// capability as running an invoked process with a lifecycle, and one
    /// list would make declaring either silently claim both.
    pub host_invoker_types: Vec<String>,
    /// Go module path under which the generated package directories live
    /// (e.g. `github.com/newmassrael/sce-forge-runtime/conformance/generated`).
    /// When set, every `<sce:import>` emits `import "{prefix}/{snake}"` in
    /// Go output. Go cross-file imports are only valid inside a Go
    /// module, so `resolve_imports` hard-errors when imports are present
    /// for `Language::Go` but this field is `None` — no silent fallback.
    pub go_module_prefix: Option<String>,
    /// Rust only: also generate each codec's origin-aware owned projection,
    /// `try_into_owned_in_origin` (`generate --owned-origin`).
    ///
    /// The default projection, `try_into_owned_in`, builds its byte and text
    /// containers from a borrowed slice alone and so can only copy. This one
    /// takes an origin profile (`OriginStorage`) and the origin the slice was
    /// decoded from, and the container the profile holds each byte or text
    /// field in builds itself from both (`OriginBytes`, `OriginStr`), so a host
    /// that receives a frame into shared storage can have the decoded message
    /// share it, field by field. The codec's `{Codec}Origin` trait, declared
    /// with the projection, names what it asks. `false` — the default — leaves
    /// every generated byte as it was.
    ///
    /// ⚠ It is a property of a SET of documents, not of one: a codec's
    /// projection calls the same projection on the codecs it embeds, repeats or
    /// dispatches to, so each of them has to be generated with this on. The
    /// generator sees one document at a time and cannot check; a missed one
    /// surfaces as a compile error in the generated parent.
    pub owned_origin: bool,
    /// Rust only: also generate each codec's view, `{Codec}View`
    /// (`generate --views`, ADR 0049).
    ///
    /// A decoded `{Codec}<'a>` holds each bounded list inline, in a `BoundedList`
    /// sized for its declared maximum, so it is as large as its lists can be
    /// whatever the wire held. A view holds a list as the bytes its entries
    /// occupy and how many there are, and reads the entries by walking them,
    /// so its size does not grow with `sce:max-count`. It is built by one pass
    /// that checks everything `decode` checks, so a frame `decode` refuses a
    /// view refuses with the same error. A codec with no list, embedded body
    /// or variant has nothing a view would hold differently, so its view is
    /// the codec itself under that name. `false` — the default — leaves every
    /// generated byte as it was.
    ///
    /// ⚠ Like [`Self::owned_origin`] it is a property of a SET of documents: a
    /// codec's view names the view of each codec it embeds, repeats or
    /// dispatches to, so each of them has to be generated with this on. The
    /// generator sees one document at a time and cannot check; a missed one
    /// surfaces as a compile error in the generated parent.
    pub views: bool,
    /// Rust only: always inline the functions that write a codec
    /// (`generate --inline-encode`, docs/adr/0061).
    ///
    /// A frame is written by a function for each codec it nests, and each is a
    /// call with its own register save and result check; on a target with a
    /// small instruction cache the number of functions a write touches can cost
    /// more than the instructions in them. With this on the writing function of
    /// every codec carries `#[inline(always)]`, so the nine of a frame become
    /// one. It costs text (some 20% of the encode in the measured frame), which
    /// is why it is a choice and not the default. `false` — the default —
    /// leaves every generated byte as it was. Unlike [`Self::views`] it is a
    /// property of one document: an attribute on a function needs nothing of
    /// the functions it calls.
    pub inline_encode: bool,
    /// Rust only: each algorithm body counts the ticks it spends, adding the
    /// ticks of each statement it runs to the runtime's count
    /// (`sce_forge_runtime::ticks`, the runtime's `ticks` feature), so a run is
    /// held to the term of its cost (docs/adr/0169, D2 item 5). A measurement,
    /// never a product build: the count is one word every call writes. Asked of
    /// another backend, the algorithm is refused. `false` — the default —
    /// leaves every generated byte as it was.
    pub count_ticks: bool,
    /// Rust only: the body reads a build asks inlined
    /// (`generate --inline-decode`, `generate --with-imports
    /// --inline-decode-for`; docs/adr/0136, docs/adr/0137, docs/adr/0139,
    /// docs/adr/0140).
    ///
    /// The function a parent reads a codec's body through, an arm of a
    /// dispatching variant, an embedded body or a list's entry, carries no
    /// attribute where its set reads it from one site, which the compiler
    /// inlines or not, and `#[inline(never)]` where the set reads it from two
    /// or more ([`Self::body_reads`]), so it is one function and not a copy at
    /// each. A read this asks inlined carries `#[inline(always)]` either way,
    /// at the price of a copy of its body where it is read, which a build
    /// measures before it keeps it:
    ///
    /// - [`crate::forge::body_reads::InlineDecode::None`], the default, asks none;
    /// - [`crate::forge::body_reads::InlineDecode::Every`] asks every one, so a
    ///   frame's decode is one function. Like [`Self::inline_encode`] it is a
    ///   property of one document;
    /// - [`crate::forge::body_reads::InlineDecode::Codecs`] names the codecs on the
    ///   build's hot path. Hotness is a property of a read's site: the body of
    ///   each codec named is hot, and so is every read a hot body makes,
    ///   transitively. Every body is printed in its entry points, which every
    ///   cold site calls, which keep the rule of the sites that call them and
    ///   which read what the body holds by their entry points; a hot body is
    ///   printed a second time from the same text, in forms held in place where
    ///   they are called (`read_into_inline`, `read_inline`,
    ///   `read_with_inline`, `read_into_with_inline`), which each hot site
    ///   calls and which read what it holds, its ZInts among them, held in
    ///   place. No entry point calls a form held in place, a frame's decodes
    ///   among them, so no cold read expands a hot body, and a consumer whose
    ///   own read of a frame is on its hot path hands the form held in place
    ///   to the cursor's `read_frame` (docs/adr/0140; docs/adr/0227, D4). What
    ///   a build's hot path reads is the build's to say and no document's. The names are
    ///   of codecs of the set, checked by
    ///   [`crate::forge::body_reads::BodyReadSites::hot_codecs`] on the same count
    ///   handed as [`Self::body_reads`], so like it this is a property of a
    ///   SET: every document of the set is generated with the same value.
    ///
    /// The runtime's read of a chain stays out of line either way; the form
    /// held in place of a hot body reads its chain by a rule held in place,
    /// which calls the entry's form held in place, where its entry point reads
    /// it by the chain's rule, which calls the entry's entry point.
    ///
    /// A view's walk of a chain stays out of line too, one for every chain over
    /// its entry codec, those of the hot codecs among them. A build that wants
    /// the one entry that ends nearly every frame's chain read before that walk,
    /// where a codec's view is read by the document's own set, names that chain
    /// ([`crate::forge::body_reads::BodyReadSites::inline_chains`],
    /// `--inline-chain`; docs/adr/0225, D7).
    pub inline_decode: crate::forge::body_reads::InlineDecode,
    /// Rust only: the sites of the generated set that read each codec's body
    /// (docs/adr/0137), counted from the set's import graph by
    /// [`crate::forge::body_reads::BodyReadSites::count`]: a body read from two sites
    /// or more is kept out of line, one from one site is left to the compiler.
    ///
    /// ⚠ Like [`Self::views`] it is a property of a SET of documents: a document
    /// does not know which documents import it. `generate --with-imports` counts
    /// the set it generates; a build that generates a set one document at a time
    /// counts it once with `forge::body_reads::of_documents` and
    /// hands the same answer to each generation. Empty (the default) is a set of
    /// one document, which reads no body of its own, so no body read carries an
    /// attribute but the one [`Self::inline_decode`] asks for.
    pub body_reads: crate::forge::body_reads::BodyReadSites,
    /// Rust only: how a set whose build names its hot roots
    /// ([`Self::inline_decode`]) generates the codecs outside their closure
    /// that it does not keep printed (docs/adr/0180, D1): as tables of their
    /// values' layouts (the default), printed, as what the tables are
    /// measured against, or each in the smaller of the two by the size model
    /// (docs/adr/0203); `--cold-codecs` on `generate` and `deployment`. The two
    /// lists themselves, the hot roots and the codecs kept printed, are
    /// [`crate::forge::body_reads::HotCodecs`], handed in [`Self::inline_decode`]. Like
    /// [`Self::body_reads`] it is a property of a SET, and every document of
    /// the set is generated with the same value.
    pub cold_codecs: crate::forge::body_reads::ColdCodecs,
    /// Rust only: the lowering each codec's crossing of an arm a build leaves
    /// out is printed in (docs/adr/0072, amendment of 2026-12-15, section H):
    /// a function per routine of its program, the program's words read by the
    /// runtime's one interpreter, or, by default, the smaller of the two by the
    /// size model (docs/adr/0203). Each reads past every frame alike, so the
    /// choice is the build's, and a property of one document.
    pub cross_lowering: crate::forge::cross_print::CrossLowering,
    /// RFC §synth-5-F build-time const-fold iteration budget. When set, caps
    /// the total iteration count across every `<sce:fold>` body in the
    /// document. `None` = use the SSoT default
    /// ([`crate::forge::const_fold::Budget::DEFAULT_MAX_ITERS`] = 1_000_000),
    /// matching the RFC's "default 1M" wording. The CLI surfaces this
    /// as `--const-fold-budget=N` on the `generate` subcommand.
    pub const_fold_budget: Option<u64>,
    /// Extra directories searched, in declaration order, when resolving
    /// `<xi:include href="...">` and `<sce:use template="...">` by name.
    ///
    /// Same search path the `expand` / `generate` / `check` subcommands
    /// expose as `--include-dir`. It lives here rather than as a
    /// parameter because it has to reach the preprocessor pass inside
    /// `compile_scxml_with_imports`, which resolves documents from
    /// paths and so owns the read step its callers cannot reach.
    ///
    /// Empty (the default) resolves fragments relative to the including
    /// document only.
    pub include_dirs: Vec<PathBuf>,
    /// What the deployment's storing forms hold, read from the deploy input's
    /// `codecs:` (docs/adr/0077 §7). It lives here because a capacity has to
    /// reach the codec compiled and each codec it imports, and a codec's
    /// document does not state it. Empty (the default) leaves every field at
    /// its bound. It sizes a tree that is one deployment's (C11,
    /// [`crate::language::Language::tree_holds_capacities`]); a Rust tree only checks
    /// it, and a Rust deployment is the file `compile_rust_deployment` writes.
    pub codec_capacities: crate::forge::model::CodecCapacities,
    /// The `source-hash` digest the files `compile_scxml_with_imports`
    /// returns are written under, as lowercase hex: what a statechart
    /// declaring its transition table or its transition function is bound
    /// with (`bind_run_digest`), as `generate` binds one.
    ///
    /// It lives here because the caller knows it and the set compile does
    /// not: the digest is of the source set the caller's headers describe.
    /// `None` (the default) binds nothing, and a document declaring its
    /// table or its function is then refused, naming the field, rather than
    /// returned as a machine without the output the document asked for.
    pub source_hash: Option<String>,
    /// The digest each unit of a document set binds, by the documents the
    /// unit is generated from (`output_reads::unit_seeds`): the digest of
    /// their input closure, which is what `generate` binds for the unit alone
    /// (ADR 0094 section 4). A unit binds it into what carries a digest (a
    /// declared transition table or function, a payload schema's
    /// `x-sce-source-hash`), whatever else its header names for what the set
    /// compile read for it, so the value is the one every route gives the
    /// unit and the one `transition-table --header` and `payload-schema`
    /// recompute from the unit's documents.
    ///
    /// Given by a caller that heads each output of a set by its own closure
    /// (`orchestrate`, and `check` on a set, which renders what it would); a
    /// unit whose documents it holds no digest for binds [`Self::source_hash`]
    /// ([`Self::unit_digest`]). Empty by default.
    pub unit_digests: std::collections::BTreeMap<Vec<PathBuf>, String>,
    /// The digest the unit of an importable document carries as its
    /// `SCE_DOCUMENT_DIGEST` (docs/adr/0174, D2), from
    /// [`crate::forge::document_digest::of`].
    ///
    /// `compile_forge_from_parsed` sets it, for an enum, an event schema, an
    /// algorithm or a codec ([`crate::forge::extern_unit::importable`]), from the document's
    /// own file whenever the label it is handed names one, whatever a caller gave, so
    /// the number a unit carries and the number an importer asserts are one
    /// computation. A caller that compiles a document it holds only as text
    /// may give it; `None` (the default) writes no digest, and an importer
    /// that names the unit by its path then does not compile against it.
    pub document_digest: Option<u64>,
    /// The plan of the view document compiled, with what its rows are typed by
    /// (docs/adr/0151, D11; [`crate::forge::view::typed_plan`]): what the Rust lane
    /// prints the view's maintenance circuit from.
    ///
    /// `compile_forge_from_parsed` sets it for a view document, from the
    /// document and every view it imports, whatever a caller gave; `None` for
    /// a document of any other kind. A route that reads one document and no
    /// file it imports has none, and the Rust lane refuses a view there by name.
    pub view_plan: Option<crate::forge::view::TypedPlan>,
    /// The constants of the tensor graph compiled, each CONST's tensor built
    /// from its text or from its file's bytes held to their digest
    /// (docs/adr/0177, D5; [`crate::forge::tensor_graph::checked`]): what every
    /// lane prints the graph's statics and compile time constants from.
    ///
    /// `compile_forge_from_parsed` sets it for a tensor graph, where the
    /// document's directory is known, whatever a caller gave; `None` for a
    /// document of any other kind. A route that compiles a document's text
    /// alone has none, and every lane refuses a tensor graph there by name.
    pub tensor_graph: Option<crate::forge::tensor_graph::Constants>,
    /// Where the unit of each document named lives already, in the language
    /// generated, by document name (docs/adr/0174, D1): `generate --extern
    /// <document>=<path>`, and a tree's `[extern]` table.
    ///
    /// The import identity (`import_identity::forge_import_identity`) is
    /// the one reader: every import line of a document named here names its
    /// path in place of the sibling a build would otherwise write, and the
    /// importer asserts the unit there is generated from the document it read
    /// ([`crate::forge::extern_unit::guarded`]). A path the lane cannot spell is
    /// refused where it is given ([`crate::forge::extern_unit::check`]).
    ///
    /// ⚠ Like [`Self::body_reads`] it is a property of a SET of documents:
    /// whether some document of the build imports each name is the set's
    /// question, which the compile of one document cannot answer
    /// ([`crate::forge::extern_unit::check_set`]). Empty (the default) names none, and
    /// every import names its sibling as before.
    pub externs: std::collections::BTreeMap<String, String>,
    /// The units [`Self::externs`] names among the documents the compiled
    /// document reaches, at any depth, each with the digest of the document read
    /// (docs/adr/0174, as amended 2026-12-22;
    /// [`crate::forge::extern_unit::units_reached`]): what a unit of the test profile,
    /// which names a type of another document through that document's module
    /// with no import line, holds each unit at a path to, one check each.
    ///
    /// `compile_forge_from_parsed` sets it for a document of the test profile
    /// on a lane of [`crate::forge::extern_unit::TEST_PROFILE_LANES`], whatever a caller
    /// gave; no unit of another kind reads it. Empty by default.
    pub extern_units: crate::forge::extern_unit::ExternUnits,
    /// The document compiled is a kind declared in place in a statechart's data
    /// model, whose label names the statechart's file: it has no document of
    /// its own an importer could name its unit by, so its unit carries no
    /// digest (docs/adr/0174, D2). The statechart's compile sets it for each
    /// kind it declares so; `false` by default.
    pub declared_in_place: bool,
    /// RFC §synth-5-E C5 cache-maintenance platform info. Populated by
    /// `compile_forge_with_deploy` from the resolved
    /// `mesh::deploy::PlatformConfig`; left `None` by deploy-unaware
    /// callers (`compile_forge_with_imports`, `sce_codegen` CLI, in-
    /// process test harnesses). When `None`, the buffer-pool template
    /// uses conservative defaults (no pre-arm cache-invalidate edge),
    /// which is correct for non-`maintain` cache policies and for
    /// targets without speculative prefetch. The deploy-aware path's
    /// validators ensure the field is always `Some` when at least one
    /// `cache-policy: maintain` pool exists.
    pub cache_platform: Option<CachePlatformInfo>,
    /// RFC §synth-5-L bounded-collection codegen-time resolutions, keyed
    /// by `BoundedCollectionModel.name`. Populated by the two upstream
    /// pipelines that have the information the BC template needs:
    ///
    /// * `compile_forge_with_deploy` populates the entry's `capacity`
    ///   from the resolved `<sce:capacity source="deploy" key=...>`
    ///   value (the `machines.<m>.limits.<k>` lookup). Single-doc path
    ///   so the map has one entry.
    /// * `compile_scxml_with_imports` populates `index_by_field_sce_type`
    ///   from the resolved element-type ForgeDocument (codec / procedure)
    ///   for every BC with `<sce:index-by>` declared. Multi-doc path so
    ///   the map carries one entry per BC.
    ///
    /// `None` on deploy-unaware single-file paths
    /// (`compile_forge_with_imports`, `sce_codegen` CLI). When `None`
    /// AND the BC declares `<sce:capacity source="deploy">` OR
    /// `<sce:index-by>`, the render layer raises a
    /// [`crate::forge::error::GenerateError::InvalidConfig`] naming the BC and
    /// the missing piece — keeping the resolution invariant honest at
    /// the codegen boundary rather than silently emitting placeholders.
    pub bounded_collection_resolutions:
        Option<std::collections::HashMap<String, BoundedCollectionResolution>>,
    /// SCE Protocol-Synthesis RFC §synth-5-P — the constants a queue's
    /// `source="deploy"` capacity and participants resolved to, keyed by
    /// queue name. Populated only by `compile_forge_with_deploy`, which
    /// has the deploy file and the target machine; `None` on every
    /// deploy-unaware path. When `None` and the queue writes a deploy key,
    /// the render layer raises [`crate::forge::error::GenerateError::InvalidConfig`]
    /// naming the queue and the key rather than guessing a number.
    pub queue_resolutions: Option<std::collections::HashMap<String, QueueResolution>>,
    /// The `platform.class` of the machine the document is generated for where
    /// no deployment places it (`generate --platform-class`, `check
    /// --platform-class`; docs/adr/0086, section 16.3). A `segmented` queue is
    /// refused on `mcu` (`queue/segmented-needs-alloc`) as it is on a machine a
    /// deployment places on that class; the class a queue's resolution in
    /// [`Self::queue_resolutions`] states is the one read where both are given.
    /// `None` (the default) names no class, and refuses nothing by it.
    pub platform_class: Option<crate::platform_class::PlatformClass>,
    /// ADR 0062 — the three build-time numbers a broadcast log's generated
    /// module is written from and its document alone does not give: the
    /// retention (a literal, or what a deploy key resolved to), the largest
    /// number of bytes its element encodes to, and whether the element can be
    /// held at all. Keyed by log name. Populated only by the document-set
    /// compile (`compile_scxml_with_imports`), which holds the element
    /// document (the size is read from it) and, with a deploy and
    /// [`Self::target_machine`], the machine a deploy key resolves against;
    /// `None` on every single-document path, which holds neither. When `None`
    /// the render layer raises [`crate::forge::error::GenerateError::InvalidConfig`]
    /// naming the log and what is missing rather than guessing a number.
    pub broadcast_log_resolutions:
        Option<std::collections::HashMap<String, BroadcastLogResolution>>,
    /// Whether the compile writes the message sets of its catalogs beside the
    /// documents (docs/adr/0158, D5): true of each document of a set whose
    /// deployment states `languages:`, and of no other. A catalog's text is
    /// written in the unit of its message set, which holds every language the
    /// application supports, so a catalog itself writes no file where this is
    /// true and is refused where it is not
    /// ([`crate::forge::error::GenerateError::InvalidConfig`]).
    pub writes_message_sets: bool,
    /// SCE Protocol-Synthesis RFC §synth-5-P — the machine of the deploy a
    /// document set is generated for. A document-set compile that is given a
    /// deploy and this name resolves every queue document in the set against
    /// that machine (its `limits:`, `platform.atomic_rmw_width`,
    /// `platform.core_count` and `queues.<q>.min_wrap_ops`) into
    /// `queue_resolutions` before it renders, and every broadcast log's
    /// deploy-key retention into `broadcast_log_resolutions`; without it a
    /// set resolves no queue, as before, and no deploy-key retention.
    /// Single-document callers resolve one queue themselves
    /// (`compile_forge_with_deploy`, the command line's
    /// `generate --deploy --target-machine`) and leave this `None`.
    pub target_machine: Option<String>,
    /// ADR 0057 §6: the selection of features a document set is compiled
    /// under (`orchestrate --features`, and `check --features` over a set),
    /// `None` for none. The selection is the set's: each statechart of the set
    /// written against a feature model (`written_against_a_feature_model`)
    /// reads the variant it denotes, held to that statechart's own model as
    /// `generate --features` holds it for the statechart alone, and every
    /// other document of the set is read as written. A selection no statechart
    /// of the set reads is refused (`member_selections`). Read by
    /// `compile_scxml_with_imports` alone: a forge document is never written
    /// against a feature model.
    pub features: Option<Vec<String>>,
    /// SCE Protocol-Synthesis RFC §synth-5-C + §synth-5-M
    /// (item C10) — sorted set of `<sce:link>` doc names whose
    /// orchestrator-resolved (deploy `domain_attrs.trust_class:
    /// session_arming` × machine source SCXML `Accepting.*`
    /// substate-present) pair makes the link a listener. Drives
    /// per-language `render_link_*` sibling emission: when this set
    /// contains the rendered link's name, the template emits BOTH a
    /// Listener half (existing shape) AND a Sibling half (durable
    /// `EstablishedSession` type-name suffix). The
    /// post-render substring self-check
    /// `link/listener-link-not-paired-with-established-sibling` greps
    /// for the durable suffix and fires on template regression.
    ///
    /// Populated by `compile_scxml_with_imports` when `deploy:
    /// Some`; left `None` by deploy-unaware callers
    /// (`compile_forge_with_imports`, `sce_codegen` CLI on single
    /// forge docs without deploy). When `None`, the codegen path
    /// emits the existing single-instance Listener-only shape — no
    /// sibling synthesized, no self-check — matching pre-C10 behavior
    /// verbatim.
    pub listener_links: Option<std::collections::BTreeSet<String>>,
    /// docs/adr/0081 step 4: the element-type candidates the C++ backend
    /// prints from their encode plan, by the snake element name. Such an
    /// element's encode reads each flag input its value says off the value
    /// (docs/adr/0065 §6 R4a), so a broadcast log over it hands it only the
    /// others. Populated on a C++ compile only; `None` elsewhere. What an
    /// algorithm that walks a collection of an element reads it as is not
    /// threaded here: it rides the collection's import
    /// ([`crate::forge::import_context::ImportContext::bc_element`]), read from the
    /// element's own document, so it is the same on every route.
    pub element_type_cpp_printed: Option<std::collections::HashSet<String>>,

    /// docs/adr/0081 step 5: the element-type candidates the Swift backend
    /// prints from their encode plan (`swift_codec_printed_file`), by the snake
    /// element name. Such an element's encode takes no flag input its value
    /// says (docs/adr/0065 §6 R4a), so a broadcast log over it reads that flag
    /// off the element. Populated on a Swift compile only; `None` elsewhere.
    pub element_type_swift_printed: Option<std::collections::HashSet<String>>,

    /// docs/adr/0081 step 4: the element-type candidates the Python backend
    /// prints from their encode plan (`python_codec_printed_file`), by the
    /// snake element name. Such an element's encode takes no flag input its
    /// value says (docs/adr/0065 §6 R4a), so a broadcast log over it reads that
    /// flag off the element. Populated on a Python compile only; `None`
    /// elsewhere.
    pub element_type_python_printed: Option<std::collections::HashSet<String>>,

    /// docs/adr/0081 step 4: the element-type candidates the C11 backend
    /// prints from their encode plan, by the snake element name. Such an
    /// element's encode reads each flag input its value says off the value
    /// (docs/adr/0065 §6 R4a), so a broadcast log hands it only the others and
    /// stores the said ones as the element says them. Populated on a C11
    /// compile only; `None` elsewhere.
    pub element_type_c11_printed: Option<std::collections::HashSet<String>>,

    /// docs/adr/0081 step 4: the element-type candidates the Go backend prints
    /// from their encode plan, by the snake element name. Such an element's
    /// encode takes no flag input its value says (docs/adr/0065 §6 R4a), and
    /// its package declares a function that reads each one its value says by
    /// its own elements off a value, so a broadcast log over it reads those off
    /// the element and hands the encode only the others. Populated on a Go
    /// compile only; `None` elsewhere.
    pub element_type_go_printed: Option<std::collections::HashSet<String>>,

    /// Whether each element-type candidate emits a `{Codec}Owned` mirror,
    /// keyed by the snake element name. Decided by the same predicate the
    /// codec emit uses, so a bounded-collection storing the element names the
    /// mirror exactly when one exists. `None` on a single-document compile
    /// (no orchestrator pass ran, so no bounded-collection can resolve an
    /// element either).
    pub element_type_owned_mirrors: Option<std::collections::HashMap<String, bool>>,

    /// The instances a document set generates as units of their own
    /// (docs/adr/0166, D6): each instance an import of a document of the set
    /// names, once, as the walk of the set found it
    /// ([`crate::import_closure::Unit::instance`]). Empty for a single document, and
    /// for a set whose imports pass no arguments.
    pub set_instances: Vec<SetInstance>,
}

impl ForgeCompileOptions {
    /// The digest the unit generated from `seeds` binds: its own, where
    /// [`Self::unit_digests`] holds one, and otherwise [`Self::source_hash`].
    pub fn unit_digest(&self, seeds: &[PathBuf]) -> Option<&str> {
        self.unit_digests
            .get(seeds)
            .or(self.source_hash.as_ref())
            .map(String::as_str)
    }
}

/// An instance a document set generates as a unit of its own (docs/adr/0166,
/// D6): the file of its generic, and the arguments that make it, each document
/// they name named by its identity, given to the generic as a root's are.
#[derive(Debug, Clone)]
pub struct SetInstance {
    pub generic: PathBuf,
    pub arguments: crate::forge::type_param::Arguments,
}

/// RFC §synth-5-E C5 cache-maintenance codegen-relevant platform invariants.
/// Aggregated from `mesh::deploy::PlatformConfig` at
/// `compile_forge_with_deploy` time and threaded to the buffer-pool
/// generator via [`ForgeCompileOptions::cache_platform`].
#[derive(Clone, Debug)]
pub struct CachePlatformInfo {
    /// `true` for cores with speculative load / hardware prefetcher
    /// (Cortex-M7+, Cortex-A series). Drives the `free → dma-armed-rx`
    /// pre-arm cache-invalidate edge per spec §synth-5-E.
    /// Validation in `compile_forge_with_deploy` enforces
    /// the field is set when `has_dcache=true` AND at least one
    /// `cache-policy: maintain` pool exists; missing config raises
    /// `pool/speculative-prefetch-flag-missing` (§synth-5-E).
    pub has_speculative_prefetch: bool,
}

/// RFC §synth-5-L codegen-time resolution bundle for a single
/// bounded-collection document. Both fields are populated upstream
/// — the BC render layer simply reads what it needs and raises
/// `InvalidConfig` when a declared schema feature has no resolution.
///
/// `capacity` covers §synth-5-L: `<sce:capacity
/// source="deploy" key=...>` resolves to a `u32` value from
/// `machines.<m>.limits.<k>`. For `<sce:capacity const="N">` the
/// upstream populator copies the literal so the render layer treats
/// both sources uniformly.
///
/// `index_by_field_sce_type` covers §synth-5-L: when
/// `<sce:index-by field="...">` is declared, the orchestrator
/// extracts the abstract [`crate::forge::model::SceType`] of that field
/// from the resolved element-type doc (codec field type / procedure
/// input or internal type). The shared language context resolves that
/// type through the element document's imports and emits any imports
/// needed by the collection's signature. `None` when no `<sce:index-by>` is set OR
/// when the upstream path cannot resolve it; the render layer
/// rejects the latter as `InvalidConfig` rather than silently
/// dropping the emit.
#[derive(Clone, Debug)]
pub struct BoundedCollectionResolution {
    /// Resolved capacity (§synth-5-L). For deploy-key
    /// BCs this is the lookup result; for compile-const BCs this is
    /// the literal `<sce:capacity const="N">` value copied through
    /// for uniform render handling.
    pub capacity: u32,
    /// Abstract field type for the `<sce:index-by field>` axis.
    /// `None` when `<sce:index-by>` is not declared. `Some` populated
    /// by the orchestrator from the resolved element-type doc.
    /// The shared render context resolves enum aliases through
    /// `index_by_imports` before selecting the backend's type spelling.
    pub index_by_field_sce_type: Option<crate::forge::model::SceType>,
    /// Imports resolving the index field in its declaring element document.
    /// These belong to the element namespace, not the collection namespace.
    pub index_by_imports: Vec<crate::forge::import_context::ImportContext>,
    /// What of the element document the Swift emitter does not write: a collection holds its
    /// element by the type that document is generated as, so a document Swift refuses (or one that
    /// is not a codec) leaves the collection naming a type that is not there. `None` for an element
    /// it writes, and when the element document is not in hand (a single-document compile).
    pub element_swift_unlowered: Option<String>,
    /// docs/adr/0081 step 4: whether the C++ backend prints the element codec
    /// from its plan, so the collection reads the `<sce:index-by>` field of an
    /// element through its accessor. `false` on every other backend, for an
    /// element that is no codec, and when the element document is not in hand.
    pub element_cpp_printed: bool,
    /// docs/adr/0081 step 4: whether the Kotlin backend prints the element
    /// codec from its plan, so the collection reads a text or a byte string
    /// `<sce:index-by>` field out of the value class of its bound. `false` on
    /// every other backend, for an element that is no codec, and when the
    /// element document is not in hand.
    pub element_kotlin_printed: bool,
    /// docs/adr/0081 step 4: whether the Go backend prints the element codec
    /// from its plan, so the collection reads the `<sce:index-by>` field of an
    /// element through its method. `false` on every other backend, for an
    /// element that is no codec, and when the element document is not in hand.
    pub element_go_printed: bool,
}

/// SCE Protocol-Synthesis RFC §synth-5-P — what a queue's two
/// [`crate::forge::model::CapacitySource`] elements resolved to for the target
/// machine. `None` for an element the document does not write, or whose
/// deploy key names another machine than the one being compiled (the
/// document was designed for that machine; its own compile resolves it).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueueResolution {
    /// `<sce:bounded>` capacity. `None` for `segmented` and `intrusive`
    /// storage, which have none.
    pub capacity: Option<u32>,
    /// `<sce:participants>` count.
    pub participants: Option<u32>,
    /// `platform.atomic_rmw_width` of the target machine, in bits (0, 32 or 64).
    /// `None` when the deploy states none. Consumed by the C11 backend, whose
    /// atomics are the platform's own and cannot be asserted about by the
    /// generated code (RFC §synth-5-P, Counter width).
    pub atomic_rmw_width: Option<u32>,
    /// The build target triple of the device the machine is on (`devices.<d>.target`), when the
    /// deploy names one. The backends read what atomics the target has from it
    /// ([`crate::target_atomics::rmw_width`]): the Rust one refuses a stated `atomic_rmw_width` that
    /// disagrees with it, the C11 one takes it when none is stated and refuses a stated width above it.
    pub target: Option<String>,
    /// `platform.core_count` of the target machine. With an
    /// `atomic_rmw_width` of 0 only one core is supported.
    pub core_count: Option<u32>,
    /// `machines.<m>.queues.<q>.min_wrap_ops`: the longest delay, in
    /// operations, the design relies on.
    pub min_wrap_ops: Option<u64>,
    /// `platform.class` of the target machine. The `no-alloc` profile of the
    /// RFC is the `mcu` class (no heap, no general-purpose OS): a `segmented`
    /// queue, which allocates, is refused on it
    /// (`queue/segmented-needs-alloc`).
    pub platform_class: Option<crate::platform_class::PlatformClass>,
    /// `machines.<m>.queues.<q>.placement`: where each side runs. `None` when
    /// the deploy states none, in which case the placement checks are silent.
    pub placement: Option<crate::platform_class::QueuePlacement>,
    /// What of the element document the Swift emitter does not write: a queue holds its element by
    /// the type that document is generated as, so a document Swift refuses (or one that is not a
    /// codec) leaves the queue naming a type that is not there. `None` for an element it writes, and
    /// when the element document is not in hand (a single-document compile).
    pub element_swift_unlowered: Option<String>,
}

/// ADR 0062 — what a broadcast log's generated module needs of the build and its
/// document does not say. The document-set compile reads each from where it is:
/// the element's size from the element document, the retention from the
/// document or from the deploy, the element's shape from its codec, and the
/// atomics of the target and the pause the design relies on from the deploy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BroadcastLogResolution {
    /// The retention, in entries. A literal `<sce:retention entries="N"/>` is
    /// carried through; a `source="deploy"` key resolves to the limit
    /// `machines.<machine>.limits.<limit>` of the target machine. `None` for a
    /// deploy key the set cannot resolve: it was compiled with no deploy or no
    /// target machine, or the key names another machine than the one compiled
    /// (the document was written for that machine, and its own compile
    /// resolves it).
    pub retention: Option<u32>,
    /// The most bytes any value of the element encodes to
    /// ([`crate::forge::codec_size::largest_encoded_bytes`]): what a slot's words are
    /// sized from.
    pub element_max_bytes: u64,
    /// The shape of the element's codec, as facts. Whether a language's template
    /// can hold an element of that shape is that language's decision
    /// ([`BroadcastLogElementFacts::refusal_for`]), made where the document is
    /// rendered and not where the facts are read.
    pub element: BroadcastLogElementFacts,
    /// `platform.atomic_rmw_width` of the target machine, in bits (0, 32 or 64), when
    /// the deploy states one. With [`Self::target`] it decides which row of the
    /// Rust, C11 and C++ runtime the module is generated over: the 64-bit row where
    /// the widest read-modify-write atomic is 64 bits or nothing is said, and the
    /// narrow row (a 32-bit stamp) below that. Read by the Rust, C11 and C++
    /// renderers only.
    pub atomic_rmw_width: Option<u32>,
    /// The build target triple of the device the machine is on
    /// (`devices.<d>.target`), when the deploy names one; the generator reads what
    /// atomics it has from [`crate::target_atomics::rmw_width`], as it does for a queue.
    pub target: Option<String>,
    /// `machines.<m>.queues.<log>.min_wrap_ops`: the longest pause in publishes the
    /// design relies on, which a narrow row's stamp must cover
    /// ([`crate::forge::model::broadcast_log_longest_pause_ops`]).
    pub min_wrap_ops: Option<u64>,
}

/// What the document-set compile reads of a broadcast log's element codec that
/// bears on how a template stores it, stated as facts of the codec and not as any
/// language's verdict on them. What the element's wire form does not carry and its
/// signature asks the caller for (the flag inputs, and a variant's tag) is the
/// element's **context**: the log stores it in the slot beside the bytes, so that
/// every reader decodes an entry under what it was published under (ADR 0062
/// section 4, "Caller inputs are part of the element"). What a language may still
/// refuse is a codec its emitter does not write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BroadcastLogElementFacts {
    /// The flag inputs the element's `encode` and `decode` take from the caller,
    /// by name, in the order of the codec's signature. Empty when it takes none.
    /// Each is one bit: the parser refuses a wider flag input, and a widening
    /// would have to carry its width here before a template read it.
    pub caller_flag_inputs: Vec<String>,
    /// The flag inputs among [`Self::caller_flag_inputs`] that the element's
    /// value says itself (ADR 0065 §6 R4a). Its decode still takes them, so the
    /// log stores them, but an encode through the source interface takes none
    /// of them: a log in such a language derives them from the element when it
    /// publishes, and its caller does not give them.
    pub said_flag_inputs: Vec<String>,
    /// The flag inputs among [`Self::caller_flag_inputs`] that the element's
    /// value says in some of its values only (ADR 0065 §6 R4e): an encode
    /// through the source interface takes none of them either, and the value
    /// says nothing of one in the others. A log stores what the value says where
    /// it says it and what the caller gives where it does not, so the caller
    /// still gives them.
    pub partly_said_flag_inputs: Vec<String>,
    /// The flag inputs among [`Self::said_flag_inputs`] that the element's
    /// value says by its own elements: the one field gated on the input alone
    /// is there, or the arm of the group the input decides sets it (ADR 0065
    /// §6 R4a, R4b). The others it says through a codec it holds. A language
    /// whose printed element declares a reader of a said input only for these
    /// (Go) reads no other off the element.
    pub said_by_own_elements: Vec<String>,
    /// The element is a variant whose tag the caller supplies, because the wire
    /// form carries no tag field. The tag is a `u8` on decode.
    pub caller_variant_tag: bool,
    /// The id of an entry of the CBOR map that holds a bounded list of records
    /// (docs/adr/0085, Landing order step 3a), or `None` for a map with none: a
    /// language whose codec template does not write the array
    /// ([`crate::forge::cbor_codec::lowers_record_list`]) generates no element type for
    /// the log to name.
    pub cbor_record_list_entry: Option<String>,
    /// Why the Swift codec emitter does not write the element's codec, as the sentence
    /// `generate` refuses that codec with (`codec 'x': a flag input has no Swift lowering
    /// yet`), or `None` for a codec it writes. Read from
    /// `forge::swift_codec_unlowered::swift_codec_unlowered`, the one answer a validator that imports the
    /// codec reads too, and not decided again here: the Swift log is generated over the unit
    /// that emitter writes, so an element it does not write is an element the log cannot name.
    pub swift_unlowered: Option<String>,
}

impl BroadcastLogElementFacts {
    /// The words of an entry that hold the element's context, for words of
    /// `word_bits` bits: the flag inputs, one bit each in declaration order and
    /// `ceil(n / word_bits)` words of them, and then, when the variant takes its
    /// tag from the caller, one word that holds the tag. Zero for an element that
    /// asks its caller for nothing, whose entry is the length word and the bytes.
    pub fn context_words(&self, word_bits: u32) -> u32 {
        self.flag_words(word_bits) + u32::from(self.caller_variant_tag)
    }

    /// The words of the context that hold flag inputs (see
    /// [`Self::context_words`]).
    pub fn flag_words(&self, word_bits: u32) -> u32 {
        (self.caller_flag_inputs.len() as u32).div_ceil(word_bits)
    }

    /// Why the template of `language` cannot store an element of this shape, or
    /// `None` when it can.
    ///
    /// What a caller must give is not a refusal: every broadcast-log template
    /// stores it with the entry ([`Self::context_words`],
    /// [`crate::forge::codegen_matrix::BROADCAST_LOG_BACKENDS`]). Nor is a CBOR text or
    /// byte-string entry: it carries its bound in its type or is refused at it
    /// (docs/adr/0101, section 1.3), so the decode of every language that copies
    /// it holds it, and Rust, whose decode borrows the buffer, copies it into the
    /// owned mirror `{Name}Owned<S>`, which every map with such an entry has
    /// ([`crate::forge::cbor_codec::rust_owned_mirror`]). What is left is a codec the
    /// language's emitter does not write: Swift's is decided by its codec emitter,
    /// which refuses the element when it does not write the codec
    /// ([`Self::swift_unlowered`]) and stores the context of one it writes, and a
    /// language whose codec template does not write a list of records refuses an
    /// element that holds one ([`Self::cbor_record_list_entry`]).
    pub fn refusal_for(&self, language: crate::language::Language) -> Option<String> {
        use crate::language::Language;
        // The Swift log is written over the unit the Swift codec emitter writes, so a codec
        // that emitter does not lower is refused first and by its own sentence, which names the
        // codec and the construct (a flag input, a variant, an encoding, a bit field).
        if let (Language::Swift, Some(why)) = (language, &self.swift_unlowered) {
            return Some(why.clone());
        }
        // A language whose codec template does not write a list of records
        // refuses the element's codec by name, so the log has no type to name.
        if let Some(entry) = &self.cbor_record_list_entry {
            if !crate::forge::cbor_codec::lowers_record_list(language) {
                let language_name = crate::forge::codegen_matrix::language_wire_name(language);
                return Some(format!(
                    "its CBOR entry '{entry}' holds a list of records, which the \
                     {language_name} codec does not lower yet"
                ));
            }
        }
        None
    }
}
