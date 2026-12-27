// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 readings that answer a value or that there is none: the result struct
//! of a call that may fail, the function that takes the value out of it, and the
//! views a caller hands a list or a byte string through.

/// The C11 name of the reading of the lookup function `function` (as a caller
/// spells it, `<document>_<output>`) whose miss is an error: what a `sce-static`
/// machine calls in its place ([`c11_lookup_found`]).
pub(crate) fn c11_lookup_found_name(function: &str) -> String {
    format!("{function}_found")
}

/// The C11 reading of a lookup whose miss is an error, for a caller that receives a
/// failure: `<function>_found(key)` ([`c11_lookup_found_name`]), which answers the
/// value the table holds for `key` or that it holds none (`out-of-range`, the failure
/// a key outside the table is on every backend — the one the other five backends'
/// runtimes answer through `found`), and its `_take`. The lookup itself answers
/// whether it found a value and writes it through a pointer (the `bool f(key, T *out)`
/// a C lookup with `sce:on-miss="error"` declares), which no expression can hold;
/// this turns it into the result every C call that may fail answers. Written under a
/// guard of the function's name, so two machines of one program declare it once.
/// `key` and `value` are the C types of the lookup's input and output, a value of an
/// enum in the type its document declares (docs/adr/0051).
pub(crate) fn c11_lookup_found(function: &str, key: &str, value: &str) -> String {
    c11_found_reading(
        &c11_lookup_found_name(function),
        value,
        &format!("{key} key"),
        "The value the table holds for `key`, or why there is none: a key the\n \
         * table does not hold is outside it.",
        &format!("    result.ok = {function}(key, &result.value);\n"),
    )
}

/// `<name>`, a C11 reading that answers a value of the C type `value` or that it
/// found none, as the result struct and `_take` of a `may-fail` algorithm
/// ([`c11_result_struct`], [`c11_take`]), under a guard of `name`: `params` are the
/// reading's parameters, `about` the comment over its result, and `body` the
/// statements that set `result.ok` and `result.value` from them. A result that found
/// nothing is `out-of-range`.
pub(crate) fn c11_found_reading(
    name: &str,
    value: &str,
    params: &str,
    about: &str,
    body: &str,
) -> String {
    let guard = format!("SCE_FOUND_{}", name.to_uppercase());
    format!(
        "#ifndef {guard}\n#define {guard}\n\
         #include \"sce/c/forge/algorithm.h\"\n\n\
         /* {about} */\n\
         {result}\
         static inline {name}_result_t {name}({params}) {{\n    \
         {name}_result_t result;\n    \
         memset(&result, 0, sizeof(result));\n    \
         result.why = SCE_FORGE_ALGORITHM_OUT_OF_RANGE;\n\
         {body}    \
         return result;\n}}\n\n\
         {take}\
         #endif  /* {guard} */",
        result = c11_result_struct(&format!("    {value} value;\n"), name, true),
        take = c11_take_of_a_scalar(value, name),
    )
}

/// C11's `<symbol>_result_t`: the value `members`, then whether there is
/// one. A `may-fail` algorithm adds why there is not (SCE_FORGE.md §3.4.1),
/// one field for every failure the contract admits, a buffer's overflow
/// included.
fn c11_result_struct(members: &str, primary_symbol: &str, may_fail: bool) -> String {
    let why = if may_fail {
        "    sce_forge_algorithm_error_t why;\n"
    } else {
        ""
    };
    format!("typedef struct {{\n{members}    bool ok;\n{why}}} {primary_symbol}_result_t;\n\n")
}

/// C11's `<name>_take` of a reading that answers its result struct
/// ([`c11_result_struct`]), a lookup's found reading ([`c11_found_reading`]):
/// a `may-fail` caller's view of a call of it (SCE_FORGE.md §3.4.1) — the
/// value, or the failure recorded in the caller's `sce_failure_` and a zero
/// the statement around it never uses, since it returns the failure first.
/// Declared beside the result struct it reads, so every caller that includes
/// the reading has it. An algorithm writes its value through its caller's
/// pointer instead, and declares its own (`forge::generator::c11_algorithm_take`).
fn c11_take(value_type: &str, primary_symbol: &str) -> String {
    format!(
        "static inline {value_type} {primary_symbol}_take(\
         sce_forge_algorithm_failure_t *failure, {primary_symbol}_result_t result) {{\n\
         \x20   if (!result.ok) {{\n\
         \x20       sce_forge_algorithm_fail(failure, result.why);\n\
         \x20       return ({value_type}){{0}};\n\
         \x20   }}\n\
         \x20   return result.value;\n\
         }}\n\n"
    )
}

/// [`c11_take`] of a value that is a number, a `bool` or a value of an enum: the
/// zero it answers on a failure is written `(T)0`, which is a value of every such
/// type in C and in C++ alike. `(T){0}`, which [`c11_take`] writes for a record,
/// converts an `int` to an enum, which C++ refuses, and a header a C++ program
/// includes must compile there (the `cxx_consumption` units).
fn c11_take_of_a_scalar(value_type: &str, primary_symbol: &str) -> String {
    c11_take(value_type, primary_symbol).replace(
        &format!("return ({value_type}){{0}};"),
        &format!("return ({value_type})0;"),
    )
}

/// The C11 type of the destination a list-returning algorithm writes into,
/// `{ T items[N]; size_t len; }`, held where its caller chooses (docs/adr/0082).
pub fn c11_list_destination_type(primary_symbol: &str) -> String {
    format!("{primary_symbol}_list_t")
}

/// The C11 type of the destination a `bytes`-returning algorithm writes into,
/// `{ uint8_t bytes[N]; size_t len; }` (docs/adr/0082), held where its caller
/// chooses: a statechart's machine holds it for the call (docs/adr/0187, D3).
pub fn c11_bytes_destination_type(primary_symbol: &str) -> String {
    format!("{primary_symbol}_bytes_t")
}

/// The types an append to a text buffer takes (docs/adr/0184, D3), as
/// `algorithm/append-type-mismatch` reports them: a text, and an unsigned
/// integer of at most 32 bits, the code point it names.
pub const TEXT_BUFFER_TAKES: [&str; 4] = ["string", "uint8", "uint16", "uint32"];
