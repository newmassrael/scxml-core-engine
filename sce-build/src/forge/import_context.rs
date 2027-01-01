// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An import of a forge document as every backend reads it: the unit it names in
//! each target language, and what the imported document declares, resolved once
//! where the import is validated.

use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::model::{
    AlgorithmModel, AlgorithmStmt, BitSize, CodecField, CodecModel, EntryType, SceType,
};
use crate::forge::printed_form::PrintedCodec;

/// The least value of a codec's parts as a parent that holds them reads it
/// (`{Codec}Parts::VACANT`, docs/adr/0180, amendment of 2026-12-13): that the
/// codec's generation prints one, and the tag of the arm of its variant it
/// holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VacantParts {
    /// The tag of the arm the value holds, where the codec has a variant.
    pub arm_tag: Option<u64>,
}

/// One variant of an imported enum as a content line writes it
/// (docs/adr/0015): the text the enum document gives it and the carrier value it
/// stands for.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EnumText {
    pub text: String,
    pub value: i128,
}

/// An arm of an imported codec's variant whose body codec presents nothing, no
/// field and no variant of its own (docs/adr/0065 §6 R6a): the tag that
/// selects it, and the name of the body codec's document, which every backend
/// names the codec's types after, so a printer can make the entry a gate on a
/// chain names, whose identifier is all of its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmptyArm {
    /// The tag the arm is chosen by.
    pub value: u64,
    /// The name of the document of the arm's body codec.
    pub document_name: String,
}

/// An arm of an imported variant codec and the document of its body: the codec
/// an arm of the importer holds where the importer's tag names that arm
/// (docs/adr/0100 §1.2, a dispatch inside the tag at a known arm). `value` is
/// `None` for the `<sce:default>` arm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmDocument {
    /// The tag the arm is chosen by; `None` for the default arm.
    pub value: Option<u64>,
    /// The name of the document of the arm's body codec.
    pub document_name: String,
    /// Whether the arm's body codec presents nothing, no field and no variant
    /// of its own (as [`EmptyArm`] says of an arm with a tag): an entry the
    /// arm reads frames no byte after its tag's carrier, which the encoding of
    /// a chain's known identity is judged by (docs/adr/0199, amendment of
    /// 2026-12-10).
    pub presents_nothing: bool,
    /// Each flag-input of the arm's body codec that the importer binds to a
    /// flag-input of its own (`<sce:flag-bind input source>`, `source` an
    /// input's name): what a chain that writes the arm's body from a kept field
    /// hands the body (docs/adr/0180, amendment of 2026-12-18).
    pub forwarded: Vec<ForwardedInput>,
}

/// A flag-input of the body codec of an arm that the importer binds to a
/// flag-input of its own ([`ArmDocument::forwarded`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardedInput {
    /// The body codec's flag-input.
    pub input: String,
    /// The importer's flag-input it is bound to.
    pub from: String,
    /// Whether the body's value says the input (docs/adr/0065 §6 R4a), its
    /// write then taking no argument for it.
    pub said: bool,
}

/// A list field of an imported codec and the codec of its entries
/// (docs/adr/0111, D1): what a link row that raises an event for each entry of
/// the list types the entry by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecList {
    /// The id of the list field (`<sce:repeat id>`).
    pub field: String,
    /// The name of the document of the codec its entries are.
    pub document_name: String,
    /// Whether that codec's Rust value borrows the frame it is decoded from.
    pub borrowed: bool,
}

/// One `<sce:arm>` of an imported variant codec, as the codec that imports
/// it reads it: to derive the bits of its own carrier from the arm a value
/// holds, and to name the arm a decode takes when no tag is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvertedArm {
    /// The import alias the imported codec names the arm's body by; its
    /// PascalCase is the arm's variant.
    pub body_alias: String,
    /// The tag the arm is chosen by.
    pub value: u64,
    /// Whether the arm is the imported codec's `default="true"` arm.
    pub is_default: bool,
    /// The build feature the arm is compiled under (docs/adr/0072), which
    /// a backend that drops the arm from a build without the feature drops
    /// the importer's mention of it under too.
    pub feature: Option<String>,
}

/// The imports of `imports` a unit prints the line of, each line once: two
/// imports of one document under two aliases, as two uses that read their
/// body by different dispatched flags make, name it by one line, which Rust
/// refuses twice (E0252) and Go refuses twice too. The first import of each
/// line is kept, in order; an import that prints no line is kept as it is.
/// Every lane's import printing reads its imports through this.
pub fn import_lines<'a>(
    imports: impl IntoIterator<Item = &'a ImportContext>,
) -> Vec<&'a ImportContext> {
    let mut lines = std::collections::BTreeSet::new();
    imports
        .into_iter()
        .filter(|imp| imp.include_stmt.is_empty() || lines.insert(imp.include_stmt.as_str()))
        .collect()
}

/// `forge::generator::import_features` of the imports of `m` whose aliases are `aliases`: the
/// one reading of which builds a codec's document uses an import in, which
/// the gate of the module a set compiles each codec in is made of too
/// (`crate::forge::shared_chain_bodies::module_gates`).
pub fn import_features_by_alias<'a>(
    m: &CodecModel,
    aliases: impl IntoIterator<Item = &'a str>,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut out = std::collections::BTreeMap::new();
    let every_build = crate::forge::import_use::codec_names_in_every_build(m);
    let arms = m.variant.iter().flat_map(|v| {
        v.arms
            .iter()
            .chain(v.default_arm.iter())
            .map(|arm| (arm.body_alias.as_str(), arm.feature.as_deref()))
    });
    let bodies = m.fields.iter().flat_map(|f| match &f.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission.known.as_slice(),
        _ => &[],
    });
    let gated: Vec<(&str, Option<&str>)> = arms
        .chain(bodies.filter_map(|known| {
            known
                .body
                .as_deref()
                .map(|body| (body, known.feature.as_deref()))
        }))
        .collect();
    for alias in aliases {
        if every_build.contains(alias) {
            continue;
        }
        let features: std::collections::BTreeSet<String> = gated
            .iter()
            .filter(|(gated, _)| *gated == alias)
            .filter_map(|(_, feature)| feature.map(str::to_string))
            .collect();
        if !features.is_empty() {
            out.insert(alias.to_string(), features);
        }
    }
    out
}

/// The element a bounded collection holds, as an algorithm that walks the
/// collection reads each item: read from the element's own document, once,
/// where the collection is imported.
#[derive(Debug, Clone)]
pub struct CollectionElement {
    /// The file the element document was read from: an input of every compile
    /// that reads the element, listed among its dependencies.
    pub path: std::path::PathBuf,
    /// Each field of the element: its id, its type and its C11 length sibling.
    pub fields: crate::compile_options::ElementFieldSchema,
    /// Whether the backend of the compile presents each field through an
    /// accessor: a codec the C++ or the Kotlin backend prints from its plan
    /// (docs/adr/0081 step 4).
    pub by_accessor: bool,
    /// On a Go compile, what a reader knows of an element the Go backend prints
    /// from its plan, which reads each field as the codec presents it; `None`
    /// on any other backend and for an element Go does not print.
    pub go: Option<PrintedCodec>,
    /// The bound the element's document states of each of its byte and text
    /// fields, by id, with the limit that names it where one does: the most
    /// bytes the field of an item read from the collection holds. A field the
    /// document bounds by nothing has none.
    pub bounds: std::collections::BTreeMap<String, crate::forge::value_type::Bound>,
}

impl CollectionElement {
    /// The element as a record of the one value type, each field typed as its
    /// document declares it and a byte or text field bounded as the document
    /// bounds it: the place an item over the collection is, whose fields an
    /// algorithm reads (`TypeCtx::declared_place`), its enums named by the
    /// aliases `imports` names them by. A byte or text field the document
    /// bounds by nothing has no type of the grammar and is left out, as is a
    /// field a printed Go element answers no reader (`PrintedCodec::reads`),
    /// which no item has.
    pub fn record(&self, imports: &[ImportContext]) -> crate::forge::value_type::ScopedRecord {
        use crate::forge::value_type::ValueType;
        let fields = self
            .fields
            .iter()
            .filter(|(id, _, _)| match &self.go {
                Some(printed) => printed.reads(id),
                None => true,
            })
            .filter_map(|(id, ty, _)| {
                let bound = || self.bounds.get(id).cloned();
                let typed = match ty {
                    SceType::String => ValueType::Text { max: bound()? },
                    SceType::Bytes => ValueType::Bytes { max: bound()? },
                    other => ValueType::Scalar(enum_named_here(other, imports)),
                };
                Some((id.clone(), typed))
            })
            .collect();
        crate::forge::value_type::ScopedRecord {
            identity: self.path.display().to_string(),
            fields,
            ..crate::forge::value_type::ScopedRecord::default()
        }
    }
}

/// Template-ready import context for a single `<sce:import>`.
/// Per-language data is computed here; templates consume it directly.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportContext {
    /// Alias from `<sce:import as="...">`.
    pub alias: String,
    /// The imported document's own name — what a diagnostic calls it when
    /// it names the document rather than the alias the importer gave it.
    /// The file stem until the imported document is parsed, then its
    /// `name` (see `validate_and_enrich_imports`).
    ///
    /// ⚠ Without it, cross-codec refusals filled their `embedded_codec`
    /// slot with the alias, so a message read "import 'x' (codec 'x')"
    /// whatever codec `x` named.
    pub document_name: String,
    /// 1-based row of the `<sce:import>` element, so a refusal of the
    /// import as a whole — an input it leaves unbound — names its row.
    /// Not template context.
    #[serde(skip)]
    pub line: Option<u32>,
    /// Kind name (e.g., "codec", "transform").
    pub kind: String,
    /// PascalCase type name for the imported struct/class (stateful kinds).
    pub type_name: String,
    /// Language-specific include/import statement (full line).
    pub include_stmt: String,
    /// Whether this kind is stateful (needs member variable).
    pub is_stateful: bool,
    /// The member a procedure or a validator holds the unit of a stateful
    /// import in: the alias under the variables' prefix
    /// (`forge::generator::procedure_member`), read through `forge::generator::held_import`.
    pub member_name: String,
    /// Language-specific member type string (may differ from type_name for C++).
    pub member_type: String,
    /// Namespace/package for the imported kind (language-specific).
    pub namespace: String,
    /// Rust only: the path of the module the imported unit is, which a line
    /// that brings in another item of the unit names it through
    /// (`use <module>::<Type>Owned;`): `super::<snake>`, or the module the
    /// build names for the document (docs/adr/0174, D1). Written by
    /// [`crate::forge::import_identity::forge_import_identity`] beside the import line, so no line of the unit
    /// spells the path itself. Empty on every other lane.
    pub module: String,
    /// The check that holds the unit of an import the build names by its path
    /// to the document this one was generated against (docs/adr/0174, D2), on
    /// a lane whose import block holds nothing but imports: Go's, whose
    /// `import ( ... )` takes import specs alone, so the check is a
    /// declaration a template writes after the block. Written by
    /// [`crate::forge::extern_unit::guarded`]. Empty for an import the build
    /// names no path for, and on every other lane, whose check stands beside
    /// the import line in [`Self::include_stmt`].
    pub extern_check: String,
    /// For stateless kinds: the qualified function call expression that replaces
    /// the alias in expressions. E.g., for C++ transform import:
    /// `"SCE::Generated::TransformTemperature::computeTemperature"`.
    /// Empty for stateful kinds (use member access) or when not yet resolved.
    pub qualified_call: String,

    /// For stateless kinds: parameter types in positional order. For condition
    /// imports the parameters are the model's inputs; for transform imports
    /// they are the inputs; for lookup imports, a single input.
    ///
    /// Populated by `validate_and_enrich_imports` from the parsed imported
    /// ForgeDocument. Consumed by `forge::type_ctx` builders when constructing
    /// the TypeCtx for a kind that imports this alias — the inferred function
    /// signature flows into `TypeCtx::funcs`.
    ///
    /// Empty for stateful kinds and for stateless kinds before enrichment.
    /// Skipped in serialization — templates do not read this field.
    #[serde(skip)]
    pub param_types: Vec<SceType>,

    /// For an imported algorithm: the bound each parameter states of the text
    /// or byte string it takes, by position, `None` at one that states none
    /// (docs/adr/0192, D3), which each argument of a call is held to. Empty for
    /// every other import. Not template context.
    #[serde(skip)]
    pub param_bounds: Vec<Option<crate::forge::value_type::Bound>>,

    /// For an imported algorithm: which of its slots hold a regular expression
    /// supplied at run time (docs/adr/0149, D3,
    /// [`crate::forge::types::FuncSig::regexps`]). None for every other import.
    /// Not template context.
    #[serde(skip)]
    pub regexps: crate::forge::regexp_value::RegexpSlots,

    /// For stateless kinds: return type of the imported function. Transform →
    /// first output type (or `None` for multi-output); Condition → `Bool`;
    /// Lookup → output type. `None` for stateful kinds or unresolved imports.
    #[serde(skip)]
    pub ret_type: Option<SceType>,

    /// For an imported algorithm whose signature takes or returns a
    /// `list<T>`: why a caller that is handed no list slot cannot call it (e.g.
    /// "returns `list<int64>`"). `None` for every other import. Where the backend
    /// hands a list from one algorithm to another, the slots ride in
    /// [`Self::record_slots`], which another algorithm's body calls it through
    /// (SCE_FORGE.md §4.12, "Where a list crosses").
    ///
    /// ⚠ The list slot is deliberately NOT in `param_types` / `ret_type`: an
    /// `InferredType::Unknown` there reads as "not judged" and the call would
    /// pass unchecked, and an emptied parameter list reads as zero-arity. A
    /// caller refuses from this reason instead.
    #[serde(skip)]
    pub host_only: Option<String>,

    /// For an imported algorithm that returns a text or a byte string: the
    /// kind of the value and its bound, which a call of it from an algorithm's
    /// body is judged and lowered by (docs/adr/0210, D4,
    /// [`crate::forge::buffer_call`]). Read from the callee's document alone,
    /// alike for every backend. `None` for every other import.
    #[serde(skip)]
    pub returned_buffer: Option<crate::forge::buffer_call::ReturnedBuffer>,

    /// For an imported algorithm that writes the text or the byte string it
    /// returns into a destination its caller holds, on a backend where the
    /// one such destination a document hands it is a buffer of an algorithm's
    /// body (docs/adr/0210, "Consequences"): why a document that is no
    /// algorithm, and so declares no buffer, cannot call it. `None` for every
    /// other import and backend.
    #[serde(skip)]
    pub destination_only: Option<String>,

    /// For an imported algorithm that declares `may-fail` (SCE_FORGE.md
    /// §3.4.1): its call hands a failure in place of a value, which only a
    /// `may-fail` algorithm's body receives and passes on. `false` for
    /// every other import.
    #[serde(skip)]
    pub may_fail: bool,

    /// For an imported algorithm that is evaluated at build (docs/adr/0231,
    /// D1): one that an algorithm evaluated at build may call, since its Rust
    /// is a `const fn` too. `false` for every other import.
    #[serde(skip)]
    pub evaluated_at_build: bool,

    /// For an imported algorithm that takes its caller's map seed: it is lent
    /// no map and returns none, and builds one or calls an algorithm that
    /// takes one, the fixed point over the algorithms its calls reach
    /// (docs/adr/0108, D8, [`crate::forge::static_imports::takes_map_seed`]).
    /// Each call hands it a seed derived from the caller's. `false` for every
    /// other import.
    #[serde(skip)]
    pub takes_map_seed: bool,

    /// For an imported algorithm: what a call of it costs, its term over its
    /// parameters' lengths (docs/adr/0169, D2 item 5); for an imported event
    /// schema: the length of each field of a record of it, which the cost of
    /// an operation on the field is a term of. Read from the imported
    /// document and the documents it imports in turn, alike for every backend
    /// ([`crate::forge::cost_term::document_cost`]). `None` for every other
    /// import.
    #[serde(skip)]
    pub cost: Option<crate::forge::cost_term::ImportCost>,
    /// For an imported algorithm whose C11 function takes a `<symbol>_work_t`
    /// (docs/adr/0082, sections 7 and 8,
    /// [`crate::forge::static_imports::holds_work`]): it builds working lists,
    /// beside what it returns or beside no destination, takes a list whole from
    /// a call, or calls an algorithm that holds work. A C11 caller holds that
    /// struct for it, beside the destination where it takes its list whole and
    /// in its own work for any other call (`forge::generator::c11_called_with_work`). `false`
    /// for every other import.
    #[serde(skip)]
    pub holds_work: bool,
    /// For an imported algorithm a C11 body calls: it builds the record, the
    /// union or the optional record it returns where its caller's place
    /// stands, a local of its own built there from its declaration
    /// ([`crate::forge::built_in_place::c11_returned_in_place`]) or the call it returns whole handed that
    /// place on to an algorithm that does, the fixed point over the algorithms
    /// its returns reach ([`crate::forge::static_imports::c11_builds_in_place`]).
    /// A call of it must hand it a place: one made for nothing but its failure,
    /// which hands none, is refused (`codegen/c11-unkept-value-has-no-place`,
    /// docs/adr/0175, D11). The return as the algorithm writes it where it
    /// does so; `None` for every other import.
    #[serde(skip)]
    pub c11_builds_in_place: Option<String>,

    /// For an import the renderer holds to judge the body against but no
    /// backend's code spells, so that no include, `use` or import line names
    /// it ([`build_template_imports`]); `false` for every other import. Three
    /// imports are held so:
    ///
    /// * an enum the document names only as the tag of a union local it builds
    ///   ([`crate::forge::import_use::tag_only_aliases`]): the tag's literal is
    ///   judged against it, and the local is built as a case of the union's
    ///   own unit, which names its tag's enum itself ([`crate::forge::algorithm_types::algorithm_union_case`]);
    /// * a record that a list field of a record the algorithm holds holds the
    ///   elements of, and that no expression names
    ///   (`forge::generator::listed_element_records`): an item over the list is typed as a
    ///   record of it, and the code walks, measures and lends the list without
    ///   writing the element's type;
    /// * a codec a chain writes the body of an identity it keeps from a field
    ///   of its own by (docs/adr/0180, amendment of 2026-12-18): the writer
    ///   names it by its module's path, and the codec's value, view and
    ///   storage hold none of it.
    #[serde(skip)]
    pub unspelled: bool,

    /// For an imported algorithm or enum, when the generation is for Swift: what of it
    /// the Swift backend does not write (`None` when it writes all of it), read where
    /// it is and, for an algorithm, through the algorithms it calls in turn. A caller
    /// is refused for it, since the unit its call or its type names is not written.
    #[serde(skip)]
    pub swift_unlowered: Option<String>,

    /// For stateful kinds: member fields exposed to user expressions as
    /// `alias_.field_name` (or equivalent member access syntax). Each entry
    /// maps a field name (as seen in the user's SCXML expression) to its
    /// concrete SceType. Empty for stateless kinds and unresolved imports.
    ///
    /// Populated by `validate_and_enrich_imports` from the imported
    /// ForgeDocument's kind-specific field list (e.g. `CodecModel.fields`,
    /// `ValidatorModel.inputs`, `FilterModel.output` + `FilterModel.input`).
    #[serde(skip)]
    pub member_field_types: Vec<(String, SceType)>,

    /// For stateful kinds: member method signatures, keyed by qualified
    /// `"{alias}.{method}"` name. Each entry carries parameter types and a
    /// return type so that `infer_types` can propagate return types through
    /// member-call expressions like `frame.encode()`.
    ///
    /// Populated by `validate_and_enrich_imports` from the imported
    /// ForgeDocument's kind-specific method inventory (e.g. Codec →
    /// `encode()` returns `Bytes`). Only instance methods are registered
    /// here; static factory methods like `decode(raw)` are type-level calls
    /// and do not appear as `alias.method()` in user expressions.
    #[serde(skip)]
    pub member_method_sigs: Vec<(String, Vec<SceType>, SceType)>,
    /// Go-only initialization expression for a stateful import in the
    /// procedure's `newPolicy()` constructor. Empty when zero-value
    /// initialization is correct (e.g. codec — pure-data struct, all
    /// fields zero-init OK), non-empty when the imported kind requires
    /// an explicit constructor call (e.g. filter — internal pointer to
    /// the runtime state needs `New<Pascal>()` to allocate).
    ///
    /// Other backends never read this field: cpp uses `{{ member_name }}{}`
    /// brace-init; rust uses `{{ member_type }}::new()`; python/kotlin
    /// invoke `{{ member_type }}()` unconditionally; C11 zero-inits the
    /// state struct and the kind's update function lazy-initializes its
    /// internal slot on first call. Skipped in serialization for non-Go
    /// templates so they never see a stray `go_init_expr` key.
    #[serde(rename = "go_init_expr", skip_serializing_if = "String::is_empty")]
    pub go_init_expr: String,

    /// For codec imports: the largest frame this node's encode of the imported
    /// codec writes, or why it has none
    /// ([`crate::forge::codec_size::Measure::WRITTEN`]): the codec's one size,
    /// each byte string and list at what the node's storing form holds
    /// (docs/adr/0077 §7). What a codec that holds the import sizes its own
    /// largest frame by, what a generated `MAX_ENCODED_BYTES` and a transmit
    /// buffer state, and what a link's transmit pool is held to. A bound, never
    /// a figure to start a buffer at: a codec with no largest frame answers the
    /// refusal, and nothing is stated or reserved for it. `None` for non-codec
    /// imports and for a codec import no enrichment read.
    #[serde(skip)]
    pub codec_largest_written_bytes: Option<Result<u64, crate::forge::codec_size::Unbounded>>,

    /// For codec imports: the largest frame of the imported codec a decode on
    /// this node accepts, counted as [`Self::codec_largest_written_bytes`] is
    /// but with each VLE at the nine bytes of its longest ZInt and each QUIC
    /// integer at eight ([`crate::forge::codec_size::Measure::RECEIVED`]): a
    /// peer may pad one past the minimal encoding the encode writes. Read where
    /// a received frame is held before it is decoded (a link's receive pool).
    /// `None` exactly where `codec_largest_written_bytes` is.
    #[serde(skip)]
    pub codec_largest_received_bytes: Option<Result<u64, crate::forge::codec_size::Unbounded>>,

    /// For codec imports: the imported codec with each of its own imports
    /// resolved, the tree [`crate::forge::codec_size`] sizes it by and
    /// [`crate::forge::cross_plan`] reads it by, so a parent that crosses
    /// the import as an arm a build leaves out prints its crossing from the
    /// one model the import's read is printed from (docs/adr/0072, amendment
    /// of 2026-12-15). `None` for non-codec imports and for a codec import
    /// whose document did not parse during enrichment.
    #[serde(skip)]
    pub codec_sized: Option<std::sync::Arc<crate::forge::codec_size::SizedCodec>>,

    /// For codec imports: the imported codec's FIRST `<sce:flags>`-
    /// bearing field at `byte_offset = 0` — captured as `(field_id,
    /// flag_layout)`. Used by the RFC §synth-5-B peek-byte
    /// peek-byte cross-codec validator: when the parent variant
    /// declares `<sce:peek-byte>`, every arm body codec must declare
    /// each peek-byte flag identically (name + bit + width) on its
    /// own header byte (the peeked byte == arm body's first wire
    /// byte). `None` for non-codec imports, for codec imports whose
    /// first field is not a flags carrier at offset 0, and for codec
    /// imports whose model failed to parse during enrichment.
    #[serde(skip)]
    pub codec_first_flags: Option<(String, Vec<crate::forge::model::FlagDef>)>,

    /// For codec imports: the imported codec's fields, as parsed.
    ///
    /// What a parent that reads INSIDE an imported codec needs: a
    /// `<sce:tlv-chain entry-id="…">` names a flag or a field of its entry
    /// codec, which is a fact about that codec and unknowable from the
    /// parent's own document. Empty for non-codec imports and for codec
    /// imports whose model failed to parse during enrichment.
    #[serde(skip)]
    pub codec_fields: Vec<CodecField>,

    /// The imported codec's variant, and its arms whose body presents
    /// nothing: with `codec_fields`, what tells whether the entry a gate on a
    /// chain of it names holds nothing but its identifier
    /// (`codec_roles::named_entry_is_bare`, docs/adr/0065 §6 R6), and what a
    /// printer makes that entry of. `None` and empty for a codec with no
    /// variant and for non-codec imports.
    #[serde(skip)]
    pub codec_variant: Option<crate::forge::model::CodecVariant>,
    #[serde(skip)]
    pub codec_empty_arms: Vec<EmptyArm>,

    /// docs/adr/0100 §1.2: each arm of this codec's variant, the default arm
    /// among them, with the document of its body, which an importer's arm whose
    /// tag names one of them holds. Empty for an import of no variant.
    #[serde(skip)]
    pub codec_arm_documents: Vec<ArmDocument>,

    /// docs/adr/0111, D1: each list field of this codec, with the document of
    /// the codec its entries are, which a link row that raises an event for
    /// each entry types the entry by. Empty for an import of no list.
    #[serde(skip)]
    pub codec_lists: Vec<CodecList>,

    /// docs/adr/0111, amendment of 2026-12-07: for a codec import, the codec's
    /// model as parsed, which a link that frames a stream by this codec's header
    /// reads its length field from ([`crate::forge::link_framing::frame_length`]).
    /// `None` for non-codec imports and for codec imports whose model failed to
    /// parse during enrichment.
    #[serde(skip)]
    pub codec_model: Option<std::sync::Arc<crate::forge::model::CodecModel>>,

    /// For a codec import: the aliases of the enums the codec imports whose set
    /// is open (`sce:strict-variants="false"`), so that a field of one reads a
    /// value from every carrier. A link that frames a stream by this codec's
    /// header reads from it whether the codec's decode can refuse a header
    /// ([`crate::forge::link_framing::HeaderJudge`]). Empty for non-codec
    /// imports, for a codec that imports no open enum, and for codec imports
    /// whose model failed to parse during enrichment.
    #[serde(skip)]
    pub codec_open_enums: Vec<String>,

    /// RFC variant-default-uniformity Go `NewT()` contract: `true` when
    /// the imported codec emits a `NewT()` constructor — either because
    /// any of its fields declares `<sce:flag value=>` (inner-default
    /// branch) or because it carries a variant with `<sce:arm
    /// default="true"/>` (outer-default branch). The Go template
    /// uses this to decide whether the outer codec's own `NewT()` can
    /// call `inner.NewT()` (round-trip-safe) or must fall back to
    /// `&inner.InnerType{}` zero-init (legacy path — inner has no
    /// wire-MID to bake). `false` for non-codec imports and codec
    /// imports whose model failed to parse during enrichment.
    #[serde(skip)]
    pub codec_emits_default_ctor: bool,

    /// Borrowed zero-copy codec round: `true` when the imported codec's
    /// generated Rust struct carries a `<'a>` lifetime parameter —
    /// either because it holds a scalar `Bytes` / `String` field
    /// (decoded as a `&'a [u8]` / `&'a str` view) or because it
    /// transitively embeds / repeats / variant-dispatches a body codec
    /// that does. The parent codec reads this to decide whether a field
    /// of this imported type contributes `<'a>` to the parent's own
    /// struct/decode signature. `false` for non-codec imports and codec
    /// imports whose model failed to parse during enrichment.
    #[serde(skip)]
    pub codec_is_borrowed: bool,

    /// docs/adr/0077 §7: `true` when the Rust tree's `Inline` holds the
    /// imported codec and every codec it holds, each list, byte string and
    /// text of them having a bound or a capacity
    /// (`CodecModel::inline_holds_with`). A parent reads it to know whether
    /// the default profile of the heap-free tier holds the parent. `false` for
    /// non-codec imports and codec imports whose model failed to parse during
    /// enrichment.
    #[serde(skip)]
    pub codec_inline_holds: bool,

    /// docs/adr/0077 §7: `true` when the eager form at the default profile,
    /// `{Codec}In<Lent<'a>>`, holds the imported codec: every list of it and
    /// of every codec it holds has a bound or a capacity, `Lent` borrowing its
    /// bytes and text (`CodecModel::lent_holds_with`). A parent reads it to
    /// know whether to name its own `{Codec}<'a>`. `false` for non-codec
    /// imports and codec imports whose model failed to parse during
    /// enrichment.
    #[serde(skip)]
    pub codec_lent_holds: bool,

    /// docs/adr/0180, D3: `true` when the imported codec's Rust value states its
    /// layout to the runtime's interpreter in the build the generation is for
    /// (`forge::generator::rust_codec_laid_out`): the build generates the tables of its cold
    /// codecs and does not keep the import printed, and a table states every
    /// form of it and of every codec it holds. A parent is a table only where
    /// every codec it holds is laid out, since its table reads each by the
    /// table of its type. `false` for non-codec imports, on every other
    /// backend, and for a build that generates no table.
    #[serde(skip)]
    pub rust_laid_out: bool,

    /// docs/adr/0081 step 4: what a reader knows of the imported codec where
    /// the backend the generation is for prints it from its plan
    /// ([`PrintedCodec`]), so its value presents its elements through
    /// accessors and a parent, a procedure or a validator reads them by call
    /// (`entry.kind()` in C++, `entry.Kind()` in Go), not as members, reads a
    /// number its encode derives through what derives it as the encode does,
    /// and makes a value again by its constructor (`Make{Codec}` in Go). Read
    /// on a C++ and a Go generation. `None` on every other backend, for
    /// non-codec imports, for a codec the C++ backend refuses
    /// ([`Self::cpp_unlowered`]), and for a Go codec that keeps the template's
    /// encode.
    #[serde(skip)]
    pub printed: Option<PrintedCodec>,

    /// For a codec import, when the generation is for C++: what of the codec
    /// the C++ printer does not lower (`forge::generator::cpp_codec_unlowered`,
    /// the first form), read as the codec is generated, its own imports
    /// resolved, so a codec it holds that is refused refuses it too. `None`
    /// for a codec the C++ backend prints, on every other backend, and for
    /// non-codec imports. The document that imports it is refused for it, as
    /// the unit its member names is not written.
    #[serde(skip)]
    pub cpp_unlowered: Option<String>,

    /// docs/adr/0081 step 4: `true` when the generation is for Python and the
    /// Python backend prints the imported codec from its plan, so its module
    /// holds `encode_source` and the `{Codec}Source` it reads, which a printed
    /// parent writes a body of it through. `false` on every other backend, for
    /// non-codec imports, and for a codec the Python backend refuses
    /// ([`Self::python_unlowered`]).
    #[serde(skip)]
    pub python_printed: bool,

    /// For a codec import, when the generation is for Python: what of the
    /// codec the Python printer does not lower
    /// (`forge::generator::python_codec_unlowered`, the first form), read as
    /// the codec is generated, its own imports resolved. `None` for a codec
    /// the Python backend prints, on every other backend, and for non-codec
    /// imports. The document that imports it is refused for it, as the module
    /// its member names is not written.
    #[serde(skip)]
    pub python_unlowered: Option<String>,

    /// docs/adr/0081 step 5: `true` when the Swift backend prints the imported
    /// codec from its plan (`forge::generator::swift_codec_printed`), read as
    /// the codec is generated, its own imports resolved: its value presents
    /// its elements through the protocol `{Codec}Source`, holds no element its
    /// encode derives, and its encode takes no input its value says
    /// (docs/adr/0065 §6 R4a). `false` on every other backend and for
    /// non-codec imports.
    #[serde(skip)]
    pub swift_printed: bool,

    /// docs/adr/0081 step 4: `true` when the generation is for Kotlin and the
    /// Kotlin backend prints the imported codec from its plan, so its file
    /// declares the `{Codec}Source` interface and its companion object
    /// `encodeSource`, which a printed parent writes a body of it through.
    /// `false` on every other backend, for non-codec imports, and for a codec
    /// that keeps the template's encode.
    #[serde(skip)]
    pub kotlin_printed: bool,

    /// docs/adr/0081 step 4: `true` when the generation is for C11 and the C11
    /// backend prints the imported codec from its plan, so its header holds
    /// `{codec}_encode_source`, the table `{codec}_value_source` answers and
    /// the pair `{codec}_source_ref_t` a printed parent presents a body of it
    /// as. `false` on every other backend, for non-codec imports, and for a
    /// codec that keeps the template's encode.
    #[serde(skip)]
    pub c11_printed: bool,

    /// docs/adr/0077 §7: `true` when the imported codec, or a codec it holds,
    /// is given a capacity by the deployment of a tree that holds capacities
    /// (C11), so its decode can answer `CAPACITY_EXCEEDED`. A parent notes that
    /// answer and reads on, answering it after its own refusals. `false` for a
    /// tree that holds none, and for non-codec imports.
    #[serde(skip)]
    pub codec_may_exceed_capacity: bool,

    /// docs/adr/0111, amendment of 2026-12-08: `true` when the generation is
    /// for C11 or C++ and the imported codec has a byte string its decode lends
    /// ([`crate::forge::model::CodecModel::c11_lent_bytes`]), so its header declares the value that
    /// borrows it and the decode into that value, which a link decodes a row's
    /// value by: C11's `{codec}_borrowed_t` and `{codec}_decode_borrowed`, and
    /// C++'s `{Codec}Borrowed` and its `decode` (docs/adr/0233, D9 step 2).
    /// `false` on every other backend and for non-codec imports.
    #[serde(skip)]
    pub decode_lends_bytes: bool,

    /// ADR 0049: `true` when the imported codec's Rust view (`{Codec}View`)
    /// carries a `<'a>` lifetime — [`Self::codec_is_borrowed`] plus any bounded
    /// list, which a view holds as a span of the wire bytes. A parent that
    /// embeds or dispatches to the codec spells its view with the lifetime
    /// when this is set. `false` for non-codec imports.
    #[serde(skip)]
    pub codec_view_is_borrowed: bool,

    /// docs/adr/0195: `true` when no read of the imported codec's Rust view
    /// reaches a `<sce:tlv-chain>` (`CodecModel::reaches_chain_with`), so the
    /// read shows a hook nothing and is one body whatever hook it is handed.
    /// `false` where it reaches one, where the enrichment could not tell, and
    /// for non-codec imports, so a parent whose read is not known to reach
    /// none keeps its read with a hook.
    #[serde(skip)]
    pub codec_view_reaches_no_chain: bool,

    /// ADR 0058: `true` when the imported codec has a source interface
    /// (`{Codec}Source`), which a parent that embeds or lists it reads its
    /// body through. A fact about the imported model and its own imports, so it
    /// does not depend on the document that imports it. `false` for non-codec
    /// imports.
    #[serde(skip)]
    pub codec_has_source: bool,

    /// ADR 0058: `true` when the imported codec's encode can refuse a value, so
    /// that a parent which writes it, and its `encode_to_vec`, can refuse one
    /// too. `false` for non-codec imports.
    #[serde(skip)]
    pub codec_source_can_refuse: bool,

    /// docs/adr/0102, amendment of 2026-12-22: `true` when some value of the
    /// imported codec reads to the end of its frame
    /// ([`crate::forge::codec_end::may_read_to_end`]), so a parent holds each
    /// value of it to reading to no end where another read follows it. A fact
    /// about the imported model and its own imports. `false` for non-codec
    /// imports.
    #[serde(skip)]
    pub codec_may_read_to_end: bool,

    /// docs/adr/0065 §6 R9: the most bytes any value of the imported codec
    /// encodes to, or why it has no such number
    /// ([`crate::forge::codec_size::largest_encoded_bytes`]): its largest frame
    /// as the language bounds it, on every node, which
    /// [`Self::codec_largest_written_bytes`] is at most. What the encoded length
    /// of a body of this codec is bounded by in a parent that counts it
    /// (`sce:length-from`), and the most bytes a call of its encode answers
    /// (docs/adr/0205, D2). A fact about the imported model and its own imports.
    /// `None` for non-codec imports.
    #[serde(skip)]
    pub codec_largest_encoded_bytes: Option<Result<u64, crate::forge::codec_size::Unbounded>>,

    /// ADR 0065 §6 R4a: the flag-inputs of the imported codec its value says
    /// ([`crate::forge::codec_roles::CodecRoles::inputs`]). Its encode takes no
    /// argument for them, and a parent derives a flag bound to one from the
    /// body or the arm. Empty for non-codec imports.
    #[serde(skip)]
    pub codec_says_inputs: Vec<String>,

    /// Those of [`Self::codec_says_inputs`] the value says in some of its values
    /// only (docs/adr/0065 §6 R4e), so reading one answers an `Option`.
    #[serde(skip)]
    pub codec_partly_says_inputs: Vec<String>,

    /// ADR 0058: `true` when the borrowed source of the imported codec
    /// (`{Codec}Parts`) carries a lifetime, which a parent that names it must
    /// name too. `false` for non-codec imports.
    #[serde(skip)]
    pub codec_parts_lifetime: bool,

    /// docs/adr/0180, amendment of 2026-12-13: the least value of the
    /// imported codec's parts (`{Codec}Parts::VACANT`), where its generation
    /// prints one, which a parent's own least value holds where it holds the
    /// codec's parts. `None` where it prints none, and for non-codec imports.
    #[serde(skip)]
    pub codec_parts_vacant: Option<VacantParts>,

    /// Owned→borrowed projection round: this import's *contribution* to a
    /// parent codec's `as_borrowed` fallibility — `true` only when the
    /// import is itself borrowed (a non-borrowed body is deep-cloned
    /// wholesale by the projection, which never fails) AND its own
    /// `{Codec}Owned::as_borrowed` is fallible (it holds a bounded
    /// `<sce:repeat>` / `<sce:tlv-chain>` list, or transitively embeds a
    /// fallible body). The parent reads this both to pick
    /// `_b.as_borrowed()` vs `_b.try_as_borrowed()?` on a field of this
    /// type and to decide whether its own projection returns `Result`.
    /// `false` for non-codec imports and codec imports whose model failed
    /// to parse during enrichment.
    #[serde(skip)]
    pub codec_as_borrowed_fallible: bool,

    /// RFC §synth-5-B parent-tag dispatch: for codec imports whose `<sce:variant>` declares
    /// `tag="parent.<flag>"` (parent-scope tag), the named flag. The
    /// parent codec's cross-doc validator uses this to detect Q-3
    /// derivation conflicts (parent flag has `value=` constant on the
    /// same flag) and Q-6 declaration-order violations (carrier appears
    /// For buffer-pool imports: the imported pool's `<sce:slot-size>`
    /// body (bytes), captured at enrichment time from the parsed
    /// [`crate::forge::model::BufferPoolModel`]. Consumed by the §synth-5-C link↔pool cross-resolver
    /// in `lib.rs::validate_link_pool_framer_resolution` so a link's
    /// `<sce:rx-pool>` / `<sce:tx-pool>` reference can confirm the bound
    /// pool's slot is large enough to hold the framer codec's recursive
    /// largest frame on the pool's side
    /// (`ImportContext::codec_largest_written_bytes`,
    /// `ImportContext::codec_largest_received_bytes`).
    /// `None` for non-buffer-pool imports and for buffer-pool imports
    /// whose model failed to parse during enrichment.
    ///
    /// [`crate::forge::model::BufferPoolModel`]: crate::forge::model::BufferPoolModel
    #[serde(skip)]
    pub buffer_pool_slot_size: Option<u32>,

    /// For buffer-pool imports: the imported pool's `<sce:cache-policy>`,
    /// captured at enrichment time beside its slot size. A link reads it of
    /// the pool its `<sce:rx-pool>` names (docs/adr/0111, amendment of
    /// 2026-12-08): the receive path over the pool is generated for a pool
    /// whose slots a call may fill, which one that maintains a cache is not.
    /// `None` for non-buffer-pool imports and for buffer-pool imports whose
    /// model failed to parse during enrichment.
    #[serde(skip)]
    pub buffer_pool_cache_policy: Option<crate::forge::model::CachePolicy>,

    /// For queue imports: whether the imported document declares `consumers`
    /// `many`, captured at enrichment time from the parsed `QueueModel`.
    /// Consumed by the worker's inbox check
    /// (`worker/inbox-queue-not-single-consumer`, RFC §synth-5-P Migration): a
    /// worker is the only consumer of its inbox, so the queue it names must be
    /// single-consumer. `false` for non-queue imports and for queue imports
    /// whose model failed to parse during enrichment.
    #[serde(skip)]
    pub queue_consumers_many: bool,

    /// For bounded-collection imports: the imported BC's
    /// `<sce:element-type>` body text, captured at enrichment time
    /// from the parsed [`crate::forge::model::BoundedCollectionModel`]. Consumed by the
    /// Item C7 lowering algorithm-over-BC iter emit (RFC §synth-5-A +
    /// §synth-5-L): the C11 backend writes a stack-copy of
    /// the element value via the codec's emitted typedef
    /// (`<element_snake>_t`), so the body's authored `entry.field`
    /// dot-access lowers cleanly without a per-statement
    /// `.` → `->` substitution surface. Other backends derive the
    /// element-type from their own idiomatic accessor (`Option<&T>`
    /// in Rust, `std::optional<T>` in Cpp, etc.) and do not consume
    /// this field. `None` for non-BC imports and for BC imports
    /// whose model failed to parse during enrichment.
    ///
    /// [`crate::forge::model::BoundedCollectionModel`]: crate::forge::model::BoundedCollectionModel
    #[serde(skip)]
    pub bc_element_snake: Option<String>,

    /// For bounded-collection imports: the element the collection holds, read
    /// from the element's own document where the collection's
    /// `<sce:element-type>` names it (`ImportSource::read_element`). What an
    /// algorithm that walks the collection reads each item as, carried on the
    /// import as every other fact of an imported document is, so an item is
    /// typed alike whichever route brought the algorithm to the generator.
    /// `None` for any other import, and for a collection whose element
    /// document is not there: an item over it is then an open record.
    #[serde(skip)]
    pub bc_element: Option<CollectionElement>,

    /// RFC §synth-5-B parent-side variant-dispatch — mirrors the
    /// parent codec's `<sce:variant-dispatch>` declaration on this
    /// import. Codegen reads `embed_dispatch.flag_source` to derive
    /// the parent flag carrier's bit value from the imported variant
    /// codec's active arm at encode time. `None` when the
    /// `<sce:import>` had no `<sce:variant-dispatch>` child — either
    /// the import is non-codec, the imported codec carries no
    /// variant, or the parent author chose the arm explicitly
    /// without wire-level dispatch.
    #[serde(skip)]
    pub embed_dispatch: Option<crate::forge::model::EmbedDispatch>,

    /// RFC parent-tag dispatch: for codec imports whose model declares a
    /// `<sce:variant>`, the variant arm metadata needed for the
    /// parent's encode-side derivation, one [`InvertedArm`] per
    /// `<sce:arm>` in declaration order. `None` for non-codec imports and
    /// for codec imports with no variant.
    #[serde(skip)]
    pub codec_variant_arms_for_inversion: Option<Vec<InvertedArm>>,

    /// RFC parent-tag dispatch: for codec imports whose model declares a
    /// `<sce:variant>`, whether any arm carries `default="true"`.
    /// Used by the cross-doc validator to require either a
    /// `<sce:variant-dispatch>` or a default arm on every variant
    /// import. `None` for non-codec imports and for codec imports
    /// with no variant; `Some(false)` for variant codecs without a
    /// default arm; `Some(true)` for variant codecs with a default arm.
    #[serde(skip)]
    pub codec_variant_has_default_arm: Option<bool>,

    /// ADR 0058: `true` when the imported codec's variant has a catch-all
    /// `<sce:default>` arm, whose tag the value presents. The arms a parent
    /// derives its carrier bits from are the enumerated ones; a catch-all is
    /// one more the parent has to name.
    #[serde(skip)]
    pub codec_variant_has_catch_all: bool,

    /// The build feature the imported codec's catch-all is compiled under,
    /// where a build without it crosses the catch-all (docs/adr/0072,
    /// amendment of 2026-12-15); `None` for one every build holds.
    #[serde(skip)]
    pub codec_variant_catch_all_feature: Option<String>,

    /// Whether a build of the imported codec crosses an arm of its variant
    /// (docs/adr/0072, amendment of 2026-12-15): every form of its value then
    /// holds the crossed arm's alternative, which a parent names too.
    #[serde(skip)]
    pub codec_variant_crosses: bool,

    /// RFC caller-tag variant shape: `true` when the imported codec's
    /// `<sce:variant>` has no `tag=` attribute (caller-tag form).
    /// Parents importing such a leaf MUST supply a `tag: u8` value to
    /// the leaf's decode call — either extracted from the parent's own
    /// flag carrier (when `embed_dispatch` is set) or taken from the
    /// leaf's `default="true"` arm value (no-dispatch case).
    /// `false` for non-codec imports, codec imports without variant,
    /// and codecs with the legacy own-field / parent-scope dispatch.
    #[serde(skip)]
    pub codec_variant_is_caller_tag: bool,

    /// docs/adr/0100 §1.1: for a codec import whose variant dispatches on a
    /// whole field of its own, the partition of that tag, the flags
    /// `tag-except` leaves out resolved. `None` for any other import. A
    /// chain whose entry codec this is reads it to refuse ending on a flag
    /// the tag covers.
    #[serde(skip)]
    pub codec_tag_partition: Option<crate::forge::codec_constraints::TagPartition>,

    /// docs/adr/0100 §5.3: for a codec import with no variant whose last field
    /// is a list that ends before a byte its element names no arm for, the
    /// list's id and the bytes an element of it can begin with, resolved from
    /// the import's own import of the element. What follows the import in the
    /// codec that imports it follows the list, and is judged against them
    /// (`validate_cross_codec_until_unmatched_lists`). `None` for any other
    /// import.
    #[serde(skip)]
    pub codec_ends_unmatched: Option<(String, crate::forge::codec_constraints::ListFirst)>,

    /// For a codec import, when the generation is for a backend that does not
    /// print every construct some backend prints alone
    /// (`forge::generator::prints_every_codec_construct`): the sentence the
    /// backend refuses the imported codec with, for its encoding or for a
    /// construct of it (`forge::generator::codec_unit_refusal`), read as the
    /// codec is generated, its own imports resolved, so a codec it holds that is
    /// refused refuses it too. `None` for a codec the backend writes, on a
    /// backend that prints every construct, and for non-codec imports. The document that imports it is
    /// refused for it (`forge::generator::imported_construct_refusal`).
    #[serde(skip)]
    pub construct_refused: Option<String>,

    /// RFC flag inversion: for codec imports whose model declares
    /// `<sce:flag-inputs>`, the imported leaf's declared input list.
    /// Captured at enrichment time from the parsed `CodecModel`.
    /// Cross-doc validator uses this to confirm every leaf-declared
    /// input is bound exactly once via the parent's authored
    /// `<sce:flag-bind>` directives (see [`flag_binds`]). Empty when
    /// the imported leaf declares no flag-inputs.
    ///
    /// [`flag_binds`]: ImportContext::flag_binds
    #[serde(skip)]
    pub codec_flag_inputs: Vec<crate::forge::model::FlagInput>,

    /// RFC flag inversion: parent-side bindings authored at this
    /// `<sce:import>` site. Each [`crate::forge::model::FlagBind`] supplies one leaf-declared
    /// input from either a local flags-carrier flag or one of the
    /// parent's own [`crate::forge::model::FlagInput`]s (chain-forwarder). Empty when no
    /// `<sce:flag-bind>` children authored — valid only if the imported
    /// leaf also declares no `<sce:flag-inputs>`.
    ///
    /// [`crate::forge::model::FlagBind`]: crate::forge::model::FlagBind
    /// [`crate::forge::model::FlagInput`]: crate::forge::model::FlagInput
    #[serde(skip)]
    pub flag_binds: Vec<crate::forge::model::FlagBind>,

    /// Enum kind: per-language qualified type name
    /// of an imported `sce:kind="enum"` document. Empty for non-Enum
    /// imports (and for Enum imports before
    /// `validate_and_enrich_imports` enrichment fires). When non-empty,
    /// downstream renderers reference the imported enum by this name:
    ///   * C++   `SCE::Generated::<Pascal>::<Pascal>` — fully-qualified
    ///   * Rust  `<snake>::<Pascal>` — module-qualified
    ///   * Kotlin `<Pascal>` — wildcard import brings the type into scope
    ///   * Go    `<snake>.<Pascal>` — package-qualified
    ///   * Python `<snake>.<Pascal>` — module-qualified
    ///   * C11   `<Pascal>_t` — flat scope, typedef-suffix discriminator
    ///
    /// Read once by [`crate::forge::lang_ctx::LangCtx::new`] and answered by
    /// [`crate::forge::lang_ctx::LangCtx::type_name`], so any render function that walks
    /// `field.sce_type` maps `SceType::Enum(EnumRef { alias })` to the
    /// correct backend syntax without re-implementing the
    /// separator-per-backend matrix.
    #[serde(skip)]
    pub enum_qualified_type: String,
    /// Variant names of an imported `sce:kind="enum"` document, in
    /// declaration order and UNCONVERTED — the source spelling the
    /// author wrote.
    ///
    /// ⚠ Unconverted on purpose. Each backend derives its own identifier
    /// from this via [`crate::forge::enum_naming::variant_ident`], and
    /// storing a pre-converted form here would pick one backend's
    /// spelling for all of them — which is the exact drift the naming
    /// module exists to prevent.
    #[serde(skip)]
    pub enum_variants: Vec<String>,
    /// The text each variant of an imported enum is written as on a content line
    /// (docs/adr/0015) beside the carrier value it stands for, in declaration
    /// order. A content-line codec that reads an entry as this enum carries the
    /// table; no backend's enum type does. Empty for every other import.
    #[serde(skip)]
    pub enum_texts: Vec<EnumText>,
    /// The imported enum document's own `name`, unconverted. Needed
    /// alongside the variants because two backends fold the type name
    /// INTO the variant identifier (Go's `TypeVariant`, C11's
    /// `TYPE_VARIANT`), so the variant alone cannot produce them.
    #[serde(skip)]
    pub enum_source_name: String,
    /// The carrier an imported `sce:kind="enum"` document declares —
    /// `sce:underlying-type`. `None` for every other import kind.
    ///
    /// A codec field of this type is written and read as this type, so
    /// the emission needs it beside the enum's name; deriving it a second
    /// time from the imported document at each codec site is how the two
    /// answers drift.
    #[serde(skip)]
    pub enum_underlying: Option<SceType>,
    /// Whether the imported enum admits a value no variant declares —
    /// `sce:strict-variants="false"`. A closed enum's decode refuses such
    /// a value; an open one carries it, which is what the protocols that
    /// declare one need (a UDS negative-response code an ECU may answer
    /// with outside the table).
    #[serde(skip)]
    pub enum_is_open: bool,
    /// For an imported enum: the function `<alias>.toNumber(value)` is lowered to
    /// in this language, the enum document's own reading of the number a value's
    /// variant declares (`forge::generator::enum_number_symbols`). Empty for every other import.
    #[serde(skip)]
    pub enum_to_number: String,
    /// For an imported enum: the function `<alias>.fromNumber(number)` is lowered
    /// to in this language, the enum document's own reading of the variant a
    /// number declares, or that none does (`forge::generator::enum_number_symbols`). Empty for
    /// every other import.
    #[serde(skip)]
    pub enum_from_number: String,
    /// For an imported `sce:kind="enum"`: the enum as the one type grammar
    /// reads it, each variant with its declared name and number, its underlying
    /// type, and whether it is closed (docs/adr/0086). What a type that holds
    /// the enum is sized by ([`import_type_scope`]). `None` for every other
    /// import.
    #[serde(skip)]
    pub enum_type: Option<crate::forge::value_type::ScopedEnum>,
    /// For an imported `sce:kind="enum"`: the identity of its document
    /// ([`crate::forge::stdlib::identity`]). An enum is its document, whatever
    /// alias a document imports it under (SCE_FORGE.md §4.12), so a field of
    /// another document is told to be of it by this ([`enum_named_here`]). `None`
    /// for every other import.
    #[serde(skip)]
    pub enum_identity: Option<String>,
    /// For an imported `sce:kind="enum"`: the revision of the enum
    /// (`sce:revision`, 1 when it declares none), which is the revision of a
    /// union whose tag is a value of it (docs/adr/0092, section 8.1). `None`
    /// for every other import.
    #[serde(skip)]
    pub enum_revision: Option<u32>,
    /// For an imported `sce:kind="union"`: the union as the one type grammar
    /// reads it, its tag, each case in its tag enum's order and the scope its
    /// own document names the enum and the cases' records in (docs/adr/0092,
    /// section 1.1). What a type that holds the union is sized by
    /// ([`import_type_scope`]). `None` for every other import, and for a union
    /// whose tag's enum cannot be read, which the import pass reports.
    #[serde(skip)]
    pub union_type: Option<crate::forge::value_type::ScopedUnion>,
    /// For an imported transform that reads a field through `previous()`,
    /// its first such read. A stateless import stands for a pure function
    /// the importer calls with its own values, and this transform's
    /// functions also take the values its holder keeps — so a document
    /// that NAMES this import is refused (`compile_forge_from_parsed`), and
    /// one that only declares it is not: an import nothing names emits
    /// nothing. `None` for every other import. Not template context.
    #[serde(skip)]
    pub transform_state_read: Option<crate::forge::previous_value::FirstRead>,
    /// For an imported `sce:kind="event-schema"` each of whose fields is one
    /// entry: the record type an algorithm's `record:<alias>` names. For an
    /// imported codec whose value the backend holds in an algorithm
    /// ([`crate::forge::codec_call::held_value`]): that value, in the type the
    /// codec's own unit declares (docs/adr/0205, D1). `None` for every other
    /// import, for a schema whose field is a composition and for a codec whose
    /// value the backend does not hold ([`Self::record_composed`]).
    #[serde(skip)]
    pub record: Option<RecordImport>,
    /// For an imported `sce:kind="event-schema"`: the record as the one type
    /// grammar reads it, every field of any type and the scope its own document
    /// names types in (docs/adr/0086). What a type that holds the record is
    /// sized by ([`import_type_scope`]). `None` for every other import.
    #[serde(skip)]
    pub record_type: Option<crate::forge::value_type::ScopedRecord>,
    /// For an imported `sce:kind="event-schema"` whose field is a list, a
    /// record or an optional over either: the sentence an algorithm that names
    /// the record is refused by, since no algorithm of this backend holds such
    /// a record yet (docs/adr/0086, section 7.3). For an imported codec, whose
    /// value an algorithm names as `record:<alias>` (docs/adr/0205, D1), the
    /// sentence a backend that does not hold that value refuses it by
    /// ([`crate::forge::codec_call::held_value`]). `None` for every other
    /// import, for a schema whose lists are of numbers or `bool`s on a
    /// backend that holds one ([`RecordImport::lists`]), and for a codec whose
    /// value the backend holds ([`Self::record`]).
    #[serde(skip)]
    pub record_composed: Option<String>,

    /// For an imported algorithm whose signature has a record slot, an
    /// optional slot (docs/adr/0055), a union parameter, or, on a backend that
    /// hands a list across, a list slot: the whole signature, those slots
    /// included. Another algorithm's body calls it through these
    /// (SCE_FORGE.md §4.12 — a record crosses between algorithms that name the
    /// same schema); `host_only` still says why every other caller may not.
    /// `None` for every other import.
    #[serde(skip)]
    pub record_slots: Option<AlgorithmSlots>,

    /// For an imported algorithm with a slot that holds a value of an enum: the
    /// enum each parameter and the return holds, named as the IMPORTING document
    /// names it ([`CalleeEnumSlots`]). What the importing body's enum rule holds an
    /// argument and the value of a call to ([`crate::forge::static_enum`]). `None`
    /// for every other import.
    #[serde(skip)]
    pub enum_slots: Option<CalleeEnumSlots>,
    /// For an imported `sce:kind="test-template"`: what a template that
    /// references it reads of it (docs/SCE_TEST_PROFILE.md §11.4). `None` for
    /// every other import.
    #[serde(skip)]
    pub test_template: Option<TestTemplateImport>,
    /// For an imported `sce:kind="test-component"`: what the tables of a test
    /// configuration that runs it name of it (docs/SCE_TEST_PROFILE.md §11.6,
    /// §12.2). `None` for every other import.
    #[serde(skip)]
    pub test_component: Option<TestComponentImport>,
    /// For an imported `sce:kind="test-port-type"`: the records its `in` list
    /// names, which a configuration's system port of it takes from a recorded
    /// input trace (docs/SCE_TTCN3_LANE.md §10.2). `None` for every other
    /// import.
    #[serde(skip)]
    pub test_port_type: Option<TestPortTypeImport>,
    /// For an imported `sce:kind="feature-model"`: its features in document
    /// order, which the unit of a test suite names with what each requires, so
    /// that a run is held to a world of them (docs/SCE_TEST_PROFILE.md §12.4).
    /// The model writes no unit of its own. Empty for every other import.
    #[serde(skip)]
    pub feature_declarations: Vec<crate::feature_model::FeatureDeclaration>,
}

/// A test port type a configuration declares a system port of, as the
/// configuration's unit reads it (docs/SCE_TEST_PROFILE.md §11.3,
/// docs/SCE_TTCN3_LANE.md §10.2): the records on its `in` and `out` lists, by
/// the aliases its own imports give them, and the scope those imports name
/// them in. A port type writes no unit, so what a configuration needs of it
/// rides here.
#[derive(Debug, Clone)]
pub struct TestPortTypeImport {
    /// The aliases of the event schemas on its `in` list, in document order.
    pub inputs: Vec<String>,
    /// The aliases of the event schemas on its `out` list, in document order,
    /// which a recorder's outputs of a trace are held to (docs/adr/0102,
    /// section 2.6).
    pub outputs: Vec<String>,
    /// The aliases of its message types that are codecs, whose value is the
    /// record view (docs/adr/0102, section 1.1), in document order.
    pub codecs: Vec<String>,
    /// The scope the port type's own imports name its records in.
    pub scope: crate::forge::value_type::TypeScope,
    /// The codec door of each of its codec message types, by the codec's
    /// alias, in document order (docs/adr/0102, section 2.2): planned where the
    /// configuration's backend generates a codec message type
    /// ([`crate::forge::codegen_matrix::CODEC_MESSAGE_BACKENDS`]), and empty
    /// otherwise, where a system port of the type is refused by the codec's
    /// name.
    pub doors: crate::forge::codec_door::Doors,
    /// Its message of the octets message type, where it lists one, which is on
    /// neither `inputs` nor `outputs`: no document holds its record
    /// (docs/adr/0102, amendment of 2026-12-23).
    pub octets: Option<crate::forge::model::TestPortMessage>,
    /// Its map parameters, in document order: the values a map of such a port
    /// hands the system adapter, each with the type the value is of
    /// (docs/adr/0247, D12).
    pub map_parameters: Vec<crate::forge::model::TestMapParameter>,
}

impl TestPortTypeImport {
    /// What a configuration reads of `port_type`, whose `imports` name its
    /// records in `scope`.
    pub fn of(
        port_type: &crate::forge::model::TestPortTypeModel,
        imports: &[crate::forge::model::ForgeImport],
        scope: crate::forge::value_type::TypeScope,
    ) -> Self {
        let is_codec = |alias: &str| {
            imports.iter().any(|import| {
                import.alias == alias && import.kind == crate::forge::model::ForgeKind::Codec
            })
        };
        let record = |alias: &&str| *alias != crate::forge::model::OCTETS_MESSAGE;
        Self {
            inputs: port_type
                .in_list()
                .filter(record)
                .map(str::to_string)
                .collect(),
            outputs: port_type
                .out_list()
                .filter(record)
                .map(str::to_string)
                .collect(),
            codecs: port_type
                .messages
                .iter()
                .map(|message| message.schema.as_str())
                .filter(|alias| is_codec(alias))
                .map(str::to_string)
                .collect(),
            scope,
            doors: Vec::new(),
            octets: port_type.octets().cloned(),
            map_parameters: port_type.map_parameters.clone(),
        }
    }

    /// The bound of its octets message type, where it lists one on its `out`
    /// list: a message a component sends on a port of it, which crosses the
    /// system adapter as its octets.
    pub fn octets_out(&self) -> Option<u32> {
        self.octets
            .as_ref()
            .filter(|m| m.direction.is_out())?
            .octets()
    }

    /// The bound of its octets message type, where it lists one on its `in`
    /// list: a frame the system adapter hands the run on a port of it, which
    /// no codec reads.
    pub fn octets_in(&self) -> Option<u32> {
        self.octets
            .as_ref()
            .filter(|m| m.direction.is_in())?
            .octets()
    }

    /// The same port type with the door of each of its codec message types.
    pub fn with_doors(self, doors: crate::forge::codec_door::Doors) -> Self {
        Self { doors, ..self }
    }

    /// The door of the codec message type the port type names as `alias`, where
    /// one is planned.
    pub fn door(&self, alias: &str) -> Option<&crate::forge::codec_door::DoorCodec> {
        self.doors
            .iter()
            .find(|(held, _)| held == alias)
            .map(|(_, door)| door)
    }
}

/// A test component a configuration runs, as the configuration's tables read
/// it (docs/SCE_TEST_PROFILE.md §11.6, §12.2): the machine it is generated as,
/// the ports and timers it declares and the module parameters it reads, each
/// in document order.
#[derive(Debug, Clone)]
pub struct TestComponentImport {
    /// The name its machine and its component are generated under: the file
    /// stem of its document written as an identifier, as every statechart's
    /// machine is named ([`crate::model::statechart_machine_name`]).
    pub machine: String,
    pub ports: Vec<String>,
    /// Each port that states a `capacity`, and it, in document order.
    pub capacities: Vec<(String, u32)>,
    pub timers: Vec<String>,
    pub module_parameters: Vec<String>,
}

impl TestComponentImport {
    /// The messages the queues of one component of this type hold at most.
    pub fn queued_messages(&self) -> u64 {
        self.ports
            .iter()
            .map(|port| {
                let stated = self
                    .capacities
                    .iter()
                    .find(|(id, _)| id == port)
                    .map(|(_, capacity)| *capacity);
                u64::from(stated.unwrap_or(crate::test_component::DEFAULT_PORT_CAPACITY))
            })
            .sum()
    }

    /// What a configuration reads of `component`, a test component read by
    /// the statechart parser; `None` for a statechart that is no test
    /// component.
    pub fn of(component: &crate::model::SCXMLModel) -> Option<Self> {
        let profile = component.test_component.as_ref()?;
        Some(Self {
            machine: component.name.clone(),
            ports: profile.ports.iter().map(|port| port.id.clone()).collect(),
            capacities: profile
                .ports
                .iter()
                .filter_map(|port| Some((port.id.clone(), port.capacity?)))
                .collect(),
            timers: profile
                .timers
                .iter()
                .map(|timer| timer.id.clone())
                .collect(),
            module_parameters: profile.module_parameters.clone(),
        })
    }
}

/// A test template another references (`<sce:template-ref>`), as the
/// referencing template's unit reads it: the type its unit's `match` takes, and
/// whether the template is specific through every template it references in
/// turn, so its unit declares a `value` (docs/SCE_TEST_PROFILE.md §6.2).
#[derive(Debug, Clone)]
pub struct TestTemplateImport {
    /// The template's `sce:type`, read in its own document.
    pub template_type: crate::forge::value_type::ValueType,
    /// [`crate::forge::test_template_check::is_specific`] of the template,
    /// asked where its own imports are read.
    pub specific: bool,
}

/// The enums the slots of an imported algorithm hold, each named as the importing
/// document names it: the alias it imports that enum document under, or, where it
/// imports none, the enum document's identity, which no alias equals — an enum is
/// its document, whatever alias a document imports it under (SCE_FORGE.md §4.12).
#[derive(Debug, Clone, Default)]
pub struct CalleeEnumSlots {
    /// One per parameter, in order: the enum it holds, or `None` for a parameter
    /// that holds no enum.
    pub params: Vec<Option<CalleeEnum>>,
    /// The enum the return holds, if it holds one.
    pub ret: Option<CalleeEnum>,
}

/// The enum one slot of an imported algorithm holds, named as the importing
/// document names it ([`CalleeEnumSlots`]), and whether the slot may be absent
/// (docs/adr/0055): a slot of `optional<enum:…>` takes `null`, an optional value of
/// its enum and a value of it, and an optional return is an optional value of it.
#[derive(Debug, Clone)]
pub struct CalleeEnum {
    pub alias: String,
    pub optional: bool,
}

/// An imported event-schema as a record type (SCE_FORGE.md §4.12): the
/// payload struct's name on this backend and the schema's fields, UNCONVERTED
/// — each backend spells a field through [`crate::forge::local_spelling::event_schema_field_ident`], the
/// rule the struct itself was emitted by. The value of an imported codec is
/// one too, where the backend holds it ([`Self::codec_value`]): the struct
/// its own unit declares, whose fields that rule spells as the unit does.
#[derive(Debug, Clone)]
pub struct RecordImport {
    /// e.g. Rust `hlc::HlcPayload`, C11 `HlcPayload_t`.
    pub qualified_type: String,
    /// The schema's fields in declaration order.
    pub fields: Vec<RecordField>,
    /// Which schema this is, by its document's identity — what a call
    /// compares when it passes this record to another algorithm.
    pub id: crate::forge::types::RecordId,
    /// Each field that holds a list of numbers, `bool`s or records, in
    /// declaration order, beside [`Self::fields`], which holds every field of
    /// one entry (docs/adr/0086, section 7.3). Empty for a schema of entries. A schema
    /// with one is a record a backend holds in an algorithm only where it lowers
    /// one ([`crate::forge::codegen_matrix::ALGORITHM_LISTED_RECORD_BACKENDS`]),
    /// and then only as a parameter, which the algorithm reads and does not
    /// write ([`resolve_record_param`]).
    pub lists: Vec<RecordListField>,
    /// Each field that holds a JSON object of no schema, present or optional,
    /// beside [`Self::fields`] (docs/adr/0163, "Amendment (2027-01-01)"): the
    /// algorithm carries it with the record and reads nothing of it, and the
    /// record that holds one is a parameter alone, of the record or of a list
    /// of it ([`crate::forge::json_object_positions`]). Empty for a schema that
    /// holds none, and on every backend that serves none.
    pub carried: Vec<RecordCarriedField>,
    /// Whether this is the value of a codec and not the payload of an event
    /// schema (docs/adr/0205, D1): the type the codec's own unit declares,
    /// which is no plain data the backend copies. A parameter of it is lent
    /// by reference (`forge::generator::record_param_type`), and a copy of it is a clone
    /// ([`Self::held_by_clone`]).
    pub codec_value: bool,
}

/// A field of an imported event-schema that holds a list of numbers, `bool`s or
/// records, as an algorithm's record parameter holds it
/// ([`RecordImport::lists`]): read as a list parameter of its element is, by
/// `len(r.f)`, a `<sce:foreach in="r.f">` and, for a number or a `bool`,
/// `r.f[i]`, and lent whole to another algorithm's list parameter.
#[derive(Debug, Clone)]
pub struct RecordListField {
    pub id: String,
    /// The element the list holds.
    pub elem: RecordListElem,
    /// The field's type, its bound stated: what a refusal of the record names.
    pub ty: crate::forge::value_type::ValueType,
}

/// The element of a list field of an imported event-schema
/// ([`RecordListField`]).
#[derive(Debug, Clone)]
pub enum RecordListElem {
    /// A fixed-width number or a `bool`.
    Scalar(SceType),
    /// A record of the schema `RecordId` names by its document's identity: the
    /// schema's own alias for it names nothing in an algorithm, which reads the
    /// element as a record of its own import of that schema
    /// ([`record_import_alias`]).
    Record(crate::forge::types::RecordId),
}

/// A field of an imported event-schema that holds a JSON object of no schema
/// ([`RecordImport::carried`]).
#[derive(Debug, Clone)]
pub struct RecordCarriedField {
    pub id: String,
    /// The field's type, its bounds stated: what a refusal of the record names.
    pub ty: crate::forge::value_type::ValueType,
}

/// One field of an imported event-schema, as an algorithm's record holds it.
#[derive(Debug, Clone)]
pub struct RecordField {
    pub id: String,
    /// The type the schema declares: a scalar, or an optional scalar
    /// (docs/adr/0055), which an algorithm's record holds over a number or a
    /// `bool` ([`RecordImport::first_unheld_optional_field`]).
    pub ty: EntryType,
    /// The schema's `sce:max-size` on the field: the bound, in UTF-8 bytes,
    /// of a `string` field (SCE_FORGE.md §4.12). `None` when the schema
    /// declares none, which a `string` field of a record cannot lack.
    pub max_size: Option<u32>,
    /// The `sce:limit` that names [`Self::max_size`], when one does: what an
    /// algorithm reads the bound by (`_x.limits.<name>`, docs/adr/0050).
    pub limit: Option<String>,
    /// For a field of an enum, when the generation is for Swift: what of the enum the
    /// Swift backend does not write (`None` when it writes all of it, and for a field
    /// of any other type). A record holding the field is held in the unit of the enum.
    pub swift_enum_unlowered: Option<String>,
}

impl RecordField {
    /// Whether the field holds a text, a `string` or an `optional<string>`: what an
    /// algorithm writes only from a text the build can bound by the field's
    /// `sce:max-size` (`forge::generator::judge_text_write`), and, for an optional one, from `null`.
    pub fn holds_text(&self) -> bool {
        matches!(self.ty.present_type(), SceType::String)
    }
}

impl RecordImport {
    /// The list field named `id` ([`Self::lists`]).
    pub fn list_field(&self, id: &str) -> Option<&RecordListField> {
        self.lists.iter().find(|f| f.id == id)
    }

    /// The field named `id`.
    pub fn field(&self, id: &str) -> Option<&RecordField> {
        self.fields.iter().find(|f| f.id == id)
    }

    /// Whether any field is a `string`, which makes the record text-bearing:
    /// not plain data, so a backend that holds it by borrow or clone instead
    /// of by copy asks this.
    pub fn holds_text(&self) -> bool {
        self.fields
            .iter()
            .any(|f| matches!(f.ty.present_type(), SceType::String))
    }

    /// Whether a backend that copies plain data by assignment makes a copy of
    /// this record by a clone: a record that holds text or a JSON object it
    /// carries ([`Self::carried`]), and the value of a codec, whose unit
    /// declares a type that is not plain data ([`Self::codec_value`]).
    pub fn held_by_clone(&self) -> bool {
        self.holds_text() || !self.carried.is_empty() || self.codec_value
    }

    /// The first field that may be absent and is of an element `spelled` says the
    /// backend holds no optional value of in an algorithm's record — a text or a
    /// value of an enum while a backend spells only a number and a `bool`
    /// ([`crate::forge::type_spelling::algorithm_optional_spelled`], docs/adr/0055) — if any: what an
    /// algorithm that holds the record is refused by on that backend.
    pub fn first_unheld_optional_field(
        &self,
        spelled: &dyn Fn(&SceType) -> bool,
    ) -> Option<&RecordField> {
        self.fields
            .iter()
            .find(|f| f.ty.optional_elem().is_some_and(|elem| !spelled(elem)))
    }
}

/// One parameter or the return of an imported algorithm's signature.
#[derive(Debug, Clone)]
pub enum CalleeSlot {
    Scalar(SceType),
    /// A record of the schema `id`, spelled `qualified_type` on this backend.
    Record {
        id: crate::forge::types::RecordId,
        qualified_type: String,
    },
    /// `optional<T>` over a scalar (docs/adr/0055): an argument of `T` is
    /// lifted, `null` is absent. A value of an enum is one: which enum is the
    /// importing body's enum rule ([`CalleeEnumSlots`]).
    Optional(SceType),
    /// `decimal(P, S)` (docs/adr/0162): an argument that is a decimal of
    /// another type, or an integer, is brought to it where it is handed.
    Decimal(crate::forge::value_type::DecimalType),
    /// `optional<decimal(P, S)>`, as [`Self::Optional`] is over a scalar.
    OptionalDecimal(crate::forge::value_type::DecimalType),
    /// `optional<record:X>` of the schema `id` (docs/adr/0055, step 9): `null`,
    /// an optional record and a record of that very schema stand in it. The type
    /// an expression has names no schema, so which one is held to is the check of
    /// the optional record calls of an algorithm's body, not the expression's.
    OptionalRecord {
        id: crate::forge::types::RecordId,
    },
    /// A parameter of `union:<alias>` (docs/adr/0092, "Decided while handing a
    /// union from one algorithm to another"): the caller hands it the name of a
    /// union it holds of the document the slot names. A return is never one: no
    /// place of an algorithm takes whole a union a call answers.
    Union(crate::forge::types::UnionParam),
    /// A parameter or the return of `list<T>`, on a backend that hands a list
    /// from one algorithm to another
    /// ([`crate::forge::codegen_matrix::ALGORITHM_LIST_CALL_BACKENDS`]): the
    /// caller lends a parameter a list it holds, of any bound and an element
    /// that fits the slot's, and takes a returned list whole into a list local
    /// whose type it fits. Boxed: a list's slot carries its element's type and
    /// the scope that names it, many times the size of every other slot.
    List(Box<crate::forge::types::ListParam>),
}

impl CalleeSlot {
    /// The type a value in this slot has in the expression pipeline. A union
    /// has none, as a value of an enum has none: which union the slot takes is
    /// [`Self::union`], held where its argument stands.
    pub fn inferred(&self) -> crate::forge::types::InferredType {
        use crate::forge::types::{InferredType, OptionalElem};
        match self {
            Self::Scalar(ty) => InferredType::from_sce_type(ty),
            Self::Record { id, .. } => InferredType::Record(*id),
            Self::Optional(elem) => InferredType::Optional(OptionalElem::of(elem)),
            Self::Decimal(decimal) => InferredType::Decimal(*decimal),
            Self::OptionalDecimal(decimal) => InferredType::Optional(OptionalElem::Number(
                crate::forge::quantity::NumericBaseType::Decimal(*decimal),
            )),
            Self::OptionalRecord { .. } => InferredType::Optional(OptionalElem::Record),
            Self::Union(_) | Self::List(_) => InferredType::Unknown,
        }
    }

    /// The list this slot takes or returns, when it is a list.
    pub fn list(&self) -> Option<&crate::forge::types::ListParam> {
        match self {
            Self::List(param) => Some(&**param),
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Optional(_)
            | Self::Decimal(_)
            | Self::OptionalDecimal(_)
            | Self::OptionalRecord { .. }
            | Self::Union(_) => None,
        }
    }

    /// The union this slot takes whole, when it is a union parameter.
    pub fn union(&self) -> Option<&crate::forge::types::UnionParam> {
        match self {
            Self::Union(param) => Some(param),
            Self::Scalar(_)
            | Self::Record { .. }
            | Self::Optional(_)
            | Self::Decimal(_)
            | Self::OptionalDecimal(_)
            | Self::OptionalRecord { .. }
            | Self::List(_) => None,
        }
    }
}

/// The signature of an imported algorithm with a record, an optional or a
/// union slot.
#[derive(Debug, Clone, Default)]
pub struct AlgorithmSlots {
    pub params: Vec<CalleeSlot>,
    pub ret: Option<CalleeSlot>,
}

impl ImportContext {
    /// Whether a call can reach this import as a function: an algorithm
    /// whose callable symbol was resolved (`qualified_call`). The one
    /// answer both call forms read — an expression's `km(a, b)` and the
    /// statement `<sce:call target="km">` — so neither can reach an import
    /// the other cannot.
    pub fn is_callable_algorithm(&self) -> bool {
        self.kind == "algorithm" && !self.qualified_call.is_empty()
    }

    /// Whether a call can reach this import as a function another document
    /// generates: an algorithm, a transform, a condition, a lookup or an
    /// interpolation whose call was resolved (`qualified_call`,
    /// [`crate::forge::stateless_function::StatelessFunction`]). A stateful import is reached through its
    /// members, and one that declares a type is called by nothing.
    pub fn is_callable_function(&self) -> bool {
        !self.qualified_call.is_empty()
    }

    /// How many arguments a call of this algorithm from another algorithm's
    /// body takes: the parameters of its whole signature where its slots are
    /// not all scalars ([`Self::record_slots`]), its scalar parameters
    /// otherwise. The one count the statement form, the expression form and
    /// [`crate::forge::buffer_call`] hold a call to.
    pub fn algorithm_arity(&self) -> usize {
        self.record_slots
            .as_ref()
            .map_or(self.param_types.len(), |slots| slots.params.len())
    }
}

/// Build template-ready import data from resolved import contexts.
/// Returns `(has_imports, all_imports_serialized, stateful_imports_serialized)`.
///
/// - `all_imports`: every import a generated line names (for include/import
///   statements in templates)
/// - `stateful_imports`: only struct-based kinds (for member variable declarations)
pub fn build_template_imports(
    imports: &[ImportContext],
) -> (bool, minijinja::Value, minijinja::Value) {
    // An import no generated code spells ([`ImportContext::unspelled`]) would
    // be an unused one, which Go refuses and Rust warns of.
    let imports: Vec<&ImportContext> = imports.iter().filter(|i| !i.unspelled).collect();
    let has_imports = !imports.is_empty();
    let all = minijinja::Value::from_serialize(import_lines(imports.iter().copied()));
    let stateful: Vec<&ImportContext> = imports.iter().copied().filter(|i| i.is_stateful).collect();
    let stateful_val = minijinja::Value::from_serialize(&stateful);
    (has_imports, all, stateful_val)
}

/// The enums, records and unions a document's aliases name, as its imports
/// resolved them: what the size of a type the document writes reads
/// (docs/adr/0086, section 2; docs/adr/0092, section 5.1). Each record and
/// union carries the scope of its own document ([`ImportContext::record_type`],
/// [`ImportContext::union_type`]), so its fields are sized by the enums and
/// records its own aliases name. Each enum is read from its document
/// ([`ImportContext::enum_type`]); an import whose document was not read
/// carries none, and is left out: a type that names it has no size.
pub fn import_type_scope(imports: &[ImportContext]) -> crate::forge::value_type::TypeScope {
    let mut scope = crate::forge::value_type::TypeScope::default();
    for import in imports {
        if let Some(enumeration) = &import.enum_type {
            scope
                .enums
                .insert(import.alias.clone(), enumeration.clone());
        }
        if let Some(record) = &import.record_type {
            scope.records.insert(import.alias.clone(), record.clone());
        }
        if let Some(union) = &import.union_type {
            scope.unions.insert(import.alias.clone(), union.clone());
        }
    }
    scope
}

/// Language-specific helpers for unified kind rendering.
/// Eliminates per-language duplication across filter/interpolation/timer/observer.
/// Language-aware helper for template context construction.
///
/// Centralises type mapping, identifier casing, parameter formatting, and
/// template routing so that per-kind render functions are language-agnostic.
///
/// # ⚠ Why the import table lives in here
///
/// A field's type may be `enum:<alias>`, and an alias means nothing without
/// the document's `<sce:import>` table. The per-language `*_type` helpers
/// cannot see that table, so they answer an enum with `unreachable!` —
/// by design, to surface a render that forgot to resolve.
///
/// That design put the obligation on every caller. It held in ONE of the
/// eight places that meet a field type: a transform's inputs resolved,
/// and a transform's outputs, a condition, a validator, an observer, a
/// procedure, a codec and an interpolation all reached the bare helper
/// and panicked the generator on a document the parser had accepted
/// (measured 2026-09-21, one probe per kind). The rule was written down
/// beside the function that honoured it and nowhere the others would
/// read it.
///
/// So the table is carried rather than remembered: [`crate::forge::lang_ctx::LangCtx::new`] takes
/// it, and [`type_name`](crate::forge::lang_ctx::LangCtx::type_name) resolves an alias itself. A
/// render that builds its context from a document's imports cannot ask
/// for an unresolved field type, because there is no longer a method
/// that returns one.
/// One imported `sce:kind="enum"` document, as this language spells it.
///
/// The type alone is not enough for a codec field: the field is written and
/// read as the enum's CARRIER, through the conversions the enum's own
/// emission provides, and whether a value outside the declared set is a
/// value of the type is the enum's decision (`sce:strict-variants`).
pub struct EnumImport {
    pub alias: String,
    /// The type as this backend spells it.
    pub qualified: String,
    /// The document's own name in snake case — C11 prefixes its conversion
    /// functions with it, having no namespace to put them in.
    pub snake: String,
    /// Whether a value no variant declares is one of this type's values.
    pub is_open: bool,
    /// The imported document's own name, and the first variant it
    /// declares — both UNCONVERTED, because
    /// [`crate::forge::enum_naming`] owns every spelling derived from
    /// them and a pre-converted copy here would pick one backend's for
    /// all six. The first variant is the value a holder of this type
    /// starts at when it must be constructed before a decode fills it.
    pub source_name: String,
    pub(crate) first_variant: String,
    /// What a content line writes for each variant and the carrier it stands
    /// for (docs/adr/0015); empty when the import was built to ask a type
    /// question only.
    pub texts: Vec<EnumText>,
    /// The carrier the enum document declares, for a backend that converts a
    /// number read off a line to the enum through a width of its own.
    pub carrier: Option<SceType>,
}

/// The record type `record:<alias>` names, judged for what v1 can carry
/// (SCE_FORGE.md §4.12): an imported event-schema whose every field is a
/// fixed-width number, a `bool`, an enum, or a `string` the schema bounds with
/// `sce:max-size`. A `string` field without a bound has no size a bounded
/// buffer could be declared at, and a `bytes` field has no operation a body
/// can apply to it, so a schema with either is refused as a record type.
/// Refused at `spelling`, the `type` attribute that names it.
pub fn resolve_record<'i>(
    imports: &'i [ImportContext],
    alias: &str,
    spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    element: &str,
) -> Result<&'i RecordImport, ForgeError> {
    let record = resolve_record_param(imports, alias, spelling, element)?;
    // A record that holds a list is read where it is handed in and not written
    // or built (docs/adr/0086, section 7.3): a local, a return, an element of a
    // list, an optional value and a part of a map would each hold or build one.
    if let Some(field) = record.lists.first() {
        return Err(
            crate::forge::expression_site::WrittenAt::value(spelling).place_reporting(
                GenerateError::unsupported(format!(
                    "{element}: `record:{alias}` holds the list field `{}` ({}), and an \
                     algorithm holds a record that holds a list as a parameter alone, which \
                     it reads and does not write (docs/adr/0086, section 7.3)",
                    field.id, field.ty
                ))
                .into(),
            ),
        );
    }
    Ok(record)
}

/// [`resolve_record`] where the record is an algorithm's parameter: a record
/// whose schema holds a list of numbers or `bool`s is one too, on a backend
/// that lowers one ([`RecordImport::lists`]), lent by reference and read, never
/// written.
pub fn resolve_record_param<'i>(
    imports: &'i [ImportContext],
    alias: &str,
    spelling: Option<&crate::attribute_spelling::AttributeSpelling>,
    element: &str,
) -> Result<&'i RecordImport, ForgeError> {
    use crate::forge::error::ValidationError;
    use crate::forge::expression_site::WrittenAt;
    use crate::forge::model::AlgorithmValueType;
    let refuse = |rule: String| -> ForgeError {
        WrittenAt::value(spelling).place_reporting(
            ValidationError::AttributeRuleViolated {
                element: element.to_string(),
                attr: "type".into(),
                value: format!("{}{alias}", AlgorithmValueType::RECORD_PREFIX),
                rule,
            }
            .into(),
        )
    };
    let import = imports.iter().find(|imp| imp.alias == alias);
    // A schema whose field is a list, a record or an optional over either is a
    // record no algorithm holds yet, refused by name (docs/adr/0086, section 7.3).
    if let Some(composed) = import.and_then(|imp| imp.record_composed.as_ref()) {
        return Err(WrittenAt::value(spelling)
            .place_reporting(GenerateError::unsupported(composed.clone()).into()));
    }
    let record = import
        .and_then(|imp| imp.record.as_ref())
        .ok_or_else(|| refuse(format!("an import `{alias}` of kind event-schema")))?;
    // A schema with no field is a contract about an event that carries no
    // data (or nothing settled), and no backend emits a payload struct for
    // it — there is no record for this type to name.
    if record.fields.is_empty() && record.lists.is_empty() && record.carried.is_empty() {
        return Err(refuse(format!(
            "a schema that declares a field — `{alias}` declares none, so the event it names \
             carries no payload and no record type is generated for it"
        )));
    }
    // An optional field (docs/adr/0055) is judged as the value it holds when
    // present: a body reads it as an optional value, and a backend that renders
    // no algorithm's optional value yet refuses it by name where it renders.
    if let Some(field) = record.fields.iter().find(|f| {
        let present = f.ty.present_type();
        !(AlgorithmValueType::list_elem_admitted(present)
            || matches!(present, SceType::Enum(_) | SceType::String))
    }) {
        return Err(refuse(format!(
            "a schema of fixed-width and bounded text fields — `{alias}` declares `{}` as {}, \
             and a bytes field is not carried by a record in v1",
            field.id,
            field.ty.as_attr()
        )));
    }
    if let Some(field) = record
        .fields
        .iter()
        .find(|f| matches!(f.ty.present_type(), SceType::String) && f.max_size.is_none())
    {
        return Err(refuse(format!(
            "a string field with a bound — `{alias}` declares `{id}` as string without \
             `sce:max-size`, and a record holds its text in a buffer of that many UTF-8 bytes",
            id = field.id
        )));
    }
    Ok(record)
}

/// The bounded-collection import a `<sce:foreach in>` names, if it names one.
/// Anything else a foreach may iterate is a `bytes` value.
///
/// ⚠ ONE predicate for three readers — the item's type, its element fields
/// and the loop's lowering. Each used to spell the lookup itself, and the
/// first of them typed every item a byte, bounded collections included.
pub fn bounded_collection_import<'i>(
    imports: &'i [ImportContext],
    source: &str,
) -> Option<&'i ImportContext> {
    imports
        .iter()
        .find(|imp| imp.alias.as_str() == source && imp.kind == "bounded-collection")
}

/// The fields of the elements an algorithm's `<sce:foreach>` items are, as
/// [`collect_bc_foreach_member_types`] finds them.
#[derive(Default)]
pub(crate) struct ForeachMembers {
    /// `("<item>.<field>", SceType)`.
    pub types: Vec<(String, SceType)>,
    /// `("<item>.<field>", "<len_member>")`, the C11 length sibling.
    pub(crate) lens: Vec<(String, String)>,
    /// Each field read through the element's accessor, on the C++ and the Go
    /// backends.
    pub(crate) accessors: Vec<MemberAccessor>,
}

/// A field of a collection element a backend prints from its plan, which an
/// algorithm reads through the element's accessor (docs/adr/0081 step 4).
pub struct MemberAccessor {
    /// `"<item>.<field>"`.
    pub path: String,
    /// The foreach item.
    pub item: String,
    /// The element's field.
    pub field: String,
    /// On a Go compile, what a reader knows of the element's codec, which
    /// reads the field as the codec presents it (`go_read` of the Go printer).
    pub go: Option<PrintedCodec>,
}

/// RFC c7-wildcard W-project: collect `("<item>.<field>", SceType)` pairs
/// for every `<sce:foreach item="entry" in="<bc-alias>">` whose source is
/// a bounded-collection import that carries its element
/// ([`ImportContext::bc_element`]). These register the foreach item's element
/// fields in the algorithm TypeCtx so the typed-expression pipeline infers
/// `entry.pattern` as `Str` (and `entry.callback_id` as `uint32`) — the
/// inference the bounded-string-field → borrowed-`bytes`-view call-site
/// projection keys on. A collection whose element document was not read
/// contributes nothing, and its item stays an open record.
///
/// The element is read at the import, from the documents the import reaches,
/// so what an item is does not depend on the route that brought the algorithm
/// to the generator: a single document and a document set read the same
/// element and register the same members.
///
/// For each byte-addressable (`bytes` / `String`) field it also records a
/// `("<item>.<field>", "<len_member>")` pair in `out.lens`: the C11 length
/// sibling member, taken from the codec SSOT — the explicit `length_field`
/// when present, else the `<field>_len` the codec emit auto-names for a
/// tail/fixed `bytes` field. The projection reads this so the borrowed
/// view carries the *actual* length sibling, never a `_len` guess.
///
/// Where the element is a codec the backend of the compile prints from its
/// plan (C++, Kotlin and Go, docs/adr/0081 step 4), it records the field in
/// `accessors`: such an element presents each field through an accessor, so
/// the backend reads the path as a call. Walks the same nested-block
/// structure as [`crate::forge::model::AlgorithmModel::body_bindings`].
pub(crate) fn collect_bc_foreach_member_types(
    stmts: &[AlgorithmStmt],
    imports: &[ImportContext],
    out: &mut ForeachMembers,
) {
    for s in stmts {
        match s {
            AlgorithmStmt::Foreach {
                item, source, body, ..
            } => {
                if let Some(element) = bounded_collection_import(imports, source)
                    .and_then(|imp| imp.bc_element.as_ref())
                {
                    let go = element.go.as_ref();
                    let by_accessor = element.by_accessor || go.is_some();
                    for (fname, fty, len_field) in &element.fields {
                        // A field a printed Go element answers no
                        // reader, as a number only the inputs its
                        // encode is handed answer, is no member of
                        // the item (`PrintedCodec::reads`).
                        if go.is_some_and(|printed| !printed.reads(fname)) {
                            continue;
                        }
                        let path = format!("{item}.{fname}");
                        out.types
                            .push((path.clone(), enum_named_here(fty, imports)));
                        if by_accessor {
                            out.accessors.push(MemberAccessor {
                                path: path.clone(),
                                item: item.clone(),
                                field: fname.clone(),
                                go: go.cloned(),
                            });
                        }
                        if matches!(fty, SceType::Bytes | SceType::String) {
                            let len_member =
                                len_field.clone().unwrap_or_else(|| format!("{fname}_len"));
                            out.lens.push((path, len_member));
                        }
                    }
                }
                collect_bc_foreach_member_types(body, imports, out);
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                collect_bc_foreach_member_types(then_body, imports, out);
                if let Some(eb) = else_body {
                    collect_bc_foreach_member_types(eb, imports, out);
                }
            }
            AlgorithmStmt::While { body, .. } => {
                collect_bc_foreach_member_types(body, imports, out);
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
            | AlgorithmStmt::Return { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. }
            | AlgorithmStmt::Graph(_)
            | AlgorithmStmt::GraphSearch(_)
            // docs/adr/0209, D2: no lane meets a static statement.
            | AlgorithmStmt::Static(_) => {}
        }
    }
}

/// The type `ty` of a field of a collection's element, whose enum is told by its
/// document's identity ([`crate::compile_options::ElementFieldSchema`]), as the algorithm that
/// imports `imports` names it: by the alias it imports that document under, or,
/// where it imports none, by the identity, which no alias equals.
fn enum_named_here(ty: &SceType, imports: &[ImportContext]) -> SceType {
    let SceType::Enum(reference) = ty else {
        return ty.clone();
    };
    imports
        .iter()
        .find(|i| i.enum_identity.as_deref() == Some(reference.alias.as_str()))
        .map_or_else(
            || ty.clone(),
            |i| {
                SceType::Enum(crate::forge::model::EnumRef {
                    alias: i.alias.clone(),
                })
            },
        )
}

/// The field of a record parameter of `m` that holds a list, read at `path`
/// (`order.lines`), when `path` names one ([`RecordImport::lists`]); `None`
/// for any other path.
pub(crate) fn record_param_list_field<'i>(
    m: &AlgorithmModel,
    imports: &'i [ImportContext],
    path: &str,
) -> Option<&'i RecordListField> {
    let (root, field) = path.trim().split_once('.')?;
    let alias = m
        .signature
        .params
        .iter()
        .find(|p| p.name == root.trim())?
        .sce_type
        .record_alias()?;
    imports
        .iter()
        .find(|imp| imp.alias == alias)?
        .record
        .as_ref()?
        .list_field(field.trim())
}

/// The alias the algorithm imports the schema `id` names under: what it reads
/// a record element of a record's list field by ([`RecordListElem::Record`]),
/// found by the schema's identity, whatever alias the schema that holds the
/// list gives it. `None` where the algorithm imports that schema under no
/// alias, and has no name to read the element by.
pub fn record_import_alias(
    imports: &[ImportContext],
    id: crate::forge::types::RecordId,
) -> Option<&str> {
    imports
        .iter()
        .find(|imp| imp.record.as_ref().is_some_and(|record| record.id == id))
        .map(|imp| imp.alias.as_str())
}

/// Refuse the union `alias` an algorithm's parameter, local or return holds
/// where no algorithm holds it yet: a union whose document was not read, and
/// one a case of which holds a record with a field that is no entry, a list, a
/// record or a union at any depth, which no algorithm holds in a record yet
/// (docs/adr/0086, section 7.3). The refusal names the union, the case, the
/// record and the field.
pub(crate) fn refuse_unheld_union(
    scope: &crate::forge::value_type::TypeScope,
    alias: &str,
) -> Result<(), ForgeError> {
    let union = scope.unions.get(alias).ok_or_else(|| -> ForgeError {
        GenerateError::unsupported(format!(
            "`union:{alias}` names a union whose document was not read, so no algorithm can \
             hold it"
        ))
        .into()
    })?;
    for case in &union.cases {
        let Some(record) = case.record.as_deref() else {
            continue;
        };
        let fields = union
            .scope
            .records
            .get(record)
            .map(|r| r.fields.as_slice())
            .unwrap_or_default();
        if let Some((id, ty)) = fields.iter().find(|(_, ty)| ty.entry().is_err()) {
            return Err(GenerateError::unsupported(format!(
                "`union:{alias}`, whose case `{}` holds `record:{record}` with the field `{id}` \
                 of type {ty}, which an algorithm does not hold in a record yet \
                 (docs/adr/0086, section 7.3)",
                case.variant.name
            ))
            .into());
        }
    }
    Ok(())
}
