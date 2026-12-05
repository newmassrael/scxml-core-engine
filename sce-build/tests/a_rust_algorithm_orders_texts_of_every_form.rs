// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust algorithm orders two texts whatever form each takes: a parameter (a
//! `&str`), a local (a `String`), a concatenation (the `String` `format!`
//! answers), a literal (a `&'static str`) and a record's field (a bounded
//! `SceString`), under each of `<`, `<=`, `>`, `>=`, `===` and `!==`.
//!
//! What was wrong: Rust implements `PartialOrd` for `str` and for `String`
//! each against itself alone, and for `SceString` not at all, so
//! `identifier < above` (a parameter and a local) and
//! `identifier < word + '~'` (a parameter and a concatenation) were written as
//! `&str < String` and refused by rustc (E0308). Equality was never wrong:
//! `PartialEq` is implemented across every pair of them.
//!
//! * Each side of an ordering of two texts is read as a `&str`: a literal as
//!   the one it is, every other text sliced whole; equality is left as written.
//! * An algorithm that compares every pair of four forms under every operator
//!   compiles, and every comparison answers as Rust's own order of `str`
//!   answers it.
//! * An algorithm that compares a record's text field with every form, itself
//!   among them, compiles under `-D warnings` beside the record's unit, and is
//!   clean under the lints a consumer denies on a panic-free path
//!   (`sce_build::rust_lint_policy`): a slice of the whole text cannot panic.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

/// The operators of the expression language that compare two values.
const OPERATORS: [&str; 6] = ["<", "<=", ">", ">=", "===", "!=="];

/// One form of a text an algorithm reads: how the document writes it, and the
/// text it holds when the program of
/// [`the_rust_of_every_pair_compiles_and_orders_as_str_does`] runs (`None` for
/// one no program builds).
struct Form {
    written: &'static str,
    value: Option<&'static str>,
}

/// The parameter `word`, the local `above`, a concatenation and a literal,
/// with `word` handed `rc`: `beta < rc < rc.1 < rc~`, so every operator
/// answers both ways across the pairs, and a form against itself is equal.
const FORMS: [Form; 4] = [
    Form {
        written: "word",
        value: Some("rc"),
    },
    Form {
        written: "above",
        value: Some("beta"),
    },
    Form {
        written: "(word + '~')",
        value: Some("rc~"),
    },
    Form {
        written: "'rc.1'",
        value: Some("rc.1"),
    },
];

/// The text field of the record `a`.
const FIELD: Form = Form {
    written: "a.name",
    value: None,
};

/// What the program hands the parameter `word`.
const WORD: &str = "rc";

/// Whether `left op right` holds, as Rust's order of `str` answers it, which
/// for these ASCII texts is the order of ECMAScript's code units too.
fn holds(op: &str, left: &str, right: &str) -> bool {
    match op {
        "<" => left < right,
        "<=" => left <= right,
        ">" => left > right,
        ">=" => left >= right,
        "===" => left == right,
        "!==" => left != right,
        other => panic!("no operator {other}"),
    }
}

/// `text` as an attribute value writes it.
fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// One `<sce:if>` per ordered pair of `forms` and operator, each returning its
/// own number from 1: where every form has a value, when the comparison does
/// not answer as [`holds`] does; otherwise, when it holds.
fn comparisons(forms: &[&Form]) -> String {
    let mut body = String::new();
    let mut number = 0u32;
    for left in forms {
        for right in forms {
            for op in OPERATORS {
                number += 1;
                let written = format!("{} {op} {}", left.written, right.written);
                let cond = match (left.value, right.value) {
                    (Some(l), Some(r)) if holds(op, l, r) => format!("!({written})"),
                    _ => written,
                };
                body.push_str(&format!(
                    "    <sce:if cond=\"{}\"><sce:return expr=\"{number}\"/></sce:if>\n",
                    attribute(&cond)
                ));
            }
        }
    }
    body
}

/// An algorithm `name` that takes `word` and `params` beside it, imports
/// `imports`, holds `above`, and runs [`comparisons`] over `forms`, answering
/// 0 where none returned.
fn algorithm(name: &str, imports: &str, params: &str, forms: &[&Form]) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
{imports}  <sce:signature>
{params}    <sce:param name="word" type="string"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="above" type="string[16]" init="'beta'"/>
{body}    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#,
        body = comparisons(forms)
    )
}

/// A label: one bounded text.
const LABEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_label" sce:event-name="probe.label">
  <datamodel>
    <data id="name" sce:type="string[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The four forms of [`FORMS`] against each other.
fn ordering() -> String {
    algorithm("probe_order", "", "", &FORMS.iter().collect::<Vec<_>>())
}

/// [`FIELD`] and the four forms of [`FORMS`] against each other.
fn field_ordering() -> String {
    let mut forms: Vec<&Form> = FORMS.iter().collect();
    forms.push(&FIELD);
    algorithm(
        "probe_field_order",
        "  <sce:import kind=\"event-schema\" src=\"probe_label.scxml\" as=\"Label\"/>\n",
        "    <sce:param name=\"a\" type=\"record:Label\"/>\n",
        &forms,
    )
}

/// `documents` written into one directory, by their file names.
fn fixture(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

fn generated(path: &Path) -> GeneratedOutput {
    sce_build::compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{} does not generate: {}", path.display(), e.error))
}

/// The Rust unit of the document at `path`, named for its stem: its file name
/// and its text.
fn unit(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a utf-8 stem")
        .to_string();
    generated(path)
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem.as_str()))
        .unwrap_or_else(|| panic!("{}: no unit named for it", path.display()))
}

/// The code of `source`, its comments left out, with every space removed so a
/// spelling is asked about and not the formatter's choice of spaces.
fn compact(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| line.chars().filter(|c| !c.is_whitespace()))
        .collect()
}

/// Each side of an ordering is read as a `&str`, and an equality is left as
/// written. Turns red where the ordering arm of `rust_emit_value`
/// (`sce-build/src/forge/expr.rs`) is taken out.
#[test]
fn every_ordering_of_two_texts_reads_each_side_as_a_str() {
    let dir = fixture(&[("probe_order.scxml", ordering())]);
    let (_, text) = unit(&dir.path().join("probe_order.scxml"));
    let code = compact(&text);
    for held in [
        // A parameter and a local.
        "&word[..]<&above[..]",
        // A parameter and a concatenation.
        "&word[..]<=&format!(\"{}{}\",word,\"~\")[..]",
        // A local and a literal.
        "&above[..]>\"rc.1\"",
        // A literal and a concatenation.
        "\"rc.1\">=&format!(\"{}{}\",word,\"~\")[..]",
        // Equality as written.
        "word==above",
        "above!=\"rc.1\"",
    ] {
        assert!(code.contains(held), "no `{held}` in the algorithm:\n{text}");
    }
    assert!(
        !code.contains("word<above") && !code.contains("word<format!"),
        "an ordering compares a `&str` with a `String`:\n{text}"
    );
}

/// The algorithm is compiled and run: every comparison of every pair under every
/// operator answers as Rust's own order of `str` does, so the function answers
/// 0 and not the number of the first comparison that did not.
#[test]
fn the_rust_of_every_pair_compiles_and_orders_as_str_does() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run a generated algorithm that orders texts of every form",
    ) else {
        return;
    };
    let dir = fixture(&[("probe_order.scxml", ordering())]);
    let (file, text) = unit(&dir.path().join("probe_order.scxml"));
    let function = text
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("pub fn "))
        .and_then(|rest| rest.split(['<', '(']).next())
        .expect("the generated Rust declares a public function")
        .to_string();
    let module = file.trim_end_matches(".rs").to_string();
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(crate_dir.path().join(&file), &text).expect("write the unit");
    let main = crate_dir.path().join("main.rs");
    std::fs::write(
        &main,
        format!(
            "pub mod {module};\n\
             fn main() {{\n    println!(\"{{}}\", {module}::{function}({WORD:?}));\n}}\n"
        ),
    )
    .expect("write the program");
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let program = crate_dir.path().join("probe");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the generated Rust does not compile:\n{}\n{text}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(ran.status.success(), "the program fails");
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout).trim(),
        "0",
        "a comparison answered otherwise than the order of str (its number is printed)"
    );
}

/// The units of the record and of the algorithm that compares its field with
/// every form, written as sibling modules of one crate, its root `lib.rs`.
fn field_crate() -> (tempfile::TempDir, PathBuf, String) {
    let documents = fixture(&[
        ("probe_label.scxml", LABEL.to_string()),
        ("probe_field_order.scxml", field_ordering()),
    ]);
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let mut modules = String::new();
    let mut texts = String::new();
    for name in ["probe_label.scxml", "probe_field_order.scxml"] {
        let (file, text) = unit(&documents.path().join(name));
        std::fs::write(crate_dir.path().join(&file), &text).expect("write the unit");
        modules.push_str(&format!("pub mod {};\n", file.trim_end_matches(".rs")));
        texts.push_str(&text);
    }
    let lib = crate_dir.path().join("lib.rs");
    std::fs::write(&lib, &modules).expect("write the crate root");
    (crate_dir, lib, texts)
}

/// A record's `SceString` field, which no Rust type orders, is ordered against
/// every form and itself, and the crate compiles with every warning an error.
#[test]
fn the_rust_of_a_records_text_field_against_every_form_compiles() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile a generated algorithm that orders a record's text field",
    ) else {
        return;
    };
    let (crate_dir, lib, texts) = field_crate();
    assert!(
        compact(&texts).contains("&a.name[..]<&word[..]"),
        "the field is not read as a `&str`:\n{texts}"
    );
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let checked = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "-D",
            "warnings",
            "--out-dir",
        ])
        .arg(crate_dir.path().join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        checked.status.success(),
        "the generated Rust does not compile under -D warnings:\n{}\n{texts}",
        String::from_utf8_lossy(&checked.stderr)
    );
}

/// The same crate under the lints a consumer denies on a panic-free path: the
/// slice of a whole text is no index that can fail. A probe that indexes an
/// array is refused first under the same flags, so a toolchain whose lints
/// judged nothing cannot pass the crate.
#[test]
fn the_rust_of_every_ordering_is_clean_under_the_panic_free_lints() {
    use sce_build::rust_lint_policy::PANIC_FREE_LINTS;
    let Some(clippy) = sce_build::toolchain::locate("clippy-driver") else {
        sce_build::toolchain::skipped(
            "the_rust_of_every_ordering_is_clean_under_the_panic_free_lints: \
             clippy-driver not on PATH",
        );
        return;
    };
    let (crate_dir, lib, texts) = field_crate();
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let out = crate_dir.path().join("out");
    let lint = |crate_name: &str, src: &Path| {
        let mut command = Command::new(&clippy);
        command
            .args(["--edition", "2021", "--crate-type", "rlib"])
            .args(["--crate-name", crate_name])
            .args(&flags);
        for name in PANIC_FREE_LINTS {
            command.args(["-D", name]);
        }
        command
            .arg("--out-dir")
            .arg(&out)
            .arg(src)
            .output()
            .expect("run clippy-driver")
    };

    let probe = crate_dir.path().join("probe.rs");
    std::fs::write(
        &probe,
        "pub fn at(table: &[u8; 4], i: usize) -> u8 {\n    table[i]\n}\n",
    )
    .expect("write the probe");
    let refused = lint("probe", &probe);
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        !refused.status.success()
            && (said.contains("indexing_slicing") || said.contains("indexing-slicing")),
        "clippy-driver let an array index through under -D clippy::indexing_slicing, \
         so a clean crate below would prove nothing.\nstderr:\n{said}",
    );

    let linted = lint("probe_field_order", &lib);
    assert!(
        linted.status.success(),
        "the generated Rust is not clean under the panic-free lints:\n{}\n{texts}",
        String::from_utf8_lossy(&linted.stderr)
    );
}
