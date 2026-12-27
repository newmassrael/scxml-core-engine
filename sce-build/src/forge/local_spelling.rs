// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The name an id of a forge document is bound to in a function of its unit, in
//! each target language: the convention of the language, held apart from its
//! keywords and from the names the unit's own code takes.

use crate::forge::codegen_matrix::no_swift_emitter;

use crate::letter_case;

/// The class a case of a Kotlin union is nested in its sealed interface as:
/// its variant in Pascal case (docs/adr/0092, section 7, the Kotlin row).
pub fn kotlin_case_ident(variant: &str) -> String {
    letter_case::to_pascal_case(variant.to_string())
}

// ── EventSchema rendering (unified across backends) ──
//
// Lowers an `EventSchemaModel` to a per-backend payload struct. Each
// field's type is resolved through [`LangCtx::type_name`] so
// `SceType::Enum(EnumRef { alias })` reuses the imported Enum's
// emitted type (the single source of truth — EventSchema never
// re-emits enum variants). The 6 emission
// shapes:
//
//   * C++   `struct <Schema>Payload { ... };` in `namespace SCE::Generated::<Schema>`
//   * Rust  `#[derive(Debug, Clone, PartialEq)] pub struct <Schema>Payload { ... }`
//   * Kotlin `data class <Schema>Payload(val ...)`
//   * Go    `type <Schema>Payload struct { ... }` (camelCase field names)
//   * Python `@dataclass class <Schema>Payload: ...`
//   * C11   `typedef struct { ... } <Schema>Payload_t;`
//
// For each field whose `sce_type` resolves to an imported Enum, the
// per-backend type string carries the qualified name (cpp `SCE::Generated::<E>::<E>`,
// rust `<e>::<E>`, kotlin bare `<E>` under wildcard import, go `<e>.<E>`,
// python `<e>.<E>`, c11 `<E>_t`). The corresponding include / use /
// import directive surfaces via the per-backend list contexts
// (`enum_includes` for cpp/c, `rust_enum_imports` for rust,
// `kotlin_enum_imports` for kotlin, `go_enum_imports` for go,
// `python_enum_imports` for python).
/// The identifier an event-schema field `id` has on `lang`'s payload struct:
/// PascalCase on Go (the field must be exported), snake_case on Rust (the
/// crate denies `non_snake_case`), the id as written everywhere else.
///
/// ⚠ ONE rule for the struct and for every access to it. An algorithm that
/// takes a `record:<alias>` reads `a.wallTime`, and that member has to name
/// the field `render_event_schema` declared — so both ask this.
pub fn event_schema_field_ident(id: &str, lang: crate::language::Language) -> String {
    use crate::language::Language;
    match lang {
        Language::Go => letter_case::to_pascal_case(id.to_string()),
        Language::Rust => letter_case::to_snake_case(id.to_string()),
        // As written, which is how a machine's record names the same field
        // (`StaticTarget::record_field`); a name Swift reserves is refused where the
        // schema is read ([`swift_event_schema_unlowered`]).
        Language::Cpp | Language::C11 | Language::Kotlin | Language::Python | Language::Swift => {
            id.to_string()
        }
    }
}

/// Per-language local-binding name for a codec field id. Mirrors
/// `LangCtx::codec_field_id` so callers outside `LangCtx` (e.g. the
/// free-standing `generate_decode_expr`) resolve identifiers the same
/// way: Go PascalCase, Rust/Python/C11 snake_case, Cpp/Kotlin as-is.
///
/// ⚠ This is the name of the field as the GENERATED TYPE carries it — what a
/// caller writes (`value.len`, `cls(len=…)`) and what `self.<name>` reads on
/// an encode. It is not, for Python, the name a decode binds the value read to:
/// that is [`python_field_local`], which keeps an author's names from meeting
/// the builtins and the names the generated function itself uses.
pub fn codec_field_local_name(id: &str, lang: crate::language::Language) -> String {
    use crate::language::Language;
    match lang {
        Language::Go => letter_case::to_pascal_case(id.to_string()),
        Language::Rust | Language::Python | Language::C11 => {
            letter_case::to_snake_case(id.to_string())
        }
        // A Swift struct names a field as the document does.
        Language::Cpp | Language::Kotlin | Language::Swift => id.to_string(),
    }
}

/// The local a generated Python function binds a codec field's decoded value
/// to, and reads it back from.
///
/// The decoder is one function: it reads from `cursor`, calls `bytes(raw)` and
/// `range(…)`, builds the result with `cls(…)`, and binds a local per field in
/// that same scope. With the local named as the field is, an author's field
/// called `bytes` made `bytes = bytes(raw)` an `UnboundLocalError`, one called
/// `cursor` replaced the cursor the next field is read from, and one called
/// `cls` made `cls(…)` a call on an integer — each accepted by the parser and
/// generated without a word.
///
/// Refusing the names is not the answer: a wire specification calls its
/// fields `len`, `bytes`, `list`, `data`, and a generator whose output works
/// only while the author's names keep clear of its own has restricted the
/// author for its own convenience. So the two kinds of name are kept in
/// different places. Whatever the generator itself writes into a function — a
/// builtin, a parameter, a temporary such as `raw`, `value` or `_n` — has a
/// name that does not begin `f_`; the local an author's field becomes always
/// does. There is nothing to list and nothing to keep up to date, and
/// `a_python_codec_keeps_an_authors_names_apart_from_its_own` runs every name
/// that could be in the way, and checks that no name of the generator's own
/// begins `f_`, to hold it so.
///
/// The prefix is private to the function body. The dataclass attribute, the
/// keyword in `cls(len=f_len)`, the accessor and the encode's `self.len` are
/// the field's own name, unchanged.
pub fn python_field_local(id: &str) -> String {
    format!("f_{}", letter_case::to_snake_case(id.to_string()))
}

/// [`codec_field_local_name`] for a function that DECODES: the name a value
/// read off the wire is bound to and read back by a later field. Every
/// language but Python binds it under the field's own name.
pub fn codec_field_decode_local(id: &str, lang: crate::language::Language) -> String {
    match lang {
        crate::language::Language::Python => python_field_local(id),
        crate::language::Language::Rust
        | crate::language::Language::Cpp
        | crate::language::Language::Kotlin
        | crate::language::Language::Go
        | crate::language::Language::C11 => codec_field_local_name(id, lang),
        crate::language::Language::Swift => no_swift_emitter("codec_field_decode_local"),
    }
}

/// Go's predeclared identifiers: the universe scope the language fixes. A
/// parameter or a variable of one of these names is legal Go and hides what the
/// body calls (`uint16(b)` after a local `uint16`, `len(data)` after a local
/// `len`), so each is spelled under the shift ([`go_local_spelling`]).
const GO_UNIVERSE_NAMES: &[&str] = &[
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "comparable",
    "complex",
    "complex128",
    "complex64",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "imag",
    "int",
    "int16",
    "int32",
    "int64",
    "int8",
    "iota",
    "len",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint16",
    "uint32",
    "uint64",
    "uint8",
    "uintptr",
];

/// The prefix the Go generator keeps for what it writes itself: the temporaries
/// of a `may-fail` body (`sceErr`, `sceFailure`, `sceValue`, `sceCond1`) and the
/// alias it imports another algorithm under (`scealgorithm`). A prefix rather
/// than a list because the temporaries are numbered, and a list of the ones the
/// committed output shows is stale the day a body needs one more.
pub const GO_GENERATED_PREFIX: &str = "sce";

/// The receiver of a generated Go method of a forge kind whose inputs are the
/// method's PARAMETERS (filter, validator, observer): under the generator's own
/// prefix, so no input an author names can be it, and the one spelling the
/// templates (`go_receiver`) and the member accesses an import is reached by
/// (`stateful_import_method_renames`) both read.
pub const GO_FORGE_RECEIVER: &str = "sceSelf";

/// How a generated Go function of a forge kind spells a name the author gave a
/// parameter, a variable or a datum: as written, and with one more trailing `_`
/// when it is one the generated code reaches for itself — a predeclared
/// identifier, a package it names, or a name under the generator's own prefix.
///
/// One function for the declaration, every read and every call, so a name is
/// never escaped in one place and not another: a parameter declared `append_`
/// and read as `append` is the same defect from the other side (the declaration
/// was escaped and the read, which went through the expression emitter, was
/// not, and `append (built-in) must be called` was the compile error).
///
/// The escape is a SHIFT, not a suffix: a name whose stem (the name without its
/// trailing underscores) is reserved gets one more underscore, so `len` is
/// `len_` and an author's own `len_` is `len__`. Appending `_` to a listed name
/// would send `len` and `len_` to one spelling, and two variables the document
/// keeps apart would be one in the generated code; the shift is injective, so
/// no pair of names can meet and nothing has to be refused for it.
///
/// A Go KEYWORD is not escaped here: it is refused in the document, for every
/// backend at once, like any other reserved word.
pub fn go_local_spelling(id: &str) -> String {
    go_local_spelling_beside(id, &[])
}

/// `go_local_spelling` for a function that also has package-level names of its
/// own to keep a local off: a name whose stem starts with one of `prefixes` is
/// shifted too (a lookup's `Gear` enum and its `GearFirst` constants, which an
/// input called `GearFirst` would hide in the body that returns them).
///
/// Still one shift decided by the stem alone, so still injective.
pub fn go_local_spelling_beside(id: &str, prefixes: &[&str]) -> String {
    let stem = id.trim_end_matches('_');
    let reserved = GO_UNIVERSE_NAMES.contains(&stem)
        || GO_RUNTIME_PACKAGES.contains(&stem)
        || crate::std_imports::GO_PACKAGES.contains(&stem)
        || stem.starts_with(GO_GENERATED_PREFIX)
        || GO_GENERATED_PACKAGE_NAMES.contains(&stem)
        || GO_METHOD_BOUND_NAMES.contains(&stem)
        || GO_GENERATED_PACKAGE_PREFIXES
            .iter()
            .any(|p| stem.starts_with(p))
        || prefixes.iter().any(|p| stem.starts_with(p));
    if reserved {
        format!("{id}_")
    } else {
        id.to_string()
    }
}

/// The spelling a field id takes as a local variable or parameter.
pub fn forge_local_id(id: &str, language: crate::language::Language) -> String {
    use crate::language::Language;
    match language {
        Language::Rust => rust_local_spelling(id),
        Language::C11 => c11_local_spelling(id),
        Language::Python => python_local_spelling(id),
        Language::Go => go_local_spelling(id),
        Language::Cpp => cpp_local_spelling(id),
        Language::Kotlin => kotlin_local_spelling(id),
        Language::Swift => swift_local_spelling(id),
    }
}

/// How a local the author named — a parameter, a variable of an algorithm, the item
/// of a `<foreach>` — is spelled in Swift, where it is declared and where it is read.
///
/// A type is capitalised in Swift and a local is not, so a local spelled as one hides
/// it: the author's `Checked` hides the forge runtime's, `String` the standard
/// library's. A name whose stem (the name without its trailing underscores) is
/// capitalised, or is the generator's own (`sceFailure`, `sce_x`), gets one more
/// underscore, so an author's own `Foo_` is `Foo__` and no two names meet.
///
/// One function for the declaration, every read and every call.
pub fn swift_local_spelling(id: &str) -> String {
    let stem = id.trim_end_matches('_');
    let capital = stem.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    let own_prefix = stem.starts_with("sce_")
        || stem
            .strip_prefix("sce")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase());
    if capital || own_prefix {
        format!("{id}_")
    } else {
        id.to_string()
    }
}

/// The names a generated Python function of a forge kind (algorithm,
/// validator, transform, interpolation, condition, filter, lookup, observer)
/// reaches for that are not the author's: a builtin its code calls, and the
/// module-level names its template or runtime defines.
///
/// A name an author gives a parameter or a variable is a LOCAL of the function
/// that also calls `len(…)`, `abs(…)`, `bytes(…)`, so a local of that spelling
/// hides what the next line calls — and says nothing: `abs = abs(x - prev)`
/// is an `UnboundLocalError` or a call on a number, `bytes(out)` after a local
/// `bytes` is a call on a bytes object, and a validator input called `delta`
/// was overwritten by the template's own `delta` and stored the difference as
/// its previous value. A wire or sensor specification calls things `len`,
/// `bytes`, `str`; a generator that is right only when the author's names keep
/// clear of its own has put its convenience on the author.
///
/// Lowercase, because a local is always spelled by [`crate::letter_case::to_snake_case`]
/// and so can only meet a lowercase name; `ValidationResult` and `State`
/// cannot be one.
///
/// The underscore-led temporaries a template writes (`_lookup`, `_delta`,
/// `_events`) are here too. They are the generator's by convention, and an
/// author may write a name that begins with `_`; the convention keeps the
/// generator's names out of the way of the author's only when the author's
/// do not begin that way, which nothing promises.
///
/// The list is what the output shows, not a guess:
/// `a_python_codec_keeps_an_authors_names_apart_from_its_own` (codec) and
/// `a_python_kind_keeps_an_authors_names_apart_from_its_own` (the other kinds)
/// derive every name the committed Python uses, run each as the author's
/// name, and fail on the one that breaks — so a template that starts using one
/// more builtin extends this list or fails there.
pub const PYTHON_GENERATED_NAMES: &[&str] = &[
    "_delta",
    "_events",
    "_lookup",
    "abs",
    "abstractmethod",
    "bilinear",
    "bool",
    "bytearray",
    "bytes",
    "dataclass",
    "float",
    "frozenset",
    "int",
    "len",
    "linear",
    "lookup",
    "max",
    "min",
    // The decorator a procedure's and a validator's reader of a held import
    // is written under (docs/adr/0213, D1 form 3).
    "property",
    "sce_algorithm",
    "str",
    "super",
    "tuple",
];

/// How a Python function of a forge kind spells a name the author gave a
/// parameter, a variable or a datum: snake_case, and a trailing `_` (PEP 8's
/// spelling for a name that would otherwise hide a builtin) when the result is
/// one of [`PYTHON_GENERATED_NAMES`].
///
/// One function for the declaration, every read and every call: a parameter
/// declared `abs_` and read as `abs` is the same defect from the other side.
///
/// The escape is a SHIFT, not a suffix: a name whose stem (the name without its
/// trailing underscores) is on the list gets one more underscore, so `len` is
/// `len_` and an author's own `len_` is `len__`. A plain "append `_` to a listed
/// name" would send `len` and `len_` to the same spelling, and two variables
/// that the document keeps apart would be one in the generated code; the shift
/// is injective, so no pair of names can meet and nothing has to be refused.
pub fn python_local_spelling(id: &str) -> String {
    let snake = letter_case::to_snake_case(id.to_string());
    // A name under the generator's prefix is never the author's: the module
    // aliases a stateless import is brought in under (`python_module_alias`)
    // are, and a list could not name them, since each is a document's own name.
    if snake
        .trim_end_matches('_')
        .starts_with(PYTHON_GENERATED_PREFIX)
    {
        return format!("{snake}_");
    }
    shift_escape(snake, PYTHON_GENERATED_NAMES)
}

/// How a generated C function of a forge kind spells a name the author gave a
/// parameter, a variable or a datum: snake_case, and with one more trailing `_`
/// when it is one the generated code reaches for itself — a name in
/// [`C11_RESERVED_NAMES`], one that begins `_` (`_st`, which is the state a
/// validator is handed), or one that ends `_t`, which is a typedef name (POSIX
/// reserves the suffix for them, and the generated code declares one for each
/// type of the document). A name that begins `sce_`, the generator's own
/// prefix, gets two ([`beside_the_generators`]).
///
/// One function for the declaration, every read and every call, and a SHIFT
/// like the other backends': a name whose stem (the name without its trailing
/// underscores) is reserved gets one more underscore, so an author's own
/// `size_t_` is `size_t__` and no two names meet.
pub fn c11_local_spelling(id: &str) -> String {
    let snake = letter_case::to_snake_case(id.to_string());
    let stem = snake.trim_end_matches('_');
    if stem.starts_with("sce_") {
        beside_the_generators(&snake)
    } else if snake.starts_with('_') || stem.ends_with("_t") || C11_RESERVED_NAMES.contains(&stem) {
        format!("{snake}_")
    } else {
        snake
    }
}

/// `id`, a name the author wrote under the prefix the C and C++ generators keep,
/// with two more trailing `_`. A local they write themselves is `sce_` and ends
/// in none (`sce_keys`, `sce_self`) or in one (`sce_failure_`, `sce_value_`,
/// `sce_out_`), so one more would give an author's `sce_failure` the
/// generator's own name in the same function.
fn beside_the_generators(id: &str) -> String {
    format!("{id}__")
}

/// How a generated C++ function of a forge kind spells a name the author gave a
/// parameter, a variable or a datum: as written, and with one more trailing `_`
/// when it is one the generated code reaches for itself — a name in
/// [`CPP_RESERVED_NAMES`], one that begins `SCE_` (`SCE_FORGE_…_H`, an include
/// guard, which a macro of that name would expand), or one that already ends in
/// `_`, the spelling of a member of a generated class (`alarm_`, `prevSpeed_`,
/// `impl_`). A name that begins `sce_`, the prefix of the generator's own
/// locals, gets two ([`beside_the_generators`]).
///
/// One function for the declaration, every read and every call, and a SHIFT like
/// the other backends': a name whose stem (the name without its trailing
/// underscores) is reserved gets one more underscore, and every name that ends
/// in `_` gets one more, so an author's own `size_t_` is `size_t__` and no two
/// names meet.
pub fn cpp_local_spelling(id: &str) -> String {
    let stem = id.trim_end_matches('_');
    if stem.starts_with("sce_") {
        beside_the_generators(id)
    } else if id.ends_with('_') || stem.starts_with("SCE_") || CPP_RESERVED_NAMES.contains(&stem) {
        format!("{id}_")
    } else {
        id.to_string()
    }
}

/// How a generated Rust function of a forge kind spells a name the author gave
/// a parameter, a variable or a datum: snake_case, which is the language's own
/// convention and the one its compiler holds a binding to where warnings are
/// denied (`non_snake_case`), and with one more trailing `_` when that spelling
/// begins with the generator's own prefix (`sce_events`, `sce_lookup`).
///
/// One function for the declaration, every read and every call. Rust keeps a
/// local, a type, a module and a field in namespaces of their own, so the
/// prefix is the only part of the generated code's own names an author's local
/// can meet: the library functions the file brings in are imported under it
/// (`use … as sce_lookup`), and the observer's own queue is `sce_events`. The
/// shift is injective, as the other backends' are: `sce_x` is `sce_x_` and an
/// author's own `sce_x_` is `sce_x__`.
pub fn rust_local_spelling(id: &str) -> String {
    let snake = letter_case::to_snake_case(id.to_string());
    if snake.trim_end_matches('_').starts_with("sce_") {
        format!("{snake}_")
    } else {
        snake
    }
}

/// How a generated Kotlin function of a forge kind spells a name the author gave
/// a parameter, a variable or a datum: as written, and with one more trailing `_`
/// when it is a name the generated code reaches through.
///
/// A name that begins with a capital is a class to Kotlin, and a class in
/// qualifier position wins over a local of the same name: an input called
/// `UByte` reads as the type's companion in `UByte.toInt()`, one called like the
/// observer's `ForgeDomainTag` or a sibling document's class does not reach the
/// object it names. The classes in scope are every one of the standard library's
/// and the platform's besides the generated ones, so no list of them is
/// complete, and the rule is the shape and not the list: the name of a local is
/// not a capitalised one. The package roots a call is written through
/// ([`KOTLIN_PACKAGE_ROOTS`]) and the generator's own prefix (`sceEvents`,
/// `sce_x`, `SCE_X`) are the rest.
///
/// One function for the declaration, every read and every call, and a SHIFT like
/// the other backends': a name whose stem (the name without its trailing
/// underscores) is one of those gets one more underscore, so an author's own
/// `Foo_` is `Foo__` and no two names meet.
pub fn kotlin_local_spelling(id: &str) -> String {
    let stem = id.trim_end_matches('_');
    let capital = stem.chars().next().is_some_and(|c| c.is_ascii_uppercase());
    let own_prefix = stem.starts_with("sce_")
        || stem
            .strip_prefix("sce")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase());
    if capital || own_prefix || KOTLIN_PACKAGE_ROOTS.contains(&stem) {
        format!("{id}_")
    } else {
        id.to_string()
    }
}

/// The prefix the Python generator keeps for what it writes itself and cannot
/// list: the module a stateless import is brought in under, and the runtime
/// alias an algorithm imports (`sce_algorithm`).
pub(crate) const PYTHON_GENERATED_PREFIX: &str = "sce_";

/// `snake` with one more trailing `_` when its stem is one of `reserved`: the
/// shift every Python name an author can meet a generator name in is escaped by.
pub fn shift_escape(snake: String, reserved: &[&str]) -> String {
    if reserved.contains(&snake.trim_end_matches('_')) {
        format!("{snake}_")
    } else {
        snake
    }
}

/// The name of the C11 parameter an algorithm writes the value it returns
/// through (docs/adr/0175, D11): the caller's place of a record, a union or an
/// optional record, and of every value of an algorithm that declares
/// `may-fail`, whose function answers whether it wrote it. It is declared
/// `T *SCE_RESTRICT sce_out_` ([`crate::forge::type_spelling::C_RESTRICT`]): no argument overlaps the
/// place, which the body writes part by part while it still reads its
/// arguments, and `restrict` on the one pointer the body writes through says
/// so: what is written through it is reached through no other pointer while
/// the call runs. A const pointer the body is lent stays unqualified, since two
/// arguments may name one value that neither writes.
pub const C11_OUT: &str = "sce_out_";

/// How a C11 body spells its buffer, which is the caller's destination behind the
/// pointer of the buffer's own name (docs/adr/0082): `(*out).len`, `(*out).items`.
pub fn c11_destination(local: &str) -> String {
    format!("(*{local})")
}

/// The runtime packages a generated Go file of a forge kind imports and names in
/// a body (`lookup.…`, `filter.…`): a local of that name hides the package, and
/// the file then imports one it no longer uses. The standard packages the
/// expression emitters reach for are `std_imports::GO_PACKAGES`.
pub(crate) const GO_RUNTIME_PACKAGES: &[&str] = &[
    "codec",
    "filter",
    "fmt",
    "forge",
    "interpolation",
    "lookup",
    "observer",
    "optional",
    "testing",
    "timer",
];

/// A procedure's receiver. Its inputs are FIELDS reached through the receiver,
/// never locals beside it, so an input called `p` is `p.p` and meets nothing.
pub const GO_PROCEDURE_RECEIVER: &str = "p";

/// The package-level names a generated Go file of a forge kind declares at fixed
/// spellings (not derived from the document's own names) and reads in a body: the
/// validator's `ValidationResult`, and the observer's `ForgeDomainTag` with the
/// `ForgeDomainTag<Event>` constants after it. A local of one of these hides it
/// in the function that returns it.
pub(crate) const GO_GENERATED_PACKAGE_NAMES: &[&str] = &["ValidationResult"];

pub(crate) const GO_GENERATED_PACKAGE_PREFIXES: &[&str] = &["ForgeDomainTag"];

/// The names a generated Go method binds and reads inside a body a document's
/// local can stand in: the receiver `p` of a statechart's policy and of a
/// procedure, through which every field is reached (`p.vX`), and the `engine`
/// a statechart's executors are handed, through which content raises and sends.
/// A `<foreach item="p">` in a transition's content hides the receiver for the
/// loop's body, and every field the body reads is then read off the item (a
/// `RecordListProvisionalRecord has no field vStanding` was the compile error).
pub(crate) const GO_METHOD_BOUND_NAMES: &[&str] = &[GO_PROCEDURE_RECEIVER, "engine"];

/// The names the headers a generated C file includes declare, and the runtime's,
/// that the body of a forge kind uses or an author could give a local of that
/// kind: the fixed-width and size types, the library functions, and the macros
/// spelled lowercase. C keeps a function, a variable and a typedef name in one
/// namespace per scope, so a parameter called `size_t` beside a use of `size_t`
/// is a compile error (`expected ';' after expression`), and one called `strcmp`
/// beside a call of it is a call on a number.
///
/// Lowercase, because a C local is spelled by [`crate::letter_case::to_snake_case`] and so
/// can only meet a lowercase name; `NULL` and `INT32_MAX` cannot be one.
///
/// Derived, not guessed:
/// `a_c_kind_keeps_an_authors_names_apart_from_its_own` runs every name the
/// committed C uses as an author's name, and the pin test beside it reads the
/// headers' own declarations, so a template that starts to use one more library
/// name extends this list or fails there.
///
/// The names that end `_t` are not listed: every typedef the generated C declares
/// is `<name>_t`, the library's (`size_t`, `uint32_t`) and the document's (an
/// element type `subscription_entry_t`), so a local of that shape is shifted off
/// them all at once ([`c11_local_spelling`]) and no list has to name one.
pub const C11_RESERVED_NAMES: &[&str] = &[
    "abs", "bool", "ceil", "false", "floor", "fprintf", "llround", "memcmp", "memcpy", "memmove",
    "memset", "round", "sqrt", "stderr", "strcmp", "strlen", "true",
];

/// The names a generated C++ header of a forge kind declares or includes that an
/// author's local could hide: the fixed-width and size types the body names, and
/// the types the generated code gives its own (`ForgeDomain`, the observer's
/// event domain).
///
/// Derived, not guessed:
/// `a_cpp_kind_keeps_an_authors_names_apart_from_its_own` runs every identifier
/// the committed C++ writes as an author's name and compiles the result, so a
/// template that starts to write one more library name bare extends this list or
/// fails there.
pub const CPP_RESERVED_NAMES: &[&str] = &[
    "ForgeDomain",
    "ForgeDomainTag",
    "int16_t",
    "int32_t",
    "int64_t",
    "int8_t",
    "size_t",
    "uint16_t",
    "uint32_t",
    "uint64_t",
    "uint8_t",
];

/// The names a generated Kotlin file writes a package through, bare, in the
/// middle of an expression (`kotlin.math.abs(…)`, `com.sce.forge.runtime.…`): a
/// local of that name is read in its place, and the next segment is not found
/// on it.
pub const KOTLIN_PACKAGE_ROOTS: &[&str] = &["com", "kotlin"];
