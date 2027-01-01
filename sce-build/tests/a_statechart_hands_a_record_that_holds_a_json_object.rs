// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A record that holds a JSON object of no schema (docs/adr/0163, "Amendment
//! (2027-01-01)") is read whole from a map or a list of the statechart that keeps
//! it, and handed to an imported algorithm, one at a time and as a list, which
//! reads its other fields and carries the object without reading it.
//!
//! * the statechart keeps \`entries\`, a map of \`record:Entry\` by id, whose
//!   \`metadata\` is \`optional<json_object[...]>\`, takes one out of it into a
//!   record variable, and hands it, and the list an event brought, to algorithms;
//! * the generated Rust compiles and runs: the object a delivery brought is the
//!   one the record holds after the read out of the map;
//! * an algorithm reads the carried field nowhere, and holds such a record in no
//!   place it would build it in;
//! * every other backend refuses the document by name.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;

/// The type the metadata of a record is written in.
const METADATA: &str = "optional&lt;json_object[64, depth 4, members 8]&gt;";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The event schema \`name\` of \`event\`, whose fields are \`fields\`, importing
/// \`imports\`.
fn schema(name: &str, event: &str, imports: &str, fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  {imports}
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
    )
}

fn field(id: &str, ty: &str) -> String {
    format!(r#"    <data id="{id}" sce:type="{ty}" sce:direction="in"/>"#)
}

fn entry() -> String {
    schema(
        "entry",
        "entry.added",
        "",
        &[
            field("id", "string[8]"),
            field("fingerprint", "uint32"),
            field("name", "string[16]"),
            field("metadata", METADATA),
        ]
        .join("\n"),
    )
}

fn activation() -> String {
    schema(
        "activation",
        "activation.added",
        r#"<sce:import kind="event-schema" src="entry.scxml" as="Entry"/>"#,
        &field("components", "list&lt;record:Entry&gt;[4]"),
    )
}

fn read() -> String {
    schema("read", "entry.read", "", &field("key", "string[8]"))
}

/// An algorithm \`name\` over \`entry.scxml\`, whose signature is \`signature\` and
/// body \`body\`.
fn algorithm(name: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry"/>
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

/// Whether the one record has the fingerprint asked for.
fn one_is() -> String {
    algorithm(
        "one_is",
        r#"    <sce:param name="entry" type="record:Entry"/>
    <sce:param name="wanted" type="uint32"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="entry.fingerprint === wanted"/>"#,
    )
}

/// Whether any record of a list has the fingerprint asked for.
fn any_is() -> String {
    algorithm(
        "any_is",
        r#"    <sce:param name="entries" type="list&lt;record:Entry&gt;[4]"/>
    <sce:param name="wanted" type="uint32"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:foreach item="e" in="entries">
      <sce:if cond="e.fingerprint === wanted">
        <sce:return expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="false"/>"#,
    )
}

const STATECHART: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="watching" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="entry.scxml" as="Entry"/>
  <sce:import kind="event-schema" src="read.scxml" as="Read"/>
  <sce:import kind="event-schema" src="activation.scxml" as="Activation"/>
  <sce:import kind="algorithm" src="one_is.scxml" as="OneIs"/>
  <sce:import kind="algorithm" src="any_is.scxml" as="AnyIs"/>
  <datamodel>
    <data id="entries" sce:type="map&lt;string[8], record:Entry&gt;[4]"/>
    <data id="entry" sce:type="record:Entry">
      <sce:set name="id" expr="''"/>
      <sce:set name="fingerprint" expr="0"/>
      <sce:set name="name" expr="''"/>
    </data>
    <data id="components" sce:type="list&lt;record:Entry&gt;[4]"/>
    <data id="one" sce:type="uint32" expr="0"/>
    <data id="any" sce:type="uint32" expr="0"/>
    <data id="missing" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="watching">
    <transition event="entry.added" type="internal">
      <sce:put target="entries" key="_event.data.id" expr="_event.data"/>
    </transition>
    <transition event="entry.read" type="internal">
      <assign location="entry" expr="entries[_event.data.key]"/>
      <if cond="OneIs(entry, 7)">
        <assign location="one" expr="one + 1"/>
      </if>
    </transition>
    <transition event="activation.added" type="internal">
      <assign location="components" expr="_event.data.components"/>
      <if cond="AnyIs(components, 7)">
        <assign location="any" expr="any + 1"/>
      </if>
    </transition>
    <transition event="entry.reread" type="internal">
      <assign location="entry" expr="entries[entry.id]"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="missing" expr="saturatingAdd(missing, 1)"/>
    </transition>
  </state>
</scxml>
"#;

/// Every document the statechart reaches, written into a directory.
fn laid() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in [
        ("entry.scxml", entry()),
        ("read.scxml", read()),
        ("activation.scxml", activation()),
        ("one_is.scxml", one_is()),
        ("any_is.scxml", any_is()),
        ("probe.scxml", STATECHART.to_string()),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

/// \`sce-codegen --error-format=json <args> <path>\`: whether it passed, and what
/// it said.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

#[test]
fn check_accepts_it_for_rust() {
    let dir = laid();
    let (ok, out) = run(&["check", "-l", "rust"], &dir.path().join("probe.scxml"));
    assert!(ok, "{out}");
}

/// Every Rust file \`dir\` holds, as modules of one crate, beside \`harness\`.
fn crate_of(dir: &Path, harness: &str) -> String {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("read the output")
        .map(|entry| entry.expect("an output file").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    let mut text = String::new();
    for file in files {
        let module = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a generated file has a name");
        text.push_str(&format!("#[path = {:?}]\npub mod {module};\n", file));
    }
    text.push_str(harness);
    text
}

/// The machine run over one delivery that puts an entry and one that reads it
/// out of the map, and one that brings a list of entries.
const HARNESS: &str = r##"
#[cfg(test)]
mod harness {
    use super::probe_sm::*;
    use sce_rust_runtime::Engine;

    fn saved(engine: &Engine<ProbePolicy>, id: &str) -> String {
        let state = engine.save().expect("saved between two events");
        let (_, value) = state
            .variables
            .iter()
            .find(|(name, _)| name == id)
            .expect("the variable is held");
        sce_rust_runtime::json::write(value)
    }

    fn deliver(engine: &mut Engine<ProbePolicy>, event: &str, data: &str) {
        engine.raise_external_by_name(event, data);
        engine.step();
    }

    #[test]
    fn the_object_is_read_out_of_the_map_with_its_record() {
        let mut engine = Engine::new(ProbePolicy::new());
        let Ok(()) = engine.initialize();
        deliver(
            &mut engine,
            "entry.added",
            r#"{"id":"a","fingerprint":7,"name":"n","metadata":{"z":2,"a":1}}"#,
        );
        deliver(&mut engine, "entry.read", r#"{"key":"a"}"#);
        assert_eq!(saved(&engine, "one"), "1");
        let entry = saved(&engine, "entry");
        assert!(entry.contains(r#""metadata":{"a":1,"z":2}"#), "{entry}");
        assert_eq!(saved(&engine, "missing"), "0");
        deliver(
            &mut engine,
            "activation.added",
            r#"{"components":[{"id":"b","fingerprint":1,"name":"x","metadata":null},{"id":"c","fingerprint":7,"name":"y","metadata":{}}]}"#,
        );
        assert_eq!(saved(&engine, "any"), "1");
        // A key the map does not hold writes nothing and raises.
        deliver(&mut engine, "entry.read", r#"{"key":"gone"}"#);
        assert_eq!(saved(&engine, "missing"), "1");
        assert_eq!(saved(&engine, "entry"), entry);
        // A key read out of the record the copy writes.
        deliver(&mut engine, "entry.reread", "{}");
        assert_eq!(saved(&engine, "missing"), "1");
        assert_eq!(saved(&engine, "entry"), entry);
    }
}
"##;

#[test]
fn the_generated_machine_compiles_and_carries_the_object() {
    let dir = laid();
    let out = tempfile::tempdir().expect("an output directory");
    // The machine, then each unit it names: the schemas and the algorithms.
    for document in [
        "probe.scxml",
        "entry.scxml",
        "read.scxml",
        "activation.scxml",
        "one_is.scxml",
        "any_is.scxml",
    ] {
        let (ok, said) = run(
            &[
                "generate",
                "-l",
                "rust",
                "-o",
                out.path().to_str().expect("a utf-8 path"),
            ],
            &dir.path().join(document),
        );
        assert!(ok, "{document}: {said}");
    }

    let scratch = tempfile::tempdir().expect("a scratch directory");
    let flags = common::rust_runtime::statechart_rustc_flags(scratch.path());
    let source = scratch.path().join("lib.rs");
    std::fs::write(&source, crate_of(out.path(), HARNESS)).expect("write the crate");
    let harness = scratch.path().join("harness");
    let compiled = Command::new("rustc")
        .args(["--edition", "2021", "--test", "--cap-lints", "allow", "-o"])
        .arg(&harness)
        .arg(&source)
        .args(&flags)
        .output()
        .expect("invoke rustc");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&harness).output().expect("run the harness");
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(
        ran.status.success() && said.contains("1 passed"),
        "{said}\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// An algorithm that holds the record in a place that would build one, or reads
/// the object, is refused naming it.
#[test]
fn an_algorithm_carries_the_object_and_reads_none_of_it() {
    let dir = laid();
    let reading = algorithm(
        "reads",
        r#"    <sce:param name="entry" type="record:Entry"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="entry.metadata === null"/>"#,
    );
    let local = algorithm(
        "locals",
        r#"    <sce:param name="entry" type="record:Entry"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="other" type="record:Entry">
      <sce:set name="id" expr="entry.id"/>
      <sce:set name="fingerprint" expr="entry.fingerprint"/>
      <sce:set name="name" expr="entry.name"/>
    </sce:var>
    <sce:return expr="true"/>"#,
    );
    let returned = algorithm(
        "returns",
        r#"    <sce:param name="entry" type="record:Entry"/>
    <sce:return type="record:Entry"/>"#,
        r#"    <sce:return expr="entry"/>"#,
    );
    for (name, text, naming) in [
        ("reads.scxml", reading, "metadata"),
        ("locals.scxml", local, "json_object"),
        ("returns.scxml", returned, "json_object"),
    ] {
        std::fs::write(dir.path().join(name), text).expect("write a document");
        let (ok, said) = run(&["check", "-l", "rust"], &dir.path().join(name));
        assert!(!ok && said.contains(naming), "{name}: {said}");
    }
}

/// A backend that holds no JSON object refuses the algorithm on its own too,
/// naming it.
#[test]
fn every_other_backend_refuses_the_algorithm_by_name() {
    let dir = laid();
    for &language in sce_build::generator::Language::ALL {
        if language == sce_build::generator::Language::Rust {
            continue;
        }
        let lane = language.canonical_name();
        let mut args = vec!["check", "-l", lane];
        if language == sce_build::generator::Language::Go {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (ok, said) = run(&args, &dir.path().join("one_is.scxml"));
        assert!(
            !ok && said.contains("json_object[64, depth 4, members 8]"),
            "{lane}:\n{said}"
        );
    }
}

/// Every other backend refuses the statechart, naming the object.
#[test]
fn every_other_backend_refuses_it_by_name() {
    let dir = laid();
    for &language in sce_build::generator::Language::ALL {
        if language == sce_build::generator::Language::Rust {
            continue;
        }
        let lane = language.canonical_name();
        let out = tempfile::tempdir().expect("an output directory");
        let out = out.path().to_str().expect("a utf-8 path").to_string();
        let mut args = vec!["generate", "-l", lane, "-o", out.as_str()];
        if language == sce_build::generator::Language::Go {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (ok, said) = run(&args, &dir.path().join("probe.scxml"));
        assert!(!ok, "{lane}:\n{said}");
        assert!(
            said.contains("\"code\":\"generate/unsupported-feature\"")
                && said.contains("json_object[64, depth 4, members 8]"),
            "{lane}:\n{said}"
        );
    }
}
