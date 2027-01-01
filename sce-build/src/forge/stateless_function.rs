// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one free function a stateless forge document is called by, as every caller
//! names it: its symbol in each target language, how a call of it is qualified,
//! and the signature its document declares.

use crate::forge::model::{ForgeDocument, ForgeKind};
use crate::forge::unit_names::{
    forge_algorithm_symbol, forge_condition_symbol, forge_interpolation_symbol,
    forge_lookup_symbol, forge_transform_symbol,
};
use crate::{language, letter_case};

/// The call of the `render` of the text template `document`'s unit, against the
/// import's `namespace` ([`crate::forge::import_identity::forge_import_identity`]), as a statechart that renders
/// it writes it: qualified by the module (Rust, Go, Python), the namespace
/// (C++), the object or caseless enum the unit declares (Kotlin, Swift), or
/// prefixed by the module (C11, `<snake>_render`). Kotlin's unit is an object
/// because its import line brings a package's names into scope whole, where two
/// templates' free functions would be one name.
pub(crate) fn template_render_call(
    namespace: &str,
    document: &str,
    lang: crate::language::Language,
) -> String {
    use crate::language::Language;
    match lang {
        Language::Kotlin => format!(
            "{}.render",
            letter_case::to_pascal_case(document.to_string())
        ),
        Language::Go => build_qualified_call("Render", namespace, &lang),
        Language::Rust | Language::Cpp | Language::Python | Language::C11 | Language::Swift => {
            build_qualified_call("render", namespace, &lang)
        }
    }
}

/// The one free function a stateless forge document is called by, as every caller
/// names it: a forge kind that imports the document, whose import pass writes the
/// call (`validate_and_enrich_imports`), and a `sce-static` statechart that
/// calls it ([`crate::forge::static_lowering`]). Read off the document once
/// ([`Self::of`]) and spelled by the symbol helpers each kind's renderer defines
/// its function with, so a caller and the definition cannot disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatelessFunction {
    /// A transform's function for its output `output`, the first it declares: the
    /// one a caller calls the document by.
    Transform { output: String },
    /// A condition's function, named for the document.
    Condition { name: String },
    /// A lookup's function, named for its output `output`.
    Lookup { output: String },
    /// An interpolation's accessor, a member of the type named for the document.
    Interpolation { name: String },
    /// An algorithm's function, named for the document.
    Algorithm { name: String },
}

impl StatelessFunction {
    /// The function `doc` is called by, or `None` for a document that is reached
    /// through an instance or declares a type and no function.
    pub fn of(doc: &ForgeDocument) -> Option<Self> {
        match doc {
            // Statechart never reaches forge codegen — SCXML pipeline owns it.
            ForgeDocument::Statechart(_) => unreachable!(
                "StatelessFunction::of called on Statechart — only forge \
                 pipeline reaches this helper (see `classify_document`)"
            ),
            // The first output's function: the cross-doc callsite resolves to its
            // bare call-base, and [`Self::qualified_call`] re-prepends
            // `<namespace>_` on C11, landing on the emitted `<m.name>_compute_<output>`.
            ForgeDocument::Transform(m) => Some(Self::Transform {
                output: m.outputs.first()?.id.clone(),
            }),
            ForgeDocument::Condition(m) => Some(Self::Condition {
                name: m.name.clone(),
            }),
            ForgeDocument::Lookup(m) => Some(Self::Lookup {
                output: m.output.id.clone(),
            }),
            ForgeDocument::Interpolation(m) => Some(Self::Interpolation {
                name: m.name.clone(),
            }),
            // RFC §synth-5-A Algorithm: free function whose name is the
            // SCXML-author-declared `name=` attribute, lowered to each language's
            // idiomatic identifier per RFC §synth-5-J-5. The cross-file consumer of
            // `<sce:call target="algo_name"/>` resolves through this name.
            ForgeDocument::Algorithm(m) => Some(Self::Algorithm {
                name: m.name.clone(),
            }),
            // Stateful kinds (Codec, Validator, Procedure, Filter, Observer, Timer,
            // Link) use member access, not free function calls. They are handled by
            // the member rename mechanism in procedure and validator render
            // functions. Link (RFC §synth-5-C) is stateful (owns its `impl Link`
            // driver) — it has no callsite-visible primary function name.
            ForgeDocument::Codec(_)
            | ForgeDocument::Validator(_)
            | ForgeDocument::Procedure(_)
            | ForgeDocument::Filter(_)
            | ForgeDocument::Observer(_)
            | ForgeDocument::Timer(_)
            | ForgeDocument::Link(_)
            | ForgeDocument::BufferPool(_)
            | ForgeDocument::Worker(_)
            // RFC §synth-5-L: stateful — uses member access via insert/remove etc.
            // (§synth-5-L). No callsite-visible primary free function name.
            | ForgeDocument::BoundedCollection(_)
            // RFC §synth-5-P: stateful — reached through its handles.
            | ForgeDocument::Queue(_)
            // Enum emits a type declaration, not a callable. Authors reference
            // variants as `<EnumName>.<v>`, resolved through the cross-kind binding
            // pass; no primary function name belongs at this site.
            | ForgeDocument::Enum(_)
            // EventSchema is parse-time metadata with no primary function callsite —
            // the schema document does not emit a callable surface (the codegen
            // emits a payload struct, not a free function, and the SCXML event
            // handler is dispatched implicitly by event-name match, not by alias
            // function call).
            | ForgeDocument::EventSchema(_)
            // A feature model is read by name in its importer's conditions.
            | ForgeDocument::FeatureModel(_)
            // The documents of a formal judgement are read by the judge, never
            // called (docs/adr/0115, D15).
            | ForgeDocument::Properties(_)
            | ForgeDocument::Exploration(_)
            // ADR 0062: stateful, as a queue is — reached through its producer
            // handle and its readers' cursors.
            | ForgeDocument::BroadcastLog(_)
            // A template is rendered by `<sce:render>`, which names its holes;
            // it is no function an expression calls (docs/adr/0087, section 3.2).
            | ForgeDocument::TextTemplate(_)
            // A union is a type a value is held in (docs/adr/0092, section 1.1).
            | ForgeDocument::Union(_)
            // A document of the test profile is named by the documents that
            // import it, never called (docs/SCE_TEST_PROFILE.md §11).
            | ForgeDocument::TestTemplate(_)
            | ForgeDocument::TestPortType(_)
            | ForgeDocument::TestConfiguration(_)
            | ForgeDocument::TestCase(_)
            | ForgeDocument::TestSuite(_)
            // A view's value is held by the machine that declares it
            // (docs/adr/0151, D9), never called.
            | ForgeDocument::View(_)
            // An inductive document declares types (docs/adr/0164, D1).
            | ForgeDocument::Inductive(_)
            // A seam's operations are called through its generated interface
            // (docs/adr/0170, D2), not by a primary function of its name.
            | ForgeDocument::Seam(_)
            // A tensor graph is called from no other document yet
            // (docs/adr/0177, the order of work, step 8).
            | ForgeDocument::TensorGraph(_)
            // A catalog's messages are formatted by the host, never called
            // (docs/adr/0158, D5).
            | ForgeDocument::MessageCatalog(_) => None,
        }
    }

    /// The kind's name, as an import writes it (`kind="transform"`).
    pub fn kind(&self) -> ForgeKind {
        match self {
            Self::Transform { .. } => ForgeKind::Transform,
            Self::Condition { .. } => ForgeKind::Condition,
            Self::Lookup { .. } => ForgeKind::Lookup,
            Self::Interpolation { .. } => ForgeKind::Interpolation,
            Self::Algorithm { .. } => ForgeKind::Algorithm,
        }
    }

    /// The function's bare call-base in `language`, before any namespace: the
    /// symbol the kind's renderer defines (C11 adds its `<namespace>_` prefix in
    /// [`Self::qualified_call`]).
    pub fn symbol(&self, language: language::Language) -> String {
        match self {
            Self::Transform { output } => forge_transform_symbol(output, language),
            Self::Condition { name } => forge_condition_symbol(name, language),
            Self::Lookup { output } => forge_lookup_symbol(output, language),
            // The def≠call kind: `render_interpolation` defines the accessor
            // (forge_interpolation_symbol) as a member of a `<Pascal>` wrapper
            // (struct/object/impl) on Cpp/Kotlin/Rust, a free `Lookup` on Go, a
            // module-level `lookup` on Python, and a flat `<snake>_lookup` on C11.
            // Cross-file consumers need the wrapper qualifier; Go/Python resolve the
            // bare name via the import include_stmt; C11 uses the bare `lookup` base
            // and [`Self::qualified_call`] re-prepends `<namespace>_` →
            // `<m.name>_lookup`.
            Self::Interpolation { name } => {
                let pascal = letter_case::to_pascal_case(name.clone());
                let base = forge_interpolation_symbol(language);
                match language {
                    language::Language::Cpp | language::Language::Rust => {
                        format!("{pascal}::{base}")
                    }
                    language::Language::Kotlin => format!("{pascal}.{base}"),
                    // Swift's unit is itself the wrapper: a caseless enum `<Pascal>`, which
                    // the import's `namespace` already names, so the call-base is `lookup`
                    // and [`Self::qualified_call`] qualifies it (`<Pascal>.lookup`).
                    language::Language::Go
                    | language::Language::Python
                    | language::Language::C11
                    | language::Language::Swift => base,
                }
            }
            // The algorithm kind's definition equals its discovery name (no wrapper
            // qualification, unlike Interpolation).
            Self::Algorithm { name } => forge_algorithm_symbol(name, language),
        }
    }

    /// The call a document that imports this one writes, against the import's
    /// `namespace` ([`crate::forge::import_identity::forge_import_identity`]). The one kind-specific exception
    /// the generic `<namespace>_<func>` C11 shape cannot express is the
    /// `algorithm` kind's: its C11 symbol is bare, the module being the function
    /// ([`algorithm_qualified_call`]); every other C11 stateless kind
    /// prefixes the module name onto its emitted symbol.
    pub fn qualified_call(&self, namespace: &str, language: &language::Language) -> String {
        let symbol = self.symbol(*language);
        match self {
            Self::Algorithm { .. } => algorithm_qualified_call(&symbol, namespace, language),
            _ => build_qualified_call(&symbol, namespace, language),
        }
    }
}

/// The call signature a stateless import exposes to its caller's type
/// inference (see [`discover_stateless_signature`]).
#[derive(Debug, Default)]
pub struct StatelessSignature {
    pub params: Vec<crate::forge::model::SceType>,
    pub ret: Option<crate::forge::model::SceType>,
    /// Why only a host may call the import — a `list<T>` or record slot;
    /// when set, `params`/`ret` are empty and say nothing.
    pub host_only: Option<String>,
    /// The import declares `may-fail` (SCE_FORGE.md §3.4.1): its call hands
    /// a failure in place of a value, received only in a `may-fail`
    /// algorithm's body.
    pub may_fail: bool,
    /// What it returns when that is a list of numbers or bools and every slot
    /// it takes is a scalar — the one list shape a `sce-static` statechart may
    /// take, whole, into a list variable of its own
    /// (docs/SCE_ACCEPTED_SUBSET.md §2.15). Set beside `host_only`, which still
    /// refuses every other caller; `params` stay empty and say nothing, so
    /// the scalar slots are [`Self::list_return`]'s to carry.
    pub(crate) list_return: Option<ListReturn>,
    /// Why a statechart does not take the list this algorithm returns whole,
    /// when it returns one and [`Self::list_return`] is `None`: the first
    /// condition it fails, worded for the author of the statechart that calls it.
    pub(crate) list_refusal: Option<String>,
}

/// A list an algorithm returns, as a `sce-static` statechart takes it
/// ([`StatelessSignature::list_return`]).
#[derive(Debug, Clone)]
pub(crate) struct ListReturn {
    /// The scalar slots it takes, in order.
    pub params: Vec<crate::forge::model::SceType>,
    /// The type of each element it returns.
    pub elem: crate::forge::model::SceType,
    /// The most elements it may return (`sce:returns-max-size`), which the
    /// list variable it is assigned to must be able to hold.
    pub max_size: u32,
}

/// Extract parameter and return types for a stateless imported kind.
///
/// * Transform → parameters are `inputs`, return is the first `outputs` entry
///   (transforms with multiple outputs cannot be represented as a single call
///   return — the expression transpiler treats them as opaque in that case).
/// * Condition → parameters are `inputs`, return is `Bool`.
/// * Lookup → parameter is `input`, return is `output`.
/// * Interpolation → parameters are `inputs` (one per axis), return is
///   `output`.
///
/// ⚠ An empty parameter list states that the callee takes no argument; the
/// call rules read it that way. A kind whose parameters are not known here
/// returns no signature at all (`None` return), which leaves its calls
/// unjudged rather than judged against a list nobody declared.
///
/// * Algorithm → parameters and return are the `<sce:signature>`, and
///   `may_fail` its declaration; one with a `list<T>` or record slot carries
///   no signature and names why in `host_only`.
pub fn discover_stateless_signature(
    doc: &crate::forge::model::ForgeDocument,
) -> StatelessSignature {
    use crate::forge::model::{ForgeDocument, SceType};
    let known = |params: Vec<SceType>, ret: Option<SceType>| StatelessSignature {
        params,
        ret,
        ..StatelessSignature::default()
    };
    match doc {
        ForgeDocument::Transform(m) => {
            let params: Vec<SceType> = m.inputs.iter().map(|f| f.sce_type.clone()).collect();
            let ret = if m.outputs.len() == 1 {
                Some(m.outputs[0].sce_type.clone())
            } else {
                None
            };
            known(params, ret)
        }
        ForgeDocument::Condition(m) => {
            let params: Vec<SceType> = m.inputs.iter().map(|f| f.sce_type.clone()).collect();
            known(params, Some(SceType::Bool))
        }
        ForgeDocument::Lookup(m) => known(
            vec![m.input.sce_type.clone()],
            Some(m.output.sce_type.clone()),
        ),
        // The emitted lookup takes each declared input in declaration order
        // (`render_interpolation` renders `param_str(&m.inputs)`), and the
        // parser admits only a `float64` output.
        ForgeDocument::Interpolation(m) => known(
            m.inputs.iter().map(|f| f.sce_type.clone()).collect(),
            Some(m.output.sce_type.clone()),
        ),
        // RFC §synth-5-A Algorithm: a stateless free function whose signature is
        // the declared `<sce:signature>` (params in positional order, an
        // optional return). Capturing it here lets `infer_types` resolve the
        // param/return types of a cross-algorithm dispatch (`eq(a, b)`), which
        // the byte-view projection consumes: a `bytes`
        // parameter receiving a bounded-string element field is projected to a
        // borrowed view at the call site. Before this arm the
        // catch-all left `param_types`/`ret_type` empty, so cross-algorithm
        // calls inferred `Unknown` (harmless for C7's verbatim-arg dispatch,
        // insufficient for the type-driven projection).
        //
        // A `list<T>` slot is not a `SceType` and never enters these lists:
        // the whole signature is withheld and `host_only` names why, so a
        // caller refuses from that reason instead of judging a call against
        // an emptied parameter list or an `Unknown` return (SCE_FORGE.md
        // §4.12): a statechart calls it through its own value signature, and
        // another algorithm, where a backend hands a list across, through
        // the slots `algorithm_record_slots` reads.
        //
        // A `may-fail` algorithm keeps its signature and says it may fail
        // (SCE_FORGE.md §3.4.1): a `may-fail` caller passes the failure on,
        // and every other caller is refused where it calls.
        ForgeDocument::Algorithm(m) => {
            let host_only = m
                .signature
                .params
                .iter()
                .find(|p| p.sce_type.scalar().is_none())
                .map(|p| format!("takes {} `{}`", p.sce_type.as_attr(), p.name))
                .or_else(|| {
                    m.signature
                        .return_type
                        .as_ref()
                        .filter(|t| t.scalar().is_none())
                        .map(|t| format!("returns {}", t.as_attr()))
                });
            // `may_fail` is the declaration's whatever the slots are: a
            // record-slot callee is still called from a body (its slots ride
            // in `record_slots`), and that call passes the failure on.
            if let Some(reason) = host_only {
                // Scalar slots in and a list of scalars out: the shape a
                // statechart takes whole into a list variable. It declares
                // `may-fail`: only then is the list returned in the one fallible
                // shape every backend has (a `Result`, an `AlgorithmResult`, an
                // error beside the slice, a result struct), where one that does
                // not is a plain list on the backends whose lists grow.
                let list_return = m
                    .signature
                    .params
                    .iter()
                    .map(|p| p.sce_type.scalar().cloned())
                    .collect::<Option<Vec<_>>>()
                    .filter(|_| m.signature.may_fail)
                    .and_then(|params| {
                        // A list of enum values is an algorithm's alone: no list
                        // variable holds one.
                        let elem = match m.signature.return_type.as_ref()?.list_elem()? {
                            crate::forge::model::AlgorithmValueType::Scalar(elem)
                                if crate::forge::model::AlgorithmValueType::list_elem_admitted(
                                    elem,
                                ) =>
                            {
                                elem.clone()
                            }
                            crate::forge::model::AlgorithmValueType::Scalar(_)
                            | crate::forge::model::AlgorithmValueType::Text { .. }
                            | crate::forge::model::AlgorithmValueType::Regexp { .. }
                            | crate::forge::model::AlgorithmValueType::Bytes { .. }
                            | crate::forge::model::AlgorithmValueType::Optional { .. }
                            | crate::forge::model::AlgorithmValueType::Record { .. }
                            | crate::forge::model::AlgorithmValueType::Union { .. }
                            | crate::forge::model::AlgorithmValueType::List { .. }
                            | crate::forge::model::AlgorithmValueType::Map { .. }
                            | crate::forge::model::AlgorithmValueType::Set { .. }
                            | crate::forge::model::AlgorithmValueType::Decimal(_)
                            | crate::forge::model::AlgorithmValueType::Param { .. }
                            | crate::forge::model::AlgorithmValueType::JsonObject(_)
                            | crate::forge::model::AlgorithmValueType::Inductive { .. } => {
                                return None
                            }
                        };
                        Some(ListReturn {
                            params,
                            elem,
                            max_size: m.signature.returns_max_size()?,
                        })
                    });
                // Said once, here, where every condition is known: a statechart that
                // calls an algorithm returning a list and is refused is told which of
                // them it fails, not that "an imported algorithm may return a list".
                let list_refusal = if list_return.is_some() {
                    None
                } else {
                    m.signature
                        .return_type
                        .as_ref()
                        .and_then(|t| t.list_elem())
                        .map(|elem| {
                            if let Some(slot) = m
                                .signature
                                .params
                                .iter()
                                .find(|p| p.sce_type.scalar().is_none())
                            {
                                format!(
                                    "it takes {} `{}`, and a statechart hands an algorithm \
                                     scalars only",
                                    slot.sce_type.as_attr(),
                                    slot.name
                                )
                            } else if elem.record_alias().is_some() {
                                "it returns a list of records, and a statechart takes a list of \
                                 numbers or bools only"
                                    .to_string()
                            } else if matches!(
                                elem.scalar(),
                                Some(crate::forge::model::SceType::Enum(_))
                            ) {
                                "it returns a list of enum values, and a statechart takes a list of \
                                 numbers or bools only"
                                    .to_string()
                            } else if !m.signature.may_fail {
                                "it does not declare may-fail on its <sce:return>, which is how a \
                                 statechart receives the failure of a list that cannot be built \
                                 (a capacity it would pass, an overflow in its body): declare \
                                 may-fail=\"true\" there, or call it from a host"
                                    .to_string()
                            } else {
                                "it declares no returns-max-size, and the list variable it is \
                                 assigned to must be able to hold all the algorithm may return"
                                    .to_string()
                            }
                        })
                };
                return StatelessSignature {
                    host_only: Some(reason),
                    may_fail: m.signature.may_fail,
                    list_return,
                    list_refusal,
                    ..StatelessSignature::default()
                };
            }
            StatelessSignature {
                params: m
                    .signature
                    .params
                    .iter()
                    .filter_map(|p| p.sce_type.scalar().cloned())
                    .collect(),
                ret: m
                    .signature
                    .return_type
                    .as_ref()
                    .and_then(|t| t.scalar().cloned()),
                host_only: None,
                may_fail: m.signature.may_fail,
                list_return: None,
                list_refusal: None,
            }
        }
        _ => StatelessSignature::default(),
    }
}

/// Build a language-specific qualified function call from function name + namespace.
///
/// For stateless kinds the callsite replaces the user's alias (e.g.
/// `tempConvert(rawTemp)`) with a qualified path that resolves against the
/// `include_stmt` emitted by `resolve_single_import`. The pairings are:
///
/// * C++: `SCE::Generated::Pascal::funcName` — resolved by the `#include`
///   plus the fully-qualified namespace.
/// * Rust: `snake::func_name` — resolved by `use super::snake;` which brings
///   the imported file's module into scope.
/// * Go: `snake.FuncName` — package-qualified; import path itself is still
///   unresolved (see the `Go` branch of `resolve_single_import`).
/// * Python: `snake.func_name` — resolved by `from . import snake` which
///   exposes the module object as a local binding.
/// * Kotlin: bare `funcName` — the `import com.sce.generated.snake.*`
///   wildcard from `resolve_single_import` pulls every top-level function in
///   the imported package into scope, so a qualifier is unnecessary and
///   would in fact fail because Kotlin has no file-level namespace selector.
/// * Swift: `Pascal.funcName` — a static member of the caseless enum the unit
///   declares, in the module the caller is in, so nothing is imported.
pub(crate) fn build_qualified_call(
    func_name: &str,
    namespace: &str,
    language: &crate::language::Language,
) -> String {
    match language {
        crate::language::Language::Cpp => format!("{namespace}::{func_name}"),
        crate::language::Language::Kotlin => func_name.to_string(),
        crate::language::Language::Rust => format!("{namespace}::{func_name}"),
        crate::language::Language::Go => format!("{namespace}.{func_name}"),
        crate::language::Language::Python => format!("{namespace}.{func_name}"),
        // C has no namespace mechanism — convention prefixes the module
        // name onto every exported function so cross-file imports never
        // collide. RFC §synth-5-J-1 standardises on `<module>_<func>` to mirror
        // POSIX / lwIP / FreeRTOS style. Routed through the W1 SSOT
        // `forge_c11_flat` so the definition sites and this callsite flatten
        // identically (`namespace` is already snake — the op is idempotent).
        crate::language::Language::C11 => {
            crate::forge::unit_names::forge_c11_flat(namespace, func_name)
        }
        // A static member of the caseless enum the unit's `<Pascal>` names
        // ([`import_identity::forge_import_identity`]).
        crate::language::Language::Swift => format!("{namespace}.{func_name}"),
    }
}

/// [`build_qualified_call`] for a document known to be an `algorithm`, with the
/// one kind-specific exception the generic `<namespace>_<func>` C11 shape cannot
/// express ([`StatelessFunction::qualified_call`]).
///
/// `render_algorithm`'s C11 arm emits the function under its bare `name=`
/// symbol with **no** module prefix (the module *is* the function), so a
/// cross-doc call must be that bare symbol — `build_qualified_call`'s
/// `<namespace>_<func>` would compose `bytes_equal_bytes_equal` against
/// the defined `bytes_equal` and dangle. Every other C11 stateless kind
/// (lookup / condition) prefixes the module name onto its emitted symbol
/// (`<name>_<output>` / `<name>_check`), so the generic shape is correct
/// for them. The one place the `algorithm` exception lives, so a forge kind
/// and a statechart calling the same function spell it alike.
pub(crate) fn algorithm_qualified_call(
    func_name: &str,
    namespace: &str,
    language: &crate::language::Language,
) -> String {
    if matches!(language, crate::language::Language::C11) {
        return func_name.to_string();
    }
    build_qualified_call(func_name, namespace, language)
}
