// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `orchestrate --deploy` is the one producer of a deployed set: each statechart
// of the set is given what `generate --deploy` gives one document, the
// deployment's mutations of its model before its machine is generated and,
// written beside the machine, its transport (SCE_MESH.md section 7.3).
//
// Before it was, a deployment whose machines import other documents had no
// producer for its transport: `generate --deploy` refuses `--with-imports`,
// and `orchestrate --deploy --with-imports` judged the set against the
// deployment and wrote no peer table, no pool and no journal a pool follows,
// beside machines generated without the deployment's mutations.
//
// Each property is a test of its own:
//   - a deployed set whose machines import an event schema writes each
//     machine's peer table, the follower's `Follows` entry among them, in the
//     bytes `generate --deploy` writes for that machine;
//   - each machine of a deployed set is generated with the deployment's
//     mutations of its model;
//   - a statechart the deployment places no machine on is refused by the set
//     as `generate --deploy` refuses it, on that document.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen --workspace-root <repo> --error-format json`, then `args`.
fn sce_codegen(args: &[&str]) -> Output {
    Command::new(codegen())
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["--error-format", "json"])
        .args(args)
        .output()
        .expect("run sce-codegen")
}

fn utf8(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 path")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn succeeded(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} failed (exit {:?}): {}",
        out.status.code(),
        stderr(out)
    );
}

/// The first NDJSON record a refused run leaves on stderr.
fn record(out: &Output) -> serde_json::Value {
    let text = stderr(out);
    let line = text
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no NDJSON record on stderr:\n{text}"));
    serde_json::from_str(line).unwrap_or_else(|e| panic!("record does not parse ({e}): {line}"))
}

/// The manifest's artifacts, each relative to `root`, in the order it lists
/// them.
fn artifacts(out: &Output, root: &Path) -> Vec<String> {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no manifest on stdout:\n{stdout}"));
    let manifest: serde_json::Value =
        serde_json::from_str(line).unwrap_or_else(|e| panic!("manifest does not parse ({e})"));
    manifest["artifacts"]
        .as_array()
        .expect("the manifest lists its artifacts")
        .iter()
        .map(|entry| {
            let path = Path::new(entry["path"].as_str().expect("a path"));
            path.strip_prefix(root)
                .unwrap_or_else(|_| panic!("{} is not under {}", path.display(), root.display()))
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// `text` without its provenance header, the `// source: ` lines naming the
/// documents it was generated from and the `// source-hash: ` line of their
/// digest: a document set's files are headed by every document of the set and
/// one document's run by that document, which is the set's drift contract, and
/// that header is all the two runs are asked to differ in.
fn without_provenance_header(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("// source: ") && !line.starts_with("// source-hash: "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The schema of the fact the journal keeps, its valid time the field `at`.
const BOOKED: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="room_booked" sce:event-name="room.booked">
  <datamodel>
    <data id="room" sce:type="string[16]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// A statechart named `name` that imports [`BOOKED`], whose `book` transition
/// holds `body` and whose `room.booked` transition applies the fact.
fn statechart(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="{name}">
  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
  <datamodel>
    <data id="booked" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <transition event="book" type="internal">
{body}
    </transition>
    <transition event="room.booked" type="internal">
      <assign location="booked" expr="booked + 1"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A fact said into the journal, of every field of [`BOOKED`].
const SAYS: &str = r#"      <send type="sce:journal" event="room.booked">
        <param name="room" expr="'east'"/>
        <param name="at" expr="1700000000000"/>
      </send>"#;

/// One device, two keyed pools: `settings`, which keeps a journal, and
/// `company`, one session that follows it (docs/adr/0114, D4).
const JOURNAL_DEPLOY: &str = r#"version: "1.0"
topology:
  cloud:
    machines:
      settings:
        source: settings.scxml
        sessions: { key_from: client, idle_ms: 1000 }
        journal: true
      company:
        source: company.scxml
        sessions: { key_from: none, idle_ms: 1000 }
        follows: [settings]
"#;

/// docs/adr/0114, D4: a deployed set whose machines import an event schema,
/// one keeping a journal and one following it, run as `orchestrate --deploy
/// --with-imports`, writes each machine's peer table beside its machine, the
/// follower's naming the journal it follows, in the bytes `generate --deploy`
/// writes for that machine alone. Red if the set writes no transport, or
/// writes it from a model other than the one `generate --deploy` reads.
#[test]
fn a_deployed_set_with_imports_writes_each_machine_s_transport_as_generate_writes_it() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    let settings_doc = statechart("settings", SAYS);
    let company_doc = statechart("company", "");
    for (file, text) in [
        ("room_booked.scxml", BOOKED),
        ("settings.scxml", settings_doc.as_str()),
        ("company.scxml", company_doc.as_str()),
        ("deploy.yaml", JOURNAL_DEPLOY),
    ] {
        fs::write(src.join(file), text).expect("write an input");
    }
    let deploy = src.join("deploy.yaml");
    let settings = src.join("settings.scxml");
    let company = src.join("company.scxml");

    let set = tmp.path().join("set");
    let run = sce_codegen(&[
        "orchestrate",
        "--scxml",
        utf8(&settings),
        "--scxml",
        utf8(&company),
        "--with-imports",
        "--deploy",
        utf8(&deploy),
        "--input-root",
        utf8(&src),
        "--language",
        "rust",
        "--output-dir",
        utf8(&set),
    ]);
    succeeded(&run, "orchestrate --deploy --with-imports");
    let written = artifacts(&run, &set);
    for file in [
        "settings_sm.rs",
        "company_sm.rs",
        "settings_mesh_peers.rs",
        "company_mesh_peers.rs",
    ] {
        assert_eq!(
            written.iter().filter(|w| *w == file).count(),
            1,
            "{file} is listed once among the artifacts: {written:?}"
        );
        assert!(set.join(file).is_file(), "{file} was not written");
    }

    let follower = fs::read_to_string(set.join("company_mesh_peers.rs")).expect("the follower");
    for expected in [
        "follows: sce_rust_mesh::peers::Follows {",
        "journals: &[\"settings\"],",
        "event: \"room.booked\",",
        "key_from: sce_rust_mesh::peers::KeyFrom::One,",
    ] {
        assert!(
            follower.contains(expected),
            "missing `{expected}`:\n{follower}"
        );
    }
    let writer = fs::read_to_string(set.join("settings_mesh_peers.rs")).expect("the writer");
    assert!(
        writer.contains("follows: sce_rust_mesh::peers::Follows::NONE,"),
        "the pool that keeps the journal follows none:\n{writer}"
    );

    for (machine, document) in [("settings", &settings), ("company", &company)] {
        let alone = tmp.path().join(format!("alone_{machine}"));
        let run = sce_codegen(&[
            "generate",
            utf8(document),
            "--deploy",
            utf8(&deploy),
            "--input-root",
            utf8(&src),
            "--language",
            "rust",
            "--output-dir",
            utf8(&alone),
        ]);
        succeeded(&run, &format!("generate --deploy {machine}"));
        let file = format!("{machine}_mesh_peers.rs");
        let in_set = fs::read_to_string(set.join(&file)).expect("the set's peer table");
        let by_itself = fs::read_to_string(alone.join(&file)).expect("the document's peer table");
        assert_eq!(
            without_provenance_header(&in_set),
            without_provenance_header(&by_itself),
            "{file}: the set wrote another transport than `generate --deploy` writes"
        );
    }
}

/// A statechart of the smallest shape, named `name`.
fn plain(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       name="{name}"
       version="1.0"
       initial="idle"
       datamodel="ecmascript">
  <state id="idle"/>
</scxml>
"##
    )
}

/// One machine, `plain`, whose scheduler gives its event queue a capacity.
const CAPACITY_DEPLOY: &str = r#"version: "1.0"
topology:
  dev1:
    machines:
      plain:
        source: plain.scxml
        platform:
          class: ap
          os: linux
        scheduler:
          kind: cooperative
          worker_stack_budget: 1024
          tick_period_us: 1000
          worker_slot_budget_us: 100
          keepalive_jitter_budget_us: 50
          default_event_queue_capacity: 64
"#;

/// `orchestrate` over `documents`, each a `--scxml`, for Rust into `out`, with
/// `--deploy deploy` when one is given.
fn orchestrate(documents: &[&Path], deploy: Option<&Path>, out: &Path) -> Output {
    let mut args: Vec<&str> = vec!["orchestrate"];
    for document in documents {
        args.extend(["--scxml", utf8(document)]);
    }
    if let Some(deploy) = deploy {
        args.extend(["--deploy", utf8(deploy)]);
    }
    args.extend(["--language", "rust", "--output-dir", utf8(out)]);
    sce_codegen(&args)
}

/// The capacity line the Rust machine carries for a queue of 64.
const CAPACITY_64: &str = "pub const EVENT_QUEUE_CAPACITY: usize = 64;";

/// Each machine of a deployed set is generated with the deployment's mutations
/// of its model, the capacity its scheduler gives its event queue among them
/// (`default_event_queue_capacity`), as `generate --deploy` generates it. Red
/// if the set renders the machine from the model as written.
#[test]
fn each_machine_of_a_deployed_set_is_generated_with_the_deployment_s_mutations() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let document = tmp.path().join("plain.scxml");
    fs::write(&document, plain("plain")).expect("write the document");
    let deploy = tmp.path().join("deploy.yaml");
    fs::write(&deploy, CAPACITY_DEPLOY).expect("write the deploy");

    let deployed = tmp.path().join("deployed");
    let run = orchestrate(&[document.as_path()], Some(deploy.as_path()), &deployed);
    succeeded(&run, "orchestrate --deploy");
    let machine = fs::read_to_string(deployed.join("plain_sm.rs")).expect("the machine");
    assert!(
        machine.contains(CAPACITY_64),
        "the deployed machine holds the queue its scheduler gives it:\n{machine}"
    );

    let alone = tmp.path().join("alone");
    let run = sce_codegen(&[
        "generate",
        utf8(&document),
        "--deploy",
        utf8(&deploy),
        "--language",
        "rust",
        "--output-dir",
        utf8(&alone),
    ]);
    succeeded(&run, "generate --deploy");
    let by_itself = fs::read_to_string(alone.join("plain_sm.rs")).expect("the machine");
    assert!(
        by_itself.contains(CAPACITY_64),
        "the control: `generate --deploy` gives the machine the same queue"
    );

    let written = tmp.path().join("written");
    let run = orchestrate(&[document.as_path()], None, &written);
    succeeded(&run, "orchestrate");
    let machine = fs::read_to_string(written.join("plain_sm.rs")).expect("the machine");
    assert!(
        !machine.contains("EVENT_QUEUE_CAPACITY"),
        "the control: a set with no deployment renders the document as written:\n{machine}"
    );
}

/// A statechart of a deployed set that the deployment places no machine on is
/// given what `generate --deploy` gives it, which refuses it: the set is
/// refused with the code `generate --deploy` refuses that document with,
/// placed on that document. Red if the set passes over the statechart, or
/// refuses it otherwise.
#[test]
fn a_statechart_the_deployment_places_no_machine_on_is_refused_as_generate_refuses_it() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let placed = tmp.path().join("plain.scxml");
    fs::write(&placed, plain("plain")).expect("write the placed document");
    let stray = tmp.path().join("stray.scxml");
    fs::write(&stray, plain("stray")).expect("write the stray document");
    let deploy = tmp.path().join("deploy.yaml");
    fs::write(&deploy, CAPACITY_DEPLOY).expect("write the deploy");

    let run = orchestrate(
        &[placed.as_path(), stray.as_path()],
        Some(deploy.as_path()),
        &tmp.path().join("set"),
    );
    assert!(
        !run.status.success(),
        "a set holding a statechart the deployment does not place was generated"
    );
    let in_set = record(&run);

    let run = sce_codegen(&[
        "generate",
        utf8(&stray),
        "--deploy",
        utf8(&deploy),
        "--language",
        "rust",
        "--output-dir",
        utf8(&tmp.path().join("alone")),
    ]);
    assert!(
        !run.status.success(),
        "the control: `generate --deploy` refuses the document"
    );
    let alone = record(&run);

    assert!(
        alone["code"].as_str().is_some_and(|code| !code.is_empty()),
        "{alone}"
    );
    assert_eq!(in_set["code"], alone["code"], "{in_set}\n{alone}");
    assert!(
        in_set["location"]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("stray.scxml")),
        "placed on the document the deployment does not place: {in_set}"
    );
}
