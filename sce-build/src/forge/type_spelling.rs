// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How each target language spells the type of a value a forge document declares:
//! where it is held, where a function takes it, and where it may be absent.

use crate::forge::model::{AlgorithmValueType, SceType};

/// Whether the backend `lang` spells an optional value of `elem` in what an
/// algorithm holds: a parameter, a return, a local, and a field of a record it
/// reads or returns (docs/adr/0055, steps 8 and 9). The reader admits every
/// element a statechart's variable holds one of, and the Interpreter's lowering
/// spells them all but a byte string; each generated backend spells the elements
/// its step of the ADR has written, and refuses one that is not yet by name,
/// where it renders it, as `generate/unsupported-feature` ("an optional value has
/// no `<language>` lowering yet"). A backend's step adds the elements it spells to
/// its own arm, and no other backend's.
pub fn algorithm_optional_spelled(
    lang: crate::language::Language,
    elem: &AlgorithmValueType,
) -> bool {
    use crate::language::Language;
    // A list or an optional inside an optional is a composition no backend's
    // slot spells yet ([`AlgorithmValueType::slot_view`]).
    if matches!(
        elem,
        AlgorithmValueType::List { .. } | AlgorithmValueType::Optional { .. }
    ) {
        return false;
    }
    // What every backend spells in an algorithm since step 8: a fixed-width
    // number and a `bool`, whose present value each holds as the value itself.
    let number_or_bool = matches!(
        elem,
        AlgorithmValueType::Scalar(ty) if AlgorithmValueType::list_elem_admitted(ty)
    );
    let bytes = matches!(elem, AlgorithmValueType::Bytes { .. });
    match lang {
        // C++: `std::optional<T>` over the type the present value is held in, so a
        // number, a `bool`, a text, a value of an enum and a record are each one
        // (the machine's own record and the algorithm's are both plain structs).
        // A byte string is none: an algorithm holds it as a borrowed view in a
        // parameter, as an append buffer in a local and as an owned vector in a
        // return, three types no one `std::optional` holds as it is, and a record
        // with a byte string field is no record of an algorithm at all
        // ([`resolve_record`]).
        Language::Cpp => !bytes,
        // `T?` over the type of the present value, whatever it is: a number, a
        // `bool`, a `String`, a `ByteArray`, the enum class of the enum document
        // and the data class a record parameter is, in an algorithm's slot, local
        // and return, and in a field of a record. A text is held to the bound its
        // record's field declares where an algorithm writes one
        // ([`judge_text_write`]), and to the bound of the variable a statechart
        // takes it into where it crosses a call.
        Language::Kotlin => true,
        // Rust spells every element but a byte string: a number, a `bool` and a
        // value of an enum by value; a text as the `String` a local and a return
        // hold, the `&str` a parameter borrows and the bounded text a record's
        // field holds; a record as its schema's own struct. A byte string has no
        // bound in a slot (a `bytes` an algorithm builds declares its capacity
        // beside the buffer, `sce:returns-max-size`), and is an algorithm's own
        // array of numbers, which a statechart's variable is not.
        Language::Rust => !bytes,
        // Go: `optional.Of[T]` over the type the algorithm holds a present value
        // in — a number, a `bool`, a `string`, a `[]byte`, the enum document's
        // type, the schema's payload struct — every one of which is a Go value
        // that copies by value, so the optional value does too.
        Language::Go => true,
        // Python holds every element in `Optional[T]` over the type its present
        // value has there (`str`, `bytes`, the enum document's class, the schema's
        // payload class), `None` absent: a number, a `bool`, a text, a byte string,
        // a value of an enum and a record alike.
        Language::Python => true,
        // C11 spells the struct `sce/c/forge/optional.h` declares over the element
        // (docs/adr/0055, step 9): a number or a `bool`, a value of an enum, a
        // record, and a text as the field of a record, over the buffer of its
        // `sce:max-size`. A text in an algorithm's own slot, local or return
        // declares no bound, which the buffer needs, and refuses by name where it
        // is rendered ([`algorithm_optional_type`]); a byte string is held by no
        // algorithm's record or slot.
        Language::C11 => {
            number_or_bool
                || matches!(
                    elem,
                    AlgorithmValueType::Scalar(SceType::Enum(_))
                        | AlgorithmValueType::Text { .. }
                        | AlgorithmValueType::Regexp { .. }
                        | AlgorithmValueType::Record { .. }
                )
        }
        // `T?` over the type of the present value: a number, a `bool`, a text, a value
        // of an enum (the unit of its document) and a record (the struct of its
        // schema) are each one, as a plain Swift value. A byte string is none: an
        // algorithm holds it in no Swift slot yet ([`swift_algorithm_unlowered`]).
        Language::Swift => !bytes,
    }
}

/// Map SceType to C++ type name.
pub fn cpp_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "uint8_t",
        SceType::Uint16 => "uint16_t",
        SceType::Uint32 => "uint32_t",
        SceType::Uint64 => "uint64_t",
        SceType::Int8 => "int8_t",
        SceType::Int16 => "int16_t",
        SceType::Int32 => "int32_t",
        SceType::Int64 => "int64_t",
        SceType::Float32 => "float",
        SceType::Float64 => "double",
        SceType::Bool => "bool",
        SceType::String => "std::string",
        SceType::Bytes => "std::vector<uint8_t>",
        // Enum kind: `SceType::Enum(EnumRef)`
        // cannot be resolved without the surrounding `ImportContext`
        // (the qualified type name depends on the importing document's
        // `<sce:import>` alias). Callers that may encounter
        // Enum-typed fields MUST use `LangCtx::type_name` instead
        // of bare `cpp_type`. The panic surfaces routing bugs at
        // codegen time per `feedback_silently_broken_hooks` —
        // emitting a placeholder integer would silently produce wrong
        // generated code.
        SceType::Enum(_) => unreachable!(
            "cpp_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// C++ parameter type (const ref for large types).
pub fn cpp_param_type(ty: &SceType) -> String {
    match ty {
        SceType::String | SceType::Bytes => format!("const {}&", cpp_type(ty)),
        _ => cpp_type(ty).to_string(),
    }
}

/// Map SceType to C11 type name. All types are stdint
/// fixed-width integers, plain `bool` (from `<stdbool.h>`), or IEEE
/// `float`/`double`. String/Bytes are not exercised by the transform
/// fixtures; the codec kind's arms provide the heap-free byte-array
/// handling.
///
/// Lifted to `pub(crate)` so the §synth-5-L bounded-collection's C11
/// `find_by_index` emit can convert the abstract `index_by_field_sce_type`
/// from `BoundedCollectionResolution` into a C type string. Same pattern
/// as `cpp_type` / `kotlin_type` / `rust_type` (per-backend type-resolver precedent).
pub fn c_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "uint8_t",
        SceType::Uint16 => "uint16_t",
        SceType::Uint32 => "uint32_t",
        SceType::Uint64 => "uint64_t",
        SceType::Int8 => "int8_t",
        SceType::Int16 => "int16_t",
        SceType::Int32 => "int32_t",
        SceType::Int64 => "int64_t",
        SceType::Float32 => "float",
        SceType::Float64 => "double",
        SceType::Bool => "bool",
        // String / Bytes flow through the codec & condition kinds.
        // Returning a stable placeholder lets the match be exhaustive
        // without adding a panic site — the transform pipeline
        // never reaches these arms because the fixture set is purely
        // numeric.
        SceType::String => "const char *",
        SceType::Bytes => "const uint8_t *",
        // Enum kind: see `cpp_type` — use
        // `LangCtx::type_name` for Enum-aware lookups.
        SceType::Enum(_) => unreachable!(
            "c_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// The C declaration of `name` as a `ty`: `T name`, and a pointer's `*` written
/// against the name, `const char *label`, as every pointer the runtime's headers
/// and the hand-written C declare is. `ty` is a type as [`c_type`] and
/// [`crate::forge::payload_fields::host_param_type`] spell it, a pointer's ending in its `*`, and a
/// restricted pointer's in `*` and [`C_RESTRICT`], declared
/// `T *SCE_RESTRICT name` (an algorithm's [`crate::forge::local_spelling::C11_OUT`], docs/adr/0175, D11).
/// The one rule every generated C11 parameter is declared by: a host method's
/// (`forge::native_action`'s `params_for`), an algorithm's
/// ([`crate::forge::lang_ctx::LangCtx::place_param`]), the storage its maps take from its caller
/// (the destination of a map it returns and the copy a writing walk walks),
/// the map a machine's adapter hands an algorithm on
/// (`forge::static_lowering`'s `state_adapter`) and a procedure's (`c_param`
/// of its inputs).
pub fn c_declaration(ty: &str, name: &str) -> String {
    if let Some(pointee) = ty
        .strip_suffix(C_RESTRICT)
        .and_then(|pointer| pointer.strip_suffix('*'))
    {
        return format!("{} *{C_RESTRICT} {name}", pointee.trim_end());
    }
    match ty.strip_suffix('*') {
        Some(pointee) => format!("{} *{name}", pointee.trim_end()),
        None => format!("{ty} {name}"),
    }
}

/// How a generated C11 header qualifies a pointer no other pointer of the call
/// reaches what is written through: the macro `sce/portability.h` declares,
/// `restrict` in C and `__restrict` in C++, since a header the C11 backend
/// generates is also compiled as C++ and C++ has no `restrict`
/// (docs/adr/0175, D11).
pub const C_RESTRICT: &str = "SCE_RESTRICT";

/// C11 parameter type. For the numeric-only transform fixtures this
/// is the same as `c_type` — strings and bytes (which would need
/// length-paired pointer pairs) are not exercised by the transform
/// pipeline.
pub(crate) fn c_param_type(ty: &SceType) -> &'static str {
    c_type(ty)
}

/// Map SceType to Swift type name (SCE_FORGE.md Section 3.3): the language's own
/// fixed-width integers, `Float` and `Double`, `String`, and the `[UInt8]` a byte
/// string is held in.
pub fn swift_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "UInt8",
        SceType::Uint16 => "UInt16",
        SceType::Uint32 => "UInt32",
        SceType::Uint64 => "UInt64",
        SceType::Int8 => "Int8",
        SceType::Int16 => "Int16",
        SceType::Int32 => "Int32",
        SceType::Int64 => "Int64",
        SceType::Float32 => "Float",
        SceType::Float64 => "Double",
        SceType::Bool => "Bool",
        SceType::String => "String",
        SceType::Bytes => "[UInt8]",
        // Enum kind: see `cpp_type` — use `LangCtx::type_name` for Enum-aware
        // lookups.
        SceType::Enum(_) => unreachable!(
            "swift_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// Map SceType to Kotlin type name (SCE_FORGE.md Section 3.3).
pub fn kotlin_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "UByte",
        SceType::Uint16 => "UShort",
        SceType::Uint32 => "UInt",
        SceType::Uint64 => "ULong",
        SceType::Int8 => "Byte",
        SceType::Int16 => "Short",
        SceType::Int32 => "Int",
        SceType::Int64 => "Long",
        SceType::Float32 => "Float",
        SceType::Float64 => "Double",
        SceType::Bool => "Boolean",
        SceType::String => "String",
        SceType::Bytes => "ByteArray",
        // Enum kind: see `cpp_type` — use
        // `LangCtx::type_name` for Enum-aware lookups.
        SceType::Enum(_) => unreachable!(
            "kotlin_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// Map SceType to Rust type name (SCE_FORGE.md Section 3.3).
pub fn rust_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "u8",
        SceType::Uint16 => "u16",
        SceType::Uint32 => "u32",
        SceType::Uint64 => "u64",
        SceType::Int8 => "i8",
        SceType::Int16 => "i16",
        SceType::Int32 => "i32",
        SceType::Int64 => "i64",
        SceType::Float32 => "f32",
        SceType::Float64 => "f64",
        SceType::Bool => "bool",
        SceType::String => "String",
        SceType::Bytes => "Vec<u8>",
        // Enum kind: see `cpp_type` — use
        // `LangCtx::type_name` for Enum-aware lookups.
        SceType::Enum(_) => unreachable!(
            "rust_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// Rust parameter type (borrow for heap-allocated types).
pub fn rust_param_type(ty: &SceType) -> String {
    match ty {
        SceType::String => "&str".to_string(),
        SceType::Bytes => "&[u8]".to_string(),
        _ => rust_type(ty).to_string(),
    }
}

/// Whether the backend `lang` spells a host method's parameter of `optional<elem>`
/// (docs/adr/0055, step 10): the type [`crate::forge::payload_fields::host_param_type`] writes. Every element a
/// host argument can be — a number, a `bool`, a text, a byte string — is one on
/// every backend but C11, whose struct is declared per element and, for a text or a
/// byte string, over a buffer of a bound: a host method's parameter declares none,
/// so an optional text or byte string is refused there by name, as an algorithm's
/// slot of one is ([`algorithm_optional_spelled`]). A value of an enum or a record
/// is no host argument on any backend, so it never reaches the question.
pub(crate) fn host_optional_argument_spelled(
    lang: crate::language::Language,
    elem: &SceType,
) -> bool {
    match lang {
        crate::language::Language::C11 => AlgorithmValueType::list_elem_admitted(elem),
        crate::language::Language::Rust
        | crate::language::Language::Cpp
        | crate::language::Language::Kotlin
        | crate::language::Language::Go
        | crate::language::Language::Python
        | crate::language::Language::Swift => true,
    }
}

/// The type a Rust machine holds a byte string lent on in (docs/adr/0111, D7):
/// the view of the bytes that lie in a slot a pool lent, which holds the slot
/// by a hold of its own and dereferences to the bytes.
pub const RUST_FRAME_BYTES: &str = "::sce_rust_runtime::portable::FrameBytes";

/// The type a C11 machine holds a byte string lent on in (docs/adr/0111, D7),
/// `sce/lent_bytes.h`: the view of the bytes that lie in a slot a pool lent,
/// which holds the slot by a hold of its own and reads the bytes through the
/// pool.
pub const C11_LENT_BYTES_VIEW: &str = "sce_lent_bytes_t";

/// The type a C++ machine holds a byte string lent on in (docs/adr/0111, D7;
/// docs/adr/0233, D9 step 2), `sce/lent_bytes.h`: the view of the bytes that
/// lie in a slot a pool lent, which holds the slot by a hold of its own for as
/// long as it lives.
pub const CPP_LENT_BYTES: &str = "::SCE::LentBytes";

/// A limit the build that compiles the tree fixes (docs/adr/0222) as a Rust
/// `usize` const argument: the constant the crate supplies, braced, as a path
/// in a const argument is.
pub fn rust_build_limit(limit: crate::forge::model::LateLimit) -> String {
    format!("{{ {} }}", limit.rust_path())
}

/// The integer a fixed field's value is held in: its type's, or its enum's
/// carrier's ([`crate::forge::lang_ctx::LangCtx::codec_int_carrier`]). A field of `N` bits whose
/// integer has `bits > N` holds the number of its `N` bits, sign-extended from
/// bit `N - 1` where the integer is signed and zero-extended where it is not,
/// and is written as those `N` bits, a number they do not hold refused before it
/// (SCE_FORGE.md, "Where a fixed field's bits lie").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntCarrier {
    /// The integer's width: 8, 16, 32 or 64.
    pub bits: u32,
    /// Whether it is signed, two's complement.
    pub signed: bool,
}

impl IntCarrier {
    /// The unsigned integer of the narrowest width that holds `bytes` bytes:
    /// the word of a field's bytes.
    pub fn word(bytes: u32) -> Self {
        Self {
            bits: match bytes {
                1 => 8,
                2 => 16,
                3 | 4 => 32,
                _ => 64,
            },
            signed: false,
        }
    }

    /// The integer a field of `bytes` whole bytes is held in: `carrier`, the
    /// one its type names, and the word of its bytes where its type names none
    /// that holds them.
    pub fn held(carrier: Option<Self>, bytes: u32) -> Self {
        carrier
            .filter(|c| c.bits >= 8 * bytes)
            .unwrap_or_else(|| Self::word(bytes))
    }

    /// Whether this is the `u8` a byte is.
    pub fn is_byte(self) -> bool {
        self == Self::word(1)
    }
}

/// Map SceType to Go type name (SCE_FORGE.md Section 3.3).
///
/// Lifted to `pub(crate)` so the §synth-5-L bounded-collection's Go
/// `FindByIndex` emit can convert the abstract `index_by_field_sce_type`
/// from `BoundedCollectionResolution` into a Go type string. Same pattern
/// as `cpp_type` / `kotlin_type` / `rust_type` / `c_type` (per-backend type-resolver precedent).
pub fn go_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8 => "uint8",
        SceType::Uint16 => "uint16",
        SceType::Uint32 => "uint32",
        SceType::Uint64 => "uint64",
        SceType::Int8 => "int8",
        SceType::Int16 => "int16",
        SceType::Int32 => "int32",
        SceType::Int64 => "int64",
        SceType::Float32 => "float32",
        SceType::Float64 => "float64",
        SceType::Bool => "bool",
        SceType::String => "string",
        SceType::Bytes => "[]byte",
        // Enum kind: see `cpp_type` — use
        // `LangCtx::type_name` for Enum-aware lookups.
        SceType::Enum(_) => unreachable!(
            "go_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// Map SceType to Python type annotation (SCE_FORGE.md Section 3.3).
///
/// Lifted to `pub(crate)` so the §synth-5-L bounded-collection's Python
/// `find_by_index` emit can convert the abstract `index_by_field_sce_type`
/// from `BoundedCollectionResolution` into a Python type annotation. Same
/// pattern as `cpp_type` / `kotlin_type` / `rust_type` / `c_type` /
/// `go_type` (per-backend type-resolver precedent).
pub fn python_type(ty: &SceType) -> &'static str {
    match ty {
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Uint64
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32
        | SceType::Int64 => "int",
        SceType::Float32 | SceType::Float64 => "float",
        SceType::Bool => "bool",
        SceType::String => "str",
        SceType::Bytes => "bytes",
        // Enum kind: see `cpp_type` — use
        // `LangCtx::type_name` for Enum-aware lookups.
        SceType::Enum(_) => unreachable!(
            "python_type called on SceType::Enum — use LangCtx::type_name \
             from a context built with the document's imports"
        ),
    }
}

/// The type an optional value (docs/adr/0055, section 5) is held in by `lang`,
/// given `present`, the type its present value is spelled as there: the one
/// spelling of the type per backend, which a statechart's variable, a record's
/// field and a payload's field take, and a codec's optional entry and gated field
/// on every backend but C11, whose codec holds its entry in the struct of its
/// element ([`crate::forge::lang_ctx::LangCtx::c11_codec_optional`]; the `sce-static` lowering asks it through
/// [`crate::forge::static_lowering::StaticTarget::optional_type`]).
///
/// `None` for a backend whose spelling is not a wrap of the present type: C11
/// declares one struct per element (`sce_optional_<elem>_t`), named by what the
/// element is held in, and Swift has no emitter.
pub fn optional_of(lang: crate::language::Language, present: &str) -> Option<String> {
    use crate::language::Language;
    match lang {
        Language::Rust => Some(format!("Option<{present}>")),
        Language::Kotlin => Some(format!("{present}?")),
        Language::Cpp => Some(format!("std::optional<{present}>")),
        Language::Go => Some(format!("optional.Of[{present}]")),
        Language::Python => Some(format!("Optional[{present}]")),
        // `T?` over the type the present value is held in (docs/adr/0055, section 5).
        Language::Swift => Some(format!("{present}?")),
        Language::C11 => None,
    }
}

/// The C11 view of a list of texts, an algorithm's `list<string[N]>` parameter
/// (docs/adr/0223, D6): the runtime's `{const char *const *data; size_t len}`
/// (`sce/c/forge/list_view.h`), each element the caller's NUL-terminated text, as
/// a `string` parameter is handed one, so a `.data[i]` / `.len` body lowers as
/// it does over every other view.
pub const C11_TEXT_VIEW: &str = "sce_forge_text_view_t";

/// Kotlin native array type for an `array<elem, _>` const. Kotlin
/// distinguishes `IntArray` from `Array<Int>`; the unboxed primitive
/// arrays are the right call for fixed-element-type tables. Unsigned
/// element types map to the matching `UByteArray` / `UShortArray` /
/// `UIntArray` / `ULongArray` so the array's element type matches the
/// declared `array<u_, _>` shape — without this split, a CRC16 table
/// would not fit in `ShortArray` (signed 16-bit) for entries above
/// `0x7FFF`. Unsigned arrays require `@OptIn(ExperimentalUnsignedTypes
/// ::class)` at the file level (see Kotlin algorithm template).
pub fn kotlin_array_type(elem: &SceType) -> &'static str {
    match elem {
        SceType::Uint8 => "UByteArray",
        SceType::Int8 => "ByteArray",
        SceType::Uint16 => "UShortArray",
        SceType::Int16 => "ShortArray",
        SceType::Uint32 => "UIntArray",
        SceType::Int32 => "IntArray",
        SceType::Uint64 => "ULongArray",
        SceType::Int64 => "LongArray",
        SceType::Float32 => "FloatArray",
        SceType::Float64 => "DoubleArray",
        SceType::Bool => "BooleanArray",
        SceType::String | SceType::Bytes => "Array<Any>",
        // Enum kind: a typed enum-array lowering would emit
        // `Array<EnumName>`; `Array<Any>` is the placeholder shape.
        SceType::Enum(_) => "Array<Any>",
    }
}
