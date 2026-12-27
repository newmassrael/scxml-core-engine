// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the unit generated from a forge document is named, in each target
//! language, and what the unit calls the functions and types it declares: the
//! one spelling the unit's own printer and every document that imports it write.

use crate::forge::error::GenerateError;
use crate::forge::local_spelling::{GO_GENERATED_PREFIX, PYTHON_GENERATED_PREFIX};
use crate::letter_case;

/// The Go import spec of the package at `path`, the unit of an imported
/// document, under `name`, the name every reference to the package is
/// qualified by: bare when the path's last element is that name, as the
/// sibling's `<module>/<snake>` is, and under the name otherwise, since a
/// path the build names (docs/adr/0174, D1) may end in any element while the
/// package keeps the name its own generation gave it.
pub(crate) fn go_package_import(path: &str, name: &str) -> String {
    if path.rsplit('/').next() == Some(name) {
        format!("\t\"{path}\"")
    } else {
        format!("\t{name} \"{path}\"")
    }
}

/// The Python line that imports the module `module`, the unit of an imported
/// document the build names by its path (docs/adr/0174, D1), as `alias`: a
/// dotted path, relative when it begins with dots, imported from its package
/// where it has one, and by its whole name where it is a top-level module.
pub(crate) fn python_module_import(module: &str, alias: &str) -> String {
    let dots = module.len() - module.trim_start_matches('.').len();
    let (package, name) = match module[dots..].rsplit_once('.') {
        Some((parent, name)) => (format!("{}{parent}", &module[..dots]), name),
        None => (module[..dots].to_string(), &module[dots..]),
    };
    if package.is_empty() {
        format!("import {name} as {alias}")
    } else {
        format!("from {package} import {name} as {alias}")
    }
}

/// The Rust line that brings the module at `path`, the unit of an imported
/// document (its sibling `super::<snake>`, or the module the build names for
/// it, docs/adr/0174, D1), into scope as `snake`, the name every reference to
/// the document's unit is qualified by: the module's own name when it is that,
/// an alias otherwise.
pub(crate) fn rust_module_use(path: &str, snake: &str) -> String {
    if path.rsplit("::").next() == Some(snake) {
        format!("use {path};")
    } else {
        format!("use {path} as {snake};")
    }
}

/// The Kotlin package every forge document's unit is generated under, one
/// package per document below it (`<this>.<snake>`), whatever
/// `--kotlin-package-prefix` a statechart is given: an importer cannot know the
/// prefix another run chose, so the package it names an import by is fixed.
pub const KOTLIN_FORGE_PACKAGE_ROOT: &str = "com.sce.generated";

/// The Kotlin package of the unit generated from the forge document whose
/// snake-cased name is `snake` — what an importer's `import <package>.*` names,
/// what the unit's own `package` line declares, and what a Kotlin forge
/// template writes through the `kotlin_forge_package` filter
/// (`crate::generator::new_env`), so no template spells the root itself.
pub fn kotlin_forge_package(snake: &str) -> String {
    format!("{KOTLIN_FORGE_PACKAGE_ROOT}.{snake}")
}

/// The declaration `name` of the unit of the forge document `document`,
/// written by its package (`com.sce.generated.<snake>.<name>`): how a Kotlin
/// unit names a declaration of another document where a name of its own, or a
/// second import, could hide the bare one.
pub fn kotlin_qualified(document: &str, name: &str) -> String {
    format!(
        "{}.{name}",
        kotlin_forge_package(&letter_case::to_snake_case(document.to_string()))
    )
}

/// Where the unit generated from the forge document named `canonical` lives,
/// as a directory below the root an importer's import line resolves against.
///
/// Read off the same names [`crate::forge::import_identity::forge_import_identity`] writes the import line
/// from, so the directory a document is placed in and the package its importers
/// name cannot disagree: for Kotlin, the package `import com.sce.generated.<snake>.*`
/// names, one directory per segment; for Go, the package directory
/// `"<module>/<snake>"` names below the module; and for the four languages
/// whose importers name a sibling of the same directory (Rust `use super::`,
/// Python `from .`, C++ and C11 `#include "<snake>.h"`), the root itself. Swift
/// writes no import line: its units are files of one module, which names every
/// type of every unit in it, so a unit lives at the root too, as a machine does
/// ([`crate::machine_unit::machine_unit_dir`]) and as the committed Swift trees hold
/// them (one SwiftPM target, a file a document).
pub fn forge_unit_dir(canonical: &str, lang: crate::language::Language) -> std::path::PathBuf {
    use crate::language::Language;
    let snake = letter_case::to_snake_case(canonical.to_string());
    match lang {
        Language::Kotlin => {
            let package = kotlin_forge_package(&snake);
            package.split('.').collect()
        }
        Language::Go => std::path::PathBuf::from(snake),
        Language::Cpp | Language::Rust | Language::Python | Language::C11 | Language::Swift => {
            std::path::PathBuf::new()
        }
    }
}

/// The type the enum document `enum_name` declares, as a document that imports it
/// names it in `lang`: what an imported enum's references join a variant to
/// ([`crate::forge::enum_naming::variant_ref`], through
/// `ImportContext::enum_qualified_type`), and what a `sce-static` machine's adapter
/// names the algorithm's enum by.
pub fn enum_qualified_type(enum_name: &str, lang: crate::language::Language) -> String {
    use crate::language::Language;
    let pascal = letter_case::to_pascal_case(enum_name.to_string());
    let snake = letter_case::to_snake_case(enum_name.to_string());
    match lang {
        // A file of the module that names it: the enum, bare.
        Language::Swift => pascal,
        Language::Cpp => format!("SCE::Generated::{pascal}::{pascal}"),
        Language::Rust => format!("{snake}::{pascal}"),
        // The `import com.sce.generated.<snake>.*` wildcard an import writes
        // brings the enum class into unqualified scope.
        Language::Kotlin => pascal,
        Language::Go => format!("{}.{pascal}", go_package_alias(&snake)),
        Language::Python => format!("{}.{pascal}", python_module_alias(&snake)),
        // C has no namespace: the typedef's `_t` is what tells it apart, so a
        // cross-document reference resolves through the typedef alone.
        Language::C11 => format!("{pascal}_t"),
    }
}

/// The prefix of the C11 symbols of the codec named `name`: its struct
/// `{prefix}_t`, its `{prefix}_decode` and `{prefix}_encode`, and what a
/// printed codec declares besides (`{prefix}_source_ref_t`,
/// `{prefix}_encode_source`, `{prefix}_input_{input}`). The codec spells its
/// own symbols from it ([`insert_c_codec_symbols`]), and a codec that holds it
/// names them by it: an alias its import gives it is a name of the importer,
/// which the held codec's header never declares.
pub fn c11_codec_prefix(name: &str) -> String {
    letter_case::to_snake_case(name.to_string())
}

/// The type of the value of the C11 codec whose symbols begin `prefix`
/// ([`c11_codec_prefix`]) that borrows the byte string it was decoded from
/// (docs/adr/0111, amendment of 2026-12-08, "a C11 decode lends the byte
/// string it reads"). The codec declares it where it has a byte string to lend
/// ([`crate::forge::model::CodecModel::c11_lent_bytes`]), and a link that decodes a row's value by
/// the codec names it by this.
pub fn c11_borrowed_type(prefix: &str) -> String {
    format!("{prefix}_borrowed_t")
}

/// The decode into [`c11_borrowed_type`] of the C11 codec whose symbols begin
/// `prefix`.
pub fn c11_decode_borrowed(prefix: &str) -> String {
    format!("{prefix}_decode_borrowed")
}

/// The C11 codec's flat-scope identifiers, one spelling for every C11 codec
/// template — the positional one and `forge::cbor_codec`'s — derived from the
/// codec's name: `<snake>_t`, `<snake>_decode`, `<snake>_encode`,
/// `<snake>_encode_to_buf`, `<UPPER>_MIN_BYTES` / `<UPPER>_MAX_BYTES` and
/// `<UPPER>_DEFAULT_INIT`.
pub fn insert_c_codec_symbols(ctx: &mut serde_json::Map<String, serde_json::Value>, name: &str) {
    let snake = c11_codec_prefix(name);
    let upper = to_upper_snake(name);
    ctx.insert("c_struct_typedef".into(), format!("{snake}_t").into());
    ctx.insert(
        "c_encoded_typedef".into(),
        format!("{snake}_encoded_t").into(),
    );
    ctx.insert("c_decode_func".into(), format!("{snake}_decode").into());
    // docs/adr/0111, amendment of 2026-12-08: the value whose byte string is a
    // view of the frame and the decode into it, which a codec declares where
    // it has a byte string to lend ([`CodecModel::c11_lent_bytes`]).
    ctx.insert(
        "c_borrowed_typedef".into(),
        c11_borrowed_type(&snake).into(),
    );
    ctx.insert(
        "c_decode_borrowed_func".into(),
        c11_decode_borrowed(&snake).into(),
    );
    ctx.insert("c_encode_func".into(), format!("{snake}_encode").into());
    // RFC §synth-5-B item B1: heap-free convenience facade name —
    // `{snake}_encode_to_buf(self, buf, cap, *out_len)` initialises a
    // writer over the caller-owned buffer and forwards into the
    // writer-based primary `{snake}_encode`.
    ctx.insert(
        "c_encode_to_buf_func".into(),
        format!("{snake}_encode_to_buf").into(),
    );
    ctx.insert(
        "c_max_bytes_macro".into(),
        format!("{upper}_MAX_BYTES").into(),
    );
    ctx.insert(
        "c_min_bytes_macro".into(),
        format!("{upper}_MIN_BYTES").into(),
    );
    // RFC variant-default-uniformity on C11: macro name for
    // the codec's `_DEFAULT_INIT` designated-initializer
    // (`<UPPER>_DEFAULT_INIT`). Emission is gated on
    // `has_flag_default` or a declared default arm so codecs that
    // don't opt in stay byte-identical with pre-uniformity goldens.
    ctx.insert(
        "c_default_init_macro".into(),
        format!("{upper}_DEFAULT_INIT").into(),
    );
    ctx.insert("c_struct_snake".into(), snake.into());
}

/// The C11 function a validator `name` checks its inputs with,
/// `<snake(name)>_validate`: the free function of a validator that keeps nothing
/// from one check to the next, and the one that takes its state first otherwise.
pub fn c11_validate_function(name: &str) -> String {
    format!("{}_validate", letter_case::to_snake_case(name.to_string()))
}

/// What a caller that keeps no validator of its own writes for one check by the
/// validator document `document_name`, whose import names it under `namespace`
/// (the stateless form of [`crate::forge::import_identity::forge_import_identity`]): a validator built for the
/// call and asked once, which answers its `ValidationResult`. The struct, its
/// constructor and its method are the ones `forge::generator::render_validator` declares —
/// `<Pascal>` (`New<Pascal>` on Go) and `validate` (`Validate` on Go) — and on C11
/// the free function a validator that keeps nothing declares
/// ([`c11_validate_function`]). Only such a validator is called this way: one with
/// a rate-of-change rule or a stateful import keeps what it read, and a validator
/// built for each call would forget it ([`crate::forge::static_imports`]).
pub(crate) fn validator_check_call(
    document_name: &str,
    namespace: &str,
    lang: crate::language::Language,
) -> String {
    use crate::language::Language;
    let pascal = letter_case::to_pascal_case(document_name.to_string());
    match lang {
        Language::Rust => format!("{namespace}::{pascal}::new().validate"),
        Language::Cpp => format!("{namespace}::{pascal}{{}}.validate"),
        // The `import com.sce.generated.<snake>.*` an import writes brings the class
        // into unqualified scope.
        Language::Kotlin => format!("{pascal}().validate"),
        Language::Go => format!("{namespace}.New{pascal}().Validate"),
        Language::Python => format!("{namespace}.{pascal}().validate"),
        Language::C11 => c11_validate_function(document_name),
        // The class is a type of the module the caller is in, so nothing qualifies it.
        Language::Swift => format!("{pascal}().validate"),
    }
}

/// The name a generated Go file imports a sibling generated package under, and
/// the qualifier every reference to it carries (`sce_condition_threshold.New…`).
///
/// The package's own name (`condition_threshold`) is the imported document's
/// name, which the author of the IMPORTING document never chose and cannot
/// see: an input, a variable or a parameter that happens to carry it hides the
/// package for the rest of the function, and a call through it is a call on
/// that local (`not enough arguments`, or `imported and not used`). Under the
/// generator's own prefix the alias cannot be one of the author's names, which
/// the shift keeps off every name that begins `sce`; the underscore after the
/// prefix keeps it off the generator's own camelCase names (`sceSelf`), which a
/// document named `self` would otherwise reach.
///
/// One function for every site that writes the qualifier, so the import and
/// the references to it cannot name different packages.
pub fn go_package_alias(snake: &str) -> String {
    format!("{GO_GENERATED_PREFIX}_{snake}")
}

/// The type the unit of the union document `document` declares, as a unit of
/// `lang` that imports it names it (docs/adr/0092, section 7): Rust through the
/// sibling module its `use super::<snake>;` brings in (`<snake>::<Pascal>`),
/// Kotlin by the sealed interface the wildcard import of the unit's package
/// brings in (`<Pascal>`), Go by the value struct of the package its import
/// binds to [`go_package_alias`] (`sce_<snake>.<Pascal>`), C++ by the struct
/// of the namespace its `#include` brings in (`SCE::Generated::<Pascal>::<Pascal>`),
/// Swift by the enum of the module its units are files of (`<Pascal>`), Python
/// by the class of the module its import binds to [`python_module_alias`]
/// (`sce_<snake>.<Pascal>`), and C11 by the typedef its `#include` declares
/// (`<snake>_t`), as an imported record's payload type is named
/// ([`crate::forge::payload_names::event_schema_payload_type`]). What an algorithm's union is spelled as
/// (`forge::generator::algorithm_union_type`), what a Go test template names a union by, and
/// what a statechart's adapter maps the machine's own sum into
/// (`crate::forge::static_lowering`). Every backend names one, so a backend
/// added to [`crate::language::Language`] is asked for its spelling here.
pub fn union_unit_type(document: &str, lang: crate::language::Language) -> String {
    use crate::language::Language;
    let pascal = letter_case::to_pascal_case(document.to_string());
    let snake = letter_case::to_snake_case(document.to_string());
    match lang {
        Language::Rust => format!("{snake}::{pascal}"),
        Language::Kotlin => pascal,
        Language::Go => format!("{}.{pascal}", go_package_alias(&snake)),
        // The struct of the unit's namespace its `#include` brings in, as an
        // imported record's payload type is named.
        Language::Cpp => format!("SCE::Generated::{pascal}::{pascal}"),
        // Swift's units are files of one module, so the enum of the unit is named bare, as a
        // record's struct is.
        Language::Swift => pascal,
        // The class of the module its import binds, as an imported record's
        // payload class is named.
        Language::Python => format!("{}.{pascal}", python_module_alias(&snake)),
        // The typedef the unit's `#include` declares, named by its document as
        // a C11 import's type is (`<snake>_t`).
        Language::C11 => format!("{snake}_t"),
    }
}

/// The name of the C11 struct of the map locals the algorithm `symbol` holds in
/// its caller's storage (`forge::generator::C11AlgorithmMaps`).
pub fn c11_algorithm_maps_type(symbol: &str) -> String {
    format!("{symbol}_maps_t")
}

/// The name of the C11 struct of the working lists the algorithm `symbol`
/// builds (SCE_FORGE.md §4.12, v2) and of the storage of the calls it makes,
/// which its caller holds and hands by its address after the destination, or
/// after the parameters that take a value where it writes into none
/// (docs/adr/0082, sections 7 and 8).
pub fn c11_algorithm_work_type(symbol: &str) -> String {
    format!("{symbol}_work_t")
}

/// W1 symbol-name SSOT for the `algorithm` kind: the primary callable
/// symbol an algorithm document emits in `language`, before any cross-doc
/// qualification (RFC §synth-5-J-5).
///
/// This single source replaces the casing rule that was previously
/// re-encoded in three places — the per-backend template variable picked
/// for the function declaration (`{{ name }}` / `{{ name_pascal }}` /
/// `{{ name_camel }}`), the matching call-site in the test-vector sidecar,
/// and the `Algorithm` arm of [`crate::forge::stateless_function::StatelessFunction::symbol`]. The definition
/// site (`render_algorithm`), the call site (sidecar + cross-doc resolver),
/// and the test harness now all read this function, so the casing cannot
/// drift between where the symbol is defined and where it is called.
pub fn forge_algorithm_symbol(name: &str, language: crate::language::Language) -> String {
    use crate::language::Language;
    match language {
        // C11 emits snake_case identifiers (RFC §synth-5-J-1, matching standard
        // C library / Linux kernel style); Rust/Python share snake; Cpp's
        // free function in `namespace SCE::Generated::<Name>` also uses the
        // verbatim snake symbol (the namespace, not the symbol, carries the
        // Pascal name).
        Language::Rust | Language::Python | Language::C11 | Language::Cpp => {
            letter_case::to_snake_case(name.to_string())
        }
        // Swift's is a static function of the caseless enum the document's
        // `<Pascal>` names (`algorithm.swift.jinja2`), lowerCamelCase as Kotlin's.
        Language::Kotlin | Language::Swift => letter_case::to_camel_case(name.to_string()),
        Language::Go => letter_case::to_pascal_case(name.to_string()),
    }
}

/// W1 symbol-name SSOT: the C11 flat-namespace qualifier. C has no
/// namespaces, so a cross-doc symbol is flattened to `<snake(ns)>_<base>`
/// (flat-scope naming rule). This is the single source for that composition — the
/// definition sites (`forge::generator::forge_stateless_def_symbol`) and
/// [`crate::forge::stateless_function::build_qualified_call`] flatten the same way. `ns` is snake-cased here so
/// callers may pass a document name or an already-snake namespace (the
/// operation is idempotent on snake input).
pub fn forge_c11_flat(ns: &str, base: &str) -> String {
    format!("{}_{}", letter_case::to_snake_case(ns.to_string()), base)
}

/// W1 symbol-name SSOT for the `condition` kind: the bare call-base symbol —
/// the irreducible per-(kind, language) fact, before any namespace
/// qualification. [`crate::forge::stateless_function::StatelessFunction::symbol`] returns this verbatim;
/// `render_condition` and the conformance harness add the C11 flat prefix via
/// `forge::generator::forge_stateless_def_symbol`. Condition's idiomatic casing is camelCase
/// on Cpp/Kotlin (a free function, not a namespaced symbol like algorithm);
/// C11 uses the constant `check` disambiguator suffix so the flattened
/// `<snake(name)>_check` stays distinct from a bare `<name>`.
pub fn forge_condition_symbol(name: &str, language: crate::language::Language) -> String {
    use crate::language::Language;
    match language {
        Language::Go => letter_case::to_pascal_case(name.to_string()),
        Language::Rust | Language::Python => letter_case::to_snake_case(name.to_string()),
        // Swift's is a static function of the caseless enum the document's `<Pascal>`
        // names (`condition.swift.jinja2`), lowerCamelCase as Kotlin's.
        Language::Cpp | Language::Kotlin | Language::Swift => {
            letter_case::to_camel_case(name.to_string())
        }
        Language::C11 => "check".to_string(),
    }
}

/// W1 symbol-name SSOT for the `lookup` kind: the bare call-base symbol,
/// keyed on the OUTPUT id (a lookup names its accessor after what it returns)
/// with a `lookup`/`Lookup` verb prefix. C11 drops the verb and uses the bare
/// cased output id (so the flattened `<snake(name)>_<output>` keeps two
/// lookups with colliding output ids distinct in one TU);
/// `render_lookup`/conformance add the flat prefix via
/// `forge::generator::forge_stateless_def_symbol`.
pub fn forge_lookup_symbol(output_id: &str, language: crate::language::Language) -> String {
    use crate::language::Language;
    match language {
        Language::Go => format!(
            "Lookup{}",
            letter_case::to_pascal_case(output_id.to_string())
        ),
        // Swift's is a static function of the caseless enum the document's `<Pascal>`
        // names (`lookup.swift.jinja2`), lowerCamelCase as Kotlin's.
        Language::Cpp | Language::Kotlin | Language::Swift => {
            format!(
                "lookup{}",
                letter_case::to_pascal_case(output_id.to_string())
            )
        }
        Language::Rust | Language::Python => {
            format!(
                "lookup_{}",
                letter_case::to_snake_case(output_id.to_string())
            )
        }
        Language::C11 => letter_case::to_snake_case(output_id.to_string()),
    }
}

/// W1 symbol-name SSOT for the `transform` kind: the bare call-base symbol
/// for one output accessor, keyed on the output id with a `compute` verb
/// prefix. `render_transform` emits one per output; [`crate::forge::stateless_function::StatelessFunction::symbol`]
/// and the conformance harness read the same base. C11 adds the
/// `<snake(name)>_` flat prefix via `forge::generator::forge_stateless_def_symbol`.
pub fn forge_transform_symbol(output_id: &str, language: crate::language::Language) -> String {
    use crate::language::Language;
    match language {
        Language::Go => format!(
            "Compute{}",
            letter_case::to_pascal_case(output_id.to_string())
        ),
        // Swift's is a static function of the caseless enum the document's `<Pascal>`
        // names (`transform.swift.jinja2`), lowerCamelCase as Kotlin's.
        Language::Cpp | Language::Kotlin | Language::Swift => {
            format!(
                "compute{}",
                letter_case::to_pascal_case(output_id.to_string())
            )
        }
        Language::Rust | Language::Python | Language::C11 => {
            format!(
                "compute_{}",
                letter_case::to_snake_case(output_id.to_string())
            )
        }
    }
}

/// The name a generated Python module imports a stateless sibling module under,
/// and the qualifier every reference to it carries
/// (`sce_condition_threshold.condition_threshold(…)`).
///
/// The module's own name is the imported document's, which the author of the
/// importing one never chose: an input, a variable or a parameter that happens
/// to carry it replaces the module for the rest of the function, and a call
/// through it is an `AttributeError`. Under the generator's prefix the alias is
/// a name no author's can be, because [`crate::forge::local_spelling::python_local_spelling`] shifts every
/// one that begins with it. One function for every site that writes the
/// qualifier, so the import and the references to it cannot name different
/// modules.
pub fn python_module_alias(snake: &str) -> String {
    format!("{PYTHON_GENERATED_PREFIX}{snake}")
}

/// W1 symbol-name SSOT for the `interpolation` kind: the bare accessor
/// member, the constant `lookup` (exported as `Lookup` on Go). This is the
/// def≠call kind: `render_interpolation` defines it as a member of a
/// `<Pascal>` wrapper (and flattens to `<snake(name)>_lookup` on C11 via
/// `forge::generator::forge_stateless_def_symbol`); [`crate::forge::stateless_function::StatelessFunction::symbol`] wraps it in
/// the cross-doc qualifier (`<Pascal>::lookup` / `<Pascal>.lookup`) where the
/// wrapper is visible, returning the bare base on Go/Python/C11.
pub fn forge_interpolation_symbol(language: crate::language::Language) -> String {
    match language {
        crate::language::Language::Go => "Lookup".to_string(),
        crate::language::Language::Rust
        | crate::language::Language::Cpp
        | crate::language::Language::Kotlin
        | crate::language::Language::Python
        | crate::language::Language::C11
        // A static function of the caseless enum the document's `<Pascal>` names
        // (`interpolation.swift.jinja2`), which the enum's own name qualifies.
        | crate::language::Language::Swift => "lookup".to_string(),
    }
}

pub fn to_upper_snake(s: &str) -> String {
    letter_case::to_snake_case(s.to_string()).to_uppercase()
}

/// The include guard of a header generated for the unit `name`, `part` naming
/// a header of the unit beside its primary one (`_TEST`, `_OVER`, `_L2`,
/// `_EXTERNS`, `_SCHEDULER`) or empty for the primary one. A C11 guard is apart
/// from the C++ guard of the same unit and from every guard of the two forge
/// runtimes, so a C++ translation unit that includes the C11 header of a
/// document beside the C++ header of the same document keeps both.
pub fn header_guard(lang: crate::language::Language, name: &str, part: &str) -> String {
    let stem = to_upper_snake(name);
    match lang {
        crate::language::Language::C11 => format!("SCE_C_GENERATED_{stem}{part}_H"),
        crate::language::Language::Rust
        | crate::language::Language::Cpp
        | crate::language::Language::Kotlin
        | crate::language::Language::Go
        | crate::language::Language::Python
        | crate::language::Language::Swift => format!("SCE_FORGE_{stem}{part}_H"),
    }
}

/// The Go module path a generated unit imports its sibling packages under,
/// or the refusal that names what is wrong with the one given.
///
/// The one place the rule lives: a forge kind importing another and a
/// `sce-static` statechart calling an imported algorithm both write an import
/// line, and a Go import path has no valid bare form, so each asks here before
/// it writes one.
pub fn go_import_root(prefix: Option<&str>) -> Result<&str, GenerateError> {
    match prefix.map(|p| p.trim_end_matches('/')) {
        None => Err(GenerateError::InvalidConfig(
            "<sce:import> with language=go requires \
             ForgeCompileOptions.go_module_prefix. Go module-qualified \
             imports have no valid bare form; set this field to the \
             go.mod module path that hosts the generated packages \
             (e.g. \"github.com/acme/project/generated\")."
                .to_string(),
        )),
        Some("") => Err(GenerateError::InvalidConfig(
            "ForgeCompileOptions.go_module_prefix is empty; \
             supply a non-empty Go module path such as \
             \"github.com/acme/project/generated\"."
                .to_string(),
        )),
        Some(trimmed) if trimmed.chars().any(char::is_whitespace) => {
            let raw = prefix.unwrap_or("");
            Err(GenerateError::InvalidConfig(format!(
                "ForgeCompileOptions.go_module_prefix {raw:?} \
                 contains whitespace; Go import paths may not \
                 contain spaces or tabs."
            )))
        }
        Some(trimmed) => Ok(trimmed),
    }
}
