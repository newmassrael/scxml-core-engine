// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0153, step 4 of its order of work: how a machine holds a reference
//! to a blob to the bound of each place it stands in (D7), `blob_album` of
//! `sce-build/tests/fixtures/blob_machine/`, and how the references a saved
//! state reaches are listed, each under what holds it (D4), `blob_shelf` of the
//! same directory. They are fixtures of the Rust lane alone, the lane that serves
//! a reference ([`crate::checks`] says how such a machine is held to what it
//! does): `tests/blob.rs` runs each check as a test of its name, and the wasm32
//! module runs each by its name.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{
    blobs_of_event, blobs_reached, BlobHolder, PersistentPolicy, StateRefusal,
};
use sce_rust_runtime::Engine;
use serde_json::{json, Value};

use crate::checks::{ask, held, save, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::blob_album_sm::BlobAlbumPolicy as Policy;
use crate::integration::static_datamodel::blob_shelf_sm::BlobShelfPolicy as Shelf;

/// The policy written into `slot`, as a host builds it.
fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, StateRefusal> {
    Ok(
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started album that holds no photo.
fn started() -> Box<Engine<Policy>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// A reference to a blob of `size` bytes.
fn photo(size: u64) -> Value {
    json!({
        "handle": "blob:00112233445566778899aabbccddeeff",
        "size": size.to_string(),
        "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
        "media_type": "image/png",
        "name": "sea.png",
    })
}

/// A delivery of a photo of `size` bytes, which replaces none.
fn added(size: u64) -> Value {
    json!({ "photo": photo(size), "before": null, "others": [] })
}

fn add(engine: &mut Engine<Policy>, delivery: &Value) {
    send(engine, "photo.added", &delivery.to_string());
}

/// The variables `names` of what the machine holds, in their order.
fn of(engine: &Engine<Policy>, names: &[&str]) -> Value {
    let now = held(engine);
    names.iter().map(|name| now[*name].clone()).collect()
}

/// A reference whose blob is past the bound of the place an assignment writes is
/// not taken: the place keeps what it held, error.execution is raised and the
/// block ends. One at the bound is taken.
pub fn a_reference_past_the_bound_of_its_place_is_not_taken() {
    let mut engine = started();
    assert_eq!(of(&engine, &["most"]), json!([1000]));

    add(&mut engine, &added(100));
    ask(&mut engine, "cover.chosen");
    let counted = ["added", "chosen", "seen", "errors"];
    assert_eq!(of(&engine, &counted), json!([1, 1, "100", 0]));
    let cover = of(&engine, &["cover"]);

    add(&mut engine, &added(101));
    ask(&mut engine, "cover.chosen");
    assert_eq!(of(&engine, &counted), json!([2, 1, "100", 1]));
    assert_eq!(of(&engine, &["cover"]), cover);
}

/// An absent reference names no blob, so no bound refuses it.
pub fn an_absent_reference_is_taken() {
    let mut engine = started();
    ask(&mut engine, "cover.chosen");
    assert_eq!(
        of(&engine, &["cover", "chosen", "seen", "errors"]),
        json!([null, 1, "0", 0])
    );
}

/// A delivery that names a blob past the bound of its field is refused whole, in
/// a field, in one that may be absent and in a list alike.
pub fn a_delivery_that_names_a_blob_past_its_field_is_refused_whole() {
    let mut engine = started();
    let past = [
        json!({ "photo": photo(1001), "before": null, "others": [] }),
        json!({ "photo": photo(1), "before": photo(1001), "others": [] }),
        json!({ "photo": photo(1), "before": null, "others": [photo(1), photo(1001)] }),
    ];
    for (at, delivery) in past.iter().enumerate() {
        add(&mut engine, delivery);
        assert_eq!(
            of(&engine, &["photo", "added", "errors"]),
            json!([null, 0, at + 1]),
            "{delivery}"
        );
    }
    let whole = json!({
        "photo": photo(1000), "before": photo(1000), "others": [photo(1000), photo(1000)],
    });
    add(&mut engine, &whole);
    assert_eq!(of(&engine, &["added", "errors"]), json!([1, past.len()]));
}

/// The policy of a shelf written into `slot`, as a host builds it.
fn built_shelf(slot: &mut MaybeUninit<Shelf>) -> Result<&mut Shelf, StateRefusal> {
    Ok(
        Shelf::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started shelf that holds nothing.
fn shelf() -> Box<Engine<Shelf>> {
    let mut engine = Engine::new_boxed_with(built_shelf)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// A reference whose handle is `handle`, which names nothing where it is empty.
fn grant(handle: &str) -> Value {
    json!({
        "handle": handle, "size": "1", "sha256": "", "media_type": "", "name": "",
    })
}

/// What the state of `engine` reaches, in its order: each handle behind what
/// holds it, the session's id, and the event of a send it keeps waiting.
fn reached(engine: &Engine<Shelf>) -> Vec<String> {
    let mut found = Vec::new();
    blobs_reached::<Shelf>(&save(engine), &mut |holder, handle| {
        found.push(match holder {
            BlobHolder::Session(session) => format!("{session}: {handle}"),
            BlobHolder::Waiting { session, at, .. } => format!("{session}, send {at}: {handle}"),
        });
    });
    found
}

/// A delivery that puts a photo everywhere the shelf keeps one.
fn full() -> Value {
    json!({
        "cover": grant("blob:cover"),
        "item": {
            "title": "sea", "photo": grant("blob:item"), "more": [grant("blob:more")],
        },
        "photos": [grant("blob:first"), grant("blob:second")],
        "fact": {
            "kind": "pictured", "title": "sky", "photo": grant("blob:fact"), "more": [],
        },
    })
}

/// Every reference a state holds is listed, at each depth a type holds one at, and
/// one taken out of the state is listed no more. A reference that names nothing is
/// none.
pub fn a_state_lists_every_blob_its_variables_reach() {
    let mut engine = shelf();
    assert!(reached(&engine).is_empty());
    send(&mut engine, "shelf.put", &full().to_string());
    let own = |handles: &[&str]| -> Vec<String> {
        handles
            .iter()
            .map(|handle| format!("{SESSION_ID}: blob:{handle}"))
            .collect()
    };
    assert_eq!(
        reached(&engine),
        own(&["cover", "item", "more", "first", "second", "first", "second", "fact"])
    );

    let less = json!({
        "cover": grant(""), "item": null, "photos": [grant("blob:second")],
        "fact": { "kind": "noted", "text": "gone" },
    });
    send(&mut engine, "shelf.put", &less.to_string());
    assert_eq!(reached(&engine), own(&["second", "second"]));

    let none = json!({ "cover": null, "item": null, "photos": [], "fact": null });
    send(&mut engine, "shelf.put", &none.to_string());
    assert!(reached(&engine).is_empty());
}

/// A delayed send the state keeps waiting holds the reference it carries itself,
/// until it is cancelled.
pub fn a_waiting_send_lists_the_blob_it_carries() {
    let mut engine = shelf();
    let cover = json!({
        "cover": grant("blob:cover"), "item": null, "photos": [], "fact": null,
    });
    send(&mut engine, "shelf.put", &cover.to_string());
    ask(&mut engine, "shelf.show");
    let none = json!({ "cover": null, "item": null, "photos": [], "fact": null });
    send(&mut engine, "shelf.put", &none.to_string());
    assert_eq!(
        reached(&engine),
        [format!("{SESSION_ID}, send 0: blob:cover")]
    );
    ask(&mut engine, "shelf.hide");
    assert!(reached(&engine).is_empty());
}

/// A child session's state lists its own references under its own id, and ends
/// with it.
pub fn a_child_lists_the_blob_it_holds_under_its_own_session() {
    let mut engine = shelf();
    let cover = json!({
        "cover": grant("blob:cover"), "item": null, "photos": [], "fact": null,
    });
    send(&mut engine, "shelf.put", &cover.to_string());
    ask(&mut engine, "shelf.lend");
    assert_eq!(reached(&engine).len(), 1);
    ask(&mut engine, "shelf.hand");
    let listed = reached(&engine);
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(listed[0], format!("{SESSION_ID}: blob:cover"));
    assert!(
        listed[1].starts_with(&format!("{SESSION_ID}.")) && listed[1].ends_with(": blob:cover"),
        "{listed:?}"
    );
    ask(&mut engine, "shelf.back");
    assert_eq!(reached(&engine).len(), 1);
}

/// The data of one event is listed alone, as of a reply a host keeps for a request
/// that is repeated; data no machine takes, and an event of no schema, list none.
pub fn the_data_of_an_event_lists_the_blobs_it_names() {
    let of = |event: &str, data: &str| {
        let mut found = Vec::new();
        blobs_of_event::<Shelf>(event, data, &mut |handle| found.push(handle.to_string()));
        found
    };
    let shown = json!({ "cover": grant("blob:cover") }).to_string();
    assert_eq!(of("shelf.shown", &shown), ["blob:cover"]);
    assert!(of("shelf.shown", "no JSON").is_empty());
    assert!(of("shelf.hide", &shown).is_empty());
    assert!(Shelf::BLOBS.any());
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the machines that hold references to blobs",
    &[
        (
            "a_reference_past_the_bound_of_its_place_is_not_taken",
            a_reference_past_the_bound_of_its_place_is_not_taken as fn(),
        ),
        (
            "an_absent_reference_is_taken",
            an_absent_reference_is_taken as fn(),
        ),
        (
            "a_delivery_that_names_a_blob_past_its_field_is_refused_whole",
            a_delivery_that_names_a_blob_past_its_field_is_refused_whole as fn(),
        ),
        (
            "a_state_lists_every_blob_its_variables_reach",
            a_state_lists_every_blob_its_variables_reach as fn(),
        ),
        (
            "a_waiting_send_lists_the_blob_it_carries",
            a_waiting_send_lists_the_blob_it_carries as fn(),
        ),
        (
            "a_child_lists_the_blob_it_holds_under_its_own_session",
            a_child_lists_the_blob_it_holds_under_its_own_session as fn(),
        ),
        (
            "the_data_of_an_event_lists_the_blobs_it_names",
            the_data_of_an_event_lists_the_blobs_it_names as fn(),
        ),
    ],
);
