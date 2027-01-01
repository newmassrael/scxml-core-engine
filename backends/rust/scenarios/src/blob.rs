// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0153, step 4 of its order of work: how a machine holds a reference
//! to a blob to the bound of each place it stands in, `blob_album` of
//! `sce-build/tests/fixtures/blob_machine/`. It is a fixture of the Rust lane
//! alone, the lane that serves a reference ([`crate::checks`] says how such a
//! machine is held to what it does): `tests/blob.rs` runs each check as a test
//! of its name, and the wasm32 module runs each by its name.

use std::mem::MaybeUninit;

use sce_rust_runtime::saved_state::StateRefusal;
use sce_rust_runtime::Engine;
use serde_json::{json, Value};

use crate::checks::{ask, held, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::blob_album_sm::BlobAlbumPolicy as Policy;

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

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the machine whose references to blobs stand in places of two bounds",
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
    ],
);
