// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0086, section 16.11: a Rust machine that keeps its collections in
//! itself (`Inline`) reserves every bound in the value that holds it. Every
//! raise, inject and lift of an event holds its payload whole in a frame, so a
//! payload past the stack the machine's threads are given (the deployment's
//! `platform.stack_budget`, or 2 MiB, the least stack a hosted Rust program
//! gives a thread it starts) is refused by name,
//! `codegen/inline-value-over-stack-budget`, naming the payload, its largest
//! field's type and the bytes. The machine is held whole only by a constructor
//! that returns it by value, so a machine past the stack is written with none
//! of them and is built only where it lives; one that fits keeps them. A build
//! script that names no class builds for its target's, so on a hosted target
//! the machine keeps its collections on the heap.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;

/// A machine that holds a list of `bound` texts of 4096 bytes each and one
/// number: `bound` times 4096 bytes and four in place, 16 MiB at a bound of
/// 4096, 4 MiB at 1024 and 64 KiB at 16.
fn frames(bound: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="big_frames">
  <datamodel>
    <data id="frames" sce:type="list&lt;string[4096]&gt;[{bound}]" sce:direction="out"/>
    <data id="count" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle"/>
</scxml>
"#
    )
}

/// The record `frame.arrived` carries: an id and 16 MiB of texts.
const FRAME_SCHEMA: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="frame_arrived"
       sce:event-name="frame.arrived">
  <datamodel>
    <data id="id" sce:type="uint32" sce:direction="in"/>
    <data id="chunks" sce:type="list&lt;string[4096]&gt;[4096]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A machine of one number that reads the id of each `frame.arrived`, so the
/// event's payload is carried by its typed channel.
const FRAME_READER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="big_frames">
  <sce:import kind="event-schema" src="frame_arrived.scxml" as="Frame"/>
  <datamodel>
    <data id="last" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="frame.arrived" type="internal">
      <assign location="last" expr="_event.data.id"/>
    </transition>
  </state>
</scxml>
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `document` written as `big_frames.scxml` into a fresh directory, beside
/// the frame's schema, and its path.
fn written(document: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("frame_arrived.scxml"), FRAME_SCHEMA).expect("the schema");
    let path = dir.path().join("big_frames.scxml");
    std::fs::write(&path, document).expect("the machine");
    (dir, path)
}

/// What `sce-codegen generate -l rust` answers for `document` given `extra`:
/// the Rust it wrote, or the JSON records it refused with.
fn generated(document: &str, extra: &[&str]) -> Result<String, Vec<String>> {
    let (dir, path) = written(document);
    generated_in(dir.path(), &path, extra)
}

/// As [`generated`], for the document at `path` in the scratch directory `dir`.
fn generated_in(dir: &Path, path: &Path, extra: &[&str]) -> Result<String, Vec<String>> {
    let out_dir = dir.join("out");
    std::fs::create_dir(&out_dir).expect("an output directory");
    let run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", "rust", "--no-format", "-o"])
        .arg(&out_dir)
        .args(extra)
        .arg(path)
        .output()
        .expect("sce-codegen runs");
    let mut code = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    if run.status.success() {
        return Ok(code);
    }
    assert!(
        code.is_empty(),
        "a refused build writes no machine:\n{code}"
    );
    Err(String::from_utf8_lossy(&run.stderr)
        .lines()
        .filter(|line| line.starts_with('{'))
        .map(str::to_string)
        .collect())
}

/// The one record of a refusal, which is `codegen/inline-value-over-stack-budget`
/// located on the `<scxml>` element.
fn the_refusal(records: &[String]) -> &str {
    assert_eq!(records.len(), 1, "one refusal: {records:#?}");
    let record = records[0].as_str();
    assert!(
        record.contains("\"code\":\"codegen/inline-value-over-stack-budget\""),
        "the refusal is the code of a value past the stack:\n{record}"
    );
    assert!(
        record.contains("\"line\":2"),
        "the refusal is located on the <scxml> element:\n{record}"
    );
    record
}

/// The machine's storage, as it declares it.
fn storage(code: &str, marker: &str) -> bool {
    code.contains(&format!(
        "pub type BigFramesStorage = ::sce_rust_runtime::portable::{marker};"
    ))
}

/// Whether `code`, a machine's Rust, holds a constructor that returns the
/// machine by value: one built in a slot of its own and handed back
/// (`place::by_value`, `place::try_by_value`), or its `Default`.
fn builds_by_value(code: &str) -> bool {
    code.contains("::sce_rust_runtime::place::by_value(")
        || code.contains("::sce_rust_runtime::place::try_by_value(")
        || code.contains("impl Default for BigFramesPolicy")
}

/// Whether `code` builds the machine in a slot: the `_in_place` forms of
/// `new`, `new_with_session_id` and `new_with_identity`, the last the one
/// a host with no source of randomness the runtime reads builds it by.
fn builds_in_place(code: &str) -> bool {
    code.contains("pub fn new_in_place<'s>(")
        && code.contains("pub fn new_with_session_id_in_place<'s>(")
        && code.contains("pub fn new_with_identity_in_place<'s>(")
}

/// With no deployment and no class the machine keeps its collections in
/// itself, and its 16 MiB list is past the stack: the machine is built, with
/// no constructor that returns it by value and every one that builds it in a
/// slot. Turns red when the template writes `new`, `new_with_session_id`,
/// `new_with_identity` or `Default` for it again, or drops
/// `new_with_identity_in_place` (`built_only_in_place` in `render_rust`,
/// `sce-build/crates/emit/src/generator.rs`, or `by_value` in
/// `tools/codegen/templates/rust/state_machine.rs.jinja2`), or when the
/// measure stops multiplying a list's bound (`reserved` in
/// `sce-build/src/forge/inline_size.rs`).
#[test]
fn a_machine_past_the_stack_is_built_only_in_place() {
    let code = generated(&frames(4096), &[])
        .unwrap_or_else(|records| panic!("a machine past the stack is built: {records:#?}"));
    assert!(
        storage(&code, "Inline"),
        "the machine keeps its collections in itself:\n{code}"
    );
    assert!(
        !builds_by_value(&code),
        "no constructor returns the machine by value:\n{code}"
    );
    assert!(
        builds_in_place(&code),
        "the machine is built in a slot:\n{code}"
    );
}

/// A machine of 4 MiB is past the stack of a thread a hosted program spawns
/// (2 MiB), though within the main thread's 8 MiB: built only in place. Turns
/// red when `DEFAULT_STACK_BUDGET` (`sce-build/src/forge/inline_size.rs`)
/// is the main thread's stack rather than a spawned thread's.
#[test]
fn a_machine_past_a_spawned_threads_stack_is_built_only_in_place() {
    let code = generated(&frames(1024), &[])
        .unwrap_or_else(|records| panic!("a machine of 4 MiB is built: {records:#?}"));
    assert!(
        !builds_by_value(&code),
        "no constructor returns a machine of 4 MiB by value:\n{code}"
    );
}

/// The same machine kept on the heap reserves no bound in itself, so it fits
/// the stack and keeps every constructor. Turns red when `reserved` counts a
/// bound the heap holds.
#[test]
fn the_same_machine_on_the_heap_keeps_its_by_value_constructors() {
    let code = generated(&frames(4096), &["--platform-class", "ap"])
        .unwrap_or_else(|records| panic!("the machine kept on the heap is built: {records:#?}"));
    assert!(
        storage(&code, "Heap"),
        "the machine keeps its collections on the heap:\n{code}"
    );
    assert!(
        builds_by_value(&code) && builds_in_place(&code),
        "the machine is built by value and in a slot:\n{code}"
    );
}

/// A machine whose value fits the stack stays in itself, `Inline` with no
/// deployment and no class, and keeps both kinds of constructor. Turns red
/// when the constructors are dropped below the budget, or the default class
/// stops being `Inline`.
#[test]
fn a_machine_that_fits_the_stack_keeps_its_by_value_constructors() {
    let code = generated(&frames(16), &[])
        .unwrap_or_else(|records| panic!("a machine that fits is built: {records:#?}"));
    assert!(
        storage(&code, "Inline"),
        "the machine keeps its collections in itself:\n{code}"
    );
    assert!(
        builds_by_value(&code) && builds_in_place(&code),
        "the machine is built by value and in a slot:\n{code}"
    );
}

/// The payload of an event is held whole where it is raised, injected and
/// lifted, so a payload past the stack is refused, naming the event and its
/// largest field, though the machine itself is four bytes; kept on the heap it
/// is built. Turns red when the measure stops reading the payload of the
/// events the typed channel carries (`payload` in
/// `sce-build/src/forge/inline_size.rs`, or `RustEventPayload::events`), or
/// the refusal after `first_payload_over_budget` in `render_rust` is
/// dropped.
#[test]
fn a_payload_past_the_stack_is_refused_naming_its_event() {
    let records = generated(FRAME_READER, &[]).expect_err("a payload past the stack is refused");
    let record = the_refusal(&records);
    let line = format!("in deploy.yaml the line `{ON_THE_HEAP}`");
    for said in [
        "Rust machine 'big_frames'",
        "keeps its collections in itself (`Inline`)",
        "the payload of `frame.arrived` (its largest part `chunks`, of type \
         `list<string[4096]>[4096]`, at least 16777216 bytes)",
        "reserves at least 16777220 bytes in place",
        "past the stack budget of 2097152 bytes",
        line.as_str(),
        "platform.stack_budget",
    ] {
        assert!(
            record.contains(said),
            "the refusal says {said:?}:\n{record}"
        );
    }
    for built in [
        generated(FRAME_READER, &["--platform-class", "ap"])
            .unwrap_or_else(|records| panic!("kept on the heap it is built: {records:#?}")),
        placed(FRAME_READER, ON_THE_HEAP)
            .unwrap_or_else(|why| panic!("the line the refusal names repairs it: {why}")),
    ] {
        assert!(
            storage(&built, "Heap"),
            "the machine keeps its collections on the heap:\n{built}"
        );
    }
}

/// The `fix` of the one refusal `generate` gives `document` with `extra`, under
/// `deploy` where there is one, or `None` where the record carries none.
fn fix_offered(document: &str, deploy: Option<&str>, extra: &[&str]) -> Option<serde_json::Value> {
    let beside = tempfile::tempdir().expect("a directory for the deployment");
    let path = beside.path().join("deploy.yaml");
    let mut args = extra.to_vec();
    if let Some(text) = deploy {
        std::fs::write(&path, text).expect("the deployment");
        args.extend(["--deploy", path.to_str().expect("a UTF-8 path")]);
    }
    let records = generated(document, &args).expect_err("a payload past the stack is refused");
    let record: serde_json::Value =
        serde_json::from_str(the_refusal(&records)).expect("a record is JSON");
    record.get("fix").cloned()
}

/// A deployment that places `big_frames.scxml` under the key `reader`, with
/// `platform` beside its source.
fn placed_as_reader(platform: &str) -> String {
    format!(
        "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      reader:\n        \
         source: big_frames.scxml\n        {platform}\n"
    )
}

/// The refusal of a machine nothing places offers its `platform` as the repair,
/// a program can read it, and it names the machine by the key its deployment
/// gives it. Turns red when `unplaced` (`render_rust`,
/// `sce-build/crates/emit/src/generator.rs`) is `None` for it, or when
/// `apply_deploy_model_mutations` (`sce-build/crates/emit/src/lib.rs`) stops saying the key.
#[test]
fn a_machine_nothing_places_is_offered_its_platform() {
    let offer = |machine: &str| {
        Some(serde_json::json!({
            "kind": "add_attribute",
            "element": format!("machines.{machine}"),
            "attr": "platform",
        }))
    };
    assert_eq!(
        fix_offered(FRAME_READER, None, &[]),
        offer("big_frames"),
        "with no deployment the machine is named as its document"
    );
    assert_eq!(
        fix_offered(FRAME_READER, Some(&placed_as_reader("")), &[]),
        offer("reader"),
        "a deployment names it by its key"
    );
}

/// A machine whose platform is stated is not offered one, on a microcontroller
/// by the build or by the deployment, nor on a hosted system whose stack is too
/// small. Turns red when `unplaced` (`render_rust`,
/// `sce-build/crates/emit/src/generator.rs`) names a machine whose class is stated.
#[test]
fn a_machine_whose_platform_is_stated_is_offered_no_other() {
    assert_eq!(
        fix_offered(FRAME_READER, None, &["--platform-class", "mcu"]),
        None
    );
    for platform in [
        "platform: { class: mcu, os: bare_metal }",
        "platform: { class: ap, os: linux, stack_budget: 2 }",
    ] {
        assert_eq!(
            fix_offered(FRAME_READER, Some(&placed_as_reader(platform)), &[]),
            None,
            "{platform}"
        );
    }
}

/// A machine nothing places is offered no platform where the heap would not hold
/// the payload either: its numbers alone are past the stack, 64 records of 64
/// records of 64 numbers. Turns red when `unplaced` (`render_rust`,
/// `sce-build/crates/emit/src/generator.rs`) stops asking whether the payload fits there.
#[test]
fn a_payload_no_heap_would_hold_is_offered_no_platform() {
    let schema = |name: &str, import: &str, fields: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{}">
{import}  <datamodel>
{fields}  </datamodel>
</scxml>
"#,
            name.replace('_', ".")
        )
    };
    let import = |src: &str| {
        format!("  <sce:import kind=\"event-schema\" src=\"{src}.scxml\" as=\"Part\"/>\n")
    };
    let field = |id: &str, ty: &str| {
        format!("    <data id=\"{id}\" sce:type=\"{ty}\" sce:direction=\"in\"/>\n")
    };
    let sixty_four =
        |ty: &str| -> String { (0..64).map(|at| field(&format!("part{at}"), ty)).collect() };
    let (dir, path) = written(FRAME_READER);
    for (name, text) in [
        ("frame_row", schema("frame_row", "", &sixty_four("uint64"))),
        (
            "frame_sheet",
            schema(
                "frame_sheet",
                &import("frame_row"),
                &sixty_four("record:Part"),
            ),
        ),
        (
            "frame_book",
            schema(
                "frame_book",
                &import("frame_sheet"),
                &sixty_four("record:Part"),
            ),
        ),
        (
            "frame_arrived",
            schema(
                "frame_arrived",
                &import("frame_book"),
                &(field("id", "uint32") + &field("book", "record:Part")),
            ),
        ),
    ] {
        std::fs::write(dir.path().join(format!("{name}.scxml")), text).expect("a schema");
    }
    let records = generated_in(dir.path(), &path, &[]).expect_err("two MiB of numbers and an id");
    let record: serde_json::Value =
        serde_json::from_str(the_refusal(&records)).expect("a record is JSON");
    assert_eq!(record.get("fix"), None, "{record}");
}

/// A machine that keeps its collections on the heap already is told the repairs
/// that are left, and not the one it has. Turns red when `stack_repairs`
/// (`sce-build/src/forge/error.rs`) stops reading where the machine keeps them.
#[test]
fn a_machine_on_the_heap_is_not_told_to_move_there() {
    let why = placed(
        FRAME_READER,
        "platform: { class: ap, os: linux, stack_budget: 2 }",
    )
    .expect_err("a payload of four bytes is past a stack of two");
    assert!(
        why.contains("on the heap (`Heap`)") && why.contains("Lower the bounds it holds"),
        "{why}"
    );
    assert!(!why.contains("class: ap"), "{why}");
}

/// The line of a deployment that keeps a machine's collections on the heap.
const ON_THE_HEAP: &str = "platform: { class: ap, os: linux }";

/// The Rust `document` is generated as for a deployment that places it on a
/// microcontroller whose threads are given `stack_budget` bytes.
fn deployed(document: &str, stack_budget: u64) -> String {
    let platform =
        format!("platform: {{ class: mcu, os: bare_metal, stack_budget: {stack_budget} }}");
    placed(document, &platform).unwrap_or_else(|why| panic!("the deployed machine is built: {why}"))
}

/// The Rust `document` is generated as for a deployment whose entry of the
/// machine says `platform` beside its source, or why it was refused.
fn placed(document: &str, platform: &str) -> Result<String, String> {
    let (dir, path) = written(document);
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy,
        format!(
            "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      big_frames:\n        \
             source: big_frames.scxml\n        {platform}\n"
        ),
    )
    .expect("the deployment");
    sce_build::compile_scxml_lang_with_deploy(
        path.to_str().expect("a UTF-8 path"),
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &deploy,
        None,
    )
    .map(|written| {
        written
            .files
            .into_iter()
            .map(|(_, content)| content)
            .collect()
    })
    .map_err(|why| why.to_string())
}

/// A deployment states the stack its platform's threads are given: a machine
/// of 64 KiB, which fits the default, is past a stack of 32 KiB and is built
/// only in place there, and keeps its by-value constructors on a stack of
/// 128 KiB. Turns red when the deployment's `platform.stack_budget` stops
/// reaching the model (`apply_deploy_model_mutations`, `sce-build/crates/emit/src/lib.rs`).
#[test]
fn a_deployment_states_the_stack_its_threads_are_given() {
    let small_stack = deployed(&frames(16), 32_768);
    assert!(
        !builds_by_value(&small_stack) && builds_in_place(&small_stack),
        "a machine past its platform's stack is built only in place:\n{small_stack}"
    );
    let large_stack = deployed(&frames(16), 131_072);
    assert!(
        builds_by_value(&large_stack),
        "a machine within its platform's stack is built by value too:\n{large_stack}"
    );
}

/// The Rust a build script writes into `OUT_DIR` for `document` through
/// `compile_scxml`, Cargo stating the target's system as `target_os`, or the
/// message it panicked with.
fn built_by_script(document: &str, target_os: &str) -> Result<String, String> {
    let (dir, path) = written(document);
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("an output directory");
    // The one test of this file that sets the variables a build script reads.
    std::env::set_var("OUT_DIR", &out_dir);
    std::env::set_var("CARGO_CFG_TARGET_OS", target_os);
    let files = [path.to_str().expect("a UTF-8 path")];
    let built = std::panic::catch_unwind(|| sce_build::compile_scxml(&files));
    std::env::remove_var("CARGO_CFG_TARGET_OS");
    if let Err(panic) = built {
        return Err(panic.downcast_ref::<String>().cloned().unwrap_or_default());
    }
    let mut code = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.ends_with(".rs") && !name.ends_with(".include.rs") {
            code.push_str(&std::fs::read_to_string(&path).expect("a generated file"));
        }
    }
    Ok(code)
}

/// A build script that names no class builds for its target's: on a hosted
/// target the machine keeps its collections on the heap and keeps every
/// constructor; on a target with no system it keeps them in itself, and the
/// machine past the stack is built only in place, while one that fits keeps
/// its by-value constructors. Turns red when `compile_scxml_configured`
/// (`sce-build/crates/emit/src/lib.rs`) stops reading `CARGO_CFG_TARGET_OS`, or
/// `PlatformClass::of_target_os` reads `linux` as a microcontroller.
#[test]
fn a_build_script_builds_for_the_class_of_its_target() {
    let hosted = built_by_script(&frames(4096), "linux")
        .unwrap_or_else(|why| panic!("a hosted build of the machine is built: {why}"));
    assert!(
        storage(&hosted, "Heap") && builds_by_value(&hosted),
        "a hosted target keeps them on the heap:\n{hosted}"
    );
    let bare = built_by_script(&frames(4096), "none")
        .unwrap_or_else(|why| panic!("a bare-metal build of the machine is built: {why}"));
    assert!(
        storage(&bare, "Inline") && !builds_by_value(&bare),
        "a target with no system keeps them in itself, built only in place:\n{bare}"
    );
    let small = built_by_script(&frames(16), "none")
        .unwrap_or_else(|why| panic!("a bare-metal build that fits is built: {why}"));
    assert!(
        storage(&small, "Inline") && builds_by_value(&small),
        "a machine that fits keeps its by-value constructors:\n{small}"
    );
}
