// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Swift generator calls a function of the standard library by its module,
//! `Swift.<name>`, wherever it writes one (docs/adr/0213, "Amendment, 2026-12-09:
//! a function of the Swift standard library (step 8e)").
//!
//! In Swift a member of a type, or a local, hides a function of the same name the
//! module scope declares: inside a class with a property `print`, `print("x")`
//! calls the property, and the compiler refuses it. The author names those members
//! and locals: a published variable of a `sce-static` machine is read through a
//! property of its own spelling, a variant of a union is a case of the enum and an
//! input of a validator is a parameter of `validate`. A machine whose variable is
//! called `print` and which logs, a validator whose input is called `abs` and
//! keeps its rate of change, and a union with a variant `preconditionFailure` did
//! not compile, and every document was accepted.
//!
//! The function's own module names it apart from any name a document gives, so
//! nothing is refused and nothing is renamed: the generator writes the module
//! before the name, as the expression lowering already wrote `Swift.min` and
//! `Swift.max`. The functions are the ones the Swift module declares at its
//! scope, which the language fixes ([`SWIFT_MODULE_FUNCTIONS`]); the code that
//! writes Swift is read whole, so a template that comes to call one more of them
//! bare fails here by its file and line.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use sce_build::generator::Language;
use sce_build::{
    compile_forge_from_string, compile_scxml_lang_typed, find_template_dir_for, DocumentLabel,
};

/// The functions the Swift module declares at its scope that a program can call:
/// what an unqualified call of one of these names means is decided by whatever
/// else the scope holds by the name.
const SWIFT_MODULE_FUNCTIONS: &[&str] = &[
    "abs",
    "assert",
    "assertionFailure",
    "debugPrint",
    "dump",
    "fatalError",
    "getVaList",
    "isKnownUniquelyReferenced",
    "max",
    "min",
    "numericCast",
    "precondition",
    "preconditionFailure",
    "print",
    "readLine",
    "repeatElement",
    "sequence",
    "stride",
    "swap",
    "transcode",
    "type",
    "unsafeBitCast",
    "unsafeDowncast",
    "withExtendedLifetime",
    "withUnsafeBytes",
    "withUnsafeMutableBytes",
    "withUnsafeMutablePointer",
    "withUnsafePointer",
    "withUnsafeTemporaryAllocation",
    "withVaList",
    "withoutActuallyEscaping",
    "zip",
];

/// Of [`SWIFT_MODULE_FUNCTIONS`], the ones no other language the generator
/// writes has a function of: a call of one of them in a source that writes
/// several languages is Swift's.
const SWIFT_ONLY_FUNCTIONS: &[&str] = &[
    "assertionFailure",
    "debugPrint",
    "fatalError",
    "getVaList",
    "isKnownUniquelyReferenced",
    "numericCast",
    "precondition",
    "preconditionFailure",
    "readLine",
    "repeatElement",
    "unsafeBitCast",
    "unsafeDowncast",
    "withExtendedLifetime",
    "withUnsafeBytes",
    "withUnsafeMutableBytes",
    "withUnsafeMutablePointer",
    "withUnsafePointer",
    "withUnsafeTemporaryAllocation",
    "withVaList",
    "withoutActuallyEscaping",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A call of one of `names` that no module, type or value qualifies: the name is
/// not read after `.` or `:`, nor as part of a longer name, nor where a Rust
/// function of that name is declared.
fn bare_call(names: &[&str]) -> Regex {
    Regex::new(&format!(r"(^|[^.:A-Za-z0-9_])({})\(", names.join("|")))
        .expect("the pattern is a regular expression")
}

/// Every file under `dir`, depth first.
fn files_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("a directory entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// `text` with each template comment, expression and statement blanked, so what is
/// left is the Swift the template writes as it stands.
fn without_template_tags(text: &str) -> String {
    let tags = Regex::new(r"(?s)\{#.*?#\}|\{\{.*?\}\}|\{%.*?%\}").expect("a regular expression");
    tags.replace_all(text, |found: &regex::Captures<'_>| {
        found[0]
            .chars()
            .map(|c| if c == '\n' { '\n' } else { ' ' })
            .collect::<String>()
    })
    .into_owned()
}

/// The lines of `text` that call one of the functions `call` matches bare, each
/// as `path:line: text`. A line that is a comment calls nothing, and a name a
/// Swift `func` or a Rust `fn` declares there is no call.
fn bare_calls_in(path: &Path, text: &str, call: &Regex) -> Vec<String> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .filter(|(_, line)| {
            call.captures_iter(line).any(|found| {
                let named = found.get(2).expect("the pattern names the function");
                let before = line[..named.start()].trim_end();
                !(before.ends_with("func") || before.ends_with("fn"))
            })
        })
        .map(|(at, line)| format!("{}:{}: {}", path.display(), at + 1, line.trim()))
        .collect()
}

#[test]
fn no_swift_template_calls_a_function_of_the_standard_library_bare() {
    let mut templates = Vec::new();
    files_under(&repo_root().join("tools/codegen/templates"), &mut templates);
    let swift: Vec<PathBuf> = templates
        .into_iter()
        .filter(|path| {
            path.to_string_lossy()
                .to_ascii_lowercase()
                .contains("swift")
                && path
                    .extension()
                    .is_some_and(|extension| extension == "jinja2")
        })
        .collect();
    assert!(
        swift.len() > 20,
        "the Swift templates are found where the generator reads them: {swift:?}"
    );
    let call = bare_call(SWIFT_MODULE_FUNCTIONS);
    let bare: Vec<String> = swift
        .iter()
        .flat_map(|path| {
            let text = fs::read_to_string(path).expect("read a template");
            bare_calls_in(path, &without_template_tags(&text), &call)
        })
        .collect();
    assert!(
        bare.is_empty(),
        "a Swift template calls a function of the standard library bare; write \
         `Swift.<name>`:\n{}",
        bare.join("\n")
    );
}

#[test]
fn no_swift_emitter_calls_a_function_of_the_standard_library_bare() {
    // The sources that write Swift alone: every call they spell is Swift's.
    let swift_only = [
        "sce-build/src/forge/composed_lowering/swift.rs",
        "sce-build/src/forge/expr/swift.rs",
        "sce-build/src/forge/expr/swift_tree.rs",
        "sce-build/crates/emit/src/forge/generator/swift_codec.rs",
        "sce-build/crates/emit/src/forge/generator/swift_codec/source.rs",
        "sce-build/crates/emit/src/forge/generator/swift_codec/source_case.rs",
        "sce-build/crates/emit/src/forge/generator/swift_test_tables.rs",
        "sce-build/crates/emit/src/forge/generator/swift_test_template.rs",
    ];
    let every = bare_call(SWIFT_MODULE_FUNCTIONS);
    let mut bare: Vec<String> = swift_only
        .iter()
        .flat_map(|file| {
            let path = repo_root().join(file);
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            bare_calls_in(&path, &text, &every)
        })
        .collect();
    // Every other source may write several languages, so only a function Swift
    // alone has is read as Swift's.
    let only = bare_call(SWIFT_ONLY_FUNCTIONS);
    for path in common::generator_sources::files(&repo_root()) {
        let text = fs::read_to_string(&path).expect("read a source");
        bare.extend(bare_calls_in(&path, &text, &only));
    }
    assert!(
        bare.is_empty(),
        "the generator writes a call of the Swift standard library bare; write \
         `Swift.<name>`:\n{}",
        bare.join("\n")
    );
}

/// A `sce-static` machine whose published variables are named as functions of the
/// standard library its code calls, and which logs.
const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle" datamodel="sce-static" name="named_as_the_library">
  <datamodel>
    <data id="print" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="precondition" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="preconditionFailure" sce:type="uint8" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <onentry>
      <log label="printed" expr="print"/>
    </onentry>
    <transition event="go" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#;

#[test]
fn a_machine_reads_a_variable_named_as_a_library_function_beside_the_call_of_it() {
    let dir = tempfile::tempdir().expect("temp dir");
    let document = dir.path().join("named_as_the_library.scxml");
    fs::write(&document, MACHINE).expect("write the machine");
    let language = Language::Swift;
    let output = compile_scxml_lang_typed(
        document.to_str().expect("a utf-8 path"),
        &find_template_dir_for(language),
        language,
    )
    .unwrap_or_else(|e| panic!("a variable named as a library function is generated: {e:?}"));
    let code = output
        .files
        .into_iter()
        .find(|(name, _)| name.ends_with("_sm.swift"))
        .map(|(_, code)| code)
        .expect("the machine's Swift is generated");
    let member = Regex::new(r"(var|func) print\b").expect("a regular expression");
    assert!(
        member.is_match(&code),
        "the variable is read through a member of its own name:\n{code}"
    );
    assert!(code.contains("Swift.print(\"printed"), "{code}");
    let call = bare_call(SWIFT_MODULE_FUNCTIONS);
    let bare = bare_calls_in(Path::new("named_as_the_library_sm.swift"), &code, &call);
    assert!(bare.is_empty(), "{}", bare.join("\n"));
}

#[test]
fn a_validators_input_named_abs_is_read_beside_the_distance_it_keeps() {
    let document = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="validator" name="abs_validator">
  <datamodel>
    <data id="abs" sce:type="float64" sce:direction="in"
          sce:range-max="50000.0"
          sce:max-delta="100.0" sce:sample-interval="1s"/>
    <data id="valid" sce:type="bool" sce:direction="out"/>
  </datamodel>
</scxml>
"#;
    let output = compile_forge_from_string(
        document,
        DocumentLabel::symmetric("abs_validator"),
        Language::Swift,
    )
    .unwrap_or_else(|e| panic!("an input named abs is generated: {e:?}"));
    let (_, code) = output
        .files
        .into_iter()
        .next()
        .expect("a validator writes a file");
    assert!(
        code.contains("if Swift.abs(abs - scePrevAbs) > 100.0 {"),
        "the distance is the library's, beside the input of the same name:\n{code}"
    );
}
