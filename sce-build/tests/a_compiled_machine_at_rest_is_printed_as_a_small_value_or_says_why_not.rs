// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the generator prints for a compiled machine at rest (docs/adr/0252): the type
// `<Machine>Held` and its doors, or the sentence that says why there is none; the constant
// first value only where the first entry does no work; the judgement of a duty's host at the
// one door and not at the other; a reader for each published variable and for no other; and
// nothing of it in the machine itself.
//
// The reading is made on the code printed for Rust, hosted and bare-metal, with its comments
// left out and its whitespace removed, so it does not depend on how the code is laid out. That
// the code compiles and runs is held by
// backends/rust/tests/tests/a_machine_at_rest_is_put_down_and_taken_up.rs, and which document
// has the value by the unit tests of sce-build/src/effect_plan/held.rs.

use std::path::PathBuf;
use std::process::Command;

/// The flags the generator is given beside `-l rust`: a hosted machine's and a bare-metal
/// one's.
const TARGETS: &[&[&str]] = &[&[], &["--no-std"]];

/// Two atomic states, a duty, and three variables one of which is published.
const LATCH: &str = r#"
  <datamodel>
    <data id="lit" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="count" sce:type="uint8" expr="3"/>
    <data id="warm" sce:type="bool" expr="true"/>
  </datamodel>
  <state id="off">
    <transition event="press" target="on"/>
  </state>
  <state id="on">
    <onentry>
      <sce:action name="switch_on" effect="duty" released-by="switch_off"/>
      <assign location="lit" expr="warm"/>
      <assign location="count" expr="saturatingAdd(count, 1)"/>
    </onentry>
    <onexit>
      <sce:action name="switch_off" effect="duty"/>
    </onexit>
    <transition event="press" cond="count &lt; 9" target="off"/>
  </state>"#;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// The Rust source the generator prints for the document `latch` whose content is `body`,
/// with the flags `extra`.
fn generate(body: &str, extra: &[&str]) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join("latch.scxml");
    let document = format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="latch" datamodel="sce-static">{body}
</scxml>"#
    );
    std::fs::write(&doc, document).expect("write the document");
    let out = dir.path().join("out");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .env("SCE_WORKSPACE_ROOT", repo_root())
        .args(["generate", "-l", "rust"])
        .args(extra)
        .arg("-o")
        .arg(&out)
        .arg(&doc)
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "generate -l rust {extra:?} failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let machine = out.join("latch_sm.rs");
    std::fs::read_to_string(&machine).unwrap_or_else(|e| panic!("read {}: {e}", machine.display()))
}

/// The code of `source`: its whole-line comments left out and every whitespace removed.
fn code(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// What `code` holds from `from` up to the next `to`.
fn between<'c>(code: &'c str, from: &str, to: &str) -> &'c str {
    let start = code
        .find(from)
        .unwrap_or_else(|| panic!("the code holds no `{from}`"));
    let rest = &code[start + from.len()..];
    let end = rest
        .find(to)
        .unwrap_or_else(|| panic!("the code holds no `{to}` after `{from}`"));
    &rest[..end]
}

#[test]
fn the_value_its_doors_and_its_readers_are_printed_beside_the_machine() {
    for extra in TARGETS {
        let source = generate(LATCH, extra);
        let code = code(&source);
        // 1 bit of the state, 1 + 8 + 1 of the variables.
        assert!(
            code.contains("pubconstLATCH_HELD_BYTES:usize=2;"),
            "{extra:?}: the value is not of eleven bits"
        );
        assert!(
            code.contains("pubstructLatchHeld([u8;LATCH_HELD_BYTES]);"),
            "{extra:?}: the value is not its bytes"
        );
        assert!(
            code.contains("pubconstINITIAL:Self="),
            "{extra:?}: a first entry that does no work leaves no constant"
        );
        assert!(
            source.contains("it is put down as [`LatchHeld`]"),
            "{extra:?}: the machine's documentation does not name the value"
        );

        // A published variable is read from the value, and no other is.
        assert!(
            code.contains("pubconstfnlit(&self)->bool{"),
            "{extra:?}: the published variable is not read from the value"
        );
        for kept_in in ["count", "warm"] {
            assert!(
                !code.contains(&format!("pubconstfn{kept_in}(")),
                "{extra:?}: `{kept_in}` is read by a host, and the document does not publish it"
            );
        }

        // The door judges the host as every door does that a duty's host comes in by, and
        // the one that says it only simulates does not (docs/adr/0038).
        let judged = "HOST_PERFORMS_DUTIES";
        let door = between(&code, "pubfnfrom_held(", "pubfn");
        assert!(
            door.contains(judged),
            "{extra:?}: a simulating host is let in: {door}"
        );
        let simulated = between(
            &code,
            "pubfnfrom_held_simulated(",
            "::sce_rust_runtime::compiled::HeldReader",
        );
        assert!(!simulated.contains(judged), "{extra:?}: {simulated}");

        // A machine that is never put down holds nothing for it.
        let machine = between(&code, "pubstructLatchCompiled", "}");
        assert!(!machine.contains("Held"), "{extra:?}: {machine}");
    }
}

#[test]
fn a_first_entry_that_does_work_is_printed_with_no_constant() {
    let body = r#"
  <datamodel><data id="lit" sce:type="bool" expr="false"/></datamodel>
  <state id="on">
    <onentry><assign location="lit" expr="true"/></onentry>
    <transition event="press" cond="lit" target="off"/>
  </state>
  <state id="off"/>"#;
    for extra in TARGETS {
        let code = code(&generate(body, extra));
        assert!(
            code.contains("pubstructLatchHeld("),
            "{extra:?}: no value at rest"
        );
        assert!(
            !code.contains("pubconstINITIAL:"),
            "{extra:?}: a constant that skips the first entry's work"
        );
    }
}

#[test]
fn a_machine_with_no_small_value_says_why_and_prints_no_door() {
    for (body, why) in [
        (
            r#"
  <state id="off">
    <onentry><send event="late" delay="1s"/></onentry>
    <transition event="late" target="on"/>
  </state>
  <state id="on"/>"#,
            "it sends with a delay, and a send that waits is part of what it is at rest.",
        ),
        (
            r#"
  <datamodel><data id="label" sce:type="string[8]" expr="''"/></datamodel>
  <state id="off">
    <transition event="press" target="on"><assign location="label" expr="'on'"/></transition>
  </state>
  <state id="on"/>"#,
            "its variable `label` is a `string[8]`, and only a bool, a number, an enum or an \
             optional one of these is a small value.",
        ),
    ] {
        for extra in TARGETS {
            let source = generate(body, extra);
            assert!(
                source.contains(
                    "It is not put down as a small value between two events (docs/adr/0252):"
                ) && source.contains(why),
                "{extra:?}: the machine does not say: {why}"
            );
            let code = code(&source);
            assert!(
                code.contains("pubstructLatchCompiled"),
                "{extra:?}: the document is not printed as its own transition body, so the \
                 absence below says nothing"
            );
            for absent in ["LatchHeld", "LATCH_HELD_BYTES", "from_held", "fnheld("] {
                assert!(!code.contains(absent), "{extra:?}: {why} yet `{absent}`");
            }
        }
    }
}
