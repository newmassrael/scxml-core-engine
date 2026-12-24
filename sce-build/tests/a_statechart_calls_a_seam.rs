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
//! - A call carries a `bool` or an integer that may be absent as a parameter,
//!   handed to the operation in its own type and a field of no request, and,
//!   with a text that may be absent, as the result or a field of the record an
//!   operation answers; a text that may be absent given as a parameter and a
//!   byte string that may be absent are refused in words of their own (the
//!   amendment for a value that may be absent).
//! - A call carries a list of a count of integers or of texts as a parameter,
//!   given by the name of a list variable whose type fits the parameter's and
//!   a field of no request: each lane copies it into the form the seam takes
//!   it in and lends it. Any other argument, a list of another element and a
//!   list an operation answers are refused as `validation/seam-call` (the
//!   amendment for a value that may be absent).
//! - A call of an operation that waits (docs/adr/0243, D1) is a host-run
//!   invocation of the Rust machine: its preconditions are checked where it
//!   starts and its body is written for the runner of the host. An action, a
//!   parameter no request carries, the C11 and C++ lanes and the document
//!   model each refuse it by name.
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
    Ok(read("caller_sm.h"))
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
             and a text, a bool, an integer or a byte string that may be absent, a list of \
             a count of integers or of texts an operation takes, and a record of the values \
             an operation answers, field by field: a handle is the world's alone, and a \
             fixed array joins",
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
        // The argument and the answer are held in the machine's scratch, never
        // in a local of the start (docs/adr/0175, D11).
        "        struct { uint16_t a0; uint16_t result; } start_reserve;\n",
        "    } seam_calls;\n",
        "SCE_SM_FN static void caller_start_seam_call_reserve(caller_t *sm) {\n    \
         sm->scratch.seam_calls.start_reserve.a0 = ",
        "    sce_seam_fault_t sce_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };\n    \
         memset(&(sm->scratch.seam_calls.start_reserve.result), 0, \
         sizeof(sm->scratch.seam_calls.start_reserve.result));\n",
        "const bool sce_kept = stock_call_reserve(sm->actions.stock(sm->actions.user_data), \
         sm->scratch.seam_calls.start_reserve.a0, \
         &(sm->scratch.seam_calls.start_reserve.result), &sce_fault);",
        "caller_invoke_reserve_result_t sce_record;",
        "sce_record.result = sm->scratch.seam_calls.start_reserve.result;",
        "if (caller_invoke_reserve_result_wire(&sce_record, sm->scratch.answer, \
         sizeof(sm->scratch.answer))) {",
        "deliver_seam_call_outcome(sm, \"done.invoke.reserve\", \"reserve\",",
        "sce_fault.kind == SCE_SEAM_FAULT_TIMEOUT ? SCE_SEAM_TIMEOUT_EVENT : \
         SCE_SEAM_CONTRACT_EVENT,",
        "outcome.has_host_invoke_token = true;\n    \
         outcome.host_invoke_token = sm->started_host_invokes.next_token++;",
        "            caller_start_seam_call_reserve(sm);\n",
        "if (actions == NULL || actions->stock == NULL) {",
        "static bool caller_invoke_reserve_result_wire(const caller_invoke_reserve_result_t *result, char *out, \
         size_t cap) {",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    for absent in [
        "sce_arg_0",
        "sce_result",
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
            .all(|line| !(line.contains("_invoker_of_") && line.contains("seam"))),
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
        "{ sm->scratch.seam_calls.act_stock_call_release.a0 = ",
        "sce_seam_fault_t sce_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u }; \
         if (!stock_call_release(sm->actions.stock(sm->actions.user_data), \
         sm->scratch.seam_calls.act_stock_call_release.a0, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
        "        struct { uint16_t a0; } act_stock_call_release;\n",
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
        "    sm->scratch.seam_calls.start_send.a0 = ",
        "        struct { Priority_t a0; TxResult_t result; } start_send;\n",
        "const bool sce_kept = relay_call_send(sm->actions.relay(sm->actions.user_data), \
         sm->scratch.seam_calls.start_send.a0, &(sm->scratch.seam_calls.start_send.result), \
         &sce_fault);",
        "    tx_result_enum_t result;\n",
        "sce_record.result = sm->scratch.seam_calls.start_send.result;",
        "{ sm->scratch.seam_calls.act_relay_call_mark.a0 = ",
        "        struct { Priority_t a0; } act_relay_call_mark;\n",
        "if (!relay_call_mark(sm->actions.relay(sm->actions.user_data), \
         sm->scratch.seam_calls.act_relay_call_mark.a0, \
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
/// is built, as `error.execution`. A machine that makes a call of a seam has
/// that event whether or not a transition of it names the event: the call is
/// an `<invoke>` of a type no SCXML processor runs, and every such invocation
/// gives the machine `error.execution` (`analyzer::add_system_events`), so
/// the refusal is raised by the document as written and by one that takes the
/// event by name alike. Red if the number is narrowed before it is compared,
/// so that 256 is taken for the variant 0, if the completion is filled from a
/// number no variant declares, or if the refusal is dropped in silence.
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
    let raising = doc.replace(
        r#"<transition event="error.seam.contract" target="broken"/>"#,
        r#"<transition event="error.seam.contract" target="broken"/>
    <transition event="error.execution" target="broken"/>"#,
    );
    assert_ne!(raising, doc, "the document takes error.execution by name");
    let named = generated_cpp_beside(BESIDE_RELAY, &raising).expect("the C++ machine is written");
    for (code, written) in [
        (&code, "as written"),
        (&named, "that names error.execution"),
    ] {
        assert!(
            code.contains("::SCE::Common::ErrorReason::PayloadRefused") && code.contains(why),
            "an answer no variant declares is refused as error.execution by the document \
             {written}:\n{code}"
        );
    }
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
        // Each is filled where the machine holds the call's arguments, never
        // made in a frame and copied (docs/adr/0175, D11).
        "        struct { sce_static_string_8_t a0; sce_static_bytes_4_t a1; \
         sce_static_string_16_t result; } start_call;\n",
        "        struct { sce_static_string_8_t a0; sce_static_bytes_4_t a1; } \
         act_stamp_call_note;\n",
        "(sm->scratch.seam_calls.start_call.a0).data[sce_at_] = sce_text_[sce_at_];",
        "(sm->scratch.seam_calls.start_call.a1).len = sce_held_;",
        "const bool sce_kept = stamp_call_tag(sm->actions.stamp(sm->actions.user_data), \
         &sm->scratch.seam_calls.start_call.a0, &sm->scratch.seam_calls.start_call.a1, \
         &(sm->scratch.seam_calls.start_call.result), &sce_fault);",
        "sm->scratch.seam_calls.start_call.result.data[\
         sizeof(sm->scratch.seam_calls.start_call.result.data) - 1u] = '\\0'; \
         sce_record.result = sm->scratch.seam_calls.start_call.result.data;",
        "(sm->scratch.seam_calls.act_stamp_call_note.a0).data[sce_at_] = sce_text_[sce_at_];",
        "if (!stamp_call_note(sm->actions.stamp(sm->actions.user_data), \
         &sm->scratch.seam_calls.act_stamp_call_note.a0, \
         &sm->scratch.seam_calls.act_stamp_call_note.a1, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            tag.contains(needle),
            "the machine writes `{needle}`:\n{tag}"
        );
    }
    // The functions that fill a buffer from a value stand declared beside the
    // types they fill (`c_string_storage_def`); no argument is made by one.
    for absent in [
        "= sce_static_string_8_of(",
        "= sce_static_bytes_4_of(",
        "sce_arg_",
    ] {
        assert!(
            !tag.contains(absent),
            "no argument is made in a frame and copied: `{absent}`\n{tag}"
        );
    }
    let pack = generated_c11_beside(
        BESIDE_STAMP,
        &stamp_caller("pack", NAME_ONLY, "packed", &note("'abc'", "'ab'")),
    )
    .expect("the C11 machine is written");
    for needle in [
        "        struct { sce_static_string_8_t a0; sce_static_bytes_4_t result; } start_call;\n",
        "const bool sce_kept = stamp_call_pack(sm->actions.stamp(sm->actions.user_data), \
         &sm->scratch.seam_calls.start_call.a0, \
         &(sm->scratch.seam_calls.start_call.result), &sce_fault);",
        "sce_record.result_len = sm->scratch.seam_calls.start_call.result.len; \
         memcpy(sce_record.result, sm->scratch.seam_calls.start_call.result.data, \
         sm->scratch.seam_calls.start_call.result.len < sizeof(sce_record.result) ? \
         sm->scratch.seam_calls.start_call.result.len : sizeof(sce_record.result));",
        "if (!stamp_call_note(sm->actions.stamp(sm->actions.user_data), \
         &sm->scratch.seam_calls.act_stamp_call_note.a0, \
         &sm->scratch.seam_calls.act_stamp_call_note.a1, \
         &sce_fault)) { raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            pack.contains(needle),
            "the machine writes `{needle}`:\n{pack}"
        );
    }
}

/// docs/adr/0175, D11: a C11 machine writes a join of strings an argument of a
/// call of a seam computes into the buffer its scratch holds for joins, from
/// the buffer's start, whether the call is an invocation's or an action's,
/// and the buffer is as long as the join. Red if a site or an action writes
/// the join on the stack, or if the machine's buffer leaves out the joins of
/// either.
#[test]
fn the_c11_machine_writes_a_join_a_seam_is_handed_into_its_buffer_for_joins() {
    let site = generated_c11_beside(
        BESIDE_STAMP,
        &stamp_caller(
            "tag",
            r#"
      <param name="name" expr="'ab' + 'c'"/>
      <param name="frame" expr="raw"/>"#,
            "title",
            &note("who", "raw"),
        ),
    )
    .expect("the C11 machine is written");
    let action = generated_c11_beside(
        BESIDE_STAMP,
        &stamp_caller("tag", NAME_AND_FRAME, "title", &note("'abcd' + 'e'", "raw")),
    )
    .expect("the C11 machine is written");
    for (code, needles) in [
        (
            &site,
            [
                "SCE_FORGE_CONCAT(&sm->scratch.joined[0], 4, sce_forge_wire_string(\"ab\"), \
                 sce_forge_wire_string(\"c\"))",
                "    char joined[4];\n",
            ],
        ),
        (
            &action,
            [
                "SCE_FORGE_CONCAT(&sm->scratch.joined[0], 6, sce_forge_wire_string(\"abcd\"), \
                 sce_forge_wire_string(\"e\"))",
                "    char joined[6];\n",
            ],
        ),
    ] {
        for needle in needles {
            assert!(
                code.contains(needle),
                "the machine writes `{needle}`:\n{code}"
            );
        }
        assert!(
            !code.contains("SCE_FORGE_CONCAT((char["),
            "no join is written on the stack:\n{code}"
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
        // The answer is held in the machine's scratch, never in a local of the
        // start (docs/adr/0175, D11).
        "        struct { sce_static_string_64_t a0; mac_bytes_mac_message_t a1; \
         MacTaggedPayload_t result; } start_sign;\n",
        "const bool sce_kept = mac_call_tag(sm->actions.mac(sm->actions.user_data), \
         &sm->scratch.seam_calls.start_sign.a0, &sm->scratch.seam_calls.start_sign.a1, \
         &(sm->scratch.seam_calls.start_sign.result), &sce_fault);",
        "sce_record.outcome = sm->scratch.seam_calls.start_sign.result.outcome;",
        "sce_record.tag_len = sm->scratch.seam_calls.start_sign.result.tag.len; \
         memcpy(sce_record.tag, sm->scratch.seam_calls.start_sign.result.tag.data, \
         sm->scratch.seam_calls.start_sign.result.tag.len < sizeof(sce_record.tag) ? \
         sm->scratch.seam_calls.start_sign.result.tag.len : sizeof(sce_record.tag));",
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

/// A `sce-static` statechart that finishes a sign-in through the standard
/// identity seam and logs claims of the completion, each `<log>` on a row of
/// its own, its label naming what it logs: the three that name a person, the
/// issuer, and the subject once more out of the text variable it was assigned
/// to.
const FINISHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="finishing" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="sce:std/auth/identity.scxml" as="identity"/>
  <sce:import kind="enum" src="sce:std/auth/identity_finish_outcome.scxml" as="outcome"/>
  <datamodel>
    <data id="flow" sce:type="string[64]" expr="'flow-1'"/>
    <data id="returned" sce:type="string[256]" expr="'code=code-1&amp;state=state-1'"/>
    <data id="who" sce:type="string[256]" expr="''"/>
  </datamodel>
  <state id="finishing">
    <invoke type="sce:seam" id="finish" sce:operation="identity.finish">
      <param name="flow_id" expr="flow"/>
      <param name="callback" expr="returned"/>
    </invoke>
    <transition event="done.invoke.finish" cond="_event.data.outcome === outcome.verified" target="admitted">
      <log label="logged_subject" expr="_event.data.subject"/>
      <log label="logged_email" expr="len(_event.data.email)"/>
      <log label="logged_name" expr="_event.data.name"/>
      <log label="logged_issuer" expr="_event.data.issuer"/>
      <assign location="who" expr="_event.data.subject"/>
      <log label="logged_copy" expr="who"/>
    </transition>
    <transition event="done.invoke.finish" cond="_event.data.outcome !== outcome.verified" target="refused"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="admitted"/>
  <final id="refused"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// The record `identity_finished` that `sce:std/auth/identity.scxml` answers
/// marks the subject, the email and the name personal (docs/adr/0212, D4): a
/// statechart that logs one, or a value computed from one, writes
/// `sce-personal`; the issuer, which the record does not mark, is logged as
/// it is, and so is the subject out of a text variable of no mark it was
/// assigned to, since the mark is the field's and not the value's. On Rust,
/// the lane the worked example of the seam runs on. Red if
/// `identity_finished.scxml` stops marking one of the three, or for the
/// reasons of [`a_log_of_a_marked_field_of_a_completion_writes_its_marker`],
/// on this record.
#[test]
fn the_claims_of_a_sign_in_that_name_a_person_are_personal_in_a_log() {
    let code = generated_rust_beside(&[], &[], FINISHER)
        .unwrap_or_else(|why| panic!("the Rust machine is written:\n{why}"));
    for label in ["logged_subject", "logged_email", "logged_name"] {
        let held = rows(&code, label);
        assert!(
            held.iter().any(|row| row.contains("sce-personal")),
            "`{label}` is logged as `sce-personal`; its rows:\n{}",
            held.join("\n")
        );
    }
    for label in ["logged_issuer", "logged_copy"] {
        let plain = rows(&code, label);
        assert!(
            !plain.is_empty() && plain.iter().all(|row| !row.contains("sce-personal")),
            "`{label}` is logged as it is; its rows:\n{}",
            plain.join("\n")
        );
    }
}

/// A record two of whose fields may be absent, a number and a text, beside one
/// that never is.
const READING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="reading"
       sce:event-name="meter.read">
  <datamodel>
    <data id="at" sce:type="optional&lt;int64&gt;" sce:direction="in"/>
    <data id="unit" sce:type="optional&lt;string[16]&gt;" sce:direction="in"/>
    <data id="count" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A seam whose operations carry a value that may be absent: `read` takes an
/// `optional<uint32>` beside a `uint16` and answers the record [`READING`];
/// `peek` takes an `optional<uint32>` alone and answers one; `limit_to`, an
/// effect, takes one; `named` takes a text that may be absent, which a call
/// does not carry; `tagged` answers a byte string that may be, and `sealed`
/// and `stamp`, of no effect, take one, each of which a call carries.
const METER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="meter">
  <sce:import kind="event-schema" src="reading.scxml" as="reading"/>
  <sce:operation name="read" result="record:reading">
    <sce:param name="limit" type="optional&lt;uint32&gt;"/>
    <sce:param name="slot" type="uint16"/>
  </sce:operation>
  <sce:operation name="peek" result="optional&lt;uint32&gt;">
    <sce:param name="limit" type="optional&lt;uint32&gt;"/>
  </sce:operation>
  <sce:operation name="limit_to">
    <sce:param name="limit" type="optional&lt;uint32&gt;"/>
  </sce:operation>
  <sce:operation name="named" result="uint8">
    <sce:param name="name" type="optional&lt;string[8]&gt;"/>
  </sce:operation>
  <sce:operation name="tagged" result="optional&lt;bytes[4]&gt;"/>
  <sce:operation name="sealed" result="uint8">
    <sce:param name="seal" type="optional&lt;bytes[4]&gt;"/>
  </sce:operation>
  <sce:operation name="stamp">
    <sce:param name="seal" type="optional&lt;bytes[4]&gt;"/>
  </sce:operation>
</scxml>
"#;

/// The documents every case of [`meter_caller`] is written beside.
const BESIDE_METER: &[(&str, &str)] = &[("meter.scxml", METER), ("reading.scxml", READING)];

/// The `<param>`s of a call of `meter.read`: the limit from a variable that
/// may be absent, and the slot.
const LIMIT_AND_SLOT: &str = r#"
      <param name="limit" expr="ceiling"/>
      <param name="slot" expr="slot"/>"#;

/// The `<param>` of a call of `meter.peek`.
const LIMIT_ONLY: &str = r#"
      <param name="limit" expr="ceiling"/>"#;

/// What a transition takes of the completion of `meter.read`: the two fields
/// that may be absent, each into a variable of its own type.
const AT_AND_UNIT: &str = r#"
      <assign location="at" expr="_event.data.at"/>
      <assign location="unit" expr="_event.data.unit"/>"#;

/// What a transition takes of the completion of `meter.peek`.
const SEEN: &str = r#"
      <assign location="seen" expr="_event.data.result"/>"#;

/// An action that calls `meter.limit_to` with the argument `limit`.
fn limit_to(limit: &str) -> String {
    format!(
        r#"<sce:action name="meter.limit_to" effect="notice"><sce:arg name="limit" expr="{limit}"/></sce:action>"#
    )
}

/// A `sce-static` statechart that imports [`METER`] as `meter`, of an
/// `optional<uint32>` `ceiling` and `seen`, a `uint32` `base`, a `uint16`
/// `slot`, an `optional<int64>` `at`, an `optional<string[16]>` `unit`, and
/// an `optional<bytes[4]>` `seal` and `tag`. In
/// its state `asking` it runs `action` as it enters, calls
/// `meter.<operation>` with the `<param>`s `params`, and runs `taken` on the
/// completion.
fn meter_caller(operation: &str, params: &str, taken: &str, action: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="meter.scxml" as="meter"/>
  <datamodel>
    <data id="ceiling" sce:type="optional&lt;uint32&gt;" expr="null"/>
    <data id="seen" sce:type="optional&lt;uint32&gt;" expr="null"/>
    <data id="base" sce:type="uint32" expr="4"/>
    <data id="slot" sce:type="uint16" expr="2"/>
    <data id="at" sce:type="optional&lt;int64&gt;" expr="null"/>
    <data id="unit" sce:type="optional&lt;string[16]&gt;" expr="null"/>
    <data id="seal" sce:type="optional&lt;bytes[4]&gt;" expr="null"/>
    <data id="tag" sce:type="optional&lt;bytes[4]&gt;" expr="null"/>
  </datamodel>
  <state id="asking">
    <onentry>
      {action}
    </onentry>
    <invoke type="sce:seam" id="call" sce:operation="meter.{operation}">{params}
    </invoke>
    <transition event="done.invoke.call" target="answered">{taken}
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

/// The amendment for a value that may be absent: a call gives an
/// `optional<uint32>` parameter a variable of that type, `null`, or a present
/// number, which is lifted, and takes an `optional<uint32>` result and the
/// fields of a record that may be absent each into a variable of its type; an
/// action gives the same. A value of another type is refused where it is
/// written, and so is an argument whose evaluation can fail, as
/// `validation/seam-call`. Red if `seam_call::carried` refuses the type, if
/// the `<param>` is judged as the text of a request, which has no spelling
/// for an absent value, or if `static_datamodel`'s `handed_param` stops
/// holding the argument to its parameter.
#[test]
fn a_call_carries_a_value_that_may_be_absent_both_ways() {
    for (operation, params, taken, action) in [
        ("read", LIMIT_AND_SLOT, AT_AND_UNIT, limit_to("ceiling")),
        ("peek", LIMIT_ONLY, SEEN, limit_to("null")),
        (
            "peek",
            r#"
      <param name="limit" expr="null"/>"#,
            SEEN,
            limit_to("base"),
        ),
        (
            "peek",
            r#"
      <param name="limit" expr="base"/>"#,
            SEEN,
            limit_to("7"),
        ),
    ] {
        let (ok, out) = run_beside(
            BESIDE_METER,
            &["check", "-l", "rust"],
            &meter_caller(operation, params, taken, &action),
        );
        assert!(
            ok,
            "meter.{operation} with{params} and {action} is read:\n{out}"
        );
    }
    let (ok, out) = run_beside(
        BESIDE_METER,
        &["check", "-l", "rust"],
        &meter_caller(
            "peek",
            r#"
      <param name="limit" expr="true"/>"#,
            SEEN,
            "",
        ),
    );
    assert!(
        !ok,
        "a truth value was taken for a number that may be absent:\n{out}"
    );
    let (ok, out) = run_beside(
        BESIDE_METER,
        &["check", "-l", "rust"],
        &meter_caller(
            "peek",
            r#"
      <param name="limit" expr="base + 1"/>"#,
            SEEN,
            "",
        ),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("can fail as it is evaluated"),
        "an argument that can fail was handed to a call:\n{out}"
    );
}

/// The amendment for a value that may be absent: of the values that may be
/// absent a call carries a `bool`, an integer and a byte string, and a text
/// where an operation answers one. A text that may be absent given as a
/// parameter is refused on the call, in the words of that rule and not of a
/// fixed array's. Red if `seam_call::carried` admits one no lane of C11
/// holds, or stops telling a parameter from an answer.
#[test]
fn a_value_that_may_be_absent_no_lane_holds_is_refused_on_the_call() {
    let (ok, out) = run_beside(
        BESIDE_METER,
        &["check", "-l", "rust"],
        &meter_caller(
            "named",
            r#"
      <param name="name" expr="null"/>"#,
            "",
            "",
        ),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains(
                "of the values that may be absent a call carries a bool, an integer and a \
                 byte string, and a text where an operation answers one"
            ),
        "meter.named is refused by the rule of a value that may be absent:\n{out}"
    );
}

/// docs/adr/0212, the order of work, step 6: a call takes a byte string that
/// may be absent by the name of the variable that holds it, an invocation's
/// as an action's, and answers one into a variable of its type. Any other
/// argument, `null` among them, which no expression of C11 makes, is refused
/// where it is written as `validation/seam-call`. Red if
/// `seam_call::carried` refuses the byte string either way (the
/// `ValueType::Bytes` arm of its value that may be absent), or if
/// `seam_call::given_by_name` stops holding the argument to a variable.
#[test]
fn a_call_carries_a_byte_string_that_may_be_absent_both_ways() {
    let seal = r#"
      <param name="seal" expr="seal"/>"#;
    let tag = r#"
      <assign location="tag" expr="_event.data.result"/>"#;
    let stamp = r#"<sce:action name="meter.stamp" effect="notice"><sce:arg name="seal" expr="seal"/></sce:action>"#;
    for (operation, params, taken, action) in [("sealed", seal, "", stamp), ("tagged", "", tag, "")]
    {
        for lane in ["rust", "c11", "cpp"] {
            let (ok, out) = run_beside(
                BESIDE_METER,
                &["check", "-l", lane],
                &meter_caller(operation, params, taken, action),
            );
            assert!(ok, "meter.{operation} is read for {lane}:\n{out}");
        }
    }
    let (ok, out) = run_beside(
        BESIDE_METER,
        &["check", "-l", "rust"],
        &meter_caller(
            "sealed",
            r#"
      <param name="seal" expr="null"/>"#,
            "",
            "",
        ),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("by the name of the variable that holds it whole"),
        "a byte string that may be absent was given by an expression:\n{out}"
    );
}

/// docs/adr/0212, the order of work, step 6: the statechart gauge and the seam
/// meter it calls, which the compiled lanes run
/// (backends/rust/tests/tests/a_statechart_carries_a_byte_string_that_may_be_absent_to_a_seam_body.rs,
/// backends/c/tests/integration/test_a_statechart_calls_a_seam.c and
/// tests/integration/AStatechartCallsASeamTest.cpp), are generated for each
/// lane that calls a seam, the machine holding the byte string that may be
/// absent in the type each lane lends the seam. Red if a lane refuses either
/// document, so that the lane's build of them breaks.
#[test]
fn the_gauge_the_compiled_lanes_run_is_generated_for_each_of_them() {
    let documents = repo_root().join("backends/rust/seam-conformance/documents");
    let read = |name: &str| {
        std::fs::read_to_string(documents.join(name)).unwrap_or_else(|why| panic!("{name}: {why}"))
    };
    let (meter, gauge) = (read("meter.scxml"), read("gauge.scxml"));
    let beside: &[(&str, &str)] = &[("meter.scxml", meter.as_str())];
    let rust = generated_rust_beside(beside, &[], &gauge).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        rust.contains("let seam_arg_seal: Option<"),
        "the Rust machine lends the seam's type:\n{rust}"
    );
    let c11 = generated_c11_beside(beside, &gauge).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        c11.contains("sce_optional_bytes_4_t a0;"),
        "the C11 machine holds the seam's struct:\n{c11}"
    );
    let cpp = generated_cpp_beside(beside, &gauge).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        cpp.contains(
            "int meter_enter_sealed(struct meter_caller *sce_seam_caller, bool sce_seam_has_seal, "
        ),
        "the C++ machine declares the entry:\n{cpp}"
    );
}

/// The amendment for a value that may be absent: the Rust start site hands
/// the operation a parameter that may be absent from a binding of the typed
/// value the machine computes, and writes no field of the request for it; the
/// request holds the parameters that are always given, and none is built for
/// a call every parameter of which is handed over. The completion holds a
/// number that may be absent as the seam answered it and a text that may be
/// absent copied where it is present. Red if the start site reads the
/// parameter back from the request, whose text has no spelling for an absent
/// value, or builds a request of no field.
#[test]
fn the_rust_machine_hands_a_value_that_may_be_absent_over_in_its_own_type() {
    let read = generated_rust_beside(
        BESIDE_METER,
        &[],
        &meter_caller("read", LIMIT_AND_SLOT, AT_AND_UNIT, &limit_to("ceiling")),
    )
    .expect("the Rust machine is written");
    for needle in [
        "let seam_arg_limit = ",
        "self.actions.meter().read(seam_arg_limit, \
         ::sce_rust_runtime::request_field(&request, \"slot\"))",
        "pub slot: u16,",
        "pub at: Option<i64>,",
        "pub unit: Option<::sce_rust_runtime::SceString>,",
        "{ at: result.at, unit: result.unit.as_ref().map(|present| \
         ::sce_rust_runtime::SceString::from(present.as_str())), count: result.count }.wire()",
        "match self.actions.meter().limit_to(sce_arg_0)",
    ] {
        assert!(
            read.contains(needle),
            "the machine writes `{needle}`:\n{read}"
        );
    }
    assert!(
        !read.contains("pub limit:") && !read.contains("request_field(&request, \"limit\")"),
        "the request holds no field of a parameter handed over in its own type:\n{read}"
    );
    let peek = generated_rust_beside(
        BESIDE_METER,
        &[],
        &meter_caller("peek", LIMIT_ONLY, SEEN, ""),
    )
    .expect("the Rust machine is written");
    for needle in [
        "let seam_arg_limit = ",
        "self.actions.meter().peek(seam_arg_limit)",
        "{ result }.wire()",
        "pub result: Option<u32>,",
    ] {
        assert!(
            peek.contains(needle),
            "the machine writes `{needle}`:\n{peek}"
        );
    }
    assert!(
        !peek.contains("let request = sce_rust_runtime::HostInvokeRequest {"),
        "a call every parameter of which is handed over builds no request:\n{peek}"
    );
}

/// The amendment for a value that may be absent: the C11 machine holds a
/// parameter that may be absent in the struct `sce/c/forge/optional.h` gives
/// its element and passes it as it is, an invocation's as an action's; the
/// answer is taken in the same struct, the completion's field is that struct
/// too, and a text's buffer is ended at its bound before the completion takes
/// it. The source includes the wire writer the completion writes such a field
/// through. Red if the struct is passed by its address, which the seam's
/// function does not take, if the text a body answered is read with no end,
/// or if the completion is written with no writer of an absent value.
#[test]
fn the_c11_machine_passes_a_value_that_may_be_absent_as_the_struct_it_is() {
    let read = generated_c11_beside(
        BESIDE_METER,
        &meter_caller("read", LIMIT_AND_SLOT, AT_AND_UNIT, &limit_to("ceiling")),
    )
    .expect("the C11 machine is written");
    for needle in [
        // The arguments and the answer are held in the machine's scratch, never
        // in a local of the start (docs/adr/0175, D11).
        "        struct { sce_optional_uint32_t a0; uint16_t a1; ReadingPayload_t result; } \
         start_call;\n",
        "    sm->scratch.seam_calls.start_call.a0 = sm->policy.v_ceiling;\n",
        "const bool sce_kept = meter_call_read(sm->actions.meter(sm->actions.user_data), \
         sm->scratch.seam_calls.start_call.a0, sm->scratch.seam_calls.start_call.a1, \
         &(sm->scratch.seam_calls.start_call.result), &sce_fault);",
        "    sce_optional_int64_t at;\n",
        "    sce_optional_string_16_t unit;\n",
        "sce_record.at = sm->scratch.seam_calls.start_call.result.at;",
        "sm->scratch.seam_calls.start_call.result.unit.value.data[\
         sizeof(sm->scratch.seam_calls.start_call.result.unit.value.data) - 1u] = '\\0'; \
         sce_record.unit = sm->scratch.seam_calls.start_call.result.unit;",
        "sce_record.count = sm->scratch.seam_calls.start_call.result.count;",
        "#include <sce/c/forge/wire.h>",
        "{ sm->scratch.seam_calls.act_meter_call_limit_to.a0 = sm->policy.v_ceiling; ",
        "if (!meter_call_limit_to(sm->actions.meter(sm->actions.user_data), \
         sm->scratch.seam_calls.act_meter_call_limit_to.a0, &sce_fault)) { \
         raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            read.contains(needle),
            "the machine writes `{needle}`:\n{read}"
        );
    }
    let peek = generated_c11_beside(BESIDE_METER, &meter_caller("peek", LIMIT_ONLY, SEEN, ""))
        .expect("the C11 machine is written");
    for needle in [
        "        struct { sce_optional_uint32_t a0; sce_optional_uint32_t result; } start_call;\n",
        "const bool sce_kept = meter_call_peek(sm->actions.meter(sm->actions.user_data), \
         sm->scratch.seam_calls.start_call.a0, &(sm->scratch.seam_calls.start_call.result), \
         &sce_fault);",
        "    sce_optional_uint32_t result;\n",
        "sce_record.result = sm->scratch.seam_calls.start_call.result;",
    ] {
        assert!(
            peek.contains(needle),
            "the machine writes `{needle}`:\n{peek}"
        );
    }
}

/// The amendment for a value that may be absent: the C++ machine holds a
/// parameter that may be absent as a `std::optional` for the call and hands
/// the entry whether it is present and its value, an invocation's as an
/// action's; each field of the answer that may be absent is taken through a
/// flag and a place, and fills the completion only where the flag says the
/// entry answered one, a text from a buffer of its bound and a terminator's.
/// The machine declares the entry of each operation that has one. Red if the
/// machine reads the value of an absent argument, fills a field the entry
/// answered absent, or declares an entry over a value none carries.
#[test]
fn the_cpp_machine_hands_a_value_that_may_be_absent_as_a_flag_and_a_value() {
    let read = generated_cpp_beside(
        BESIDE_METER,
        &meter_caller("read", LIMIT_AND_SLOT, AT_AND_UNIT, &limit_to("ceiling")),
    )
    .expect("the C++ machine is written");
    for needle in [
        "int meter_enter_read(struct meter_caller *sce_seam_caller, bool sce_seam_has_limit, \
         uint32_t limit, uint16_t slot, bool *sce_seam_outhas_at, int64_t *sce_seam_out_at, \
         bool *sce_seam_outhas_unit, char *sce_seam_out_unit, size_t sce_seam_outcap_unit, \
         uint16_t *sce_seam_out_count, ",
        "const std::optional<uint32_t> sce_arg_0 = ",
        "bool sce_outhas_at = false; int64_t sce_out_at{};",
        "bool sce_outhas_unit = false; char sce_out_unit[17] = {};",
        "const int sce_kind = ::meter_enter_read(actions_->meter(), sce_arg_0.has_value(), \
         sce_arg_0.value_or(uint32_t{}), sce_arg_1, &sce_outhas_at, &sce_out_at, \
         &sce_outhas_unit, sce_out_unit, sizeof(sce_out_unit), &sce_out_count, &sce_clause, \
         &sce_within_us, &sce_took_us);",
        "if (sce_outhas_at) { sce_record.at = sce_out_at; }",
        "if (sce_outhas_unit) { sce_record.unit = std::string(sce_out_unit); }",
        "sce_record.count = sce_out_count;",
        "const int sce_kind = ::meter_enter_limit_to(actions_->meter(), sce_arg_0.has_value(), \
         sce_arg_0.value_or(uint32_t{}), &sce_clause, &sce_within_us, &sce_took_us);",
    ] {
        assert!(
            read.contains(needle),
            "the machine writes `{needle}`:\n{read}"
        );
    }
    assert_eq!(
        entry_declarations(&read, "meter").len(),
        6,
        "read, peek, limit_to, tagged, sealed and stamp have an entry each:\n{read}"
    );
    assert!(
        !read.contains("meter_enter_named"),
        "an operation over a value no entry carries has none:\n{read}"
    );
}

/// docs/adr/0212, the order of work, step 6: each lane hands an operation a
/// byte string that may be absent from the variable the argument names, in
/// the seam's own type of it, and takes one back. Rust makes the `Option` of
/// the seam's type from the variable's bytes and lends it, and holds the
/// answer in the storage its records choose; C11 fills the struct the seam
/// takes where the machine holds the call's arguments and passes its address,
/// and takes the answer in the struct the record holds too; C++ hands an
/// entry whether it is present, its bytes and their count, and fills the
/// completion only where the entry answered one, of no more bytes than its
/// type holds. The writer of the C11 completion refuses an answer whose count
/// is past its buffer. Red if a lane passes the machine's own type, passes the
/// C11 struct by value, reads the bytes of an absent value, or if
/// `generator::c11_record_wire_of` writes a byte string that may be absent
/// without holding its count to its buffer.
#[test]
fn every_lane_hands_a_byte_string_that_may_be_absent_over_and_takes_one_back() {
    let seal = r#"
      <param name="seal" expr="seal"/>"#;
    let tag = r#"
      <assign location="tag" expr="_event.data.result"/>"#;
    let sealed = meter_caller("sealed", seal, "", "");
    let tagged = meter_caller("tagged", "", tag, "");

    let rust =
        generated_rust_beside(BESIDE_METER, &[], &sealed).expect("the Rust machine is written");
    for needle in [
        "let seam_arg_seal: Option<",
        "within::<4>(sce_present) });",
        "self.actions.meter().sealed(&seam_arg_seal)",
    ] {
        assert!(
            rust.contains(needle),
            "the machine writes `{needle}`:\n{rust}"
        );
    }
    let rust =
        generated_rust_beside(BESIDE_METER, &[], &tagged).expect("the Rust machine is written");
    assert!(
        rust.contains("result: result.map(|present| present.into_storage())"),
        "the completion holds the answer in the record's storage:\n{rust}"
    );

    let c11 = generated_c11_beside(BESIDE_METER, &sealed).expect("the C11 machine is written");
    for needle in [
        "sce_optional_bytes_4_t a0;",
        "memset(&(sm->scratch.seam_calls.start_call.a0), 0, \
         sizeof(sm->scratch.seam_calls.start_call.a0)); \
         (sm->scratch.seam_calls.start_call.a0).present = (sm->policy.v_seal).present;",
        "meter_call_sealed(sm->actions.meter(sm->actions.user_data), \
         &sm->scratch.seam_calls.start_call.a0, ",
    ] {
        assert!(
            c11.contains(needle),
            "the machine writes `{needle}`:\n{c11}"
        );
    }
    let c11 = generated_c11_beside(BESIDE_METER, &tagged).expect("the C11 machine is written");
    for needle in [
        "sce_record.result = sm->scratch.seam_calls.start_call.result;",
        "if (result->result.present && result->result.value.len > \
         sizeof(result->result.value.data)) {",
    ] {
        assert!(
            c11.contains(needle),
            "the machine writes `{needle}`:\n{c11}"
        );
    }

    let cpp = generated_cpp_beside(BESIDE_METER, &sealed).expect("the C++ machine is written");
    for needle in [
        "int meter_enter_sealed(struct meter_caller *sce_seam_caller, bool sce_seam_has_seal, \
         const uint8_t *seal, size_t sce_seam_len_seal, ",
        "const std::optional<std::vector<uint8_t>> sce_arg_0 = ",
        "sce_arg_0.has_value(), sce_arg_0.has_value() ? sce_arg_0->data() : nullptr, \
         sce_arg_0.has_value() ? sce_arg_0->size() : size_t{0}",
    ] {
        assert!(
            cpp.contains(needle),
            "the machine writes `{needle}`:\n{cpp}"
        );
    }
    let cpp = generated_cpp_beside(BESIDE_METER, &tagged).expect("the C++ machine is written");
    for needle in [
        "uint8_t sce_out_result[4] = {};",
        ".emplace(sce_out_result, sce_out_result + sce_outlen_result); }",
    ] {
        assert!(
            cpp.contains(needle),
            "the machine writes `{needle}`:\n{cpp}"
        );
    }
}

/// A seam whose operations carry a list of a count: `admit` takes one of
/// `uint32` and one of `string[16]` beside a `uint16` and answers a `uint8`;
/// `post`, an effect, takes one of `string[16]`; `flagged` takes one of
/// `bool`, and `known` answers one, neither of which a call carries.
const ROSTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="roster">
  <sce:operation name="admit" result="uint8">
    <sce:param name="levels" type="list&lt;uint32&gt;[8]"/>
    <sce:param name="labels" type="list&lt;string[16]&gt;[4]"/>
    <sce:param name="slot" type="uint16"/>
  </sce:operation>
  <sce:operation name="post">
    <sce:param name="labels" type="list&lt;string[16]&gt;[4]"/>
  </sce:operation>
  <sce:operation name="flagged" result="uint8">
    <sce:param name="flags" type="list&lt;bool&gt;[4]"/>
  </sce:operation>
  <sce:operation name="known" result="list&lt;uint32&gt;[8]"/>
</scxml>
"#;

/// The documents every case of [`roster_caller`] is written beside.
const BESIDE_ROSTER: &[(&str, &str)] = &[("roster.scxml", ROSTER)];

/// The `<param>`s of a call of `roster.admit` that give each list parameter
/// the list variable `levels` and `labels` name, and the slot.
fn admitted(levels: &str, labels: &str) -> String {
    format!(
        r#"
      <param name="levels" expr="{levels}"/>
      <param name="labels" expr="{labels}"/>
      <param name="slot" expr="slot"/>"#
    )
}

/// An action that calls `roster.post` with the argument `labels`.
fn post(labels: &str) -> String {
    format!(
        r#"<sce:action name="roster.post" effect="notice"><sce:arg name="labels" expr="{labels}"/></sce:action>"#
    )
}

/// A `sce-static` statechart that imports [`ROSTER`] as `roster`, of a
/// `list<uint32>[4]` `ranks` and a `list<string[8]>[4]` `known`, each within
/// the bounds of the parameter it is given to; a `list<uint32>[16]` `wide` and
/// a `list<string[32]>[4]` `lengthy`, each past them; a `list<bool>[4]`
/// `flags`; a `uint16` `slot` and a `uint8` `seen`. In its state `asking`
/// it runs `action` as it enters, calls `roster.<operation>` with the
/// `<param>`s `params`, and takes the result of the completion into `seen`.
fn roster_caller(operation: &str, params: &str, action: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="roster.scxml" as="roster"/>
  <datamodel>
    <data id="ranks" sce:type="list&lt;uint32&gt;[4]"/>
    <data id="known" sce:type="list&lt;string[8]&gt;[4]"/>
    <data id="wide" sce:type="list&lt;uint32&gt;[16]"/>
    <data id="lengthy" sce:type="list&lt;string[32]&gt;[4]"/>
    <data id="flags" sce:type="list&lt;bool&gt;[4]"/>
    <data id="slot" sce:type="uint16" expr="2"/>
    <data id="seen" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="asking">
    <onentry>
      {action}
    </onentry>
    <invoke type="sce:seam" id="call" sce:operation="roster.{operation}">{params}
    </invoke>
    <transition event="done.invoke.call" target="answered">
      <assign location="seen" expr="_event.data.result"/>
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

/// The amendment for a value that may be absent: a call carries a list of a
/// count of integers or of texts into an operation, an invocation's parameter
/// as an action's, given by the name of a list variable whose element and
/// bound fit the parameter's. Red if `seam_call::carried` refuses such a
/// list, or if the judge of either form reads the name as an expression,
/// which a list variable is none of.
#[test]
fn a_call_carries_a_list_of_a_count_into_an_operation() {
    let (ok, out) = run_beside(
        BESIDE_ROSTER,
        &["check", "-l", "rust"],
        &roster_caller("admit", &admitted("ranks", "known"), &post("known")),
    );
    assert!(
        ok,
        "roster.admit and roster.post are each given a list:\n{out}"
    );
}

/// The amendment for a value that may be absent: a list parameter is given
/// the name of a list variable that fits it, and nothing else. A value that is
/// no list, a list of more elements than the parameter holds, one of longer
/// texts and one of another element are each refused on the call, an
/// invocation's as an action's, saying which; a list of `bool` and a list an
/// operation answers are refused by the rule of what a call carries. Red if
/// `seam_call::list_argument` stops holding the variable's type to the
/// parameter's, so that the copy a site makes could not compile or would cut
/// a list, or if `carried` admits a list a lane hands over no value of.
#[test]
fn a_list_parameter_is_given_a_list_variable_that_fits_it_or_refused() {
    for (params, action, said) in [
        (
            admitted("slot", "known"),
            String::new(),
            "by the name of the list variable that holds it whole: 'slot' names none",
        ),
        (
            admitted("wide", "known"),
            String::new(),
            "which may hold more than",
        ),
        (
            admitted("ranks", "lengthy"),
            String::new(),
            "which may hold more than",
        ),
        (
            admitted("known", "known"),
            String::new(),
            "where a uint32 is expected",
        ),
        (
            admitted("ranks", "known"),
            post("slot"),
            "by the name of the list variable that holds it whole: 'slot' names none",
        ),
        (
            admitted("ranks", "known"),
            post("lengthy"),
            "which may hold more than",
        ),
    ] {
        let (ok, out) = run_beside(
            BESIDE_ROSTER,
            &["check", "-l", "rust"],
            &roster_caller("admit", &params, &action),
        );
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"") && out.contains(said),
            "roster.admit with{params} and {action} is refused with `{said}`:\n{out}"
        );
    }
    for (operation, params) in [
        (
            "flagged",
            r#"
      <param name="flags" expr="flags"/>"#,
        ),
        ("known", ""),
    ] {
        let (ok, out) = run_beside(
            BESIDE_ROSTER,
            &["check", "-l", "rust"],
            &roster_caller(operation, params, ""),
        );
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"")
                && out.contains(
                    "of the lists of a count a call carries one of fixed-width integers and \
                     one of texts, where an operation takes one"
                ),
            "roster.{operation} is refused by the rule of a list of a count:\n{out}"
        );
    }
}

/// The amendment for a value that may be absent: the Rust start site copies
/// each list variable into the seam's own type of the list, a text through
/// the seam's type of one, and lends the copy; the request holds the
/// parameters that are no list, and an action copies and lends alike. Red if
/// the site reads a list back from the request, which holds no field of one,
/// or passes the machine's own list, whose bound and storage are not the
/// seam's.
#[test]
fn the_rust_machine_copies_a_list_into_the_seams_type_and_lends_it() {
    let code = generated_rust_beside(
        BESIDE_ROSTER,
        &[],
        &roster_caller("admit", &admitted("ranks", "known"), &post("known")),
    )
    .expect("the Rust machine is written");
    let home = "::sce_rust_runtime::portable";
    let names = format!("{home}::BoundedList<super::roster::RosterText16, 4, {home}::Inline>");
    for needle in [
        format!(
            "let seam_arg_levels: {home}::BoundedList<u32, 8, {home}::Inline> = \
             {home}::BoundedList::widened(&self.v_ranks);"
        ),
        format!(
            "let seam_arg_labels: {names} = {home}::BoundedList::widened_map(&self.v_known, \
             super::roster::RosterText16::widened);"
        ),
        "self.actions.roster().admit(&seam_arg_levels, &seam_arg_labels, \
         ::sce_rust_runtime::request_field(&request, \"slot\"))"
            .to_string(),
        "pub slot: u16,".to_string(),
        format!(
            "let sce_arg_0: {names} = {home}::BoundedList::widened_map(&self.v_known, \
             super::roster::RosterText16::widened);"
        ),
        "match self.actions.roster().post(&sce_arg_0)".to_string(),
    ] {
        assert!(
            code.contains(&needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert!(
        !code.contains("pub levels:")
            && !code.contains("pub labels:")
            && !code.contains("request_field(&request, \"levels\")"),
        "the request holds no field of a list handed over in its own type:\n{code}"
    );
}

/// The amendment for a value that may be absent: the C11 machine fills the
/// struct the seam's header holds a list in from the list variable, element
/// by element up to the count the variable holds, a text copied into its
/// buffer up to its bound, where the machine's scratch holds the call's
/// arguments (docs/adr/0175, D11), and passes the struct by its address, an
/// invocation's as an action's. Red if the struct is passed by value, which
/// the seam's function does not take, if the site copies the machine's own
/// struct, whose members and bound are not the seam's, or if it reads past
/// the count the variable holds.
#[test]
fn the_c11_machine_fills_the_seams_list_from_its_variable_and_lends_it() {
    let code = generated_c11_beside(
        BESIDE_ROSTER,
        &roster_caller("admit", &admitted("ranks", "known"), &post("known")),
    )
    .expect("the C11 machine is written");
    for needle in [
        // Each list is filled where the machine's scratch holds the call's
        // arguments, never made in a frame and copied (docs/adr/0175, D11).
        "    memset(&(sm->scratch.seam_calls.start_call.a0), 0, \
         sizeof(sm->scratch.seam_calls.start_call.a0)); for (size_t sce_item_0 = 0u; \
         sce_item_0 < sm->policy.v_ranks.len && sce_item_0 < 8u; ++sce_item_0) { \
         (sm->scratch.seam_calls.start_call.a0).items[sce_item_0] = \
         sm->policy.v_ranks.data[sce_item_0]; \
         (sm->scratch.seam_calls.start_call.a0).len = sce_item_0 + 1u; }",
        "    memset(&(sm->scratch.seam_calls.start_call.a1), 0, \
         sizeof(sm->scratch.seam_calls.start_call.a1)); for (size_t sce_item_1 = 0u; \
         sce_item_1 < sm->policy.v_known.len && sce_item_1 < 4u; ++sce_item_1) { \
         { const char *const sce_text_ = sm->policy.v_known.data[sce_item_1].data; ",
        "    sm->scratch.seam_calls.start_call.a2 = sm->policy.v_slot;\n",
        "const bool sce_kept = roster_call_admit(sm->actions.roster(sm->actions.user_data), \
         &sm->scratch.seam_calls.start_call.a0, &sm->scratch.seam_calls.start_call.a1, \
         sm->scratch.seam_calls.start_call.a2, &(sm->scratch.seam_calls.start_call.result), \
         &sce_fault);",
        "{ memset(&(sm->scratch.seam_calls.act_roster_call_post.a0), 0, \
         sizeof(sm->scratch.seam_calls.act_roster_call_post.a0)); for (size_t sce_item_0 = 0u; ",
        "if (!roster_call_post(sm->actions.roster(sm->actions.user_data), \
         &sm->scratch.seam_calls.act_roster_call_post.a0, &sce_fault)) { \
         raise_seam_breach(sm, &sce_fault); return; } }",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// A seam whose operations carry a list of a count of integers alone, the
/// lists a C++ machine holds: `rank` takes one of `uint32` beside a `uint16`
/// and answers a `uint8`; `mark`, an effect, takes one of `uint32`; and
/// `flagged` takes one of `bool`, which no call carries.
const TALLY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="tally">
  <sce:operation name="rank" result="uint8">
    <sce:param name="levels" type="list&lt;uint32&gt;[8]"/>
    <sce:param name="slot" type="uint16"/>
  </sce:operation>
  <sce:operation name="mark">
    <sce:param name="levels" type="list&lt;uint32&gt;[8]"/>
  </sce:operation>
  <sce:operation name="flagged" result="uint8">
    <sce:param name="flags" type="list&lt;bool&gt;[4]"/>
  </sce:operation>
</scxml>
"#;

/// A `sce-static` statechart that imports [`TALLY`] as `tally`, of a
/// `list<uint32>[4]` `ranks`, a `uint16` `slot` and a `uint8` `seen` and of no
/// list of texts. In its state `asking` it calls `tally.mark` with `ranks` as
/// it enters, calls `tally.rank` with `ranks` and `slot`, and takes the result
/// of the completion into `seen`.
const TALLY_CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="tally.scxml" as="tally"/>
  <datamodel>
    <data id="ranks" sce:type="list&lt;uint32&gt;[4]"/>
    <data id="slot" sce:type="uint16" expr="2"/>
    <data id="seen" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="asking">
    <onentry>
      <sce:action name="tally.mark" effect="notice"><sce:arg name="levels" expr="ranks"/></sce:action>
    </onentry>
    <invoke type="sce:seam" id="call" sce:operation="tally.rank">
      <param name="levels" expr="ranks"/>
      <param name="slot" expr="slot"/>
    </invoke>
    <transition event="done.invoke.call" target="answered">
      <assign location="seen" expr="_event.data.result"/>
    </transition>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="answered"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// The amendment for a value that may be absent: the C++ machine hands an
/// entry a list of integers as its elements and their count, copied out of
/// the list variable, an invocation's as an action's; the machine declares
/// the entry of each operation that has one, and an operation over a list no
/// entry carries has none. A C++ machine holds no list of texts (docs/adr/0086,
/// section 7.3): a statechart that declares one is refused on the variable,
/// before any call of it is read, so the entry's form of a list of texts
/// serves a caller of another language alone. Red if the machine hands over
/// the elements of a temporary or a count that is not the list's, declares an
/// entry over a list of `bool`, or writes a machine over a list of texts it
/// does not hold.
#[test]
fn the_cpp_machine_hands_a_list_over_as_its_elements_and_their_count() {
    let code = generated_cpp_beside(&[("tally.scxml", TALLY)], TALLY_CALLER)
        .expect("the C++ machine is written");
    for needle in [
        "int tally_enter_rank(struct tally_caller *sce_seam_caller, const uint32_t *levels, \
         size_t sce_seam_len_levels, uint16_t slot, uint8_t *sce_seam_out, ",
        "int tally_enter_mark(struct tally_caller *sce_seam_caller, const uint32_t *levels, \
         size_t sce_seam_len_levels, ",
        "const std::vector<uint32_t> sce_arg_0(v_ranks.begin(), v_ranks.end());",
        "const int sce_kind = ::tally_enter_rank(actions_->tally(), sce_arg_0.data(), \
         sce_arg_0.size(), sce_arg_1, &sce_out_result, &sce_clause, &sce_within_us, \
         &sce_took_us);",
        "const int sce_kind = ::tally_enter_mark(actions_->tally(), sce_arg_0.data(), \
         sce_arg_0.size(), &sce_clause, &sce_within_us, &sce_took_us);",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert_eq!(
        entry_declarations(&code, "tally").len(),
        2,
        "rank and mark have an entry each:\n{code}"
    );
    assert!(
        !code.contains("tally_enter_flagged"),
        "an operation over a list no entry carries has none:\n{code}"
    );
    let refused = generated_cpp_beside(
        BESIDE_ROSTER,
        &roster_caller("admit", &admitted("ranks", "known"), &post("known")),
    )
    .expect_err("a C++ machine holds no list of texts");
    assert!(
        refused.contains("<data id=\"known\">: `string[8]` in a statechart's variable")
            && refused.contains("has no cpp lowering of its string yet"),
        "the list of texts is refused on its variable: {refused}"
    );
}

/// A seam whose operations wait (docs/adr/0243, D1): `fetch`, of a value
/// parameter and a value result, due within 5000 microseconds and refusing a
/// zero key where the call starts; `mark`, of no result, which an action
/// cannot call; and `maybe`, whose parameter may be absent, which no request
/// carries. Its world makes the handle of a call's identity, `call`, and
/// takes it in its world call.
const LOOKUP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="lookup">
  <sce:world>
    <sce:call name="answer" result="uint16">
      <sce:param name="asked" type="handle:call"/>
      <sce:param name="key" type="uint16"/>
    </sce:call>
  </sce:world>
  <sce:operation name="fetch" result="uint16" waits="true">
    <sce:param name="key" type="uint16"/>
    <sce:returns within="5000us"/>
    <sce:require cond="key &gt; 0"/>
    <sce:ensure cond="result &gt;= key"/>
  </sce:operation>
  <sce:operation name="mark" waits="true">
    <sce:param name="key" type="uint16"/>
  </sce:operation>
  <sce:operation name="maybe" result="uint16" waits="true">
    <sce:param name="key" type="optional&lt;uint16&gt;"/>
  </sce:operation>
  <sce:operation name="note">
    <sce:param name="key" type="uint16"/>
  </sce:operation>
</scxml>
"#;

/// The documents every case of [`asker`] is written beside.
const BESIDE_LOOKUP: &[(&str, &str)] = &[("lookup.scxml", LOOKUP)];

/// A `sce-static` statechart that imports [`LOOKUP`] as `lookup` and, in its
/// state `asking`, makes the call `<invoke{invoke}>` of the children
/// `children` and runs `action` as it enters.
fn asker(invoke: &str, children: &str, action: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="asking" datamodel="sce-static" name="caller">
  <sce:import kind="seam" src="lookup.scxml" as="lookup"/>
  <datamodel>
    <data id="key" sce:type="uint16" expr="7"/>
    <data id="maybe" sce:type="optional&lt;uint16&gt;" expr="null"/>
    <data id="got" sce:type="uint16" expr="0"/>
  </datamodel>
  <state id="asking">
    <onentry>{action}</onentry>
    <invoke{invoke}>{children}
    </invoke>
    <transition event="done.invoke.fetch" target="answered">
      <assign location="got" expr="_event.data.result"/>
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

/// The `<invoke>` attributes of a call of `lookup.fetch`.
const FETCH: &str = r#" type="sce:seam" id="fetch" sce:operation="lookup.fetch""#;

/// The one `<param>` of [`FETCH`].
const KEY: &str = r#"
      <param name="key" expr="key"/>"#;

/// `sce-codegen generate -l <language>` of the seam [`LOOKUP`], written as
/// `lookup.scxml` in a directory of its own: every file it writes of the
/// extension `extension`, joined, or what it said when it refused.
fn generated_lookup(language: &str, extension: &str) -> Result<String, String> {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("lookup.scxml");
    std::fs::write(&path, LOOKUP).expect("write the seam");
    let out_dir = dir.path().join("out");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", language])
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
        if path.extension().is_some_and(|ext| ext == extension) {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    Ok(code)
}

/// docs/adr/0243, D1: the Rust unit of a seam whose operation waits gives the
/// world the making of the handle of a call's identity, hands the body that
/// handle, checks the preconditions in a function of their own, which the
/// machine asks where the call starts, and does not time the call. Red if the
/// world is not asked for the handle, if the body is not handed it, or if the
/// checked caller times a call the engine holds to its deadline.
#[test]
fn the_rust_unit_of_an_operation_that_waits_hands_the_body_its_calls_identity() {
    let code = generated_lookup("rust", "rs").expect("the seam's unit is written");
    for needle in [
        "    type Call;\n",
        "    fn call(&mut self, identity: &[u8]) -> Self::Call;\n",
        "    fn answer(&mut self, asked: Self::Call, key: u16) -> u16;\n",
        "    fn fetch(&mut self, world: &mut W, call: W::Call, key: u16) -> u16;\n",
        "    fn fetch(&mut self, sce_identity: &[u8], key: u16) -> Result<u16, LookupFault>;\n",
        "pub fn admit_fetch(key: u16) -> Result<(), LookupFault> {\n",
        "        admit_fetch(key)?;\n        let sce_call = self.world.call(sce_identity);\n",
    ] {
        assert!(code.contains(needle), "the unit writes `{needle}`:\n{code}");
    }
    assert!(
        !code.contains("operation: \"fetch\",\n                within_us"),
        "the caller does not time a call that waits:\n{code}"
    );
}

/// docs/adr/0243, D10: a seam whose operation waits has no C11 interface,
/// refused by name. Red if `render_seam_c11` writes a header of it.
#[test]
fn the_c11_lane_refuses_a_seam_whose_operation_waits() {
    let refused = generated_lookup("c11", "h").expect_err("no C11 header");
    assert!(
        refused.contains("feature unsupported in this language")
            && refused.contains("seam 'lookup': the operation `fetch` waits")
            && refused.contains("is generated for Rust alone"),
        "{refused}"
    );
}

/// docs/adr/0243, D1: a statechart's call of an operation that waits holds its
/// argument to the request, checks the preconditions where it starts, starts
/// a host-run invocation the engine serves, cancels it as its state exits,
/// and tells the engine the call's deadline; its body is written for the
/// host's runner, which hands the checked caller the call's identity. Red if
/// the start site calls the body on the engine's thread, if the exit does not
/// cancel the call, or if the engine is not told its deadline.
#[test]
fn the_rust_machine_hands_a_call_that_waits_to_the_runner_of_its_host() {
    let code = generated_rust_beside(BESIDE_LOOKUP, &[], &asker(FETCH, KEY, ""))
        .expect("the Rust machine is written");
    for needle in [
        "super::lookup::admit_fetch(::sce_rust_runtime::request_field(&request, \"key\"))",
        "sce_rust_runtime::Engine::perform_seam_call(self, engine, request)",
        "cancel_host_invoke(",
        "fn waiting_seam_call(invoke_id: &str) -> Option<::sce_rust_runtime::WaitingSeamCall>",
        "within_us: Some(5000)",
        "pub fn caller_seam_call_bodies<S: CallerSeams>(",
        "Some(waiting_seam_call_fetch::<S>)",
        "seams.lookup().fetch(identity, ::sce_rust_runtime::request_field(request, \"key\"))",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
    assert!(
        !code.contains("complete_seam_call("),
        "the call is not made where it starts:\n{code}"
    );
}

/// docs/adr/0243, D1: a machine that calls an operation that waits holds the
/// host it is handed once, shared with the bodies of its calls, which it
/// serves over that host; its acts and its other reaches of the host go
/// through the same lock, and its host crosses the runner's threads. Red if
/// the policy holds the host apart from what the bodies run over (`actions: A`,
/// or no `seam_calls`), if an act reaches the host past the lock
/// (`native_action::rust_host_receiver`), or if the seams' trait does not ask
/// `Send`.
#[test]
fn the_rust_machine_that_makes_a_call_that_waits_holds_its_host_once() {
    let note = r#"<sce:action name="lookup.note" effect="notice"><sce:arg name="key" expr="key"/></sce:action>"#;
    let code = generated_rust_beside(BESIDE_LOOKUP, &[], &asker(FETCH, KEY, note))
        .expect("the Rust machine is written");
    for needle in [
        "pub trait CallerSeams: Send {",
        "    actions: ::sce_rust_runtime::SharedHost<A>,\n",
        "::sce_rust_runtime::SharedHost::new(actions)",
        "    pub fn actions(&self) -> ::std::sync::MutexGuard<'_, A> {\n        self.actions.held()\n",
        "    fn seam_calls(&self) -> Option<::sce_rust_runtime::SeamCalls> {\n        \
         Some(self.actions.seam_calls(caller_seam_call_bodies::<A>))\n",
        "self.actions.held().lookup().note(",
        "self.actions.held().told_calls(tell);",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// docs/adr/0243, D1: an action ends where it starts, so it cannot call an
/// operation that waits, which completes as an invocation does; and a call
/// that waits is started again from the request a saved state holds, so it
/// carries each argument in it. Red if `native_action` or `seam_call::judge`
/// stop refusing either.
#[test]
fn what_a_call_that_waits_cannot_be_is_refused() {
    let mark = r#"<sce:action name="lookup.mark" effect="notice"><sce:arg name="key" expr="key"/></sce:action>"#;
    let maybe = r#" type="sce:seam" id="fetch" sce:operation="lookup.maybe""#;
    for (doc, said) in [
        (asker(FETCH, KEY, mark), "the operation 'mark' waits"),
        (
            asker(maybe, "\n      <param name=\"key\" expr=\"maybe\"/>", ""),
            "a restore starts its call again",
        ),
    ] {
        let (ok, out) = run_beside(BESIDE_LOOKUP, &["check"], &doc);
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"") && out.contains(said),
            "refused as validation/seam-call with `{said}`:\n{out}"
        );
    }
}

/// docs/adr/0243, D10: C11 and C++ call a seam on the machine's thread and
/// keep no running call in a saved state, so each refuses a call of an
/// operation that waits by name. Red if `refuse_unserved` lets either lane
/// write the call as one that ends where it starts.
#[test]
fn the_c11_and_cpp_lanes_refuse_a_call_that_waits_by_name() {
    let doc = asker(FETCH, KEY, "");
    for language in [Language::C11, Language::Cpp] {
        let lane = HostLane::Generated(language).wire_name();
        let (ok, out) = run_beside(BESIDE_LOOKUP, &["check", "-l", lane], &doc);
        assert!(
            !ok && out.contains("generate/unsupported-feature")
                && out.contains("sce:operation=\\\"lookup.fetch\\\"")
                && out.contains(&format!(
                    "the {lane} lane does not call an operation that waits"
                )),
            "{lane} refuses the call by name:\n{out}"
        );
    }
}

/// docs/adr/0243, D1: the model of a call of an operation that waits reads
/// the call as made at its start, and each outcome, the answer, the breach of
/// its postcondition and the timeout alike, as its completion, held with the
/// state that made the call until a step of the environment puts it on the
/// external queue. Red if `Writer::site_text` refuses the call again, puts
/// its outcome on the queue at its start, or the module's agreement with
/// Appendix D leaves out the environment's step.
#[test]
fn the_model_of_a_call_that_waits_holds_its_completion() {
    let doc = asker(FETCH, KEY, "");
    let (ok, flat) = run_beside(BESIDE_LOOKUP, &["model", "--flat"], &doc);
    assert!(ok, "the flat module is written:\n{flat}");
    for expected in [
        "     extq |-> <<>>,\n     wait |-> <<[state |-> \"asking\",\n",
        "WaitingCalls == 1\n",
        "\\/ \\E i \\in 1..WaitingCalls : Complete(i)\n",
    ] {
        assert!(flat.contains(expected), "missing {expected:?} in\n{flat}");
    }
    let (ok, module) = run_beside(BESIDE_LOOKUP, &["model"], &doc);
    assert!(ok, "the module is written:\n{module}");
    let agreement = "/\\ CanComplete = Ref!CanComplete\n";
    assert!(
        module.contains(agreement),
        "missing {agreement:?} in\n{module}"
    );
}

/// A seam whose operation pulls (docs/adr/0243, D2), as
/// `backends/rust/seam-conformance/documents/tracker.scxml` declares it: it
/// waits, answers the library's `pulled`, takes the cursor first and writes a
/// page of changes of an item and removals of one.
const TRACKER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="tracker">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="event-schema" src="sce:std/journal/pulled.scxml" as="pulled"/>
  <sce:import kind="event-schema" src="item_changed.scxml" as="changed"/>
  <sce:import kind="event-schema" src="item_removed.scxml" as="removed"/>
  <sce:operation name="changes" result="record:pulled" waits="true" pull="true" page="changed removed">
    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
    <sce:param name="most" type="uint16"/>
    <sce:returns within="5000000us"/>
    <sce:require cond="most &gt; 0"/>
  </sce:operation>
</scxml>
"#;

/// A change of an item, a record of the page of [`TRACKER`].
const ITEM_CHANGED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_changed" sce:event-name="tracker.item_changed">
  <datamodel>
    <data id="title" sce:type="string[32]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The removal of an item, a record of the page of [`TRACKER`].
const ITEM_REMOVED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_removed" sce:event-name="tracker.item_removed">
  <datamodel>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The documents every case of [`watcher`] is written beside.
const BESIDE_TRACKER: &[(&str, &str)] = &[
    ("tracker.scxml", TRACKER),
    ("item_changed.scxml", ITEM_CHANGED),
    ("item_removed.scxml", ITEM_REMOVED),
];

/// A `sce-static` statechart that imports [`TRACKER`] as `tracker`, and the
/// enumeration of the outcome of the record its operation answers, and, in its
/// state `pulling`, makes the call `<invoke{invoke}>` of the children
/// `children`.
fn watcher(invoke: &str, children: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="pulling" datamodel="sce-static" name="watcher">
  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="seam" src="tracker.scxml" as="tracker"/>
  <datamodel>
    <data id="most" sce:type="uint16" expr="8"/>
    <data id="more" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="pulling">
    <invoke{invoke}>{children}
    </invoke>
    <transition event="done.invoke.pull" target="pulled">
      <assign location="more" expr="_event.data.more"/>
    </transition>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="pulled"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#
    )
}

/// The `<invoke>` attributes of a call of `tracker.changes` that names no
/// stream it observes.
const PULL_UNOBSERVED: &str = r#" type="sce:seam" id="pull" sce:operation="tracker.changes""#;

/// The document's own `<param>` of a call of `tracker.changes`.
const MOST: &str = r#"
      <param name="most" expr="most"/>"#;

/// docs/adr/0243, D2: a call of an operation that pulls appends its page to
/// the observed stream it names, so a call that names none is refused on the
/// call. Red if `seam_call::judge` takes the call as any call that waits.
#[test]
fn a_call_of_an_operation_that_pulls_names_the_stream_it_observes() {
    let (ok, out) = run_beside(BESIDE_TRACKER, &["check"], &watcher(PULL_UNOBSERVED, MOST));
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("the operation 'changes' pulls")
            && out.contains("sce:observes"),
        "refused as validation/seam-call naming sce:observes:\n{out}"
    );
}

/// The `<invoke>` attributes of a call of `tracker.changes` whose page is
/// appended to the observed stream `tickets`.
const PULL_OBSERVED: &str =
    r#" type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="tickets""#;

/// docs/adr/0243, D2: a call of an operation that pulls is written to read the
/// cursor its session keeps for the stream it observes where it starts, and to
/// hand the engine the page its body wrote, each change as the entry of that
/// stream its record makes. Red if the start site gives no cursor, or if the
/// body's page is not handed on with the stream.
#[test]
fn a_call_of_an_operation_that_pulls_reads_its_cursor_and_hands_on_its_page() {
    let code = generated_rust_beside(BESIDE_TRACKER, &[], &watcher(PULL_OBSERVED, MOST))
        .expect("the watcher is written");
    for needle in [
        "engine.pull_cursor_field(\"tickets\")",
        "SeamCallOutcome::Pulled {",
        "stream: \"tickets\"",
        "::sce_rust_runtime::PulledChange {",
        "::sce_rust_runtime::journal::entry(",
        "\"tracker.item_changed\"",
        "\"tracker.item_removed\"",
    ] {
        assert!(
            code.contains(needle),
            "the machine writes `{needle}`:\n{code}"
        );
    }
}

/// docs/adr/0243, D2: `sce:observes` names where a page is appended, so it is
/// refused on the call of an operation that does not pull. Red if
/// `seam_call::judge` reads the attribute only where the operation pulls.
#[test]
fn a_call_of_an_operation_that_does_not_pull_names_no_stream() {
    let (ok, out) = run_beside(
        BESIDE_LOOKUP,
        &["check"],
        &asker(
            r#" type="sce:seam" id="fetch" sce:operation="lookup.fetch" sce:observes="tickets""#,
            KEY,
            "",
        ),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("the operation 'fetch' does not pull"),
        "refused as validation/seam-call:\n{out}"
    );
}

/// docs/adr/0243, D2: the cursor of a pull is the one its session keeps, so no
/// `<param>` gives it. Red if `seam_call::judge` holds the cursor to the
/// call's parameters as any other.
#[test]
fn a_call_of_an_operation_that_pulls_gives_no_cursor() {
    let children = format!(
        r#"{MOST}
      <param name="cursor" expr="''"/>"#
    );
    let (ok, out) = run_beside(
        BESIDE_TRACKER,
        &["check"],
        &watcher(PULL_OBSERVED, &children),
    );
    assert!(
        !ok && out.contains("\"code\":\"validation/seam-call\"")
            && out.contains("the cursor of 'changes' is the one the session keeps"),
        "refused as validation/seam-call:\n{out}"
    );
}

/// docs/adr/0243, D2: an empty `sce:observes` names no stream. Red if
/// `seam_call::read` takes the empty name.
#[test]
fn a_call_that_names_an_empty_stream_is_refused() {
    let (ok, out) = run_beside(
        BESIDE_TRACKER,
        &["check"],
        &watcher(
            r#" type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="""#,
            MOST,
        ),
    );
    assert!(
        !ok && out.contains("sce:observes names the observed stream"),
        "refused naming sce:observes:\n{out}"
    );
}

/// docs/adr/0243, D6: `sce:for` names the journal whose entry a call that waits
/// is made for, so it is refused on the call of an operation that does not
/// wait, of one that pulls, on an invocation of another type, and where it names
/// nothing; so is `sce:observes` on an invocation of another type (D10). Red if
/// `seam_call::judge` or `seam_call::read` takes the attribute where nothing
/// acts on it.
#[test]
fn only_a_call_that_waits_is_made_for_an_entry() {
    let refused = |siblings: &[(&str, &str)], doc: &str, says: &str| {
        let (ok, out) = run_beside(siblings, &["check"], doc);
        assert!(
            !ok && out.contains("\"code\":\"validation/seam-call\"") && out.contains(says),
            "refused as validation/seam-call saying {says:?}:\n{out}"
        );
    };
    let note = r#" type="sce:seam" id="fetch" sce:operation="lookup.note" sce:for="orders""#;
    refused(
        BESIDE_LOOKUP,
        &asker(note, KEY, ""),
        "the operation 'note' does not wait",
    );
    let blank = r#" type="sce:seam" id="fetch" sce:operation="lookup.fetch" sce:for=" ""#;
    refused(
        BESIDE_LOOKUP,
        &asker(blank, KEY, ""),
        "sce:for names the journal whose entry the call is made for",
    );
    let pull = format!(r#"{PULL_OBSERVED} sce:for="orders""#);
    refused(
        BESIDE_TRACKER,
        &watcher(&pull, MOST),
        "the operation 'changes' pulls: each call of it reads",
    );
    // The child is written beside the caller: a child that is absent is refused
    // before any clause of the caller is read.
    let beside_child = [
        ("lookup.scxml", LOOKUP),
        (
            "child.scxml",
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="done"
       datamodel="sce-static" name="child">
  <final id="done"/>
</scxml>
"#,
        ),
    ];
    for clause in [r#"sce:for="orders""#, r#"sce:observes="tickets""#] {
        let other = format!(r#" type="scxml" id="fetch" src="child.scxml" {clause}"#);
        refused(
            &beside_child,
            &asker(&other, "", ""),
            "is a clause of a call of a seam",
        );
    }
}

/// docs/adr/0243, D6: a call made for the entry of a journal is written with
/// the journal, by which the engine names each start of it, and the machine
/// states the journals its calls carry out; a call made for none names none.
/// Red if the clause is dropped on the way to the machine.
#[test]
fn a_call_made_for_an_entry_names_its_journal_in_the_machine() {
    let made = r#" type="sce:seam" id="fetch" sce:operation="lookup.fetch" sce:for="orders""#;
    let code = generated_rust_beside(BESIDE_LOOKUP, &[], &asker(made, KEY, ""))
        .expect("the Rust machine is written");
    assert!(code.contains("made_for: Some(\"orders\")"), "{code}");
    let carries = code
        .split_once("const CARRIES")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(listed, _)| listed)
        .unwrap_or_else(|| panic!("the policy states CARRIES:\n{code}"));
    assert!(carries.contains("\"orders\""), "{carries}");
    let code = generated_rust_beside(BESIDE_LOOKUP, &[], &asker(FETCH, KEY, ""))
        .expect("the Rust machine is written");
    assert!(code.contains("made_for: None"), "{code}");
    assert!(!code.contains("const CARRIES"), "{code}");
}
