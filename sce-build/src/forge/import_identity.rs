// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What an import is named by in each target language, which follows from the name
//! of the document it imports and from where the build says that document's unit
//! stands, before anything of the document is read.

use crate::forge::unit_names::{
    go_package_alias, go_package_import, kotlin_forge_package, python_module_alias,
    python_module_import, rust_module_use,
};
use crate::letter_case;

/// Single source of truth for normalizing `go_module_prefix`. Strips
/// the trailing `/` (harmless duplication in user input like
/// `"github.com/acme/generated/"`) and returns the canonical form. Both
/// the validator and the Go emitter go through this helper so the trim
/// rule is expressed exactly once.
pub fn normalized_go_prefix(options: &crate::compile_options::ForgeCompileOptions) -> Option<&str> {
    options
        .go_module_prefix
        .as_deref()
        .map(|p| p.trim_end_matches('/'))
}

/// The name-derived subset of an import's emission context: the
/// `#include` / `use` / `import` statement and the namespace / type
/// names that depend solely on the imported document's *canonical
/// identity*. Every field is a pure function of
/// `(canonical_name, lang, is_stateful)` (plus the Go module prefix).
///
/// This split exists because the pipeline learns the canonical identity
/// twice: `forge::generator::resolve_single_import` runs *before* the imported document
/// is parsed and can only see the import's file stem, while
/// `validate_and_enrich_imports` runs *after* the parse and holds the
/// authoritative [`crate::forge::model::ForgeDocument::name`]. The two agree for every kind
/// whose model name equals its file stem (all kinds derive their name
/// from `label.identifier` = the stem, except `algorithm`, which honours
/// an explicit `name=` attribute). For an algorithm whose `name=`
/// diverges from its file stem, the imported document emits its file,
/// namespace, and symbols from `name()` (see `generate_forge`), so the
/// stem-based provisional identity dangles — the enrichment pass
/// recomputes it from `name()` to land the cross-doc reference on the
/// symbols the imported document actually emits.
pub struct ImportIdentity {
    pub include_stmt: String,
    pub type_name: String,
    pub namespace: String,
    pub member_type: String,
    /// [`crate::forge::import_context::ImportContext::module`].
    pub module: String,
}

/// Single source of truth for the per-language cross-doc identity matrix.
/// Both `forge::generator::resolve_single_import` (provisional, keyed on the file stem)
/// and `validate_and_enrich_imports` (authoritative, keyed on
/// `ForgeDocument::name`) route through here — no caller may re-derive
/// `include_stmt` / `namespace` / `member_type` from a name inline. The
/// stem-vs-name split being encoded in two places was the root cause of
/// the cross-doc `#include` / `use` / `import` dangle when `name != stem`.
pub fn forge_import_identity(
    canonical: &str,
    lang: &crate::language::Language,
    is_stateful: bool,
    options: &crate::compile_options::ForgeCompileOptions,
) -> ImportIdentity {
    use crate::language::Language;
    let pascal = letter_case::to_pascal_case(canonical.to_string());
    let snake = letter_case::to_snake_case(canonical.to_string());
    match lang {
        // A Swift unit is a file of the module that calls it, and a module's files
        // see one another's declarations, so there is no line to write. A
        // stateless unit's functions are static members of the caseless enum its
        // `<Pascal>` names (`forge/swift/algorithm.swift.jinja2`): a call is
        // qualified by the enum, which a member of the calling type cannot hide as
        // it would hide a free function of the same name.
        //
        // A document whose unit the build names by its module (docs/adr/0174, D1)
        // lives in another module, which the unit imports whole: the unit's
        // declarations are public and keep their names there, and no sibling of
        // it is written.
        Language::Swift => ImportIdentity {
            include_stmt: crate::forge::extern_unit::path_of(&options.externs, canonical)
                .map(|module| format!("import {module}"))
                .unwrap_or_default(),
            type_name: pascal.clone(),
            namespace: pascal.clone(),
            member_type: pascal,
            module: String::new(),
        },
        // RFC §synth-5-A: free function / struct in `namespace SCE::Generated::<Pascal>`.
        // A document whose unit the build names by its header (docs/adr/0174,
        // D1) is included from there; its types keep their generated names.
        Language::Cpp => ImportIdentity {
            include_stmt: c_family_include(options, canonical, &snake),
            type_name: pascal.clone(),
            namespace: format!("SCE::Generated::{pascal}"),
            member_type: format!("::SCE::Generated::{pascal}::{pascal}"),
            module: String::new(),
        },
        // Every imported kind lives in its own sibling package
        // (`com.sce.generated.<snake>`); the wildcard import brings the
        // class (stateful) or free functions (stateless) into scope.
        //
        // A document whose unit the build names by its package (docs/adr/0174,
        // D1) is imported from that same package, the one its own generation
        // declares whatever the build (`crate::forge::extern_unit::check`
        // refuses any other), and no sibling of it is written.
        Language::Kotlin => ImportIdentity {
            include_stmt: format!("import {}.*", kotlin_forge_package(&snake)),
            type_name: pascal.clone(),
            namespace: pascal.clone(),
            member_type: pascal,
            module: String::new(),
        },
        // Stateful kinds generate a Pascal-named struct (import the type
        // directly); stateless kinds emit free functions (import the
        // module path so `build_qualified_call`'s `snake::func(...)`
        // resolves).
        //
        // A document whose unit the build names by its path (docs/adr/0174, D1)
        // is brought in from there, under the name every reference to it is
        // spelled by, and no sibling of it is written.
        Language::Rust => {
            let module = match crate::forge::extern_unit::path_of(&options.externs, canonical) {
                Some(path) => path.to_string(),
                None => format!("super::{snake}"),
            };
            ImportIdentity {
                include_stmt: if is_stateful {
                    format!("use {module}::{pascal};")
                } else {
                    rust_module_use(&module, &snake)
                },
                type_name: pascal.clone(),
                namespace: snake,
                member_type: pascal,
                module,
            }
        }
        // `resolve_imports` validates `go_module_prefix` up front, so a
        // `None` here is an internal invariant violation — the explicit
        // message carries the bug's location.
        Language::Go => {
            // A STATELESS import is reached through the package qualifier in
            // the body of the importing function (`snake.Func(…)`), where an
            // author's local of that name would hide it, so the package is
            // imported under `go_package_alias`. A STATEFUL one is held as a
            // member and used by its type at the package level, never beside
            // an author's locals, and a codec reaches its sibling through
            // the package's own name in a dozen places that are not names an
            // author chooses: it keeps the package's name.
            // The path below the module is the package directory
            // `forge_unit_dir` places the imported unit in: the document's
            // snake-cased name. A document whose unit the build names by its
            // import path (docs/adr/0174, D1) is imported from there, and no
            // sibling of it is written: the package there is the one the
            // document's own generation writes, so it declares the same name.
            let path = match crate::forge::extern_unit::path_of(&options.externs, canonical) {
                Some(path) => path.to_string(),
                None => {
                    let prefix = normalized_go_prefix(options).expect(
                        "resolve_imports must validate go_module_prefix before reaching Go arm",
                    );
                    format!("{prefix}/{snake}")
                }
            };
            let (include_stmt, qualifier) = if is_stateful {
                (go_package_import(&path, &snake), snake.clone())
            } else {
                let alias = go_package_alias(&snake);
                (format!("\t{alias} \"{path}\""), alias)
            };
            ImportIdentity {
                include_stmt,
                type_name: pascal.clone(),
                namespace: qualifier.clone(),
                member_type: format!("{qualifier}.{pascal}"),
                module: String::new(),
            }
        }
        // Stateful kinds expose a dataclass (`from .snake import Pascal`);
        // stateless kinds only emit free functions (import the module so
        // `build_qualified_call`'s `alias.func(...)` resolves), and are
        // imported under `python_module_alias` so that no name an author gave a
        // local can replace the module in the function that calls it.
        //
        // A document whose unit the build names by its module path
        // (docs/adr/0174, D1) is imported from there, absolute or relative, and
        // no sibling of it is written.
        Language::Python => {
            let named = crate::forge::extern_unit::path_of(&options.externs, canonical);
            let (include_stmt, qualifier) = if is_stateful {
                let module = named.map_or_else(|| format!(".{snake}"), str::to_string);
                (format!("from {module} import {pascal}"), snake.clone())
            } else {
                let alias = python_module_alias(&snake);
                let line = match named {
                    Some(module) => python_module_import(module, &alias),
                    None => format!("from . import {snake} as {alias}"),
                };
                (line, alias)
            };
            ImportIdentity {
                include_stmt,
                type_name: pascal.clone(),
                namespace: qualifier,
                member_type: pascal,
                module: String::new(),
            }
        }
        // RFC §synth-5-J-1: C11 has no namespace concept — plain
        // `#include "<snake>.h"`; the module name rides as a function
        // prefix at every callsite (see `build_qualified_call`). For
        // stateful imports `member_type` is the imported document's
        // typedef'd struct name (`<snake>_t`).
        Language::C11 => ImportIdentity {
            include_stmt: c_family_include(options, canonical, &snake),
            type_name: pascal.clone(),
            namespace: snake.clone(),
            member_type: format!("{snake}_t"),
            module: String::new(),
        },
    }
}

/// The C or C++ line that includes the header of the forge document named
/// `canonical`: the header the build names for it (docs/adr/0174, D1), or the
/// sibling `<snake>.h` the build writes beside the importer.
fn c_family_include(
    options: &crate::compile_options::ForgeCompileOptions,
    canonical: &str,
    snake: &str,
) -> String {
    match crate::forge::extern_unit::path_of(&options.externs, canonical) {
        Some(header) => format!("#include \"{header}\""),
        None => format!("#include \"{snake}.h\""),
    }
}
