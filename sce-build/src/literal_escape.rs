// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A text as a literal of each target language holds it: the escapes of its
//! string literal, and the expression that holds a text longer than one literal
//! of the language may be.
//!
//! [`crate::literal_text`] says at which door of a template these are applied.

/// Escape the author's text for the body of a Rust string literal.
///
/// A backslash and a double quote are escaped because they end or bend the
/// literal; a line break, a carriage return (which rustc refuses bare in a
/// literal) and a tab take their named escapes; every other control character
/// is written `\u{…}`, so no generated line carries a byte a reader cannot see;
/// and so is each character that changes the direction text is shown in,
/// which rustc's `text_direction_codepoint_in_literal` lint refuses by default.
/// Every other character is itself.
pub fn escape_rust(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() || changes_text_direction(c) => {
                out.push_str(&format!("\\u{{{:x}}}", u32::from(c)))
            }
            c => out.push(c),
        }
    }
    out
}

/// Whether `c` is one of the characters that embed, override or isolate the
/// direction text is shown in (Unicode's bidirectional formatting characters),
/// or a directional mark: a reader of generated source cannot see one, and it
/// can make the code shown differ from the code compiled.
fn changes_text_direction(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Render text as an ECMAScript string literal.
///
/// Single-quoted because that is the spelling the conformance suite's own
/// documents use (`<content>'foo'</content>`), and because the result is
/// embedded in a C++ or Kotlin double-quoted literal by the escaper at
/// the next step — a quote that does not have to be escaped twice is one
/// fewer place the two escapings can disagree.
///
/// A control character, and U+2028 and U+2029 (which end a line wherever an
/// engine older than ECMA-262 2019 reads one), are written `\uXXXX`. The
/// forge expression emitter writes a string literal for the Interpreter
/// through this too (`crate::forge::expr`), so the two cannot spell a value
/// two ways.
pub fn ecmascript_string_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for ch in text.chars() {
        match ch {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)))
            }
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}

/// Escape the author's text for the body of a Go interpreted string literal.
///
/// A backslash and a double quote are escaped, a line break, a carriage return
/// and a tab take their named escapes, and every other control character is
/// written `\uXXXX`: the Go compiler refuses a NUL in source, and a `\xHH`
/// would be one byte, not the character, past 7F. A byte order mark is written
/// `﻿` too, since the compiler refuses one anywhere but at the start of a
/// file; and so is a character that changes the direction text is shown in.
pub fn escape_go(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || c == '\u{FEFF}' || changes_text_direction(c) => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)))
            }
            c => out.push(c),
        }
    }
    out
}

/// Escape the author's text for the body of a C++ string literal: C's escaper,
/// since the two languages read one grammar for everything it writes.
pub fn escape_cpp(text: String) -> String {
    escape_c(text)
}

/// Escape the author's text for a C++ **format** string — `SCE_LOG_*`, which
/// expands to `fmt`.
///
/// `escape_cpp` is not enough there, and neither half of the difference is
/// theoretical. Measured 2026-08-29 on `typeof JSON.parse('{"a":1}')`:
///
/// * The `"` closed the literal early and the file did not compile —
///   `error: expected ')' before 'a'`, reported against the SCXML line by the
///   `#line` map, which is what `escape_cpp` fixes.
/// * The `{` and `}` are a `fmt` replacement field. In a build with logging
///   compiled out the macro forwards to a variadic sink and nothing parses
///   them, so the defect is invisible exactly where most gates run; with
///   logging on, `fmt` reads `{"a":1}` as a format specifier and the same
///   artifact fails at the format-string check instead.
///
/// So a format string needs both, and doubling has to happen AFTER the C++
/// escaping — `escape_c` inserts no braces, so the order is safe either way
/// today, and stating it keeps a future escape that does insert one from
/// silently un-doubling.
pub fn escape_cpp_format(text: String) -> String {
    escape_cpp(text).replace('{', "{{").replace('}', "}}")
}

/// Escape the author's text for the body of a C or C++ string literal.
///
/// A backslash and a double quote are escaped, and a line break, a carriage
/// return and a tab take their named escapes. Every other control character,
/// and every byte of a character past ASCII, is a three-digit octal escape:
/// unlike `\x`, which reads every hexadecimal digit after it, an octal escape
/// ends after three digits, so the character after it is never read into it;
/// and a byte written as a number is the byte whatever execution character set
/// the compiler assumes, as `c_text_initializer` writes the bytes of a text
/// constant. A `?` after a `?` is `\?`, so no pair of them begins a trigraph,
/// which ISO C11 still reads (5.2.1.1). The value as compiled is the UTF-8
/// bytes of `text`.
///
/// A U+0000 is written `\000`, and a C string stops at it: what holds the
/// literal as a NUL-terminated string holds the text before it. The expression
/// emitter refuses such a literal on C11, and C++ holds it in a `std::string`
/// of its length (`crate::forge::expr`).
pub fn escape_c(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut after_question = false;
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '?' if after_question => out.push_str("\\?"),
            ' '..='~' => out.push(ch),
            _ => {
                let mut utf8 = [0u8; 4];
                for byte in ch.encode_utf8(&mut utf8).bytes() {
                    out.push_str(&format!("\\{byte:03o}"));
                }
            }
        }
        after_question = ch == '?';
    }
    out
}

/// The most bytes of text one C string literal holds where this project's C11
/// is compiled. ISO C11 (5.2.4.1) promises 4095 characters in a string literal,
/// counted after adjacent literals are joined, and GCC's `-Woverlength-strings`,
/// which `-Wpedantic` turns on and `-Werror` makes fatal, refuses a longer one,
/// so splitting a literal into adjacent pieces does not help.
pub const C_STRING_LITERAL_MAX_BYTES: usize = 4095;

/// The most bytes of text one C++ string literal holds on the compilers this
/// project's C++ meets: MSVC holds none past 65,535 bytes, and Clang's
/// `-Woverlength-strings` refuses one past 65,536 characters.
pub const CPP_STRING_LITERAL_MAX_BYTES: usize = 65_535;

/// Each byte of `text` as a C or C++ character constant: a printable one as
/// itself, a quote and a backslash escaped, and every other byte in hex.
///
/// A list of these initializes a `char` array of any length, which no string
/// literal of either language holds; `c_text_expression`, `cpp_text_expression`
/// and the C and C++ text constants a forge unit declares write one.
pub fn c_char_constants(text: &str) -> Vec<String> {
    text.bytes()
        .map(|byte| match byte {
            b'\'' => "'\\''".to_string(),
            b'\\' => "'\\\\'".to_string(),
            0x20..=0x7e => format!("'{}'", char::from(byte)),
            other => format!("'\\x{other:02x}'"),
        })
        .collect()
}

/// `text` as a C11 expression of type `const char *`: a string literal while
/// the text fits one ([`C_STRING_LITERAL_MAX_BYTES`]), and past that a compound
/// literal of its bytes and the zero that ends them, `((const char[]){…})`,
/// which ISO C11 (6.5.2.5) holds to no length and which decays to the same
/// pointer. The outer parentheses are what let it stand as one argument of a
/// macro (`luaL_dostring` is one): the preprocessor splits a macro's arguments
/// at every comma not inside parentheses, and braces do not count. A compound
/// literal lives as long as the block it is written in, so a pointer kept past
/// the statement takes an array of static storage instead
/// (`filters::c_char_array_init`). The caller refuses a text holding U+0000, which a C
/// string cannot hold.
pub fn c_text_expression(text: &str) -> String {
    if text.len() <= C_STRING_LITERAL_MAX_BYTES {
        return format!("\"{}\"", escape_c(text.to_string()));
    }
    let mut constants = c_char_constants(text);
    constants.push("'\\0'".to_string());
    format!("((const char[]){{{}}})", constants.join(", "))
}

/// `text` as a C++ expression: a string literal while the text fits one
/// ([`CPP_STRING_LITERAL_MAX_BYTES`]) and holds no U+0000, and otherwise the
/// `std::string` its bytes initialize, `(std::string{…})`, which holds a zero
/// byte as any other and is held to no length. A string literal is a
/// `const char *` that a `std::string` is made from up to its first zero, so a
/// literal holding one would lose the text after it. Parenthesized so it stands
/// as one argument of a macro, as [`c_text_expression`]'s compound literal is.
pub fn cpp_text_expression(text: &str) -> String {
    if text.len() <= CPP_STRING_LITERAL_MAX_BYTES && !text.contains('\0') {
        return format!("\"{}\"", escape_cpp(text.to_string()));
    }
    format!("(std::string{{{}}})", c_char_constants(text).join(", "))
}

/// Escape characters for embedding inside a Lua short string literal
/// (Lua 5.4 §3.1). Only the inner escapes are produced — the surrounding
/// `"..."` quotes belong to the Lua source the template assembles.
///
/// This is a *different layer* from `escape_rust` / `escape_go` /
/// `escape_c` even though the rule sets coincide. Those escape a value
/// into the host language's literal; this one escapes a value into the
/// Lua source that the host literal *carries*. The Rust/Go `<send>`
/// backends embed a Lua table constructor
/// (`{ ["name"]="value" }`) inside a host string literal and hand it to
/// the script engine, so an author value reaching that site crosses two
/// literal boundaries and must be escaped once per boundary:
/// `static_value | escape_lua | escape_rust`. Applying only the host
/// filter yields host source that compiles but Lua source that does not
/// parse — the same composed shape `escape_json_string | escape_c`
/// already uses for the C11 JSON wire form.
///
/// The replace order is fixed: backslash first so the `\` introduced by
/// the subsequent escapes is not double-escaped. A raw newline is
/// illegal inside a Lua short literal, so `\n`/`\r` are mandatory rather
/// than cosmetic.
pub fn escape_lua(text: String) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// Escape characters for embedding inside a JSON string literal (RFC 8259 §7),
/// in the one form every engine writes a string in (ARCHITECTURE.md, "JSON
/// Text (Single Source of Truth)"): `"` and `\` escaped, the five short forms
/// `\b \f \n \r \t`, every other U+0000-U+001F as `\u00xx` in lowercase hex,
/// everything else as it is. Only the inner escapes are produced — surrounding
/// `"..."` quotes are added by the template. Composed with `escape_c` when
/// emitted into a C string literal so the runtime bytes match cpp's
/// `EventDataHelper::scriptValueToJsonString` for a string ScriptValue
/// (`"text"` JSON-quoted form, mesh §9.6.2 wire-18 canonical wire).
///
/// A generation-time twin of the runtimes' escapers, not a call into one:
/// this crate does not link a runtime. tests/json_text/string_escape.json
/// holds both to the same cases.
pub fn escape_json_string(text: String) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let byte = c as u32 as usize;
                out.push_str("\\u00");
                out.push(char::from(HEX[byte >> 4]));
                out.push(char::from(HEX[byte & 0x0F]));
            }
            c => out.push(c),
        }
    }
    out
}

/// Escape the author's text for the body of a Kotlin `"…"` string literal.
///
/// A backslash and a double quote are escaped, and so is every `$`, which
/// would otherwise open a template expression (`$name`, `${…}`) and run the
/// author's text as code. A line break, a carriage return and a tab take
/// their named escapes, and every other control character, and each character
/// that changes the direction text is shown in, is written `\uXXXX`.
pub fn escape_kotlin(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '$' => out.push_str("\\$"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || changes_text_direction(c) => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)))
            }
            c => out.push(c),
        }
    }
    out
}

/// The most bytes one string constant of a JVM class file holds: a
/// `CONSTANT_Utf8_info` counts its bytes, in modified UTF-8, in a `u2` (The
/// Java Virtual Machine Specification, section 4.4.7).
pub const JVM_CONSTANT_MAX_BYTES: usize = 65_535;

/// The bytes `c` takes in modified UTF-8 (JVM Specification, section 4.4.7):
/// U+0000 two, U+0001 to U+007F one, to U+07FF two, to U+FFFF three, and a
/// character past it six, the two surrogates of its UTF-16 pair three each.
pub fn modified_utf8_len(c: char) -> usize {
    match u32::from(c) {
        0 => 2,
        0x01..=0x7f => 1,
        0x80..=0x7ff => 2,
        0x800..=0xffff => 3,
        _ => 6,
    }
}

/// `text` cut into pieces each of at most [`JVM_CONSTANT_MAX_BYTES`] bytes of
/// modified UTF-8, at character boundaries, so a character is never split;
/// one piece, the text itself, when it fits.
pub fn jvm_constant_chunks(text: &str) -> Vec<&str> {
    let mut chunks = Vec::new();
    let mut start = 0;
    let mut bytes = 0;
    for (at, c) in text.char_indices() {
        let width = modified_utf8_len(c);
        if bytes + width > JVM_CONSTANT_MAX_BYTES {
            chunks.push(&text[start..at]);
            start = at;
            bytes = 0;
        }
        bytes += width;
    }
    chunks.push(&text[start..]);
    chunks
}

/// The Kotlin declaration of the text constant `name`, `text` its value:
/// `const val NAME: String = "…"` while the text fits one class-file constant,
/// and otherwise a `val` built when the file's class is initialized from pieces
/// that each fit ([`jvm_constant_chunks`]), since kotlinc cannot write a
/// `const val` past [`JVM_CONSTANT_MAX_BYTES`]. `indent` is the indentation the
/// declaration stands at, which the lines of the pieces take too.
///
/// The one door a Kotlin template writes a generated text constant through,
/// whatever its length, so a text no generator bounds (a payload's JSON
/// Schema, an event name) compiles at every length. A constant of a fixed
/// vocabulary (a hash, a progress word) needs none; the census
/// `sce-build/tests/a_kotlin_class_file_constant_takes_its_text_through_one_door.rs`
/// refuses any other text constant, and lists those with the reason for each.
///
/// # Why a constant, and not every literal
///
/// kotlinc cuts a long string itself wherever the string is an expression,
/// so only the places where it writes the string into a class-file attribute
/// need this door. Read from the compiler the build pins (kotlinc 2.1.20,
/// `gradle/libs.versions.toml`; `javap -c` over
/// `kotlin-compiler-embeddable-2.1.20.jar`), and the same in 2.0.20:
///
/// - `org.jetbrains.kotlin.backend.jvm.codegen.ExpressionCodegen.visitConst`
///   hands every `String` constant to `generateStringConstant`, which cuts it
///   with `org.jetbrains.kotlin.codegen.CodegenUtilKt.splitStringConstant`
///   (modified UTF-8 counted per UTF-16 unit against 65,535, the count of
///   [`modified_utf8_len`]) and, past one piece, builds the string with one
///   `StringBuilder.append` per piece. A literal in a function body or in a
///   property initializer therefore compiles at any length.
/// - `org.jetbrains.kotlin.codegen.StringConcatGenerator.fitRestrictions`
///   does the same for the constant parts of a concatenation or a string
///   template (`"a" + x`, `"a$x"`), and moves the largest of them out of an
///   `invokedynamic` recipe whose bytes would pass 65,535.
/// - kotlinc folds `"a" + "b"` into one constant (a `const val` may be
///   initialized so), and in an expression the folded constant is cut like
///   any other, so folding changes nothing there.
///
/// What kotlinc does not cut is a constant it writes into an attribute: the
/// `ConstantValue` attribute of a `const val`'s field (written for a
/// `const val` only, never for a plain `val`) and an annotation's argument.
/// A text past [`JVM_CONSTANT_MAX_BYTES`] in either does not compile, so a
/// text no generator bounds reaches neither except through this function.
pub fn kotlin_string_val(name: String, text: String, indent: Option<String>) -> String {
    let chunks = jvm_constant_chunks(&text);
    if let [whole] = chunks.as_slice() {
        return format!(
            "const val {name}: String = \"{}\"",
            escape_kotlin(whole.to_string())
        );
    }
    let indent = indent.unwrap_or_default();
    let mut out = format!("val {name}: String = buildString {{\n");
    for chunk in chunks {
        out.push_str(&format!(
            "{indent}    append(\"{}\")\n",
            escape_kotlin(chunk.to_string())
        ));
    }
    out.push_str(&indent);
    out.push('}');
    out
}

/// `text` as a Kotlin expression of type `String`: a literal while it fits one
/// class-file constant, and otherwise the `buildString` of pieces that each do
/// ([`jvm_constant_chunks`]), which kotlinc does not fold back into one
/// constant. The expression twin of [`kotlin_string_val`].
pub fn kotlin_text_expression(text: &str) -> String {
    let chunks = jvm_constant_chunks(text);
    if let [whole] = chunks.as_slice() {
        return format!("\"{}\"", escape_kotlin(whole.to_string()));
    }
    let appends: Vec<String> = chunks
        .iter()
        .map(|chunk| format!("append(\"{}\")", escape_kotlin(chunk.to_string())))
        .collect();
    format!("buildString {{ {} }}", appends.join("; "))
}

/// Escape the author's text for the BODY of a Swift string literal.
///
/// Both forms Swift writes with escapes — `"…"` and `"""…"""` — read the same
/// ones, so one escaper serves both; the `#`-delimited raw forms read none and
/// are written by `crate::literal_text`'s raw rule instead. The backslash is
/// what opens an escape and, before `(`, an interpolation, so doubling it is
/// what keeps a value from running as code. `"` is escaped for the single-line
/// form (it is harmless in the multi-line one), and every other control
/// character is written `\u{…}`, which is the one numeric form Swift has.
pub fn escape_swift(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 || c as u32 == 0x7F => {
                out.push_str(&format!("\\u{{{:x}}}", c as u32))
            }
            c => out.push(c),
        }
    }
    out
}

/// A character as TTCN-3 writes it by its position in ISO/IEC 10646:
/// `char(group, plane, row, cell)`, a value of `universal charstring`
/// (ES 201 873-1 §6.1.1).
fn ttcn3_quadruple(ch: char) -> String {
    let point = u32::from(ch);
    format!(
        "char({}, {}, {}, {})",
        point >> 24,
        (point >> 16) & 0xFF,
        (point >> 8) & 0xFF,
        point & 0xFF
    )
}

/// Escape the author's text for the BODY of a TTCN-3 character string
/// literal, `"…"`.
///
/// TTCN-3 writes a `"` inside the literal twice and reads a backslash as
/// itself. It has no escape for any other character, so one outside printable
/// ASCII ends the literal and is concatenated as its quadruple
/// ([`ttcn3_quadruple`]): what the escaper writes between the literal's quotes
/// is `" & char(0, 0, 0, 10) & "`, which with them is an expression of the
/// same characters. A module the export writes is ASCII whatever its values
/// hold.
pub fn escape_ttcn3(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\"\""),
            ' '..='~' => out.push(ch),
            other => {
                out.push_str("\" & ");
                out.push_str(&ttcn3_quadruple(other));
                out.push_str(" & \"");
            }
        }
    }
    out
}

/// `text` as a TTCN-3 expression of type `universal charstring`, its
/// delimiters included: each run of printable ASCII one literal, written as
/// [`escape_ttcn3`] writes it, and each other character its quadruple,
/// joined by `&`; `""` for no text. The one spelling the TTCN-3 export
/// writes a text value by (docs/SCE_TEST_PROFILE.md §9.5).
pub fn ttcn3_charstring(text: String) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut run = String::new();
    for ch in text.chars() {
        match ch {
            ' '..='~' => run.push(ch),
            other => {
                if !run.is_empty() {
                    parts.push(format!("\"{}\"", escape_ttcn3(std::mem::take(&mut run))));
                }
                parts.push(ttcn3_quadruple(other));
            }
        }
    }
    if !run.is_empty() || parts.is_empty() {
        parts.push(format!("\"{}\"", escape_ttcn3(run)));
    }
    parts.join(" & ")
}

/// Escape the author's text for the BODY of a Python string literal.
///
/// The sibling of `escape_rust` / `escape_go` / `escape_kotlin`, and the one
/// the family was missing: `py_string_literal` below returns a COMPLETE
/// literal, quotes included, so it cannot be used at a site that already sits
/// inside quotes — writing it there would close the literal and open another.
/// `crate::literal_text` needs a body escaper for every syntax it routes, and
/// this is Python's.
///
/// The grammar is `py_string_literal`'s own, minus the delimiters, so the two
/// agree on what a Python literal may carry.
pub fn escape_python(text: String) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Render a string as a Python source literal. Uses double-quoted form with
/// backslash escapes — `repr` would also work but always picks single quotes
/// for unicode-free strings, which clashes with the rest of the generated
/// source's double-quote convention.
pub fn py_string_literal(text: String) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A Kotlin text constant past one class-file constant is built at class init
/// from pieces that each fit, counted in modified UTF-8.
#[cfg(test)]
mod kotlin_text_constants {
    use super::*;

    /// The bytes of modified UTF-8 `text` takes.
    pub(crate) fn modified(text: &str) -> usize {
        text.chars().map(modified_utf8_len).sum()
    }

    #[test]
    fn a_character_takes_its_bytes_of_modified_utf8() {
        assert_eq!(modified_utf8_len('\u{0}'), 2);
        assert_eq!(modified_utf8_len('a'), 1);
        assert_eq!(modified_utf8_len('\u{e9}'), 2);
        assert_eq!(modified_utf8_len('\u{20ac}'), 3);
        assert_eq!(modified_utf8_len('\u{1f600}'), 6);
    }

    /// At 65,535 bytes the text is one constant; at 65,536 it is two pieces,
    /// the first full, whatever the widths of its characters, and a character
    /// that would cross the limit opens the next piece whole.
    #[test]
    fn a_text_past_one_constant_is_cut_at_the_limit() {
        let euro = "\u{20ac}";
        for (fits, past) in [
            ("a".repeat(65_535), "a".repeat(65_536)),
            (euro.repeat(21_845), format!("{}a", euro.repeat(21_845))),
            ("\u{0}".repeat(32_767) + "a", "\u{0}".repeat(32_768)),
        ] {
            assert_eq!(modified(&fits), JVM_CONSTANT_MAX_BYTES);
            assert_eq!(jvm_constant_chunks(&fits), [fits.as_str()]);
            assert_eq!(modified(&past), JVM_CONSTANT_MAX_BYTES + 1);
            let chunks = jvm_constant_chunks(&past);
            assert_eq!(chunks.len(), 2);
            assert_eq!(chunks.concat(), past);
            assert!(chunks.iter().all(|c| modified(c) <= JVM_CONSTANT_MAX_BYTES));
        }
        // Six bytes that would cross the limit start the second piece.
        let crossing = format!("{}\u{1f600}", "a".repeat(65_530));
        let chunks = jvm_constant_chunks(&crossing);
        let ascii = "a".repeat(65_530);
        assert_eq!(chunks, [ascii.as_str(), "\u{1f600}"]);
        assert_eq!(jvm_constant_chunks(""), [""]);
    }

    #[test]
    fn a_kotlin_constant_past_the_limit_is_built_at_class_init() {
        assert_eq!(
            kotlin_string_val("NAME".into(), "a$\"b".into(), None),
            "const val NAME: String = \"a\\$\\\"b\""
        );
        let fits = kotlin_string_val("NAME".into(), "a".repeat(65_535), None);
        assert!(
            fits.starts_with("const val NAME: String = \"aaa"),
            "{}",
            &fits[..40]
        );
        assert_eq!(fits.lines().count(), 1);
        let past = kotlin_string_val(
            "NAME".into(),
            format!("{}$", "a".repeat(65_535)),
            Some("    ".into()),
        );
        let lines: Vec<&str> = past.lines().collect();
        assert_eq!(lines.len(), 4, "a head, two pieces and the close");
        assert_eq!(lines[0], "val NAME: String = buildString {");
        assert_eq!(
            lines[1],
            format!("        append(\"{}\")", "a".repeat(65_535))
        );
        assert_eq!(lines[2], "        append(\"\\$\")");
        assert_eq!(lines[3], "    }");
    }

    /// The limit is the constant's and not its spelling's: a character the
    /// literal escapes counts the one byte it stands for, so 65,535 backslashes
    /// are one constant though the source spells them in twice as many.
    #[test]
    fn a_kotlin_constant_is_measured_as_the_text_and_not_its_escapes() {
        let backslashes = "\\".repeat(65_535);
        assert_eq!(
            kotlin_string_val("NAME".into(), backslashes.clone(), None),
            format!("const val NAME: String = \"{}\"", "\\\\".repeat(65_535))
        );
        let past = kotlin_string_val("NAME".into(), format!("{backslashes}\\"), None);
        let lines: Vec<&str> = past.lines().collect();
        assert_eq!(lines.len(), 4, "a head, two pieces and the close");
        assert_eq!(lines[0], "val NAME: String = buildString {");
        assert_eq!(
            lines[1],
            format!("    append(\"{}\")", "\\\\".repeat(65_535))
        );
        assert_eq!(lines[2], "    append(\"\\\\\")");
        assert_eq!(lines[3], "}");
    }
}

#[cfg(test)]
mod json_text_table {
    use super::escape_json_string;

    /// tests/json_text/string_escape.json: the cases every engine's writer is
    /// measured against. The generation-time escaper writes the text a
    /// generated `_event.data` carries, so it is held to them too.
    #[test]
    fn the_generation_time_escaper_writes_the_one_form() {
        let path = format!(
            "{}/../tests/json_text/string_escape.json",
            crate::PACKAGE_DIR
        );
        let table: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("the shared escape table"))
                .expect("the table is JSON");
        let cases = table["cases"].as_array().expect("the table has cases");
        assert!(cases.len() >= 8, "the table lost cases: {}", cases.len());
        for case in cases {
            let text = |name: &str| {
                case[name]
                    .as_str()
                    .unwrap_or_else(|| panic!("a case's {name} is a string"))
                    .to_string()
            };
            assert_eq!(
                escape_json_string(text("text")),
                text("escaped"),
                "{}",
                text("name")
            );
        }
    }
}
