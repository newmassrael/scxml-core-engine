// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! §scxml-5.3: the one place a `<data>` id becomes a target-language
//! identifier.
//!
//! A typed reader is named after the variable it reads, in each backend's
//! own case convention. `<data id>` is an XML name and the data model is an
//! ECMAScript one, so the author may write a name that is legal there and
//! not in the language a backend emits: `box` is a Rust keyword, `object`
//! a Kotlin one, `pass` a Python one, `auto` a C++ one. A reader may also
//! land on a name the generated type already carries — `new` on a Rust
//! policy, `start` on a Kotlin machine, `t` beside C11's `<name>_t` typedef
//! — or on the same spelling as another variable once the case convention
//! has folded `a_b`, `a-b` and `aB` together.
//!
//! Each template used to spell the name itself, and none of them asked any
//! of this, so such a document generated code that did not compile — or,
//! in Python, silently replaced one method with another.
//!
//! The answer is decided here, once:
//!
//! - **Spelling** is per backend. Where the language has an idiomatic
//!   escape for a keyword it is used — Rust `r#`, Kotlin backticks, a
//!   trailing `_` in Python (PEP 8) — because an escaped reader is still
//!   the reader of that variable.
//! - **Existence** is not per backend. A variable that no escape can give a
//!   reader in some backend gets none in any, and says why in the
//!   manifest, for the reason `analyzer::readable_variables` states: a
//!   reader's existence must not depend on which backend a deployment
//!   generated.
//!
//! The names a generated type already carries are read off the templates
//! that emit it and the runtime type it extends, not listed by hand: a
//! member added to a template is reserved by the same edit.
//! `sce-build/tests/reader_names.rs` renders real documents in every
//! backend and checks that each member the output defines is reserved.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::filters;
use crate::generator::Language;

/// Each backend's spelling of one variable's reader.
///
/// Templates read the field for their own backend and nothing else, so a
/// backend cannot spell a reader some other way than the one whose
/// existence was decided here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub struct ReaderNames {
    pub rust: String,
    pub cpp: String,
    pub kotlin: String,
    pub go: String,
    pub python: String,
    /// The suffix after `<prefix><machine>_`; C11 readers are free
    /// functions, so this is the part the variable contributes.
    pub c11: String,
    pub swift: String,
}

impl ReaderNames {
    /// This variable's reader in `language`.
    pub fn get(&self, language: Language) -> &str {
        match language {
            Language::Rust => &self.rust,
            Language::Cpp => &self.cpp,
            Language::Kotlin => &self.kotlin,
            Language::Go => &self.go,
            Language::Python => &self.python,
            Language::C11 => &self.c11,
            Language::Swift => &self.swift,
        }
    }
}

/// Why a declared, typed variable has no reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnreadableReason {
    /// The name's declarations disagree about its type, so no reader type
    /// is a claim the document made.
    TypeDisagreement,
    /// A `json` reader names the variable inside an expression, and this
    /// name is not one an expression can denote (`screen-rules`).
    NotAnExpression,
    /// The name is a keyword of `language` that the language gives no way
    /// to escape (C++, or Rust `self` / `Self` / `super` / `crate`), or a
    /// name a C++ translation unit's preprocessor takes first: a C library
    /// macro (`EOF`, `NULL`) or a name reserved to the implementation
    /// (`__LINE__`).
    Keyword,
    /// The spelling is not an identifier in `language` at all — `_` folds
    /// to nothing in Go's PascalCase.
    NotAnIdentifier,
    /// The spelling is a member the generated type already carries.
    MemberCollision,
    /// Another variable folds to the same spelling in `language`.
    DuplicateSpelling,
}

/// One variable that has no reader, and the first backend that refused it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnreadableVariable {
    pub var: String,
    pub reason: UnreadableReason,
    /// The backend whose spelling could not be used; absent for the two
    /// reasons that are about the document rather than a language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<&'static str>,
    /// The spelling that was refused, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spelling: Option<String>,
    /// The other variable, for [`UnreadableReason::DuplicateSpelling`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<crate::forge::error::SourceLocation>,
}

/// Rust keywords that `r#` cannot escape: they are path segments, not
/// identifiers, and the reference rejects `r#self` and its three siblings.
const RUST_UNRAWABLE: &[&str] = &["self", "Self", "super", "crate"];

/// Kotlin hard keywords — the ones that cannot name a declaration without
/// backticks (Kotlin language specification, "Keywords and operators").
const KOTLIN_HARD_KEYWORDS: &[&str] = &[
    "as",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "interface",
    "is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// The words Swift 6.4.0 rejects as a plain, unescaped name: each failed to
/// compile as an enum case, a stored property, a method, a parameter or a local
/// (measured by compiling one declaration per word and context), plus `Type` and
/// `Protocol`, which an enum case or a property of that name declares and a
/// qualified use (`E.Type`) then reads as the metatype. The contextual keywords
/// (`open`, `some`, `any`, `package`, `get`, `set`, `async`, `none`, `optional`,
/// `required`, `prefix`, `left`, ...) compile in every one of those places and are
/// absent, as Kotlin's soft keywords are. `await` is absent for the same reason: it
/// parses as the operator only where an expression is expected.
///
/// A name written in backticks declares any of these as a property or a method,
/// and an access through the instance reads it back (measured for all of them,
/// `self`, `init`, `Type` and `Protocol` included), so a reader is escaped
/// ([`spell`]). A code identifier a generated type declares where the escape does
/// not reach is refused instead ([`is_reserved_word`]): an enum case `init` is read
/// as the initializer where a leading dot or a `switch` names it.
const SWIFT_RESERVED: &[&str] = &[
    "Any",
    "Protocol",
    "Self",
    "Type",
    "as",
    "associatedtype",
    "break",
    "case",
    "catch",
    "class",
    "continue",
    "default",
    "defer",
    "deinit",
    "do",
    "else",
    "enum",
    "extension",
    "fallthrough",
    "false",
    "fileprivate",
    "for",
    "func",
    "guard",
    "if",
    "import",
    "in",
    "init",
    "inout",
    "internal",
    "is",
    "let",
    "nil",
    "operator",
    "precedencegroup",
    "private",
    "protocol",
    "public",
    "repeat",
    "rethrows",
    "return",
    "self",
    "static",
    "struct",
    "subscript",
    "super",
    "switch",
    "throw",
    "throws",
    "true",
    "try",
    "typealias",
    "var",
    "where",
    "while",
];

/// Python keywords (`keyword.kwlist`, Python 3.12). The soft keywords
/// (`match`, `case`, `type`, `_`) name a method legally and are absent.
const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Why the generated Python cannot take a name an author declares, besides it
/// being a keyword.
///
/// A decoder's locals are not on this list. They are the generator's to keep
/// apart from an author's names (`forge::generator::python_field_local`), and
/// a wire specification's `len`, `bytes`, `body`, `value` and `raw` all work.
/// What follows are the names that cannot be kept apart, because the author's
/// name IS the public name: a field is the dataclass attribute, a flag is an
/// accessor method, a flag-input is a parameter. Each is a name the generated
/// class or call already uses for something else, and declaring it would
/// replace that — silently, since Python lets a class body rebind any name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PythonNameClash {
    /// A method a generated codec class defines: `decode`, `encode` and
    /// `encode_to_bytes` on every one, `_decode_at` on a CBOR map's and a
    /// content-line component's, and `dispatch` on a codec whose variant is
    /// read by its peek. A field or flag of that name is a class
    /// attribute bound before or after the method, and one of them wins: a
    /// field declared before the method takes the method as its default.
    ClassMethod,
    /// A name a class body evaluates while the class is being built, of a
    /// class whose members are the author's names (the value of a positional
    /// codec, of a CBOR map or of a content-line component, a line record, the
    /// `Protocol` a source satisfies): the `@classmethod` on `decode`, the
    /// `field(…)` a default is made by, the `@property` on each member of
    /// the `Protocol`, and the `@staticmethod` on `dispatch`, which a codec
    /// whose variant is read by its peek defines after its fields
    /// (docs/adr/0202). A field of that name binds it in the class scope first,
    /// and the next decorator or default is a call on the field's default.
    /// What can be named where it is called is kept out of the class body
    /// instead: a list's and an arm's default, and an enum's of any encoding
    /// (a positional field alone or in a group's arm, a CBOR map's or a
    /// content-line component's entry), is made by a lambda, which reads the
    /// module's names when it runs, and a CBOR map reads a record by a function
    /// of the module, so `list` is not a name an author is refused.
    ClassBody,
    /// A `__x__` name. Python reserves the form: `__debug__` cannot be
    /// assigned, and `__init__` or `__doc__` replaces what the class is made of.
    Dunder,
    /// A parameter of the generated `decode` or `encode` (`cls`, `cursor`,
    /// `self`, `w`, the `tag` and `parent_flags` a variant threads). A
    /// flag-input is one more parameter of the same call.
    CallParameter,
    /// A name in the decoder's own local namespace, `f_<field>`. A flag-input
    /// parameter spelled so would be read as the local of the field it spells.
    DecodeLocal,
    /// `service_handler`, for a procedure's input or helper. Each gets a public
    /// setter `set_<name>`, and the procedure base class already has
    /// `set_service_handler`, which the generated wrapper calls to hand the
    /// service handler over: the author's setter would replace it, and the
    /// handler would be set to nothing.
    InheritedSetter,
}

/// The methods a generated Python codec class defines, of any encoding:
/// `decode`, `encode` and `encode_to_bytes` on every one, `_decode_at`,
/// the read past the cursor's mark a CBOR map's or a content-line component's
/// `decode` makes and puts the cursor back from on a refusal, and `dispatch`,
/// the static method that hands the body of the arm a peeked variant's tag
/// names to its visitor (docs/adr/0202).
///
/// Read off the generated output, not invented: every method a codec class, or
/// a dataclass of its module, defines in `tests/forge/expected/*.py` and in
/// the Python of the documents
/// `a_python_codec_keeps_an_authors_names_apart_from_its_own` generates,
/// leaving out a `__x__` name and one spelled from a name the document
/// declares (a flag's accessor and its `set_` twin). That test recomputes the
/// list and compares it, so a method added to a template is on it by the same
/// edit.
pub const PYTHON_CODEC_METHODS: &[&str] = &[
    "_decode_at",
    "decode",
    "dispatch",
    "encode",
    "encode_to_bytes",
];

/// The names a generated class body evaluates, of every codec encoding. See
/// [`PythonNameClash::ClassBody`]; derived and compared in the same test, from
/// the committed output and from the Python each CBOR and content-line
/// document it names generates.
pub const PYTHON_CLASS_BODY_NAMES: &[&str] = &["classmethod", "field", "property", "staticmethod"];

/// The parameters of the generated `decode` and `encode` calls: `cls` and
/// `cursor`, `self` and `w`, and the `tag` and `parent_flags` a variant arm's
/// `decode` also takes.
pub const PYTHON_CALL_PARAMETERS: &[&str] = &["cls", "cursor", "parent_flags", "self", "tag", "w"];

/// The names a procedure's input or helper cannot take because its public
/// setter, `set_<name>`, would be one the procedure base class defines. Read off
/// the runtime's `ProcedureStateMachine`, and compared with it by
/// `a_python_kind_keeps_an_authors_names_apart_from_its_own`.
pub const PYTHON_PROCEDURE_SETTERS: &[&str] = &["service_handler"];

/// What kind of Python name a declaration is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PythonDeclaration {
    /// A codec field, flag, chain, repeat or embed, or an entry of a CBOR map
    /// or of a content-line component: a class attribute or an accessor method
    /// of the generated class.
    ClassAttribute,
    /// A `<sce:flag-input>`: a parameter of the generated call.
    CallParameter,
    /// A procedure's input or helper: a public setter `set_<name>`.
    ProcedureSetter,
}

/// Whether the generated Python cannot take `spelled` for a declaration of
/// `kind`, and which of the reasons above it is.
pub fn python_name_clash(kind: PythonDeclaration, spelled: &str) -> Option<PythonNameClash> {
    let dunder = spelled.len() > 4 && spelled.starts_with("__") && spelled.ends_with("__");
    match kind {
        PythonDeclaration::ClassAttribute => {
            if dunder {
                Some(PythonNameClash::Dunder)
            } else if PYTHON_CODEC_METHODS.contains(&spelled) {
                Some(PythonNameClash::ClassMethod)
            } else if PYTHON_CLASS_BODY_NAMES.contains(&spelled) {
                Some(PythonNameClash::ClassBody)
            } else {
                None
            }
        }
        PythonDeclaration::CallParameter => {
            if dunder {
                Some(PythonNameClash::Dunder)
            } else if PYTHON_CALL_PARAMETERS.contains(&spelled) {
                Some(PythonNameClash::CallParameter)
            } else if spelled.starts_with("f_") {
                Some(PythonNameClash::DecodeLocal)
            } else {
                None
            }
        }
        PythonDeclaration::ProcedureSetter => PYTHON_PROCEDURE_SETTERS
            .contains(&spelled)
            .then_some(PythonNameClash::InheritedSetter),
    }
}

/// Why `spelled` is refused as a Python name, as the clause a refusal carries
/// after the name.
pub fn python_name_clash_reason(clash: PythonNameClash) -> &'static str {
    match clash {
        PythonNameClash::ClassMethod => {
            "a method a generated python codec class defines, so a field or flag \
             of that name would replace it"
        }
        PythonNameClash::ClassBody => {
            "a name the generated python class body evaluates while it is built, \
             so a field of that name would be called in its place"
        }
        PythonNameClash::Dunder => "a name of the form __x__, which python reserves for itself",
        PythonNameClash::CallParameter => {
            "a parameter of the generated python decode and encode calls"
        }
        PythonNameClash::DecodeLocal => {
            "spelled as the local a generated python decoder binds a field to \
             (f_<field>)"
        }
        PythonNameClash::InheritedSetter => {
            "the name of a setter every generated python procedure class \
             inherits (set_service_handler), so an input or helper of that name \
             would replace it"
        }
    }
}

/// C++20 keywords and alternative tokens (ISO/IEC 14882:2020 [lex.key],
/// [lex.digraph]), plus the standard-library macros a generated header's
/// includes define with lowercase names, which a member function of the
/// same name would be expanded into. C++ has no escape for any of them.
const CPP_RESERVED: &[&str] = &[
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "char8_t",
    "char16_t",
    "char32_t",
    "class",
    "compl",
    "concept",
    "const",
    "consteval",
    "constexpr",
    "constinit",
    "const_cast",
    "continue",
    "co_await",
    "co_return",
    "co_yield",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "requires",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
    // <cassert>, <cerrno>, <cstddef>, <csetjmp>, <cstdarg>, <cstdio>
    "assert",
    "errno",
    "offsetof",
    "setjmp",
    "va_arg",
    "va_copy",
    "va_end",
    "va_start",
    "stdin",
    "stdout",
    "stderr",
];

/// C11 keywords C++ does not also reserve (ISO/IEC 9899:2011 §6.4.1).
const C_ONLY_KEYWORDS: &[&str] = &[
    "restrict",
    "_Alignas",
    "_Alignof",
    "_Atomic",
    "_Bool",
    "_Complex",
    "_Generic",
    "_Imaginary",
    "_Noreturn",
    "_Static_assert",
    "_Thread_local",
];

/// The object-like and function-like macros the C standard library headers
/// define (ISO/IEC 9899:2011 Annex B, and the POSIX error and signal numbers
/// `<errno.h>` and `<signal.h>` add on the hosts SCE builds for), which the C
/// and C++ a generated machine includes bring into every translation unit. A
/// member, a reader or a declared name spelled as one of them is expanded by
/// the preprocessor before the compiler reads it: a C++ event `EOF` would be
/// the enumerator `Event::(-1)`. `TRUE` and `FALSE` are no standard macro, but
/// platform headers a host build includes define them.
///
/// The lower-case names are in [`CPP_RESERVED`] already; the integer-width and
/// floating-point families are matched by [`C_LIBRARY_MACRO_FAMILIES`].
const C_LIBRARY_MACROS: &[&str] = &[
    // <stddef.h>, <stdio.h>, <stdlib.h>, <wchar.h>, <time.h>, <locale.h>
    "NULL",
    "EOF",
    "BUFSIZ",
    "FILENAME_MAX",
    "FOPEN_MAX",
    "L_tmpnam",
    "SEEK_CUR",
    "SEEK_END",
    "SEEK_SET",
    "TMP_MAX",
    "EXIT_FAILURE",
    "EXIT_SUCCESS",
    "MB_CUR_MAX",
    "RAND_MAX",
    "WEOF",
    "CLOCKS_PER_SEC",
    "TIME_UTC",
    "LC_ALL",
    "LC_COLLATE",
    "LC_CTYPE",
    "LC_MONETARY",
    "LC_NUMERIC",
    "LC_TIME",
    // <math.h>
    "HUGE_VAL",
    "HUGE_VALF",
    "HUGE_VALL",
    "INFINITY",
    "NAN",
    "FP_FAST_FMA",
    "FP_FAST_FMAF",
    "FP_FAST_FMAL",
    "FP_ILOGB0",
    "FP_ILOGBNAN",
    "FP_INFINITE",
    "FP_NAN",
    "FP_NORMAL",
    "FP_SUBNORMAL",
    "FP_ZERO",
    "MATH_ERREXCEPT",
    "MATH_ERRNO",
    "math_errhandling",
    // <fenv.h>
    "FE_ALL_EXCEPT",
    "FE_DFL_ENV",
    "FE_DIVBYZERO",
    "FE_DOWNWARD",
    "FE_INEXACT",
    "FE_INVALID",
    "FE_OVERFLOW",
    "FE_TONEAREST",
    "FE_TOWARDZERO",
    "FE_UNDERFLOW",
    "FE_UPWARD",
    // <limits.h>
    "CHAR_BIT",
    "CHAR_MAX",
    "CHAR_MIN",
    "INT_MAX",
    "INT_MIN",
    "LLONG_MAX",
    "LLONG_MIN",
    "LONG_MAX",
    "LONG_MIN",
    "MB_LEN_MAX",
    "SCHAR_MAX",
    "SCHAR_MIN",
    "SHRT_MAX",
    "SHRT_MIN",
    "UCHAR_MAX",
    "UINT_MAX",
    "ULLONG_MAX",
    "ULONG_MAX",
    "USHRT_MAX",
    // <stdint.h>, beside the width families
    "PTRDIFF_MAX",
    "PTRDIFF_MIN",
    "SIG_ATOMIC_MAX",
    "SIG_ATOMIC_MIN",
    "SIZE_MAX",
    "WCHAR_MAX",
    "WCHAR_MIN",
    "WINT_MAX",
    "WINT_MIN",
    // <float.h>, beside the FLT_, DBL_ and LDBL_ families
    "DECIMAL_DIG",
    "FLT_EVAL_METHOD",
    "FLT_RADIX",
    "FLT_ROUNDS",
    // <errno.h>, ISO C and POSIX
    "EDOM",
    "EILSEQ",
    "ERANGE",
    "E2BIG",
    "EACCES",
    "EADDRINUSE",
    "EADDRNOTAVAIL",
    "EAFNOSUPPORT",
    "EAGAIN",
    "EALREADY",
    "EBADF",
    "EBADMSG",
    "EBUSY",
    "ECANCELED",
    "ECHILD",
    "ECONNABORTED",
    "ECONNREFUSED",
    "ECONNRESET",
    "EDEADLK",
    "EDESTADDRREQ",
    "EDQUOT",
    "EEXIST",
    "EFAULT",
    "EFBIG",
    "EHOSTUNREACH",
    "EIDRM",
    "EINPROGRESS",
    "EINTR",
    "EINVAL",
    "EIO",
    "EISCONN",
    "EISDIR",
    "ELOOP",
    "EMFILE",
    "EMLINK",
    "EMSGSIZE",
    "EMULTIHOP",
    "ENAMETOOLONG",
    "ENETDOWN",
    "ENETRESET",
    "ENETUNREACH",
    "ENFILE",
    "ENOBUFS",
    "ENODATA",
    "ENODEV",
    "ENOENT",
    "ENOEXEC",
    "ENOLCK",
    "ENOLINK",
    "ENOMEM",
    "ENOMSG",
    "ENOPROTOOPT",
    "ENOSPC",
    "ENOSR",
    "ENOSTR",
    "ENOSYS",
    "ENOTCONN",
    "ENOTDIR",
    "ENOTEMPTY",
    "ENOTRECOVERABLE",
    "ENOTSOCK",
    "ENOTSUP",
    "ENOTTY",
    "ENXIO",
    "EOPNOTSUPP",
    "EOVERFLOW",
    "EOWNERDEAD",
    "EPERM",
    "EPIPE",
    "EPROTO",
    "EPROTONOSUPPORT",
    "EPROTOTYPE",
    "EROFS",
    "ESPIPE",
    "ESRCH",
    "ESTALE",
    "ETIME",
    "ETIMEDOUT",
    "ETXTBSY",
    "EWOULDBLOCK",
    "EXDEV",
    // <signal.h>, ISO C and POSIX
    "SIG_DFL",
    "SIG_ERR",
    "SIG_IGN",
    "SIGABRT",
    "SIGALRM",
    "SIGBUS",
    "SIGCHLD",
    "SIGCONT",
    "SIGFPE",
    "SIGHUP",
    "SIGILL",
    "SIGINT",
    "SIGKILL",
    "SIGPIPE",
    "SIGPOLL",
    "SIGPROF",
    "SIGQUIT",
    "SIGSEGV",
    "SIGSTOP",
    "SIGSYS",
    "SIGTERM",
    "SIGTRAP",
    "SIGTSTP",
    "SIGTTIN",
    "SIGTTOU",
    "SIGURG",
    "SIGUSR1",
    "SIGUSR2",
    "SIGVTALRM",
    "SIGWINCH",
    "SIGXCPU",
    "SIGXFSZ",
    // <stdnoreturn.h>
    "noreturn",
    // Platform headers
    "TRUE",
    "FALSE",
];

/// The C library macros that come in families: `<stdint.h>`'s width limits
/// and constant macros (`INT8_MAX`, `UINT_LEAST16_MAX`, `INT64_C`,
/// `INTMAX_MIN`), `<inttypes.h>`'s format macros (`PRId64`, `SCNuPTR`), and
/// `<float.h>`'s limits (`FLT_MAX`, `DBL_EPSILON`, `LDBL_MANT_DIG`).
static C_LIBRARY_MACRO_FAMILIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:",
        r"U?INT(?:_LEAST|_FAST)?(?:8|16|32|64)_(?:MAX|MIN|C)",
        r"|U?INT(?:MAX|PTR)_(?:MAX|MIN|C)",
        r"|(?:PRI|SCN)[diouxX](?:LEAST|FAST)?(?:8|16|32|64|MAX|PTR)",
        r"|(?:FLT|DBL|LDBL)_(?:DIG|EPSILON|MANT_DIG|MAX|MAX_10_EXP|MAX_EXP|MIN|MIN_10_EXP|MIN_EXP|TRUE_MIN|DECIMAL_DIG|HAS_SUBNORM)",
        r")$"
    ))
    .expect("the C library macro families are a fixed pattern")
});

/// The language of the document the Interpreter runs, as a refusal names it
/// beside the seven a backend generates. The Interpreter is no [`Language`]:
/// it generates nothing, and runs a `datamodel="sce-static"` document as the
/// ECMAScript document `forge::static_js` lowers it to.
pub const ECMASCRIPT: &str = "ecmascript";

/// The names ECMAScript gives no way to declare as a plain variable where the
/// Interpreter holds one: its reserved words, those of strict code among them
/// (the Interpreter's script engine writes a variable in a strict function,
/// which refuses `eval`, `arguments` and the words reserved for later use as
/// the name written), and the three values of the global object no script
/// can write (`undefined`, `NaN`, `Infinity`).
///
/// An object of the language that a script can write over (`Math`, `String`)
/// is no word of the language and is not here: what the lowered document
/// does beside a variable of such a name is `forge::static_js`'s to say.
const ECMASCRIPT_RESERVED: &[&str] = &[
    "Infinity",
    "NaN",
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Whether `spelled` is a name the document the Interpreter runs cannot
/// declare as a variable ([`ECMASCRIPT_RESERVED`]).
pub(crate) fn is_ecmascript_reserved_word(spelled: &str) -> bool {
    ECMASCRIPT_RESERVED.contains(&spelled)
}

/// Whether a C or C++ translation unit cannot declare `spelled` as a plain
/// name: a macro of [`C_LIBRARY_MACROS`] or [`C_LIBRARY_MACRO_FAMILIES`], or a
/// name the C and C++ standards reserve to the implementation, which spells
/// its own macros so (`__FILE__`, `__GNUC__`, `_WIN32`): one that begins with
/// two underscores, or with an underscore and a capital.
fn is_c_preprocessor_name(spelled: &str) -> bool {
    let mut chars = spelled.chars();
    let reserved_to_the_implementation = chars.next() == Some('_')
        && chars
            .next()
            .is_some_and(|second| second == '_' || second.is_ascii_uppercase());
    reserved_to_the_implementation
        || C_LIBRARY_MACROS.contains(&spelled)
        || C_LIBRARY_MACRO_FAMILIES.is_match(spelled)
}

/// The character a template tag is blanked to before a template is read for
/// the type names it writes ([`c_type_names`]): no identifier holds it, and a
/// name beside it is built from the document, through the tag.
const TEMPLATE_TAG: char = '\u{1}';

/// Every name of the shape a C type name has (a letter first, `_t` last:
/// `size_t`, `irq_state_t`) that `code` writes where a scope's ordinary
/// identifiers are looked up, which is where a variable, a parameter or a
/// member of the same name would be found in its place. A name after `.`,
/// `->` or `::` is a member or is qualified, and a name before `::` is looked
/// up among namespaces and types alone, so none of them is one. A name beside
/// [`TEMPLATE_TAG`] is built from the document, and a name beginning `sce_` is
/// the runtime's, in the space docs/adr/0213 D13 refuses a document's name.
fn unqualified_type_names(code: &str, into: &mut BTreeSet<String>) {
    static WORD: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z_][A-Za-z0-9_]*"));
    for found in WORD.find_iter(code) {
        let name = found.as_str();
        let shaped = name.len() > 2
            && name.ends_with("_t")
            && name.starts_with(|c: char| c.is_ascii_alphabetic());
        if !shaped || name.to_ascii_lowercase().starts_with("sce_") {
            continue;
        }
        let before = &code[..found.start()];
        let after = &code[found.end()..];
        let qualified_or_built = before.ends_with('.')
            || before.ends_with("->")
            || before.ends_with("::")
            || before.ends_with(TEMPLATE_TAG)
            || after.starts_with("::")
            || after.starts_with(TEMPLATE_TAG);
        if !qualified_or_built {
            into.insert(name.to_string());
        }
    }
}

/// Whether the template `name` (its path under the template tree) writes
/// `language`'s code: C11's machine and forge templates, its mesh router's and
/// its shared macros, and C++'s, whose machine templates are the tree's root
/// files and its action templates.
fn writes_c_family(language: Language, name: &str) -> bool {
    match language {
        Language::C11 => {
            name.starts_with("c/")
                || name.starts_with("forge/c/")
                || name.starts_with("mesh_router/c/")
                || name.starts_with("_macros/c_")
        }
        Language::Cpp => {
            !name.contains('/')
                || name.starts_with("forge/cpp/")
                || name.starts_with("mesh/cpp/")
                || name.starts_with("_macros/cpp_")
                || name.starts_with("actions/")
        }
        Language::Rust | Language::Kotlin | Language::Go | Language::Python | Language::Swift => {
            false
        }
    }
}

/// The type names a generated C11 or C++ translation unit writes unqualified
/// (docs/adr/0213, D14): the fixed-width integers and `size_t` of
/// `<stdint.h>` and `<stddef.h>`, and every other type the generator names
/// that is not the runtime's `sce_` one (`uintptr_t`, `irq_state_t`). A
/// variable, a parameter or a member a document names so is found where the
/// type is meant: in a C or C++ parameter list a later parameter's type reads
/// the earlier parameter, and in a C++ class a member so named changes what the
/// type's name means in the rest of the class. Empty for every other backend.
///
/// Read from what the generator writes, never listed: every C-family template
/// of the backend, its comments, its literals and its template tags blanked
/// ([`unqualified_type_names`]), and the type [`crate::forge::generator`]
/// spells each scalar `sce:type` as. A type a template or the spelling comes
/// to write is held here with no edit, and
/// `every_type_name_a_c_output_writes_unqualified_is_held`
/// (`sce-build/tests/reader_names.rs`) holds the rendered output to this set.
pub fn c_type_names(language: Language) -> &'static BTreeSet<String> {
    /// How a C-family backend spells a scalar `sce:type`.
    type ScalarSpelling = fn(&crate::forge::model::SceType) -> &'static str;
    static NAMES: LazyLock<BTreeMap<&'static str, BTreeSet<String>>> = LazyLock::new(|| {
        static TAG: LazyLock<Regex> =
            LazyLock::new(|| regex(r"(?s)\{\{.*?\}\}|\{%.*?%\}|\{#.*?#\}"));
        let blank = TEMPLATE_TAG.to_string();
        // Each C-family backend with the spelling of a scalar type it writes.
        let spellings: [(Language, ScalarSpelling); 2] = [
            (Language::C11, crate::forge::generator::c_type),
            (Language::Cpp, crate::forge::generator::cpp_type),
        ];
        spellings
            .into_iter()
            .map(|(language, spell)| {
                let mut names = BTreeSet::new();
                let syntax = crate::template_lexing::Syntax::of_language(language);
                for (name, template) in crate::template_registry::scope_of("") {
                    if !writes_c_family(language, name) {
                        continue;
                    }
                    let code = code_only(
                        template,
                        &crate::template_lexing::classify_template(template, syntax),
                    );
                    let code = TAG.replace_all(&code, blank.as_str());
                    unqualified_type_names(&without_c_tags(&code), &mut names);
                }
                for ty in crate::forge::model::SceType::SCALAR_ATTR_NAMES
                    .iter()
                    .copied()
                    .filter_map(crate::forge::model::SceType::from_attr)
                {
                    unqualified_type_names(spell(&ty), &mut names);
                }
                (language.canonical_name(), names)
            })
            .collect()
    });
    static NONE: BTreeSet<String> = BTreeSet::new();
    NAMES.get(language.canonical_name()).unwrap_or(&NONE)
}

/// The type names `source`, a generated C11 or C++ file, writes unqualified,
/// read as [`c_type_names`] reads a template: what a test holds to that set.
pub fn c_type_names_written(language: Language, source: &str) -> BTreeSet<String> {
    let syntax = crate::template_lexing::Syntax::of_language(language);
    let code = code_only(source, &crate::template_lexing::classify(source, syntax));
    let mut names = BTreeSet::new();
    unqualified_type_names(&without_c_tags(&code), &mut names);
    names
}

/// Whether the generated code of the backend named `language` (its canonical
/// name) writes `spelled` as a type ([`c_type_names`]): the reason a
/// refusal gives for it.
pub(crate) fn is_c_type_name(language: &str, spelled: &str) -> bool {
    [Language::C11, Language::Cpp]
        .into_iter()
        .any(|lang| lang.canonical_name() == language && c_type_names(lang).contains(spelled))
}

/// Whether `spelled` is a word `language` reserves — a keyword it gives no
/// way to declare as a plain name. One list per language, shared by the
/// reader spelling above and by the forge code-identifier rule.
pub(crate) fn is_reserved_word(language: Language, spelled: &str) -> bool {
    // `_` is not a name in Rust (the wildcard pattern: a parameter of that name
    // is not read back), Kotlin (an unnamed parameter), Go (the blank
    // identifier, which discards what it is given) or Swift (the wildcard, which
    // binds nothing and cannot be read), though each takes it where an
    // identifier is written: a keyword list cannot say so.
    if spelled == "_"
        && matches!(
            language,
            Language::Rust | Language::Kotlin | Language::Go | Language::Swift
        )
    {
        return true;
    }
    // A `__x__` name is Python's own: `__debug__` cannot be assigned, and
    // `__init__` or `__import__`, written as a field or a parameter, replaces what
    // the class or the module is made of. Python reserves the whole form.
    if matches!(language, Language::Python)
        && spelled.len() > 4
        && spelled.starts_with("__")
        && spelled.ends_with("__")
    {
        return true;
    }
    match language {
        Language::Rust => filters::RUST_KEYWORDS.contains(&spelled),
        Language::Kotlin => KOTLIN_HARD_KEYWORDS.contains(&spelled),
        Language::Python => PYTHON_KEYWORDS.contains(&spelled),
        Language::Go => filters::GO_KEYWORDS.contains(&spelled),
        Language::Cpp => {
            CPP_RESERVED.contains(&spelled)
                || is_c_preprocessor_name(spelled)
                || c_type_names(language).contains(spelled)
        }
        Language::C11 => {
            CPP_RESERVED.contains(&spelled)
                || C_ONLY_KEYWORDS.contains(&spelled)
                || is_c_preprocessor_name(spelled)
                || c_type_names(language).contains(spelled)
        }
        Language::Swift => SWIFT_RESERVED.contains(&spelled),
    }
}

/// Whether a reader function spelled `spelled` cannot be written on the type
/// generated for `machine` in `language`: a word the language reserves, or a
/// member the type already carries ([`reader_meets_a_member`]). The decision a
/// `datamodel="sce-static"` machine takes for the readers of its published
/// variables is the one [`assign`] takes for every other document's, so a
/// variable called `initial_state` or `accept_params` is refused a reader here
/// as it is there, and not given one that redeclares the policy's own method
/// (Go, C++) or replaces it without a word (Python).
pub(crate) fn reader_is_taken(language: Language, spelled: &str, machine: &str) -> bool {
    is_reserved_word(language, spelled) || reader_meets_a_member(language, spelled, machine)
}

/// Whether a reader spelled `spelled` lands on a member the type generated for
/// `machine` in `language` already carries. [`assign`] asks it of a reader
/// under a script data model and [`reader_is_taken`] of a published
/// `datamodel="sce-static"` variable's, so the two cannot answer apart.
///
/// A reader is a function of the type that holds the machine. Rust keeps a
/// type's functions apart from its fields and from every other type's
/// functions, so there a reader meets the policy's own functions alone
/// ([`rust_policy_holds_method`], docs/adr/0213, D4 and D6): `taken`, a
/// function of the host handles' door, is no member of the policy, and a
/// variable of that name keeps its reader in every backend. Asked of
/// [`reserved`], which holds every function any Rust template declares, it
/// was withheld in all of them, and the C++ and C11 hosts that read the
/// variable back no longer compiled. Every other backend is asked of
/// [`reserved`].
pub(crate) fn reader_meets_a_member(language: Language, spelled: &str, machine: &str) -> bool {
    match language {
        Language::Rust => rust_policy_holds_method(spelled),
        Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::C11
        | Language::Swift => reserved(language).covers(spelled, machine),
    }
}

/// One way a backend folds a declared name into an identifier — the folds a
/// keyword could come out equal to.
///
/// A form that adds to the name (`alias_`, `set_<name>`, `TYPE_<NAME>`,
/// `<struct>_<name>`) has no case here: no backend reserves a word shaped
/// like that, so it cannot collide and is left out rather than listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// As written.
    Verbatim,
    /// [`filters::to_snake_case`].
    Snake,
    /// [`filters::to_pascal_case`].
    Pascal,
    /// [`filters::to_camel_case`].
    Camel,
    /// [`filters::to_upper_snake_case`].
    UpperSnake,
    /// [`filters::to_lower_pascal_case`]: unlike [`Case::Camel`], which keeps
    /// the first word as written, it lowers the first letter of the Pascal
    /// fold, so `Map` and `map_` come out `map`.
    LowerPascal,
}

impl Case {
    /// `name` folded this way.
    pub fn spell(self, name: &str) -> String {
        match self {
            Case::Verbatim => name.to_string(),
            Case::Snake => filters::to_snake_case(name.to_string()),
            Case::Pascal => filters::to_pascal_case(name.to_string()),
            Case::Camel => filters::to_camel_case(name.to_string()),
            Case::UpperSnake => filters::to_upper_snake_case(name.to_string()),
            Case::LowerPascal => filters::to_lower_pascal_case(name.to_string()),
        }
    }
}

/// How each backend spells one kind of declared name, as the folds of
/// [`Case`] it applies, in [`Language::ALL`] order, and last how the
/// ECMAScript document the Interpreter runs spells it ([`ECMASCRIPT`]). An
/// empty entry is a backend that emits no identifier from the name at all —
/// it never reaches source, or reaches it only with something added.
pub type Spellings = [&'static [Case]; 8];

/// A name no backend declares: a reference to a name declared elsewhere,
/// which is refused where it is declared, or one used only at build time.
pub const NOT_DECLARED: Spellings = [&[], &[], &[], &[], &[], &[], &[], &[]];

/// The first backend, in [`Language::ALL`] order, that reserves the code
/// identifier `name` as `spellings` says it spells it, with that spelling.
///
/// A name one backend cannot declare is refused at parse for all of them
/// (`validation/reserved-code-identifier`), the same narrowing that refuses
/// `raw-value` — so the question has to be asked of what each backend
/// actually emits. Asking one fold of every name got both directions wrong:
/// a const `DEFAULT` (every backend spells it `DEFAULT`) was refused as
/// C++'s `default`, and a variant `match` (Rust spells it `Match`) as
/// Rust's `match`, while a variant `self` was refused only because the
/// wrong fold happened to agree with Rust's `Self`.
///
/// The Interpreter is asked eighth, of the document it runs: it is a lane a
/// document runs on as the seven are, and a variable `function` is no more a
/// name it can hold than `override` is one Rust can. The language is
/// answered by the name a refusal gives it, a backend's
/// [`Language::canonical_name`] or [`ECMASCRIPT`].
pub fn reserved_in(name: &str, spellings: &Spellings) -> Option<(&'static str, String)> {
    let (backends, interpreter) = spellings.split_at(Language::ALL.len());
    Language::ALL
        .iter()
        .copied()
        .zip(backends)
        .find_map(|(language, cases)| {
            cases
                .iter()
                .map(|case| case.spell(name))
                .find(|spelled| is_reserved_word(language, spelled))
                .map(|spelled| (language.canonical_name(), spelled))
        })
        .or_else(|| {
            interpreter
                .iter()
                .flat_map(|cases| cases.iter())
                .map(|case| case.spell(name))
                .find(|spelled| is_ecmascript_reserved_word(spelled))
                .map(|spelled| (ECMASCRIPT, spelled))
        })
}

/// What a type already defines: exact names, and the prefixes of names it
/// builds from document ids (`history_<state>`, `on_entry_<state>`), which a
/// reader spelled with that prefix could meet.
#[derive(Debug, Default)]
pub struct Reserved {
    pub names: BTreeSet<String>,
    pub prefixes: BTreeSet<String>,
    /// Names built from the machine's own name — a C++ constructor is
    /// `<machine>()` and `<machine>Policy()` — kept as the suffix after it.
    pub machine_suffixes: BTreeSet<String>,
}

impl Reserved {
    /// Whether `name` is taken on a type generated for `machine`.
    pub fn covers(&self, name: &str, machine: &str) -> bool {
        self.names.contains(name)
            || self
                .prefixes
                .iter()
                .any(|p| name.len() > p.len() && name.starts_with(p.as_str()))
            || name
                .strip_prefix(machine)
                .is_some_and(|suffix| self.machine_suffixes.contains(suffix))
    }

    /// Collect every match of `pattern`'s group 1 in `text`. A match
    /// followed directly by a template expression is the fixed half of a
    /// name built from the document, and is kept as a prefix.
    fn scrape(&mut self, text: &str, pattern: &Regex) {
        for caps in pattern.captures_iter(text) {
            let m = caps
                .get(1)
                .expect("reserved-member patterns capture group 1");
            let name = m.as_str().trim_start_matches("r#");
            if text[m.end()..].starts_with("{{") {
                self.prefixes.insert(name.to_string());
            } else {
                self.names.insert(name.to_string());
            }
        }
    }
}

/// The runtime type each backend's generated machine extends or
/// implements, whose members a reader would hide or duplicate.
const RUST_RUNTIME_POLICY: &str = checkout_file!("backends/rust/runtime/src/policy.rs");
const KOTLIN_RUNTIME_ENGINE: &str = checkout_file!(
    "backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/StateMachineEngine.kt"
);
const PYTHON_RUNTIME_POLICY: &str = checkout_file!("backends/python/runtime/sce_runtime/policy.py");
const CPP_RUNTIME_ENGINE: &str = checkout_file!("sce/include/static/StaticExecutionEngine.h");

/// The templates a backend's generated type is emitted from — the backend's
/// own directory, read through the registry the generator loads from.
///
/// The transition function's template is not one of them: it writes a file of
/// its own whose names live in a module, package or namespace of their own, so
/// its `size` or `transition` is no member a reader could hide. Read as the
/// machine's, it refused C++ the published `size` a document declared. C11's
/// one namespace is held apart by the prefix [`reserved`] adds instead.
fn backend_templates(language: Language) -> Vec<&'static str> {
    let transition_function = crate::generator::transition_function_template(language);
    crate::template_registry::embedded_templates_for(language)
        .into_iter()
        .filter(|(name, _)| *name != transition_function)
        .filter(|(name, _)| match language {
            // Both load the whole tree; C++ owns the root files and C11 `c/`.
            Language::Cpp => !name.contains('/'),
            Language::C11 => name.starts_with("c/"),
            Language::Rust
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::Swift => !name.starts_with("_macros/"),
        })
        .map(|(_, content)| content)
        .collect()
}

/// `source` with every comment and literal blanked, so a scan for member
/// names reads definitions and not the prose explaining them. Template tags
/// are code, and stay: C11's names are spelled through them.
pub fn code_only(source: &str, classes: &[crate::template_lexing::Class]) -> String {
    source
        .chars()
        .zip(classes)
        .map(|(c, class)| match class {
            crate::template_lexing::Class::Code => c,
            _ if c == '\n' => '\n',
            _ => ' ',
        })
        .collect()
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("reserved-member patterns are fixed and must compile")
}

/// What a member definition looks like in each backend's source — a
/// function, and a field where the language keeps fields in one namespace
/// with methods. Deliberately loose: a name reserved that the type does not
/// carry costs one reader for an unusual variable name, while a member
/// missed is generated code that does not compile.
///
/// C11 is absent: its names are free functions and typedefs spelled with the
/// machine's symbol prefix, which [`scan_template`] and [`rendered_members`]
/// each build from what they are reading.
fn member_patterns(language: Language) -> Vec<Regex> {
    match language {
        Language::Rust => vec![regex(r"\bfn\s+((?:r#)?[A-Za-z_][A-Za-z0-9_]*)")],
        // A definition, a declaration or a call: every unqualified name
        // followed by `(` that is not reached through `.`, `->` or `::`,
        // and every name ending in `_`, which is how the policy spells its
        // data members.
        Language::Cpp => vec![
            regex(r"(?:^|[^.:>A-Za-z0-9_])([A-Za-z_][A-Za-z0-9_]*)\s*\("),
            regex(r"\b([A-Za-z][A-Za-z0-9]*(?:_[A-Za-z0-9]+)*_)(?:[^A-Za-z0-9_]|\{\{)"),
        ],
        Language::Kotlin => vec![regex(r"\bfun\s+(?:<[^>]*>\s*)?([A-Za-z_][A-Za-z0-9_]*)")],
        // Methods, and the properties of the policy class. Swift keeps a type's
        // properties and methods in one namespace, and the class body is written
        // at one indent, so a `var` or `let` at that indent is a member, where one
        // deeper is a local.
        Language::Swift => vec![
            regex(r"\bfunc\s+(?:<[^>]*>\s*)?`?([A-Za-z_][A-Za-z0-9_]*)"),
            regex(
                r"(?m)^    (?:(?:public|private|fileprivate|internal|final|static|lazy)\s+)*(?:var|let)\s+`?([A-Za-z_][A-Za-z0-9_]*)",
            ),
        ],
        // Methods; the policy struct's fields are read from its body alone
        // (`GO_POLICY_FIELD`), because a package-level constant shares no
        // namespace with a method and the same line shape declares one.
        Language::Go => vec![regex(r"func\s*\([^)]*\)\s*([A-Z][A-Za-z0-9_]*)")],
        // Methods, and instance attributes, which shadow a method of the
        // same name. An attribute a template builds from the document
        // (`self._invoke_starts_{{ invoke_info.field_suffix }}: int = 0`, one
        // per invoke) is matched through its template tags, so its fixed half
        // is kept as a prefix as a method's is.
        Language::Python => vec![
            regex(r"\bdef\s+([A-Za-z_][A-Za-z0-9_]*)"),
            regex(
                r"\bself\.([A-Za-z_][A-Za-z0-9_]*)(?:\{\{[^}]*\}\}[A-Za-z0-9_]*)*\s*(?::[^=\n]*)?=",
            ),
        ],
        Language::C11 => Vec::new(),
    }
}

/// The body of each Go policy struct in `code` — rendered, or in a template
/// whose type name is `{{ machine_name }}Policy` — and a field line inside
/// one.
static GO_POLICY_STRUCT: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?s)type\s+(?:\{\{[^}]*\}\}|[A-Za-z0-9_])*Policy\s+struct\s*\{(.*?)\n\}")
});
static GO_POLICY_FIELD: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^\s+([A-Z][A-Za-z0-9_]*)\s+[\[\]*A-Za-z]"));

/// Scan `code` for the members `language`'s patterns name, and — for Go —
/// the fields of every policy struct in it.
fn scan_code(language: Language, code: &str, into: &mut Reserved) {
    for pattern in &member_patterns(language) {
        into.scrape(code, pattern);
    }
    if language == Language::Go {
        for body in GO_POLICY_STRUCT.captures_iter(code) {
            into.scrape(&body[1], &GO_POLICY_FIELD);
        }
    }
}

/// A C tag, the name after `struct`, `union` or `enum`, is in a name space of
/// its own (C11 6.2.3), apart from the ordinary identifiers a reader function
/// is one of: `struct m_links` and a reader `m_links` are two names, while the
/// typedef `m_links_t` is one a reader meets. A tag is spelled through template
/// tags in a template and as a plain name once rendered, and both are blanked.
static C_TAG: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\b(struct|union|enum)\s+(?:\{\{[^}]*\}\}|[A-Za-z0-9_])+"));

/// `code` with the name each C tag declares or refers to removed, keeping the
/// keyword, so a C11 scan reads the ordinary identifiers alone.
fn without_c_tags(code: &str) -> std::borrow::Cow<'_, str> {
    C_TAG.replace_all(code, "$1")
}

/// Scan one template of `language`'s for the names its generated type
/// carries.
fn scan_template(language: Language, template: &str, into: &mut Reserved) {
    let syntax = crate::template_lexing::Syntax::of_language(language);
    let code = code_only(
        template,
        &crate::template_lexing::classify_template(template, syntax),
    );
    match language {
        Language::C11 => {
            // `<prefix><machine>_<name>`, spelled either as the two tags or
            // through a `{% set %}` binding of them (`_t` in microstep).
            let mut spellings = vec![r"csym_prefix\s*\}\}\{\{\s*model\.name".to_string()];
            let lines: Vec<&str> = template.lines().collect();
            for binding in crate::template_lexing::set_bindings(&lines) {
                if binding.value.contains("csym_prefix") && binding.value.contains("model.name") {
                    spellings.push(regex::escape(&binding.name));
                }
            }
            let pattern = regex(&format!(
                r"\{{\{{\s*(?:{})\s*\}}\}}_([A-Za-z0-9_]+)",
                spellings.join("|")
            ));
            into.scrape(&without_c_tags(&code), &pattern);
        }
        Language::Cpp => {
            scan_code(language, &code, into);
            // `<machine>()` and `<machine>Policy()` — constructors, named by
            // the document.
            static MACHINE_MEMBER: LazyLock<Regex> =
                LazyLock::new(|| regex(r"\{\{\s*model\.name\s*\}\}([A-Za-z0-9_]*)\s*\("));
            for caps in MACHINE_MEMBER.captures_iter(&code) {
                into.machine_suffixes.insert(caps[1].to_string());
            }
        }
        Language::Kotlin => {
            scan_code(language, &code, into);
            // A dispatch or a table the Kotlin templates write through
            // `kotlin/dispatch.kt.jinja2` is split into parts named
            // `<name>Part<n>`, so a call names members its own text does not
            // spell: a literal name reserves `<name>Part`, and a name the call
            // builds from the document (`"<name>" ~ …`) its fixed half, as a
            // function spelled through a template tag does.
            static BOUNDED_CALL: LazyLock<Regex> = LazyLock::new(|| {
                regex(r#"\bbounded_(?:when|map)\(\s*"([A-Za-z_][A-Za-z0-9_]*)"(\s*~)?"#)
            });
            for caps in BOUNDED_CALL.captures_iter(&code) {
                let name = &caps[1];
                if caps.get(2).is_some() {
                    into.prefixes.insert(name.to_string());
                } else {
                    into.prefixes.insert(format!("{name}Part"));
                }
            }
        }
        Language::Rust | Language::Go | Language::Python | Language::Swift => {
            scan_code(language, &code, into)
        }
    }
}

/// The member names a generated source file defines, read the way
/// [`reserved`] reads the templates: `source` is rendered output, scanned as
/// code alone. C11 spells its names through template tags that rendering
/// has replaced, so for it the scan is for `c11_symbols` — the rendered
/// `<prefix><machine>_` — instead.
///
/// The guard test holds every name found here to [`reserved`], which is how
/// a member built from a document id, invisible in the template text, is
/// found reserved by prefix or not at all.
pub fn rendered_members(language: Language, source: &str, c11_symbols: &str) -> BTreeSet<String> {
    let syntax = crate::template_lexing::Syntax::of_language(language);
    let code = code_only(source, &crate::template_lexing::classify(source, syntax));
    let mut found = Reserved::default();
    if language == Language::C11 {
        let pattern = regex(&format!(r"\b{}([A-Za-z0-9_]+)", regex::escape(c11_symbols)));
        found.scrape(&without_c_tags(&code), &pattern);
    } else {
        scan_code(language, &code, &mut found);
    }
    found.names
}

/// The members a generated type of `language` inherits from its runtime, the
/// half of [`reserved`] no template spells.
fn scan_runtime(language: Language, reserved: &mut Reserved) {
    let runtime = match language {
        Language::Rust => RUST_RUNTIME_POLICY,
        Language::Kotlin => KOTLIN_RUNTIME_ENGINE,
        Language::Python => PYTHON_RUNTIME_POLICY,
        Language::Cpp => CPP_RUNTIME_ENGINE,
        // Go's policy fields are read from its templates (`GO_POLICY_STRUCT`),
        // C11 spells its names through the template tags, and Swift has no
        // runtime type for a machine to extend yet.
        Language::Go | Language::C11 | Language::Swift => return,
    };
    let syntax = crate::template_lexing::Syntax::of_language(language);
    let code = code_only(runtime, &crate::template_lexing::classify(runtime, syntax));
    scan_code(language, &code, reserved);
}

/// The members each backend's generated type carries.
pub fn reserved(language: Language) -> &'static Reserved {
    static RESERVED: LazyLock<BTreeMap<&'static str, Reserved>> = LazyLock::new(|| {
        Language::ALL
            .iter()
            .map(|&language| {
                let mut reserved = Reserved::default();
                for template in backend_templates(language) {
                    scan_template(language, template, &mut reserved);
                }
                scan_runtime(language, &mut reserved);
                if language == Language::Cpp {
                    // The rows a policy holds are written with the macros of the
                    // C runtime's headers (`SCE_STATE_ROW`, `SCE_ENTRY_STEP`,
                    // docs/adr/0242), which the generator spells in the rows it
                    // hands the template. Every macro of those headers begins
                    // `SCE_`, and the preprocessor rewrites a reader of such a
                    // name wherever it is declared or called. C11's reader
                    // begins with the machine's name, so it meets none.
                    reserved.prefixes.insert("SCE_".to_string());
                }
                if language == Language::C11 {
                    // A local `<invoke>`'s child machine is
                    // `<parent>__sce_synth_invoke__<id>`, and C11 has one
                    // namespace for the parent's functions and the child's.
                    let infix = crate::mesh::deploy::SYNTH_INVOKE_INFIX;
                    reserved
                        .prefixes
                        .insert(infix.strip_prefix('_').unwrap_or(infix).to_string());
                    // A machine's transition function is
                    // `<machine>_transition_function_<name>`, in the same
                    // namespace as the machine's `<machine>_<reader>`.
                    let infix = crate::generator::TRANSITION_FUNCTION_C_INFIX;
                    reserved
                        .prefixes
                        .insert(infix.strip_prefix('_').unwrap_or(infix).to_string());
                }
                (language.canonical_name(), reserved)
            })
            .collect()
    });
    &RESERVED[language.canonical_name()]
}

/// The members `language`'s generator defines for `model` beside its
/// templates ([`crate::generator::emitted_beside_templates`]), read the way
/// [`rendered_members`] reads a generated file.
///
/// [`reserved`] reads the templates, and cannot see a member spelled in Rust
/// — the typed payload channel's, a native action interface's, a typed
/// host-run invoke's. Those are built from the document, so they are
/// reserved for the document rather than for every machine.
pub fn emitted_members(language: Language, model: &crate::model::SCXMLModel) -> BTreeSet<String> {
    let code = crate::generator::emitted_beside_templates(model, language);
    rendered_members(language, &code, &format!("{}_", model.name))
}

/// Whether a generated Kotlin machine already holds a property named `name`: one
/// the engine it extends declares for a subclass to see, or one its own template
/// writes into the class.
///
/// Kotlin keeps properties and functions apart, so [`reserved`], which reads the
/// functions, does not answer this: a `datamodel="sce-static"` variable published
/// as the property `clock` hides the engine's `clock` and does not compile, while
/// a reader function of that name would have. Read from the same two sources
/// [`reserved`] reads, so a property the engine gains is held here by itself.
pub(crate) fn kotlin_machine_holds_property(name: &str) -> bool {
    kotlin_machine_properties().contains(name)
}

/// The properties [`kotlin_machine_holds_property`] answers from, whole: a test
/// of every name the generator gives a machine asks for each of them.
pub(crate) fn kotlin_machine_properties() -> &'static BTreeSet<String> {
    static HELD: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
        // A member of the class body: indented one level, `val` or `var`, after
        // modifiers. The engine's `private` ones are not a subclass's to meet and
        // are left out by not being among the modifiers; the template's are
        // members of the generated class itself, so they count.
        let inherited = regex(
            r"(?m)^    (?:(?:open|protected|internal|public|override|lateinit|abstract|final)\s+)*(?:val|var)\s+([A-Za-z_][A-Za-z0-9_]*)\b",
        );
        let own = regex(
            r"(?m)^    (?:(?:private|open|protected|internal|public|override|lateinit|final)\s+)*(?:val|var)\s+([A-Za-z_][A-Za-z0-9_]*)\b",
        );
        let syntax = crate::template_lexing::Syntax::of_language(Language::Kotlin);
        let mut held = BTreeSet::new();
        // The engine's file opens with other declarations, whose constructor
        // parameters are written the way a member is; the class is the last of it.
        let engine = KOTLIN_RUNTIME_ENGINE
            .find("abstract class StateMachineEngine")
            .map(|at| &KOTLIN_RUNTIME_ENGINE[at..])
            .expect("the Kotlin runtime declares StateMachineEngine");
        let code = code_only(engine, &crate::template_lexing::classify(engine, syntax));
        for caps in inherited.captures_iter(&code) {
            held.insert(caps[1].to_string());
        }
        for template in backend_templates(Language::Kotlin) {
            let code = code_only(
                template,
                &crate::template_lexing::classify_template(template, syntax),
            );
            for caps in own.captures_iter(&code) {
                held.insert(caps[1].to_string());
            }
        }
        held
    });
    &HELD
}

/// A block of a Rust template that declares a type's functions: an `impl` or
/// a `trait`, from its header to the brace that closes it at the left margin,
/// which a template may write after the tag that ends a loop. Group 1 is the
/// keyword, group 2 the rest of the header and group 3 the body.
static RUST_TYPE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ms)^(?:pub(?:\([a-z]+\))? )?(?:unsafe )?(impl|trait)\b(.*?)\{\n(.*?)^(?:\{%[^%\n]*%\})?\}",
    )
});

/// The header of a [`RUST_TYPE_BLOCK`] whose type is the policy,
/// `{{ machine_name }}Policy` with the generics it is used with or none. An
/// `impl` for the engine of a policy names the policy inside the engine's own
/// brackets, and is not one.
static RUST_POLICY_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?:\{\{\s*machine_name\s*\}\}|\b[A-Za-z0-9_]*)Policy(?:\{\{\s*policy_generics_use\s*\}\}|<[^<>\n]*>)?\s*$",
    )
});

/// A function written at an indent, which in a template with no block of its
/// own is a function of the block the template is included into.
static RUST_INDENTED_FN: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^[ \t]+[^\n]*?\bfn\s+((?:r#)?[A-Za-z_][A-Za-z0-9_]*)"));

/// The body of the Rust policy struct in a template, and a field line inside
/// one.
static RUST_POLICY_STRUCT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ms)^pub struct (?:\{\{[^}]*\}\}|[A-Za-z0-9_])*Policy(?:\{\{[^}]*\}\}|<[^<>\n]*>)?\s*\{\n(.*?)^\}",
    )
});
static RUST_POLICY_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?m)^[ \t]+(?:pub(?:\([a-z]+\))?\s+)?([a-z_][a-z0-9_]*)(?:\{\{[^}]*\}\})?\s*:")
});

/// `code`, a Rust template with its comments and literals blanked, split into
/// the bodies of the blocks that declare the policy's functions and the text
/// outside every block.
fn rust_policy_blocks(code: &str) -> (Vec<&str>, String) {
    let mut bodies = Vec::new();
    let mut outside = String::new();
    let mut last = 0;
    for block in RUST_TYPE_BLOCK.captures_iter(code) {
        let (Some(whole), Some(header), Some(body)) = (block.get(0), block.get(2), block.get(3))
        else {
            continue;
        };
        outside.push_str(&code[last..whole.start()]);
        last = whole.end();
        if &block[1] == "impl" && RUST_POLICY_HEADER.is_match(header.as_str()) {
            bodies.push(body.as_str());
        }
    }
    outside.push_str(&code[last..]);
    (bodies, outside)
}

/// The functions a generated Rust policy has: the ones its templates write in
/// an `impl` of the policy, the ones a template with no block of its own
/// writes into the block it is included into, and the ones of the runtime
/// trait the policy implements.
///
/// Rust keeps a type's functions apart from its fields and from the functions
/// of every other type, so [`reserved`], which reads every function of every
/// template, holds more than a reader can meet, under any data model: `taken`
/// is a function of the host handles' door, and a policy reads a variable of
/// that name through `taken()`. Read from the two sources [`reserved`] reads,
/// so a function the policy gains is held here by itself.
pub fn rust_policy_methods() -> &'static Reserved {
    static METHODS: LazyLock<Reserved> = LazyLock::new(|| {
        let syntax = crate::template_lexing::Syntax::of_language(Language::Rust);
        let patterns = member_patterns(Language::Rust);
        let mut methods = Reserved::default();
        for template in backend_templates(Language::Rust) {
            let code = code_only(
                template,
                &crate::template_lexing::classify_template(template, syntax),
            );
            let (bodies, outside) = rust_policy_blocks(&code);
            for body in bodies {
                for pattern in &patterns {
                    methods.scrape(body, pattern);
                }
            }
            methods.scrape(&outside, &RUST_INDENTED_FN);
        }
        scan_runtime(Language::Rust, &mut methods);
        methods
    });
    &METHODS
}

/// Whether a generated Rust policy already has a function named `name`
/// ([`rust_policy_methods`]), or builds one of that shape: every name the
/// generator spells beside the templates begins `sce_`
/// (`sce_rebuild_view_<variable>`), so a reader of that shape is the
/// generator's to name.
pub(crate) fn rust_policy_holds_method(name: &str) -> bool {
    name.starts_with("sce_") || rust_policy_methods().covers(name, "")
}

/// The fields the Rust policy struct declares beside the document's variables,
/// read off the template that writes the struct: a field added there is held
/// here by the same edit. A field built from a document id
/// (`child_<invoke>`) is kept as its fixed half, a prefix.
pub fn rust_policy_fields() -> &'static Reserved {
    static FIELDS: LazyLock<Reserved> = LazyLock::new(|| {
        let syntax = crate::template_lexing::Syntax::of_language(Language::Rust);
        let mut fields = Reserved::default();
        for template in backend_templates(Language::Rust) {
            let code = code_only(
                template,
                &crate::template_lexing::classify_template(template, syntax),
            );
            for body in RUST_POLICY_STRUCT.captures_iter(&code) {
                fields.scrape(&body[1], &RUST_POLICY_FIELD);
            }
        }
        fields
    });
    &FIELDS
}

/// Every member the generator gives the type that holds a machine's variables
/// on `language`, whichever of the type's namespaces it stands in: the
/// functions [`reserved`] reads, the fields of the Rust policy
/// ([`rust_policy_fields`]) and the properties of the Kotlin machine
/// (`kotlin_machine_holds_property`), which those two languages keep apart
/// from the functions. Read off the templates and the runtimes, so a member
/// the generator gains is here by the edit that adds it; the tests of
/// docs/adr/0213 ask each of them as a variable's name.
pub fn machine_members(language: Language) -> Reserved {
    let functions = reserved(language);
    let mut members = Reserved {
        names: functions.names.clone(),
        prefixes: functions.prefixes.clone(),
        machine_suffixes: functions.machine_suffixes.clone(),
    };
    match language {
        Language::Rust => {
            let fields = rust_policy_fields();
            members.names.extend(fields.names.iter().cloned());
            members.prefixes.extend(fields.prefixes.iter().cloned());
        }
        Language::Kotlin => members
            .names
            .extend(kotlin_machine_properties().iter().cloned()),
        Language::Cpp | Language::Go | Language::Python | Language::C11 | Language::Swift => {}
    }
    members
}

/// A spelling, or why there is none.
enum Spelling {
    Name(String),
    Refused(UnreadableReason, String),
}

/// Whether `name` is an ASCII identifier: a letter or `_`, then letters,
/// digits and `_`, and not `_` alone.
pub(crate) fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name != "_"
}

/// Spell `id`'s reader in `language`, escaping a keyword where the language
/// can.
fn spell(id: &str, language: Language) -> Spelling {
    let base = match language {
        Language::Rust | Language::Python | Language::C11 => filters::to_snake_case(id.to_string()),
        Language::Go => filters::to_pascal_case(id.to_string()),
        Language::Kotlin | Language::Swift => filters::to_camel_case(id.to_string()),
        // C++ keeps the author's spelling, as it always has; only the two
        // delimiters an XML name allows and an identifier does not change.
        Language::Cpp => id.replace(['.', '-'], "_"),
    };
    if !is_identifier(&base) {
        return Spelling::Refused(UnreadableReason::NotAnIdentifier, base);
    }
    match language {
        Language::Rust if RUST_UNRAWABLE.contains(&base.as_str()) => {
            Spelling::Refused(UnreadableReason::Keyword, base)
        }
        Language::Rust if filters::RUST_KEYWORDS.contains(&base.as_str()) => {
            Spelling::Name(format!("r#{base}"))
        }
        Language::Kotlin if KOTLIN_HARD_KEYWORDS.contains(&base.as_str()) => {
            Spelling::Name(format!("`{base}`"))
        }
        Language::Swift if SWIFT_RESERVED.contains(&base.as_str()) => {
            Spelling::Name(format!("`{base}`"))
        }
        Language::Python if PYTHON_KEYWORDS.contains(&base.as_str()) => {
            Spelling::Name(format!("{base}_"))
        }
        Language::Cpp if is_reserved_word(Language::Cpp, &base) => {
            Spelling::Refused(UnreadableReason::Keyword, base)
        }
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::C11
        | Language::Swift => Spelling::Name(base),
    }
}

/// The bare identifier a spelling declares, without its escape.
fn declared(name: &str) -> &str {
    name.trim_start_matches("r#").trim_matches('`')
}

/// Decide which of `candidates` get readers, and name them.
///
/// `candidates` are the variables that passed the document-level rules, in
/// emission order; `refused` already holds those that did not. A candidate
/// refused in any backend is refused in all of them, and the first backend
/// in [`Language::ALL`] order to refuse it is the one recorded. `model` is the
/// document: its `name` is what some backends build members from, and what
/// it declares decides the members the generator adds beside the templates
/// ([`emitted_members`]).
pub fn assign(
    candidates: Vec<crate::model::Variable>,
    model: &crate::model::SCXMLModel,
    refused: &mut Vec<UnreadableVariable>,
) -> Vec<crate::model::Variable> {
    let machine = model.name.as_str();
    let emitted: BTreeMap<&'static str, BTreeSet<String>> = if candidates.is_empty() {
        BTreeMap::new()
    } else {
        Language::ALL
            .iter()
            .map(|&language| (language.canonical_name(), emitted_members(language, model)))
            .collect()
    };
    let mut named: Vec<(crate::model::Variable, ReaderNames)> = Vec::new();
    'candidate: for var in candidates {
        let mut spellings: BTreeMap<&'static str, String> = BTreeMap::new();
        for &language in Language::ALL {
            let refusal = match spell(&var.id, language) {
                Spelling::Refused(reason, spelling) => Some((reason, spelling, None)),
                Spelling::Name(name) => {
                    let bare = declared(&name);
                    if reader_meets_a_member(language, bare, machine)
                        || emitted
                            .get(language.canonical_name())
                            .is_some_and(|names| names.contains(bare))
                    {
                        Some((UnreadableReason::MemberCollision, name, None))
                    } else if let Some((other, _)) = named
                        .iter()
                        .find(|(_, names)| declared(names.get(language)) == bare)
                    {
                        Some((
                            UnreadableReason::DuplicateSpelling,
                            name,
                            Some(other.id.clone()),
                        ))
                    } else {
                        spellings.insert(language.canonical_name(), name);
                        None
                    }
                }
            };
            if let Some((reason, spelling, with)) = refusal {
                refused.push(UnreadableVariable {
                    var: var.id.clone(),
                    reason,
                    language: Some(language.canonical_name()),
                    // Go folds `_` to nothing, which is no spelling at all.
                    spelling: (!spelling.is_empty()).then_some(spelling),
                    with,
                    location: var.source_location.clone(),
                });
                continue 'candidate;
            }
        }
        let take = |spellings: &mut BTreeMap<&'static str, String>, language: Language| {
            spellings
                .remove(language.canonical_name())
                .expect("every backend spelled an accepted reader")
        };
        let names = ReaderNames {
            rust: take(&mut spellings, Language::Rust),
            cpp: take(&mut spellings, Language::Cpp),
            kotlin: take(&mut spellings, Language::Kotlin),
            go: take(&mut spellings, Language::Go),
            python: take(&mut spellings, Language::Python),
            c11: take(&mut spellings, Language::C11),
            swift: take(&mut spellings, Language::Swift),
        };
        named.push((var, names));
    }
    named
        .into_iter()
        .map(|(mut var, names)| {
            var.reader = Some(names);
            var
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Interpreter is asked eighth, of the ECMAScript document it runs:
    /// its reserved words, those of strict code and the three values no
    /// script can write, and no object of the language a script can write
    /// over. A backend that reserves the same spelling is the one named.
    /// Turns red where the eighth column is not read.
    #[test]
    fn the_interpreter_is_asked_of_the_document_it_runs() {
        let mut spellings: Spellings = NOT_DECLARED;
        assert_eq!(reserved_in("function", &spellings), None);
        spellings[Language::ALL.len()] = &[Case::Verbatim];
        for word in [
            "function",
            "instanceof",
            "new",
            "eval",
            "arguments",
            "implements",
            "undefined",
            "NaN",
            "Infinity",
            "let",
            "yield",
        ] {
            assert_eq!(
                reserved_in(word, &spellings),
                Some((ECMASCRIPT, word.to_string())),
                "{word}"
            );
        }
        for name in [
            "Math", "String", "In", "Function", "nan", "override", "auto",
        ] {
            assert_eq!(reserved_in(name, &spellings), None, "{name}");
        }
        spellings[0] = &[Case::Verbatim];
        assert_eq!(
            reserved_in("let", &spellings),
            Some((Language::Rust.canonical_name(), "let".to_string()))
        );
        assert!(
            ECMASCRIPT_RESERVED.windows(2).all(|pair| pair[0] < pair[1]),
            "sorted, each word once"
        );
    }

    /// docs/adr/0213, D14: the type names a generated C11 or C++ translation
    /// unit writes unqualified are read from its templates and from the type
    /// each scalar `sce:type` is spelled as, and each is a name those two
    /// backends reserve. The fixed-width integers, `size_t` and `uintptr_t`
    /// are among them; no name of the runtime's `sce_` space is, and no
    /// backend that writes no C has any. Turns red if the template scan or the
    /// spelling of a scalar is dropped, or if `is_reserved_word` stops asking.
    #[test]
    fn the_c_type_names_are_read_from_what_the_generator_writes() {
        for language in [Language::C11, Language::Cpp] {
            let names = c_type_names(language);
            for name in [
                "size_t",
                "uintptr_t",
                "uint8_t",
                "uint16_t",
                "uint32_t",
                "uint64_t",
                "int8_t",
                "int16_t",
                "int32_t",
                "int64_t",
            ] {
                assert!(
                    names.contains(name),
                    "{} writes `{name}`: {names:?}",
                    language.canonical_name()
                );
                assert!(is_reserved_word(language, name), "{name}");
            }
            assert!(
                names
                    .iter()
                    .all(|name| name.ends_with("_t") && !name.starts_with("sce_")),
                "{names:?}"
            );
            assert!(!is_reserved_word(language, "document_named_t"));
        }
        for language in [
            Language::Rust,
            Language::Kotlin,
            Language::Go,
            Language::Python,
            Language::Swift,
        ] {
            assert!(c_type_names(language).is_empty());
            assert!(!is_reserved_word(language, "size_t"));
        }
        assert!(is_c_type_name("c11", "size_t") && is_c_type_name("cpp", "int32_t"));
        assert!(!is_c_type_name("rust", "size_t"));
    }

    /// A type name is read where a scope looks its ordinary identifiers up: not
    /// as a member (`.`, `->`), not qualified (`std::`), not before `::`, and
    /// not in a comment, a literal or the runtime's `sce_` space. Turns red if
    /// any of those is read as a type the output writes.
    #[test]
    fn a_type_name_is_read_where_a_scope_looks_it_up() {
        let written = c_type_names_written(
            Language::Cpp,
            "std::uint8_t a; s.size_t; p->q_t; sce_x_t y; uint16_t b; foo_t::bar();\n\
             /* int8_t */ const char *c = \"int16_t\";\n",
        );
        assert_eq!(written, BTreeSet::from(["uint16_t".to_string()]));
    }

    fn name(id: &str, language: Language) -> Option<String> {
        match spell(id, language) {
            Spelling::Name(n) => Some(n),
            Spelling::Refused(..) => None,
        }
    }

    #[test]
    fn a_kotlin_machine_holds_the_properties_of_its_engine_and_its_template() {
        // The engine's, which a variable published under the same name would hide.
        for held in ["clock", "currentState", "isInFinalState", "transitions"] {
            assert!(
                kotlin_machine_holds_property(held),
                "`{held}` is a property of the Kotlin engine"
            );
        }
        // The template's own, written into the generated class.
        assert!(kotlin_machine_holds_property("snapshot"));
        // A name the class does not hold, a function of the engine (Kotlin keeps
        // functions apart from properties), a parameter of a declaration above the
        // engine in its file, and a local of a method are none of them held.
        for free in ["count", "tick", "sendId", "handler"] {
            assert!(
                !kotlin_machine_holds_property(free),
                "`{free}` is no property of a generated Kotlin machine"
            );
        }
    }

    #[test]
    fn a_keyword_is_escaped_where_the_language_can() {
        assert_eq!(name("box", Language::Rust).as_deref(), Some("r#box"));
        assert_eq!(
            name("object", Language::Kotlin).as_deref(),
            Some("`object`")
        );
        assert_eq!(name("pass", Language::Python).as_deref(), Some("pass_"));
        assert_eq!(name("box", Language::Cpp).as_deref(), Some("box"));
        assert_eq!(name("class", Language::Swift).as_deref(), Some("`class`"));
        // `open` is a contextual keyword: it declares a name as it stands.
        assert_eq!(name("open", Language::Swift).as_deref(), Some("open"));
    }

    #[test]
    fn a_keyword_no_escape_reaches_is_refused() {
        assert_eq!(name("auto", Language::Cpp), None);
        assert_eq!(name("self", Language::Rust), None);
        assert_eq!(name("_", Language::Go), None);
    }

    #[test]
    fn an_xml_name_delimiter_is_not_passed_to_cpp() {
        assert_eq!(
            name("screen-rules", Language::Cpp).as_deref(),
            Some("screen_rules")
        );
    }

    #[test]
    fn the_members_a_type_carries_are_reserved() {
        let m = "machine";
        assert!(reserved(Language::Rust).covers("new", m));
        assert!(reserved(Language::Rust).covers("publish_in_predicate_states", m));
        assert!(reserved(Language::Kotlin).covers("start", m));
        assert!(reserved(Language::Go).covers("ScriptEngine", m));
        assert!(reserved(Language::C11).covers("t", m));
        assert!(reserved(Language::C11).covers("engine_space_t", m));
        assert!(reserved(Language::Python).covers("initial_state", m));
        assert!(reserved(Language::Cpp).covers("initialize", m));
        assert!(reserved(Language::Cpp).covers("sessionId_", m));
        assert!(reserved(Language::Cpp).covers("machine", m));
        assert!(reserved(Language::Cpp).covers("machinePolicy", m));
        // A macro the policy's rows are written with, and no name beside it.
        assert!(reserved(Language::Cpp).covers("SCE_STATE_ROW", m));
        assert!(!reserved(Language::Cpp).covers("sce_state_row", m));
        assert!(!reserved(Language::C11).covers("SCE_STATE_ROW", m));
        assert!(!reserved(Language::Rust).covers("slot", m));
        assert!(!reserved(Language::Go).covers("AiLoopStateRun", m));
    }

    /// Rust keeps a type's functions to the type, so the reader of a
    /// `datamodel="sce-static"` variable meets the policy's own functions and
    /// no other type's (docs/adr/0213): its constructors and accessors, the
    /// functions of the traits it implements, the ones a template with no
    /// block of its own writes into it, the runtime trait's, and each one
    /// built from the document.
    #[test]
    fn a_rust_policy_holds_its_own_functions_and_no_other_types() {
        for held in [
            "new",
            "build",
            "accept_params",
            "actions",
            "test_context",
            "event_id",
            "save_at",
            "default",
            "do_tick_children",
            "publish_in_predicate_states",
            "initial_state",
            "settle_child_worker",
            "sce_rebuild_view_board",
        ] {
            assert!(
                rust_policy_holds_method(held),
                "`{held}` is a function of the Rust policy"
            );
        }
        // A function of the engine, of the host handles' door or of a codec's
        // reader is another type's, and a field shares no namespace with a
        // function: each of these is reserved for a reader the looser way
        // (`reserved`) or names a field, and none is a function of the policy.
        for other in ["taken", "start", "tick", "index", "read"] {
            assert!(
                reserved(Language::Rust).covers(other, "machine"),
                "`{other}` is a function some generated Rust type has"
            );
            assert!(
                !rust_policy_holds_method(other),
                "`{other}` is no function of the Rust policy"
            );
        }
        for free in ["count", "session_id", "pending_invokes"] {
            assert!(
                !rust_policy_holds_method(free),
                "`{free}` is no function of the Rust policy"
            );
        }
        // What the policy holds is part of what `reserved` holds, read from
        // the same templates by the same pattern.
        let policy = rust_policy_methods();
        for name in &policy.names {
            assert!(
                reserved(Language::Rust).names.contains(name),
                "`{name}` is read off a template `reserved` does not read"
            );
        }
        for prefix in &policy.prefixes {
            assert!(
                reserved(Language::Rust).prefixes.contains(prefix),
                "`{prefix}` is read off a template `reserved` does not read"
            );
        }
    }

    /// A reader meets, on Rust, the functions of the policy alone, and on every
    /// other backend what [`reserved`] holds: the one answer [`assign`] and
    /// [`reader_is_taken`] take. `taken` is a function of the host handles'
    /// door, which every Rust template is read for, and no function of the
    /// policy, so it keeps its reader. Turns red where a Rust reader is asked of
    /// every function a Rust template declares.
    #[test]
    fn a_rust_reader_meets_the_policys_functions_and_no_other_types() {
        let m = "inbox_probe";
        assert!(reserved(Language::Rust).covers("taken", m));
        assert!(!reader_meets_a_member(Language::Rust, "taken", m));
        assert!(!reader_is_taken(Language::Rust, "taken", m));
        for held in ["new", "initial_state", "sce_rebuild_view_board"] {
            assert!(
                reader_meets_a_member(Language::Rust, held, m),
                "`{held}` is a function of the Rust policy"
            );
        }
        for &language in Language::ALL {
            if language == Language::Rust {
                continue;
            }
            for name in ["taken", "start", "initial_state", "initialize", "count"] {
                assert_eq!(
                    reader_meets_a_member(language, name, m),
                    reserved(language).covers(name, m),
                    "{language:?}: `{name}`"
                );
            }
        }
    }

    /// The fields the Rust policy struct declares beside the document's
    /// variables are read off the template that writes the struct: a fixed
    /// field as its name, and one built from a document id as its fixed half.
    #[test]
    fn the_fields_of_the_rust_policy_are_read_off_its_template() {
        let fields = rust_policy_fields();
        for held in [
            "session_id",
            "actions",
            "script_engine",
            "pending_invokes",
            "sce_inputs",
            "sce_now_ms",
            "sce_position",
            "test_context",
        ] {
            assert!(
                fields.names.contains(held),
                "`{held}` is a field of the Rust policy: {:?}",
                fields.names
            );
        }
        for built in ["child_", "pending_done_invoke_", "invoke_starts_"] {
            assert!(
                fields.prefixes.contains(built),
                "`{built}<id>` is a field of the Rust policy: {:?}",
                fields.prefixes
            );
        }
        // A variable's own field is written through a template tag alone, and
        // a function of the policy is no field.
        assert!(!fields.covers("v_count", ""), "{:?}", fields.prefixes);
        assert!(!fields.names.contains("new"), "{:?}", fields.names);
        // No fixed field begins as a built one does: `child_session_id` stood
        // beside `child_<invoke id>`, and an `<invoke id="session_id">`
        // declared it twice (docs/adr/0213).
        for name in &fields.names {
            assert!(
                !fields
                    .prefixes
                    .iter()
                    .any(|built| name.starts_with(built.as_str())),
                "the fixed field `{name}` is a name the policy builds from a document id: {:?}",
                fields.prefixes
            );
        }
    }

    /// The backend a template of the tree writes a machine for, by the name
    /// the tree's root knows the template under; `None` for one that writes
    /// no machine.
    fn machine_lane(template: &str) -> Option<&'static str> {
        for lane in ["rust", "go", "kotlin", "python", "swift"] {
            if template.starts_with(&format!("{lane}/"))
                || template.starts_with(&format!("_macros/{lane}_"))
            {
                return Some(lane);
            }
        }
        if template.starts_with("c/") || template.starts_with("_macros/c_") {
            return Some("c11");
        }
        let cpp = !template.contains('/')
            || template.starts_with("actions/")
            || template.starts_with("_macros/cpp_");
        cpp.then_some("cpp")
    }

    /// What a backend holds for an `<invoke>` is named from the invoke's id
    /// ([`crate::model::invoke_identifier`]), and the id is a name of the
    /// document: every lower snake id is one. So such a name ends in the id,
    /// behind a fixed half that begins no other such name of the backend and
    /// no member the backend fixes, and two of them are one name only where
    /// their ids are one id. C11 wrote `child_<id>_active` beside
    /// `child_<id>`, and an `<invoke id="kid_active">` beside an `<invoke
    /// id="kid">` declared `child_kid_active` twice (docs/adr/0213).
    ///
    /// Read off every template of the tree. Turns red where a template writes
    /// more of a name behind the id, where one fixed half begins another, and
    /// where a member a backend fixes begins as a built one does.
    #[test]
    fn a_name_built_from_an_invokes_id_ends_in_the_id_behind_a_half_of_its_own() {
        let built =
            regex(r"([A-Za-z_][A-Za-z0-9_]*)?\{\{[^{}]*\bfield_suffix\b[^{}]*\}\}([A-Za-z0-9_]*)");
        let joined = regex(r#"['"]([^'"]*)['"]\s*~\s*\(?\s*[a-z_.]*\bfield_suffix\b"#);
        let appended = regex(r#"\bfield_suffix\b[^~{}%'"]*~\s*['"]([^'"]*)['"]"#);
        let slot_then_more = regex(r"\{\{\s*(?:[a-z_]+\.)?slot\s*\}\}[A-Za-z0-9_]");
        let trailing_name = regex(r"[A-Za-z_][A-Za-z0-9_]*$");
        // By backend: each fixed half, and whether the id follows it in Pascal
        // case.
        let mut halves: BTreeMap<&'static str, BTreeSet<(String, bool)>> = BTreeMap::new();
        let templates = crate::template_registry::scope_of("");
        for &(template, text) in &templates {
            let lane = machine_lane(template);
            // C++ ends a data member in `_`, so its id is last but for that.
            let ends = |tail: &str| tail.is_empty() || (lane == Some("cpp") && tail == "_");
            for caps in built.captures_iter(text) {
                let whole = caps.get(0).expect("a match");
                assert!(
                    ends(&caps[2]),
                    "{template}: `{}` goes on behind the invoke's id",
                    whole.as_str()
                );
                let (Some(lane), Some(half)) = (lane, caps.get(1)) else {
                    continue;
                };
                // A half that follows another tag is part of a name built from
                // more than the id (`childEngineWrapper<Machine>_<Id>`).
                if !text[..half.start()].ends_with('}') {
                    halves.entry(lane).or_default().insert((
                        half.as_str().to_string(),
                        whole.as_str().contains("to_pascal_case"),
                    ));
                }
            }
            for caps in joined.captures_iter(text) {
                let whole = caps.get(0).expect("a match");
                let literal = caps.get(1).expect("a literal");
                let joined_to_more = text[..whole.start()].trim_end().ends_with('~');
                let (Some(lane), Some(half)) = (lane, trailing_name.find(literal.as_str())) else {
                    continue;
                };
                if !joined_to_more {
                    halves
                        .entry(lane)
                        .or_default()
                        .insert((half.as_str().to_string(), false));
                }
            }
            for caps in appended.captures_iter(text) {
                assert!(
                    lane == Some("cpp") && &caps[1] == "_",
                    "{template}: `{}` joins more of a name behind the invoke's id",
                    &caps[0]
                );
            }
            assert!(
                !slot_then_more.is_match(text),
                "{template}: a slot built from an invoke's id has more of a name written behind it"
            );
        }

        // Every backend but Kotlin, which the assertion below holds apart.
        for language in Language::ALL
            .iter()
            .filter(|&&language| language != Language::Kotlin)
        {
            let lane = language.canonical_name();
            assert!(
                halves.contains_key(lane),
                "{lane} builds names from an invoke's id: {halves:?}"
            );
        }
        assert!(
            !halves.contains_key("kotlin"),
            "Kotlin holds an invoke by its id and builds no name from it: {halves:?}"
        );
        for held in [
            "child_",
            "active_child_",
            "invoke_id_of_child_",
            "invoke_starts_",
        ] {
            assert!(
                halves["c11"].iter().any(|(half, _)| half == held),
                "C11 holds `{held}<id>`: {halves:?}"
            );
        }
        for (lane, of_lane) in &halves {
            for (half, _) in of_lane {
                for (other, _) in of_lane {
                    assert!(
                        half == other || !other.starts_with(half.as_str()),
                        "{lane}: `{other}<id>` begins as `{half}<id>` does"
                    );
                }
            }
        }

        // How each backend's templates reach a member of the type that holds
        // these names: through the machine in C11, Go, Rust and Python, by a
        // name ending in `_` in C++, and by the bare name in Swift.
        let members: [(&str, Regex); 6] = [
            ("c11", regex(r"\bsm->([A-Za-z_][A-Za-z0-9_]*)")),
            ("go", regex(r"\bp\.([A-Za-z_][A-Za-z0-9_]*)")),
            ("rust", regex(r"\bself\.([A-Za-z_][A-Za-z0-9_]*)")),
            ("python", regex(r"\bself\.([A-Za-z_][A-Za-z0-9_]*)")),
            ("cpp", regex(r"\b([A-Za-z_][A-Za-z0-9_]*_)\b")),
            ("swift", regex(r"\b([A-Za-z_][A-Za-z0-9_]*)\b")),
        ];
        for (lane, member) in &members {
            let of_lane = &halves[*lane];
            let own = templates
                .iter()
                .filter(|(template, _)| machine_lane(template) == Some(*lane));
            for &(template, text) in own {
                for caps in member.captures_iter(text) {
                    let reached = caps.get(1).expect("a name");
                    // The fixed half of a built name, with its id still a tag.
                    if text[reached.end()..].starts_with("{{") {
                        continue;
                    }
                    for (half, pascal) in of_lane {
                        let Some(rest) = reached.as_str().strip_prefix(half.as_str()) else {
                            continue;
                        };
                        let begins_an_id = rest.chars().next().is_some_and(|c| {
                            c.is_ascii_digit()
                                || if *pascal {
                                    c.is_ascii_uppercase()
                                } else {
                                    c.is_ascii_lowercase()
                                }
                        });
                        assert!(
                            !begins_an_id,
                            "{template}: the member `{}` is a name `{half}<id>` spells",
                            reached.as_str()
                        );
                    }
                }
            }
        }
    }

    /// A Kotlin dispatch or table split into parts (`kotlin/dispatch.kt.jinja2`)
    /// reserves its parts by the name its call gives: `<name>Part` for a
    /// literal name, the fixed half for one built from the document. And a
    /// state's or a transition's own method, spelled through a template tag,
    /// by its fixed half.
    #[test]
    fn a_kotlin_dispatch_split_into_parts_reserves_its_parts() {
        let m = "machine";
        let kotlin = reserved(Language::Kotlin);
        assert!(kotlin.covers("onEntryPart0", m));
        assert!(kotlin.covers("stateIdOfPart3", m));
        assert!(kotlin.covers("childStatesPart0", m));
        assert!(kotlin.covers("firstEnabledTransitionOfIdle", m));
        assert!(kotlin.covers("firstEnabledTransitionOfIdlePart1", m));
        assert!(kotlin.covers("transitionContentOfIdle", m));
        assert!(kotlin.covers("transitionContentOfIdleAt2", m));
        assert!(kotlin.covers("onEntryOfIdle", m));
        assert!(kotlin.covers("onExitOfIdle", m));
        assert!(kotlin.covers("saveVariablesPart0", m));
        // A name the dispatch does not build stays free.
        assert!(!kotlin.covers("startOfDay", m));
        assert!(!kotlin.covers("entered", m));
    }

    /// The count of an invoke's starts is a member per invoke, named from its
    /// field suffix, so each backend that keeps it in a namespace a reader
    /// shares holds its fixed half as a prefix. Python's is an instance
    /// attribute, which a template spells through its tags; C++'s a data
    /// member. Rust's field and C11's struct member share no namespace with a
    /// reader, and Go's lowercase field none with an exported one.
    #[test]
    fn an_invokes_start_count_is_reserved_where_a_reader_could_meet_it() {
        let m = "machine";
        assert!(reserved(Language::Python)
            .prefixes
            .contains("_invoke_starts_"));
        assert!(reserved(Language::Python).covers("_invoke_starts_inv_absent", m));
        assert!(reserved(Language::Python).covers("_invoke_starts_0zz5fzx", m));
        assert!(reserved(Language::Cpp).covers("invokeStarts_inv_absent_", m));
        // The prefix alone names no counter.
        assert!(!reserved(Language::Python).covers("_invoke_starts_", m));
    }

    /// An attribute built from the document is read as a prefix and a whole
    /// attribute as a name; a rendered one, whose tags are gone, as a name.
    #[test]
    fn a_python_attribute_spelled_through_template_tags_is_a_prefix() {
        let mut read = Reserved::default();
        scan_code(
            Language::Python,
            "        self._count_{{ inv.field_suffix }}: int = 0\n        self._plain = 1\n",
            &mut read,
        );
        assert!(read.prefixes.contains("_count_"), "{read:?}");
        assert!(read.names.contains("_plain"), "{read:?}");
        let rendered = rendered_members(Language::Python, "self._count_inv: int = 0\n", "m_");
        assert!(rendered.contains("_count_inv"), "{rendered:?}");
    }

    /// A transition function's names are in a scope of their own, so a reader
    /// the machine is given may share one: C++'s `size` is the one that was
    /// refused, a published variable of a fixture every C++ lane builds.
    ///
    /// A language whose function declares nothing the machine does not (Go's
    /// declares `String` on its own `State` and `Event`, as the machine's
    /// types do) has nothing to hold here, so the count that keeps this from
    /// measuring nothing is taken over every language rather than each.
    #[test]
    fn a_transition_functions_names_are_not_the_machines_members() {
        let m = "machine";
        let mut held = 0usize;
        for language in
            crate::forge::codegen_matrix::emitting(crate::forge::model::ForgeKind::Statechart)
                .collect::<Vec<_>>()
                .iter()
        {
            if *language == Language::C11 {
                continue;
            }
            let template = crate::generator::transition_function_template(*language);
            let (_, source) = crate::template_registry::embedded_templates_for(*language)
                .into_iter()
                .find(|(name, _)| *name == template)
                .unwrap_or_else(|| panic!("{language:?} has no template named {template}"));
            let mut declared = Reserved::default();
            scan_template(*language, source, &mut declared);
            assert!(
                !declared.names.is_empty(),
                "{language:?}: the scan read no name from {template}, so this measures nothing"
            );
            // The machine's own names come from its templates and from the
            // runtime it inherits: Rust's `is_final` is a `StatePolicy`
            // method, so the function's `is_final` is the machine's too.
            let mut machine = Reserved::default();
            for other in backend_templates(*language) {
                scan_template(*language, other, &mut machine);
            }
            scan_runtime(*language, &mut machine);
            let own: Vec<&String> = declared
                .names
                .iter()
                .filter(|name| !machine.covers(name, m))
                .filter(|name| !is_reserved_word(*language, name))
                .collect();
            for name in own {
                assert!(
                    !reserved(*language).covers(name, m),
                    "{language:?}: `{name}` is declared only by {template}, and is reserved"
                );
                held += 1;
            }
        }
        assert!(
            held > 0,
            "no transition function declares a name its machine does not, so this measures nothing"
        );
        assert!(!reserved(Language::Cpp).covers("size", m));
    }

    /// C11 has one namespace, so the function's prefix is held off a reader:
    /// a variable `transition_function_state` would be a reader spelled as the
    /// function's own state type.
    #[test]
    fn a_c11_reader_is_held_off_the_transition_functions_prefix() {
        let m = "machine";
        assert!(reserved(Language::C11).covers("transition_function_state", m));
        assert!(reserved(Language::C11).covers("transition_function_transition", m));
        // The prefix alone is no symbol of the function, which are all longer.
        assert!(!reserved(Language::C11).covers("transition_function", m));
    }

    /// A C tag takes no name a reader could be given, in the templates or in
    /// what they render: a variable `links` keeps its reader `m_links` beside the
    /// link table's `struct m_links`, and the typedef beside it stays reserved.
    #[test]
    fn a_c11_tag_takes_no_readers_name() {
        let rendered = rendered_members(
            Language::C11,
            "typedef struct m_links { int n; } m_links_t;\nunion m_cell *next;\nenum m_side_e side;\n",
            "m_",
        );
        assert_eq!(rendered, BTreeSet::from(["links_t".to_string()]));
        assert!(!reserved(Language::C11).covers("links", "m"));
        assert!(reserved(Language::C11).covers("links_t", "m"));
    }

    /// The helpers a C11 machine writes for the coupling of a link it imports
    /// (docs/adr/0111, D2) are spelled under `link_`, as its tallies and its
    /// latches are, so the fixed half of each takes the reader of no variable
    /// named for something else. `lostArrived` and `postedBlank` are variables
    /// of documents every lane reads back, and each lost its reader in every
    /// backend while the helpers were spelled `_lost_<link>` and
    /// `_posted_<link>_t`. The helpers that keep the bytes a posted row lends
    /// (`_link_row_keep_<event>`, `_link_event_kept`, `_link_aim_kept`) are
    /// spelled the same way, so `rowKeep<X>`, `eventKept` and `aimKept` keep
    /// their readers.
    #[test]
    fn a_c11_coupling_s_helpers_take_no_reader_of_a_plain_name() {
        let m = "machine";
        for id in ["lostArrived", "postedBlank"] {
            for &language in Language::ALL {
                let spelled = name(id, language)
                    .unwrap_or_else(|| panic!("{language:?} spells a reader of {id}"));
                assert!(
                    !reader_is_taken(language, declared(&spelled), m),
                    "{language:?}: the reader `{spelled}` of `{id}` is taken"
                );
            }
        }
        let c11 = reserved(Language::C11);
        for free in [
            "signalled_twice",
            "signal_write_count",
            "latched_refused_count",
            "latched_write_refused_count",
            "row_keep_noted",
            "event_kept",
            "aim_kept",
        ] {
            assert!(!c11.covers(free, m), "`{free}` is no helper's name");
        }
        // Each helper is still held off a reader, by the half it is spelled with.
        for helper in [
            "link_lost_audited",
            "link_posted_audited_t",
            "link_posted_refused_audited_t",
            "link_latched_refused_audited_t",
            "link_latched_write_refused_audited",
            "link_signalled_audited_t",
            "link_signal_write_audited",
            "link_row_keep_noted",
            "link_event_kept",
            "link_aim_kept",
        ] {
            assert!(c11.covers(helper, m), "`{helper}` is a helper's name");
        }
    }

    /// `_` binds nothing where it is written as a name in Rust, Kotlin and Go,
    /// and Python reserves the whole `__x__` form: neither is in a keyword list,
    /// and each was a name the generator accepted and a compiler or an
    /// interpreter then read as something else.
    #[test]
    fn a_name_that_binds_nothing_or_that_python_owns_is_reserved() {
        for language in [Language::Rust, Language::Kotlin, Language::Go] {
            assert!(is_reserved_word(language, "_"), "{language:?}");
        }
        for language in [Language::Cpp, Language::C11, Language::Python] {
            assert!(!is_reserved_word(language, "_"), "{language:?}");
        }
        assert!(is_reserved_word(Language::Python, "__init__"));
        assert!(is_reserved_word(Language::Python, "__import__"));
        // Nothing shorter or looser than the form, and no other language.
        assert!(!is_reserved_word(Language::Python, "__"));
        assert!(!is_reserved_word(Language::Python, "____"));
        assert!(!is_reserved_word(Language::Python, "__private"));
        assert!(!is_reserved_word(Language::Rust, "__init__"));
    }
}
