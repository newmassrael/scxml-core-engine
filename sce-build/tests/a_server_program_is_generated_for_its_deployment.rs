// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `orchestrate --deploy <deploy.yaml> --server <name>`: the server program a
// deployment declares, written with every module it names (docs/adr/0238, D1).
//
// Held here, by the real binary over the deployments of tests/server:
//   - the run writes the composition root, a module for each file beside it and
//     the schema of the configuration, and nothing the root does not name;
//   - what it says it read is spelled in plain components, however the
//     deployment spelled the way to a document, since a reader keys an answer
//     on the list;
//   - a machine whose values an operator's file holds (`config_file:`) is
//     generated with none of them, so one program serves many installations;
//   - a server that is proved the persons its instances act for is told how, its
//     configuration names their identity provider, and the run says that no
//     client the generator writes proves one;
//   - the client of such a server is refused by name for a backend whose client
//     core brings no proof of a person;
//   - a name the deployment does not declare, a set of documents beside the
//     server's own and a language no server is written in are refused, and so is
//     a machine that calls a function a server cannot be given, by the codes a
//     reader of the refusal keys on.
//
// What the program does is tests/server's, which compiles and runs each.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LEDGER: &str = "tests/server/deployments/ledger/deploy.yaml";
const JOURNAL: &str = "tests/server/deployments/journal/deploy.yaml";
const PROVISIONING: &str = "tests/server/deployments/provisioning/deploy.yaml";
const CLUB: &str = "tests/server/deployments/club/deploy.yaml";
const DARKROOM: &str = "tests/server/deployments/darkroom/deploy.yaml";
const WHOLE: &str = "tests/server/deployments/whole/deploy.yaml";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen <arguments>` from the checkout's root, where every path a
/// generated file names is relative to.
fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(arguments)
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen")
}

/// Generate the server `server` of `deploy` for `language` into `out`, with
/// `more` arguments.
fn orchestrate(deploy: &str, server: &str, language: &str, out: &Path, more: &[&str]) -> Output {
    let out = out.display().to_string();
    let mut arguments = vec![
        "orchestrate",
        "--deploy",
        deploy,
        "--server",
        server,
        "-l",
        language,
        "-o",
        &out,
    ];
    arguments.extend(more);
    run(&arguments)
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The first file under `directory`, in it or in a directory of it, whose name ends in `suffix`.
fn written_under(directory: &Path, suffix: &str) -> Option<PathBuf> {
    std::fs::read_dir(directory)
        .expect("a directory of generated files")
        .map(|entry| entry.expect("an entry").path())
        .find_map(|path| {
            if path.is_dir() {
                written_under(&path, suffix)
            } else {
                path.to_string_lossy().ends_with(suffix).then_some(path)
            }
        })
}

/// The names of the files in `directory`.
fn files(directory: &Path) -> BTreeSet<String> {
    std::fs::read_dir(directory)
        .expect("the output directory")
        .map(|entry| {
            entry
                .expect("an entry of it")
                .file_name()
                .into_string()
                .expect("a name of ASCII")
        })
        .collect()
}

/// Red if the root leaves out a file of the set, or names one that was not
/// written: either is a program that does not compile.
#[test]
fn the_root_names_every_module_the_run_wrote() {
    let out = tempfile::tempdir().expect("an output directory");
    let ran = orchestrate(LEDGER, "ledger", "rust", out.path(), &[]);
    assert!(ran.status.success(), "{}", stderr(&ran));

    let root = std::fs::read_to_string(out.path().join("main.rs")).expect("the root");
    let named: BTreeSet<String> = root
        .lines()
        .filter_map(|line| line.strip_prefix("pub mod ")?.strip_suffix(';'))
        .map(|module| format!("{module}.rs"))
        .collect();
    let written = files(out.path());
    let modules: BTreeSet<String> = written
        .iter()
        .filter(|file| file.ends_with(".rs") && *file != "main.rs")
        .cloned()
        .collect();
    assert_eq!(named, modules, "{root}");
    assert!(
        named.contains("ledger_sm.rs") && named.contains("ledger_mesh_peers.rs"),
        "{named:?}"
    );
    assert!(
        !named.contains("client_sm.rs"),
        "the machine of another device is no part of the server: {named:?}"
    );
    assert!(written.contains("ledger.config.schema.json"), "{written:?}");
}

/// The endpoint for provisioning of an installation the build does not know: its
/// address, the issuer of its persons and the attributes that name them stand in
/// a file the program reads at its start (docs/adr/0109, D12), so one program is
/// installed by many. Red if `config_file:` asks the build for a value, or if a
/// value of an installation is written into the program.
#[test]
fn a_provisioning_endpoint_takes_its_issuer_from_the_operators_file() {
    let authored = std::fs::read_to_string(repo_root().join(PROVISIONING)).expect("the deployment");
    let (before, values) = authored
        .split_once("        config:\n")
        .expect("the deployment gives the values itself");
    let (_, after) = values
        .split_once("        bindings:\n")
        .expect("its bindings stand after them");
    let scratch = tempfile::tempdir().expect("a directory for the deployment");
    let deploy = scratch.path().join("deploy.yaml");
    std::fs::write(
        &deploy,
        format!("{before}        config_file: scim.json\n        bindings:\n{after}"),
    )
    .expect("the deployment written");
    let out = scratch.path().join("server");
    let ran = orchestrate(
        &deploy.display().to_string(),
        "provisioning",
        "rust",
        &out,
        &[],
    );
    assert!(ran.status.success(), "{}", stderr(&ran));

    let root = std::fs::read_to_string(out.join("main.rs")).expect("the root");
    assert!(
        root.contains("site.deployment_file(") && root.contains("\"scim.json\""),
        "{root}"
    );
    let written = files(&out);
    assert!(
        !written.contains("provider.config.json"),
        "the build writes no value it was not given: {written:?}"
    );
    // What the endpoint keeps is of these values, so the store holds the program to them
    // (docs/adr/0116, the amendment of 2026-12-27), and its configuration has a place to say a
    // change of one.
    let schema = std::fs::read_to_string(out.join("provisioning.config.schema.json"))
        .expect("the schema of its configuration");
    let schema: serde_json::Value = serde_json::from_str(&schema).expect("JSON");
    let changed = &schema["properties"]["settled"]["properties"];
    for (name, value) in [
        ("identity.issuer", "issuer"),
        ("scim.subject", "subject"),
        ("scim.group_key", "group_key"),
    ] {
        let settled = format!(
            "SettledValue {{\n            name: \"{name}\",\n            \
             machine: \"provider\",\n            value: \"{value}\",\n        }}"
        );
        assert!(root.contains(&settled), "{settled}: {root}");
        assert_eq!(
            changed[name]["required"][0], "replaces",
            "{name}: {changed}"
        );
    }
    assert_eq!(
        changed.as_object().map(serde_json::Map::len),
        Some(3),
        "{changed}"
    );
    for file in &written {
        let text = std::fs::read_to_string(out.join(file)).expect("a file of text");
        assert!(
            !text.contains("https://login.example/tenant"),
            "{file} holds the issuer of an installation"
        );
    }
}

/// docs/adr/0116, the amendment of 2026-12-27: a machine that reads the person an instance acts
/// for is served, its root says how the persons are proved, and the schema of its configuration asks
/// for the provider whole. Red if the root or the schema says nothing of them, or if an operator who
/// requires a proof is not told which clients bring one.
#[test]
fn a_server_proved_its_persons_asks_its_operator_for_their_provider() {
    let out = tempfile::tempdir().expect("an output directory");
    let ran = orchestrate(CLUB, "club", "rust", out.path(), &[]);
    assert!(ran.status.success(), "{}", stderr(&ran));
    assert!(
        stderr(&ran).contains("a page brings one where its node's settings say"),
        "{}",
        stderr(&ran)
    );

    let root = std::fs::read_to_string(out.path().join("main.rs")).expect("the root");
    assert!(
        root.contains("PersonProof::Required") && root.contains("machine: \"guest\""),
        "{root}"
    );
    let schema = std::fs::read_to_string(out.path().join("club.config.schema.json"))
        .expect("the schema of its configuration");
    let schema: serde_json::Value = serde_json::from_str(&schema).expect("JSON");
    assert!(
        schema["required"]
            .as_array()
            .is_some_and(|required| required.contains(&"identity".into())),
        "{schema:#}"
    );
    // docs/adr/0117, point 10 of the amendment of 2026-12-27: its operator may state less of the
    // members than the deployment, and no more.
    assert!(
        root.contains(
            "OpenMembers {\n            machine: \"guest\",\n            lease_ms: 600000,\n            \
             provisional_ms: 600000,\n            max_instances: 8,\n        }"
        ),
        "{root}"
    );
    let members = &schema["properties"]["members"]["properties"]["guest"]["properties"];
    for (member, least, most) in [("lease_ms", 600_000, 600_000), ("max_instances", 1, 8)] {
        assert_eq!(
            (&members[member]["minimum"], &members[member]["maximum"]),
            (&least.into(), &most.into()),
            "{member}: {members}"
        );
    }
    let asked = &schema["properties"]["identity"]["required"];
    assert_eq!(asked.as_array().map(Vec::len), Some(7), "{asked}");
    // The store holds the server to that provider and to the claim it reads the person from.
    let changed = &schema["properties"]["settled"]["properties"];
    assert_eq!(
        changed
            .as_object()
            .map(|names| names.keys().map(String::as_str).collect::<Vec<_>>()),
        Some(vec!["identity.issuer", "identity.subject"]),
        "{changed}"
    );
}

/// docs/adr/0117, point 11 of the amendment of 2026-12-27: the open machine of a server that takes
/// an instance only with a proof of a person is refused for a backend whose client brings none, by
/// a code of its own that names the machine. Red if it is generated, if its author is told of the
/// durable receipt first and of the proof after it, or if a machine that may join for nobody is
/// refused for the proof. The Rust instance is generated, and its peer table says whether it may act
/// for nobody: red if the table leaves the word out, whose client would join for nobody.
#[test]
fn a_client_that_has_to_prove_a_person_is_refused_where_its_core_cannot() {
    let scratch = tempfile::tempdir().expect("a directory for the deployments");
    let documents = scratch.path().join("documents");
    std::fs::create_dir(&documents).expect("the documents' directory");
    for entry in
        std::fs::read_dir(repo_root().join("tests/server/documents")).expect("the documents")
    {
        let entry = entry.expect("a document");
        if entry.path().is_file() {
            let copy = documents.join(entry.file_name());
            std::fs::copy(entry.path(), copy).expect("a document copied");
        }
    }
    // The suite's client takes what it is sent and sends nothing, so it is written no peer table:
    // the guest of this test comes in.
    let guest = documents.join("client.scxml");
    let takes = std::fs::read_to_string(&guest).expect("the client's document");
    let opening = r#"  <state id="taking">
"#;
    assert!(takes.contains(opening), "{takes}");
    let comes_in = r##"  <sce:import kind="event-schema" src="club_enter.scxml" as="Enter"/>
  <state id="taking">
    <onentry>
      <send target="#club" event="club.enter"><param name="key" expr="'front'"/></send>
    </onentry>
"##;
    std::fs::write(&guest, takes.replace(opening, comes_in)).expect("the guest's document written");
    let authored = std::fs::read_to_string(repo_root().join(CLUB)).expect("the deployment");
    let code_of = |proof: &str, language: &str| {
        let directory = scratch.path().join("deployments").join(proof);
        std::fs::create_dir_all(&directory).expect("the deployment's directory");
        let deploy = directory.join("deploy.yaml");
        let stated = authored.replace("proof: required", &format!("proof: {proof}"));
        std::fs::write(&deploy, stated).expect("the deployment written");
        let ran = run(&[
            "--error-format",
            "json",
            "generate",
            &documents.join("client.scxml").display().to_string(),
            "--language",
            language,
            "--output-dir",
            &directory.join(language).display().to_string(),
            "--deploy",
            &deploy.display().to_string(),
        ]);
        let said = stderr(&ran);
        (!ran.status.success()).then(|| {
            let record = said
                .lines()
                .find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .unwrap_or_else(|| panic!("{language} refused in no record: {said}"));
            assert_eq!(record["actual"], "guest", "{record}");
            record["code"].as_str().expect("a code").to_string()
        })
    };
    let (proof, durable) = (
        "mesh/codegen-person-proof-unsupported",
        "mesh/codegen-durable-receipt-unsupported",
    );
    assert_eq!(code_of("required", "rust"), None);
    assert_eq!(code_of("accepted", "rust"), None);
    // The instance's own table tells its client the deployment's word.
    for (proof, word) in [("required", "Required"), ("accepted", "Accepted")] {
        let written = scratch.path().join("deployments").join(proof).join("rust");
        let table = written_under(&written, "_mesh_peers.rs")
            .unwrap_or_else(|| panic!("no peer table under {}", written.display()));
        let table = std::fs::read_to_string(table).expect("the peer table");
        let line = format!("person: Some(sce_rust_mesh::peers::PersonProof::{word}),");
        assert!(table.contains(&line), "missing `{line}`:\n{table}");
    }
    assert_eq!(code_of("required", "cpp").as_deref(), Some(proof));
    assert_eq!(code_of("required", "kotlin").as_deref(), Some(durable));
    assert_eq!(code_of("accepted", "cpp").as_deref(), Some(durable));
}

/// docs/adr/0150, D2: a deployment says how many bytes the blobs of one session may have where a
/// machine makes one, by a put or by an exchange that keeps its answer as one, and nowhere else. Red
/// if a server is written whose host is told no number, or if one is asked for by a machine whose
/// every exchange says that its answer is none.
#[test]
fn a_server_is_told_what_its_sessions_may_keep_where_one_makes_a_blob() {
    let scratch = tempfile::tempdir().expect("a directory for the deployments");
    let root_of = |deploy: &str, server: &str| {
        let out = scratch.path().join(server);
        let ran = orchestrate(deploy, server, "rust", &out, &[]);
        assert!(ran.status.success(), "{}", stderr(&ran));
        std::fs::read_to_string(out.join("main.rs")).expect("the root")
    };
    let root = root_of(DARKROOM, "darkroom");
    assert!(root.contains("blob_bytes: Some(4194304),"), "{root}");
    let root = root_of(WHOLE, "whole");
    assert!(root.contains("blob_bytes: None,"), "{root}");

    let documents = repo_root().join("tests/server/documents");
    let authored = std::fs::read_to_string(repo_root().join(DARKROOM)).expect("the deployment");
    let stated = "        blob_bytes: 4194304\n";
    assert!(authored.contains(stated), "{authored}");
    let authored = authored.replace(stated, "");
    let document = std::fs::read_to_string(documents.join("darkroom.scxml")).expect("the document");
    // The act that puts one gone, the exchange whose answer is a blob asks for the number.
    let sorted = "    <transition cond=\"act === 'keep'\" target=\"keeping\"/>\n";
    let at = |state: &str| {
        let opening = format!("  <state id=\"{state}\">\n");
        document.find(&opening).expect("a state of the darkroom")
    };
    let (keeping, printing) = (at("keeping"), at("printing"));
    let without_put = format!("{}{}", &document[..keeping], &document[printing..]);
    assert!(without_put.contains(sorted), "{without_put}");
    let without_put = without_put.replace(sorted, "");
    for (name, document, says) in [
        ("put", document, "sce-host-blob-put"),
        ("no_put", without_put, "sce-host-http-exchange"),
    ] {
        let directory = scratch.path().join(name);
        std::fs::create_dir(&directory).expect("a directory");
        for entry in std::fs::read_dir(&documents).expect("the documents") {
            let entry = entry.expect("a document");
            if entry.path().is_file() {
                std::fs::copy(entry.path(), directory.join(entry.file_name())).expect("a copy");
            }
        }
        std::fs::write(directory.join("darkroom.scxml"), document).expect("the document written");
        let deploy = directory.join("deploy.yaml");
        std::fs::write(&deploy, authored.replace("../../documents/", "")).expect("the deployment");
        let out = directory.join("server");
        let ran = orchestrate(&deploy.display().to_string(), "darkroom", "rust", &out, &[]);
        let said = stderr(&ran);
        assert!(!ran.status.success(), "{name}: a server told no number");
        assert!(
            said.contains("blob_bytes") && said.contains(says),
            "{name}: {said}"
        );
    }
}

/// The deployment names its documents as `../../documents/<name>.scxml`. Red if
/// the list repeats that spelling: one file would have as many names in it as
/// there are directories that lead to it.
#[test]
fn what_a_run_read_is_listed_in_plain_components() {
    let out = tempfile::tempdir().expect("an output directory");
    let list = out.path().join("reads");
    let ran = orchestrate(
        LEDGER,
        "ledger",
        "rust",
        &out.path().join("server"),
        &["--reads", &list.display().to_string()],
    );
    assert!(ran.status.success(), "{}", stderr(&ran));

    let listed = std::fs::read_to_string(&list).expect("the list of what was read");
    let document = repo_root().join("tests/server/documents/ledger.scxml");
    assert!(
        listed
            .lines()
            .any(|line| Path::new(line) == document.as_path()),
        "{} is not in the list:\n{listed}",
        document.display()
    );
    let folded: Vec<&str> = listed
        .lines()
        .filter(|line| line.split('/').any(|part| part == ".."))
        .collect();
    assert!(folded.is_empty(), "{folded:?}");
}

#[test]
fn a_server_the_deployment_does_not_declare_is_refused_by_the_names_it_does() {
    let out = tempfile::tempdir().expect("an output directory");
    let ran = orchestrate(JOURNAL, "ledger", "rust", out.path(), &[]);
    assert!(
        !ran.status.success(),
        "a server nobody declared was written"
    );
    let said = stderr(&ran);
    assert!(
        said.contains("journaled, view"),
        "the refusal does not say which servers there are: {said}"
    );
    assert!(files(out.path()).is_empty(), "{:?}", files(out.path()));
}

/// The server's documents are those of its machines, so a run is given no
/// others.
#[test]
fn a_server_is_not_generated_beside_documents_of_the_command() {
    let out = tempfile::tempdir().expect("an output directory");
    let ran = orchestrate(
        LEDGER,
        "ledger",
        "rust",
        out.path(),
        &["--scxml", "tests/server/documents/client.scxml"],
    );
    assert!(!ran.status.success(), "a document beside the server's");
    assert!(stderr(&ran).contains("--server"), "{}", stderr(&ran));
}

/// Only Rust has the host core a server is written over.
#[test]
fn a_server_in_another_language_is_refused_by_its_code() {
    let out = tempfile::tempdir().expect("an output directory");
    let ran = orchestrate(
        LEDGER,
        "ledger",
        "kotlin",
        out.path(),
        &["--error-format=json"],
    );
    assert!(!ran.status.success(), "a server in Kotlin was written");
    let said = stderr(&ran);
    assert!(
        said.contains("mesh/codegen-server-unsupported"),
        "the refusal is not by the server's code: {said}"
    );
}

/// The document of a machine that calls a function of its host outside a seam,
/// which a server has no way to be given. Red if it is generated: the program
/// would not compile, or would answer for a call it never makes.
#[test]
fn a_machine_that_calls_a_function_of_its_host_is_refused_by_its_code() {
    let given = tempfile::tempdir().expect("a deployment's directory");
    let write = |name: &str, text: &str| {
        std::fs::write(given.path().join(name), text).expect("a file of the deployment");
    };
    write(
        "caller.scxml",
        r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="caller">
  <state id="open">
    <transition event="note">
      <sce:action name="ring" effect="notice"/>
    </transition>
  </state>
</scxml>
"##,
    );
    write(
        "asker.scxml",
        r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" initial="open" datamodel="null" name="asker">
  <state id="open"/>
</scxml>
"##,
    );
    write(
        "deploy.yaml",
        r##"version: "1.0"
topology:
  cloud:
    machines:
      caller:
        source: caller.scxml
        sessions: { key_from: client, idle_ms: 60000 }
        bindings:
          "#asker": { transport: https, listen: "127.0.0.1:9441", authenticator: install }
    servers:
      desk:
        machines: [caller]
        lease: { ttl_ms: 15000, renew_every_ms: 5000 }
        store: clear
        stop_within_ms: 20000
  phone:
    machines:
      asker:
        source: asker.scxml
        bindings:
          "#caller": { transport: https, url: "https://desk.example", authenticator: install }
"##,
    );
    let out = tempfile::tempdir().expect("an output directory");
    let deploy = given.path().join("deploy.yaml").display().to_string();
    let ran = orchestrate(
        &deploy,
        "desk",
        "rust",
        out.path(),
        &["--error-format=json"],
    );
    assert!(!ran.status.success(), "the machine was served");
    let said = stderr(&ran);
    assert!(
        said.contains("mesh/codegen-server-unsupported")
            && said.contains("calls a function of its host"),
        "the refusal is not by the server's code: {said}"
    );
}
