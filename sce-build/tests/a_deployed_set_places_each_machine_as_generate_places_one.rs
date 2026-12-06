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
//   - a statechart the caller names that the deployment places no machine on
//     is refused by the set as `generate --deploy` refuses it, on that
//     document;
//   - a statechart the set only reaches through `--with-imports` that the
//     deployment places no machine on is generated as a member of the set,
//     with no transport and no refusal;
//   - the document of another machine of the deployment, which a machine's
//     transport reads (the journal it follows), is read as the run reads its
//     own: by its path, so its imports resolve from its own directory,
//     through the run's include directories, and as the set compiled it when
//     the set holds it;
//   - each output of a deployed set is headed by its own document and the
//     documents its compile read: the follower's files name the journal's
//     document, and the schema both machines import names its own alone;
//   - `generate --deploy` heads a machine and its transport as
//     `orchestrate --deploy` heads them, by the documents of the other
//     machines it read.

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
/// digest: a machine of a deployed set is headed by the documents of the other
/// machines its compile read beside its own (ADR 0094 section 4), and one
/// document's run by that document, and that header is all the two runs are
/// asked to differ in.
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
    // Neither machine has a peer, so each table imports only what it names: a
    // host crate that includes it builds without an unused import.
    for table in [&writer, &follower] {
        let imports: Vec<&str> = table.lines().filter(|l| l.starts_with("use ")).collect();
        assert_eq!(
            imports,
            ["use sce_rust_mesh::peers::Machine;"],
            "a table with no peer imports only `Machine`:\n{table}"
        );
    }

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

/// The `// source: ` lines of the file `file` of the tree `dir`: the documents
/// it is headed by.
fn sources(dir: &Path, file: &str) -> Vec<String> {
    let text = fs::read_to_string(dir.join(file))
        .unwrap_or_else(|e| panic!("{file} was not written: {e}"));
    text.lines()
        .filter_map(|line| line.strip_prefix("// source: "))
        .map(str::to_string)
        .collect()
}

/// ADR 0094 section 4, amended 2026-12-06: each output of a deployed set is
/// headed by its own document and the documents its compile read. The machine
/// that follows the journal reads the document of the machine that keeps it, so
/// its machine and its peer table name that document beside their own; the
/// event schema both machines import reads no other member, and names its own
/// document alone, as `generate --with-imports` names it. Red if every file of
/// the set is headed by every document of it, or if the follower's read of the
/// journal's document goes unrecorded.
#[test]
fn each_output_of_a_deployed_set_names_what_its_compile_read() {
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
    let set = tmp.path().join("set");
    let run = sce_codegen(&[
        "orchestrate",
        "--scxml",
        utf8(&src.join("settings.scxml")),
        "--scxml",
        utf8(&src.join("company.scxml")),
        "--with-imports",
        "--deploy",
        utf8(&deploy),
        "--language",
        "rust",
        "--output-dir",
        utf8(&set),
    ]);
    succeeded(&run, "orchestrate --deploy --with-imports");

    for file in ["company_sm.rs", "company_mesh_peers.rs"] {
        let named = sources(&set, file);
        for document in ["company.scxml", "settings.scxml"] {
            assert!(
                named.iter().any(|source| source == document),
                "{file} is headed by {document}: {named:?}"
            );
        }
    }
    assert_eq!(
        sources(&set, "room_booked.rs"),
        ["room_booked.scxml"],
        "the schema both machines import names its own document alone"
    );
}

/// The provenance lines of the file `file` of the tree `dir`: each
/// `// source: ` line and the `// source-hash: ` line, as written.
fn provenance(dir: &Path, file: &str) -> Vec<String> {
    let text = fs::read_to_string(dir.join(file))
        .unwrap_or_else(|e| panic!("{} was not written: {e}", dir.join(file).display()));
    text.lines()
        .filter(|line| line.starts_with("// source: ") || line.starts_with("// source-hash: "))
        .map(str::to_string)
        .collect()
}

/// ADR 0094 section 4: one machine under one deployment carries one header
/// whichever producer writes it. `generate --deploy` records the documents of
/// the other machines its deployment's mutations and its transport read, as
/// `orchestrate --deploy` does for each machine of its set, and heads the
/// machine and its peer table by them: the follower names the journal's
/// document, and each file's `source:` lines and `source-hash` are the set's.
/// Red if `generate --deploy` heads its files by its own document alone.
#[test]
fn a_deployed_machine_is_headed_alike_by_generate_and_orchestrate() {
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
    let set = tmp.path().join("set");
    let run = sce_codegen(&[
        "orchestrate",
        "--scxml",
        utf8(&src.join("settings.scxml")),
        "--scxml",
        utf8(&src.join("company.scxml")),
        "--deploy",
        utf8(&deploy),
        "--language",
        "rust",
        "--output-dir",
        utf8(&set),
    ]);
    succeeded(&run, "orchestrate --deploy");

    for machine in ["settings", "company"] {
        let alone = tmp.path().join(format!("alone_{machine}"));
        let run = sce_codegen(&[
            "generate",
            utf8(&src.join(format!("{machine}.scxml"))),
            "--deploy",
            utf8(&deploy),
            "--language",
            "rust",
            "--output-dir",
            utf8(&alone),
        ]);
        succeeded(&run, &format!("generate --deploy {machine}"));
        for file in [
            format!("{machine}_sm.rs"),
            format!("{machine}_mesh_peers.rs"),
        ] {
            let by_generate = provenance(&alone, &file);
            assert!(
                by_generate
                    .iter()
                    .any(|line| line.starts_with("// source-hash: ")),
                "{file} carries a source-hash: {by_generate:?}"
            );
            assert_eq!(
                provenance(&set, &file),
                by_generate,
                "{file}: the set and the machine's own run head it apart"
            );
        }
    }
    assert!(
        provenance(&tmp.path().join("alone_company"), "company_sm.rs")
            .iter()
            .any(|line| line == "// source: settings.scxml"),
        "the follower's own run names the document of the journal it follows"
    );
}

/// The enum of the group a setting is kept for, which the document of the
/// machine that keeps the journal imports from beside it.
const SETTING_GROUP: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="setting_group" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="company" value="0"/>
      <sce:variant name="personal" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// The document of `settings`, the machine that keeps the journal: it imports
/// [`BOOKED`] and [`SETTING_GROUP`] from its own directory, holds a value of
/// the enum, and its `book` transition holds `body`.
fn settings_statechart(body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="settings">
  <sce:import kind="event-schema" src="room_booked.scxml" as="RoomBooked"/>
  <sce:import kind="enum" src="setting_group.scxml" as="Group"/>
  <datamodel>
    <data id="booked" sce:type="uint32" expr="0"/>
    <data id="group" sce:type="enum:Group" expr="Group.company"/>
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

/// [`JOURNAL_DEPLOY`] with each machine's document in the folder `machines`
/// beside the deploy file, so a document's own directory is not the deploy
/// file's.
const JOURNAL_DEPLOY_OF_MACHINES: &str = r#"version: "1.0"
topology:
  cloud:
    machines:
      settings:
        source: machines/settings.scxml
        sessions: { key_from: client, idle_ms: 1000 }
        journal: true
      company:
        source: machines/company.scxml
        sessions: { key_from: none, idle_ms: 1000 }
        follows: [settings]
"#;

/// A fact said into the journal, of every field of [`BOOKED`], written as a
/// fragment an `<xi:include>` splices in.
const SAYS_FRAGMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<fragment><send xmlns="http://www.w3.org/2005/07/scxml" type="sce:journal" event="room.booked"><param name="room" expr="'east'"/><param name="at" expr="1700000000000"/></send></fragment>
"#;

/// The `book` body that says [`SAYS_FRAGMENT`] by including it by name.
const INCLUDES_SAYS: &str =
    r#"      <xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="says.xml"/>"#;

/// The source folder of a deployment of `settings` and `company` written
/// under `root`: `src/deploy.yaml` ([`JOURNAL_DEPLOY_OF_MACHINES`]) and, in
/// `src/machines`, `settings` saying `settings_body` in its `book`
/// transition, `company` following its journal, and the documents they import.
fn write_machines(root: &Path, settings_body: &str) -> PathBuf {
    let src = root.join("src");
    let machines = src.join("machines");
    fs::create_dir_all(&machines).expect("create the machines directory");
    let settings_doc = settings_statechart(settings_body);
    let company_doc = statechart("company", "");
    for (file, text) in [
        ("room_booked.scxml", BOOKED),
        ("setting_group.scxml", SETTING_GROUP),
        ("settings.scxml", settings_doc.as_str()),
        ("company.scxml", company_doc.as_str()),
    ] {
        fs::write(machines.join(file), text).expect("write a document");
    }
    fs::write(src.join("deploy.yaml"), JOURNAL_DEPLOY_OF_MACHINES).expect("write the deploy");
    src
}

/// `generate --deploy` of `company` from `src`, the source folder
/// [`write_machines`] wrote, into `out`, then `extra`.
fn generate_company(src: &Path, out: &Path, extra: &[&str]) -> Output {
    let company = src.join("machines/company.scxml");
    let deploy = src.join("deploy.yaml");
    let mut args = vec![
        "generate",
        utf8(&company),
        "--deploy",
        utf8(&deploy),
        "--input-root",
        utf8(src),
        "--language",
        "rust",
        "--output-dir",
        utf8(out),
    ];
    args.extend_from_slice(extra);
    sce_codegen(&args)
}

/// `orchestrate --deploy --with-imports` of `settings` and `company` from
/// `src`, the source folder [`write_machines`] wrote, into `out`, then
/// `extra`.
fn orchestrate_machines(src: &Path, out: &Path, extra: &[&str]) -> Output {
    let settings = src.join("machines/settings.scxml");
    let company = src.join("machines/company.scxml");
    let deploy = src.join("deploy.yaml");
    let mut args = vec![
        "orchestrate",
        "--scxml",
        utf8(&settings),
        "--scxml",
        utf8(&company),
        "--with-imports",
        "--deploy",
        utf8(&deploy),
        "--input-root",
        utf8(src),
        "--language",
        "rust",
        "--output-dir",
        utf8(out),
    ];
    args.extend_from_slice(extra);
    sce_codegen(&args)
}

/// What the follower's peer table says of the journal it follows
/// (docs/adr/0114, D4).
const FOLLOWS_SETTINGS: [&str; 3] = [
    "follows: sce_rust_mesh::peers::Follows {",
    "journals: &[\"settings\"],",
    "event: \"room.booked\",",
];

/// The follower's peer table `out` holds, said to name the journal it follows.
fn follower_follows_settings(out: &Path) -> String {
    let follower = fs::read_to_string(out.join("company_mesh_peers.rs")).expect("the follower");
    for expected in FOLLOWS_SETTINGS {
        assert!(
            follower.contains(expected),
            "missing `{expected}`:\n{follower}"
        );
    }
    follower
}

/// docs/adr/0114, D4: `generate --deploy` of a follower reads the document of
/// the machine it follows as it reads its own, by its path, so the enum that
/// document imports from its own directory, and holds a value of, resolves,
/// and the follower's peer table names the journal and the entries it follows.
/// Red if the followed document is parsed with no place on disk, which refuses
/// it (`mesh/topology-receiver-source-parse`, "Group is not declared by this
/// document").
#[test]
fn a_follower_is_generated_when_the_document_it_follows_imports_an_enum_it_uses() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = write_machines(tmp.path(), SAYS);
    let out = tmp.path().join("alone");
    let run = generate_company(&src, &out, &[]);
    succeeded(&run, "generate --deploy company");
    follower_follows_settings(&out);
}

/// The same deployment through `orchestrate --deploy --with-imports`: the set
/// reads the followed machine's document as it compiled it, and writes both
/// machines' transports, the follower's in the bytes `generate --deploy`
/// writes for it alone. Red if the transport of a machine of the set parses
/// the document of another with no place on disk.
#[test]
fn a_deployed_set_whose_followed_document_imports_an_enum_writes_both_transports() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = write_machines(tmp.path(), SAYS);
    let set = tmp.path().join("set");
    let run = orchestrate_machines(&src, &set, &[]);
    succeeded(&run, "orchestrate --deploy --with-imports");
    let written = artifacts(&run, &set);
    for file in ["settings_mesh_peers.rs", "company_mesh_peers.rs"] {
        assert!(
            written.iter().any(|w| w == file) && set.join(file).is_file(),
            "{file} was not written: {written:?}"
        );
    }
    let in_set = follower_follows_settings(&set);

    let alone = tmp.path().join("alone");
    succeeded(
        &generate_company(&src, &alone, &[]),
        "generate --deploy company",
    );
    let by_itself =
        fs::read_to_string(alone.join("company_mesh_peers.rs")).expect("the document's peer table");
    assert_eq!(
        without_provenance_header(&in_set),
        without_provenance_header(&by_itself),
        "the set wrote another transport than `generate --deploy` writes"
    );
}

/// A followed document whose fact is a fragment found only in a directory the
/// run names (`--include-dir`) is read through the run's include directories:
/// `generate --deploy` of the follower writes its peer table, and without the
/// directory the followed document is refused as one that cannot be parsed.
/// Red if a peer's document is read without the run's include directories.
#[test]
fn a_followed_document_is_read_through_the_run_s_include_directories() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = write_machines(tmp.path(), INCLUDES_SAYS);
    let fragments = tmp.path().join("fragments");
    fs::create_dir_all(&fragments).expect("create the fragments directory");
    fs::write(fragments.join("says.xml"), SAYS_FRAGMENT).expect("write the fragment");

    let out = tmp.path().join("included");
    let run = generate_company(&src, &out, &["--include-dir", utf8(&fragments)]);
    succeeded(&run, "generate --deploy --include-dir company");
    follower_follows_settings(&out);

    // The control: without the directory the fragment is found nowhere.
    let run = generate_company(&src, &tmp.path().join("bare"), &[]);
    assert!(
        !run.status.success(),
        "the followed document was read without its fragment"
    );
    let refusal = record(&run);
    assert_eq!(
        refusal["code"], "mesh/topology-receiver-source-parse",
        "{refusal}"
    );
}

/// A deployed set reads each of its statecharts through its include
/// directories (`orchestrate --include-dir`), as `generate` reads its one
/// document: the statechart whose fact is a fragment found only there is
/// compiled, and the follower's transport names the journal it follows. Red
/// if the set parses a statechart without its include directories.
#[test]
fn a_deployed_set_reads_its_statecharts_through_its_include_directories() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = write_machines(tmp.path(), INCLUDES_SAYS);
    let fragments = tmp.path().join("fragments");
    fs::create_dir_all(&fragments).expect("create the fragments directory");
    fs::write(fragments.join("says.xml"), SAYS_FRAGMENT).expect("write the fragment");

    let set = tmp.path().join("set");
    let run = orchestrate_machines(&src, &set, &["--include-dir", utf8(&fragments)]);
    succeeded(&run, "orchestrate --deploy --with-imports --include-dir");
    follower_follows_settings(&set);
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

/// The documents of the test profile's runtime fixtures (docs/SCE_TEST_PROFILE.md).
fn runtime_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/runtime")
        .join(name)
}

/// A test configuration whose main test component is `idler`: the document
/// through which a set reaches a statechart it does not name, since a test
/// configuration imports the components it runs (docs/SCE_TEST_PROFILE.md
/// section 11.6).
const IDLING_CONFIGURATION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-configuration" name="idling_configuration">
  <sce:import kind="test-component" src="idler.scxml" as="Idler"/>
  <sce:import kind="test-port-type" src="exchange_port.scxml" as="ExchangePort"/>
  <sce:mtc type="Idler"/>
  <sce:system-port id="sut" type="ExchangePort"/>
  <sce:map component="mtc" port="peer" system-port="sut"/>
</scxml>
"#;

/// A statechart a deployed set only reaches through `--with-imports` is a
/// member of the set, not a machine its caller asserts the deployment places:
/// the set generates it as written, with no transport and no refusal, while
/// the machine the deployment places beside it is still placed. Named by the
/// caller, the same statechart is refused. Red if a reached statechart is
/// held to be a machine of the deployment, or a named one is not.
///
/// The statechart is a test component its test configuration imports: the
/// one statechart an import reaches. A child a statechart of the set starts
/// by its file is refused by `--with-imports` on a set whatever the
/// deployment (`generate --with-imports` generates it into its parent's
/// package).
#[test]
fn a_statechart_the_set_only_reaches_is_generated_with_no_transport() {
    let tmp = tempfile::tempdir().expect("temp dir");
    for name in [
        "idler.scxml",
        "exchange_port.scxml",
        "job_request.scxml",
        "job_reply.scxml",
    ] {
        fs::copy(runtime_fixture(name), tmp.path().join(name))
            .unwrap_or_else(|e| panic!("copy {name}: {e}"));
    }
    let configuration = tmp.path().join("idling_configuration.scxml");
    fs::write(&configuration, IDLING_CONFIGURATION).expect("write the configuration");
    let placed = tmp.path().join("plain.scxml");
    fs::write(&placed, plain("plain")).expect("write the placed document");
    let deploy = tmp.path().join("deploy.yaml");
    fs::write(&deploy, CAPACITY_DEPLOY).expect("write the deploy");

    let set = tmp.path().join("set");
    let run = sce_codegen(&[
        "orchestrate",
        "--document",
        utf8(&placed),
        "--document",
        utf8(&configuration),
        "--with-imports",
        "--deploy",
        utf8(&deploy),
        "--language",
        "rust",
        "--output-dir",
        utf8(&set),
    ]);
    succeeded(
        &run,
        "orchestrate --deploy --with-imports over a reached statechart",
    );
    let written = artifacts(&run, &set);
    assert!(
        written.iter().any(|file| file == "idler_sm.rs") && set.join("idler_sm.rs").is_file(),
        "the reached statechart was not generated: {written:?}"
    );
    for transport in ["idler_mesh_peers.rs", "idler.config.json"] {
        assert!(
            !written.iter().any(|file| file == transport) && !set.join(transport).exists(),
            "a member the deployment does not place was given a transport: {written:?}"
        );
    }
    let machine = fs::read_to_string(set.join("plain_sm.rs")).expect("the placed machine");
    assert!(
        machine.contains(CAPACITY_64),
        "the machine the deployment places beside it is still placed:\n{machine}"
    );

    // The control: named by the caller, the same statechart is a machine the
    // deployment does not place, and the set is refused on it.
    let idler = tmp.path().join("idler.scxml");
    let run = orchestrate(
        &[placed.as_path(), idler.as_path()],
        Some(deploy.as_path()),
        &tmp.path().join("named"),
    );
    assert!(
        !run.status.success(),
        "a named statechart the deployment does not place was generated"
    );
    assert!(
        record(&run)["location"]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("idler.scxml")),
        "refused on the named statechart: {}",
        stderr(&run)
    );
}
