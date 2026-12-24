// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A call made for the entry of a journal (docs/adr/0243, D6): `sce:for` on a
// call of a seam that waits names the journal whose entry the call carries out,
// the one the session took last. The build generated with its deployment
// refuses a call whose machine does not follow the journal, and one whose entry
// would not stay the last while the call runs (D5): no state takes the journal,
// or a state that takes it can be active together with the state that makes the
// call. Each is `mesh/codegen-journal-mismatch` placed on the call.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The schema of the fact the orders say.
const PLACED: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="order_placed" sce:event-name="order.placed">
  <datamodel>
    <data id="order" sce:type="string[16]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The document of `orders`, whose sessions say `order.placed` on `place`.
const ORDERS: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="orders">
  <sce:import kind="event-schema" src="order_placed.scxml" as="OrderPlaced"/>
  <state id="s">
    <transition event="place" type="internal">
      <send type="sce:journal" event="order.placed">
        <param name="order" expr="'o-1'"/>
        <param name="at" expr="1700000000000"/>
      </send>
    </transition>
  </state>
</scxml>
"#;

/// The other system: its operation `create` waits.
const STORE: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="store">
  <sce:operation name="create" result="uint16" waits="true">
    <sce:param name="count" type="uint16"/>
    <sce:returns within="5000000us"/>
  </sce:operation>
</scxml>
"#;

/// The call of `order_out`, made for the entry of the orders it took last.
const CALL: &str = r#"<invoke type="sce:seam" id="create" sce:operation="store.create" sce:for="orders">
        <param name="count" expr="count"/>
      </invoke>
      <transition event="done.invoke.create" target="ready"/>"#;

/// A follower of the orders whose states are `states`.
fn order_out(states: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="standing" datamodel="sce-static" name="order_out">
  <sce:import kind="event-schema" src="order_placed.scxml" as="OrderPlaced"/>
  <sce:import kind="seam" src="store.scxml" as="store"/>
  <datamodel>
    <data id="count" sce:type="uint16" expr="1"/>
  </datamodel>
{states}
</scxml>
"#
    )
}

/// The follower of the record's worked document: it takes an order in `ready`,
/// whose attributes are `takes`, and carries it out in `carrying`, which takes
/// none.
fn one_at_a_time(takes: &str) -> String {
    order_out(&format!(
        r#"  <state id="standing" initial="ready">
    <state id="ready"{takes}>
      <transition event="order.placed" target="carrying"/>
    </state>
    <state id="carrying">
      {CALL}
    </state>
  </state>"#
    ))
}

/// A deployment whose keyed pool `order_out` follows `follows`, beside the pool
/// `orders` and the pool `returns`, which keep a journal each.
fn deployment(follows: &str) -> String {
    format!(
        r#"version: "1.0"
topology:
  cloud:
    machines:
      orders:
        source: orders.scxml
        sessions: {{ key_from: data.order, idle_ms: 1000 }}
        journal: true
      returns:
        source: orders.scxml
        sessions: {{ key_from: data.order, idle_ms: 1000 }}
        journal: true
      order_out:
        source: order_out.scxml
        sessions: {{ key_from: data.order, idle_ms: 1000 }}
        follows: [{follows}]
"#
    )
}

/// Generate `doc` as `order_out.scxml` for Rust with the deployment that follows
/// `follows`; `(ok, output)`.
fn generate(doc: &str, follows: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in [
        ("order_placed.scxml", PLACED),
        ("orders.scxml", ORDERS),
        ("store.scxml", STORE),
        ("order_out.scxml", doc),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(&deploy, deployment(follows)).expect("write deploy");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let output = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(["generate", "-l", "rust", "-o"])
        .arg(&out_dir)
        .arg("--deploy")
        .arg(&deploy)
        .arg(dir.path().join("order_out.scxml"))
        .output()
        .expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
    )
}

/// `doc` is refused with the deployment that follows `follows`, on its call, for
/// a reason that says `says`.
fn refused(doc: &str, follows: &str, says: &str) {
    let (ok, out) = generate(doc, follows);
    assert!(!ok, "{out}");
    let record = out
        .lines()
        .find(|row| row.contains("\"code\":\"mesh/codegen-journal-mismatch\""))
        .unwrap_or_else(|| panic!("refused as mesh/codegen-journal-mismatch:\n{out}"));
    assert!(record.contains(says), "{says:?} in {record}");
    let line = doc
        .lines()
        .position(|row| row.contains("sce:for="))
        .expect("the call is written")
        + 1;
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "placed on the call, line {line}: {record}"
    );
}

/// The follower that leaves its taking state before it calls carries one order
/// out at a time, and is generated. Red if a call made for an entry is refused
/// where no other entry can be taken while it runs.
#[test]
fn a_follower_that_takes_no_other_entry_while_it_calls_is_generated() {
    let (ok, out) = generate(&one_at_a_time(r#" sce:takes="orders""#), "orders");
    assert!(ok, "the worked follower:\n{out}");
}

/// A machine takes entries only of the journals it follows, so a call is made for
/// an entry of no other. Red if the deployment is not read for `sce:for`.
#[test]
fn a_call_made_for_an_entry_of_a_journal_not_followed_is_refused() {
    let doc = one_at_a_time("");
    refused(&doc, "returns", "the machine does not follow it");
}

/// A journal no state takes is handed in every configuration (D5), the calling
/// one among them. Red if a call is held to the states that take its journal
/// only where some state does.
#[test]
fn a_call_made_for_an_entry_of_a_journal_no_state_takes_is_refused() {
    refused(&one_at_a_time(""), "orders", "no state takes the journal");
}

/// The second refusal of D5: a state that takes the journal and can be active
/// together with the calling state, in another region of a parallel, above it or
/// below it, lets the entry move while the call runs. Red if the states' places in
/// the tree are not read (`Tree::coexist`).
#[test]
fn a_call_a_taking_state_can_be_active_with_is_refused() {
    let beside = order_out(&format!(
        r#"  <parallel id="standing">
    <state id="taking" sce:takes="orders">
      <transition event="order.placed" type="internal"/>
    </state>
    <state id="region" initial="ready">
      <state id="ready">
        <transition event="go" target="carrying"/>
      </state>
      <state id="carrying">
        {CALL}
      </state>
    </state>
  </parallel>"#
    ));
    refused(
        &beside,
        "orders",
        "the state 'taking', which takes the journal",
    );
    let above = order_out(&format!(
        r#"  <state id="standing" initial="ready" sce:takes="orders">
    <state id="ready">
      <transition event="order.placed" target="carrying"/>
    </state>
    <state id="carrying">
      {CALL}
    </state>
  </state>"#
    ));
    refused(
        &above,
        "orders",
        "the state 'standing', which takes the journal",
    );
}
