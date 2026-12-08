// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A statechart calls an operation of a seam it imports (docs/adr/0170, the
//! amendment of order step 6): `<invoke type="sce:seam" sce:operation>` is
//! judged against the operation's signature where it is written, its request
//! and completion are records the build derives of the operation, and the Rust,
//! C11 and C++ lanes call a seam.
//!
//! # What is held
//!
//! - A call of an operation of value parameters and a value result is read, its
//!   `<param>` typed by its parameter and `_event.data.result` by the result, and
//!   the Rust machine is written (items 2 and 4).
//! - Each shape a call cannot have, and each name it cannot give, is refused as
//!   `validation/seam-call` on the call (item 3).
//! - An import of a seam under another data model than `sce-static` is refused
//!   (item 1).
//! - Every lane but Rust, C11 and C++, the Interpreter among them, refuses a
//!   statechart that imports a seam by name (item 11).
//! - The C++ machine calls the operation through the entry the seam's C11
//!   header declares over its checked call, which the machine declares itself,
//!   in the header's own text, under C linkage: each argument handed over in
//!   the form the entry takes it, the checked caller asked of the host by the
//!   import's alias, the answer checked against the machine's own types, and
//!   the result or the breach delivered as the start's completion; an action
//!   raises the breach on the internal queue and ends its block (the amendment
//!   for a C++ machine that calls a seam).
//! - The C11 machine calls the operation through the checked caller its host's
//!   table answers for the seam, each argument handed in the type the seam's
//!   header takes it in, and queues the result or the breach itself; an action
//!   raises the breach on the internal queue and leaves its block (the
//!   amendment for a C11 machine that calls a seam).
//! - The Rust machine calls the operation through the checked caller its host
//!   answers for the seam, as the invocation starts, and delivers the result or
//!   the breach as the start's completion; no invoker is registered for the
//!   type, no exit cancels the call, and no recording host is written (items 6
//!   and 9).
//! - A call carries an enumeration as a parameter and as the result: the
//!   statechart imports it from the document the seam imports it from, holds it
//!   in its own type, and the Rust machine crosses a value into the seam's type
//!   and back; another document of the same name is refused as
//!   `validation/seam-call` naming both sources (the amendment for the first
//!   seam written above another, item 1).
//! - An `<sce:action>` of a statechart that imports a seam calls an operation of
//!   no result of one, each argument held to its parameter; the Rust machine
//!   calls it through the host's checked caller, raises the breach on its
//!   internal queue and ends the block, and its internal queue is sized for
//!   that breach. Each name and shape such an action cannot have is refused as
//!   `validation/seam-call`, each part of its name is held to the code
//!   identifier grammar, and a no_std Rust machine refuses the import (items 5
//!   and 8).
//! - A call carries a byte string and a text as a parameter and as the result,
//!   and converts nothing between the two; the Rust machine lends each to the
//!   seam in the seam's own type of it, and an action's argument is proved
//!   within its parameter's bound where it is written (the amendment for a
//!   call that carries a byte string and a text).
//! - A call carries the record an operation answers field by field, each
//!   field of the completion of the field's own type, and the Rust machine
//!   builds the completion from the record the seam answers (the amendment of
//!   2026-12-07).
//!
//! Each document is written beside the seam it imports, since an import resolves
//! through sibling files, the path the CLI takes. The accepted case comes first:
//! without it, every refusal below could be the document failing for a reason
//! of its own.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::standard_host::HostLane;
use sce_build::generator::Language;
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};
use tempfile::{tempdir, TempDir};

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A seam of one world call and five operations: `reserve`, of a value
/// parameter and a value result, within 500 microseconds; `release`, an effect
/// of no result; `label`, whose result is a byte string; `marks`, whose result
/// is a fixed array; and `count`, of no parameter.
const STOCK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="stock">
  <sce:world>
    <sce:call name="take" result="uint16">
      <sce:param name="wanted" type="uint16"/>
      <sce:ensure cond="result &lt;= wanted"/>
    </sce:call>
  </sce:world>
  <sce:operation name="reserve" result="uint16">
    <sce:param name="wanted" type="uint16"/>
    <sce:returns within="500us"/>
    <sce:require cond="wanted &gt; 0"/>
    <sce:ensure cond="result &lt;= wanted"/>
  </sce:operation>
  <sce:operation name="release">
    <sce:param name="count" type="uint16"/>
  </sce:operation>
  <sce:operation name="label" result="bytes[8]"/>
  <sce:operation name="marks" result="list&lt;uint8&gt;[2..2]"/>
  <sce:operation name="count" result="uint8"/>
</scxml>
"#;

/// The `<invoke>` attributes of the call every accepted case makes.
const RESERVE: &str = r#" type="sce:seam" id="reserve" sce:operation="stock.reserve""#;

/// The one `<param>` of [`RESERVE`].
const WANTED: &str = r#"
      <param name="wanted" expr="want"/>"#;

/// A `sce-static` statechart that imports [`STOCK`] as `stock` and, in its
/// state `asking`, makes the call `<invoke{invoke}>` of the children
/// `children`, taking the result of its completion into `got`.
fn caller(invoke: &str, children: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="stock.scxml" as="stock"/>
  <datamodel>
    <data id="want" sce:type="uint16" expr="3"/>
    <data id="got" sce:type="uint16" expr="0"/>
  </datamodel>
  <state id="asking">
    <invoke{invoke}>{children}
    </invoke>
    <transition event="done.invoke.reserve" target="granted">
      <assign location="got" expr="_event.data.result"/>
    </transition>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="granted"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#
    )
}

/// A `sce-static` statechart that imports [`STOCK`] as `stock` and runs
/// `action` as it enters its state `acting`, leaving it for `broken` or
/// `late` on the breach of a call.
fn actor(action: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="acting" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="stock.scxml" as="stock"/>
  <datamodel>
    <data id="want" sce:type="uint16" expr="3"/>
  </datamodel>
  <state id="acting">
    <onentry>
      {action}
    </onentry>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#
    )
}

/// The action every accepted case of [`actor`] runs: `stock.release`, an
/// operation of no result, given its one parameter.
const RELEASE: &str = r#"<sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="want"/></sce:action>"#;

/// The documents every case of [`caller`] and [`actor`] is written beside:
/// [`STOCK`] alone.
const BESIDE_STOCK: &[(&str, &str)] = &[("stock.scxml", STOCK)];

/// `doc` written as `caller.scxml` beside [`STOCK`], in a directory of its own.
fn written(doc: &str) -> (TempDir, PathBuf) {
    written_beside(BESIDE_STOCK, doc)
}

/// `doc` written as `caller.scxml` beside `siblings`, each a file name and its
/// text, in a directory of its own.
fn written_beside(siblings: &[(&str, &str)], doc: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write a sibling");
    }
    let path = dir.path().join("caller.scxml");
    std::fs::write(&path, doc).expect("write the caller");
    (dir, path)
}

/// `sce-codegen --error-format=json <args...> caller.scxml`, the document beside
/// the seam: whether it succeeded, and what it said.
fn run(args: &[&str], doc: &str) -> (bool, String) {
    run_beside(BESIDE_STOCK, args, doc)
}

/// [`run`] of `doc` written beside `siblings` ([`written_beside`]).
fn run_beside(siblings: &[(&str, &str)], args: &[&str], doc: &str) -> (bool, String) {
    let (dir, path) = written_beside(siblings, doc);
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    )
}

/// `sce-codegen generate -l rust` of `doc` beside the seam: every Rust file it
/// writes, joined, or what it said when it refused.
fn generated_rust(doc: &str) -> Result<String, String> {
    generated_rust_with(&[], doc)
}

/// [`generated_rust`] with the further options `options`.
fn generated_rust_with(options: &[&str], doc: &str) -> Result<String, String> {
    generated_rust_beside(BESIDE_STOCK, options, doc)
}

/// [`generated_rust_with`] of `doc` written beside `siblings`
/// ([`written_beside`]).
fn generated_rust_beside(
    siblings: &[(&str, &str)],
    options: &[&str],
    doc: &str,
) -> Result<String, String> {
    let (dir, path) = written_beside(siblings, doc);
    let out_dir = dir.path().join("out");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust"])
        .args(options)
        .arg("-o")
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout));
    }
    let mut code = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    Ok(code)
}

/// `sce-codegen generate -l c11` of `doc` written beside `siblings`
/// ([`written_beside`]): the header and the source of the machine `caller`,
/// joined, as the templates write them (the C11 lane runs no formatter), or
/// what it said when it refused.
fn generated_c11_beside(siblings: &[(&str, &str)], doc: &str) -> Result<String, String> {
    let (dir, path) = written_beside(siblings, doc);
    let out_dir = dir.path().join("out");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "c11"])
        .arg("-o")
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout));
    }
    let read =
        |name: &str| std::fs::read_to_string(out_dir.join(name)).expect("a file of the machine");
    Ok(read("caller_sm.h") + &read("caller_sm.c"))
}

/// `sce-codegen generate -l cpp --no-format` of `doc` written beside `siblings`
/// ([`written_beside`]): the header and the inline part of the machine
/// `caller`, joined, as the templates write them, so a statement stays on the
/// line it is written on; or what it said when it refused.
fn generated_cpp_beside(siblings: &[(&str, &str)], doc: &str) -> Result<String, String> {
    let (dir, path) = written_beside(siblings, doc);
    let out_dir = dir.path().join("out");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "cpp", "--no-format"])
        .arg("-o")
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout));
    }
    let read =
        |name: &str| std::fs::read_to_string(out_dir.join(name)).expect("a file of the machine");
    Ok(read("caller_sm.h") + &read("caller_sm.inl"))
}

/// The header the C11 lane generates of the seam `text`, a document named
/// `name` that imports nothing from beside it.
fn seam_c11_header(name: &str, text: &str) -> String {
    let dir = tempdir().expect("tempdir");
    let output = compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        Language::C11,
        dir.path(),
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|why| panic!("the C11 lane generates the seam '{name}': {}", why.error));
    assert_eq!(output.files.len(), 1, "a seam is one unit");
    output.files.into_iter().next().expect("one file").1
}

/// The rows of `code` that declare an entry of the seam `seam`: a prototype
/// of `<seam>_enter_<operation>` and its `;`, on a row of its own.
fn entry_declarations<'c>(code: &'c str, seam: &str) -> Vec<&'c str> {
    let head = format!("int {seam}_enter_");
    code.lines()
        .filter(|row| row.starts_with(&head) && row.ends_with(';'))
        .collect()
}

/// Items 2 and 4: the call is read, its argument held to the parameter, and the
/// completion's `_event.data.result` typed by the result, a `uint16` the machine
/// assigns to a `uint16` variable; the Rust lane writes the machine. Red if the
/// build derives no completion record, so that `_event.data.result` names
/// nothing, or if the Rust lane refuses a call it serves.
#[test]
fn a_call_of_a_seam_is_read_and_its_completion_typed_by_the_result() {
    let (ok, out) = run(&["check", "-l", "rust"], &caller(RESERVE, WANTED));
    assert!(ok, "the call of stock.reserve is read:\n{out}");
}

/// Items 6 and 9: the machine's host answers the checked caller of the seam it
/// imports, by the import's alias, and its `<Machine>Actions` extends that
/// trait; the start site reads the argument back from the request it held to
/// the derived record, calls the operation through the caller, and delivers the
/// result as the completion record's JSON or the fault as the breach naming the
/// seam. Red if the accessor or the bound is not written, if the site starts a
/// host invocation instead of calling the seam, or if an invoker, a cancel or a
/// recorder is written for a call that has none.
#[test]
fn the_rust_machine_calls_the_operation_through_its_hosts_caller() {
    let code = generated_rust(&caller(RESERVE, WANTED)).expect("the Rust machine is written");
    for needle in [
        "pub trait CallerSeams {",
        "fn stock(&mut self) -> &mut dyn super::stock::StockCalls;",
        "pub trait CallerActions: CallerSeams {",
        "self.actions.stock().reserve(::sce_rust_runtime::request_field(&request, \"wanted\"))",
        "engine.complete_seam_call(",
        "&CallerReserveResult { result }.wire()",
        "engine.fail_seam_call(",
        "super::stock::StockFault::Contract { operation, clause } => \
         ::sce_rust_runtime::SeamBreach::Contract { seam: \"stock\", operation, clause }",
        "super::stock::StockFault::Timeout { operation, within_us, took_us } => \
         ::sce_rust_runtime::SeamBreach::Timeout { seam: \"stock\", operation, within_us, took_us }",
    ] {
        assert!(code.contains(needle), "the machine writes `{needle}`:\n{code}");
    }
    for absent in [
        "perform_host_invoke",
        "cancel_host_invoke",
        "SceSeamInvoker",
        "CallerHostInvokers",
        "RecordingCallerActions",
    ] {
        assert!(
            !code.contains(absent),
            "a call of a seam writes no `{absent}`:\n{code}"
        );
    }
}

/// Item 8: an action of a statechart that imports a seam calls an operation of
/// no result of one. Its argument is held to the parameter and passed in the
/// operation's order; the call goes through the checked caller the host
/// answers; a fault raises the breach naming the seam on the internal queue,
/// and the call ends its block. The host declares no method of its own for
/// the action (the methods every host trait has, such as `told_calls`, are
/// not the action's), and the internal queue is sized for the breach. Red if the
/// action is lowered as a host method, if a fault is dropped or raised as
/// another event, or if the bound counts the call as raising nothing.
#[test]
fn an_action_calls_an_operation_of_no_result_through_the_hosts_caller() {
    let code = generated_rust(&actor(RELEASE)).expect("the Rust machine is written");
    for needle in [
        "pub trait CallerSeams {",
        "pub trait CallerActions: CallerSeams {",
        "let sce_arg_0 = ",
        "match self.actions.stock().release(sce_arg_0) { Ok(()) => false, Err(fault) => { \
         let sce_breach = match fault { super::stock::StockFault::Contract",
        "engine.raise_with(match sce_breach { \
         ::sce_rust_runtime::SeamBreach::Contract { .. } => CallerEvent::ErrorSeamContract, \
         ::sce_rust_runtime::SeamBreach::Timeout { .. } => CallerEvent::ErrorSeamTimeout }, \
         |raised| sce_breach.fill(raised)); true } }",
        "const INTERNAL_QUEUE_BOUND: Option<usize> = Some(1);",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert!(
        !code.contains("RecordingCallerActions"),
        "an action that calls a seam writes no recording host:\n{code}"
    );
    let host = code
        .split("pub trait CallerActions: CallerSeams {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the host's trait is written");
    let declared: Vec<&str> = host
        .split("fn ")
        .skip(1)
        .filter_map(|rest| rest.split('(').next())
        .collect();
    assert!(
        declared
            .iter()
            .all(|name| !name.contains("release") && !name.contains("stock")),
        "the host declares no method of its own for an action that calls a seam, \
         only the ones every host has: {declared:?}\n{host}"
    );
}

/// Item 8: each name an action of a statechart that imports a seam cannot give,
/// and each shape its arguments cannot have, is refused on the action as
/// `validation/seam-call`, saying why. Red if a rule is dropped from
/// `native_action::check_seam_action`, or if such an action is taken as a
/// method of the host's own.
#[test]
fn what_an_action_cannot_call_is_refused_on_the_action() {
    for (action, said) in [
        (
            r#"<sce:action name="release" effect="notice"><sce:arg name="count" expr="want"/></sce:action>"#,
            "calls every <sce:action> through one",
        ),
        (
            r#"<sce:action name="store.release" effect="notice"><sce:arg name="count" expr="want"/></sce:action>"#,
            "names no seam this document imports",
        ),
        (
            r#"<sce:action name="stock.restock" effect="notice"><sce:arg name="count" expr="want"/></sce:action>"#,
            "declares no operation 'restock'",
        ),
        (
            r#"<sce:action name="stock.reserve" effect="notice"><sce:arg name="wanted" expr="want"/></sce:action>"#,
            "and an action answers nothing",
        ),
        (
            r#"<sce:action name="stock.release" effect="notice"><sce:arg expr="want"/></sce:action>"#,
            "names the parameter it gives",
        ),
        (
            r#"<sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="want"/><sce:arg name="colour" expr="want"/></sce:action>"#,
            "is no parameter of stock.release",
        ),
        (
            r#"<sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="want"/><sce:arg name="count" expr="want"/></sce:action>"#,
            "is given twice",
        ),
        (
            r#"<sce:action name="stock.release" effect="notice"/>"#,
            "gives count of stock.release",
        ),
        (
            r#"<sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="want + 1"/></sce:action>"#,
            "can fail as it is evaluated",
        ),
    ] {
        let (ok, out) = run(&["check"], &actor(action));
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"") && out.contains(said),
            "{action}: refused as validation/seam-call with `{said}`:\n{out}"
        );
    }
}

/// Item 8: the name of an action of a statechart that imports a seam is a
/// qualified name, `<alias>.<operation>`, and each part is held to the code
/// identifier grammar (docs/SCE_ACCEPTED_SUBSET.md §2.14) at parse, on the
/// action's own row; in a statechart that imports no seam the name is one
/// code identifier, as every host action's is. Red if the sweep holds a seam
/// action's name as one identifier, so that every call of a seam is refused,
/// or if it stops holding its parts, so that a name no target can spell
/// reaches the generated call.
#[test]
fn each_part_of_an_actions_qualified_name_is_a_code_identifier() {
    for (name, token) in [
        ("stock.re-lease", "re-lease"),
        ("stock.", ""),
        ("st0ck!.release", "st0ck!"),
    ] {
        let action = format!(r#"<sce:action name="{name}" effect="notice"/>"#);
        let (ok, out) = run(&["check"], &actor(&action));
        assert!(
            !ok && out.contains("\"code\":\"validation/malformed-code-identifier\"")
                && out.contains(&format!("'{token}' is not a valid code identifier")),
            "{name}: refused for its part `{token}`:\n{out}"
        );
    }
    let import = r#"  <sce:import kind="seam" src="stock.scxml" as="stock"/>
"#;
    let unimported = actor(RELEASE).replace(import, "");
    assert_ne!(unimported, actor(RELEASE), "the import was taken out");
    let (ok, out) = run(&["check"], &unimported);
    assert!(
        !ok && out.contains("\"code\":\"validation/malformed-code-identifier\"")
            && out.contains("'stock.release' is not a valid code identifier"),
        "a dotted action of a statechart that imports no seam is one identifier:\n{out}"
    );
}

/// Item 8: an argument of an action is held to its parameter's type where it
/// is written. Red if the argument is typed by the value it is and not by the
/// parameter it gives.
#[test]
fn an_argument_of_an_action_is_held_to_its_parameter() {
    let (ok, out) = run(
        &["check", "-l", "rust"],
        &actor(
            r#"<sce:action name="stock.release" effect="notice"><sce:arg name="count" expr="true"/></sce:action>"#,
        ),
    );
    assert!(
        !ok,
        "a truth value was taken for a uint16 parameter:\n{out}"
    );
}

/// Item 5: a no_std Rust machine does not build the breach a call raises, so it
/// refuses a statechart that imports a seam, by the import. Red if the
/// refusal is dropped and a machine is written that names a runtime type a
/// no_std build does not carry.
#[test]
fn a_no_std_rust_machine_refuses_a_seam_by_its_import() {
    let refused = generated_rust_with(&["--no-std"], &actor(RELEASE))
        .expect_err("a no_std machine was written for a statechart that imports a seam");
    assert!(
        refused.contains("<sce:import kind=\"seam\" as=\"stock\">")
            && refused.contains("a no_std Rust machine calls no seam"),
        "the refusal names the import:\n{refused}"
    );
}

/// Item 4: an argument is held to its parameter's type where it is written, as a
/// typed request's field is. Red if the derived request record is not the one
/// the data model judges the `<param>` against.
#[test]
fn an_argument_is_held_to_its_parameter() {
    let (ok, out) = run(
        &["check", "-l", "rust"],
        &caller(
            RESERVE,
            r#"
      <param name="wanted" expr="true"/>"#,
        ),
    );
    assert!(
        !ok,
        "a truth value was taken for a uint16 parameter:\n{out}"
    );
    assert!(
        out.contains("wanted"),
        "the refusal names the parameter:\n{out}"
    );
}

/// Item 3: each shape a call cannot have, and each name it cannot give, is
/// refused on the call as `validation/seam-call`, saying why. Red if a rule is
/// dropped from `seam_call::read` or `seam_call::resolve`.
#[test]
fn what_a_call_cannot_be_is_refused_on_the_call() {
    for (invoke, children, said) in [
        (
            r#" type="sce:seam" id="reserve" sce:operation="stock.restock""#,
            WANTED,
            "declares no operation 'restock'",
        ),
        (
            r#" type="sce:seam" id="reserve" sce:operation="store.reserve""#,
            WANTED,
            "names no seam this document imports",
        ),
        (
            r#" type="sce:seam" id="reserve" sce:operation="stock.release""#,
            "",
            "answers nothing",
        ),
        (
            r#" type="sce:seam" id="reserve" sce:operation="stock.marks""#,
            "",
            "a call carries bool, the fixed-width integers, an enumeration, a byte string \
             and a text, and a record of them an operation answers, field by field: a \
             handle is the world's alone, and a fixed array joins",
        ),
        (
            RESERVE,
            r#"
      <param name="wanted" expr="want"/>
      <param name="colour" expr="1"/>"#,
            "is no parameter of stock.reserve",
        ),
        (
            RESERVE,
            r#"
      <param name="wanted" expr="want"/>
      <param name="wanted" expr="want"/>"#,
            "is given twice",
        ),
        (RESERVE, "", "gives wanted of stock.reserve"),
        (
            r#" type="sce:seam" id="reserve" sce:operation="reserve""#,
            WANTED,
            "names an operation as",
        ),
        (
            r#" type="sce:seam" id="reserve""#,
            WANTED,
            "and this one names none",
        ),
        (
            r#" type="x-app-host" id="reserve" sce:operation="stock.reserve""#,
            WANTED,
            "sce:operation names the operation of a seam",
        ),
        (
            r#" type="sce:seam" sce:operation="stock.reserve""#,
            WANTED,
            "has an id of its own",
        ),
        (
            r#" type="sce:seam" id="reserve" sce:operation="stock.reserve" src="x""#,
            WANTED,
            "is written, and a call of a seam is the operation",
        ),
        (
            r#" type="sce:seam" id="reserve" sce:operation="stock.reserve" sce:request="X""#,
            WANTED,
            "the build derives a call's request",
        ),
        (
            RESERVE,
            r#"
      <param name="wanted" expr="want"/>
      <finalize/>"#,
            "a call of a seam has no",
        ),
        (
            RESERVE,
            r#"
      <param name="wanted" expr="want"/>
      <param name="_sce_deadline_ms" expr="10"/>"#,
            "names no deadline of its own",
        ),
    ] {
        let (ok, out) = run(&["check"], &caller(invoke, children));
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"") && out.contains(said),
            "<invoke{invoke}>: refused as validation/seam-call with `{said}`:\n{out}"
        );
    }
}

/// Item 1: a statechart calls a seam only under `sce-static`, the data model
/// that types each argument where it is written. Red if the import is read
/// under another data model.
#[test]
fn a_seam_is_imported_only_under_the_static_data_model() {
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="ecmascript" name="caller">
  <sce:import kind="seam" src="stock.scxml" as="stock"/>
  <state id="idle"/>
</scxml>
"#;
    let (ok, out) = run(&["check"], doc);
    assert!(
        !ok && out.contains("scxml/static-datamodel-rule")
            && out.contains("calls a seam only under"),
        "the import is refused under ecmascript:\n{out}"
    );
}

/// Item 11: every backend but Rust, C11 and C++ refuses a statechart that
/// imports a seam by name, at the import, names the three lanes that call one,
/// and says that it generates no seam. Red if a lane generates a machine that
/// calls a seam it has no caller for, or if the refusal lists a lane that
/// calls none.
#[test]
fn every_lane_but_rust_c11_and_cpp_refuses_a_seam_by_name() {
    let doc = caller(RESERVE, WANTED);
    let served = format!(
        "is generated for {}, {}, {} ",
        HostLane::Generated(Language::Rust).wire_name(),
        HostLane::Generated(Language::C11).wire_name(),
        HostLane::Generated(Language::Cpp).wire_name()
    );
    let mut refused = 0;
    for language in Language::ALL
        .iter()
        .filter(|l| !matches!(l, Language::Rust | Language::C11 | Language::Cpp))
    {
        let lane = HostLane::Generated(*language).wire_name();
        let (ok, out) = run(&["check", "-l", lane], &doc);
        assert!(
            !ok && out.contains("generate/unsupported-feature")
                && out.contains(&format!("the {lane} lane does not call a seam"))
                && out.contains(&served),
            "{lane} refuses the seam by name:\n{out}"
        );
        let why = "as it generates no seam";
        assert!(out.contains(why), "{lane} says why, `{why}`:\n{out}");
        refused += 1;
    }
    assert_eq!(
        refused,
        Language::ALL.len() - 3,
        "every lane that calls no seam was asked"
    );
}

/// The amendment for a C11 machine that calls a seam: the C11 lane reads a
/// call of a seam and an action that calls one, as the Rust lane does. Red if
/// `SEAM_CALL_LANES` loses C11.
#[test]
fn the_c11_lane_reads_a_call_of_a_seam() {
    for doc in [caller(RESERVE, WANTED), actor(RELEASE)] {
        let (ok, out) = run(&["check", "-l", "c11"], &doc);
        assert!(ok, "the C11 lane reads the document:\n{out}\n{doc}");
    }
}

/// The amendment for a C11 machine that calls a seam: the machine's header
/// includes the seam's and refuses a compiler that cannot check a call; its
/// host's table answers the seam's checked caller by the import's alias; the
/// start of the invocation calls a function of the call's own, which holds the
/// argument in the type the seam's header takes it in, makes the call through
/// the caller, and queues what the operation answered as the completion
/// record's JSON, or the breach, on the external queue under a token of its
/// own. Red if the start site hands the call to a host's invoker, if the
/// outcome is queued with no token (a completion with none is refused at
/// dequeue), or if a record a host reads or a request check is written for a
/// call no host serves.
#[test]
fn the_c11_machine_calls_the_operation_through_its_hosts_caller() {
    let code = generated_c11_beside(BESIDE_STOCK, &caller(RESERVE, WANTED))
        .expect("the C11 machine is written");
    for needle in [
        "#include \"stock.h\"\n#ifndef SCE_SEAM_CHECKED_CALLS\n#error ",
        "    stock_caller_t *(*stock)(void *user_data);\n",
        "SCE_SM_FN static void caller_start_seam_call_reserve(caller_t *sm) {\n    \
         const uint16_t sce_arg_0 = ",
        "    sce_seam_fault_t sce_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };\n    \
         uint16_t sce_result;\n",
        "const bool sce_kept = stock_call_reserve(sm->actions.stock(sm->actions.user_data), \
         sce_arg_0, &sce_result, &sce_fault);",
        "caller_reserve_result_t sce_record;",
        "sce_record.result = sce_result;",
        "if (caller_reserve_result_wire(&sce_record, sm->scratch.answer, \
         sizeof(sm->scratch.answer))) {",
        "deliver_seam_call_outcome(sm, \"done.invoke.reserve\", \"reserve\",",
        "sce_fault.kind == SCE_SEAM_FAULT_TIMEOUT ? SCE_SEAM_TIMEOUT_EVENT : \
         SCE_SEAM_CONTRACT_EVENT,",
        "outcome.has_host_invoke_token = true;\n    \
         outcome.host_invoke_token = sm->started_host_invokes.next_token++;",
        "            caller_start_seam_call_reserve(sm);\n",
        "if (actions == NULL || actions->stock == NULL) {",
        "static bool caller_reserve_result_wire(const caller_reserve_result_t *result, char *out, \
         size_t cap) {",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    for absent in [
        "sce/request_field.h",
        "caller_reserve_request_t",
        "caller_complete_reserve",
        "cancel_host_invoke(sm, \"sce:seam\"",
    ] {
        assert!(
            !code.contains(absent),
            "a call of a seam writes no `{absent}`:\n{code}"
        );
    }
    assert!(
        code.lines()
            .all(|line| !(line.contains("_invoker_t") && line.contains("seam"))),
        "no invoker's table is declared for the type of a call of a seam:\n{code}"
    );
}

/// The amendment for a C11 machine that calls a seam: an action calls an
/// operation of no result through the checked caller the host's table
/// answers, its argument held in the parameter's type; a call that broke the
/// operation's contract raises the breach on the internal queue, as
/// error.seam.contract or error.seam.timeout by the fault's kind, and leaves
/// the function the block is; the place the breach is written into is reserved
/// at the longest breach of the seam, 85 bytes for a late `stock.reserve`
/// (`{"seam":"stock","operation":"reserve","within_us":500,"took_us":` and
/// the twenty digits of the largest count), and its NUL. The host's table
/// declares no member for the action itself. Red if the action is lowered as a
/// member of the host's table, if a fault is dropped, or if the breach is
/// measured at another length than the slot holds it at.
#[test]
fn a_c11_action_calls_an_operation_of_no_result_through_the_hosts_caller() {
    let code =
        generated_c11_beside(BESIDE_STOCK, &actor(RELEASE)).expect("the C11 machine is written");
    for needle in [
        "    stock_caller_t *(*stock)(void *user_data);\n",
        "{ const uint16_t sce_arg_0 = ",
        "sce_seam_fault_t sce_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u }; \
         if (!stock_call_release(sm->actions.stock(sm->actions.user_data), sce_arg_0, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
        "SCE_SM_FN static SCE_C_UNUSED void raise_seam_breach(caller_t *sm, \
         const sce_seam_fault_t *fault) {",
        "if (SCE_SCRATCH_RESERVE(message, 86u) &&",
        "fault->kind == SCE_SEAM_FAULT_TIMEOUT ? CALLER_EVENT_ERROR_SEAM_TIMEOUT",
        ": CALLER_EVENT_ERROR_SEAM_CONTRACT,",
        "the statechart imports:\n   85 bytes.",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    for absent in ["(*release)", "(*stock_release)", "caller_start_seam_call_"] {
        assert!(
            !code.contains(absent),
            "an action that calls a seam writes no `{absent}`:\n{code}"
        );
    }
}

/// The amendment for a C++ machine that calls a seam: the C++ lane reads a
/// call of a seam and an action that calls one, as the Rust and C11 lanes do.
/// Red if `SEAM_CALL_LANES` loses C++.
#[test]
fn the_cpp_lane_reads_a_call_of_a_seam() {
    for doc in [caller(RESERVE, WANTED), actor(RELEASE)] {
        let (ok, out) = run(&["check", "-l", "cpp"], &doc);
        assert!(ok, "the C++ lane reads the document:\n{out}\n{doc}");
    }
}

/// The amendment for a C++ machine that calls a seam: the machine declares the
/// seam's checked caller as a struct it never completes and the entry of each
/// operation, under C linkage, before its namespace; its host answers the
/// caller by the import's alias; and the start of the invocation holds the
/// argument in a local of its type, calls the entry with the caller, the
/// argument, a place for the result and the places of a breach, delivers the
/// breach of a call that broke the operation's contract in place of the
/// completion, and otherwise the completion record's JSON. Red if the start
/// site hands the call to a host's invoker, if a request or an invoker's
/// interface is written for a call no host serves, if the completion is
/// delivered before the breach is read, or if the state's exit cancels a call
/// that ended where it started.
#[test]
fn the_cpp_machine_calls_the_operation_through_the_entry_of_the_seams_header() {
    let code = generated_cpp_beside(BESIDE_STOCK, &caller(RESERVE, WANTED))
        .expect("the C++ machine is written");
    for needle in [
        "extern \"C\" {\nstruct stock_caller;\nint stock_enter_reserve(struct stock_caller \
         *sce_seam_caller, uint16_t wanted, ",
        "virtual ::stock_caller *stock() = 0;",
        "const uint16_t sce_arg_0 = ",
        "uint16_t sce_out_result{};",
        "const char *sce_clause = nullptr; uint64_t sce_within_us = 0; uint64_t sce_took_us = 0;",
        "const int sce_kind = ::stock_enter_reserve(actions_->stock(), sce_arg_0, \
         &sce_out_result, &sce_clause, &sce_within_us, &sce_took_us);",
        "if (const auto sce_breach = ::SCE::SeamBreach::answered(sce_kind, \"stock\", \
         \"reserve\", sce_clause, sce_within_us, sce_took_us)) {",
        "engine.failSeamCall(\"reserve\", *sce_breach);",
        "struct ReserveResult {",
        "ReserveResult sce_record{};",
        "sce_record.result = sce_out_result;",
        "engine.completeSeamCall(\"reserve\", sce_record.wire());",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    let at = |needle: &str| code.find(needle).expect("held above");
    assert!(
        at("engine.failSeamCall(\"reserve\"") < at("engine.completeSeamCall(\"reserve\""),
        "the breach is read before the completion is delivered:\n{code}"
    );
    for absent in [
        "ReserveRequest",
        "hostInvoke.processorType = \"sce:seam\"",
        "engine.cancelHostInvoke(\"sce:seam\"",
        "Invoker> invoker",
        "completeReserve(",
    ] {
        assert!(
            !code.contains(absent),
            "a call of a seam writes no `{absent}`:\n{code}"
        );
    }
}

/// The amendment for a C++ machine that calls a seam: an action calls an
/// operation of no result through its entry, the argument held in a local of
/// the parameter's type before the host is asked for the caller; a call that
/// broke the operation's contract raises the breach on the internal queue and
/// answers that the block ends. The host's interface declares no method for
/// the action itself, and no start site is written. Red if the action is
/// lowered as a method of the host's interface, or if a breach is dropped.
#[test]
fn a_cpp_action_calls_an_operation_of_no_result_through_its_entry() {
    let code =
        generated_cpp_beside(BESIDE_STOCK, &actor(RELEASE)).expect("the C++ machine is written");
    for needle in [
        "virtual ::stock_caller *stock() = 0;",
        "([&]() -> bool { const uint16_t sce_arg_0 = ",
        "const int sce_kind = ::stock_enter_release(actions_->stock(), sce_arg_0, &sce_clause, \
         &sce_within_us, &sce_took_us); \
         if (const auto sce_breach = ::SCE::SeamBreach::answered(sce_kind, \"stock\", \
         \"release\", sce_clause, sce_within_us, sce_took_us)) \
         { engine.raiseSeamBreach(*sce_breach); return true; } return false; })()",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    for absent in [
        "virtual void release(",
        "virtual void stockRelease(",
        "engine.completeSeamCall(",
        "engine.failSeamCall(",
    ] {
        assert!(
            !code.contains(absent),
            "an action that calls a seam writes no `{absent}`:\n{code}"
        );
    }
}

/// The amendment for a C++ machine that calls a seam: the entries a C++
/// machine declares are the ones the seam's C11 header declares, row for row,
/// since the two texts are one (`seam_interface::seam_c_entry`): what the C
/// source that defines the entries compiles is what the machine calls. An
/// operation over a fixed array has no entry on either side. Red if the two
/// are written apart, so that a parameter added to one is a call the linker
/// accepts and the stack does not.
#[test]
fn a_cpp_machine_declares_each_entry_as_the_seams_c11_header_does() {
    let header = seam_c11_header("stock", STOCK);
    let machine = generated_cpp_beside(BESIDE_STOCK, &caller(RESERVE, WANTED))
        .expect("the C++ machine is written");
    let declared = entry_declarations(&header, "stock");
    assert_eq!(
        declared.len(),
        4,
        "reserve, release, label and count have an entry each:\n{header}"
    );
    assert!(
        declared[0].starts_with(
            "int stock_enter_reserve(struct stock_caller *sce_seam_caller, uint16_t wanted, "
        ),
        "{}",
        declared[0]
    );
    assert_eq!(
        entry_declarations(&machine, "stock"),
        declared,
        "the machine declares the header's entries:\n{machine}"
    );
    assert!(
        !header.contains("stock_enter_marks") && !machine.contains("stock_enter_marks"),
        "an operation over a fixed array has no entry"
    );
}

/// Item 11: the Interpreter has no compiled body to call, and a lowering for it
/// refuses the statechart by its name, `interpreter`.
#[test]
fn a_lowering_for_the_interpreter_refuses_a_seam_by_name() {
    let (_dir, path) = written(&caller(RESERVE, WANTED));
    let refusal =
        sce_build::forge::static_js::lower_file_set(path.to_str().expect("utf-8 path"), Vec::new())
            .expect_err("the Interpreter took a call of a seam");
    let diagnostic = &refusal.to_diagnostics()[0];
    assert_eq!(diagnostic.code.as_str(), "generate/unsupported-feature");
    assert!(
        diagnostic
            .message
            .contains("the interpreter lane does not call a seam"),
        "{}",
        diagnostic.message
    );
}

/// The standard library's enumeration of what a transmission did, `sent` or
/// `dropped`, as a seam and a statechart import it.
const STD_TX_RESULT: &str = "sce:std/link/tx_result.scxml";

/// An enumeration of the priority a call of [`RELAY`] passes, written beside
/// it.
const PRIORITY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="priority" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// Another document named `tx_result`, of the same variants as the standard
/// library's, written beside the statechart: an enumeration of the same name
/// from another source.
const NAMESAKE_TX_RESULT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="tx_result" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="sent" value="0"/>
      <sce:variant name="dropped" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A seam whose operations carry enumerations: `send` takes a [`PRIORITY`] and
/// answers the standard library's `tx_result`, whose `dropped` it declares a
/// failure; `mark`, an effect, takes a [`PRIORITY`].
const RELAY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="relay">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="priority.scxml" as="priority"/>
  <sce:world>
    <sce:call name="pass" result="enum:tx_result">
      <sce:param name="level" type="enum:priority"/>
    </sce:call>
  </sce:world>
  <sce:operation name="send" result="enum:tx_result">
    <sce:param name="level" type="enum:priority"/>
    <sce:fails outcome="dropped"/>
  </sce:operation>
  <sce:operation name="mark">
    <sce:param name="level" type="enum:priority"/>
  </sce:operation>
</scxml>
"#;

/// The documents every case of [`relay_caller`] is written beside.
const BESIDE_RELAY: &[(&str, &str)] = &[
    ("relay.scxml", RELAY),
    ("priority.scxml", PRIORITY),
    ("tx_result.scxml", NAMESAKE_TX_RESULT),
];

/// A `sce-static` statechart that imports [`RELAY`] as `relay`, the enumeration
/// `tx_result` from `tx_result_src` as `tx` and [`PRIORITY`] as `prio`. It
/// calls `relay.send`, its `level` given by `level`, and leaves for `sent` or
/// `dropped` by the variant the completion carries, keeping the result and
/// marking its priority on the way to `sent`.
fn relay_caller(tx_result_src: &str, level: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="sending" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="relay.scxml" as="relay"/>
  <sce:import kind="enum" src="{tx_result_src}" as="tx"/>
  <sce:import kind="enum" src="priority.scxml" as="prio"/>
  <datamodel>
    <data id="level" sce:type="enum:prio" expr="prio.high"/>
    <data id="last" sce:type="enum:tx" expr="tx.dropped"/>
  </datamodel>
  <state id="sending">
    <invoke type="sce:seam" id="send" sce:operation="relay.send">
      <param name="level" expr="{level}"/>
    </invoke>
    <transition event="done.invoke.send" cond="_event.data.result === tx.sent" target="sent">
      <assign location="last" expr="_event.data.result"/>
      <sce:action name="relay.mark" effect="notice"><sce:arg name="level" expr="level"/></sce:action>
    </transition>
    <transition event="done.invoke.send" cond="_event.data.result === tx.dropped" target="dropped"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="sent"/>
  <final id="dropped"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#
    )
}

/// The amendment for the first seam written above another, item 1: a call whose
/// result is the standard library's `tx_result` is read, its completion's
/// `_event.data.result` compared with `tx.sent` and `tx.dropped` and kept in a
/// variable of the enumeration, its argument a value of the statechart's
/// `prio`, and an action passes a `prio` too. Red if `seam_call::carried`
/// refuses an enumeration, or types the result by the seam's alias
/// (`tx_result`), which this document does not import, in place of the
/// statechart's (`tx`).
#[test]
fn a_call_carries_an_enumeration_as_its_result_and_its_parameter() {
    let (ok, out) = run_beside(
        BESIDE_RELAY,
        &["check", "-l", "rust"],
        &relay_caller(STD_TX_RESULT, "level"),
    );
    assert!(ok, "the call of relay.send is read:\n{out}");
}

/// Item 1: an argument is held to the enumeration its parameter is of, as an
/// argument of a number is held to its type. Red if the derived request record
/// types the parameter by no enumeration, or by another.
#[test]
fn an_argument_of_another_enumeration_is_refused() {
    let (ok, out) = run_beside(
        BESIDE_RELAY,
        &["check", "-l", "rust"],
        &relay_caller(STD_TX_RESULT, "tx.sent"),
    );
    assert!(
        !ok,
        "a variant of tx was taken for a parameter of prio:\n{out}"
    );
}

/// Item 1: the Rust machine holds each enumeration a call carries in its own
/// type: the completion record's `result` is the machine's `tx`, the answer of
/// the seam crosses back into it, and an argument, of an invocation or of an
/// action, crosses from the machine's `prio` into the type the enumeration's
/// own unit declares, which the seam takes, by the two functions the machine
/// declares for each. Red if the call site passes the machine's value as it is,
/// which the seam's checked caller does not take, or if either crossing is not
/// declared.
#[test]
fn the_rust_machine_crosses_an_enumeration_into_the_seam_and_back() {
    let code = generated_rust_beside(BESIDE_RELAY, &[], &relay_caller(STD_TX_RESULT, "level"))
        .expect("the Rust machine is written");
    for needle in [
        "pub result: CallerTxEnum,",
        "self.actions.relay().send(CallerPrioEnumToDocument(\
         ::sce_rust_runtime::request_field(&request, \"level\")))",
        "&CallerSendResult { result: CallerTxEnumFromDocument(result) }.wire()",
        "match self.actions.relay().mark(CallerPrioEnumToDocument(sce_arg_0))",
        "fn CallerPrioEnumToDocument(v: CallerPrioEnum) -> priority::Priority {",
        "fn CallerTxEnumFromDocument(v: tx_result::TxResult) -> CallerTxEnum {",
        "use super::priority;",
        "use super::tx_result;",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// The amendment for a C11 machine that calls a seam: a value of an
/// enumeration crosses as the value it is, since the machine's type of the
/// enumeration is an alias of the type its document declares, which the seam's
/// header names. The argument and the answer are held in the document's type,
/// and the completion record's `result` in the machine's. Red if the site
/// converts a value, or holds one in a type the seam's function does not take.
#[test]
fn the_c11_machine_passes_an_enumeration_as_the_value_it_is() {
    let code = generated_c11_beside(BESIDE_RELAY, &relay_caller(STD_TX_RESULT, "level"))
        .expect("the C11 machine is written");
    for needle in [
        "    relay_caller_t *(*relay)(void *user_data);\n",
        "    const Priority_t sce_arg_0 = ",
        "    TxResult_t sce_result;\n",
        "const bool sce_kept = relay_call_send(sm->actions.relay(sm->actions.user_data), \
         sce_arg_0, &sce_result, &sce_fault);",
        "    tx_result_enum_t result;\n",
        "sce_record.result = sce_result;",
        "{ const Priority_t sce_arg_0 = ",
        "if (!relay_call_mark(sm->actions.relay(sm->actions.user_data), sce_arg_0, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// The amendment for a C++ machine that calls a seam: a value of an
/// enumeration crosses an entry as the number its document declares for it.
/// The argument is held in the machine's own type and handed over through the
/// type's `ToUnderlying`; the answer is taken as a number, and is a value of
/// the machine's type only when the carrier holds the number and a variant
/// declares it, so an answer that is neither is refused before the completion
/// is built, as `error.execution` where the document declares that event and
/// in silence where it does not. Red if the number is narrowed before it is
/// compared, so that 256 is taken for the variant 0, or if the completion is
/// filled from a number no variant declares.
#[test]
fn the_cpp_machine_crosses_an_enumeration_as_its_number_and_checks_the_answer() {
    let doc = relay_caller(STD_TX_RESULT, "level");
    let code = generated_cpp_beside(BESIDE_RELAY, &doc).expect("the C++ machine is written");
    for needle in [
        "virtual ::relay_caller *relay() = 0;",
        "const CallerPrioEnum sce_arg_0 = ",
        "uint64_t sce_out_result = 0;",
        "const int sce_kind = ::relay_enter_send(actions_->relay(), \
         static_cast<uint64_t>(CallerPrioEnumToUnderlying(sce_arg_0)), &sce_out_result, \
         &sce_clause, &sce_within_us, &sce_took_us);",
        "const auto sce_variant_result = \
         CallerTxEnumFromUnderlying(static_cast<uint8_t>(sce_out_result));",
        "if (SCE_EXPECT_FALSE(!sce_variant_result || \
         static_cast<uint64_t>(static_cast<uint8_t>(sce_out_result)) != sce_out_result)) {",
        "sce_record.result = *sce_variant_result;",
        "const int sce_kind = ::relay_enter_mark(actions_->relay(), \
         static_cast<uint64_t>(CallerPrioEnumToUnderlying(sce_arg_0)), &sce_clause, \
         &sce_within_us, &sce_took_us);",
        "inline std::optional<CallerTxEnum> CallerTxEnumFromUnderlying(uint8_t raw) {",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    let why = "relay.send answered a number no variant of the enumeration of 'result' declares";
    assert!(
        !code.contains(why),
        "a document that declares no error.execution raises none:\n{code}"
    );
    let raising = doc.replace(
        r#"<transition event="error.seam.contract" target="broken"/>"#,
        r#"<transition event="error.seam.contract" target="broken"/>
    <transition event="error.execution" target="broken"/>"#,
    );
    assert_ne!(raising, doc, "the document declares error.execution");
    let code = generated_cpp_beside(BESIDE_RELAY, &raising).expect("the C++ machine is written");
    assert!(
        code.contains("::SCE::Common::ErrorReason::PayloadRefused") && code.contains(why),
        "an answer no variant declares is refused as error.execution:\n{code}"
    );
}

/// Item 1: the enumeration a call carries is the document the seam imports,
/// judged by the resolved source, so a statechart that imports another document
/// of the same name is refused on the call as `validation/seam-call`, the
/// refusal naming the seam's source and the statechart's. Red if the
/// enumerations are matched by their name, or by their variants, and not by
/// the document each import resolves to.
#[test]
fn an_enumeration_of_another_document_of_the_same_name_is_refused() {
    let (ok, out) = run_beside(
        BESIDE_RELAY,
        &["check", "-l", "rust"],
        &relay_caller("tx_result.scxml", "level"),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\""),
        "another tx_result was taken for the seam's:\n{out}"
    );
    for said in [
        "imports it from, `sce:std/link/tx_result.scxml`",
        "another document of the name 'tx_result'",
        "imports 'tx' from `",
    ] {
        assert!(out.contains(said), "the refusal says `{said}`:\n{out}");
    }
    assert!(
        !out.contains("imports 'tx' from `sce:std"),
        "the refusal names the statechart's own source:\n{out}"
    );
}

/// A seam whose operations carry a byte string and a text both ways: `tag`
/// takes a `string[8]` and a `bytes[4]` and answers a `string[16]`; `pack`
/// takes a `string[8]` and answers a `bytes[4]`; and `note`, an effect, takes
/// a `string[8]` and a `bytes[4]`.
const STAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="stamp">
  <sce:operation name="tag" result="string[16]">
    <sce:param name="name" type="string[8]"/>
    <sce:param name="frame" type="bytes[4]"/>
  </sce:operation>
  <sce:operation name="pack" result="bytes[4]">
    <sce:param name="name" type="string[8]"/>
  </sce:operation>
  <sce:operation name="note">
    <sce:param name="name" type="string[8]"/>
    <sce:param name="frame" type="bytes[4]"/>
  </sce:operation>
</scxml>
"#;

/// The documents every case of [`stamp_caller`] is written beside.
const BESIDE_STAMP: &[(&str, &str)] = &[("stamp.scxml", STAMP)];

/// The `<param>`s of a call of `stamp.tag` that give each parameter a variable
/// of its own type and bound.
const NAME_AND_FRAME: &str = r#"
      <param name="name" expr="who"/>
      <param name="frame" expr="raw"/>"#;

/// The `<param>` of a call of `stamp.pack`.
const NAME_ONLY: &str = r#"
      <param name="name" expr="who"/>"#;

/// An action that calls `stamp.note` with the arguments `name` and `frame`.
fn note(name: &str, frame: &str) -> String {
    format!(
        r#"<sce:action name="stamp.note" effect="notice"><sce:arg name="name" expr="{name}"/><sce:arg name="frame" expr="{frame}"/></sce:action>"#
    )
}

/// A `sce-static` statechart that imports [`STAMP`] as `stamp`, of a
/// `string[8]` `who`, a `bytes[4]` `raw`, a `string[16]` `title`, a `bytes[4]`
/// `packed` and a `string[32]` `long`. In its state `asking` it runs `action`
/// as it enters, calls `stamp.<operation>` with the `<param>`s `params`, and
/// assigns the result of the completion to `into`.
fn stamp_caller(operation: &str, params: &str, into: &str, action: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="stamp.scxml" as="stamp"/>
  <datamodel>
    <data id="who" sce:type="string[8]" expr="'ab'"/>
    <data id="raw" sce:type="bytes[4]" expr="'ab'"/>
    <data id="title" sce:type="string[16]" expr="''"/>
    <data id="packed" sce:type="bytes[4]" expr="''"/>
    <data id="long" sce:type="string[32]" expr="''"/>
  </datamodel>
  <state id="asking">
    <onentry>
      {action}
    </onentry>
    <invoke type="sce:seam" id="call" sce:operation="stamp.{operation}">{params}
    </invoke>
    <transition event="done.invoke.call" target="answered">
      <assign location="{into}" expr="_event.data.result"/>
    </transition>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="answered"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#
    )
}

/// The amendment for a call that carries a byte string and a text: a call
/// passes a `string[8]` and a `bytes[4]` and takes a `string[16]` or a
/// `bytes[4]` into a variable of that type, and an action passes both, each
/// given by a variable of the parameter's own type or by a quoted literal,
/// which stands for a byte string as it does for a text. Red if
/// `seam_call::carried` refuses either, or if a literal is refused for a
/// byte string.
#[test]
fn a_call_carries_a_byte_string_and_a_text_both_ways() {
    for (operation, params, into, action) in [
        ("tag", NAME_AND_FRAME, "title", note("who", "raw")),
        ("pack", NAME_ONLY, "packed", note("'abc'", "'ab'")),
        (
            "tag",
            r#"
      <param name="name" expr="'abc'"/>
      <param name="frame" expr="'ab'"/>"#,
            "title",
            note("who", "raw"),
        ),
    ] {
        let (ok, out) = run_beside(
            BESIDE_STAMP,
            &["check", "-l", "rust"],
            &stamp_caller(operation, params, into, &action),
        );
        assert!(
            ok,
            "stamp.{operation} into {into} with {action} is read:\n{out}"
        );
    }
}

/// The amendment for a call that carries a byte string and a text: the Rust
/// start site reads a text and a byte string back from the request into the
/// seam's own types of them, which it lends to the call, and copies the
/// result into the completion record's own; an action makes each argument in
/// the seam's type under the bound the build proved of it, and lends it. Red
/// if a sequence is passed by value or as the record's type, if the binding
/// reads it with the other reader, or if the proven bound is not the
/// argument's.
#[test]
fn the_rust_machine_lends_a_byte_string_and_a_text_to_the_seam() {
    let tag = generated_rust_beside(
        BESIDE_STAMP,
        &[],
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("who", "raw")),
    )
    .expect("the Rust machine is written");
    for needle in [
        "let seam_arg_name: super::stamp::StampText8 = \
         ::sce_rust_runtime::request_text_field(&request, \"name\");",
        "let seam_arg_frame: super::stamp::StampBytes4 = \
         ::sce_rust_runtime::request_bytes_field(&request, \"frame\");",
        "self.actions.stamp().tag(&seam_arg_name, &seam_arg_frame)",
        "{ result: ::sce_rust_runtime::SceString::from(result.as_str()) }.wire()",
        "let sce_arg_0: super::stamp::StampText8 = super::stamp::StampText8::within::<8>(&",
        "let sce_arg_1: super::stamp::StampBytes4 = super::stamp::StampBytes4::within::<4>(&",
        "match self.actions.stamp().note(&sce_arg_0, &sce_arg_1)",
    ] {
        assert!(
            tag.contains(needle),
            "the machine writes `{needle}`:\n{tag}"
        );
    }
    let pack = generated_rust_beside(
        BESIDE_STAMP,
        &[],
        &stamp_caller("pack", NAME_ONLY, "packed", &note("'abc'", "'ab'")),
    )
    .expect("the Rust machine is written");
    for needle in [
        "{ result: result.into_storage() }.wire()",
        "let sce_arg_0: super::stamp::StampText8 = super::stamp::StampText8::within::<3>(&",
        "let sce_arg_1: super::stamp::StampBytes4 = super::stamp::StampBytes4::within::<2>(&",
    ] {
        assert!(
            pack.contains(needle),
            "the machine writes `{needle}`:\n{pack}"
        );
    }
}

/// The amendment for a C11 machine that calls a seam: a text and a byte string
/// are each held in the type the seam's header takes them in, filled from the
/// characters and the view the machine reads, and lent by their address, an
/// invocation's as an action's; a text answered is ended at its bound before
/// the completion borrows it, and a byte string answered is copied at most to
/// the record's bound under the length the body gave, so one past the bound is
/// refused where the record is written. A quoted literal is given as a
/// variable is. Red if a sequence is passed by value, if the text a body
/// answered is read with no end, or if the copy trusts the length it was given.
#[test]
fn the_c11_machine_lends_a_byte_string_and_a_text_to_the_seam() {
    let tag = generated_c11_beside(
        BESIDE_STAMP,
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("who", "raw")),
    )
    .expect("the C11 machine is written");
    for needle in [
        "    const sce_static_string_8_t sce_arg_0 = sce_static_string_8_of(",
        "    const sce_static_bytes_4_t sce_arg_1 = sce_static_bytes_4_of(",
        "    sce_static_string_16_t sce_result;\n",
        "const bool sce_kept = stamp_call_tag(sm->actions.stamp(sm->actions.user_data), \
         &sce_arg_0, &sce_arg_1, &sce_result, &sce_fault);",
        "sce_result.data[sizeof(sce_result.data) - 1u] = '\\0'; \
         sce_record.result = sce_result.data;",
        "{ const sce_static_string_8_t sce_arg_0 = sce_static_string_8_of(",
        "if (!stamp_call_note(sm->actions.stamp(sm->actions.user_data), &sce_arg_0, &sce_arg_1, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            tag.contains(needle),
            "the machine writes `{needle}`:\n{tag}"
        );
    }
    let pack = generated_c11_beside(
        BESIDE_STAMP,
        &stamp_caller("pack", NAME_ONLY, "packed", &note("'abc'", "'ab'")),
    )
    .expect("the C11 machine is written");
    for needle in [
        "    sce_static_bytes_4_t sce_result;\n",
        "const bool sce_kept = stamp_call_pack(sm->actions.stamp(sm->actions.user_data), \
         &sce_arg_0, &sce_result, &sce_fault);",
        "sce_record.result_len = sce_result.len; memcpy(sce_record.result, sce_result.data, \
         sce_result.len < sizeof(sce_record.result) ? sce_result.len : \
         sizeof(sce_record.result));",
        "if (!stamp_call_note(sm->actions.stamp(sm->actions.user_data), &sce_arg_0, &sce_arg_1, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            pack.contains(needle),
            "the machine writes `{needle}`:\n{pack}"
        );
    }
}

/// The amendment for a C++ machine that calls a seam: the C++ machine holds a
/// text as a `std::string` and a byte string as a `std::vector<uint8_t>` for
/// the call, and hands the entry the characters of the one and the bytes and
/// their count of the other, for an invocation's argument as for an action's;
/// a text answered is taken in a buffer of its bound and a terminator's, and
/// a byte string in a buffer of its bound with the count the body gave, which
/// is refused past the bound before a byte is read. Red if the machine hands
/// over a pointer into a temporary, sizes a text's buffer without its
/// terminator, or copies as many bytes as the body said it wrote.
#[test]
fn the_cpp_machine_hands_a_byte_string_and_a_text_over_and_takes_each_back() {
    let tag = generated_cpp_beside(
        BESIDE_STAMP,
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("who", "raw")),
    )
    .expect("the C++ machine is written");
    for needle in [
        "const std::string sce_arg_0 = ",
        "const std::vector<uint8_t> sce_arg_1 = ",
        "char sce_out_result[17] = {};",
        "const int sce_kind = ::stamp_enter_tag(actions_->stamp(), sce_arg_0.c_str(), \
         sce_arg_1.data(), sce_arg_1.size(), sce_out_result, sizeof(sce_out_result), \
         &sce_clause, &sce_within_us, &sce_took_us);",
        "sce_record.result = sce_out_result;",
        "const int sce_kind = ::stamp_enter_note(actions_->stamp(), sce_arg_0.c_str(), \
         sce_arg_1.data(), sce_arg_1.size(), &sce_clause, &sce_within_us, &sce_took_us);",
    ] {
        assert!(
            tag.contains(needle),
            "the machine writes `{needle}`:\n{tag}"
        );
    }
    let pack = generated_cpp_beside(
        BESIDE_STAMP,
        &stamp_caller("pack", NAME_ONLY, "packed", &note("'abc'", "'ab'")),
    )
    .expect("the C++ machine is written");
    for needle in [
        "uint8_t sce_out_result[4] = {}; size_t sce_outlen_result = 0;",
        "const int sce_kind = ::stamp_enter_pack(actions_->stamp(), sce_arg_0.c_str(), \
         sce_out_result, 4, &sce_outlen_result, &sce_clause, &sce_within_us, &sce_took_us);",
        "if (SCE_EXPECT_FALSE(sce_outlen_result > 4)) {",
        "sce_record.result.assign(sce_out_result, sce_out_result + sce_outlen_result);",
        "const int sce_kind = ::stamp_enter_note(actions_->stamp(), sce_arg_0.c_str(), \
         sce_arg_1.data(), sce_arg_1.size(), &sce_clause, &sce_within_us, &sce_took_us);",
    ] {
        assert!(
            pack.contains(needle),
            "the machine writes `{needle}`:\n{pack}"
        );
    }
    let at = |needle: &str| pack.find(needle).expect("held above");
    assert!(
        at("if (SCE_EXPECT_FALSE(sce_outlen_result > 4)) {") < at("sce_record.result.assign("),
        "the count is held to the bound before the bytes are read:\n{pack}"
    );
}

/// The amendment for a call that carries a byte string and a text: a call
/// converts nothing between the two. A text the machine computes is refused
/// for a byte string, given to a call or to an action; a byte string answered
/// is refused for a text variable, where the same answer is taken into a byte
/// string variable (the accepted case above). Red if the start site lets a text
/// stand for the byte string as a host's typed request does, or if the action's
/// judge stops asking the argument's type.
#[test]
fn a_call_converts_nothing_between_a_text_and_a_byte_string() {
    let (ok, out) = run_beside(
        BESIDE_STAMP,
        &["check", "-l", "rust"],
        &stamp_caller(
            "tag",
            r#"
      <param name="name" expr="who"/>
      <param name="frame" expr="who"/>"#,
            "title",
            "",
        ),
    );
    assert!(
        !ok && out.contains("the parameter of a seam a call converts no text into"),
        "a text was taken for a byte-string parameter of a call:\n{out}"
    );
    let (ok, out) = run_beside(
        BESIDE_STAMP,
        &["check", "-l", "rust"],
        &stamp_caller("pack", NAME_ONLY, "title", ""),
    );
    assert!(
        !ok,
        "a byte string answered was taken into a text variable:\n{out}"
    );
    let (ok, out) = run_beside(
        BESIDE_STAMP,
        &["check", "-l", "rust"],
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("who", "who")),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("converts nothing between a text and a byte string"),
        "a text was taken for a byte-string parameter of an action:\n{out}"
    );
}

/// The amendment for a call that carries a byte string and a text: an action
/// lends its argument in the parameter's type, made with no `Result` under the
/// bound the build proves of it, so an argument whose bound is past the
/// parameter's is refused, saying to assign it to a variable of that type
/// first. Red if the action's judge stops comparing the two bounds, which the
/// machine would then break at run time.
#[test]
fn an_argument_past_its_parameters_bound_is_refused_on_the_action() {
    let (ok, out) = run_beside(
        BESIDE_STAMP,
        &["check", "-l", "rust"],
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("long", "raw")),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("holds up to 32 bytes, past the 8 of the parameter 'name'"),
        "a string[32] was lent to a string[8] parameter:\n{out}"
    );
}

/// A `sce-static` statechart that calls the operation `tag` of the standard
/// seam `sce:std/crypto/mac.scxml`, which answers a record, and imports the
/// enumeration of its outcome as `outcome`: on `tagged` it keeps the tag the
/// completion carries in `_event.data.tag`, and on any other outcome it leaves
/// for `refused`.
const MAC_CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="signing" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="sce:std/crypto/mac.scxml" as="mac"/>
  <sce:import kind="enum" src="sce:std/crypto/mac_outcome.scxml" as="outcome"/>
  <datamodel>
    <data id="key" sce:type="string[64]" expr="'licence'"/>
    <data id="message" sce:type="bytes[4096]" expr="'ab'"/>
    <data id="code" sce:type="bytes[32]" expr="''"/>
  </datamodel>
  <state id="signing">
    <invoke type="sce:seam" id="sign" sce:operation="mac.tag">
      <param name="key_id" expr="key"/>
      <param name="message" expr="message"/>
    </invoke>
    <transition event="done.invoke.sign" cond="_event.data.outcome === outcome.tagged" target="signed">
      <assign location="code" expr="_event.data.tag"/>
    </transition>
    <transition event="done.invoke.sign" cond="_event.data.outcome !== outcome.tagged" target="refused"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="signed"/>
  <final id="refused"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// The amendment of 2026-12-07: a call of an operation that answers a record
/// carries the record field by field, its completion's `_event.data.<field>`
/// each of the field's type, an enumeration's in the statechart's own and a
/// byte string's at its bound. Red if `seam_call::judge` refuses a record
/// result, or types the completion by a `result` field in place of the
/// record's.
#[test]
fn a_call_carries_a_record_an_operation_answers_field_by_field() {
    let (ok, out) = run_beside(&[], &["check", "-l", "rust"], MAC_CALLER);
    assert!(ok, "the call of mac.tag is read:\n{out}");
    let (ok, out) = run_beside(
        &[],
        &["check", "-l", "rust"],
        &MAC_CALLER.replace("_event.data.tag", "_event.data.result"),
    );
    assert!(
        !ok,
        "a completion of a record was read as one of a value:\n{out}"
    );
}

/// The amendment of 2026-12-07: the Rust start site builds the completion of a
/// record from the record the seam answers, field by field: the enumeration
/// crossed back into the machine's type and the byte string copied into the
/// record's storage. Red if `seam_call::rust_call_sites` writes a `result`
/// field for a record, or reads a field of it by another name.
#[test]
fn the_rust_machine_builds_a_records_completion_field_by_field() {
    let code = generated_rust_beside(&[], &[], MAC_CALLER).expect("the Rust machine is written");
    for needle in [
        "self.actions.mac().tag(&seam_arg_key_id, &seam_arg_message)",
        "&CallerSignResult { outcome: CallerOutcomeEnumFromDocument(result.outcome), \
         tag: result.tag.into_storage() }.wire()",
        "fn CallerOutcomeEnumFromDocument(v: mac_outcome::MacOutcome) -> CallerOutcomeEnum {",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// The amendment for a C11 machine that calls a seam: the C11 start site holds
/// the record the operation answers in the type its unit declares and fills
/// the completion from it field by field, the enumeration as the value it is
/// and the byte string copied to the record's bound. Red if
/// `seam_call::c11_call_sites` fills a `result` field for a record, or reads
/// the answer whole where the completion holds its fields.
#[test]
fn the_c11_machine_builds_a_records_completion_field_by_field() {
    let code = generated_c11_beside(&[], MAC_CALLER).expect("the C11 machine is written");
    for needle in [
        "    MacTaggedPayload_t sce_result;\n",
        "const bool sce_kept = mac_call_tag(sm->actions.mac(sm->actions.user_data), \
         &sce_arg_0, &sce_arg_1, &sce_result, &sce_fault);",
        "sce_record.outcome = sce_result.outcome;",
        "sce_record.tag_len = sce_result.tag.len; memcpy(sce_record.tag, sce_result.tag.data, \
         sce_result.tag.len < sizeof(sce_record.tag) ? sce_result.tag.len : \
         sizeof(sce_record.tag));",
        "deliver_seam_call_outcome(sm, \"done.invoke.sign\", \"sign\",",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert!(
        !code.contains("sce_record.result"),
        "the completion of a record holds no `result` field:\n{code}"
    );
}

/// The amendment for a C++ machine that calls a seam: the C++ start site
/// hands the entry a place for each field of the record the operation
/// answers, in the order its schema declares them, and fills the completion
/// from the places, the enumeration through the machine's type of it and the
/// byte string at the count the body gave. Red if `seam_call::cpp_call_sites`
/// takes a record back through one place, or fills a `result` field for it.
#[test]
fn the_cpp_machine_builds_a_records_completion_field_by_field() {
    let code = generated_cpp_beside(&[], MAC_CALLER).expect("the C++ machine is written");
    for needle in [
        "uint64_t sce_out_outcome = 0;",
        "uint8_t sce_out_tag[32] = {}; size_t sce_outlen_tag = 0;",
        "const int sce_kind = ::mac_enter_tag(actions_->mac(), sce_arg_0.c_str(), \
         sce_arg_1.data(), sce_arg_1.size(), &sce_out_outcome, sce_out_tag, 32, &sce_outlen_tag, \
         &sce_clause, &sce_within_us, &sce_took_us);",
        "const auto sce_variant_outcome = \
         CallerOutcomeEnumFromUnderlying(static_cast<uint8_t>(sce_out_outcome));",
        "if (SCE_EXPECT_FALSE(sce_outlen_tag > 32)) {",
        "SignResult sce_record{};",
        "sce_record.outcome = *sce_variant_outcome;",
        "sce_record.tag.assign(sce_out_tag, sce_out_tag + sce_outlen_tag);",
        "engine.completeSeamCall(\"sign\", sce_record.wire());",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert!(
        !code.contains("sce_record.result") && !code.contains("sce_out_result"),
        "the completion of a record holds no `result` field:\n{code}"
    );
}

/// A record that marks two of its fields (docs/adr/0109, D14): the subject
/// names a person, the token is never written, and the code is of no mark.
const VERDICT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="verdict"
       sce:event-name="vault.opened">
  <datamodel>
    <data id="subject" sce:type="string[16]" sce:direction="in" sce:sensitivity="personal"/>
    <data id="token" sce:type="bytes[8]" sce:direction="in" sce:sensitivity="secret"/>
    <data id="code" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// [`VERDICT`] with no mark.
fn unmarked_verdict() -> String {
    VERDICT
        .replace(r#" sce:sensitivity="personal""#, "")
        .replace(r#" sce:sensitivity="secret""#, "")
}

/// A seam whose operation `open` answers the record [`VERDICT`].
const VAULT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="vault">
  <sce:import kind="event-schema" src="verdict.scxml" as="verdict"/>
  <sce:operation name="open" result="record:verdict">
    <sce:param name="key" type="uint16"/>
  </sce:operation>
</scxml>
"#;

/// A `sce-static` statechart that calls `vault.open` and logs each field of
/// the completion, each `<log>` on a row of its own, its label naming what it
/// logs: the personal subject, the length of the secret token, and the code.
const VAULT_CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="vault.scxml" as="vault"/>
  <datamodel>
    <data id="key" sce:type="uint16" expr="7"/>
  </datamodel>
  <state id="asking">
    <invoke type="sce:seam" id="open" sce:operation="vault.open">
      <param name="key" expr="key"/>
    </invoke>
    <transition event="done.invoke.open" target="opened">
      <log label="logged_subject" expr="_event.data.subject"/>
      <log label="logged_token" expr="len(_event.data.token)"/>
      <log label="logged_code" expr="_event.data.code"/>
    </transition>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="opened"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// The rows of `code` that hold `label`.
fn rows<'c>(code: &'c str, label: &str) -> Vec<&'c str> {
    code.lines().filter(|row| row.contains(label)).collect()
}

/// What each lane that calls a seam writes for [`VAULT_CALLER`] beside
/// [`VAULT`] and `verdict`, the record its operation answers: each lane's name
/// with its code.
fn vault_callers(verdict: &str) -> Vec<(&'static str, String)> {
    let beside = [("vault.scxml", VAULT), ("verdict.scxml", verdict)];
    vec![
        (
            "rust",
            generated_rust_beside(&beside, &[], VAULT_CALLER)
                .unwrap_or_else(|why| panic!("the Rust machine is written:\n{why}")),
        ),
        (
            "c11",
            generated_c11_beside(&beside, VAULT_CALLER)
                .unwrap_or_else(|why| panic!("the C11 machine is written:\n{why}")),
        ),
        (
            "cpp",
            generated_cpp_beside(&beside, VAULT_CALLER)
                .unwrap_or_else(|why| panic!("the C++ machine is written:\n{why}")),
        ),
    ]
}

/// docs/adr/0109, D14, held of the completion of a call of a seam (docs/adr/0170,
/// the amendment of 2026-12-08 on the marks of a completion): a field of
/// `_event.data` keeps the mark the record the operation answers declares on
/// it, so a `<log>` of the personal subject writes `sce-personal` and one of a
/// value computed from the secret token writes `sce-secret`, on every lane that
/// calls a seam, while the unmarked code is logged as it is. Red if
/// `forge::seam::ResultRecord::of` reads no mark, if `seam_call`'s `judge`
/// derives the completion with none, or if `seam_call::resolve` does not hold
/// the derived record's marks under its identity
/// (`SCXMLModel::imported_marks`): each wrote the subject and the token's
/// length in the clear.
#[test]
fn a_log_of_a_marked_field_of_a_completion_writes_its_marker() {
    for (lane, code) in vault_callers(VERDICT) {
        for (label, marker) in [
            ("logged_subject", "sce-personal"),
            ("logged_token", "sce-secret"),
        ] {
            let held = rows(&code, label);
            assert!(
                held.iter().any(|row| row.contains(marker)),
                "{lane}: `{label}` is logged as `{marker}`; its rows:\n{}",
                held.join("\n")
            );
        }
        let plain = rows(&code, "logged_code");
        assert!(
            !plain.is_empty()
                && plain
                    .iter()
                    .all(|row| !row.contains("sce-secret") && !row.contains("sce-personal")),
            "{lane}: the code is logged as it is; its rows:\n{}",
            plain.join("\n")
        );
    }
}

/// The control of the case above: the same call of the same seam, whose record
/// marks no field, logs every field as it is. What the marker rests on is the
/// record's own declaration and nothing of the call.
#[test]
fn a_completion_of_an_unmarked_record_logs_every_field_as_it_is() {
    for (lane, code) in vault_callers(&unmarked_verdict()) {
        assert!(
            !code.contains("sce-secret") && !code.contains("sce-personal"),
            "{lane}: no marker where the record marks no field:\n{code}"
        );
    }
}

/// A `sce-static` statechart that draws bytes from the standard source of
/// random bytes and logs how many it was given, and how many it asked for.
const DRAWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="drawing" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="sce:std/crypto/random_source.scxml" as="random"/>
  <sce:import kind="enum" src="sce:std/crypto/random_outcome.scxml" as="outcome"/>
  <datamodel>
    <data id="want" sce:type="uint16" expr="16"/>
  </datamodel>
  <state id="drawing">
    <invoke type="sce:seam" id="draw" sce:operation="random.draw">
      <param name="length" expr="want"/>
    </invoke>
    <transition event="done.invoke.draw" cond="_event.data.outcome === outcome.drawn" target="drawn">
      <log label="logged_drawn" expr="len(_event.data.bytes)"/>
      <log label="logged_asked" expr="want"/>
    </transition>
    <transition event="done.invoke.draw" cond="_event.data.outcome !== outcome.drawn" target="refused"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="drawn"/>
  <final id="refused"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// The standard seam `sce:std/crypto/random_source.scxml` answers the record
/// `random_drawn`, which marks the bytes it drew secret: a statechart that
/// logs a value computed from them writes `sce-secret`, and what it asked for
/// is logged as it is. Red for the reasons of
/// [`a_log_of_a_marked_field_of_a_completion_writes_its_marker`], on the record
/// of the standard library.
#[test]
fn the_bytes_the_standard_random_source_draws_are_secret_in_a_log() {
    let lanes = [
        (
            "rust",
            generated_rust_beside(&[], &[], DRAWER).expect("the Rust machine is written"),
        ),
        (
            "c11",
            generated_c11_beside(&[], DRAWER).expect("the C11 machine is written"),
        ),
        (
            "cpp",
            generated_cpp_beside(&[], DRAWER).expect("the C++ machine is written"),
        ),
    ];
    for (lane, code) in lanes {
        let drawn = rows(&code, "logged_drawn");
        assert!(
            drawn.iter().any(|row| row.contains("sce-secret")),
            "{lane}: the length of the drawn bytes is logged as `sce-secret`; its rows:\n{}",
            drawn.join("\n")
        );
        let asked = rows(&code, "logged_asked");
        assert!(
            !asked.is_empty() && asked.iter().all(|row| !row.contains("sce-secret")),
            "{lane}: what was asked for is logged as it is; its rows:\n{}",
            asked.join("\n")
        );
    }
}
