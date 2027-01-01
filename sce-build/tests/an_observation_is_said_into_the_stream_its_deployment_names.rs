// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An observation (docs/adr/0238, step 8): `<send type="sce:journal" sce:origin sce:version>`
// makes an entry of the observed stream the deployment names its machine the `inbound` of
// (`streams.<name>.inbound`), of the thing and the version the two attributes compute, and
// raises nothing. The judge holds the two attributes to that send, written together and each a
// text; the Rust machine hands the entry to the engine and does not take its event; and the build
// generated with a deployment refuses an observation the deployment gives no stream, a stream
// whose machine says none of it, and a record the stream has no schema or no valid time of, each
// as `mesh/codegen-journal-mismatch`.
// backends/rust/tests/tests/an_observation_is_an_entry_of_the_stream_its_machine_says.rs runs the
// machine.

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

/// The record of a changed account, which holds from the time of the change.
const CHANGED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="account_changed" sce:event-name="account.changed">
  <datamodel>
    <data id="active" sce:type="bool" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#;

/// The record of a removed account, its time of change marked as `marks` says.
fn removed(marks: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="account_removed" sce:event-name="account.removed">
  <datamodel>
    <data id="at" sce:type="int64" sce:direction="in"{marks}/>
  </datamodel>
</scxml>
"#
    )
}

/// The removal of an account that holds from the time of the removal.
const VALID_FROM: &str = r#" sce:valid-time="from""#;

/// The one row of the statechart that each case writes: the opening tag of its first send.
const SEND: &str = r#"<send type="sce:journal" event="account.changed" sce:origin="account" sce:version="version">"#;

/// A statechart under `datamodel` that says a changed account on `put`, by the opening tag
/// `send`, and a removed one on `drop`, by `dropped`, a whole send or none.
fn statechart(datamodel: &str, send: &str, dropped: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="serving" datamodel="{datamodel}" name="steward">
  <sce:import kind="event-schema" src="account_changed.scxml" as="AccountChanged"/>
  <sce:import kind="event-schema" src="account_removed.scxml" as="AccountRemoved"/>
  <datamodel>
    <data id="account" sce:type="string[64]" expr="'a1'"/>
    <data id="version" sce:type="string[64]" expr="'1'"/>
    <data id="n" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="serving">
    <transition event="put" type="internal">
      {send}
        <param name="active" expr="true"/>
        <param name="at" expr="1700000000000"/>
      </send>
    </transition>
    <transition event="drop" type="internal">
      {dropped}
      <assign location="n" expr="1"/>
    </transition>
    <transition event="account.changed" type="internal">
      <assign location="n" expr="2"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// The observation of a removed account.
const DROPPED: &str = r#"<send type="sce:journal" event="account.removed" sce:origin="account" sce:version="version"><param name="at" expr="1700000000000"/></send>"#;

/// The document whose two observations are those of the stream `accounts`.
fn steward() -> String {
    statechart("sce-static", SEND, DROPPED)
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

/// Run `sce-codegen <args...>` on `doc`, its records beside it, the removal's time of change
/// marked as `marks` says. `deploy` is the deployment a `generate` places the machine by, and
/// a `generate` writes under `-o` to a directory of the run's own.
fn run(args: &[&str], doc: &str, marks: &str, deploy: Option<&str>) -> Run {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("account_changed.scxml"), CHANGED).expect("write a record");
    std::fs::write(dir.path().join("account_removed.scxml"), removed(marks))
        .expect("write a record");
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
    run(&["check", "-l", "rust"], doc, VALID_FROM, None)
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

/// The Rust send makes the entry of its record, computes the two texts from the machine's fields
/// and hands the three to the engine; it keeps no fact and raises no event, though the document
/// has a transition for it. A send without the two is the fact it was. Red if the template drops
/// an attribute, or takes the observation as a fact.
#[test]
fn the_rust_send_records_an_observation_and_raises_nothing() {
    let doc = steward();
    let judged = check(&doc);
    assert!(judged.ok, "an observation is taken:\n{}", judged.said);
    let generate = |doc: &str| {
        let generated = run(&["generate", "-l", "rust"], doc, VALID_FROM, None);
        assert!(generated.ok, "the Rust machine:\n{}", generated.said);
        generated.written
    };
    let observed = generate(&doc);
    for said in [
        "let _send_origin: String =",
        "let _send_version: String =",
        ".record_observation(_send_origin, _send_version, entry)",
    ] {
        assert!(observed.contains(said), "it holds `{said}`:\n{observed}");
    }
    assert!(!observed.contains("record_journal_entry"), "{observed}");
    assert!(
        !observed.contains("engine.raise_with(StewardEvent::AccountChanged"),
        "{observed}"
    );

    let fact = generate(&statechart(
        "sce-static",
        r#"<send type="sce:journal" event="account.changed">"#,
        "",
    ));
    assert!(fact.contains("engine.record_journal_entry(entry);"));
    assert!(fact.contains("engine.raise_with(StewardEvent::AccountChanged"));
    assert!(!fact.contains("record_observation") && !fact.contains("_send_origin"));
}

/// An operation that fails in either text is an argument that cannot be evaluated: nothing is
/// said. Red if the failure is dropped and the entry said of the empty text.
#[test]
fn a_text_that_cannot_be_computed_keeps_the_observation_from_being_said() {
    let computed = "n + 1 === 2 ? account : version";
    let send = SEND
        .replace("\"account\"", &format!("\"{computed}\""))
        .replace("\"version\"", &format!("\"{computed}\""));
    let generated = run(
        &["generate", "-l", "rust"],
        &statechart("sce-static", &send, ""),
        VALID_FROM,
        None,
    );
    assert!(generated.ok, "{}", generated.said);
    for attribute in ["sce:origin", "sce:version"] {
        assert!(
            generated
                .written
                .contains(&format!("<send> {attribute} could not be evaluated")),
            "{attribute}:\n{}",
            generated.written
        );
    }
}

/// The two attributes name an entry of a stream, and only a send of the journal makes one: on any
/// other send each is refused where it is written. Red if the judge takes one, which would then
/// drop the name in silence.
#[test]
fn an_origin_on_a_send_that_makes_no_entry_is_refused() {
    for attribute in ["origin", "version"] {
        let send = format!(r#"<send event="account.changed" sce:{attribute}="account">"#);
        let doc = statechart("sce-static", &send, "");
        refused_on(
            &check(&doc),
            "scxml/static-datamodel-rule",
            "makes an entry",
            line_of(&doc, &send),
        );
    }
}

/// The two are written together, since both name the entry: an origin alone would have every later
/// observation of its thing taken for a repeat, and a version alone is of nothing. Red if one alone
/// is taken, as an observation or as a fact.
#[test]
fn an_observation_with_one_of_the_two_is_refused() {
    for alone in [r#"sce:origin="account""#, r#"sce:version="version""#] {
        let send = format!(r#"<send type="sce:journal" event="account.changed" {alone}>"#);
        let doc = statechart("sce-static", &send, "");
        refused_on(
            &check(&doc),
            "scxml/static-datamodel-rule",
            "are written together",
            line_of(&doc, &send),
        );
    }
}

/// Each of the two is a text: a number, and a value the document does not declare, are refused
/// where they are written. Red if one of the two expressions is not judged.
#[test]
fn an_origin_or_a_version_that_is_no_text_is_refused() {
    for expr in ["n", "nobody"] {
        for written in ["\"account\"", "\"version\""] {
            let send = SEND.replace(written, &format!("\"{expr}\""));
            let doc = statechart("sce-static", &send, "");
            let judged = check(&doc);
            assert!(!judged.ok, "{send} was taken:\n{}", judged.said);
            let line = line_of(&doc, &send);
            assert!(
                judged.said.contains(&format!("\"line\":{line}")),
                "{send}, on line {line}:\n{}",
                judged.said
            );
        }
    }
}

/// An attribute that names nothing, and one under a data model whose engine no lane hands it to,
/// are refused where they are written. Red if either is read as a send without it.
#[test]
fn a_blank_attribute_and_another_data_model_are_refused() {
    for (attribute, written) in [
        ("sce:origin", "\"account\""),
        ("sce:version", "\"version\""),
    ] {
        let send = SEND.replace(written, "\" \"");
        let doc = statechart("sce-static", &send, "");
        refused_on(
            &check(&doc),
            "validation/empty-value",
            attribute,
            line_of(&doc, &send),
        );

        let doc = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="ecmascript">
  <state id="s">
    <transition event="go" type="internal">
      <send type="sce:journal" event="account.changed" {attribute}="'a1'"/>
    </transition>
  </state>
</scxml>
"#
        );
        refused_on(
            &check(&doc),
            "scxml/static-datamodel-rule",
            attribute,
            line_of(&doc, "<send "),
        );
    }
}

/// Only the Rust host core keeps a journal, so every other lane, and the Interpreter's lowering,
/// refuses the machine by name (docs/adr/0114, Scope). Red if a lane generates the observation as
/// the event to the machine itself it is not.
#[test]
fn every_lane_but_rust_refuses_an_observation_by_name() {
    let doc = steward();
    for language in Language::ALL.iter().filter(|l| **l != Language::Rust) {
        let lane = HostLane::Generated(*language).wire_name();
        let judged = run(&["check", "-l", lane], &doc, VALID_FROM, None);
        assert!(!judged.ok, "{lane} keeps no journal:\n{}", judged.said);
        assert!(
            judged.said.contains("generate/unsupported-feature")
                && judged.said.contains("sce:journal"),
            "{lane} refuses the send by name:\n{}",
            judged.said
        );
    }
    let lowered = run(&["lower"], &doc, VALID_FROM, None);
    assert!(
        !lowered.ok
            && lowered
                .said
                .contains("the interpreter lane keeps no event journal"),
        "{}",
        lowered.said
    );
}

/// The deployment of `steward`, a pool of one session a client of another system asks over HTTP,
/// beside `streams`, the entries under `streams:`.
fn deployment(streams: &str) -> String {
    format!(
        r##"version: "1.0"
topology:
  cloud:
    machines:
      steward:
        source: steward.scxml
        platform: {{ class: ap, os: linux }}
        sessions: {{ key_from: none, idle_ms: 1000 }}
        bindings:
          "#requester": {{ transport: http_api, listen: "127.0.0.1:9080", path: /accounts, authenticator: bearer }}
streams:
{streams}"##
    )
}

/// The stream `accounts` of both records, which `steward` says.
const SAID_BY_STEWARD: &str = "  accounts:
    schemas: [account_changed.scxml, account_removed.scxml]
    inbound: steward
";

/// `doc`, which answers each request of its client `204`: what the machine of an HTTP API does.
/// Every line of `doc` keeps its number.
///
/// An answer costs each cell of its body at the body's bound (docs/adr/0169, R4), which
/// is past the default budget of a macrostep, so the machine declares its own.
fn served(doc: &str) -> String {
    let imports = r#"<sce:budget ticks="268435456"/><sce:import kind="event-schema" src="sce:std/http/http_request.scxml" as="HttpRequest"/><sce:import kind="event-schema" src="sce:std/http/http_answer.scxml" as="HttpAnswer"/><sce:import kind="event-schema" src="sce:std/json/json_node.scxml" as="JsonNode"/>"#;
    let nothing = r#"<data id="nothing" sce:type="list&lt;record:JsonNode&gt;[http_answer_nodes=16384]"/><data id="none" sce:type="optional&lt;string[128]&gt;" expr="null"/>"#;
    let answers = r##"<transition event="service.request.http" type="internal"><send target="#requester" event="service.response.http"><param name="status" expr="204"/><param name="entity_tag" expr="none"/><param name="location" expr="none"/><param name="media_type" expr="none"/><param name="body" expr="nothing"/></send></transition>"##;
    let with = |text: &str, before: &str, written: &str| {
        assert_eq!(
            text.matches(before).count(),
            1,
            "`{before}` is written once"
        );
        text.replace(before, &format!("{written}{before}"))
    };
    let doc = with(doc, "\n  <datamodel>", imports);
    let doc = with(&doc, "\n  </datamodel>", nothing);
    with(&doc, "\n  </state>", answers)
}

/// Generate `doc`, which answers its client besides (`served`), for Rust with `deploy` as its
/// deployment.
fn deployed(doc: &str, marks: &str, deploy: &str) -> Run {
    run(
        &["generate", "-l", "rust"],
        &served(doc),
        marks,
        Some(deploy),
    )
}

/// The refusal `mesh/codegen-journal-mismatch` of `run`, which says `words`.
fn mismatch<'r>(run: &'r Run, words: &str) -> &'r str {
    assert!(!run.ok, "taken:\n{}", run.said);
    let record = run
        .said
        .lines()
        .find(|row| row.contains("\"code\":\"mesh/codegen-journal-mismatch\""))
        .unwrap_or_else(|| panic!("refused as mesh/codegen-journal-mismatch:\n{}", run.said));
    assert!(record.contains(words), "with `{words}`: {record}");
    record
}

/// The stream whose `inbound` is the machine is the one its pool names its sessions
/// (`sce_rust_mesh::peers::Sessions::observes`), which the document does not. Red if the build
/// does not write it into the peer table, where the pool would refuse each observation said.
#[test]
fn the_peer_table_names_the_stream_the_machine_is_the_inbound_of() {
    let generated = deployed(&steward(), VALID_FROM, &deployment(SAID_BY_STEWARD));
    assert!(generated.ok, "{}", generated.said);
    assert!(
        generated.written.contains("observes: Some(\"accounts\"),"),
        "{}",
        generated.written
    );
}

/// An observation of a machine the deployment names the `inbound` of no stream is refused on its
/// send, since it would have no stream to be an entry of; and a deployment that names one a machine
/// that says none is refused, since nothing would write the stream. Red if the build reads only one
/// of the two sides.
#[test]
fn a_machine_and_the_stream_it_says_are_named_by_each_other() {
    let doc = steward();
    let unnamed = SAID_BY_STEWARD.replace("    inbound: steward\n", "");
    let run = deployed(&doc, VALID_FROM, &deployment(&unnamed));
    let record = mismatch(&run, "whose `inbound:` is this machine");
    let line = line_of(&doc, SEND);
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "placed on the send, line {line}: {record}"
    );

    let silent = statechart(
        "sce-static",
        r##"<send target="#_internal" event="account.changed">"##,
        "",
    );
    let run = deployed(&silent, VALID_FROM, &deployment(SAID_BY_STEWARD));
    mismatch(&run, "says no observation");
}

/// The machine is the one writer of its stream, so what it says and the schemas the stream declares
/// are the same records: one the stream has no schema of, and a schema nothing is said of, are each
/// refused. Red if the stream would hold an entry no reader knows, or declare one never written.
#[test]
fn what_is_said_is_what_the_stream_declares() {
    let short = SAID_BY_STEWARD.replace(", account_removed.scxml", "");
    let run = deployed(&steward(), VALID_FROM, &deployment(&short));
    mismatch(&run, "`account.removed`, which is no schema of the stream");

    let changed_alone = statechart("sce-static", SEND, "");
    let run = deployed(&changed_alone, VALID_FROM, &deployment(SAID_BY_STEWARD));
    mismatch(
        &run,
        "`account.removed` is a schema of the stream 'accounts'",
    );
}

/// An observation holds from the moment its thing changed, so a record whose schema marks no such
/// field is refused where the machine that says it is generated. Red if an entry may hold from the
/// moment it was recorded, which is another system's moment of nothing.
#[test]
fn an_observation_whose_schema_marks_no_valid_time_is_refused() {
    let run = deployed(&steward(), "", &deployment(SAID_BY_STEWARD));
    mismatch(&run, "the schema of `account.removed`");
}
