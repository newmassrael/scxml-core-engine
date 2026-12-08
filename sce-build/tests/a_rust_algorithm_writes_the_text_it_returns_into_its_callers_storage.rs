// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Rust algorithm that returns a text writes it into a destination its
//! caller holds (docs/adr/0184, D1), as it writes a byte string it builds
//! (docs/adr/0082): the caller's `&mut SceString<M, SceStorage>`, the last
//! parameter, its storage a type parameter the call infers from the
//! destination, and the function answers whether the text was written
//! (`Result<(), CapacityExceeded>`, or the algorithm's own error when it
//! declares `may-fail`). A `<sce:return>` writes the text whole, refused past
//! the bound with the destination as it was. It returned a `String` before, a
//! heap value no algorithm may hold on the no-alloc profile.
//!
//! The algorithm is two functions (docs/adr/0210, D8): `<symbol>_into` holds
//! the body and writes a part of a text its caller holds, and `<symbol>`,
//! the signature above, is `<symbol>_into` over the whole of the caller's
//! text. A caller that hands `<symbol>_into` the room a text has left has the
//! text written after what it held, bounded by the smaller of the room and the
//! bound the caller states.
//!
//! Another algorithm's body hands `<symbol>_into` the room of a buffer it
//! declares, where the call is the whole value an `<sce:append>` appends
//! (docs/adr/0210, D2), and a call written anywhere else is refused where it is
//! written; `an_algorithm_appends_the_text_or_bytes_another_algorithm_returns.rs`
//! holds the call.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

/// An algorithm that returns one of two literals, a text of at most 16 bytes.
const LABEL_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="label_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="string[16]"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="n &gt; 0"><sce:return expr="'some'"/></sce:if>
    <sce:return expr="'none'"/>
  </sce:body>
</scxml>
"#;

/// [`LABEL_OF`], declaring `may-fail` for a requirement of its argument.
const CHECKED_LABEL_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="checked_label_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="string[16]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:require cond="n &lt; 200"/>
    <sce:if cond="n &gt; 0"><sce:return expr="'some'"/></sce:if>
    <sce:return expr="'none'"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that reads a call of [`LABEL_OF`] as an operand, written
/// beside it.
const LABELLED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="labelled" version="1.0">
  <sce:import kind="algorithm" src="algorithm_label_of.scxml" as="LabelOf"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="LabelOf(n) === 'some'"/>
  </sce:body>
</scxml>
"#;

/// `document` generated for `language` against the documents in `base`: the
/// source text of every file, or the refusal that stopped it.
fn generate(document: &str, language: Language, base: &Path) -> Result<String, String> {
    compile_forge_with_imports(
        document,
        DocumentLabel::symmetric("text_probe"),
        language,
        base,
        &ForgeCompileOptions::default(),
    )
    .map(|output| {
        output
            .files
            .into_iter()
            .map(|(_, source)| source)
            .collect::<Vec<_>>()
            .join("\n")
    })
    .map_err(|refused| format!("{refused:?}"))
}

/// `document`'s Rust, which it must generate, with every space removed so a
/// spelling is asked about and not the formatter's choice of spaces.
fn rust_of(document: &str) -> String {
    let base = tempfile::tempdir().expect("a scratch directory");
    generate(document, Language::Rust, base.path())
        .unwrap_or_else(|refused| panic!("Rust refused an algorithm it must lower: {refused}"))
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The signature takes the caller's destination last, generic over its
/// storage, and answers whether the text was written; each return writes the
/// text it names into the destination and says so.
#[test]
fn a_rust_algorithm_writes_the_text_it_returns_into_the_callers_destination() {
    let source = rust_of(LABEL_OF);
    let code = compact(&source);
    for held in [
        "<SceStorage:::sce_forge_runtime::portable::ListStorage>",
        "sce_text_out:&mut::sce_forge_runtime::portable::SceString<16,SceStorage>)->Result<(),CapacityExceeded>",
        "usesce_forge_runtime::portable::CapacityExceeded;",
        "sce_text_out.assign_str(&(\"some\"))?;returnOk(());",
        "sce_text_out.assign_str(&(\"none\"))?;returnOk(());",
    ] {
        assert!(code.contains(held), "no `{held}` in the algorithm:\n{source}");
    }
    assert!(
        !code.contains("->String"),
        "the text is no longer returned by value:\n{source}"
    );
}

/// A `may-fail` algorithm answers its own error, into which the destination's
/// capacity failure converts, once: the text's `Result` is not wrapped again.
#[test]
fn a_may_fail_rust_algorithm_answers_its_error_once() {
    let source = rust_of(CHECKED_LABEL_OF);
    let code = compact(&source);
    assert!(
        code.contains(
            "sce_text_out:&mut::sce_forge_runtime::portable::SceString<16,SceStorage>)\
             ->Result<(),sce_forge_runtime::algorithm::AlgorithmError>"
        ),
        "the algorithm answers its own error:\n{source}"
    );
    assert!(
        !code.contains("Result<Result<"),
        "the failure is answered once:\n{source}"
    );
}

/// The public function a unit declares first: the algorithm's own name.
fn function_of(source: &str) -> String {
    source
        .lines()
        .find_map(|line| line.trim_start().strip_prefix("pub fn "))
        .and_then(|rest| rest.split(['<', '(']).next())
        .expect("the generated Rust declares a public function")
        .to_string()
}

/// docs/adr/0210, D8: the function of the algorithm's name is one call of
/// `<symbol>_into` over the whole of the caller's text, each parameter handed
/// on by name, and `<symbol>_into` holds the body, written once, against a
/// part of a text of any bound in the same storage.
#[test]
fn a_rust_algorithm_that_returns_a_text_is_its_body_over_the_whole_destination() {
    let source = rust_of(LABEL_OF);
    let function = function_of(&source);
    let code = compact(&source);
    let storage = "SceStorage:::sce_forge_runtime::portable::ListStorage";
    for held in [
        format!(
            "pubfn{function}<{storage}>(n:u8,sce_text_out:\
             &mut::sce_forge_runtime::portable::SceString<16,SceStorage>)\
             ->Result<(),CapacityExceeded>{{{function}_into(n,&mutsce_text_out.destination())}}"
        ),
        format!(
            "pubfn{function}_into<{storage},constSCE_ROOM:usize>(n:u8,sce_text_out:\
             &mut::sce_forge_runtime::portable::TextDestination<'_,SCE_ROOM,SceStorage>)\
             ->Result<(),CapacityExceeded>{{"
        ),
    ] {
        assert!(
            code.contains(&held),
            "no `{held}` in the algorithm:\n{source}"
        );
    }
    assert_eq!(
        code.matches("sce_text_out.assign_str(").count(),
        2,
        "the body is written once, one write for each return:\n{source}"
    );
}

/// A `may-fail` algorithm's two functions answer the same error.
#[test]
fn a_may_fail_rust_algorithms_body_answers_the_error_its_function_does() {
    let source = rust_of(CHECKED_LABEL_OF);
    let function = function_of(&source);
    let code = compact(&source);
    let held = format!(
        "pubfn{function}_into<SceStorage:::sce_forge_runtime::portable::ListStorage,constSCE_ROOM:usize>(\
         n:u8,sce_text_out:&mut::sce_forge_runtime::portable::TextDestination<'_,SCE_ROOM,SceStorage>)\
         ->Result<(),sce_forge_runtime::algorithm::AlgorithmError>{{"
    );
    assert!(
        code.contains(&held),
        "no `{held}` in the algorithm:\n{source}"
    );
}

/// What the program prints for the two calls.
const EXPECTED_RUN: &str = "some none";

/// What the program of
/// [`the_body_writes_the_room_a_text_has_left_within_the_smaller_bound`]
/// prints: the whole destination replaced, the room of a text written after
/// what it held, and a text refused by a room and by a stated bound of less
/// than it, each with what the text held left as it was.
const EXPECTED_ROOM_RUN: &str = "some n=some true n= true n=";

/// The algorithm is compiled and run: a caller holds the destination, in
/// storage of its own choosing, and reads the text the call wrote there.
#[test]
fn the_text_a_rust_algorithm_writes_is_the_one_it_returns() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let source = rust_of(LABEL_OF);
    let function = function_of(&source);
    let dir = scratch("rs");
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod probe {{\n{source}\n}}\n\
             fn text(n: u8) -> ::sce_forge_runtime::portable::SceString<16, ::sce_forge_runtime::portable::Inline> {{\n\
             \x20   let mut out = ::sce_forge_runtime::portable::SceString::new();\n\
             \x20   probe::{function}(n, &mut out).expect(\"the text fits its bound\");\n\
             \x20   out\n\
             }}\n\
             fn main() {{\n    println!(\"{{}} {{}}\", text(1), text(0));\n}}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new("rustc");
    compile
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&dir.join("runtime")))
        .current_dir(&dir);
    run(compile, "rustc");
    let mut probe = Command::new(dir.join("probe"));
    probe.current_dir(&dir);
    let printed = run(probe, "the compiled Rust probe");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        printed, EXPECTED_RUN,
        "the text written is the one returned"
    );
}

/// docs/adr/0210, D8: `<symbol>_into` is compiled and run. Over the whole of a
/// text it replaces what the text held, as `<symbol>` does; over the room a
/// text has left it writes after what the text held; and it is refused, the
/// text as it was, where the room is less than the text it writes and where
/// the bound its caller states is.
#[test]
fn the_body_writes_the_room_a_text_has_left_within_the_smaller_bound() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let source = rust_of(LABEL_OF);
    let function = function_of(&source);
    let dir = scratch("room");
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "mod probe {{\n{source}\n}}\n\
             use ::sce_forge_runtime::portable::{{Inline, SceString}};\n\
             fn main() {{\n\
             \x20   let mut whole = SceString::<16, Inline>::from_text(\"held\").expect(\"fits\");\n\
             \x20   probe::{function}(1, &mut whole).expect(\"the text fits its bound\");\n\
             \x20   let mut tailed = SceString::<16, Inline>::from_text(\"n=\").expect(\"fits\");\n\
             \x20   probe::{function}_into(1, &mut tailed.tail(16)).expect(\"the text fits the room\");\n\
             \x20   let mut short = SceString::<5, Inline>::from_text(\"n=\").expect(\"fits\");\n\
             \x20   let short_refused = probe::{function}_into(0, &mut short.tail(16)).is_err();\n\
             \x20   let mut cut = SceString::<16, Inline>::from_text(\"n=\").expect(\"fits\");\n\
             \x20   let cut_refused = probe::{function}_into(0, &mut cut.tail(3)).is_err();\n\
             \x20   println!(\n\
             \x20       \"{{}} {{}} {{}} {{}} {{}} {{}}\",\n\
             \x20       whole, tailed, short_refused, short, cut_refused, cut\n\
             \x20   );\n\
             }}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new("rustc");
    compile
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&dir.join("runtime")))
        .current_dir(&dir);
    run(compile, "rustc");
    let mut probe = Command::new(dir.join("probe"));
    probe.current_dir(&dir);
    let printed = run(probe, "the compiled Rust probe");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        printed, EXPECTED_ROOM_RUN,
        "the body writes the part of the text it is handed, and no more"
    );
}

/// An algorithm's body receives the text another algorithm returns in one
/// place, the whole value appended to a buffer it declares (docs/adr/0210,
/// D2), so a call read as an operand is refused where it is written, naming
/// the place it stands.
#[test]
fn an_algorithms_call_of_one_that_returns_a_text_stands_only_where_it_is_appended() {
    let base = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(base.path().join("algorithm_label_of.scxml"), LABEL_OF)
        .expect("write the callee");
    let refused = generate(LABELLED, Language::Rust, base.path())
        .expect_err("the text a call returns is no operand");
    assert!(
        refused.contains("LabelOf")
            && refused.contains(
                "it stands only as the whole value appended to a text buffer or a byte buffer"
            ),
        "the call is refused naming where it stands:\n{refused}"
    );
}

/// Run `command` and return its standard output, or fail with what it said.
fn run(mut command: Command, what: &str) -> String {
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

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sce-text-out-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch folder");
    dir
}

fn tool_present(tool: &str, flag: &str) -> bool {
    let present = Command::new(tool)
        .arg(flag)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !present {
        assert!(
            std::env::var_os("SCE_REQUIRE_ALL_COMPILERS").is_none(),
            "{tool} is required (SCE_REQUIRE_ALL_COMPILERS is set) and is absent"
        );
        eprintln!("not run: {tool} is not installed here");
    }
    present
}
