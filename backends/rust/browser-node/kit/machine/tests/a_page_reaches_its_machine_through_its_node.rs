// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The machine a page's node hosts (docs/adr/0117, D11), `kit_page.scxml` generated for Rust,
//! driven as the node drives it: each input is what the page raised, what the node told in the
//! JSON its client core tells, or the page's timer, and each answer the effects the node carries
//! out. The server's side is written here as its envelopes are; the kit's case of the chain
//! (`kit/kit.mjs`) holds the same machine to the real node and server.

#![cfg(not(target_arch = "wasm32"))]

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use sce_browser_node_kit::machines::generated::kit_page_sm::KitPagePolicy;
use sce_browser_node_kit::peers::{BOARD, BOARD_RECORD, OPEN, SERVER, VIEWER};
use sce_forge_runtime::codec::{Bounded, SceCursor};
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::page::{Page, PageError};
use serde_json::{json, Value};

/// The instance the page's node is.
const INSTANCE: &str = "a1";

/// The node's settings, as the page gives them: its server, the instance it is, and the value it
/// may subscribe to, by the record the machine reads it by.
fn settings() -> Value {
    json!({
        "server": SERVER,
        "instance": INSTANCE,
        "subscribed": [{ "value": BOARD, "record": BOARD_RECORD }],
    })
}

fn started(settings: &Value) -> Result<Page<KitPagePolicy>, PageError> {
    started_under(settings, [7; 32]).map(|(page, _)| page)
}

/// The page's machine, its ids drawn from `seed`, with the session id its build was given.
fn started_under(
    settings: &Value,
    seed: [u8; 32],
) -> Result<(Page<KitPagePolicy>, String), PageError> {
    started_with_identity(settings, seed).map(|(page, given, _)| (page, given))
}

/// The page's machine, its ids drawn from `seed`, with the session id and the incarnation its
/// build was given.
fn started_with_identity(
    settings: &Value,
    seed: [u8; 32],
) -> Result<(Page<KitPagePolicy>, String, [u8; 16]), PageError> {
    let mut given = String::new();
    let mut given_incarnation = [0u8; 16];
    let page = Page::start(
        &VIEWER,
        &settings.to_string(),
        seed,
        |slot, session_id, incarnation| {
            given.push_str(session_id);
            given_incarnation = incarnation;
            KitPagePolicy::new_with_identity_in_place(slot, session_id, incarnation)
                .map_err(|refusal| refusal.to_string())
        },
        |_| {},
        1_000,
    )?;
    Ok((page, given, given_incarnation))
}

fn effects(answered: &str) -> Vec<Value> {
    match serde_json::from_str(answered).expect("the effects are JSON") {
        Value::Array(effects) => effects,
        other => panic!("the effects are not an array: {other}"),
    }
}

/// The envelopes the effects hand the node to accept, as their bytes.
fn sent(effects: &[Value]) -> Vec<Vec<u8>> {
    effects
        .iter()
        .filter_map(|effect| effect.get("send").and_then(Value::as_str))
        .map(|text| {
            STANDARD
                .decode(text)
                .expect("an envelope in standard base64")
        })
        .collect()
}

/// The snapshot the effects give the page, parsed; `None` when it did not change.
fn snapshot(effects: &[Value]) -> Option<Value> {
    effects
        .iter()
        .filter_map(|effect| effect.get("snapshot").and_then(Value::as_str))
        .map(|text| serde_json::from_str(text).expect("a snapshot is JSON"))
        .next_back()
}

/// The reply `kit` writes to `request`: `service.response.look`, carrying the request's
/// `invoke_id`, as its router writes a reply the deployment names.
fn reply_to(request: &[u8]) -> Vec<u8> {
    let asked = Envelope::decode(&mut SceCursor::new(request)).expect("the request decodes");
    let wire_id: [u8; 16] = asked
        .invoke_id
        .expect("a request carries its invoke_id")
        .into();
    Envelope {
        id: (&[0x42u8; 16]).into(),
        source: Bounded::try_from(SERVER).expect("a machine's name fits an envelope"),
        event_type: Bounded::try_from("service.response.look").expect("an event name fits"),
        pattern: PatternKind::RpcReply,
        datacontenttype: PayloadCodec::Json,
        data: Bounded::try_from(&b"{}"[..]).expect("an empty object fits"),
        invoke_id: Some((&wire_id).into()),
        ..Envelope::new()
    }
    .encode_to_vec()
}

fn told(page: &mut Page<KitPagePolicy>, tell: Value, now_ms: u64) -> Vec<Value> {
    effects(
        &page
            .told(&tell.to_string(), now_ms)
            .expect("the tell is taken"),
    )
}

/// docs/adr/0117, D11, and docs/adr/0152, D6: the machine started subscribes to `board` through
/// its node, and its first snapshot is what it publishes; a request it makes is an envelope of
/// its instance the node accepts, the server's answer the node tells it ends the request, and a
/// value the node tells it is the value it holds, each reaching the page as a snapshot. Red if
/// `PageLink::ask` hands the node no subscribe, if `PageLink::transmit` hands it no envelope,
/// if `link_event` reads an arrival as anything but what arrived, or if `settle` gives the
/// page no snapshot of what moved.
#[test]
fn a_request_is_answered_and_a_value_told_through_the_node() {
    let mut page = started(&settings()).expect("the page's machine");
    let first = effects(&page.woken(1_000));
    assert!(
        first.contains(&json!({
            "subscribe": { "value": BOARD, "session_key": null, "ends": false }
        })),
        "the machine subscribed to no value: {first:?}"
    );
    assert_eq!(
        snapshot(&first),
        Some(json!({
            "configuration": ["watching", "idle"],
            "variables": { "answered": 0, "failed": 0, "seen": 0 },
            "truncated": false,
        }))
    );
    assert!(sent(&first).is_empty(), "nothing was asked yet");

    let asked = effects(&page.raise("look", "", 1_010));
    let requests = sent(&asked);
    assert_eq!(requests.len(), 1, "one request: {asked:?}");
    let request = Envelope::decode(&mut SceCursor::new(&requests[0])).expect("an envelope");
    assert_eq!(request.pattern, PatternKind::RpcRequest);
    assert_eq!(request.source.to_string(), OPEN);
    assert_eq!(
        request.instance.map(|instance| instance.to_string()),
        Some(INSTANCE.to_string()),
        "the request names the instance the node is"
    );
    assert_eq!(request.event_type.to_string(), "service.request.look");
    assert_eq!(
        snapshot(&asked).map(|snapshot| snapshot["configuration"].clone()),
        Some(json!(["watching", "asking"]))
    );

    let answered = told(
        &mut page,
        json!({
            "tell": "arrived",
            "peer": SERVER,
            "envelope": STANDARD.encode(reply_to(&requests[0])),
            "mark": 1,
        }),
        1_020,
    );
    assert_eq!(
        snapshot(&answered),
        Some(json!({
            "configuration": ["watching", "idle"],
            "variables": { "answered": 1, "failed": 0, "seen": 0 },
            "truncated": false,
        }))
    );

    let notified = told(
        &mut page,
        json!({ "tell": "notified", "peer": SERVER, "value": BOARD, "data": r#"{"looked":1}"# }),
        1_030,
    );
    assert_eq!(
        snapshot(&notified).map(|snapshot| snapshot["variables"]["seen"].clone()),
        Some(json!(1))
    );
    assert_eq!(page.snapshot(), snapshot_text(&notified));
}

fn snapshot_text(effects: &[Value]) -> String {
    effects
        .iter()
        .filter_map(|effect| effect.get("snapshot").and_then(Value::as_str))
        .next_back()
        .expect("a snapshot")
        .to_string()
}

/// docs/adr/0113, D4, and docs/adr/0117, D6: a fence of the incarnation a request was accepted
/// under ends it with its outcome unknown (`error.communication`, SCE_MESH.md section 16.7
/// row 20), on which the page's document gives the request up, and a request after the node
/// joined anew is answered. Red if `link_event` drops a fence, or reads its envelopes as
/// anything but what the node let go of.
#[test]
fn a_fence_ends_the_request_it_held_and_the_next_is_answered() {
    let mut page = started(&settings()).expect("the page's machine");
    page.woken(1_000);
    let lost = sent(&effects(&page.raise("look", "", 1_010)));
    assert_eq!(lost.len(), 1);
    let fenced = told(
        &mut page,
        json!({
            "tell": "fenced",
            "peer": SERVER,
            "envelopes": [STANDARD.encode(&lost[0])],
            "values": [BOARD],
        }),
        1_020,
    );
    assert_eq!(
        snapshot(&fenced),
        Some(json!({
            "configuration": ["watching", "idle"],
            "variables": { "answered": 0, "failed": 1, "seen": 0 },
            "truncated": false,
        }))
    );
    told(
        &mut page,
        json!({ "tell": "joined", "incarnation": "9" }),
        1_030,
    );
    let again = sent(&effects(&page.raise("look", "", 1_040)));
    assert_eq!(again.len(), 1, "the next request is sent");
    assert_ne!(again[0], lost[0], "the next request is another envelope");
    let answered = told(
        &mut page,
        json!({
            "tell": "arrived",
            "peer": SERVER,
            "envelope": STANDARD.encode(reply_to(&again[0])),
            "mark": 2,
        }),
        1_050,
    );
    assert_eq!(
        snapshot(&answered).map(|snapshot| snapshot["variables"].clone()),
        Some(json!({ "answered": 1, "failed": 1, "seen": 0 }))
    );
}

/// docs/adr/0152, D6 and D7: the node presents each value by the record its settings give it,
/// and the machine reads it by its binding's, so a node whose settings list another value, or
/// none, is refused before the machine starts. Red if `Page::start` does not compare the two.
#[test]
fn a_node_whose_settings_subscribe_to_another_value_is_refused() {
    let mut other = settings();
    other["subscribed"] = json!([{ "value": "chat", "record": BOARD_RECORD }]);
    assert!(matches!(started(&other), Err(PageError::Settings(_))));
    let mut none = settings();
    none["subscribed"] = json!([]);
    assert!(matches!(started(&none), Err(PageError::Settings(_))));
    let mut elsewhere = settings();
    elsewhere["server"] = json!("other");
    assert!(matches!(
        started(&elsewhere),
        Err(PageError::OtherServer { .. })
    ));
}

/// docs/adr/0117, D11: the machine is built under a session id drawn from the node's seed, a
/// UUID in the text a session id is written in, the same for one seed and another for another,
/// and none of the envelopes it sends carries that id as its own. Red if `Page::start` draws the
/// id from anything but the seed, or hands the endpoint a clock that draws it again.
/// docs/adr/0150, D6: the machine's incarnation is drawn from the node's seed with its id, the
/// same for one seed and another for another, and it is not the id's bytes. Red if
/// `Page::start` hands the build an incarnation drawn from anything but the seed.
#[test]
fn a_machine_is_built_under_an_incarnation_drawn_from_its_seed() {
    let (_, given, incarnation) =
        started_with_identity(&settings(), [7; 32]).expect("the page's machine");
    let (_, _, again) = started_with_identity(&settings(), [7; 32]).expect("the page's machine");
    let (_, _, other) = started_with_identity(&settings(), [8; 32]).expect("the page's machine");
    assert_eq!(incarnation, again, "one seed draws one incarnation");
    assert_ne!(incarnation, other, "another seed draws another");
    let text: String = incarnation
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_ne!(
        text,
        given.replace('-', ""),
        "the incarnation is not the id"
    );
}

#[test]
fn a_machine_is_built_under_a_session_id_drawn_from_its_seed() {
    let (mut page, given) = started_under(&settings(), [7; 32]).expect("the page's machine");
    let (_, again) = started_under(&settings(), [7; 32]).expect("the page's machine");
    let (_, other) = started_under(&settings(), [8; 32]).expect("the page's machine");
    assert_eq!(given, again, "one seed draws one id");
    assert_ne!(given, other, "another seed draws another");
    let groups: Vec<usize> = given.split('-').map(str::len).collect();
    assert_eq!(groups, [8, 4, 4, 4, 12], "a UUID's text: {given}");

    page.woken(1_000);
    let asked = effects(&page.raise("look", "", 1_010));
    let requests = sent(&asked);
    let request = Envelope::decode(&mut SceCursor::new(&requests[0])).expect("an envelope");
    let id: [u8; 16] = request.id.into();
    let text: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_ne!(
        text,
        given.replace('-', ""),
        "the first envelope carries the session's id"
    );
}
