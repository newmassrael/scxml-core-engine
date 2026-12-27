// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which standard-library units a piece of generated source reaches for.
//!
//! A Go file that names a package without importing it does not compile, and a
//! file that imports one it never names does not compile either. A C++ file that
//! names `std::string` without `<string>` compiles on the machine whose other
//! headers happen to pull it in and nowhere else. So the import block cannot be
//! written from the document's kind alone: whether `math`, `strconv` or
//! `<string>` is needed is a fact about the TEXT the expression emitters
//! produced, which is where `round(x)` (`math.Round`) and a string joined to an
//! integer (`strconv.FormatInt`, `std::to_string`) put it.
//!
//! Each template used to decide that for itself with `'math.' in body`, three
//! templates, three copies, and a test that fired on the text inside a string
//! literal as readily as on a call. Here it is decided once, from the program
//! text and not from characters that happen to spell it: a quoted string, a raw
//! string, a character literal and a comment are skipped, and a name counts only
//! where the language qualifies it (`pkg.` in Go, `std::` in C++) and it is not
//! itself the member of something else.
//!
//! The sets are tables, not patterns. A unit joins one by being added to
//! [`GO_PACKAGES`] or [`CPP_HEADERS`]; every template that asks reads the same
//! answer, through the one door that renders a template
//! (`lang_ctx::LangCtx::render`).

/// The Go standard packages generated expression code reaches for, in the order
/// a Go import block lists them.
pub(crate) const GO_PACKAGES: &[&str] = &["math", "strconv"];

/// The name a Go forge file binds the forge runtime's `algorithm` package to:
/// `scealgorithm.Failure` for a checked operation, `scealgorithm.Choose` for a
/// conditional whose value is not a plain number or `bool` (an enum). It is not
/// a standard package, so it is not in [`GO_PACKAGES`] — it is imported under
/// this alias, from [`GO_FORGE_RUNTIME_PATH`].
pub(crate) const GO_FORGE_RUNTIME_ALIAS: &str = "scealgorithm";

/// The import path of the package [`GO_FORGE_RUNTIME_ALIAS`] names. A file that
/// already holds it needs nothing more said.
pub(crate) const GO_FORGE_RUNTIME_PATH: &str = "github.com/newmassrael/sce-forge-runtime/algorithm";

/// The import path of the Go forge runtime's `optional` package, `optional.Of[T]`
/// (docs/adr/0055, section 5), bound by its own name. A machine lists it among
/// its imports where it holds an optional value, and keeps it where its text
/// names the package ([`go_imports_named_in`]).
pub const GO_FORGE_OPTIONAL_PATH: &str = "github.com/newmassrael/sce-forge-runtime/optional";

/// The import path of the Go forge runtime's `codec` package, bound by its own
/// name: a codec's file always imports it, and a procedure, a validator or an
/// algorithm imports it where its text names it, as where it makes or reads
/// the bounded value a codec printed from its plan holds a byte string or a
/// text in (`codec.MakeBytes`, docs/adr/0081 step 4).
pub(crate) const GO_FORGE_CODEC_PATH: &str = "github.com/newmassrael/sce-forge-runtime/codec";

/// The name the Go forge runtime's `codec` package is bound by, its own.
pub(crate) const GO_FORGE_CODEC_NAME: &str = "codec";

/// The import path of the test profile's Go runtime
/// (`backends/go/runtime/testprofile/`, docs/SCE_TEST_PROFILE.md §12.2): what a
/// template's unit counts a text's characters through and what a test
/// component's machine reaches its run through. One path for both, so the two
/// cannot import two copies of the runtime.
pub const GO_TEST_RUNTIME_PATH: &str = "github.com/newmassrael/sce-go-runtime/testprofile";

/// The module of the test profile's Python runtime
/// (`backends/python/runtime/sce_runtime/testprofile/`, docs/SCE_TEST_PROFILE.md
/// §12.2): what a template's unit counts a text's characters through and what a
/// test component's machine reaches its run through. One path for both, as Go's
/// [`GO_TEST_RUNTIME_PATH`] is.
pub const PYTHON_TEST_RUNTIME_PATH: &str = "sce_runtime.testprofile";

/// The module of the test profile's Swift runtime, the library `SceTestProfile`
/// of the runtime package (`backends/swift/runtime/Sources/SceTestProfile/`,
/// docs/SCE_TEST_PROFILE.md §12.2): what a template's unit counts a text's
/// characters through and what a test component's machine reaches its run
/// through. One name for both, as Go's [`GO_TEST_RUNTIME_PATH`] is.
pub const SWIFT_TEST_RUNTIME_MODULE: &str = "SceTestProfile";

/// The C++ standard names generated expression code reaches for that are not
/// already decided from the model, each with the header that declares it, in
/// the order an include block lists them. `std::vector`, `std::array` and the
/// runtime's `SCE::Forge::Span` stay with the templates that know their element
/// types; this table is for what only the text can say.
const CPP_NAMES: &[(&str, &str)] = &[
    ("string", "string"),
    ("to_string", "string"),
    ("string_view", "string_view"),
];

/// The headers of [`CPP_NAMES`], without repeats, in listing order.
pub const CPP_HEADERS: &[&str] = &["string", "string_view"];

/// The Go packages in [`GO_PACKAGES`] that `source` uses, in that order.
pub fn go_used_in(source: &str) -> Vec<&'static str> {
    let mut found = [false; GO_PACKAGES.len()];
    scan(source, |names| {
        if let Name::Qualified {
            head,
            after_dot: false,
        } = names
        {
            if let Some(index) = GO_PACKAGES.iter().position(|p| *p == head) {
                found[index] = true;
            }
        }
    });
    GO_PACKAGES
        .iter()
        .zip(found)
        .filter_map(|(package, used)| used.then_some(*package))
        .collect()
}

/// Whether `source` calls into the forge runtime package, by the alias
/// [`GO_FORGE_RUNTIME_ALIAS`]. Read from the program text the way
/// [`go_used_in`] reads a standard package, so a body that needs the runtime
/// for a reason only its expression emitters know (an enum-valued conditional
/// lowers to `Choose`, a checked operation to `Failure`) is not left without the
/// import by a flag that said otherwise.
pub fn go_uses_forge_runtime(source: &str) -> bool {
    go_names_package(source, GO_FORGE_RUNTIME_ALIAS)
}

/// The name the Go forge runtime's `optional` package is bound by, its own:
/// `optional.Of[T]`, `optional.None[T]()` (docs/adr/0055).
pub const GO_FORGE_OPTIONAL_NAME: &str = "optional";

/// Whether `source` names the Go forge runtime's `optional` package
/// ([`GO_FORGE_OPTIONAL_PATH`]), read from the program text as
/// [`go_uses_forge_runtime`] reads the runtime's: a body reaches for it where it
/// holds a value that may be absent, which only its expression emitters know.
pub fn go_uses_optional(source: &str) -> bool {
    go_names_package(source, GO_FORGE_OPTIONAL_NAME)
}

/// Whether `source` names the Go forge runtime's `codec` package
/// ([`GO_FORGE_CODEC_PATH`]), read from the program text as
/// [`go_uses_optional`] reads the `optional` package's: a body reaches for it
/// where it makes or reads a printed codec's bounded value, which only the
/// readers of the codec know.
pub fn go_uses_codec(source: &str) -> bool {
    go_names_package(source, GO_FORGE_CODEC_NAME)
}

/// Whether `source` qualifies a name with `binding.`, where `binding` is not
/// itself the member of something else: a use of the package bound so.
fn go_names_package(source: &str, binding: &str) -> bool {
    let mut used = false;
    scan(source, |names| {
        if let Name::Qualified {
            head,
            after_dot: false,
        } = names
        {
            if head == binding {
                used = true;
            }
        }
    });
    used
}

/// The Go packages in [`GO_PACKAGES`] that `source` uses and does not import:
/// the quoted path of an import is what says a file already has one.
pub fn go_unimported_in(source: &str) -> Vec<&'static str> {
    go_used_in(source)
        .into_iter()
        .filter(|package| !source.contains(&format!("\"{package}\"")))
        .collect()
}

/// The lines of `imports` — Go import specs, `\talias "path"` or `\t"path"` —
/// whose package `source` names, in their order: the rest are imported and
/// never used, which Go refuses.
///
/// An import a document's lowering declared can lose its last use after the
/// lowering ran: the Go templates emit nothing after an element that always
/// ends its block, so a call written only there is not in the text. A spec
/// this cannot read, and a blank or dot import, which binds no name, are kept.
pub fn go_imports_named_in(source: &str, imports: &[String]) -> Vec<String> {
    let mut named: Vec<&str> = Vec::new();
    scan(source, |name| {
        if let Name::Qualified {
            head,
            after_dot: false,
        } = name
        {
            named.push(head);
        }
    });
    imports
        .iter()
        .filter(|spec| match go_import_binding(spec) {
            Some(binding) => binding == "_" || binding == "." || named.contains(&binding),
            None => true,
        })
        .cloned()
        .collect()
}

/// The name a Go import spec binds: its alias, or else the last element of its
/// path. `None` for text that is not one spec.
fn go_import_binding(spec: &str) -> Option<&str> {
    let spec = spec.trim();
    let (alias, path) = match spec.split_once(char::is_whitespace) {
        Some((alias, path)) => (Some(alias), path.trim()),
        None => (None, spec),
    };
    let path = path.strip_prefix('"')?.strip_suffix('"')?;
    Some(alias.unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path)))
}

/// The C++ headers in [`CPP_HEADERS`] that `source` needs, in that order.
pub fn cpp_used_in(source: &str) -> Vec<&'static str> {
    let mut found = [false; CPP_HEADERS.len()];
    scan(source, |names| {
        if let Name::Std { member } = names {
            if let Some((_, header)) = CPP_NAMES.iter().find(|(name, _)| *name == member) {
                if let Some(index) = CPP_HEADERS.iter().position(|h| h == header) {
                    found[index] = true;
                }
            }
        }
    });
    CPP_HEADERS
        .iter()
        .zip(found)
        .filter_map(|(header, used)| used.then_some(*header))
        .collect()
}

/// The forge runtime's integer header, which declares the checked operations
/// of a `may-fail` body (SCE_FORGE.md §3.4.1), the wrapping, saturating and
/// lattice (`max`, `min`) operations any body may name (§3.4.2,
/// docs/adr/0063), the failure type
/// they share, and, in C11, a real made an integer (`round`, `floor`), which
/// calls nothing from `<math.h>` (docs/adr/0110, D1). This is the C++ spelling,
/// `<sce/forge/algorithm.h>`.
pub(crate) const FORGE_ALGORITHM_HEADER: &str = "sce/forge/algorithm.h";

/// The C11 forge runtime's integer header, the C11 spelling of
/// [`FORGE_ALGORITHM_HEADER`]: `"sce/c/forge/algorithm.h"`, under a prefix of
/// its own so that a C++ unit includes it beside the C++ runtime's.
pub(crate) const C11_FORGE_ALGORITHM_HEADER: &str = "sce/c/forge/algorithm.h";

/// The members of `SCE::Forge` that [`FORGE_ALGORITHM_HEADER`] declares, by
/// which a C++ text names it.
const CPP_FORGE_ALGORITHM_NAMES: &[&str] = &[
    "Checked",
    "Proven",
    "Wrapping",
    "Saturating",
    "Lattice",
    "AlgorithmResult",
    "AlgorithmFailure",
    "AlgorithmError",
];

/// The prefixes of the C11 names [`C11_FORGE_ALGORITHM_HEADER`] declares, by which
/// a C text names it.
const C_FORGE_ALGORITHM_PREFIXES: &[&str] = &[
    "sce_forge_checked_",
    "sce_forge_wrapping_",
    "sce_forge_saturating_",
    "sce_forge_lattice_",
    "sce_forge_algorithm_",
    "sce_forge_real_",
];

/// Whether a C++ `source` names a member of `SCE::Forge` that the forge
/// runtime's integer header declares ([`FORGE_ALGORITHM_HEADER`]): a body that
/// wraps or saturates names it without declaring `may-fail`, so the include is
/// a fact about the text, as a standard header is.
pub fn cpp_uses_forge_algorithm(source: &str) -> bool {
    let mut used = false;
    scan(source, |name| {
        if let Name::Path { path, .. } = name {
            let member = path
                .strip_prefix("SCE::Forge::")
                .map(|rest| rest.split("::").next().unwrap_or(rest));
            if member.is_some_and(|m| CPP_FORGE_ALGORITHM_NAMES.contains(&m)) {
                used = true;
            }
        }
    });
    used
}

/// Whether a C11 `source` names a function or type the forge runtime's integer
/// header declares ([`C11_FORGE_ALGORITHM_HEADER`]), read as
/// [`cpp_uses_forge_algorithm`] reads a C++ one.
pub fn c_uses_forge_algorithm(source: &str) -> bool {
    let mut used = false;
    scan(source, |name| {
        if let Name::Path { path, .. } = name {
            if C_FORGE_ALGORITHM_PREFIXES
                .iter()
                .any(|p| path.starts_with(p))
            {
                used = true;
            }
        }
    });
    used
}

/// Whether `source` names the variable `name`: as a whole identifier that no
/// other qualifies and that is no member of a value, in code and in neither a
/// literal nor a comment. A name of the generator's own is asked for so, since
/// an author's may begin with it (`sceFailure` is spelled `sceFailure_`,
/// [`crate::forge::local_spelling`]) and a text may hold it.
pub fn names_variable(source: &str, name: &str) -> bool {
    let mut named = false;
    scan(source, |found| {
        if let Name::Path {
            path,
            after_dot: false,
        } = found
        {
            named |= path == name;
        }
    });
    named
}

/// What the scan reports: a name followed by `.` (a candidate Go package), the
/// member of a `std::` qualification (a C++ name), and every identifier with
/// the `::` qualification it is written under.
enum Name<'a> {
    /// An identifier immediately followed by `.`. `after_dot` says whether a
    /// `.` came just before it, which makes it a member and not a package.
    Qualified { head: &'a str, after_dot: bool },
    /// The identifier after `std::`.
    Std { member: &'a str },
    /// An identifier and the identifiers it is qualified by, as written:
    /// `SCE::Forge::Wrapping` at `Wrapping`, `sce_forge_wrapping_sub_u32` for a
    /// name written alone. `after_dot` says whether a `.` came just before it,
    /// which makes it a member.
    Path { path: &'a str, after_dot: bool },
}

/// Walk `source` once, calling `report` for each name of interest, with string
/// and character literals, raw strings and comments skipped.
fn scan<'a>(source: &'a str, mut report: impl FnMut(Name<'a>)) {
    let bytes = source.as_bytes();
    let mut i = 0;
    // Whether the previous significant token was a `.`.
    let mut after_dot = false;
    // Whether the previous significant tokens were `std` `::`.
    let mut after_std = false;
    let mut last_ident: Option<&str> = None;
    let mut colons = 0;
    // Where the `::` chain the current identifier belongs to began.
    let mut path_start = 0;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b'"' | b'\'' => {
                i = skip_quoted(bytes, i, c);
                after_dot = false;
                after_std = false;
                last_ident = None;
                colons = 0;
            }
            b'`' => {
                i = skip_raw(bytes, i);
                after_dot = false;
                after_std = false;
                last_ident = None;
                colons = 0;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
            }
            b'.' => {
                after_dot = true;
                after_std = false;
                last_ident = None;
                colons = 0;
                i += 1;
            }
            b':' => {
                colons += 1;
                if colons == 2 && last_ident == Some("std") {
                    after_std = true;
                }
                i += 1;
            }
            c if is_ident_start(c) => {
                let start = i;
                while i < bytes.len() && is_ident_continue(bytes[i]) {
                    i += 1;
                }
                let name = &source[start..i];
                if !(colons == 2 && last_ident.is_some()) {
                    path_start = start;
                }
                report(Name::Path {
                    path: &source[path_start..i],
                    after_dot,
                });
                if after_std {
                    report(Name::Std { member: name });
                }
                if bytes.get(i) == Some(&b'.') {
                    report(Name::Qualified {
                        head: name,
                        after_dot,
                    });
                }
                after_dot = false;
                after_std = false;
                last_ident = Some(name);
                colons = 0;
            }
            c if c.is_ascii_whitespace() => i += 1,
            _ => {
                after_dot = false;
                after_std = false;
                last_ident = None;
                colons = 0;
                i += 1;
            }
        }
    }
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

fn is_ident_continue(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// The index just past a quoted literal that opens at `open`, honouring `\`.
fn skip_quoted(bytes: &[u8], open: usize, quote: u8) -> usize {
    let mut i = open + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            c if c == quote => return i + 1,
            b'\n' => return i,
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The index just past a raw (backtick) string that opens at `open`.
fn skip_raw(bytes: &[u8], open: usize) -> usize {
    let mut i = open + 1;
    while i < bytes.len() && bytes[i] != b'`' {
        i += 1;
    }
    (i + 1).min(bytes.len())
}

#[cfg(test)]
mod tests {
    use super::{
        c_uses_forge_algorithm, cpp_used_in, cpp_uses_forge_algorithm, go_imports_named_in,
        go_unimported_in, go_used_in, go_uses_forge_runtime, names_variable,
    };

    /// The failure a body records is named by the statement that hands it to the
    /// runtime, and by nothing that only begins with its letters, holds them as
    /// a member or writes them in a literal or a comment.
    #[test]
    fn a_variable_is_named_by_its_whole_name_in_code_alone() {
        for named in [
            "sceReturned := scealgorithm.Bounded(&sceFailure, name, 8)",
            "if sceFailure.Failed() {",
        ] {
            assert!(names_variable(named, "sceFailure"), "{named}");
        }
        assert!(names_variable(
            "SCE::Forge::Checked::appendText(sce_failure_, out, name);",
            "sce_failure_"
        ));
        for apart in [
            "return sceFailure_ + 1",
            "return row.sceFailure",
            "return \"sceFailure\" // sceFailure",
            "return probe::sceFailure",
            "",
        ] {
            assert!(!names_variable(apart, "sceFailure"), "{apart}");
        }
    }

    /// An import is kept when the text calls into its package under the name
    /// the import binds — its alias, or the last element of its path — and
    /// left out when the only mention is a literal, a comment, the import
    /// block itself or the member of something else.
    #[test]
    fn a_go_import_the_text_never_names_is_left_out() {
        let imports: Vec<String> = [
            "\tledger_alg \"example.com/m/ledger\"",
            "\t\"example.com/m/codec\"",
            "\t_ \"example.com/m/side\"",
            "\tunused_alg \"example.com/m/unused\"",
        ]
        .iter()
        .map(|spec| spec.to_string())
        .collect();
        let source = "import (\n\
                      \tledger_alg \"example.com/m/ledger\"\n\
                      \tunused_alg \"example.com/m/unused\"\n\
                      )\n\
                      func f() int {\n\
                      \tvar c codec.Codec\n\
                      \t_ = c\n\
                      \t_ = \"unused_alg.Call\" // unused_alg.Call\n\
                      \t_ = p.unused_alg.Call\n\
                      \treturn ledger_alg.Amount(1)\n\
                      }\n";
        assert_eq!(go_imports_named_in(source, &imports), imports[..3].to_vec());
        assert_eq!(go_imports_named_in("", &imports), imports[2..3].to_vec());
    }

    #[test]
    fn a_go_call_into_the_forge_runtime_is_a_use() {
        assert!(go_uses_forge_runtime(
            "out := p{A: scealgorithm.Choose(c, a, b)}"
        ));
        assert!(go_uses_forge_runtime("var sceFailure scealgorithm.Failure"));
    }

    #[test]
    fn the_forge_runtime_named_in_a_literal_or_as_a_member_is_not_a_use() {
        assert!(!go_uses_forge_runtime(r#"return "scealgorithm.Choose""#));
        assert!(!go_uses_forge_runtime("// scealgorithm.Failure\nreturn 1"));
        assert!(!go_uses_forge_runtime("return cfg.scealgorithm.Choose(1)"));
        assert!(!go_uses_forge_runtime("return scealgorithm_.Choose(1)"));
        assert!(!go_uses_forge_runtime(""));
    }

    /// The render door reads both import facts off the same text, so a Go
    /// template whose text holds an author's expression lists both, and one
    /// that lists either lists the other. Each kind that left one out built
    /// until a document of that kind held an enum-valued conditional or a
    /// `floor`: `algorithm` (2026-10-07), then `transform` and `validator`
    /// (2026-10-21).
    #[test]
    fn a_go_forge_template_reads_its_packages_and_the_runtime_alike() {
        // The kinds whose text holds an expression an author wrote.
        const EXPRESSION_KINDS: &[&str] = &[
            "algorithm",
            "condition",
            "observer",
            "procedure",
            "transform",
            "validator",
        ];
        let dir =
            std::path::Path::new(crate::PACKAGE_DIR).join("../tools/codegen/templates/forge/go");
        let mut reading = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("read the Go forge templates") {
            let path = entry.expect("read a directory entry").path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let Some(kind) = name.strip_suffix(".go.jinja2") else {
                continue;
            };
            let text = std::fs::read_to_string(&path).expect("read a template");
            let packages = text.contains("{% for pkg in std_imports %}");
            let runtime = text.contains("{% if uses_scealgorithm %}")
                && text.contains(super::GO_FORGE_RUNTIME_PATH);
            if !(packages || runtime || EXPRESSION_KINDS.contains(&kind)) {
                continue;
            }
            assert!(
                packages && runtime,
                "{name} lists {} of what the render door reads off its text: a body of its \
                 kind that names a standard package or `{}` is refused at generation",
                if packages {
                    "`std_imports` and not `uses_scealgorithm`"
                } else if runtime {
                    "`uses_scealgorithm` and not `std_imports`"
                } else {
                    "neither"
                },
                super::GO_FORGE_RUNTIME_ALIAS
            );
            reading.push(kind.to_string());
        }
        for kind in EXPRESSION_KINDS {
            assert!(
                reading.iter().any(|read| read == kind),
                "read {reading:?}, which does not hold the {kind} template"
            );
        }
    }

    #[test]
    fn a_go_package_a_file_already_imports_is_not_missing() {
        let imported = "import (\n\t\"strconv\"\n)\nvar s = strconv.Itoa(1) + math.Pi";
        assert_eq!(go_unimported_in(imported), ["math"]);
        assert!(go_unimported_in("import \"math\"\nvar x = math.Pi").is_empty());
        assert_eq!(go_unimported_in("var s = strconv.Itoa(1)"), ["strconv"]);
    }

    #[test]
    fn a_go_call_names_its_package() {
        assert_eq!(go_used_in("return math.Floor(x)"), ["math"]);
        assert_eq!(
            go_used_in("a := strconv.FormatInt(int64(n), 10) + math.Sqrt(2)"),
            ["math", "strconv"]
        );
    }

    #[test]
    fn a_go_package_name_inside_a_literal_is_not_a_use() {
        assert!(go_used_in(r#"return "math.Floor and strconv.Itoa""#).is_empty());
        assert!(go_used_in("return `strconv.Itoa`").is_empty());
        assert!(go_used_in(r#"return "an \" then math.Pi""#).is_empty());
        assert!(go_used_in("// math.Floor is only a comment\nreturn 1").is_empty());
        assert!(go_used_in("/* strconv.Itoa */ return 1").is_empty());
    }

    #[test]
    fn a_go_member_of_something_else_is_not_a_package() {
        assert!(go_used_in("return cfg.math.Pi").is_empty());
        assert!(go_used_in("return m.strconv.Itoa(1)").is_empty());
    }

    #[test]
    fn a_go_name_that_only_starts_like_a_package_is_not_one() {
        assert!(go_used_in("return mathx.Floor(1) + mystrconv.Itoa(2)").is_empty());
    }

    #[test]
    fn go_nothing_used_is_an_empty_list() {
        assert!(go_used_in("return n + 1").is_empty());
        assert!(go_used_in("").is_empty());
    }

    #[test]
    fn a_cpp_std_name_needs_its_header() {
        assert_eq!(
            cpp_used_in("return std::string(\"E\") + std::to_string(n);"),
            ["string"]
        );
        assert_eq!(cpp_used_in("std::to_string(n)"), ["string"]);
        assert_eq!(cpp_used_in("std::string s;"), ["string"]);
        assert_eq!(cpp_used_in("std::string_view tag"), ["string_view"]);
        assert_eq!(
            cpp_used_in("std::string f(std::string_view tag);"),
            ["string", "string_view"]
        );
    }

    #[test]
    fn a_cpp_std_name_inside_a_literal_or_comment_is_not_a_use() {
        assert!(cpp_used_in("const char* s = \"std::string is text here\";").is_empty());
        assert!(cpp_used_in("// std::to_string in a comment\nint x;").is_empty());
        assert!(cpp_used_in("/* std::string */ int x;").is_empty());
        assert!(cpp_used_in("char c = '\\'';").is_empty());
    }

    #[test]
    fn a_cpp_name_in_another_namespace_is_not_std() {
        assert!(cpp_used_in("return my::string(x) + other::to_string(y);").is_empty());
        assert!(cpp_used_in("return stdx::string(x);").is_empty());
    }

    #[test]
    fn a_cpp_std_name_outside_the_table_is_left_to_its_template() {
        // `std::vector` and `SCE::Forge::Span` are included by the templates that
        // know their element types; this table is for what only text can say.
        assert!(cpp_used_in("std::vector<uint8_t> v;").is_empty());
    }

    #[test]
    fn cpp_nothing_used_is_an_empty_list() {
        assert!(cpp_used_in("return n + 1;").is_empty());
        assert!(cpp_used_in("").is_empty());
    }

    /// A body that wraps or saturates names the forge runtime's integer header
    /// without declaring `may-fail` (docs/adr/0063), so the include is read off
    /// the text: a C++ `SCE::Forge` member it declares, a C11 name it declares.
    #[test]
    fn a_forge_integer_operation_names_the_runtime_header() {
        assert!(cpp_uses_forge_algorithm(
            "return SCE::Forge::Wrapping::sub<std::uint32_t>(now, last);"
        ));
        assert!(cpp_uses_forge_algorithm(
            "SCE::Forge::AlgorithmResult<int> f();"
        ));
        assert!(c_uses_forge_algorithm(
            "return sce_forge_saturating_sub_u32(p, e);"
        ));
        assert!(c_uses_forge_algorithm("sce_forge_algorithm_failure_t f;"));
        // A real made an integer (docs/adr/0110, D1): no `<math.h>`, the header.
        assert!(c_uses_forge_algorithm("return sce_forge_real_round(x);"));
        // `max` and `min` (SCE_FORGE.md §3.4.2) are the header's `Lattice`
        // family, so a body that names no other operation still includes it.
        assert!(cpp_uses_forge_algorithm(
            "return SCE::Forge::Lattice::max<std::uint32_t>(a, 1);"
        ));
        // An append proven to find room is the header's `Proven` family, which a
        // body that declares no `may-fail` names with no other of its members.
        assert!(cpp_uses_forge_algorithm(
            "SCE::Forge::Proven::append(out, code);"
        ));
        assert!(c_uses_forge_algorithm(
            "return sce_forge_lattice_min_i8(x, y);"
        ));
    }

    #[test]
    fn a_forge_name_another_header_declares_or_a_comment_is_not_a_use() {
        assert!(!cpp_uses_forge_algorithm("SCE::Forge::Span<const int> s;"));
        assert!(!cpp_uses_forge_algorithm(
            "// SCE::Forge::Wrapping::sub\nint x;"
        ));
        assert!(!cpp_uses_forge_algorithm(
            "Other::Forge::Wrapping::sub(a, b);"
        ));
        assert!(!cpp_uses_forge_algorithm(
            "const char* s = \"SCE::Forge::Checked\";"
        ));
        assert!(!c_uses_forge_algorithm("sce_forge_bytes_view_t v;"));
        assert!(!c_uses_forge_algorithm(
            "/* sce_forge_wrapping_add_u8 */ int x;"
        ));
    }
}
