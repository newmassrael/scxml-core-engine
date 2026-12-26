// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The HTTP API binding (`transport: http_api`, docs/adr/0238, step 8; SCE_MESH.md section 23): a
// client that is not SCE's asks a machine by the library's record of a request and is answered by
// its record of an answer. The build writes the binding and how much of a request the machine's
// record holds into the peer table, and refuses a document that would leave the client unanswered
// or be told a request in another shape. The keys and what the deployment around a binding leaves
// nothing to serve are held by the unit tests of sce-build/src/mesh/http_api.rs.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

const REQUEST: &str = "sce:std/http/http_request.scxml";
const ANSWER: &str = "sce:std/http/http_answer.scxml";

/// The answer every request of the client gets: `204`, which has no body.
const ANSWERED: &str = r##"<send target="#requester" event="service.response.http">
        <param name="status" expr="204"/>
        <param name="body" expr="nothing"/>
      </send>"##;

/// A statechart that imports `request` and `answer` as the records of the two events, and does
/// `said` when `event` arrives.
fn statechart(request: &str, answer: &str, event: &str, said: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="serving" datamodel="sce-static" name="steward">
  <sce:import kind="event-schema" src="{request}" as="HttpRequest"/>
  <sce:import kind="event-schema" src="{answer}" as="HttpAnswer"/>
  <sce:import kind="event-schema" src="sce:std/json/json_node.scxml" as="JsonNode"/>
  <datamodel>
    <data id="nothing" sce:type="list&lt;record:JsonNode&gt;[1]"/>
  </datamodel>
  <state id="serving">
    <transition event="{event}" type="internal">
      {said}
    </transition>
  </state>
</scxml>
"#
    )
}

/// The document that takes each request and answers it.
fn steward() -> String {
    statechart(REQUEST, ANSWER, "service.request.http", ANSWERED)
}

/// A schema of the event `event` that is not the library's.
fn schema(event: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="own" sce:event-name="{event}">
  <datamodel>
    <data id="status" sce:type="uint16" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// The platform of the program that serves an API, a server's: with it a machine keeps what a
/// request holds on the heap.
const PLATFORM: &str = "        platform: { class: ap, os: linux }\n";

/// The deployment of `steward` as a pool of one session, its API at `path`.
fn deployment(path: &str) -> String {
    format!(
        r##"version: "1.0"
topology:
  cloud:
    machines:
      steward:
        source: steward.scxml
{PLATFORM}        sessions: {{ key_from: none, idle_ms: 1000 }}
        bindings:
          "#requester":
            transport: http_api
            listen: "127.0.0.1:8080"
            path: {path}
            authenticator: bearer
"##
    )
}

/// What `sce-codegen generate <args...>` of a document did, and every file it wrote, joined.
struct Run {
    ok: bool,
    said: String,
    written: String,
}

/// Generate `doc` for `language` with `deploy` as its deployment, the document `own.scxml` beside
/// it a schema of the event `own`.
fn generate(language: &str, more: &[&str], doc: &str, own: &str, deploy: &str) -> Run {
    let dir = tempdir().expect("tempdir");
    let write = |name: &str, text: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, text).expect("write an input");
        path
    };
    write("own.scxml", &schema(own));
    let deploy = write("deploy.yaml", deploy);
    let doc = write("steward.scxml", doc);
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&out_dir).expect("out dir");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(more)
        .args(["generate", "-l", language, "-o"])
        .arg(&out_dir)
        .arg("--deploy")
        .arg(deploy)
        .arg(doc)
        .output()
        .expect("invoke sce-codegen");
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

/// Assert that `run` was refused with `code`, saying `words`.
fn refused(run: &Run, code: &str, words: &str) {
    assert!(!run.ok, "taken, where `{words}` was to be said");
    let record = run
        .said
        .lines()
        .find(|row| row.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("refused as {code}:\n{}", run.said));
    assert!(record.contains(words), "with `{words}`: {record}");
}

const REFUSED: &str = "mesh/deploy-invalid-http-api-binding";

/// The peer table carries the binding with each default applied, the event a request is answered
/// by, and each bound of the request's record, as the build states it: a limit the build moves is
/// moved for the server too. Red if a key or a bound is left out, or read from anywhere but the
/// document, where the server would tell the machine a request it cannot hold.
#[test]
fn the_peer_table_says_how_much_of_a_request_the_machine_holds() {
    let run = generate("rust", &[], &steward(), "own", &deployment("/api/v1"));
    assert!(run.ok, "{}", run.said);
    for said in [
        "transport: \"http_api\",",
        "reply_events: &[\"service.response.http\"],",
        "link: PeerLink::HttpApi {",
        "listen: \"127.0.0.1:8080\",",
        "path: \"/api/v1\",",
        "max_body_bytes: 1048576,",
        "answer_ms: 10000,",
        "client: None,",
        "new_names: None,",
        "method: 16,",
        "segments: 8,",
        "segment: 256,",
        "parameters: 16,",
        "parameter_name: 64,",
        "parameter: 2048,",
        "tags: 8,",
        "tag: 128,",
        "media_type: 128,",
        "body_nodes: 4096,",
        "body_name: 256,",
        "body_text: 4096,",
    ] {
        assert!(run.written.contains(said), "`{said}`:\n{}", run.written);
    }

    let run = generate(
        "rust",
        &["--limit", "http_segments=4", "--limit", "json_text=512"],
        &steward(),
        "own",
        &deployment("/api/v1"),
    );
    assert!(run.ok, "{}", run.said);
    for said in ["segments: 4,", "body_text: 512,", "parameters: 16,"] {
        assert!(run.written.contains(said), "`{said}`:\n{}", run.written);
    }
}

/// A document that does not speak the binding is refused where it is generated with its
/// deployment. Red if one of the checks of `http_api::check_document` is dropped: the server would
/// wait `answer_ms` for an answer no run says, tell the machine a record it does not read, or hold
/// an event no exchange of HTTP carries. An answer sent by a computed target is none: the routes
/// it may take are declared, and a client is no route.
#[test]
fn a_document_that_does_not_answer_the_client_is_refused() {
    let taken = "service.request.http";
    let another = format!("{ANSWERED}\n      <send target=\"#requester\" event=\"news\"/>");
    let computed = ANSWERED.replace(
        r##"target="#requester""##,
        r##"targetexpr="'#_internal'" sce:targets="#_internal""##,
    );
    assert_ne!(computed, ANSWERED);
    for (doc, own, words) in [
        (
            statechart(REQUEST, ANSWER, "go", ANSWERED),
            "own",
            "has no transition for `service.request.http`",
        ),
        (
            statechart("own.scxml", ANSWER, taken, ANSWERED),
            taken,
            "imports no `sce:std/http/http_request.scxml`",
        ),
        (
            statechart(
                REQUEST,
                "own.scxml",
                taken,
                r##"<send target="#requester" event="service.response.http"><param name="status" expr="204"/></send>"##,
            ),
            "service.response.http",
            "imports no `sce:std/http/http_answer.scxml`",
        ),
        (
            statechart(REQUEST, ANSWER, taken, &another),
            "own",
            "sends '#requester' the event `news`",
        ),
        (
            statechart(REQUEST, ANSWER, taken, ""),
            "own",
            "sends '#requester' no `service.response.http`",
        ),
        (
            statechart(REQUEST, ANSWER, taken, &computed),
            "own",
            "sends '#requester' no `service.response.http`",
        ),
    ] {
        let run = generate("rust", &[], &doc, own, &deployment("/api/v1"));
        refused(&run, REFUSED, words);
    }
}

/// What a request holds is past the stack of every thread where a machine keeps it in itself, so a
/// machine that reads its requests and whose deployment names no platform is refused, by what says
/// so, and the same machine on a platform is not. Red if the build writes one whose first request
/// overflows, or if the binding is refused for something else first.
#[test]
fn a_machine_of_no_platform_holds_no_request() {
    let reads =
        format!(r#"<if cond="_event.data.method !== ''"><log label="asked"/></if>{ANSWERED}"#);
    let doc = statechart(REQUEST, ANSWER, "service.request.http", &reads);
    let placed = generate("rust", &[], &doc, "own", &deployment("/api/v1"));
    assert!(placed.ok, "{}", placed.said);
    let nowhere = deployment("/api/v1").replace(PLATFORM, "");
    let run = generate("rust", &[], &doc, "own", &nowhere);
    let code = "codegen/inline-value-over-stack-budget";
    refused(&run, code, "service.request.http");
    refused(&run, code, PLATFORM.trim());
}

/// A key's refusal is the binding's, at the key, as every transport's is. Red if the build reads
/// the keys of the binding without judging them.
#[test]
fn a_path_no_request_can_name_is_refused() {
    let run = generate("rust", &[], &steward(), "own", &deployment("api"));
    refused(
        &run,
        "mesh/topology-invalid-binding-field",
        "must begin with",
    );
}

/// Only the Rust host core keeps a keyed pool in a store, and the client is answered once that
/// store holds what the run said, so every other lane refuses the machine by name: most by the
/// list of values its answer holds, before they come to its pool. Red if one generates a router
/// that has no door.
#[test]
fn every_other_lane_refuses_the_machine() {
    for language in ["cpp", "c11", "kotlin", "go", "python", "swift"] {
        let run = generate(language, &[], &steward(), "own", &deployment("/api/v1"));
        assert!(!run.ok, "{language} took the machine:\n{}", run.written);
        let named = [
            "generate/unsupported-feature",
            "mesh/codegen-keyed-pool-unsupported",
        ]
        .iter()
        .any(|code| run.said.contains(&format!("\"code\":\"{code}\"")));
        assert!(named, "{language}: {}", run.said);
    }
}
