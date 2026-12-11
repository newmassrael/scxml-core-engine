// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A C11 machine holds the work of each algorithm it calls that holds one, in
//! the storage it keeps for its calls, and hands it to the call
//! (docs/adr/0082, sections 7 and 8): an algorithm that holds a list it does
//! not return takes its `<symbol>_work_t` after its arguments and before the
//! place its value is written through, whether the machine calls it by its own
//! name or through the adapter it declares for it.
//!
//! * `CountOf(n)` takes a number and returns one, and is called by its own
//!   name: its work is a member of the machine's `call_work` union, handed
//!   after the argument.
//! * `IdSum(ids)` of the ledger fixture takes a list the machine holds, so it is
//!   called through an adapter: the adapter's storage holds the work, which the
//!   adapter hands after the arguments and before the place it reads the value
//!   from and the failure record.

use std::path::{Path, PathBuf};
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn fixtures() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel")
}

/// A number of the elements a working list of at most 2 holds after the one
/// append it makes: a body that declares no `may-fail`, whose append is proven.
const COUNT_OF: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="count_of" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;uint8&gt;[2]"/>
    <sce:append target="seen" expr="n"/>
    <sce:var name="c" type="uint32" init="len(seen)"/>
    <sce:return expr="c"/>
  </sce:body>
</scxml>
"#;

/// The statechart that calls [`COUNT_OF`] by its own name on `go`.
const COUNTING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="algorithm_count_of.scxml" as="CountOf"/>
  <datamodel>
    <data id="n" sce:type="uint8" expr="3"/>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="count" expr="CountOf(n)"/></transition>
  </state>
</scxml>
"#;

/// The ledger's `IdSum`, the sum of a list of ids, written through a working
/// list of them it does not return.
const LEDGER_IDS_WORKING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm"
       name="ledger_ids"
       version="1.0">
  <sce:signature>
    <sce:param name="ids" type="list&lt;uint32&gt;[64]"/>
    <sce:return type="uint32" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="seen" type="list&lt;uint32&gt;[64]"/>
    <sce:foreach item="id" in="ids">
      <sce:append target="seen" expr="id"/>
    </sce:foreach>
    <sce:var name="sum" type="uint32" init="0"/>
    <sce:foreach item="s" in="seen">
      <sce:assign target="sum" expr="sum + s"/>
    </sce:foreach>
    <sce:return expr="sum"/>
  </sce:body>
</scxml>
"#;

/// The documents the ledger fixture machine imports, beside it.
const LEDGER_SIBLINGS: [&str; 7] = [
    "schema_entry.scxml",
    "schema_total.scxml",
    "algorithm_ledger_add.scxml",
    "algorithm_ledger_total.scxml",
    "algorithm_ledger_amount.scxml",
    "algorithm_ledger_bump.scxml",
    "algorithm_ledger_ids.scxml",
];

/// The C11 machine `sce-codegen generate -l c` writes for `machine`, written into a
/// directory with `siblings` copied from the fixtures and `extra` written beside it
/// (one of the same name replacing a sibling): every `.c` and `.h` file, joined,
/// with every space removed.
fn generated(machine: &str, siblings: &[&str], extra: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for name in siblings {
        std::fs::copy(fixtures().join(name), dir.path().join(name)).expect("copy a sibling");
    }
    for (name, text) in extra {
        std::fs::write(dir.path().join(name), text).expect("write a sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, machine).expect("write the machine");
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", "c"])
        .arg(&path)
        .arg("-o")
        .arg(out_dir.path())
        .output()
        .expect("invoke sce-codegen");
    assert!(
        out.status.success(),
        "C11 lowers the machine:\n{}{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    let mut code = String::new();
    files_of(out_dir.path(), &mut code);
    code.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Every `.c` and `.h` file under `dir`, appended to `into`.
fn files_of(dir: &Path, into: &mut String) {
    for entry in std::fs::read_dir(dir).expect("read the output directory") {
        let path = entry.expect("an entry of the output directory").path();
        if path.is_dir() {
            files_of(&path, into);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext, "c" | "h"))
        {
            into.push_str(&std::fs::read_to_string(&path).expect("read a generated file"));
        }
    }
}

/// An algorithm the machine calls by its own name that holds a list it does
/// not return is handed the work the machine holds for it in the union
/// `call_work` of its scratch, after its argument. Red if the machine registers
/// no work for such a call (`called_by_name_with_work` in the scratch sites of
/// `sce-build/src/forge/static_lowering.rs`) or hands it none
/// (`hand_call_storage`).
#[test]
fn a_c11_machine_hands_an_algorithm_it_calls_by_name_its_work() {
    let code = generated(COUNTING, &[], &[("algorithm_count_of.scxml", COUNT_OF)]);
    let declared = code
        .find("_work_twork_")
        .unwrap_or_else(|| panic!("the machine holds the work of the call:\n{code}"));
    let rest = &code[declared + "_work_twork_".len()..];
    let symbol = &rest[..rest.find(';').expect("the member ends")];
    assert!(
        code.contains(&format!("{symbol}_work_twork_{symbol};}}call_work;")),
        "the work is a member of the union `call_work`:\n{code}"
    );
    assert!(
        code.contains(&format!(",&sm->scratch.call_work.work_{symbol})")),
        "the work follows the argument, and ends the call:\n{code}"
    );
}

/// An algorithm the machine calls through its adapter that holds a list it does
/// not return is handed the work the adapter's storage holds, after the
/// arguments and before the place the adapter reads its value from and the
/// failure record. Red if the adapter's storage holds no work for an algorithm
/// that returns no list (`adapter_storage`), or if the adapter hands it none
/// (`state_adapter`).
#[test]
fn a_c11_adapter_hands_an_algorithm_its_work_before_the_place() {
    let machine = std::fs::read_to_string(fixtures().join("static_state_algorithm.scxml"))
        .expect("the fixture machine");
    let code = generated(
        &machine,
        &LEDGER_SIBLINGS,
        &[("algorithm_ledger_ids.scxml", LEDGER_IDS_WORKING)],
    );
    assert!(
        code.contains("ledger_ids_work_twork;"),
        "the adapter's storage holds the work:\n{code}"
    );
    assert!(
        code.contains("&s->work,&r,failure)"),
        "the work comes before the place and the failure record:\n{code}"
    );
}
