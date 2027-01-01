// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A revocation (docs/adr/0238, step 8; docs/adr/0116, D6): `<send type="sce:revocation">` says that
// a person, an issuer and a subject, stands no more, and the write that keeps the run ends whoever
// acts for them. The judge holds the send to the record of the library's
// `sce:std/auth/person_revoked.scxml`, given whole and with nothing a message has; the Rust machine
// hands it to the processor its host serves, which no document declares and no host can; every other
// lane refuses it by name, and a build with a deployment refuses it of a machine that is no keyed
// pool, as `mesh/codegen-journal-mismatch`.
// backends/rust/tests/tests/a_revocation_reaches_the_processor_its_host_serves.rs runs the machine.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::standard_host::HostLane;
use sce_build::generator::Language;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A record of the event `person.left` with `fields`, which names no person.
fn left(fields: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="person_left" sce:event-name="person.left">
  <datamodel>
    {fields}
  </datamodel>
</scxml>
"#
    )
}

/// The two fields that name a person, and nothing else.
const ISSUER_AND_SUBJECT: &str = r#"<data id="issuer" sce:type="string[64]" sce:direction="in"/>
    <data id="subject" sce:type="string[64]" sce:direction="in"/>"#;

/// The issuer a revocation gives.
const ISSUER: &str = r#"<param name="issuer" expr="issuer"/>"#;

/// The subject a revocation gives.
const SUBJECT: &str = r#"<param name="subject" expr="subject"/>"#;

/// The revocation the document says on `leave`, whole.
fn revocation() -> String {
    said("", &format!("{ISSUER}{SUBJECT}"))
}

/// A revocation with `attributes` beside its type and its event, which holds `body`.
fn said(attributes: &str, body: &str) -> String {
    format!(r#"<send type="sce:revocation" event="person.revoked"{attributes}>{body}</send>"#)
}

/// A statechart under `datamodel` that says `send` on `leave`.
fn statechart(datamodel: &str, send: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="serving" datamodel="{datamodel}" name="steward">
  <sce:import kind="event-schema" src="sce:std/auth/person_revoked.scxml" as="PersonRevoked"/>
  <sce:import kind="event-schema" src="person_left.scxml" as="PersonLeft"/>
  <datamodel>
    <data id="issuer" sce:type="string[64]" expr="'https://id.example'"/>
    <data id="subject" sce:type="string[64]" expr="'alice'"/>
    <data id="n" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="serving">
    <transition event="leave" type="internal">
      {send}
      <assign location="n" expr="1"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// A statechart that starts `leaver.scxml`, the document that says its revocation, as its child.
const PARENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="serving" datamodel="sce-static" name="parent">
  <state id="serving">
    <invoke type="scxml" src="leaver.scxml"/>
  </state>
</scxml>
"#;

/// The document that says its revocation as it is to be said.
fn steward() -> String {
    statechart("sce-static", &revocation())
}

/// The line of `text` that holds `row`.
fn line_of(text: &str, row: &str) -> usize {
    text.lines()
        .position(|line| line.contains(row))
        .expect("written")
        + 1
}

/// What a run of `sce-codegen <args...> steward.scxml` with JSON diagnostics did.
struct Run {
    ok: bool,
    said: String,
    /// Every file it wrote under `-o`, joined.
    written: String,
}

/// Run `sce-codegen <args...>` on `doc`, beside it the record `person_left.scxml` with `fields`
/// and the document [`steward`] as `leaver.scxml`.
/// `deploy` is the deployment a `generate` places the machine by, and a `generate` writes under
/// `-o` to a directory of the run's own.
fn run(args: &[&str], doc: &str, fields: &str, deploy: Option<&str>) -> Run {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("person_left.scxml"), left(fields)).expect("write a record");
    std::fs::write(dir.path().join("leaver.scxml"), steward()).expect("write the child");
    let path = dir.path().join("steward.scxml");
    std::fs::write(&path, doc).expect("write the document");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args);
    if args.first() == Some(&"generate") {
        command.arg("-o").arg(&out_dir);
    }
    if let Some(deploy) = deploy {
        let deploy_path = dir.path().join("deploy.yaml");
        std::fs::write(&deploy_path, deploy).expect("write the deployment");
        command.arg("--deploy").arg(deploy_path);
    }
    let output = command.arg(&path).output().expect("invoke sce-codegen");
    let mut written = String::new();
    for entry in std::fs::read_dir(&out_dir).expect("read out").flatten() {
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            written.push_str(&text);
        }
    }
    Run {
        ok: output.status.success(),
        said: String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written,
    }
}

/// What the Rust judge says of `doc`.
fn check(doc: &str) -> Run {
    run(&["check", "-l", "rust"], doc, ISSUER_AND_SUBJECT, None)
}

/// Assert that `run` was refused with `code`, saying `words`, on `line`.
fn refused_on(run: &Run, code: &str, words: &str, line: usize) {
    let said = &run.said;
    assert!(!run.ok, "taken:\n{said}");
    let record = said
        .lines()
        .find(|row| row.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("refused as {code}:\n{said}"));
    assert!(record.contains(words), "with `{words}`: {record}");
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "placed on line {line}: {record}"
    );
}

/// Assert that the document that says `send` is refused on its line as a rule of the static data
/// model, with `words`.
fn misspoken(send: &str, words: &str) {
    let doc = statechart("sce-static", send);
    refused_on(
        &check(&doc),
        "scxml/static-datamodel-rule",
        words,
        line_of(&doc, "<send "),
    );
}

/// The Rust send goes to the processor of its type with the two texts, and to nothing else: no
/// event is raised, no entry is made, and no host declared the type. Red if the build does not
/// claim the type for SCE, where the send would be one to a processor nobody can register.
#[test]
fn the_rust_send_goes_to_the_processor_of_its_type() {
    let doc = steward();
    let judged = check(&doc);
    assert!(judged.ok, "a revocation is taken:\n{}", judged.said);
    let generated = run(&["generate", "-l", "rust"], &doc, ISSUER_AND_SUBJECT, None);
    assert!(generated.ok, "the Rust machine:\n{}", generated.said);
    let written = &generated.written;
    assert!(
        written.contains("processor_type: \"sce:revocation\".to_string(),"),
        "{written}"
    );
    assert!(!written.contains("Unsupported send type"), "{written}");
    assert!(!written.contains("record_journal_entry"), "{written}");
    assert!(!written.contains("record_observation"), "{written}");
}

/// The type is SCE's: a host that declares a processor of the name is refused, so none can take a
/// revocation and carry out nothing. Red if the declaration is taken beside the claim.
#[test]
fn no_host_can_declare_the_processor() {
    let judged = run(
        &["check", "-l", "rust", "--host-processor", "sce:revocation"],
        &steward(),
        ISSUER_AND_SUBJECT,
        None,
    );
    assert!(!judged.ok, "taken:\n{}", judged.said);
    assert!(judged.said.contains("sce:revocation"), "{}", judged.said);
}

/// The write of the run carries a revocation out, so nothing a message has is written on one: no
/// address, no delay, no id, no list of names and no content. Red if one of them is dropped in
/// silence.
#[test]
fn a_revocation_with_a_part_of_a_message_is_refused() {
    let person = format!("{ISSUER}{SUBJECT}");
    for attribute in [
        r##" target="#_internal""##,
        r#" targetexpr="subject""#,
        r#" delay="1s""#,
        r#" delayexpr="1000""#,
        r#" id="r1""#,
        r#" idlocation="subject""#,
        r#" namelist="issuer subject""#,
    ] {
        let doc = statechart("sce-static", &said(attribute, &person));
        let judged = check(&doc);
        assert!(!judged.ok, "{attribute} was taken:\n{}", judged.said);
        let line = line_of(&doc, "<send ");
        assert!(
            judged.said.contains(&format!("\"line\":{line}")),
            "{attribute}, on line {line}:\n{}",
            judged.said
        );
    }
    misspoken(&said(r#" delay="1s""#, &person), "is no message");
}

/// A revocation is a record of an issuer and a subject: an event of no imported schema, one named
/// by an expression, and a record that lacks one of the two, holds something besides, or holds one
/// that is no text, are refused where they are written. Red if a record that names no person is
/// taken, which the processor would then refuse at each run.
#[test]
fn a_revocation_of_no_person_is_refused() {
    let person = format!("{ISSUER}{SUBJECT}");
    misspoken(
        &format!(r#"<send type="sce:revocation" event="person.gone">{person}</send>"#),
        "is the event of no event schema the document imports",
    );
    misspoken(
        &format!(r#"<send type="sce:revocation" eventexpr="subject">{person}</send>"#),
        "names its event by `event`",
    );

    let other = format!(r#"<send type="sce:revocation" event="person.left">{person}</send>"#);
    let doc = statechart("sce-static", &other);
    let of = |fields: &str| run(&["check", "-l", "rust"], &doc, fields, None);
    let taken = of(ISSUER_AND_SUBJECT);
    assert!(
        taken.ok,
        "a record of its own with the two fields names a person:\n{}",
        taken.said
    );
    for fields in [
        r#"<data id="subject" sce:type="string[64]" sce:direction="in"/>"#.to_string(),
        format!(r#"{ISSUER_AND_SUBJECT}<data id="at" sce:type="int64" sce:direction="in"/>"#),
        ISSUER_AND_SUBJECT.replace(
            r#"id="subject" sce:type="string[64]""#,
            r#"id="subject" sce:type="uint32""#,
        ),
    ] {
        refused_on(
            &of(&fields),
            "scxml/static-datamodel-rule",
            "a person is an",
            line_of(&doc, "<send "),
        );
    }
}

/// Each of the two is given once: a person of whom one is missing is nobody, and of two values one
/// would be dropped. Red if a revocation that names half a person is taken.
#[test]
fn a_person_is_one_issuer_and_one_subject() {
    misspoken(&said("", SUBJECT), "`issuer` is given by 0 <param>s");
    misspoken(&said("", ISSUER), "`subject` is given by 0 <param>s");
    let twice = said("", &format!("{ISSUER}{SUBJECT}{SUBJECT}"));
    let doc = statechart("sce-static", &twice);
    let judged = check(&doc);
    assert!(!judged.ok, "two subjects were taken:\n{}", judged.said);
}

/// Under another data model nothing types the record, so the send is refused where it is written
/// and not left to a processor to read. Red if the judge reads only the static one.
#[test]
fn a_revocation_under_another_data_model_is_refused() {
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript">
  <state id="s">
    <transition event="go" type="internal">
      {}
    </transition>
  </state>
</scxml>
"#,
        said(
            "",
            r#"<param name="issuer" expr="'i'"/><param name="subject" expr="'a'"/>"#
        )
    );
    refused_on(
        &check(&doc),
        "scxml/static-datamodel-rule",
        "only datamodel=",
        line_of(&doc, "<send "),
    );
}

/// Only the Rust host core keeps the members of open machines, so every other lane, the
/// Interpreter's lowering and a Rust machine with no standard library refuse the machine by name.
/// Red if a lane generates the send as one to a processor its host is to register, which no host
/// can.
#[test]
fn every_lane_but_the_rust_host_core_refuses_a_revocation_by_name() {
    let doc = steward();
    let mut lanes: Vec<Vec<&str>> = Language::ALL
        .iter()
        .filter(|language| **language != Language::Rust)
        .map(|language| vec!["check", "-l", HostLane::Generated(*language).wire_name()])
        .collect();
    lanes.push(vec!["check", "-l", "rust", "--no-std"]);
    lanes.push(vec!["lower"]);
    for args in lanes {
        let judged = run(&args, &doc, ISSUER_AND_SUBJECT, None);
        assert!(!judged.ok, "{args:?} keeps no members:\n{}", judged.said);
        assert!(
            judged.said.contains("generate/unsupported-feature")
                && judged.said.contains("sce:revocation"),
            "{args:?} refuses the send by name:\n{}",
            judged.said
        );
    }
}

/// A pool serves the processor to its sessions, and a child is no session of one, so a child that
/// says a revocation is refused on the `<invoke>` that starts it. Red if the parent is generated,
/// whose child's every revocation would be `error.execution`.
#[test]
fn a_child_says_no_revocation() {
    refused_on(
        &check(PARENT),
        "generate/unsupported-feature",
        "a child is no session of a pool",
        line_of(PARENT, "<invoke "),
    );
}

/// The deployment of `steward`, whose machine says `sessions` beside its source.
fn deployment(sessions: &str) -> String {
    format!(
        r##"version: "1.0"
topology:
  cloud:
    machines:
      steward:
        source: steward.scxml
        platform: {{ class: ap, os: linux }}
{sessions}        bindings:
          "#requester": {{ transport: http_api, listen: "127.0.0.1:9080", path: /people, authenticator: bearer }}
"##
    )
}

/// `doc`, which answers each request of its client `204`: what the machine of an HTTP API does.
/// Every line of `doc` keeps its number.
///
/// An answer costs each cell of its body at the body's bound (docs/adr/0169, R4), which
/// is past the default budget of a macrostep, so the machine declares its own.
fn served(doc: &str) -> String {
    let imports = r#"<sce:budget ticks="268435456"/><sce:import kind="event-schema" src="sce:std/http/http_request.scxml" as="HttpRequest"/><sce:import kind="event-schema" src="sce:std/http/http_answer.scxml" as="HttpAnswer"/><sce:import kind="event-schema" src="sce:std/json/json_node.scxml" as="JsonNode"/>"#;
    let nothing = r#"<data id="nothing" sce:type="list&lt;record:JsonNode&gt;[http_answer_nodes=16384]"/><data id="none" sce:type="optional&lt;string[128]&gt;" expr="null"/>"#;
    let answers = r##"<transition event="service.request.http" type="internal"><send target="#requester" event="service.response.http"><param name="status" expr="204"/><param name="entity_tag" expr="none"/><param name="location" expr="none"/><param name="media_type" expr="none"/><param name="body" expr="nothing"/></send></transition>"##;
    doc.replace("\n  <datamodel>", &format!("{imports}\n  <datamodel>"))
        .replace("\n  </datamodel>", &format!("{nothing}\n  </datamodel>"))
        .replace("\n  </state>", &format!("{answers}\n  </state>"))
}

/// The write of a session is what ends a person, so a machine its deployment runs as a keyed pool
/// may say it and one that is no pool may not, refused on the send. Red if a build takes a
/// revocation of a machine whose host runs it with no processor for it: it would be
/// `error.execution` at each run.
#[test]
fn only_a_keyed_pool_says_a_revocation() {
    let doc = served(&steward());
    let deployed = |sessions: &str| {
        run(
            &["generate", "-l", "rust"],
            &doc,
            ISSUER_AND_SUBJECT,
            Some(&deployment(sessions)),
        )
    };
    let pool = deployed("        sessions: { key_from: none, idle_ms: 1000 }\n");
    assert!(pool.ok, "{}", pool.said);

    let alone = steward();
    let refused = run(
        &["generate", "-l", "rust"],
        &alone,
        ISSUER_AND_SUBJECT,
        Some(
            r#"version: "1.0"
topology:
  cloud:
    machines:
      steward:
        source: steward.scxml
"#,
        ),
    );
    refused_on(
        &refused,
        "mesh/codegen-journal-mismatch",
        "is no keyed pool",
        line_of(&alone, "<send "),
    );
}
