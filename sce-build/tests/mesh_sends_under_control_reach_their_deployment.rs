// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A send under an `<if>` or in a `<foreach>` is one the machine may make, so its deployment has to
// carry it: SCE_MESH.md section 7.7 has every check of a deployment over-approximate, data-dependent
// sends among the reasons, and miss nothing real.
//
// What this pins: the passes read the actions a block holds directly and not what those nest. A
// document whose only send to a peer stood under an `<if>` was generated with no transport at all, with
// or without a binding for the peer, and with an event the peer does not take; and a machine that
// answered its requests under an `<if>` was no server.

use std::fs;
use std::path::PathBuf;

use sce_build::generator::Language;
use sce_build::mesh::error::{MeshError, TopologyError};
use sce_build::mesh::review;
use sce_build::mesh::topology::for_each_send_action;
use sce_build::model::SCXMLModel;
use sce_build::MeshResult;

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("sce_mesh_sends_under_control_")
            .tempdir()
            .expect("a directory of this fixture's own");
        Self { dir }
    }

    fn write(&self, name: &str, content: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        fs::write(&path, content).expect("write");
        path
    }
}

fn parse(document: &str, name: &str) -> SCXMLModel {
    sce_build::parser::SCXMLParser::new()
        .parse_string(document, name)
        .expect("parse")
}

/// Each place of executable content that holds the one send to `#receiver`, by what holds it.
const HELD: [(&str, &str); 5] = [
    (
        "<if>",
        r##"<if cond="lit"><send target="#receiver" event="lamp.on"/></if>"##,
    ),
    (
        "<elseif>",
        r##"<if cond="lit"><log expr="lit"/><elseif cond="!lit"/><send target="#receiver" event="lamp.on"/></if>"##,
    ),
    (
        "<else>",
        r##"<if cond="lit"><log expr="lit"/><else/><send target="#receiver" event="lamp.on"/></if>"##,
    ),
    (
        "<foreach>",
        r##"<foreach array="lamps" item="lamp"><send target="#receiver" event="lamp.on"/></foreach>"##,
    ),
    (
        "<if> in a <foreach>",
        r##"<foreach array="lamps" item="lamp"><if cond="lamp"><send target="#receiver" event="lamp.on"/></if></foreach>"##,
    ),
];

/// The transport of a machine whose transition runs `content`, generated for `language` with
/// `bindings` as its deployment writes them, the receiver taking `taken`.
fn compiled(
    content: &str,
    bindings: &str,
    taken: &str,
    language: Language,
) -> Result<MeshResult, MeshError> {
    let sender = format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" datamodel="ecmascript" name="sender" initial="ready">
  <datamodel>
    <data id="lit" expr="true"/>
    <data id="lamps" expr="[true, false]"/>
    <data id="lamp"/>
  </datamodel>
  <state id="ready">
    <transition event="switch">{content}</transition>
  </state>
</scxml>
"##
    );
    let fixture = Fixture::new();
    fixture.write("sender.scxml", &sender);
    fixture.write(
        "receiver.scxml",
        &format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="receiver" initial="dark">
  <state id="dark"><transition event="{taken}" target="light"/></state>
  <state id="light"/>
</scxml>
"##
        ),
    );
    let deploy = fixture.write(
        "deploy.yaml",
        &format!(
            r##"
version: "1.0"
topology:
  wall:
    machines:
      sender: {{ source: sender.scxml{bindings} }}
      receiver: {{ source: receiver.scxml }}
"##
        ),
    );
    sce_build::compile_mesh_transport(
        &mut parse(&sender, "sender"),
        &deploy,
        language,
        &sce_build::DocumentReading::default(),
    )
}

/// The file `name` of what was generated, or the names of what was.
fn file_of(result: &MeshResult, name: &str) -> Result<String, Vec<String>> {
    let files = &result.output.files;
    files
        .iter()
        .find(|(file, _)| file == name)
        .map(|(_, code)| code.clone())
        .ok_or_else(|| files.iter().map(|(file, _)| file.clone()).collect())
}

/// The generated wiring reaches the peer: the C++ router routes to it, and the peer table a Rust host
/// reads lists it. Red while the walk stops at what a block holds directly: no file is generated.
#[test]
fn a_peer_reached_only_under_control_is_wired() {
    for (held, content) in HELD {
        let cpp = compiled(
            content,
            r##", bindings: { "#receiver": { transport: local } }"##,
            "lamp.on",
            Language::Cpp,
        )
        .unwrap_or_else(|e| panic!("{held}: {e}"));
        let router = file_of(&cpp, "sender_transport.h")
            .unwrap_or_else(|files| panic!("{held}: no router, of {files:?}"));
        assert!(
            router.contains("if (target == \"#receiver\")"),
            "{held}: the router has no route to the receiver"
        );

        let rust = compiled(
            content,
            r##", bindings: { "#receiver": { transport: wss, url: "wss://receiver.example" } }"##,
            "lamp.on",
            Language::Rust,
        )
        .unwrap_or_else(|e| panic!("{held}: {e}"));
        let peers = file_of(&rust, "sender_mesh_peers.rs")
            .unwrap_or_else(|files| panic!("{held}: no peer table, of {files:?}"));
        assert!(
            peers.contains("\"receiver\""),
            "{held}: the peer table does not list the receiver:\n{peers}"
        );
    }
}

/// The deployment is checked for it: a peer with no binding is refused, and so is an event no
/// transition of the peer takes. Red while the walk stops at what a block holds directly: both are
/// generated, and the event is lost when the machine runs.
#[test]
fn a_send_under_control_is_held_to_its_deployment() {
    for (held, content) in HELD {
        let unbound = compiled(content, "", "lamp.on", Language::Cpp).map(|_| ());
        match unbound {
            Err(MeshError::Topology(refusal)) => match *refusal {
                TopologyError::UnresolvedTargets { machine, targets } => {
                    assert_eq!(machine, "sender", "{held}");
                    let targets: Vec<&str> = targets.iter().map(|t| t.as_str()).collect();
                    assert_eq!(targets, ["#receiver"], "{held}");
                }
                other => panic!("{held}: refused by another: {other}"),
            },
            other => panic!("{held}: a peer with no binding: {other:?}"),
        }

        let untaken = compiled(
            content,
            r##", bindings: { "#receiver": { transport: local } }"##,
            "lamp.off",
            Language::Cpp,
        )
        .map(|_| ());
        match untaken {
            Err(MeshError::Topology(refusal)) => match *refusal {
                TopologyError::UncoveredEvents { sender, findings } => {
                    assert_eq!(sender, "sender", "{held}");
                    let events: Vec<&str> = findings.iter().map(|f| f.event.as_str()).collect();
                    assert_eq!(events, ["lamp.on"], "{held}");
                }
                other => panic!("{held}: refused by another: {other}"),
            },
            other => panic!("{held}: an event the peer does not take: {other:?}"),
        }
    }
}

/// A machine that answers its requests under an `<if>` is their server, and each answer leaves where it
/// is raised: a send follows each raise, in the branch that raises it and in an `<initial>` transition
/// as well, once however often the pass runs, and the review of the deployment shows each. Red while
/// the pair is looked for, or the send is put, at what a block holds directly.
#[test]
fn an_answer_raised_under_control_leaves_through_the_transport() {
    let document = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       version="1.0" datamodel="ecmascript" name="lift" initial="ready">
  <datamodel><data id="free" expr="true"/><data id="floor"/></datamodel>
  <state id="ready">
    <initial>
      <transition target="waiting"><raise event="service.response.move"/></transition>
    </initial>
    <state id="waiting"/>
    <transition event="service.request.move">
      <if cond="free">
        <raise event="service.response.move"/>
        <else/>
        <foreach array="[1]" item="floor"><raise event="service.response.move"/></foreach>
      </if>
    </transition>
  </state>
</scxml>
"##;
    let fixture = Fixture::new();
    fixture.write("lift.scxml", document);
    let deploy = fixture.write(
        "deploy.yaml",
        r##"
version: "1.0"
topology:
  shaft:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      lift:
        source: lift.scxml
        server: { transport: zenoh_keyexpr, key: "building/lift" }
"##,
    );

    let authored = parse(document, "lift");
    let mut model = authored.clone();
    let injected =
        sce_build::inject_server_model_mutations(&mut model, &deploy).expect("the lift is served");
    assert_eq!(injected, ["service.response.move"; 3]);
    let mut sites = Vec::new();
    for_each_send_action(&model, |state, site, send| {
        assert_eq!(
            (state, send.event.as_str(), send.target.as_str()),
            ("ready", "service.response.move", "#lift")
        );
        sites.push(site.label());
    });
    assert_eq!(
        sites,
        [
            "on the initial transition",
            "on service.request.move",
            "on service.request.move"
        ]
    );
    assert_eq!(review::injected_sends(&authored, &model).len(), 3);
    let again = sce_build::inject_server_model_mutations(&mut model, &deploy).expect("once more");
    assert!(again.is_empty(), "a second send after a raise: {again:?}");

    let served = sce_build::compile_mesh_transport(
        &mut model,
        &deploy,
        Language::Cpp,
        &sce_build::DocumentReading::default(),
    )
    .expect("the lift's transport");
    let router = file_of(&served, "lift_transport.h")
        .unwrap_or_else(|files| panic!("no router, of {files:?}"));
    // The pair of the request and its answer, by which the router sends the answer as a reply.
    assert!(
        router.contains(r#"if (eventName == "service.response.move") return PK::RpcReply;"#),
        "the router sends the lift's answer as no reply"
    );
}
