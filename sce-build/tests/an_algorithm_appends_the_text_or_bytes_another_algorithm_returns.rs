// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm appends to a buffer it declares the text or the byte string
//! another algorithm returns (docs/adr/0210): `<sce:append target="out"
//! expr="Callee(a, b)"/>`, the callee's value written after what the buffer
//! held. It is how a serializer is written as its parts: the bytes of a record
//! are the bytes of its fields, each built by the algorithm that knows the
//! field.
//!
//! * The call is judged alike on every route, each lane that generates
//!   algorithms and the Interpreter, where the document is read
//!   (`sce-build/src/forge/buffer_call.rs`): it stands only as the whole value
//!   appended to a byte buffer or a text buffer (D2), takes as many arguments
//!   as its callee declares, and a callee that declares `may-fail` is called
//!   only from a body that declares it (D5). A byte string is no text, from a
//!   call as from anywhere.
//! * A route that does not lower the call refuses an algorithm that makes one
//!   by name (`generate/unsupported-feature`), at the first call;
//!   `codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS` lists the lanes that
//!   lower it, and a lane that joins it is held to generating the algorithm
//!   the day it joins (D7).
//! * Rust lowers it (D8): the callee's body, `<symbol>_into`, is handed the
//!   room the buffer has left, at most the bound of the callee's return, so
//!   the value is written once, where it stays. The units compile and run, in
//!   storage held in the value and on the heap, and compile in a crate with no
//!   allocator. The append keeps its capacity rule (D4): a value that passes
//!   the buffer's bound, or the callee's own, fails the caller.
//! * A byte string returned with no `may-fail` has every append proven within
//!   its bound (SCE_FORGE.md §4.12), and a call appended whole adds at most
//!   the bound its callee's return states: a caller whose callees' bounds sum
//!   within its buffer is proven and its `<symbol>` answers nothing, and one
//!   whose sum passes it is refused (`algorithm/append-past-capacity`) unless
//!   it declares `may-fail`, where the capacity rule above is what runs. The
//!   body, `<symbol>_into`, keeps the capacity failure of the room it is
//!   handed, which is its caller's and may be less than its own bound.
//! * A generic is called as its instances (D9): the instance's unit and the
//!   bound its return evaluates to at the instance's arguments. A generic over
//!   the type of a number returns the buffer its body builds as any body does,
//!   and each instance of it writes as many bytes as its width has.
//! * A document that is no algorithm declares no buffer, so on Rust its call
//!   of such an algorithm is refused by the return. On C++ so is its call of
//!   one that returns a text, whose failure it receives nowhere, and it takes a
//!   byte string by a copy.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::{emitting_in_part, ALGORITHM_BUFFER_CALL_BACKENDS};
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::forge::type_param;
use sce_build::generator::Language;
use sce_build::{check_forge_files, compile_forge_file, ForgeCompileOptions};

/// An algorithm `name` whose root holds `declarations` (its parameters as a
/// generic and its imports), with the signature `signature` and the body
/// `body`.
fn algorithm(name: &str, declarations: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
{declarations}
  <sce:signature>
{signature}
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// The four bytes of a `uint32`, the least significant first: a byte string of
/// at most 8 bytes, the bound of the widest number a field holds.
fn u32_bytes() -> String {
    algorithm(
        "u32_bytes",
        "",
        r#"    <sce:param name="value" type="uint32"/>
    <sce:return type="bytes[8]"/>"#,
        r#"    <sce:var name="out" type="bytes[8]"/>
    <sce:var name="b0" type="uint8" init="value &amp; 255"/>
    <sce:append target="out" expr="b0"/>
    <sce:var name="b1" type="uint8" init="(value &gt;&gt; 8) &amp; 255"/>
    <sce:append target="out" expr="b1"/>
    <sce:var name="b2" type="uint8" init="(value &gt;&gt; 16) &amp; 255"/>
    <sce:append target="out" expr="b2"/>
    <sce:var name="b3" type="uint8" init="(value &gt;&gt; 24) &amp; 255"/>
    <sce:append target="out" expr="b3"/>
    <sce:return expr="out"/>"#,
    )
}

/// One of two texts of four bytes, a text of at most 8.
fn label_of() -> String {
    algorithm(
        "label_of",
        "",
        r#"    <sce:param name="flag" type="uint8"/>
    <sce:return type="string[8]"/>"#,
        r#"    <sce:if cond="flag &gt; 0"><sce:return expr="'some'"/></sce:if>
    <sce:return expr="'none'"/>"#,
    )
}

/// The low byte of a number below 1000, and a failure for any other: an
/// algorithm that declares `may-fail`.
fn checked_bytes() -> String {
    algorithm(
        "checked_bytes",
        "",
        r#"    <sce:param name="value" type="uint32"/>
    <sce:return type="bytes[8]" may-fail="true"/>"#,
        r#"    <sce:require cond="value &lt; 1000"/>
    <sce:var name="out" type="bytes[8]"/>
    <sce:var name="low" type="uint8" init="value &amp; 255"/>
    <sce:append target="out" expr="low"/>
    <sce:return expr="out"/>"#,
    )
}

/// A mark appended `count` times to a byte string of at most 2: an algorithm
/// that passes its own bound for every count above 2, which no proof bounds,
/// so it declares `may-fail` (SCE_FORGE.md §4.12).
fn overfull() -> String {
    algorithm(
        "overfull",
        "",
        r#"    <sce:param name="count" type="uint32"/>
    <sce:return type="bytes[2]" may-fail="true"/>"#,
        r#"    <sce:var name="out" type="bytes[2]"/>
    <sce:var name="mark" type="uint8" init="7"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; count" max-iter="3">
      <sce:append target="out" expr="mark"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>"#,
    )
}

/// The import of [`u32_bytes`], under the alias a caller calls it by.
const U32: &str = r#"  <sce:import kind="algorithm" src="u32_bytes.scxml" as="U32"/>
"#;

/// The import of [`label_of`].
const LABEL: &str = r#"  <sce:import kind="algorithm" src="label_of.scxml" as="Label"/>
"#;

/// The import of [`checked_bytes`].
const CHECKED: &str = r#"  <sce:import kind="algorithm" src="checked_bytes.scxml" as="Checked"/>
"#;

/// The import of [`overfull`].
const OVERFULL: &str = r#"  <sce:import kind="algorithm" src="overfull.scxml" as="Overfull"/>
"#;

/// A number a caller takes, as its signature declares it.
const ID: &str = r#"    <sce:param name="id" type="uint32"/>
"#;

/// A flag a caller takes, as its signature declares it.
const FLAG: &str = r#"    <sce:param name="flag" type="uint8"/>
"#;

/// The signature of a caller that takes `params` ([`ID`], [`FLAG`]) and
/// returns `returned`, declaring `may-fail` when `may_fail`. Each caller
/// takes only what its body reads.
fn takes(params: &[&str], returned: &str, may_fail: bool) -> String {
    let declared = if may_fail { r#" may-fail="true""# } else { "" };
    format!(
        r#"{}    <sce:return type="{returned}"{declared}/>"#,
        params.concat()
    )
}

/// A frame: the bytes of a number, a label's UTF-8 bytes, and the number's
/// bytes again, each the value another algorithm returns. Its 24 bytes hold
/// the three bounds its callees' returns state, 8 each, so every append of it
/// is proven and it declares no `may-fail`.
fn frame() -> String {
    algorithm(
        "frame",
        &[U32, LABEL].concat(),
        &takes(&[ID, FLAG], "bytes[24]", false),
        r#"    <sce:var name="out" type="bytes[24]"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:append target="out" expr="Label(flag)"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:return expr="out"/>"#,
    )
}

/// A text built of a literal and the text another algorithm returns.
fn tagged() -> String {
    algorithm(
        "tagged",
        LABEL,
        &takes(&[FLAG], "string[12]", false),
        r#"    <sce:var name="out" type="string[12]"/>
    <sce:append target="out" expr="'n='"/>
    <sce:append target="out" expr="Label(flag)"/>
    <sce:return expr="out"/>"#,
    )
}

/// Three numbers of four bytes appended to a byte string of at most 10: the
/// third is handed a room of two bytes. Each call can add the 8 bytes its
/// callee's return states, so the second append is not proven within the 10:
/// the algorithm stands only where it declares `may-fail`, `may_fail`.
fn tight(may_fail: bool) -> String {
    algorithm(
        "tight",
        U32,
        &takes(&[ID], "bytes[10]", may_fail),
        r#"    <sce:var name="out" type="bytes[10]"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:return expr="out"/>"#,
    )
}

/// A buffer with room for sixteen bytes appended the value of [`overfull`],
/// which passes its own bound of 2 for a count above 2: the callee declares
/// `may-fail`, so its caller does (D5).
fn holds_overfull() -> String {
    algorithm(
        "holds_overfull",
        OVERFULL,
        &takes(&[ID], "bytes[16]", true),
        r#"    <sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="Overfull(id)"/>
    <sce:return expr="out"/>"#,
    )
}

/// A frame of two values of [`checked_bytes`], in an algorithm that declares
/// `may-fail` when `may_fail`.
fn checked_frame(may_fail: bool) -> String {
    algorithm(
        "checked_frame",
        CHECKED,
        &takes(&[ID], "bytes[16]", may_fail),
        r#"    <sce:var name="out" type="bytes[16]"/>
    <sce:append target="out" expr="Checked(id)"/>
    <sce:append target="out" expr="Checked(id)"/>
    <sce:return expr="out"/>"#,
    )
}

/// A `may-fail` algorithm `placed` that returns `bytes[16]` built in `out`, its
/// body `body` between the buffer's declaration and the return of it.
fn placed(body: &str) -> String {
    algorithm(
        "placed",
        &[U32, LABEL].concat(),
        &takes(&[ID, FLAG], "bytes[16]", true),
        &format!(
            r#"    <sce:var name="out" type="bytes[16]"/>
{body}
    <sce:return expr="out"/>"#
        ),
    )
}

/// The callees every caller of this file imports, by their file names.
fn callees() -> Vec<(&'static str, String)> {
    vec![
        ("u32_bytes.scxml", u32_bytes()),
        ("label_of.scxml", label_of()),
        ("checked_bytes.scxml", checked_bytes()),
        ("overfull.scxml", overfull()),
    ]
}

/// A directory holding the callees and `documents`, each under its file name.
fn staged(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in callees()
        .iter()
        .map(|(name, text)| (*name, text))
        .chain(documents.iter().map(|(name, text)| (*name, text)))
    {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

fn options_for(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    // Go names every import by its module path.
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/consumer/generated".to_string());
    }
    options
}

/// The line (1-based) of the first line of `text` that contains `needle`.
fn line_of(text: &str, needle: &str) -> u32 {
    let index = text
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` is on no line of the text"));
    u32::try_from(index + 1).expect("a short text")
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A route a document is generated by: a lane that generates algorithms, or
/// the Interpreter's ECMAScript lowering.
#[derive(Debug, Clone, Copy)]
enum Route {
    Lane(Language),
    Interpreter,
}

impl Route {
    /// How a refusal of the route names it.
    fn name(self) -> String {
        match self {
            Route::Lane(language) => format!("the {} lane", language.canonical_name()),
            Route::Interpreter => "the Interpreter".to_string(),
        }
    }

    /// Whether the route lowers the call.
    fn lowers(self) -> bool {
        match self {
            Route::Lane(language) => ALGORITHM_BUFFER_CALL_BACKENDS.contains(&language),
            Route::Interpreter => false,
        }
    }

    /// The first diagnostic the route gives the document at `path`, or none
    /// when it generates it.
    fn first_said(self, path: &Path) -> Option<Diagnostic> {
        match self {
            Route::Lane(language) => {
                check_forge_files(&[path.to_path_buf()], language, &[], &options_for(language))
                    .remove(0)
                    .diagnostics
                    .into_iter()
                    .next()
            }
            Route::Interpreter => lower_algorithm_document(path.to_str().expect("a utf-8 path"))
                .err()
                .and_then(|refused| refused.to_diagnostics().into_iter().next()),
        }
    }
}

/// Every lane that generates algorithms, and the Interpreter.
fn routes() -> Vec<Route> {
    emitting_in_part(ForgeKind::Algorithm)
        .map(Route::Lane)
        .chain(std::iter::once(Route::Interpreter))
        .collect()
}

/// The Rust unit of the document at `path`, named for its stem: its file name
/// and its text.
fn rust_unit(path: &Path) -> (String, String) {
    let output = compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{} does not generate on Rust: {}", path.display(), e.error));
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a utf-8 stem");
    let files: Vec<String> = output.files.iter().map(|(file, _)| file.clone()).collect();
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem))
        .unwrap_or_else(|| panic!("{}: no unit named for it: {files:?}", path.display()))
}

/// The public function a unit declares first: the algorithm's own name.
fn function_of(text: &str) -> String {
    text.lines()
        .find_map(|line| line.trim_start().strip_prefix("pub fn "))
        .and_then(|rest| rest.split(['<', '(']).next())
        .expect("the generated Rust declares a public function")
        .to_string()
}

/// The units `declared` names, which `crate_dir` holds, compiled as a library
/// with every warning an error, and then the program over them whose `main`
/// is `body`, under the imports `uses`, built and run. `said` is what a
/// program that fails did not hold.
fn compiles_and_runs(
    rustc: &Path,
    crate_dir: &Path,
    declared: &str,
    uses: &str,
    body: &str,
    said: &str,
) {
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());

    let lib = crate_dir.join("lib.rs");
    std::fs::write(&lib, declared).expect("write the crate root");
    let checked = Command::new(rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "-D",
            "warnings",
            "--out-dir",
        ])
        .arg(crate_dir.join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        checked.status.success(),
        "the generated Rust does not compile under -D warnings:\n{}",
        String::from_utf8_lossy(&checked.stderr)
    );

    // A program reads a few items of each unit, so it is built without the
    // lib's deny of warnings: an item no program reads is dead code there.
    let main = crate_dir.join("main.rs");
    std::fs::write(
        &main,
        format!("{declared}\n{uses}\nfn main() {{\n{body}}}\n"),
    )
    .expect("write the program");
    let program = crate_dir.join("probe");
    let built = Command::new(rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the program of the generated units does not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "{said}:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// What the lane of `language` says first of the document `text`, written as
/// `<name>.scxml` beside the callees.
fn lane_said(language: Language, name: &str, text: &str) -> Diagnostic {
    let file = format!("{name}.scxml");
    let dir = staged(&[(file.as_str(), text.to_string())]);
    Route::Lane(language)
        .first_said(&dir.path().join(&file))
        .unwrap_or_else(|| panic!("the document is admitted:\n{text}"))
}

/// What the Rust lane says first of the document `text` ([`lane_said`]).
fn rust_said(name: &str, text: &str) -> Diagnostic {
    lane_said(Language::Rust, name, text)
}

/// D8: the caller hands the callee's body the room its buffer has left, at
/// most the bound of the callee's return: a byte string and a text into the
/// buffer of their own kind through `tail`, and a text into a byte buffer
/// through `text_tail`, the room read as a text. Turns red where
/// `lower_buffer_call` (`sce-build/crates/emit/src/forge/generator.rs`) is not reached
/// from the append, or hands another room.
#[test]
fn rust_hands_the_callees_body_the_room_the_buffer_has_left() {
    let dir = staged(&[("frame.scxml", frame()), ("tagged.scxml", tagged())]);
    let (_, text) = rust_unit(&dir.path().join("frame.scxml"));
    let code = compact(&text);
    assert_eq!(
        code.matches("u32_bytes_into(id,&mutout.tail(8))?;").count(),
        2,
        "each call of the number's bytes writes the room of at most 8:\n{text}"
    );
    assert!(
        code.contains("label_of_into(flag,&mutout.text_tail(8))?;"),
        "a text is written into a byte buffer through the room read as a text:\n{text}"
    );
    assert!(
        !code.contains("extend_from_slice"),
        "no value is held between the callee and the buffer:\n{text}"
    );
    // The frame declares no `may-fail` and every append of it is proven within
    // its 24 bytes, so `frame` answers nothing: it reads what its body answers
    // over the whole destination as proven. The body keeps the capacity
    // failure of the room it is handed, which each call hands on.
    for held in [
        "out:&mutSceBytes<24,SceStorage>){\
         sce_forge_runtime::algorithm::proven::appended(\
         frame_into(id,flag,&mutout.destination()))}",
        "out:&mut::sce_forge_runtime::portable::Destination<'_,u8,SCE_ROOM,SceStorage>)\
         ->Result<(),CapacityExceeded>{",
    ] {
        assert!(code.contains(held), "no `{held}` in the frame:\n{text}");
    }
    let (_, text) = rust_unit(&dir.path().join("tagged.scxml"));
    let code = compact(&text);
    assert!(
        code.contains("label_of_into(flag,&mutout.tail(8))?;"),
        "a text is written into the room a text buffer has left:\n{text}"
    );
}

/// The units a program of this file is built of: the callees and the callers
/// that call them, each generated on Rust and written as a module of its
/// file's name under `crate_dir`. Answers each module with the function it
/// declares.
fn rust_modules(crate_dir: &Path) -> Vec<(String, String)> {
    let callers = [
        ("frame.scxml", frame()),
        ("tagged.scxml", tagged()),
        ("tight.scxml", tight(true)),
        ("holds_overfull.scxml", holds_overfull()),
        ("checked_frame.scxml", checked_frame(true)),
    ];
    let dir = staged(&callers);
    let mut modules = Vec::new();
    for name in callees()
        .iter()
        .map(|(name, _)| *name)
        .chain(callers.iter().map(|(name, _)| *name))
    {
        let (file, text) = rust_unit(&dir.path().join(name));
        std::fs::write(crate_dir.join(&file), &text).expect("write the unit");
        modules.push((file.trim_end_matches(".rs").to_string(), function_of(&text)));
    }
    modules
}

/// `module::function` for the unit `module` of `modules`.
fn call_of(modules: &[(String, String)], module: &str) -> String {
    let (_, function) = modules
        .iter()
        .find(|(name, _)| name == module)
        .unwrap_or_else(|| panic!("no unit {module}: {modules:?}"));
    format!("{module}::{function}")
}

/// The units compile with every warning an error, and a program of them runs
/// the callers: a frame is the bytes of its parts in order, in storage held in
/// the value and on the heap, and built again it replaces what the destination
/// held, its call answering nothing since every append of it is proven; a text
/// is the literal and the callee's text; a third number that is handed a room
/// of two bytes fails the caller that declares `may-fail` (D4), the body of a
/// callee whose own appends are proven answering the capacity failure of that
/// room, and so does a callee that passes its own bound of 2 in a buffer with
/// room for sixteen, which takes the two bytes of one that keeps it; a
/// `may-fail` callee's failure is the caller's (D5). Turns red where the room
/// handed is not the smaller of the callee's bound and what the buffer has
/// left (`BoundedList::tail`, `sce-portable-bytes`), where the callee is
/// handed the whole buffer and empties it, or where a body whose appends are
/// proven of its whole bound reads an append into a smaller room as proven
/// (`rust_appended`, `sce-build/crates/emit/src/forge/generator.rs`): the program stops
/// there instead of answering the failure.
#[test]
fn the_rust_of_a_frame_built_of_its_parts_compiles_and_runs() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run generated algorithms that append what another returns",
    ) else {
        return;
    };
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let modules = rust_modules(crate_dir.path());
    let declared: String = modules
        .iter()
        .map(|(module, _)| format!("pub mod {module};\n"))
        .collect();
    let frame = call_of(&modules, "frame");
    let tagged = call_of(&modules, "tagged");
    let tight = call_of(&modules, "tight");
    let holds_overfull = call_of(&modules, "holds_overfull");
    let checked_frame = call_of(&modules, "checked_frame");
    let body = format!(
        "\x20   let some = [1u8, 2, 3, 4, b's', b'o', b'm', b'e', 1, 2, 3, 4];\n\
         \x20   let none = [1u8, 2, 3, 4, b'n', b'o', b'n', b'e', 1, 2, 3, 4];\n\
         \x20   let mut inline = SceBytes::<24, Inline>::new();\n\
         \x20   {frame}(0x0403_0201, 1, &mut inline);\n\
         \x20   assert_eq!(inline.as_slice(), &some[..]);\n\
         \x20   {frame}(0x0403_0201, 0, &mut inline);\n\
         \x20   assert_eq!(inline.as_slice(), &none[..]);\n\
         \x20   let mut heap = SceBytes::<24, Heap>::new();\n\
         \x20   {frame}(0x0403_0201, 1, &mut heap);\n\
         \x20   assert_eq!(heap.as_slice(), &some[..]);\n\
         \x20   let mut text = SceString::<12, Inline>::new();\n\
         \x20   {tagged}(1, &mut text).expect(\"the text fits\");\n\
         \x20   assert_eq!(text.as_str(), \"n=some\");\n\
         \x20   let mut short = SceBytes::<10, Inline>::new();\n\
         \x20   assert!({tight}(7, &mut short).is_err(), \"a room of two bytes\");\n\
         \x20   let mut roomy = SceBytes::<16, Inline>::new();\n\
         \x20   {holds_overfull}(2, &mut roomy).expect(\"two bytes are the callee's bound\");\n\
         \x20   assert_eq!(roomy.as_slice(), &[7u8, 7][..]);\n\
         \x20   assert!(\n\
         \x20       {holds_overfull}(3, &mut roomy).is_err(),\n\
         \x20       \"a callee past its own bound\"\n\
         \x20   );\n\
         \x20   let mut checked = SceBytes::<16, Inline>::new();\n\
         \x20   {checked_frame}(7, &mut checked).expect(\"7 is below 1000\");\n\
         \x20   assert_eq!(checked.as_slice(), &[7u8, 7][..]);\n\
         \x20   assert!({checked_frame}(1000, &mut checked).is_err(), \"1000 is refused\");\n"
    );
    compiles_and_runs(
        &rustc,
        crate_dir.path(),
        &declared,
        "use sce_forge_runtime::portable::{Heap, Inline, SceBytes, SceString};",
        &body,
        "a caller does not answer what its parts make",
    );
}

/// The same units compile in a crate that is `#![no_std]` and links no
/// allocator, against the runtime built with no feature (the tier with no
/// heap): the room a callee writes is the caller's own storage, so nothing of
/// the call reaches an allocator. A function of the crate builds a frame in
/// storage held in the value, so the callers are compiled for that storage and
/// not only read. Turns red where the lowering holds the callee's value in a
/// heap value, or where `Destination` needs the `alloc` feature.
#[test]
fn the_rust_of_the_call_compiles_with_no_allocator() {
    if sce_build::toolchain::require_any_or_skip(
        &["cargo"],
        "compile generated algorithms that append what another returns with no allocator",
    )
    .is_none()
    {
        return;
    }
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let src = scratch.path().join("src");
    std::fs::create_dir_all(&src).expect("create the crate's sources");
    let modules = rust_modules(&src);
    let declared: String = modules
        .iter()
        .map(|(module, _)| format!("pub mod {module};\n"))
        .collect();
    let frame = call_of(&modules, "frame");
    let tagged = call_of(&modules, "tagged");
    std::fs::write(
        src.join("lib.rs"),
        format!(
            "#![no_std]\n\
             #![allow(dead_code)]\n\
             {declared}\n\
             use sce_forge_runtime::portable::{{CapacityExceeded, Inline, SceBytes, SceString}};\n\
             pub fn framed(id: u32, flag: u8) -> Result<usize, CapacityExceeded> {{\n\
             \x20   let mut out = SceBytes::<24, Inline>::new();\n\
             \x20   {frame}(id, flag, &mut out);\n\
             \x20   let mut text = SceString::<12, Inline>::new();\n\
             \x20   {tagged}(flag, &mut text)?;\n\
             \x20   Ok(out.as_slice().len() + text.as_str().len())\n\
             }}\n"
        ),
    )
    .expect("write the crate root");
    let root = repo_root();
    std::fs::write(
        scratch.path().join("Cargo.toml"),
        format!(
            "[package]\n\
             name = \"sce-buffer-call-no-alloc\"\n\
             version = \"0.0.0\"\n\
             edition = \"2021\"\n\
             publish = false\n\
             \n\
             [lib]\n\
             path = \"src/lib.rs\"\n\
             \n\
             [dependencies]\n\
             sce-forge-runtime = {{ path = {forge:?}, default-features = false }}\n\
             \n\
             # Declared and left off, so a unit's `cfg(feature = \"alloc\")` names a\n\
             # feature the crate has.\n\
             [features]\n\
             alloc = [\"sce-forge-runtime/alloc\"]\n\
             \n\
             [workspace]\n",
            forge = root.join("backends/rust/forge-runtime").to_string_lossy(),
        ),
    )
    .expect("write Cargo.toml");
    let manifest = scratch.path().join("Cargo.toml");
    let target = scratch.path().join("target");
    let built = common::run_cargo_offline_first(scratch.path(), || {
        let mut cmd = Command::new("cargo");
        cmd.arg("build")
            .arg("--manifest-path")
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", &target);
        cmd
    });
    assert!(
        built.output.status.success(),
        "the units do not compile with no allocator:\n{}",
        String::from_utf8_lossy(&built.output.stderr)
    );
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The words a route that lowers no such call refuses an algorithm by.
fn unlowered_on(route: Route) -> String {
    format!(
        "{} does not lower a call of an algorithm that returns a text or a byte string yet",
        route.name()
    )
}

/// D7: a frame built of what other algorithms return stands on every route,
/// and each route that lowers no such call refuses it by name at its first
/// call, naming the callee; a route that lowers it generates the algorithm.
/// Turns red where `buffer_call::reject_in_unsupported_lang` or
/// `buffer_call::reject_in_interpreter` is not asked before the body is
/// typed, or where a lane joins `ALGORITHM_BUFFER_CALL_BACKENDS` and does not
/// generate the algorithm.
#[test]
fn a_route_that_lowers_no_such_call_refuses_the_algorithm_by_name() {
    let text = frame();
    let dir = staged(&[("frame.scxml", text.clone())]);
    let path = dir.path().join("frame.scxml");
    let line = line_of(&text, r#"expr="U32(id)""#);
    let mut failures = Vec::new();
    for route in routes() {
        match (route.lowers(), route.first_said(&path)) {
            (true, None) => {}
            (true, Some(said)) => failures.push(format!("{route:?}: refused: {}", said.message)),
            (false, None) => failures.push(format!("{route:?}: the call is lowered")),
            (false, Some(said)) => {
                if said.code != DiagnosticCode::GenerateUnsupportedFeature
                    || !said.message.contains(&unlowered_on(route))
                    || !said.message.contains("a byte string `U32` returns")
                {
                    failures.push(format!(
                        "{route:?}: not refused by name at the call: {:?} {}",
                        said.code, said.message
                    ));
                }
                let at = said.location.as_ref().and_then(|location| location.line);
                if at != Some(line) {
                    failures.push(format!(
                        "{route:?}: refused at line {at:?}, not at the call on line {line}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        routes().into_iter().any(Route::lowers),
        "no route lowers the call, so none was held to generating the frame"
    );
}

/// D2: the call stands only as the whole value appended to a byte buffer or a
/// text buffer. Read as an operand, handed as an argument, appended to a list,
/// held in a local, assigned, or made by a statement that drops it, it is
/// refused where it is written, naming the callee and the place it stands.
/// Turns red where a position of `buffer_call::Walk` admits the call, or where
/// the judgment is not asked before the body is typed.
#[test]
fn the_call_stands_only_as_the_whole_value_appended_to_a_buffer() {
    let bytes_rule = "it stands only as the whole value appended to a byte buffer,";
    let text_rule = "it stands only as the whole value appended to a text buffer or a byte buffer,";
    let cases = [
        (
            "measured",
            r#"    <sce:var name="n" type="uint32" init="len(U32(id))"/>"#,
            "len(U32(id))",
            "`U32(",
            bytes_rule,
        ),
        (
            "compared in a condition",
            r#"    <sce:if cond="Label(flag) === 'some'">
      <sce:append target="out" expr="flag"/>
    </sce:if>"#,
            "Label(flag) ===",
            "`Label(",
            text_rule,
        ),
        (
            "indexed",
            r#"    <sce:append target="out" expr="U32(id)[0]"/>"#,
            "U32(id)[0]",
            "`U32(",
            bytes_rule,
        ),
        (
            "joined to a text",
            r#"    <sce:append target="out" expr="Label(flag) + '!'"/>"#,
            "Label(flag) +",
            "`Label(",
            text_rule,
        ),
        (
            "held in a local",
            r#"    <sce:var name="held" type="string[8]" init="Label(flag)"/>"#,
            r#"init="Label(flag)""#,
            "`Label(",
            text_rule,
        ),
        (
            "assigned to a local",
            r#"    <sce:var name="held" type="string[8]" init="''"/>
    <sce:assign target="held" expr="Label(flag)"/>"#,
            "<sce:assign",
            "`Label(",
            text_rule,
        ),
        (
            "appended to a list",
            r#"    <sce:var name="items" type="list&lt;uint8&gt;[8]"/>
    <sce:append target="items" expr="U32(id)"/>"#,
            r#"target="items" expr="U32(id)""#,
            "`U32(",
            bytes_rule,
        ),
        (
            "made by a statement",
            r#"    <sce:call target="U32" args="id"/>"#,
            "<sce:call",
            "`U32(",
            bytes_rule,
        ),
        (
            "made by a statement that names the callee's document",
            r#"    <sce:call target="U32.u32_bytes" args="id"/>"#,
            "<sce:call",
            "`U32(",
            bytes_rule,
        ),
        (
            "an argument of a call that stands",
            r#"    <sce:append target="out" expr="U32(len(Label(flag)))"/>"#,
            "U32(len(",
            "`Label(",
            text_rule,
        ),
    ];
    let mut failures = Vec::new();
    for (what, body, written, callee, rule) in cases {
        let text = placed(body);
        let said = rust_said("placed", &text);
        if said.code != DiagnosticCode::ExpressionUnsupportedConstruct
            || !said.message.contains(callee)
            || !said.message.contains(rule)
        {
            failures.push(format!("{what}: {:?}: {}", said.code, said.message));
        }
        let at = said.location.as_ref().and_then(|location| location.line);
        if at != Some(line_of(&text, written)) {
            failures.push(format!("{what}: refused at line {at:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// D2: a text another algorithm returns is no value an `<sce:return>` returns.
#[test]
fn the_call_is_no_value_a_return_returns() {
    let text = algorithm(
        "returned",
        LABEL,
        &takes(&[FLAG], "string[8]", false),
        r#"    <sce:return expr="Label(flag)"/>"#,
    );
    let said = rust_said("returned", &text);
    assert_eq!(
        said.code,
        DiagnosticCode::ExpressionUnsupportedConstruct,
        "{}",
        said.message
    );
    assert!(
        said.message
            .contains("it stands only as the whole value appended to a text buffer"),
        "{}",
        said.message
    );
}

/// D7: where the call stands is judged where the document is read, so a call
/// read as an operand is refused by the same rule on every route, a lane that
/// lowers the call and one that does not alike. Turns red where the placement
/// is judged in a lane's own lowering.
#[test]
fn a_misplaced_call_is_refused_alike_on_every_route() {
    let text = placed(r#"    <sce:var name="n" type="uint32" init="len(U32(id))"/>"#);
    let dir = staged(&[("placed.scxml", text.clone())]);
    let path = dir.path().join("placed.scxml");
    let line = line_of(&text, "len(U32(id))");
    let mut failures = Vec::new();
    for route in routes() {
        match route.first_said(&path) {
            Some(said) => {
                let at = said.location.as_ref().and_then(|location| location.line);
                if said.code != DiagnosticCode::ExpressionUnsupportedConstruct
                    || !said
                        .message
                        .contains("it stands only as the whole value appended to")
                    || at != Some(line)
                {
                    failures.push(format!(
                        "{route:?}: {:?} at line {at:?}: {}",
                        said.code, said.message
                    ));
                }
            }
            None => failures.push(format!("{route:?}: the call was admitted")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// D2: a byte string appended to a text buffer is the type mismatch it is for
/// any byte string, reported at the call with what a text buffer takes. Turns
/// red where the judgment admits a byte string a callee returns into a text
/// buffer.
#[test]
fn a_byte_string_a_call_returns_is_no_text() {
    let text = algorithm(
        "mistyped",
        U32,
        &takes(&[ID], "string[12]", false),
        r#"    <sce:var name="out" type="string[12]"/>
    <sce:append target="out" expr="U32(id)"/>
    <sce:return expr="out"/>"#,
    );
    let said = rust_said("mistyped", &text);
    assert_eq!(
        said.code,
        DiagnosticCode::AlgorithmAppendTypeMismatch,
        "{}",
        said.message
    );
    assert_eq!(said.actual.as_deref(), Some("U32(id)"), "{}", said.message);
    assert_eq!(
        said.location.as_ref().and_then(|location| location.line),
        Some(line_of(&text, "U32(id)"))
    );
}

/// The call takes as many arguments as its callee declares parameters. Turns
/// red where the judgment leaves the count to the lowering.
#[test]
fn the_call_takes_as_many_arguments_as_its_callee_declares() {
    for body in [
        r#"    <sce:append target="out" expr="U32(id, id)"/>"#,
        r#"    <sce:append target="out" expr="U32()"/>"#,
    ] {
        let said = rust_said("placed", &placed(body));
        assert_eq!(
            said.code,
            DiagnosticCode::AlgorithmCallArgCountMismatch,
            "{body}: {}",
            said.message
        );
    }
}

/// D5: a callee that declares `may-fail` is called only from a body that
/// declares it, where its failure has a caller: refused at the call in a body
/// that does not, on every route alike, and lowered on Rust in one that does,
/// the failure passed on as the body's own. Turns red where the judgment
/// admits the call into a body that receives no failure.
#[test]
fn a_callee_that_can_fail_is_called_only_where_its_failure_is_received() {
    let refused = checked_frame(false);
    let dir = staged(&[("checked_frame.scxml", refused.clone())]);
    let path = dir.path().join("checked_frame.scxml");
    let line = line_of(&refused, "Checked(id)");
    let mut failures = Vec::new();
    for route in routes() {
        match route.first_said(&path) {
            Some(said) => {
                let at = said.location.as_ref().and_then(|location| location.line);
                if said.code != DiagnosticCode::ExpressionUnsupportedConstruct
                    || !said.message.contains("`Checked`, which declares may-fail")
                    || at != Some(line)
                {
                    failures.push(format!(
                        "{route:?}: {:?} at line {at:?}: {}",
                        said.code, said.message
                    ));
                }
            }
            None => failures.push(format!("{route:?}: the call was admitted")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    let dir = staged(&[("checked_frame.scxml", checked_frame(true))]);
    let (_, text) = rust_unit(&dir.path().join("checked_frame.scxml"));
    let code = compact(&text);
    assert_eq!(
        code.matches("checked_bytes_into(id,&mutout.tail(8))?;")
            .count(),
        2,
        "the callee's failure is passed on where the call is made:\n{text}"
    );
}

/// SCE_FORGE.md §4.12 with D4: a call appended whole can add the bound its
/// callee's return states, so a body that declares no `may-fail` is proven
/// only where those bounds keep its buffer within its own. Three numbers of
/// at most 8 bytes in a buffer of 10 are refused at the second append, the
/// first that can pass it, by `algorithm/append-past-capacity`; the same body
/// declaring `may-fail` is generated, each call handed the room left. Turns
/// red where the proof reads no bound of a call (`text_bound::called_bound`,
/// read by `int_ranges::appended_length`): the first append is then the one
/// refused, of a length nothing bounds, and no caller that declares no
/// failure is ever proven.
#[test]
fn a_caller_that_declares_no_failure_is_held_to_the_bounds_its_callees_return() {
    let refused = tight(false);
    let said = rust_said("tight", &refused);
    assert_eq!(
        said.code,
        DiagnosticCode::AlgorithmAppendPastCapacity,
        "{}",
        said.message
    );
    assert!(
        said.message.contains(
            "the append of `U32(id)` to `out` is not proven to keep it within its 10 bytes \
             (it can reach 16 bytes)"
        ),
        "{}",
        said.message
    );
    let second = refused
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(r#"expr="U32(id)""#))
        .map(|(index, _)| u32::try_from(index + 1).expect("a short text"))
        .nth(1);
    assert_eq!(
        said.location.as_ref().and_then(|location| location.line),
        second,
        "{}",
        said.message
    );

    let dir = staged(&[("tight.scxml", tight(true))]);
    let (_, text) = rust_unit(&dir.path().join("tight.scxml"));
    assert_eq!(
        compact(&text)
            .matches("u32_bytes_into(id,&mutout.tail(8))?;")
            .count(),
        3,
        "a body that declares may-fail hands each call the room left:\n{text}"
    );
}

/// The bytes of a number of any unsigned width, as many as the width has and
/// the least significant first: a generic over the width, as a serializer's
/// writer of a fixed-width number is. Its body builds the bytes in a buffer
/// and returns the buffer by its name.
fn unsigned_bytes() -> String {
    algorithm(
        "unsigned_bytes",
        r#"  <sce:type-param name="W" of="unsigned"/>"#,
        r#"    <sce:param name="value" type="$W"/>
    <sce:return type="bytes[8]"/>"#,
        r#"    <sce:var name="out" type="bytes[8]"/>
    <sce:var name="k" type="uint32" init="0"/>
    <sce:while cond="k &lt; _x.types.$W.bits / 8" max-iter="8">
      <sce:var name="b" type="uint8" init="(value &gt;&gt; (8 * k)) &amp; 255"/>
      <sce:append target="out" expr="b"/>
      <sce:assign target="k" expr="k + 1"/>
    </sce:while>
    <sce:return expr="out"/>"#,
    )
}

/// A text as a serializer writes it: the count of its bytes in two bytes, the
/// low one first, and its UTF-8 bytes. A generic over the bound of the text it
/// takes, whose return is at most ten bytes more.
fn text_bytes() -> String {
    algorithm(
        "text_bytes",
        r#"  <sce:bound-param name="M"/>"#,
        r#"    <sce:param name="text" type="string[$M]"/>
    <sce:return type="bytes[$M + 10]"/>"#,
        r#"    <sce:var name="out" type="bytes[$M + 10]"/>
    <sce:var name="n" type="uint32" init="len(text)"/>
    <sce:var name="low" type="uint8" init="n &amp; 255"/>
    <sce:append target="out" expr="low"/>
    <sce:var name="high" type="uint8" init="(n &gt;&gt; 8) &amp; 255"/>
    <sce:append target="out" expr="high"/>
    <sce:append target="out" expr="text"/>
    <sce:return expr="out"/>"#,
    )
}

/// The bytes of a record of a number, a port and a name, each field's bytes
/// the value of the instance of a generic that writes a field of its type.
fn record_bytes() -> String {
    algorithm(
        "record_bytes",
        r#"  <sce:import kind="algorithm" src="unsigned_bytes.scxml" as="Wide">
    <sce:type-arg name="W" type="uint32"/>
  </sce:import>
  <sce:import kind="algorithm" src="unsigned_bytes.scxml" as="Narrow">
    <sce:type-arg name="W" type="uint16"/>
  </sce:import>
  <sce:import kind="algorithm" src="text_bytes.scxml" as="Text">
    <sce:bound-arg name="M" bound="12"/>
  </sce:import>"#,
        r#"    <sce:param name="id" type="uint32"/>
    <sce:param name="port" type="uint16"/>
    <sce:param name="name" type="string[12]"/>
    <sce:return type="bytes[38]"/>"#,
        r#"    <sce:var name="out" type="bytes[38]"/>
    <sce:append target="out" expr="Wide(id)"/>
    <sce:append target="out" expr="Narrow(port)"/>
    <sce:append target="out" expr="Text(name)"/>
    <sce:return expr="out"/>"#,
    )
}

/// The generics and their importer, written into one directory.
fn record_documents() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in [
        ("unsigned_bytes.scxml", unsigned_bytes()),
        ("text_bytes.scxml", text_bytes()),
        ("record_bytes.scxml", record_bytes()),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

/// The Rust unit of the instance of the generic at `path` under the arguments
/// `types` (`NAME=type`) and `bounds` (`NAME=number`), generated as
/// `sce-codegen generate --type-arg --bound-arg` generates it: its file name
/// and its text. An instance's unit is the one file its generation writes
/// that declares a function.
fn instance_unit(path: &Path, types: &[&str], bounds: &[&str]) -> (String, String) {
    let owned =
        |flags: &[&str]| -> Vec<String> { flags.iter().map(|flag| (*flag).to_string()).collect() };
    let arguments = type_param::arguments_from_flags(&owned(types), &owned(bounds), &[])
        .expect("the arguments of an instance");
    let output = {
        let _arguments = type_param::scope(&arguments);
        compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| {
                panic!(
                    "{} at {types:?} {bounds:?} does not generate on Rust: {}",
                    path.display(),
                    e.error
                )
            })
    };
    let files: Vec<String> = output.files.iter().map(|(file, _)| file.clone()).collect();
    output
        .files
        .into_iter()
        .find(|(file, text)| file.ends_with(".rs") && text.contains("pub fn "))
        .unwrap_or_else(|| {
            panic!(
                "{}: no Rust unit of the instance: {files:?}",
                path.display()
            )
        })
}

/// D9: a generic is called as its instances. The caller hands each instance's
/// body the room of the bound the instance's return evaluates to: 8 for the
/// number's bytes at either width, and 22 for the text of at most 12 bytes,
/// `$M + 10` at 12. Turns red where the bound a call hands is read from the
/// generic and not from the instance (`ReturnedBuffer::of`,
/// `sce-build/src/forge/buffer_call.rs`).
#[test]
fn an_instance_of_a_generic_is_handed_the_room_of_its_own_bound() {
    let dir = record_documents();
    let (_, text) = rust_unit(&dir.path().join("record_bytes.scxml"));
    let code = compact(&text);
    for held in [
        "_into(id,&mutout.tail(8))?;",
        "_into(port,&mutout.tail(8))?;",
        "&mutout.tail(22))?;",
    ] {
        assert!(code.contains(held), "no `{held}` in the caller:\n{text}");
    }
    assert!(
        !text.contains("$W") && !text.contains("$M"),
        "no parameter of a generic is left in the caller:\n{text}"
    );
}

/// The instances and their caller compile with every warning an error, and a
/// program of them writes a record as its fields: the number's four bytes, the
/// port's two, the count of the name's bytes in two bytes and the name. The
/// record's 38 bytes hold the bounds its three instances return, 8, 8 and 22,
/// so every append of it is proven and its call answers nothing. Turns red
/// where the caller names an instance's body by another symbol than the
/// instance's unit declares, or where the proof reads the bound of a call
/// from the generic and not from the instance.
#[test]
fn the_rust_of_a_record_written_by_instances_compiles_and_runs() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run a generated algorithm that appends what instances return",
    ) else {
        return;
    };
    let dir = record_documents();
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let unsigned = dir.path().join("unsigned_bytes.scxml");
    let units = [
        instance_unit(&unsigned, &["W=uint32"], &[]),
        instance_unit(&unsigned, &["W=uint16"], &[]),
        instance_unit(&dir.path().join("text_bytes.scxml"), &[], &["M=12"]),
        rust_unit(&dir.path().join("record_bytes.scxml")),
    ];
    let declared: String = units
        .iter()
        .map(|(file, _)| format!("pub mod {};\n", file.trim_end_matches(".rs")))
        .collect();
    for (file, text) in &units {
        std::fs::write(crate_dir.path().join(file), text).expect("write the unit");
    }
    let record = format!("record_bytes::{}", function_of(&units[3].1));
    let body = format!(
        "\x20   let mut out = SceBytes::<38, Inline>::new();\n\
         \x20   {record}(0x0403_0201, 0x0605, \"ab\", &mut out);\n\
         \x20   assert_eq!(out.as_slice(), &[1u8, 2, 3, 4, 5, 6, 2, 0, b'a', b'b'][..]);\n"
    );
    compiles_and_runs(
        &rustc,
        crate_dir.path(),
        &declared,
        "use sce_forge_runtime::portable::{Inline, SceBytes};",
        &body,
        "the record is not written as its fields",
    );
}

/// A generic over the type of a number returns the buffer its body builds, by
/// its name, as any body that builds one does: the check once judges it at
/// each width (docs/adr/0166, D4) and lands nothing of the return, and each
/// instance is a unit whose body writes into what its caller hands it. A
/// program of the four instances writes as many bytes as each width has, the
/// least significant first, each call answering nothing: the loop's guard on
/// the width holds every append of an instance within its 8 bytes
/// (SCE_FORGE.md §4.12). Turns red where the check once lands a return
/// that names a buffer as a value (`land_values`,
/// `sce-build/src/forge/check_once.rs`).
#[test]
fn an_instance_at_each_width_returns_the_buffer_its_body_builds() {
    let dir = record_documents();
    let unsigned = dir.path().join("unsigned_bytes.scxml");
    let units = ["W=uint8", "W=uint16", "W=uint32", "W=uint64"]
        .map(|width| instance_unit(&unsigned, &[width], &[]));
    for (file, text) in &units {
        let body = format!("pub fn {}_into<", function_of(text));
        assert!(
            text.contains(&body),
            "{file}: no body over a destination:\n{text}"
        );
    }

    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run the instances of a generic that returns the buffer it builds",
    ) else {
        return;
    };
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    for (file, text) in &units {
        std::fs::write(crate_dir.path().join(file), text).expect("write the unit");
    }
    let declared: String = units
        .iter()
        .map(|(file, _)| format!("pub mod {};\n", file.trim_end_matches(".rs")))
        .collect();
    let [byte, short, word, long] = units
        .map(|(file, text)| format!("{}::{}", file.trim_end_matches(".rs"), function_of(&text)));
    let body = format!(
        "\x20   let mut out = SceBytes::<8, Inline>::new();\n\
         \x20   {byte}(0x01, &mut out);\n\
         \x20   assert_eq!(out.as_slice(), &[1u8][..]);\n\
         \x20   {short}(0x0201, &mut out);\n\
         \x20   assert_eq!(out.as_slice(), &[1u8, 2][..]);\n\
         \x20   {word}(0x0403_0201, &mut out);\n\
         \x20   assert_eq!(out.as_slice(), &[1u8, 2, 3, 4][..]);\n\
         \x20   {long}(0x0807_0605_0403_0201, &mut out);\n\
         \x20   assert_eq!(out.as_slice(), &[1u8, 2, 3, 4, 5, 6, 7, 8][..]);\n"
    );
    compiles_and_runs(
        &rustc,
        crate_dir.path(),
        &declared,
        "use sce_forge_runtime::portable::{Inline, SceBytes};",
        &body,
        "an instance does not write as many bytes as its width has",
    );
}

/// A transform that reads the text [`label_of`] returns as the value of an
/// output.
const LABELLING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="labelling">
  <sce:import kind="algorithm" src="label_of.scxml" as="Label"/>
  <datamodel>
    <data id="flag" sce:type="uint8" sce:direction="in"/>
    <data id="label" sce:type="string" sce:direction="out" expr="Label(flag)"/>
  </datamodel>
</scxml>
"#;

/// A condition that compares the text [`label_of`] returns.
const CHECKING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="condition" name="checking">
  <sce:import kind="algorithm" src="label_of.scxml" as="Label"/>
  <datamodel>
    <data id="flag" sce:type="uint8" sce:direction="in"/>
    <data id="result" sce:type="bool" sce:direction="out" expr="Label(flag) === 'on'"/>
  </datamodel>
</scxml>
"#;

/// A validator whose rule compares the text [`label_of`] returns.
const VALIDATING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="validator" name="validating">
  <sce:import kind="algorithm" src="label_of.scxml" as="Label"/>
  <datamodel>
    <data id="flag" sce:type="uint8" sce:direction="in"/>
    <data id="valid" sce:type="bool" sce:direction="out"
          sce:plausibility="Label(flag) === 'on'"/>
  </datamodel>
</scxml>
"#;

/// The lane of `language` refuses a transform, a condition and a validator
/// that call [`label_of`], each by the callee's name, its return and what
/// `says` lists. A Swift validator composes no algorithm at all, and is refused
/// by the import that names one before any call is judged.
fn no_other_document_calls_label_of(language: Language, says: &[&str]) {
    for (name, text) in [
        ("labelling", LABELLING),
        ("checking", CHECKING),
        ("validating", VALIDATING),
    ] {
        let said = lane_said(language, name, text);
        if (language, name) == (Language::Swift, "validating") {
            assert_eq!(
                said.code,
                DiagnosticCode::GenerateUnsupportedFeature,
                "{name}: {}",
                said.message
            );
            assert!(
                said.message.contains(
                    "an import of algorithm that a validator composes has no Swift lowering yet"
                ),
                "{name}: {}",
                said.message
            );
            continue;
        }
        assert_eq!(
            said.code,
            DiagnosticCode::ExpressionUnsupportedConstruct,
            "{name}: {}",
            said.message
        );
        for piece in ["`Label`", "returns string[8], "].iter().chain(says) {
            assert!(
                said.message.contains(piece),
                "{name}: no `{piece}`: {}",
                said.message
            );
        }
    }
}

/// A document that is no algorithm declares no buffer, the one place a Rust
/// algorithm's text is written by a call, so the call of one from a transform, a
/// condition or a validator is refused on Rust by the return, naming where such
/// a call stands. Turns red where an import's `destination_only` is not read by
/// the documents that are no algorithm (`insert_stateless_imports`,
/// `sce-build/src/forge/type_ctx.rs`).
#[test]
fn a_document_that_is_no_algorithm_cannot_call_one_on_rust() {
    no_other_document_calls_label_of(
        Language::Rust,
        &[
            "which it writes into a destination its caller holds",
            "on Rust an algorithm's body alone hands it one",
        ],
    );
}

/// A transform that reads the byte string [`u32_bytes`] returns as the value of
/// an output.
const FRAMING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="framing">
  <sce:import kind="algorithm" src="u32_bytes.scxml" as="U32"/>
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="frame" sce:type="bytes" sce:direction="out" expr="U32(id)"/>
  </datamodel>
</scxml>
"#;

/// A transform that measures the byte string [`u32_bytes`] returns.
const MEASURING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="transform" name="measuring">
  <sce:import kind="algorithm" src="u32_bytes.scxml" as="U32"/>
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="size" sce:type="uint32" sce:direction="out" expr="len(U32(id))"/>
  </datamodel>
</scxml>
"#;

/// A C11 algorithm writes a text and a byte string into a destination its caller
/// holds (docs/adr/0082; docs/adr/0184, D1), which no document that is no
/// algorithm holds one of: the call is refused by the return. Turns red where
/// the call is generated, which hands the function no destination and does not
/// compile.
#[test]
fn a_document_that_is_no_algorithm_cannot_call_one_on_c11() {
    let refused = [
        "which it writes into a destination its caller holds",
        "on C11 no document that is no algorithm hands it one",
    ];
    no_other_document_calls_label_of(Language::C11, &refused);
    let said = lane_said(Language::C11, "measuring", MEASURING);
    assert_eq!(
        said.code,
        DiagnosticCode::ExpressionUnsupportedConstruct,
        "{}",
        said.message
    );
    for piece in ["`U32`", "returns bytes[8], "].iter().chain(&refused) {
        assert!(
            said.message.contains(piece),
            "no `{piece}`: {}",
            said.message
        );
    }
}

/// An algorithm of these lanes answers a text beside the failure of one past its
/// bound (docs/adr/0184, D1), and a document that is no algorithm receives no
/// failure: the call of one from a transform, a condition or a validator is
/// refused by the return, on each lane by its name. Turns red where the call is
/// generated (`destination_only`, `sce-build/crates/emit/src/lib.rs`), whose
/// value is a result, a pair, or a call that raises, and no text.
#[test]
fn a_document_that_is_no_algorithm_takes_no_text_of_one() {
    for language in [
        Language::Cpp,
        Language::Go,
        Language::Kotlin,
        Language::Python,
        Language::Swift,
    ] {
        let named = match language {
            Language::Cpp => "on C++",
            Language::Go => "on Go",
            Language::Kotlin => "on Kotlin",
            Language::Python => "on Python",
            Language::Swift => "on Swift",
            Language::Rust | Language::C11 => unreachable!("no lane of the list"),
        };
        no_other_document_calls_label_of(
            language,
            &[
                "and answers a text past that bound as a failure",
                named,
                "no document that is no algorithm receives one",
            ],
        );
    }
}

/// A C++ algorithm answers a byte string by value, in the storage it builds it
/// in, and a transform that calls one copies it into the `std::vector` it holds
/// a byte string in. Turns red where the value is handed on as it is held.
#[test]
fn a_cpp_transform_copies_the_byte_string_an_algorithm_answers() {
    let dir = staged(&[("framing.scxml", FRAMING.to_string())]);
    let output = compile_forge_file(
        &dir.path().join("framing.scxml"),
        Language::Cpp,
        &[],
        &options_for(Language::Cpp),
    )
    .unwrap_or_else(|refused| panic!("C++ refuses the transform: {}", refused.error));
    let code: String = output.files.iter().map(|(_, text)| compact(text)).collect();
    assert!(
        code.contains("std::vector<std::uint8_t>(sceBytes.begin(),sceBytes.end());}("),
        "the byte string is handed on as the algorithm holds it:\n{code}"
    );
}
