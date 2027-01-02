// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A map and a set of the sorted lookup (docs/adr/0263) run: one statechart, as
//! the Interpreter's lowering of it under `node` and as the Rust generated for
//! it, driven by the same events, holds the same variables after every one of
//! them. The lowered document's library, `sce_static.js`, is the one the
//! Interpreter installs; what the C++ Interpreter does with the document's own
//! elements is held by its suite, and this file's runner does only what
//! `<assign>`, `<script>` and `<foreach>` say.
//!
//! The Interpreter charges nothing while it runs, so what is held of the cost
//! (D5) is what the cost rests on: each lookup of the sorted index compares no
//! more texts than the binary digits of the entries it holds.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::common;

const SCXML_NS: &str = "http://www.w3.org/2005/07/scxml";
const SCE_NS: &str = "http://sce.dev/ext";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The directory the documents `files` are written in, and the path of the first.
fn written(files: &[(&str, String)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in files {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    let path = dir.path().join(files[0].0);
    (dir, path)
}

/// An event schema `name` of the event `event` whose fields are `fields`.
fn schema(name: &str, event: &str, fields: &[(&str, &str)]) -> String {
    let fields: String = fields
        .iter()
        .map(|(id, ty)| format!("\n    <data id=\"{id}\" sce:type=\"{ty}\" sce:direction=\"in\"/>"))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{event}">
  <datamodel>{fields}
  </datamodel>
</scxml>
"#
    )
}

/// The comparison that walks the higher id first, and an algorithm that returns
/// a sorted map it built, whose keys stand in an order its texts do not.
const ID_AFTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="id_after" version="1.0">
  <sce:signature>
    <sce:param name="a" type="uint32"/>
    <sce:param name="b" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="a &gt; b"/>
  </sce:body>
</scxml>
"#;

const SEEDED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="seeded" version="1.0">
  <sce:signature>
    <sce:param name="amount" type="int32"/>
    <sce:return type="map&lt;uint32, int32, lookup:sorted&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="made" type="map&lt;uint32, int32, lookup:sorted&gt;[4]"/>
    <sce:put target="made" key="7" expr="amount"/>
    <sce:put target="made" key="3" expr="amount"/>
    <sce:put target="made" key="10" expr="amount"/>
    <sce:return expr="made"/>
  </sce:body>
</scxml>
"#;

/// A map, a map walked by a comparison and a set, each of the sorted lookup,
/// put into, asked, read, removed from, cleared, walked and replaced whole.
const TABLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static" name="table">
  <sce:import kind="event-schema" src="put.scxml" as="Put"/>
  <sce:import kind="event-schema" src="drop.scxml" as="Drop"/>
  <sce:import kind="event-schema" src="seek.scxml" as="Seek"/>
  <sce:import kind="event-schema" src="name_put.scxml" as="NamePut"/>
  <sce:import kind="event-schema" src="name_drop.scxml" as="NameDrop"/>
  <sce:import kind="event-schema" src="name_seek.scxml" as="NameSeek"/>
  <sce:import kind="algorithm" src="id_after.scxml" as="IdAfter"/>
  <sce:import kind="algorithm" src="seeded.scxml" as="seeded"/>
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>
  <sce:import kind="enum" src="sce:std/collection/remove_outcome.scxml" as="RemoveOutcome"/>
  <datamodel>
    <data id="amounts" sce:type="map&lt;uint32, int32, lookup:sorted&gt;[4]" sce:direction="out"/>
    <data id="ranked" sce:type="map&lt;uint32, int32, order:IdAfter, lookup:sorted&gt;[4]" sce:direction="out"/>
    <data id="names" sce:type="set&lt;string[8], lookup:sorted&gt;[4]" sce:direction="out"/>
    <data id="found" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="got" sce:type="int32" expr="0" sce:direction="out"/>
    <data id="putResult" sce:type="enum:PutOutcome" expr="PutOutcome.inserted" sce:direction="out"/>
    <data id="removed" sce:type="enum:RemoveOutcome" expr="RemoveOutcome.absent" sce:direction="out"/>
    <data id="errors" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="ids" sce:type="list&lt;uint32&gt;[4]" sce:direction="out"/>
    <data id="held" sce:type="list&lt;int32&gt;[4]" sce:direction="out"/>
    <data id="ranks" sce:type="list&lt;uint32&gt;[4]" sce:direction="out"/>
    <data id="called" sce:type="list&lt;string[8]&gt;[4]" sce:direction="out"/>
  </datamodel>
  <state id="s">
    <transition event="table.put" type="internal">
      <sce:put target="amounts" key="_event.data.id" expr="_event.data.amount" outcome="putResult"/>
      <sce:put target="ranked" key="_event.data.id" expr="_event.data.amount" outcome="putResult"/>
    </transition>
    <transition event="table.seek" type="internal">
      <assign location="found" expr="has(amounts, _event.data.id) &amp;&amp; has(ranked, _event.data.id)"/>
      <assign location="got" expr="amounts[_event.data.id]"/>
    </transition>
    <transition event="table.drop" type="internal">
      <sce:remove target="amounts" key="_event.data.id" outcome="removed"/>
      <sce:remove target="ranked" key="_event.data.id"/>
    </transition>
    <transition event="name.put" type="internal">
      <sce:put target="names" key="_event.data.name" outcome="putResult"/>
    </transition>
    <transition event="name.seek" type="internal">
      <assign location="found" expr="has(names, _event.data.name)"/>
    </transition>
    <transition event="name.drop" type="internal">
      <sce:remove target="names" key="_event.data.name" outcome="removed"/>
    </transition>
    <transition event="walk" type="internal">
      <sce:clear target="ids"/>
      <sce:clear target="held"/>
      <sce:clear target="ranks"/>
      <sce:clear target="called"/>
      <foreach array="amounts" item="amount" sce:key="id">
        <sce:append target="ids" expr="id"/>
        <sce:append target="held" expr="amount"/>
      </foreach>
      <foreach array="ranked" item="amount" sce:key="id">
        <sce:append target="ranks" expr="id"/>
      </foreach>
      <foreach array="names" item="name">
        <sce:append target="called" expr="name"/>
      </foreach>
    </transition>
    <transition event="wipe" type="internal">
      <sce:clear target="amounts"/>
      <sce:clear target="ranked"/>
    </transition>
    <transition event="seed" type="internal">
      <assign location="amounts" expr="seeded(5)"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="errors" expr="saturatingAdd(errors, 1)"/>
    </transition>
  </state>
</scxml>
"#;

fn table_documents() -> Vec<(&'static str, String)> {
    let id = [("id", "uint32")];
    let name = [("name", "string[8]")];
    vec![
        ("table.scxml", TABLE.to_string()),
        (
            "put.scxml",
            schema("put", "table.put", &[("id", "uint32"), ("amount", "int32")]),
        ),
        ("drop.scxml", schema("drop", "table.drop", &id)),
        ("seek.scxml", schema("seek", "table.seek", &id)),
        ("name_put.scxml", schema("name_put", "name.put", &name)),
        ("name_drop.scxml", schema("name_drop", "name.drop", &name)),
        ("name_seek.scxml", schema("name_seek", "name.seek", &name)),
        ("id_after.scxml", ID_AFTER.to_string()),
        ("seeded.scxml", SEEDED.to_string()),
    ]
}

/// The events the machine is driven by: each its name and its data.
fn events() -> Vec<(&'static str, Value)> {
    let put = |id: u32, amount: i32| ("table.put", json!({"id": id, "amount": amount}));
    let seek = |id: u32| ("table.seek", json!({"id": id}));
    let dropped = |id: u32| ("table.drop", json!({"id": id}));
    let name = |event: &'static str, name: &str| (event, json!({"name": name}));
    let bare = |event: &'static str| (event, json!({}));
    vec![
        put(3, 30),
        put(10, 100),
        put(7, 70),
        put(1, 10),
        // A fifth key finds both full.
        put(20, 200),
        put(7, 71),
        seek(7),
        seek(99),
        bare("walk"),
        dropped(10),
        seek(10),
        put(20, 201),
        bare("walk"),
        dropped(3),
        dropped(3),
        seek(1),
        name("name.put", "b"),
        name("name.put", "aa"),
        name("name.put", "a"),
        name("name.put", "ab"),
        name("name.put", "z"),
        name("name.put", "aa"),
        name("name.seek", "aa"),
        name("name.seek", "q"),
        name("name.drop", "aa"),
        name("name.drop", "aa"),
        name("name.seek", "ab"),
        bare("walk"),
        bare("wipe"),
        seek(1),
        put(5, 50),
        bare("walk"),
        // A map an algorithm returns, replacing what the variable held.
        bare("seed"),
        put(1, 1),
        seek(3),
        seek(10),
        seek(7),
        seek(9),
        dropped(7),
        put(2, 2),
        bare("walk"),
    ]
}

/// The lowered document as what the runner does: the expression of each
/// `<data>`, and the executable content of each transition by its event.
fn program(lowered: &str) -> Value {
    fn steps(parent: roxmltree::Node<'_, '_>) -> Vec<Value> {
        parent
            .children()
            .filter(roxmltree::Node::is_element)
            .map(|node| {
                let attr = |name: &str| {
                    node.attribute(name)
                        .unwrap_or_else(|| panic!("no {name} on {node:?}"))
                };
                match node.tag_name().name() {
                    "assign" => json!({"assign": [attr("location"), attr("expr")]}),
                    "script" => json!({"script": node.text().expect("a script has code")}),
                    "foreach" => json!({"foreach": {
                        "array": attr("array"),
                        "item": attr("item"),
                        "key": node.attribute((SCE_NS, "key")),
                        "index": node.attribute("index"),
                        "body": steps(node),
                    }}),
                    other => panic!("the runner does not run <{other}>:\n{node:?}"),
                }
            })
            .collect()
    }
    let document = roxmltree::Document::parse(lowered).expect("the lowered document is XML");
    let elements = |name: &'static str| {
        document
            .descendants()
            .filter(move |n| n.has_tag_name((SCXML_NS, name)))
    };
    let data: Vec<Value> = elements("data")
        .map(|node| {
            json!([
                node.attribute("id").expect("a data has an id"),
                node.attribute("expr").expect("a lowered data has an expr"),
            ])
        })
        .collect();
    let transitions: serde_json::Map<String, Value> = elements("transition")
        .map(|node| {
            let event = node.attribute("event").expect("a transition has an event");
            (event.to_string(), Value::Array(steps(node)))
        })
        .collect();
    json!({"data": data, "transitions": transitions})
}

/// Count, in the installed library, the texts each lookup of a sorted index
/// compares.
fn counting(mut program: Value) -> Value {
    let installer = program["data"][0][1]
        .as_str()
        .expect("the library is installed first")
        .to_string();
    let mut counted = installer;
    for (from, to) in [
        (
            "var high = this.texts.length; while",
            "var high = this.texts.length; var sceFind = {n: high, h: 0}; sceFinds.push(sceFind); while",
        ),
        (
            "if (this.texts[middle] < text)",
            "sceFind.h += 1; if (this.texts[middle] < text)",
        ),
    ] {
        assert_eq!(
            counted.matches(from).count(),
            1,
            "the search of the sorted index is no longer written `{from}`"
        );
        counted = counted.replace(from, to);
    }
    program["data"][0][1] = Value::String(counted);
    program
}

/// Runs the program of argument 1 over the events of argument 2 and prints, one
/// line each, the variables at the start and after each event, then the
/// lookups the sorted indexes made.
const RUNNER: &str = r#"
const fs = require('fs');
const vm = require('vm');
const program = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const events = JSON.parse(fs.readFileSync(process.argv[3], 'utf8'));
// The predicate the processor provides, which the library takes as it installs.
const context = vm.createContext({ sceFinds: [], In: () => true });
const run = (code) => vm.runInContext(code, context);
const ids = [];
for (const [id, expr] of program.data) {
  run('var ' + id + ' = (' + expr + ');');
  if (id !== 'SceStaticInstalled') { ids.push(id); }
}
const show = () => {
  const state = {};
  for (const id of ids) { state[id] = JSON.parse(run('JSON.stringify(' + id + ')')); }
  console.log(JSON.stringify(state));
};
const execute = (steps) => {
  for (const step of steps) {
    if (step.assign) {
      run(step.assign[0] + ' = (' + step.assign[1] + ');');
    } else if (step.script !== undefined) {
      run(step.script);
    } else {
      const loop = step.foreach;
      const walked = run(loop.array).slice();
      for (let at = 0; at < walked.length; at++) {
        const entry = walked[at];
        if (loop.key !== null) {
          context[loop.key] = entry[0];
          context[loop.item] = entry[1];
        } else {
          context[loop.item] = entry;
        }
        if (loop.index !== null) { context[loop.index] = at; }
        execute(loop.body);
      }
    }
  }
};
show();
for (const [name, data] of events) {
  context._event = { name: name, data: data };
  try {
    execute(program.transitions[name]);
  } catch (error) {
    context._event = { name: 'error.execution', data: {} };
    execute(program.transitions['error.execution']);
  }
  show();
}
console.log(JSON.stringify(context.sceFinds.map((find) => [find.n, find.h])));
"#;

/// `sce-codegen generate -l rust --with-imports` of the document at `path`, under
/// the deployment `deploy` where one is given, compiled with a `main` that
/// drives `machine` by `events` and prints its saved state at the start and after
/// each: the saved states, and the generated text.
fn run_rust(
    rustc: &Path,
    path: &Path,
    deploy: Option<&Path>,
    machine: &str,
    events: &[(&str, Value)],
) -> (Vec<Value>, String) {
    let out = tempfile::tempdir().expect("an output directory");
    // The units the document imports are written with no deployment, which
    // `--with-imports` does not take, and the machine is then written again
    // under it.
    let mut runs: Vec<Vec<&std::ffi::OsStr>> = vec![vec!["--with-imports".as_ref()]];
    if let Some(deploy) = deploy {
        runs.push(vec!["--deploy".as_ref(), deploy.as_os_str()]);
    }
    for extra in runs {
        let generated = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .arg("--workspace-root")
            .arg(repo_root())
            .args(["generate", "-l", "rust", "-o"])
            .arg(out.path())
            .args(extra)
            .arg(path)
            .output()
            .expect("invoke sce-codegen");
        assert!(
            generated.status.success(),
            "rust generates {machine}:\n{}",
            String::from_utf8_lossy(&generated.stderr)
        );
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(out.path())
        .expect("the output directory is read")
        .map(|entry| entry.expect("an entry").path())
        .filter(|file| file.extension().is_some_and(|written| written == "rs"))
        .filter(|file| {
            let name = file.to_string_lossy();
            // The include shims, and the table of a deployment's peers, which
            // the mesh runtime reads and no machine names.
            !name.ends_with(".include.rs") && !name.ends_with("_mesh_peers.rs")
        })
        .collect();
    files.sort();
    let text: String = files
        .iter()
        .map(|file| std::fs::read_to_string(file).expect("read a unit"))
        .collect();
    let modules: String = files
        .iter()
        .map(|file| {
            let stem = file
                .file_stem()
                .and_then(|stem| stem.to_str())
                .expect("a unit has a name");
            format!("#[path = \"{}\"]\npub mod {stem};\n", file.display())
        })
        .collect();
    let mut name = machine.to_string();
    name[..1].make_ascii_uppercase();
    let steps: String = events
        .iter()
        .map(|(event, data)| {
            format!(
                "    engine.raise_external_by_name({event:?}, {:?});\n    engine.step();\n    \
                 println!(\"{{}}\", engine.save().expect(\"saves\").to_json());\n",
                data.to_string()
            )
        })
        .collect();
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let root = scratch.path().join("main.rs");
    std::fs::write(
        &root,
        format!(
            "{modules}\nuse {machine}_sm::*;\n\n\
             fn main() {{\n    \
             let mut engine = ::sce_rust_runtime::Engine::new({name}Policy::new());\n    \
             assert!(engine.initialize().is_ok());\n    \
             println!(\"{{}}\", engine.save().expect(\"saves\").to_json());\n{steps}}}\n"
        ),
    )
    .expect("write the program");
    let program = scratch.path().join("run");
    let built = Command::new(rustc)
        .args(["--edition", "2021", "--crate-name", "run"])
        .args(common::rust_runtime::statechart_rustc_flags(scratch.path()))
        .arg("-o")
        .arg(&program)
        .arg(&root)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "{machine} does not compile:\n{}\n{text}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the machine runs");
    assert!(
        ran.status.success(),
        "{machine} fails:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let states = String::from_utf8(ran.stdout)
        .expect("utf-8")
        .lines()
        .map(|line| {
            let saved: Value = serde_json::from_str(line).expect("a saved state is JSON");
            saved["variables"].clone()
        })
        .collect();
    (states, text)
}

/// docs/adr/0263, D4 and D6: the Interpreter and the generated Rust hold the
/// same variables at the start and after every event, over a put of a new key,
/// of a held one and of one past the bound, a read of a held and of an absent
/// key, a remove, a clear, a walk in the put order and in a comparison's, and a
/// map replaced by one an algorithm returns, whose index the library builds
/// from entries no put of this machine placed. Turns red if the library's
/// sorted index loses, misplaces or keeps a position.
#[test]
fn the_interpreter_holds_what_rust_holds_after_every_event() {
    let (Some(node), Some(rustc)) = (
        sce_build::toolchain::require_any_or_skip(&["node"], "run a lowered sorted map"),
        sce_build::toolchain::require_any_or_skip(&["rustc"], "run a generated sorted map"),
    ) else {
        return;
    };
    let (dir, path) = written(&table_documents());
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|e| panic!("the Interpreter lowers the machine: {e:?}"));
    let events = events();

    let (runner, program_file, events_file) = (
        dir.path().join("runner.js"),
        dir.path().join("program.json"),
        dir.path().join("events.json"),
    );
    std::fs::write(&runner, RUNNER).expect("write the runner");
    std::fs::write(&program_file, counting(program(&lowered)).to_string())
        .expect("write the program");
    let listed: Vec<Value> = events
        .iter()
        .map(|(name, data)| json!([name, data]))
        .collect();
    std::fs::write(&events_file, Value::Array(listed).to_string()).expect("write the events");
    let ran = Command::new(node)
        .args([&runner, &program_file, &events_file])
        .output()
        .expect("node runs");
    assert!(
        ran.status.success(),
        "the lowered machine fails:\n{}\n{lowered}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let mut lines: Vec<Value> = String::from_utf8(ran.stdout)
        .expect("utf-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line is JSON"))
        .collect();
    let finds: Vec<(u32, u32)> =
        serde_json::from_value(lines.pop().expect("the lookups")).expect("pairs");

    let (rust, _) = run_rust(&rustc, &path, None, "table", &events);
    assert_eq!(rust.len(), events.len() + 1);
    assert_eq!(lines.len(), rust.len());
    for (at, (interpreted, generated)) in lines.iter().zip(&rust).enumerate() {
        let after = at.checked_sub(1).map(|at| &events[at]);
        assert_eq!(interpreted, generated, "step {at}, after {after:?}");
    }

    // What the document says, of the step after the walk that follows the puts:
    // the put order, and the order of the comparison.
    let walked = &rust[9];
    assert_eq!(walked["ids"], json!([3, 10, 7, 1]), "{walked}");
    assert_eq!(walked["held"], json!([30, 100, 71, 10]), "{walked}");
    assert_eq!(walked["ranks"], json!([10, 7, 3, 1]), "{walked}");
    assert_eq!(walked["errors"], json!(1), "the read of 99: {walked}");

    // D5: a lookup of n entries compares at most the binary digits of n.
    assert!(
        finds.iter().any(|&(n, _)| n == 4),
        "no lookup of a full index: {finds:?}"
    );
    for &(n, compared) in &finds {
        assert!(
            compared <= u32::BITS - n.leading_zeros(),
            "{compared} comparisons over {n} entries"
        );
    }
}

/// A statechart that holds references to blobs in a map of the sorted lookup.
const PHOTOS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static" name="photos">
  <sce:import kind="event-schema" src="sce:std/host/blob_ref.scxml" as="Photo"/>
  <datamodel>
    <data id="photo" sce:type="record:Photo" sce:max-size="photo_bytes=10">
      <sce:set name="handle" expr="''"/>
      <sce:set name="size" expr="0"/>
      <sce:set name="sha256" expr="''"/>
      <sce:set name="media_type" expr="''"/>
      <sce:set name="name" expr="''"/>
    </data>
    <data id="album" sce:type="map&lt;uint32, record:Photo, lookup:sorted&gt;[3]" sce:max-size="photo_bytes=10" sce:direction="out"/>
    <data id="found" sce:type="bool" expr="false" sce:direction="out"/>
    <data id="seen" sce:type="set&lt;uint32&gt;[3]" sce:direction="out"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <sce:put target="seen" key="5"/>
      <sce:put target="album" key="2" expr="photo"/>
      <sce:put target="album" key="1" expr="photo"/>
      <sce:remove target="album" key="2"/>
      <assign location="found" expr="has(album, 1) &amp;&amp; !has(album, 2)"/>
    </transition>
  </state>
</scxml>
"#;

/// docs/adr/0263, D6, and docs/adr/0249, D1: a table that reaches a blob is kept
/// by no rows, so a deployment that keeps its tables by their rows holds a
/// sorted one of them in the sorted storage beside the hashed one it records
/// the rows of, and it runs. The Interpreter holds
/// no reference to a blob and refuses the machine by name (docs/adr/0153, D9).
#[test]
fn a_sorted_table_of_blobs_runs_on_rust_under_rows_and_the_interpreter_refuses_it() {
    let (dir, path) = written(&[("photos.scxml", PHOTOS.to_string())]);
    let refusal =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .expect_err("the Interpreter holds no blob");
    assert!(
        format!("{refusal:?}").contains("blob_ref.scxml"),
        "{refusal:?}"
    );

    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "run a generated sorted table of blobs",
    ) else {
        return;
    };
    let deploy = dir.path().join("deploy.yaml");
    std::fs::write(
        &deploy,
        "version: \"1.0\"\ntopology:\n  device:\n    machines:\n      photos:\n        \
         source: photos.scxml\n        sessions: { key_from: none, idle_ms: 1000, tables: rows }\n",
    )
    .expect("write the deployment");
    let (states, text) = run_rust(&rustc, &path, Some(&deploy), "photos", &[("go", json!({}))]);
    assert!(
        text.contains("::sce_rust_runtime::portable::Sorted<SceStorage>"),
        "the sorted table is held in the sorted storage:\n{text}"
    );
    assert!(
        text.contains("::sce_rust_runtime::portable::Rows"),
        "the deployment keeps the other table by its rows:\n{text}"
    );
    assert_eq!(states[1]["found"], json!(true), "{}", states[1]);
}
