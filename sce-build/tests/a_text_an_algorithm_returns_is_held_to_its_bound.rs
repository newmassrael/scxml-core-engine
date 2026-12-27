// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The text an algorithm returns lies within the bound its return states on C11,
//! Go, Kotlin, Python and Swift too, whose types of a text state none
//! (docs/adr/0184, D1): the algorithm answers a longer one as the capacity
//! failure Rust and C++ answer it by, through the channel its lane has for a
//! failure, whether or not it declares `may-fail`. What it builds is held by
//! each append, a text's and, in a `may-fail` algorithm, a byte string's
//! (SCE_FORGE.md §4.12), which computes the byte before it reads the bound.
//!
//! * The generated text: the signature that answers the failure and the check of
//!   a text returned whole, on each of the five.
//! * The answer: C11, Go, Kotlin and Python are compiled and run over every
//!   algorithm at its longest and at one byte more, a character of three bytes
//!   that ends on the bound and one that lies across it among them. The numerical
//!   conformance harness runs Swift beside every other lane, over
//!   `algorithm_text_whole` and `algorithm_text_joined`.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_any_or_skip;
use sce_build::ForgeCompileOptions;

/// An algorithm named `name` of the parameter `param`, whose return is
/// `returns` and whose body is `body`.
fn algorithm(name: &str, param: &str, returns: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:signature>
    {param}
    {returns}
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

const TEXT: &str = r#"<sce:param name="name" type="string[16]"/>"#;
const BYTES: &str = r#"<sce:param name="data" type="bytes[16]"/>"#;

/// The algorithms, each by its name: a text returned whole, one returned whole
/// beside a working list whose every append is proven, a text built in a buffer
/// of a body that declares no `may-fail`, the two byte strings a `may-fail`
/// body builds, of bytes and of a text's, and one whose last byte is a read that
/// can fail.
fn documents() -> [(&'static str, String); 6] {
    [
        (
            "held_whole",
            algorithm(
                "held_whole",
                TEXT,
                r#"<sce:return type="string[8]"/>"#,
                r#"<sce:return expr="name"/>"#,
            ),
        ),
        (
            "held_beside_a_list",
            algorithm(
                "held_beside_a_list",
                TEXT,
                r#"<sce:return type="string[8]"/>"#,
                r#"<sce:var name="seen" type="list&lt;uint8&gt;[1]"/>
    <sce:append target="seen" expr="1"/>
    <sce:return expr="len(seen) === 1 ? name : ''"/>"#,
            ),
        ),
        (
            "held_built",
            algorithm(
                "held_built",
                TEXT,
                r#"<sce:return type="string[8]"/>"#,
                r#"<sce:var name="out" type="string[8]"/>
    <sce:append target="out" expr="'K-'"/>
    <sce:append target="out" expr="name"/>
    <sce:append target="out" expr="8364"/>
    <sce:return expr="out"/>"#,
            ),
        ),
        (
            "held_frame",
            algorithm(
                "held_frame",
                BYTES,
                r#"<sce:return type="bytes[4]" may-fail="true"/>"#,
                r#"<sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="data"/>
    <sce:append target="out" expr="7"/>
    <sce:return expr="out"/>"#,
            ),
        ),
        (
            "held_text_frame",
            algorithm(
                "held_text_frame",
                TEXT,
                r#"<sce:return type="bytes[4]" may-fail="true"/>"#,
                r#"<sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="name"/>
    <sce:return expr="out"/>"#,
            ),
        ),
        (
            "held_read",
            algorithm(
                "held_read",
                BYTES,
                r#"<sce:return type="bytes[4]" may-fail="true"/>"#,
                r#"<sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="data"/>
    <sce:append target="out" expr="data[4]"/>
    <sce:return expr="out"/>"#,
            ),
        ),
    ]
}

/// What an algorithm is handed.
#[derive(Clone, Copy)]
enum Handed {
    Text(&'static str),
    Bytes(&'static [u8]),
}

/// The name in the contract of the failure of one byte more.
const PAST: &str = "capacity-exceeded";

/// The name in the contract of the failure of a read past a byte string's end.
const NO_ELEMENT: &str = "out-of-range";

/// What an algorithm answers: its bytes, or the name of its failure.
type Answered = Result<&'static [u8], &'static str>;

/// Every call: the algorithm, what it is handed, and the bytes it answers, or
/// the name of its failure. The euro sign is three bytes.
const CASES: &[(&str, Handed, Answered)] = &[
    ("held_whole", Handed::Text("12345678"), Ok(b"12345678")),
    ("held_whole", Handed::Text("123456789"), Err(PAST)),
    (
        "held_whole",
        Handed::Text("12345\u{20ac}"),
        Ok("12345\u{20ac}".as_bytes()),
    ),
    ("held_whole", Handed::Text("123456\u{20ac}"), Err(PAST)),
    ("held_whole", Handed::Text(""), Ok(b"")),
    // The proof of the list's append says nothing of the text's bound.
    (
        "held_beside_a_list",
        Handed::Text("12345678"),
        Ok(b"12345678"),
    ),
    ("held_beside_a_list", Handed::Text("123456789"), Err(PAST)),
    (
        "held_built",
        Handed::Text("abc"),
        Ok("K-abc\u{20ac}".as_bytes()),
    ),
    // The code point lies across the bound.
    ("held_built", Handed::Text("abcd"), Err(PAST)),
    // The text lies across it.
    ("held_built", Handed::Text("abcdefg"), Err(PAST)),
    (
        "held_built",
        Handed::Text("\u{20ac}"),
        Ok("K-\u{20ac}\u{20ac}".as_bytes()),
    ),
    ("held_frame", Handed::Bytes(&[1, 2, 3]), Ok(&[1, 2, 3, 7])),
    // The one byte is past the bound, then the byte string is.
    ("held_frame", Handed::Bytes(&[1, 2, 3, 4]), Err(PAST)),
    ("held_frame", Handed::Bytes(&[1, 2, 3, 4, 5]), Err(PAST)),
    (
        "held_text_frame",
        Handed::Text("a\u{20ac}"),
        Ok("a\u{20ac}".as_bytes()),
    ),
    ("held_text_frame", Handed::Text("ab\u{20ac}"), Err(PAST)),
    // The buffer is full at the byte the read finds none for, which is the
    // failure the append reports.
    ("held_read", Handed::Bytes(&[1, 2, 3, 4]), Err(NO_ELEMENT)),
    ("held_read", Handed::Bytes(&[1, 2, 3]), Err(NO_ELEMENT)),
    ("held_read", Handed::Bytes(&[1, 2, 3, 4, 5]), Err(PAST)),
];

/// What a program over [`CASES`] prints, a line for each: the bytes answered in
/// hexadecimal, or the failure's name.
fn expected() -> String {
    CASES
        .iter()
        .map(|(_, _, answered)| match answered {
            Ok(bytes) => bytes.iter().map(|byte| format!("{byte:02x}")).collect(),
            Err(failure) => failure.to_string(),
        })
        .collect::<Vec<String>>()
        .join("\n")
}

/// The one file of `suffix` `language` generates for `document`, named `name`,
/// as `(file, text)`.
fn unit(name: &str, document: &str, language: Language, suffix: &str) -> (String, String) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join(format!("{name}.scxml"));
    std::fs::write(&path, document).expect("write the document");
    let options = ForgeCompileOptions {
        go_module_prefix: Some("probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    let output = sce_build::compile_forge_file(&path, language, &[], &options)
        .unwrap_or_else(|e| panic!("{name} on {}: {}", language.canonical_name(), e.error));
    let mut files: Vec<(String, String)> = output
        .files
        .into_iter()
        .filter(|(file, _)| file.ends_with(suffix))
        .collect();
    assert_eq!(files.len(), 1, "{name}: one unit, got {files:?}");
    files.remove(0)
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Each lane answers the failure of a text past its bound through its channel,
/// though the algorithm declares no `may-fail`, and holds the text returned
/// whole to the bound where it is returned. Turns red where the check is not
/// written (`ReturnChannel::held_text`, and C11's arm of `ReturnChannel::value`,
/// `sce-build/crates/emit/src/forge/generator.rs`), or where the signature of such an
/// algorithm answers the text alone (`algorithm_answers_failure`).
#[test]
fn a_text_returned_whole_is_held_on_each_lane() {
    let [(name, document), ..] = documents();
    for (language, suffix, spelled) in [
        (
            Language::C11,
            ".h",
            [
                "typedefstruct{chartext[8+1];size_tlen;}held_whole_text_t;",
                "held_whole_text_t*SCE_RESTRICTsce_out_){",
                "if(!sce_forge_algorithm_text_assign(sce_out_->text,&sce_out_->len,8u,name)){returnfalse;}returntrue;",
            ],
        ),
        (
            Language::Go,
            ".go",
            [
                "(sceValuestring,sceErrerror){",
                "varsceReturnedstring=scealgorithm.Bounded(&sceFailure,name,8)",
                "ifsceFailure.Failed(){returnsceValue,sceFailure.Err()}",
            ],
        ),
        (
            Language::Kotlin,
            ".kt",
            [
                "):com.sce.forge.runtime.AlgorithmResult<String>{",
                "AlgorithmResult.Ok(com.sce.forge.runtime.SceChecked.bounded(name,8))",
                "AlgorithmResult.Failed(failure.error)",
            ],
        ),
        (
            Language::Python,
            ".py",
            [
                "fromsce_forge_runtimeimportalgorithmassce_algorithm",
                "returnsce_algorithm.bounded(name,8)",
                ")->str:",
            ],
        ),
        (
            Language::Swift,
            ".swift",
            [
                "importSceForgeRuntime",
                ")throws(AlgorithmError)->String{",
                "returntryChecked.bounded(name,capacity:8)",
            ],
        ),
    ] {
        let (_, text) = unit(name, &document, language, suffix);
        let code = compact(&text);
        for held in spelled {
            assert!(
                code.contains(held),
                "{}: no `{held}` in the unit:\n{text}",
                language.canonical_name()
            );
        }
    }
}

/// The failure a Go body records is declared where a statement of it names it,
/// and an author's parameter of that name, which the unit spells `sceFailure_`,
/// is no such statement: Go refuses a variable nothing uses. Turns red where
/// the declaration asks the body for the letters
/// (`std_imports::names_variable`, `sce-build/src/std_imports.rs`).
#[test]
fn an_authors_name_declares_no_failure_that_nothing_records() {
    let go = |name: &str, document: &str| unit(name, document, Language::Go, ".go").1;
    let counted = algorithm(
        "failure_counted",
        r#"<sce:param name="sceFailure" type="uint32"/>"#,
        r#"<sce:return type="uint32"/>"#,
        r#"<sce:return expr="sceFailure"/>"#,
    );
    let text = go("failure_counted", &counted);
    assert!(text.contains("sceFailure_ uint32"), "{text}");
    assert!(!text.contains("var sceFailure "), "{text}");

    let named = algorithm(
        "failure_named",
        r#"<sce:param name="sceFailure" type="string[16]"/>"#,
        r#"<sce:return type="string[8]"/>"#,
        r#"<sce:return expr="sceFailure"/>"#,
    );
    let text = go("failure_named", &named);
    for held in [
        "var sceFailure scealgorithm.Failure",
        "scealgorithm.Bounded(&sceFailure, sceFailure_, 8)",
    ] {
        assert!(text.contains(held), "no `{held}` in the unit:\n{text}");
    }
}

/// A parameter an author named like a local of the generator's own is another
/// name in the C and the C++ function that declares that local. Turns red where
/// the shift gives such a name one underscore more, which is how the generator
/// spells its own (`beside_the_generators`,
/// `sce-build/src/forge/local_spelling.rs`).
#[test]
fn a_parameter_named_like_the_generators_local_is_another_name() {
    let document = algorithm(
        "failure_beside",
        r#"<sce:param name="sce_failure" type="int32"/>
    <sce:param name="sce_out" type="int32"/>"#,
        r#"<sce:return type="int32" may-fail="true"/>"#,
        r#"<sce:return expr="sce_failure / sce_out"/>"#,
    );
    for (language, suffix, own) in [
        (Language::C11, ".h", "int32_t *SCE_RESTRICT sce_out_"),
        (
            Language::Cpp,
            ".h",
            "SCE::Forge::AlgorithmFailure sce_failure_;",
        ),
    ] {
        let (_, text) = unit("failure_beside", &document, language, suffix);
        let lane = language.canonical_name();
        assert!(
            text.contains(own),
            "{lane}: no `{own}` in the unit:\n{text}"
        );
        for parameter in ["int32_t sce_failure__", "int32_t sce_out__"] {
            assert!(
                text.contains(parameter),
                "{lane}: no `{parameter}` in the unit:\n{text}"
            );
        }
        for met in [
            "int32_t sce_failure_,",
            "int32_t sce_out_,",
            "int32_t sce_out_)",
        ] {
            assert!(!text.contains(met), "{lane}: `{met}` in the unit:\n{text}");
        }
    }
}

/// The runtime of `backend` in this tree.
fn forge_runtime(backend: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../backends/{backend}/forge-runtime"))
        .canonicalize()
        .unwrap_or_else(|e| panic!("the forge runtime of {backend}: {e}"))
}

/// What `command` prints, or a failure with what it said.
fn printed(mut command: Command, what: &str) -> String {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// The rest of the first line of `source` that begins with `word`, up to the
/// first of `ends`: a name the generated unit declares.
fn declared<'a>(source: &'a str, word: &str, ends: &[char]) -> &'a str {
    source
        .lines()
        .find_map(|line| line.strip_prefix(word))
        .and_then(|rest| rest.split(ends).next())
        .unwrap_or_else(|| panic!("no `{word}` in the unit:\n{source}"))
        .trim()
}

/// The arguments of the calls of [`CASES`], each spelled by `spelled`, by the
/// name of the algorithm.
fn calls(spelled: impl Fn(&str, Handed) -> String) -> String {
    CASES
        .iter()
        .map(|(name, handed, _)| spelled(name, *handed))
        .collect()
}

/// `bytes` as the elements of a list literal.
fn elements(bytes: &[u8]) -> String {
    let each: Vec<String> = bytes.iter().map(|byte| byte.to_string()).collect();
    each.join(", ")
}

/// C11 writes a text into the storage its caller holds and answers whether it
/// did, whichever way the body made it, and a text that is refused leaves that
/// storage as it was. Turns red where a text returned whole is a pointer its
/// caller reads past the bound, where the proof of a working list's append
/// takes the text's failure for a branch no path reaches, where a text is
/// written before its length is read, and where an append reads the bound of a
/// byte string before it computes the byte.
#[test]
fn the_generated_c11_answers_a_text_past_its_bound_as_a_failure() {
    let Some(cc) = require_any_or_skip(&["cc"], "run algorithms that return held texts") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut includes = String::new();
    for (name, document) in documents() {
        let (file, text) = unit(name, &document, Language::C11, ".h");
        includes.push_str(&format!("#include \"{file}\"\n"));
        std::fs::write(dir.path().join(&file), &text).expect("write the unit");
    }
    // The capacity failure is the only one of an algorithm that declares none,
    // whose `false` therefore names it.
    let past = "SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED";
    let calls = calls(|name, handed| {
        let argument = match handed {
            Handed::Text(text) => format!("\"{text}\""),
            Handed::Bytes(bytes) => format!(
                "(sce_forge_bytes_view_t){{ (const uint8_t[]){{ {} }}, {}u }}",
                elements(bytes),
                bytes.len()
            ),
        };
        match name {
            "held_whole" => format!(
                "    {{\n        held_whole_text_t out = {{ \"was\", 3u }};\n\
                 \x20       const bool ok = held_whole({argument}, &out);\n\
                 \x20       if (!ok && (out.len != 3u || strcmp(out.text, \"was\") != 0)) {{\n\
                 \x20           printf(\"written \");\n        }}\n\
                 \x20       said(ok, out.text, out.len, {past});\n    }}\n"
            ),
            "held_beside_a_list" => format!(
                "    {{\n        static {name}_work_t work;\n        {name}_text_t out;\n\
                 \x20       const bool ok = {name}({argument}, &out, &work);\n\
                 \x20       said(ok, out.text, out.len, {past});\n    }}\n"
            ),
            "held_built" => format!(
                "    {{\n        {name}_text_t out;\n\
                 \x20       const bool ok = {name}({argument}, &out);\n\
                 \x20       said(ok, out.text, out.len, {past});\n    }}\n"
            ),
            _ => format!(
                "    {{\n        {name}_bytes_t out;\n\
                 \x20       sce_forge_algorithm_failure_t why = {{ false, SCE_FORGE_ALGORITHM_OVERFLOW }};\n\
                 \x20       const bool ok = {name}({argument}, &out, &why);\n\
                 \x20       said(ok, out.bytes, out.len, why.error);\n    }}\n"
            ),
        }
    });
    std::fs::write(
        dir.path().join("main.c"),
        format!(
            "#include <stdbool.h>\n#include <stdio.h>\n#include <string.h>\n{includes}\n\
             static void said(bool ok, const void *bytes, size_t len, sce_forge_algorithm_error_t why) {{\n\
             \x20   if (!ok) {{\n\
             \x20       printf(\"%s\\n\", sce_forge_algorithm_error_name(why));\n\
             \x20       return;\n\
             \x20   }}\n\
             \x20   for (size_t k = 0; k < len; ++k) {{\n\
             \x20       printf(\"%02x\", ((const unsigned char *)bytes)[k]);\n\
             \x20   }}\n\
             \x20   printf(\"\\n\");\n\
             }}\n\n\
             int main(void) {{\n{calls}    return 0;\n}}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new(cc);
    compile
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(forge_runtime("c").join("include"))
        .arg("-I")
        .arg(forge_runtime("c").join("../runtime/include"))
        .args(["main.c", "-o", "probe"])
        .current_dir(dir.path());
    printed(compile, "cc");
    let probe = Command::new(dir.path().join("probe"));
    assert_eq!(printed(probe, "the compiled C11"), expected());
}

/// Go hands a text or a byte string back beside an error, and each case answers
/// what every other lane answers. Turns red where an append of a held text is
/// Go's own `append`, which grows past the bound.
#[test]
fn the_generated_go_answers_a_text_past_its_bound_as_a_failure() {
    let Some(go) = require_any_or_skip(&["go"], "run algorithms that return held texts") else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("go.mod"),
        format!(
            "module probe\n\ngo 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            forge_runtime("go").display()
        ),
    )
    .expect("write go.mod");
    let mut imports = String::new();
    let mut named = Vec::new();
    for (name, document) in documents() {
        let (_, text) = unit(name, &document, Language::Go, ".go");
        let package = declared(&text, "package ", &[' ']).to_string();
        let function = declared(&text, "func ", &['(']).to_string();
        let folder = dir.path().join(&package);
        std::fs::create_dir_all(&folder).expect("the package's folder");
        std::fs::write(folder.join(format!("{name}.go")), &text).expect("write the unit");
        imports.push_str(&format!("\t\"probe/{package}\"\n"));
        named.push((name, format!("{package}.{function}")));
    }
    let function = |name: &str| {
        let found = named.iter().find(|(held, _)| *held == name);
        found.expect("a document of the set").1.clone()
    };
    let calls = calls(|name, handed| {
        let argument = match handed {
            Handed::Text(text) => format!("\"{text}\""),
            Handed::Bytes(bytes) => format!("[]byte{{{}}}", elements(bytes)),
        };
        format!("\tsaid({}({argument}))\n", function(name))
    });
    std::fs::write(
        dir.path().join("main.go"),
        format!(
            "package main\n\nimport (\n\t\"fmt\"\n\n{imports})\n\n\
             func said[T string | []byte](value T, err error) {{\n\
             \tif err != nil {{\n\t\tfmt.Println(err)\n\t\treturn\n\t}}\n\
             \tfmt.Printf(\"%x\\n\", []byte(value))\n}}\n\n\
             func main() {{\n{calls}}}\n"
        ),
    )
    .expect("write the program");
    let mut run = Command::new(go);
    run.args(["run", "."])
        .current_dir(dir.path())
        .env("GOFLAGS", "-mod=mod");
    assert_eq!(printed(run, "go run"), expected());
}

/// Python raises the failure where every other lane answers it. Turns red where
/// an append of a held text is the `bytearray`'s own, which grows past the
/// bound.
#[test]
fn the_generated_python_raises_a_text_past_its_bound() {
    let Some(python) = require_any_or_skip(&["python3"], "run algorithms that return held texts")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut imports = String::new();
    for (name, document) in documents() {
        let (file, text) = unit(name, &document, Language::Python, ".py");
        let function = declared(&text, "def ", &['(']);
        let module = file.trim_end_matches(".py");
        imports.push_str(&format!("from {module} import {function} as {name}\n"));
        std::fs::write(dir.path().join(&file), &text).expect("write the unit");
    }
    let calls = calls(|name, handed| {
        let argument = match handed {
            Handed::Text(text) => format!("\"{text}\""),
            Handed::Bytes(bytes) => format!("bytes([{}])", elements(bytes)),
        };
        format!("said({name}, {argument})\n")
    });
    std::fs::write(
        dir.path().join("probe.py"),
        format!(
            "from sce_forge_runtime.algorithm import AlgorithmFailure\n{imports}\n\
             def said(call, argument):\n\
             \x20   try:\n\
             \x20       value = call(argument)\n\
             \x20   except AlgorithmFailure as failure:\n\
             \x20       print(failure.error.contract_name)\n\
             \x20       return\n\
             \x20   print((value.encode(\"utf-8\") if isinstance(value, str) else bytes(value)).hex())\n\n\
             {calls}"
        ),
    )
    .expect("write the program");
    let mut run = Command::new(python);
    run.arg("probe.py")
        .current_dir(dir.path())
        .env("PYTHONPATH", forge_runtime("python"));
    assert_eq!(printed(run, "python3"), expected());
}

/// Kotlin answers a result. Turns red where an append of a held text is the
/// buffer's own, which grows past the bound.
#[test]
fn the_generated_kotlin_answers_a_text_past_its_bound_as_a_failure() {
    let what = "run algorithms that return held texts";
    let (Some(kotlinc), Some(java)) = (
        require_any_or_skip(&["kotlinc"], what),
        require_any_or_skip(&["java"], what),
    ) else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch directory");
    let mut imports = String::new();
    let mut sources = Vec::new();
    for (name, document) in documents() {
        let (_, text) = unit(name, &document, Language::Kotlin, ".kt");
        let package = declared(&text, "package ", &[' ']);
        let function = declared(&text, "fun ", &['(']);
        imports.push_str(&format!("import {package}.{function} as {name}\n"));
        let path = dir.path().join(format!("{name}.kt"));
        std::fs::write(&path, &text).expect("write the unit");
        sources.push(path);
    }
    let calls = calls(|name, handed| match handed {
        Handed::Text(text) => format!("    said({name}(\"{text}\"))\n"),
        Handed::Bytes(bytes) => format!("    said({name}(byteArrayOf({})))\n", elements(bytes)),
    });
    let program = dir.path().join("Main.kt");
    std::fs::write(
        &program,
        format!(
            "import com.sce.forge.runtime.AlgorithmResult\n{imports}\n\
             fun said(result: AlgorithmResult<Any>) {{\n\
             \x20   val bytes = when (result) {{\n\
             \x20       is AlgorithmResult.Failed -> return println(result.error.contractName)\n\
             \x20       is AlgorithmResult.Ok -> when (val value = result.value) {{\n\
             \x20           is String -> value.encodeToByteArray()\n\
             \x20           else -> value as ByteArray\n\
             \x20       }}\n\
             \x20   }}\n\
             \x20   println(bytes.joinToString(\"\") {{ \"%02x\".format(it) }})\n\
             }}\n\n\
             fun main() {{\n{calls}}}\n"
        ),
    )
    .expect("write the program");
    sources.push(program);
    sources.extend(common::kotlin::forge_runtime_sources());
    let jar = dir.path().join("probe.jar");
    let mut compile = common::kotlin::kotlinc(kotlinc);
    compile
        .arg("-include-runtime")
        .arg("-d")
        .arg(&jar)
        .args(&sources);
    printed(compile, "kotlinc");
    let mut run = Command::new(java);
    run.arg("-cp").arg(&jar).arg("MainKt");
    assert_eq!(printed(run, "the compiled Kotlin"), expected());
}
