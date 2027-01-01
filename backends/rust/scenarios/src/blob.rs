// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0153: how a machine holds a reference to a blob to the bound of each
//! place it stands in (D7), `blob_album` of
//! `sce-build/tests/fixtures/blob_machine/`, and how the references a saved
//! state reaches are listed, each under what holds it (D4), and pass the door its
//! host opened where they cross from one session to another (D3), `blob_shelf` of
//! the same directory, and to a host and back from it, `blob_print`, below the record
//! of a form among it, `blob_form` (docs/adr/0150, D4). They are fixtures of the Rust lane alone, the lane that serves
//! a reference ([`crate::checks`] says how such a machine is held to what it
//! does): `tests/blob.rs` runs each check as a test of its name, and the wasm32
//! module runs each by its name.

use std::collections::BTreeMap;
use std::mem::MaybeUninit;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::saved_state::{
    blobs_reached, BlobHolder, BlobName, BlobPaths, NamedBlob, PersistentPolicy, StateRefusal,
};
use sce_rust_runtime::{BlobDoor, BlobInTransit, BlobRef, Engine, StatePolicy};
use serde_json::{json, Value};

use crate::checks::{ask, held, save, send, Checks, INCARNATION, SESSION_ID};
use crate::integration::static_datamodel::blob_album_sm::BlobAlbumPolicy as Policy;
use crate::integration::static_datamodel::blob_form_sm::{
    BlobFormHostInvokers, BlobFormPolicy as Form, BlobFormPostRequest as Posted,
    BlobFormPostResult as Response, BlobFormSceHostHttpExchangeInvoker,
};
use crate::integration::static_datamodel::blob_print_sm::{
    BlobPrintHostInvokers, BlobPrintPolicy as Print, BlobPrintPrintRequest as Asked,
    BlobPrintPrintResult as Answered, BlobPrintXSceHostInvoker,
};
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

/// How a reference names its blob: by its handle, or in transit by the blob.
fn named(name: BlobName<'_>) -> String {
    match name {
        BlobName::Handle { handle, .. } => handle.to_string(),
        BlobName::InTransit(blob) => format!("{} bytes of {}", blob.size, blob.sha256),
    }
}

/// What the state of `engine` reaches, in its order: each name behind what
/// holds it, the session's id, and the place of a send it keeps waiting.
fn reached<P: PersistentPolicy>(engine: &Engine<P>) -> Vec<String> {
    let mut found = Vec::new();
    blobs_reached(P::BLOBS, &save(engine), &mut |holder, name| {
        let name = named(name);
        found.push(match holder {
            BlobHolder::Session(session) => format!("{session}: {name}"),
            BlobHolder::Waiting { session, at, .. } => format!("{session}, send {at}: {name}"),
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
    let events = BlobPaths::of_events(Shelf::BLOBS);
    let of = |event: &str, data: &str| {
        let mut found = Vec::new();
        events.each(event, data, &mut |name| found.push(named(name)));
        found
    };
    let shown = json!({ "cover": grant("blob:cover") }).to_string();
    assert_eq!(of("shelf.shown", &shown), ["blob:cover"]);
    assert!(of("shelf.shown", "no JSON").is_empty());
    assert!(of("shelf.hide", &shown).is_empty());
    assert!(Shelf::BLOBS.any() && events.any());
    // The same places say where a host writes a reference for another holder.
    let passed = events.renamed("shelf.shown", &shown, &mut |name| {
        assert_eq!(named(name), "blob:cover");
        Some(NamedBlob::nothing())
    });
    assert!(of("shelf.shown", &passed.expect("one was renamed")).is_empty());
    let kept = events.renamed("shelf.shown", &shown, &mut |_| None);
    assert_eq!(kept, None);
}

/// What a host knows of the blobs its sessions hold: each grant by its session and
/// its handle, and which blobs crossed. A session it gives a blob to holds it by
/// `blob:<session>` and the blob's digest.
#[derive(Default)]
pub struct Ledger {
    grants: Mutex<BTreeMap<(String, String), BlobInTransit>>,
    crossed: Mutex<Vec<BlobInTransit>>,
    brought: Mutex<Vec<(String, BlobInTransit)>>,
}

impl Ledger {
    /// Give `session` the blob `sha256`, of 7 bytes, by `handle`.
    fn give(&self, session: &str, handle: &str, sha256: &str) {
        let blob = BlobInTransit {
            size: 7,
            sha256: sha256.to_string(),
        };
        let grant = (session.to_string(), handle.to_string());
        self.grants.lock().expect("the grants").insert(grant, blob);
    }

    fn end(&self, session: &str, handle: &str) {
        let grant = (session.to_string(), handle.to_string());
        self.grants.lock().expect("the grants").remove(&grant);
    }
}

impl BlobDoor for Ledger {
    fn held(&self, session: &str, handle: &str) -> Option<BlobInTransit> {
        let grant = (session.to_string(), handle.to_string());
        let blob = self
            .grants
            .lock()
            .expect("the grants")
            .get(&grant)
            .cloned()?;
        let mut crossed = self.crossed.lock().expect("what crossed");
        crossed.push(blob.clone());
        Some(blob)
    }

    fn take(&self, session: &str, blob: &BlobInTransit) -> Option<String> {
        let crossed = self.crossed.lock().expect("what crossed");
        crossed.contains(blob).then(|| {
            let handle = format!("blob:{session}:{}", blob.sha256);
            let grant = (session.to_string(), handle.clone());
            let mut grants = self.grants.lock().expect("the grants");
            grants.insert(grant, blob.clone());
            let mut brought = self.brought.lock().expect("what a host brought");
            brought.retain(|(owed, held)| owed != session || held != blob);
            handle
        })
    }

    fn brought(&self, session: &str, blob: &BlobInTransit) {
        self.crossed
            .lock()
            .expect("what crossed")
            .push(blob.clone());
        let owed = (session.to_string(), blob.clone());
        self.brought.lock().expect("what a host brought").push(owed);
    }

    fn usage(&self, session: &str, more: Option<&BlobInTransit>) -> u64 {
        let grants = self.grants.lock().expect("the grants");
        let brought = self.brought.lock().expect("what a host brought");
        let held = grants.iter().map(|((holder, _), blob)| (holder, blob));
        let owed = brought.iter().map(|(holder, blob)| (holder, blob));
        let of_session: BTreeMap<&str, u64> = held
            .chain(owed)
            .filter(|(holder, _)| *holder == session)
            .map(|(_, blob)| blob)
            .chain(more)
            .map(|blob| (blob.sha256.as_str(), blob.size))
            .collect();
        of_session.values().sum()
    }

    fn release(&self, session: &str, blob: &BlobInTransit) -> bool {
        let mut grants = self.grants.lock().expect("the grants");
        let before = grants.len();
        grants.retain(|(holder, _), held| holder != session || held != blob);
        grants.len() < before
    }
}

/// A shelf whose references pass a door that gave its session `blob:cover`, a name
/// of the blob `sea`.
fn shelf_with_a_door() -> (Box<Engine<Shelf>>, Arc<Ledger>) {
    let ledger = Arc::new(Ledger::default());
    ledger.give(SESSION_ID, "blob:cover", "sea");
    let mut engine = shelf();
    engine.open_blob_door(ledger.clone());
    (engine, ledger)
}

/// Put the reference `cover` on the shelf and nothing else.
fn put_cover(engine: &mut Engine<Shelf>, cover: &Value) {
    let put = json!({ "cover": cover, "item": null, "photos": [], "fact": null });
    send(engine, "shelf.put", &put.to_string());
}

/// How many errors the shelf was told of.
fn errors(engine: &Engine<Shelf>) -> Value {
    held(engine)["errors"].clone()
}

/// A reference in transit to the blob `sha256` of 7 bytes.
fn in_transit(sha256: &str) -> Value {
    json!({ "handle": "", "size": "7", "sha256": sha256, "media_type": "", "name": "" })
}

/// A reference a session sends a child names the blob by the child's own handle
/// there, whether the session's document sent it or it was forwarded: the handle the
/// sender holds it by is no other session's.
pub fn a_reference_crosses_to_a_child_under_the_childs_own_handle() {
    let (mut engine, _) = shelf_with_a_door();
    put_cover(&mut engine, &grant("blob:cover"));
    ask(&mut engine, "shelf.lend");
    ask(&mut engine, "shelf.hand");
    let listed = reached(&engine);
    let childs = |sha256: &str| {
        let (child, handle) = listed[1].split_once(": ").expect("a name");
        assert_ne!(child, SESSION_ID);
        assert_eq!(handle, format!("blob:{child}:{sha256}"));
    };
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert_eq!(listed[0], format!("{SESSION_ID}: blob:cover"));
    childs("sea");

    // What a child is forwarded is what arrived, and not what the shelf made of it.
    send(
        &mut engine,
        "shelf.shown",
        &json!({ "cover": in_transit("sea") }).to_string(),
    );
    assert_eq!(reached(&engine), listed);
}

/// A reference a waiting send carries is in transit: it names the blob whatever
/// becomes of the handle its sender held it by, and is the sender's own again when it
/// is taken.
pub fn a_waiting_send_names_the_blob_and_no_handle() {
    let (mut engine, ledger) = shelf_with_a_door();
    put_cover(&mut engine, &grant("blob:cover"));
    ask(&mut engine, "shelf.show");
    put_cover(&mut engine, &Value::Null);
    ledger.end(SESSION_ID, "blob:cover");
    assert_eq!(
        reached(&engine),
        [format!("{SESSION_ID}, send 0: 7 bytes of sea")]
    );
    assert_eq!(errors(&engine), json!(0));
}

/// A send that carries a reference to a blob its session holds no grant of is not
/// made: `error.execution` is raised and nothing waits.
pub fn a_reference_of_no_grant_is_not_sent() {
    let (mut engine, ledger) = shelf_with_a_door();
    put_cover(&mut engine, &grant("blob:cover"));
    ledger.end(SESSION_ID, "blob:cover");
    ask(&mut engine, "shelf.show");
    assert_eq!(errors(&engine), json!(1));
    assert_eq!(reached(&engine), [format!("{SESSION_ID}: blob:cover")]);
}

/// A delivery that names a blob by a handle its session does not hold, or a blob
/// nothing says crossed, is refused whole; one in transit is taken under the handle
/// the session is given.
pub fn a_delivery_names_no_blob_its_session_was_not_given() {
    let (mut engine, ledger) = shelf_with_a_door();
    ledger.give("another", "blob:theirs", "sky");
    put_cover(&mut engine, &grant("blob:theirs"));
    assert_eq!(errors(&engine), json!(1));
    put_cover(&mut engine, &in_transit("sky"));
    assert_eq!(errors(&engine), json!(2));
    assert!(reached(&engine).is_empty());

    assert!(ledger.held("another", "blob:theirs").is_some());
    put_cover(&mut engine, &in_transit("sky"));
    assert_eq!(errors(&engine), json!(2));
    assert_eq!(
        reached(&engine),
        [format!("{SESSION_ID}: blob:{SESSION_ID}:sky")]
    );
}

/// What a host was asked, in order: each start's token and its request.
type Starts = Arc<Mutex<Vec<(u64, Asked)>>>;

/// A host that prints later: it keeps what it was asked.
struct Press(Starts);

impl BlobPrintXSceHostInvoker for Press {
    fn start_print(&mut self, request: Asked, token: u64) -> Option<Answered> {
        self.0.lock().expect("the starts").push((token, request));
        None
    }

    fn cancel_print(&mut self, _token: u64) {}
}

/// The policy of a machine that has a photo printed written into `slot`, as a host
/// builds it.
fn built_print(slot: &mut MaybeUninit<Print>) -> Result<&mut Print, StateRefusal> {
    Ok(
        Print::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine that holds the photo `sea` by `blob:sea`, its references through
/// the door of the ledger, and what its host is asked.
fn print_with_a_door() -> (Box<Engine<Print>>, Arc<Ledger>, Starts) {
    let (ledger, starts) = (Arc::new(Ledger::default()), Starts::default());
    ledger.give(SESSION_ID, "blob:sea", "sea");
    let mut engine = Engine::new_boxed_with(built_print)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    engine.register_invoker_of_x_sce_host(Press(Arc::clone(&starts)));
    engine.open_blob_door(ledger.clone());
    assert!(engine.initialize().is_ok(), "the machine starts");
    let photo = json!({ "photo": {
        "handle": "blob:sea", "size": "7", "sha256": "", "media_type": "image/png",
        "name": "sea.png",
    } });
    send(&mut engine, "photo.put", &photo.to_string());
    (engine, ledger, starts)
}

/// The blob `sha256`, of 7 bytes.
fn seven_bytes_of(sha256: &str) -> BlobInTransit {
    BlobInTransit {
        size: 7,
        sha256: sha256.to_string(),
    }
}

/// A host is asked with the blob itself and no handle of the session's, and with
/// nothing for a reference no `<param>` gives; the state holds the blob while the
/// invocation runs. The reference it answers with is the session's own once it is
/// taken, under a handle of its own.
pub fn a_host_is_asked_with_a_blob_in_transit_and_answers_with_one() {
    let (mut engine, ledger, starts) = print_with_a_door();
    ask(&mut engine, "print.start");
    let (token, asked) = starts.lock().expect("the starts").pop().expect("a start");
    assert_eq!(
        asked.photo,
        BlobRef::in_transit(seven_bytes_of("sea"), "image/png", "sea.png")
    );
    assert!(asked.back.names_nothing(), "{:?}", asked.back);
    assert_eq!((asked.copies, asked.title.as_str()), (2, "the sea"));
    assert_eq!(
        reached(&engine),
        [
            format!("{SESSION_ID}: blob:sea"),
            format!("{SESSION_ID}: 7 bytes of sea"),
        ]
    );

    let made = seven_bytes_of("print");
    assert!(ledger.take(SESSION_ID, &made).is_none(), "nothing made it");
    let answer = Answered {
        print: BlobRef::in_transit(made, "application/pdf", "sea.pdf"),
        pages: 3,
    };
    assert!(engine.complete_invoke_print(token, answer));
    crate::settle(&mut engine);
    let now = held(&engine);
    assert_eq!((&now["pages"], &now["errors"]), (&json!(3), &json!(0)));
    assert_eq!(now["print"]["name"], json!("sea.pdf"));
    assert_eq!(
        reached(&engine),
        [
            format!("{SESSION_ID}: blob:sea"),
            format!("{SESSION_ID}: blob:{SESSION_ID}:print"),
        ]
    );
}

/// A photo the session holds no grant of is asked of no host: `error.execution` is
/// raised where the invocation would start.
pub fn a_host_is_not_asked_with_a_blob_the_session_does_not_hold() {
    let (mut engine, ledger, starts) = print_with_a_door();
    ledger.end(SESSION_ID, "blob:sea");
    ask(&mut engine, "print.start");
    assert!(starts.lock().expect("the starts").is_empty());
    assert_eq!(held(&engine)["errors"], json!(1));
}

/// What the exchange of a form was asked, in order.
type Posts = Arc<Mutex<Vec<Posted>>>;

/// A host that answers later: it keeps what it was asked.
struct Post(Posts);

impl BlobFormSceHostHttpExchangeInvoker for Post {
    fn start_post(&mut self, request: Posted, _token: u64) -> Option<Response> {
        self.0.lock().expect("the posts").push(request);
        None
    }

    fn cancel_post(&mut self, _token: u64) {}
}

fn built_form(slot: &mut MaybeUninit<Form>) -> Result<&mut Form, StateRefusal> {
    Ok(
        Form::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
            .expect("the session id is an Nmtoken"),
    )
}

/// A started machine that holds a form of two photos, `sea` by `blob:sea` and
/// `page` by `blob:page`, its references through the door of the ledger, and what
/// its host is asked.
fn form_with_a_door() -> (Box<Engine<Form>>, Arc<Ledger>, Posts) {
    let (ledger, posts) = (Arc::new(Ledger::default()), Posts::default());
    ledger.give(SESSION_ID, "blob:sea", "sea");
    ledger.give(SESSION_ID, "blob:page", "page");
    let mut engine = Engine::new_boxed_with(built_form)
        .unwrap_or_else(|refusal| panic!("the machine is built: {refusal}"));
    engine.register_invoker_of_sce_host_http_exchange(Post(Arc::clone(&posts)));
    engine.open_blob_door(ledger.clone());
    assert!(engine.initialize().is_ok(), "the machine starts");
    let form = json!({ "upload": {
        "title": "the sea", "copies": 2, "photo": grant("blob:sea"),
        "pages": [grant("blob:page")],
    } });
    send(&mut engine, "form.put", &form.to_string());
    (engine, ledger, posts)
}

/// The form of an exchange is handed to its host as the record's JSON, each of its
/// photos in transit at every depth, with what the build says each part is; the
/// state names them while the exchange runs.
pub fn a_form_names_its_blobs_in_transit() {
    let (mut engine, _, posts) = form_with_a_door();
    ask(&mut engine, "form.send");
    let asked = posts.lock().expect("the posts").pop().expect("a start");
    assert_eq!(
        asked.form_parts.as_str(),
        "title=text;copies=text;photo=blob;pages=blobs"
    );
    let handed: Value = serde_json::from_str(asked.form.as_str()).expect("a record is JSON");
    assert_eq!(
        (&handed["title"], &handed["copies"]),
        (&json!("the sea"), &json!(2))
    );
    for (photo, sha256) in [(&handed["photo"], "sea"), (&handed["pages"][0], "page")] {
        assert_eq!(
            (&photo["handle"], &photo["sha256"]),
            (&json!(""), &json!(sha256))
        );
    }
    assert!(asked.body_blob.names_nothing());
    assert_eq!(
        reached(&engine),
        [
            format!("{SESSION_ID}: blob:sea"),
            format!("{SESSION_ID}: blob:page"),
            format!("{SESSION_ID}: 7 bytes of sea"),
            format!("{SESSION_ID}: 7 bytes of page"),
        ]
    );
}

/// A form that holds a photo the session has no grant of is asked of no host:
/// `error.execution` is raised where the exchange would start.
pub fn a_form_is_not_sent_with_a_blob_the_session_does_not_hold() {
    let (mut engine, ledger, posts) = form_with_a_door();
    ledger.end(SESSION_ID, "blob:page");
    ask(&mut engine, "form.send");
    assert!(posts.lock().expect("the posts").is_empty());
    assert_eq!(held(&engine)["errors"], json!(1));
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
        (
            "a_reference_crosses_to_a_child_under_the_childs_own_handle",
            a_reference_crosses_to_a_child_under_the_childs_own_handle as fn(),
        ),
        (
            "a_waiting_send_names_the_blob_and_no_handle",
            a_waiting_send_names_the_blob_and_no_handle as fn(),
        ),
        (
            "a_reference_of_no_grant_is_not_sent",
            a_reference_of_no_grant_is_not_sent as fn(),
        ),
        (
            "a_delivery_names_no_blob_its_session_was_not_given",
            a_delivery_names_no_blob_its_session_was_not_given as fn(),
        ),
        (
            "a_host_is_asked_with_a_blob_in_transit_and_answers_with_one",
            a_host_is_asked_with_a_blob_in_transit_and_answers_with_one as fn(),
        ),
        (
            "a_host_is_not_asked_with_a_blob_the_session_does_not_hold",
            a_host_is_not_asked_with_a_blob_the_session_does_not_hold as fn(),
        ),
        (
            "a_form_names_its_blobs_in_transit",
            a_form_names_its_blobs_in_transit as fn(),
        ),
        (
            "a_form_is_not_sent_with_a_blob_the_session_does_not_hold",
            a_form_is_not_sent_with_a_blob_the_session_does_not_hold as fn(),
        ),
    ],
);
