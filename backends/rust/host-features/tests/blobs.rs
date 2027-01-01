// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The blobs of a session as its host serves them (docs/SCE_HOST_FEATURES.md,
// section 18; docs/adr/0150, D2 and D3; docs/adr/0153): put, read and
// released, sent as the body of an exchange and made of its response, against a
// scripted server and the store the sessions are kept in.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

use sce_rust_crypto::blobs::{Blobs, Declared, HandleKey, Leases};
use sce_rust_crypto::keyring::{Keyring, MemoryKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_host_features::{
    Answer, ExchangePolicy, ExchangeStore, HostBlobs, HttpRequest, HttpResponse, Invocation,
    MemoryStore, NamedBounds, Outcome, Params, RandomSource, Reading, ReferenceHost, RequestBody,
    ResponseBody, ScriptedClock, ScriptedRandom, Transport, TransportFailure, BLOB_PUT, BLOB_READ,
    BLOB_RELEASE, HTTP_EXCHANGE,
};
use sce_rust_runtime::{BlobDoor, BlobInTransit, BlobRef, SessionBlobs};
use sce_rust_session_store::blob::{invocation, named_by, Holder, HolderKind, CHUNK_BYTES};
use sce_rust_session_store::BlobStore;
use serde_json::{json, Value};

/// 2026-01-01T00:00:00Z, the time the scripted clock starts at.
const START_MS: i64 = 1_767_225_600_000;
const NOW_MS: u64 = START_MS as u64;
const SESSION: &str = "session-1";
/// The most bytes the blobs of one session of these hosts may have.
const BLOB_BYTES: u64 = 4 << 20;
/// The most bytes of a response these hosts stream into a blob.
const STREAM_BYTES: usize = 3 << 20;

/// What the server answers a request.
enum Step {
    /// `status`, with a body it sends in pieces of 64 KiB.
    Answer(u16, Vec<u8>),
    /// The same, lost once half of it was sent.
    Lose(Vec<u8>),
}

/// A request as the server read it, its body from wherever it came.
struct Seen {
    request: HttpRequest,
    length: Option<u64>,
    body: Vec<u8>,
}

#[derive(Default)]
struct Server {
    seen: Vec<Seen>,
    script: VecDeque<Step>,
}

/// The wire to the server, which streams unless it is told not to.
struct Wire {
    server: Arc<Mutex<Server>>,
    streams: bool,
}

impl Transport for Wire {
    fn exchange(&mut self, request: &HttpRequest) -> Answer {
        self.carry(request, None, None)
    }

    fn exchange_streaming(
        &mut self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Option<Answer> {
        self.streams.then(|| self.carry(request, body, into))
    }
}

impl Wire {
    fn carry(
        &self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Answer {
        let mut server = self.server.lock().expect("the server");
        let mut seen = Seen {
            request: request.clone(),
            length: body.as_ref().map(|body| body.length()),
            body: request.body.clone().into_bytes(),
        };
        let mut ended = false;
        if let Some(body) = body {
            loop {
                match body.next_piece() {
                    Ok(Some(piece)) => seen.body.extend_from_slice(&piece),
                    Ok(None) => break,
                    Err(_) => {
                        ended = true;
                        break;
                    }
                }
            }
        }
        server.seen.push(seen);
        if ended {
            return Err(TransportFailure::Network);
        }
        let (status, mut body, lost) = match server.script.pop_front().expect("a scripted answer") {
            Step::Answer(status, body) => (status, body, false),
            Step::Lose(mut body) => {
                body.truncate(body.len() / 2);
                (200, body, true)
            }
        };
        if let Some(into) = into {
            for piece in body.chunks(1 << 16) {
                if into.take(piece).is_err() {
                    return Err(TransportFailure::Network);
                }
            }
            body.clear();
        }
        if lost {
            return Err(TransportFailure::Network);
        }
        Ok(Some(HttpResponse {
            status,
            headers: vec![("Content-Type".to_string(), "image/png".to_string())],
            body,
        }))
    }
}

/// What the engine's door knows of the blobs of each session: the digest and the
/// size of each it holds.
#[derive(Default)]
struct Door(Mutex<BTreeMap<(String, String), u64>>);

impl BlobDoor for Door {
    fn held(&self, _: &str, _: &str) -> Option<BlobInTransit> {
        None
    }

    fn take(&self, _: &str, _: &BlobInTransit) -> Option<String> {
        None
    }

    fn brought(&self, session: &str, blob: &BlobInTransit) {
        self.0
            .lock()
            .expect("the door")
            .insert((session.to_string(), blob.sha256.clone()), blob.size);
    }

    fn usage(&self, session: &str, more: Option<&BlobInTransit>) -> u64 {
        let mut held = self.0.lock().expect("the door").clone();
        if let Some(more) = more {
            held.insert((session.to_string(), more.sha256.clone()), more.size);
        }
        held.iter()
            .filter(|((of, _), _)| of == session)
            .map(|(_, size)| size)
            .sum()
    }

    fn release(&self, session: &str, blob: &BlobInTransit) -> bool {
        let held = (session.to_string(), blob.sha256.clone());
        self.0.lock().expect("the door").remove(&held).is_some()
    }
}

/// What the processes of one test share: the server, the store, the key store, the
/// clock and the door of the session's engine.
struct World {
    server: Arc<Mutex<Server>>,
    store: Arc<MemoryStore>,
    keys: MemoryKeys,
    clock: Arc<Mutex<ScriptedClock>>,
    door: Arc<Door>,
    blobs: Arc<HostBlobs>,
}

impl World {
    fn new() -> Self {
        let store = Arc::new(MemoryStore::new());
        let clock = ScriptedClock {
            reading: Some(Reading {
                utc_ms: START_MS,
                monotonic_ms: 0,
            }),
            ..ScriptedClock::new()
        };
        let leases = Leases {
            upload_ms: 60_000,
            grant_ms: 60_000,
        };
        Self {
            server: Arc::default(),
            keys: MemoryKeys::new(),
            clock: Arc::new(Mutex::new(clock)),
            door: Arc::default(),
            blobs: Arc::new(Blobs::new(
                Arc::clone(&store) as Arc<dyn BlobStore>,
                HandleKey::new([9; 32]),
                leases,
            )),
            store,
        }
    }

    /// The host of one process, which has no blobs yet.
    fn bare(&self, streams: bool) -> ReferenceHost<Wire> {
        let wire = Wire {
            server: Arc::clone(&self.server),
            streams,
        };
        let mut host = ReferenceHost::new(Box::new(Arc::clone(&self.clock)), wire);
        host.set_exchange_store(Arc::clone(&self.store) as Arc<dyn ExchangeStore>);
        host.set_keyring(Keyring::new(
            Box::new(self.keys.clone()),
            Box::new(KeyEncryptionKey::new([7; 32])),
        ));
        host.set_exchange_policy(ExchangePolicy::new(60_000, 0).expect("a policy"));
        host.set_named_bounds(NamedBounds {
            http_stream_body: STREAM_BYTES,
            ..NamedBounds::LIBRARY
        });
        host
    }

    fn host(&self) -> ReferenceHost<Wire> {
        let mut host = self.bare(true);
        host.set_blobs(Arc::clone(&self.blobs), BLOB_BYTES);
        host
    }

    /// The answer of `host` to the start of `invoke` in the session, as the record it
    /// completes with. What it names is the session's to take in, as the engine has it.
    fn ask(
        &self,
        host: &mut ReferenceHost<Wire>,
        operation: &str,
        invoke: &str,
        params: &Params,
    ) -> Value {
        let blobs = SessionBlobs::new(Arc::clone(&self.door) as Arc<dyn BlobDoor>, SESSION);
        let outcome = host.start_holding(operation, &start(invoke), params, &blobs);
        let Some(Outcome::Done(answer)) = outcome else {
            panic!("not a completion: {outcome:?}")
        };
        let answer: Value = serde_json::from_str(&answer).expect("a record is JSON");
        for field in ["blob", "body_blob"] {
            if let Some(blob) = answer.get(field).and_then(|blob| named(blob).blob()) {
                self.door.brought(SESSION, &blob);
            }
        }
        answer
    }

    fn script(&self, steps: impl IntoIterator<Item = Step>) {
        self.server.lock().expect("the server").script.extend(steps);
    }

    /// The body of each request the server read.
    fn bodies(&self) -> Vec<Vec<u8>> {
        let server = self.server.lock().expect("the server");
        server.seen.iter().map(|seen| seen.body.clone()).collect()
    }

    /// A blob of `bytes` the session holds, as the engine hands a reference to it on.
    fn held(&self, bytes: &[u8]) -> BlobRef {
        let holder = Holder {
            kind: HolderKind::Session,
            id: SESSION,
        };
        let mut upload = self
            .blobs
            .upload(holder, bytes.len() as u64, NOW_MS)
            .expect("an upload");
        upload.write(bytes, NOW_MS).expect("its bytes");
        let made = upload
            .finish(Declared::default(), None, NOW_MS)
            .expect("a blob");
        let blob = BlobInTransit {
            size: made.size,
            sha256: named_by(&made.sha256),
        };
        self.door.brought(SESSION, &blob);
        BlobRef::in_transit(blob, "image/png", "sea.png")
    }

    /// The handles `kind` holds under `id`.
    fn grants(&self, kind: HolderKind, id: &str) -> Vec<String> {
        let rows = self
            .store
            .blob_grants_of(Holder { kind, id })
            .expect("the grants");
        rows.into_iter().map(|row| row.place.handle).collect()
    }

    /// The grants the invocation `invoke` has, as its own and as an uploader.
    fn of_invocation(&self, invoke: &str) -> (Vec<String>, Vec<String>) {
        let id = invocation(&start(invoke).identity());
        (
            self.grants(HolderKind::Invocation, &id),
            self.grants(HolderKind::Upload, &id),
        )
    }

    fn blobs_kept(&self) -> usize {
        self.store.blobs_after(None, 100).expect("the blobs").len()
    }

    /// Mark the blob `reference` names as one a chunk of which is gone.
    fn corrupt(&self, reference: &BlobRef) {
        let rows = self.store.blobs_after(None, 100).expect("the blobs");
        let row = rows
            .iter()
            .find(|row| named_by(&row.address) == reference.sha256)
            .expect("the blob");
        assert!(self.store.mark_corrupt(row.chunks).expect("the store"));
    }
}

/// The first start of `invoke` in the session.
fn start(invoke: &str) -> Invocation {
    Invocation::new(SESSION, invoke, 1).incarnated([0x11; 16])
}

fn named(blob: &Value) -> BlobRef {
    BlobRef::read(&blob.to_string()).expect("a reference")
}

fn bytes(length: usize) -> Vec<u8> {
    (0..length).map(|at| (at * 31 % 251) as u8).collect()
}

fn text(bytes: &[u8]) -> String {
    bytes.iter().copied().map(char::from).collect()
}

fn params(fields: &[(&str, &str)]) -> Params {
    fields
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

/// An exchange of `method`, sent again once after 100 ms, with `more` fields.
fn exchange(method: &str, more: &[(&str, &str)]) -> Params {
    let mut fields = params(&[
        ("method", method),
        ("url", "https://api.example.com/photos"),
        ("headers", ""),
        ("body", ""),
        ("retry_max", "1"),
        ("retry_initial_ms", "100"),
        ("retry_max_ms", "100"),
        ("retry_multiplier_milli", "1000"),
        ("idempotent", "true"),
        ("credential", ""),
        ("response_to_blob", "false"),
    ]);
    fields.extend(params(more));
    fields
}

fn put(bytes: &[u8]) -> Params {
    params(&[
        ("bytes", &text(bytes)),
        ("media_type", "image/png"),
        ("name", "sea.png"),
    ])
}

fn read(reference: &BlobRef, offset: u64, length: u32) -> Params {
    params(&[
        ("blob", &reference.wire()),
        ("offset", &offset.to_string()),
        ("length", &length.to_string()),
    ])
}

/// docs/adr/0150, D3: a response of more bytes than a record holds, and than a
/// chunk does, is streamed into a blob the completion names, whole, kept in chunks
/// of 2^20 bytes; its bytes stay with the invocation until the session's write, and
/// the upload's own grant is ended. One byte past the bound keeps nothing. Red if
/// the body is read into the record's bound, if the last chunk is lost, or if a
/// refused body leaves a grant behind.
#[test]
fn a_response_larger_than_a_record_streams_to_a_blob_within_its_bound() {
    let world = World::new();
    let mut host = world.host();
    let whole = bytes(STREAM_BYTES);
    let mut past = whole.clone();
    past.push(1);
    world.script([Step::Answer(200, whole.clone()), Step::Answer(200, past)]);
    let get = exchange("GET", &[("response_to_blob", "true")]);

    let answer = world.ask(&mut host, HTTP_EXCHANGE, "photo", &get);
    assert_eq!(answer["error"], "");
    assert_eq!(answer["status"], 200);
    assert_eq!(answer["body"], "");
    assert_eq!(answer["headers"], "content-type: image/png");
    let photo = named(&answer["body_blob"]);
    assert_eq!(photo.size, STREAM_BYTES as u64);
    assert_eq!((photo.media_type.as_str(), photo.name.as_str()), ("", ""));
    assert_eq!(
        world.of_invocation("photo"),
        (vec![photo.sha256.clone()], Vec::new())
    );
    let rows = world.store.blobs_after(None, 10).expect("the blobs");
    let chunks = world
        .store
        .chunk_digests(rows[0].chunks)
        .expect("its chunks");
    assert_eq!(chunks.len(), STREAM_BYTES / CHUNK_BYTES);
    let end = (STREAM_BYTES - 100) as u64;
    let last = world.ask(&mut host, BLOB_READ, "end", &read(&photo, end, 16_384));
    assert_eq!(last["bytes"], text(&whole[STREAM_BYTES - 100..]));

    let answer = world.ask(&mut host, HTTP_EXCHANGE, "larger", &get);
    assert_eq!(answer["error"], "response_too_large");
    assert_eq!(answer["attempts"], 1);
    assert!(named(&answer["body_blob"]).names_nothing());
    assert_eq!(world.of_invocation("larger"), (Vec::new(), Vec::new()));
    assert_eq!(world.blobs_kept(), 1);
}

/// docs/adr/0150, D2: a start a restore makes again is answered with the reference
/// the first start made, though its bytes are others now or the server would send
/// others: one blob is kept, and the exchange is sent once. Red if a repeat puts
/// what it is handed, or the kept result is read only after the request was sent
/// again.
#[test]
fn a_blob_put_repeated_under_one_identity_is_stored_once() {
    let world = World::new();
    let first = world.ask(&mut world.host(), BLOB_PUT, "keep", &put(b"first"));
    let blob = named(&first["blob"]);
    assert_eq!(first["error"], "");
    assert_eq!((blob.size, blob.media_type.as_str()), (5, "image/png"));
    assert_eq!((blob.name.as_str(), blob.handle.as_str()), ("sea.png", ""));
    for again in [b"first".as_slice(), b"other"] {
        let answer = world.ask(&mut world.host(), BLOB_PUT, "keep", &put(again));
        assert_eq!(answer, first);
    }
    assert_eq!(world.blobs_kept(), 1);

    world.script([
        Step::Answer(200, bytes(20_000)),
        Step::Answer(200, bytes(30_000)),
    ]);
    let post = exchange("POST", &[("response_to_blob", "true")]);
    let first = world.ask(&mut world.host(), HTTP_EXCHANGE, "draw", &post);
    assert_eq!(named(&first["body_blob"]).size, 20_000);
    let again = world.ask(&mut world.host(), HTTP_EXCHANGE, "draw", &post);
    assert_eq!(again, first);
    assert_eq!(world.bodies().len(), 1, "the server was asked once");
    assert_eq!(world.blobs_kept(), 2);
}

/// docs/adr/0150, D3 and D6: the body of a request is the bytes of the blob its
/// reference names, under their length, the same for the attempt after a lost
/// response and for a start made again whose own data names another blob. Red if an
/// attempt goes on from where the one before it stopped, or the repeat streams
/// what it was handed.
#[test]
fn a_request_body_is_streamed_from_its_blob_by_every_attempt() {
    let world = World::new();
    let whole = bytes(CHUNK_BYTES + 7);
    let (photo, other) = (world.held(&whole), world.held(b"other"));
    world.script([
        Step::Lose(b"created".to_vec()),
        Step::Answer(201, b"created".to_vec()),
        Step::Answer(201, b"created".to_vec()),
    ]);
    let sent = |blob: &BlobRef| exchange("POST", &[("body_blob", &blob.wire())]);
    let answer = world.ask(&mut world.host(), HTTP_EXCHANGE, "post", &sent(&photo));
    assert_eq!(
        (&answer["status"], &answer["body"]),
        (&json!(201), &json!("created"))
    );
    assert_eq!(answer["attempts"], 2);
    let again = world.ask(&mut world.host(), HTTP_EXCHANGE, "post", &sent(&other));
    assert_eq!(again["status"], 201);
    for body in world.bodies() {
        assert!(body == whole, "a body of {} bytes", body.len());
    }
    let server = world.server.lock().expect("the server");
    assert_eq!(server.seen.len(), 3);
    for seen in &server.seen {
        assert_eq!(seen.length, Some(whole.len() as u64));
        assert_eq!(seen.request.body, "");
    }
}

/// The record of a form: a title, a number, a photo and a list of photos.
fn form(title: &str, photo: &BlobRef, pages: &[&BlobRef]) -> String {
    let named = |blob: &BlobRef| -> Value { serde_json::from_str(&blob.wire()).expect("JSON") };
    json!({
        "title": title, "copies": 2, "photo": named(photo),
        "pages": pages.iter().map(|page| named(page)).collect::<Vec<_>>(),
    })
    .to_string()
}

/// What the build writes of the schema of [`form`].
const FORM_PARTS: (&str, &str) = (
    "form_parts",
    "title=text;copies=text;photo=blob;pages=blobs",
);

/// The base64url of 32 bytes of 7, the boundary of a host that draws them.
const BOUNDARY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";

/// A source of bytes that gives none.
struct Dry;

impl RandomSource for Dry {
    fn fill(&mut self, _: &mut [u8]) -> bool {
        false
    }
}

/// docs/adr/0150, D4 (RFC 7578): a record is sent as one part for each field in the
/// order of its schema, its photos streamed from the store with the type and the
/// name their references say, a list one part for each under one name and a
/// reference that names nothing none, under the length of the whole. The boundary
/// is drawn once, so the attempt after a lost response and a start made again by
/// another process send the same bytes. Red if a part is out of place, a file is
/// read into the request's text, or a repeat draws another boundary.
#[test]
fn a_form_is_sent_as_rfc_7578_multipart_with_its_blob_streamed() {
    let world = World::new();
    let whole = bytes(CHUNK_BYTES + 7);
    let photo = world.held(&whole);
    let page = BlobRef {
        media_type: String::new(),
        name: String::new(),
        ..world.held(b"a page")
    };
    let none = BlobRef {
        sha256: String::new(),
        size: 0,
        ..photo.clone()
    };
    world.script([
        Step::Lose(b"created".to_vec()),
        Step::Answer(201, b"created".to_vec()),
        Step::Answer(201, b"created".to_vec()),
    ]);
    let sent = |form: &str| exchange("POST", &[("form", form), FORM_PARTS]);
    let mut host = world.host();
    let mut random = ScriptedRandom::new();
    random.set(&[7; 32]);
    host.set_random_source(Box::new(random));
    let given = sent(&form("the sea", &photo, &[&page, &none, &page]));
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "post", &given);
    assert_eq!(
        (&answer["status"], &answer["attempts"]),
        (&json!(201), &json!(2))
    );
    let other = sent(&form("another", &none, &[]));
    let again = world.ask(&mut world.host(), HTTP_EXCHANGE, "post", &other);
    assert_eq!(again["status"], 201);

    let mut expected = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"title\"\r\n\r\nthe sea\r\n\
         --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"copies\"\r\n\r\n2\r\n\
         --{BOUNDARY}\r\nContent-Disposition: form-data; name=\"photo\"; filename=\"sea.png\"\r\n\
         Content-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    expected.extend_from_slice(&whole);
    let page = format!(
        "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"pages\"; filename=\"pages\"\r\n\
         Content-Type: application/octet-stream\r\n\r\na page"
    );
    expected.extend_from_slice(format!("{page}{page}\r\n--{BOUNDARY}--\r\n").as_bytes());
    let server = world.server.lock().expect("the server");
    assert_eq!(server.seen.len(), 3);
    for seen in &server.seen {
        assert!(seen.body == expected, "{}", text(&seen.body));
        assert_eq!(seen.length, Some(expected.len() as u64));
        assert_eq!(seen.request.body, "");
        let typed: Vec<_> = seen
            .request
            .headers
            .iter()
            .filter(|(name, _)| name == "Content-Type")
            .map(|(_, value)| value.as_str())
            .collect();
        assert_eq!(typed, [format!("multipart/form-data; boundary={BOUNDARY}")]);
    }
}

/// A form that names no blob is the text of its request, which a host that keeps no
/// blobs sends; one that names a blob is not, and one the host has no boundary for,
/// or that is no form, or stands beside another body or the document's own
/// `Content-Type`, sends nothing. Red if a form of texts asked for a store, or the
/// header the host writes stood beside the document's.
#[test]
fn a_form_that_cannot_be_sent_is_told_apart() {
    let world = World::new();
    let photo = world.held(b"photo");
    let none = BlobRef {
        sha256: String::new(),
        size: 0,
        ..photo.clone()
    };
    let texts = form("the sea", &none, &[]);
    let files = form("the sea", &photo, &[]);
    let sent = |form: &str| exchange("POST", &[("form", form), FORM_PARTS]);
    world.script([Step::Answer(201, Vec::new())]);
    let mut host = world.bare(false);
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "texts", &sent(&texts));
    assert_eq!(answer["status"], 201);
    {
        let server = world.server.lock().expect("the server");
        assert_eq!(server.seen[0].length, None);
        assert!(server.seen[0].request.body.ends_with("--\r\n"));
    }
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "files", &sent(&files));
    assert_eq!(answer["error"], "unavailable");

    let unknown = BlobRef {
        sha256: "ab".repeat(32),
        ..photo.clone()
    };
    let mut host = world.host();
    let named = sent(&form("the sea", &photo, &[&unknown]));
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "unknown", &named);
    assert_eq!(answer["error"], "unknown_blob");
    host.set_random_source(Box::new(Dry));
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "dry", &sent(&texts));
    assert_eq!(answer["error"], "unavailable");

    let wire = photo.wire();
    for more in [
        ("body", "text"),
        ("body_blob", wire.as_str()),
        ("headers", "content-type: text/plain"),
        ("form", "no record"),
        ("form", "{}"),
    ] {
        let mut given = sent(&texts);
        given.extend(params(&[more]));
        assert!(
            matches!(
                host.start(HTTP_EXCHANGE, &start("refused"), &given),
                Some(Outcome::Refuse(_))
            ),
            "{more:?}"
        );
    }
    assert_eq!(world.bodies().len(), 1);
}

/// A request that names a blob its session has not, one under a handle, which is
/// its holder's alone to ask by, and one whose bytes do not check are told apart,
/// and none reaches the server whole; a request with two bodies is refused. Red if a
/// handle passes for a digest, or a corrupt chunk is sent.
#[test]
fn a_body_that_is_no_blob_of_the_session_is_not_sent() {
    let world = World::new();
    let mut host = world.host();
    let photo = world.held(b"photo");
    let unknown = BlobRef {
        sha256: "ab".repeat(32),
        ..photo.clone()
    };
    let by_handle = BlobRef {
        handle: "blob:00112233445566778899aabbccddeeff".to_string(),
        ..photo.clone()
    };
    for (invoke, blob) in [("unknown", &unknown), ("handle", &by_handle)] {
        let sent = exchange("POST", &[("body_blob", &blob.wire())]);
        let answer = world.ask(&mut host, HTTP_EXCHANGE, invoke, &sent);
        assert_eq!(answer["error"], "unknown_blob", "{invoke}");
        let answer = world.ask(&mut host, BLOB_READ, invoke, &read(blob, 0, 5));
        assert_eq!(answer["error"], "unknown_blob", "{invoke}");
    }
    assert!(world.bodies().is_empty());

    world.corrupt(&photo);
    let sent = exchange("POST", &[("body_blob", &photo.wire())]);
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "corrupt", &sent);
    assert_eq!(answer["error"], "corrupt");
    let answer = world.ask(&mut host, BLOB_READ, "corrupt", &read(&photo, 0, 5));
    assert_eq!(answer["error"], "corrupt");
    assert!(world.bodies().is_empty());

    let both = exchange("POST", &[("body_blob", &photo.wire()), ("body", "text")]);
    assert!(matches!(
        host.start(HTTP_EXCHANGE, &start("both"), &both),
        Some(Outcome::Refuse(_))
    ));
}

/// docs/adr/0150, D2: a session has at most the bytes its deployment states, each
/// blob counted once, and learns nothing of a blob past them but that. Red if a
/// blob it has already is counted again, or one it has no room for is kept.
#[test]
fn a_blob_past_what_a_session_may_have_is_not_kept() {
    let world = World::new();
    let mut host = world.host();
    let large = world.held(&bytes(BLOB_BYTES as usize - 10));
    let answer = world.ask(&mut host, BLOB_PUT, "fits", &put(&[1; 10]));
    assert_eq!(answer["error"], "");
    let answer = world.ask(&mut host, BLOB_PUT, "again", &put(&[1; 10]));
    assert_eq!(answer["error"], "", "a blob it has is no more bytes");

    let answer = world.ask(&mut host, BLOB_PUT, "past", &put(b"2"));
    assert_eq!(answer["error"], "quota_exceeded");
    assert!(named(&answer["blob"]).names_nothing());
    assert_eq!(world.of_invocation("past"), (Vec::new(), Vec::new()));
    world.script([Step::Answer(200, b"3".to_vec())]);
    let get = exchange("GET", &[("response_to_blob", "true")]);
    let answer = world.ask(&mut host, HTTP_EXCHANGE, "streamed", &get);
    assert_eq!(answer["error"], "quota_exceeded");
    assert_eq!(world.of_invocation("streamed"), (Vec::new(), Vec::new()));

    let release = params(&[("blob", &large.wire())]);
    let answer = world.ask(&mut host, BLOB_RELEASE, "let go", &release);
    assert_eq!(answer, json!({ "error": "", "released": true }));
    let answer = world.ask(&mut host, BLOB_RELEASE, "let go again", &release);
    assert_eq!(answer, json!({ "error": "", "released": false }));
    let answer = world.ask(&mut host, BLOB_PUT, "now", &put(b"2"));
    assert_eq!(answer["error"], "");
}

/// A read answers the bytes of its range the blob has, and no error for one past
/// its end; it leaves no grant behind where the session's own is not written yet.
/// More than the answer holds is refused, as is a put of more. Red if the range is
/// read as an end, or the read's own grant stays.
#[test]
fn a_read_answers_the_bytes_of_its_range_the_blob_has() {
    let world = World::new();
    let mut host = world.host();
    let whole = bytes(CHUNK_BYTES + 50);
    let photo = world.held(&whole);
    let across = CHUNK_BYTES - 10;
    for (offset, length, end) in [
        (0, 3, 3),
        (across, 20, across + 20),
        (CHUNK_BYTES, 16_384, whole.len()),
    ] {
        let answer = world.ask(
            &mut host,
            BLOB_READ,
            "read",
            &read(&photo, offset as u64, length),
        );
        assert_eq!(answer["error"], "");
        assert_eq!(answer["bytes"], text(&whole[offset..end]), "from {offset}");
    }
    for (offset, length) in [(whole.len() as u64, 5), (u64::MAX, 5), (0, 0)] {
        let answer = world.ask(&mut host, BLOB_READ, "none", &read(&photo, offset, length));
        assert_eq!(answer, json!({ "error": "", "bytes": "" }), "from {offset}");
    }

    let put_now = world.ask(&mut host, BLOB_PUT, "keep", &put(b"kept"));
    let kept = named(&put_now["blob"]);
    assert!(world.grants(HolderKind::Session, SESSION).len() == 1);
    let answer = world.ask(&mut host, BLOB_READ, "at once", &read(&kept, 1, 2));
    assert_eq!(answer, json!({ "error": "", "bytes": "ep" }));
    assert_eq!(world.of_invocation("at once"), (Vec::new(), Vec::new()));

    for (operation, past) in [
        (BLOB_READ, read(&photo, 0, 16_385)),
        (BLOB_PUT, put(&[0; 16_385])),
    ] {
        assert!(
            matches!(
                host.start(operation, &start("past"), &past),
                Some(Outcome::Refuse(_))
            ),
            "{operation}"
        );
    }
}

/// A host given no blobs serves no operation of them and sends no request it could
/// not stream; neither does one for a session whose references pass no door, or one
/// whose transport streams none. Red if any of them sends the request without its
/// body, or answers with a reference nobody holds.
#[test]
fn a_host_without_blobs_says_so_and_sends_nothing() {
    let world = World::new();
    let photo = world.held(b"photo");
    let mut bare = world.bare(true);
    for operation in [BLOB_PUT, BLOB_READ, BLOB_RELEASE] {
        assert!(!bare.serves(operation) && world.host().serves(operation));
        assert!(bare.start(operation, &start("op"), &put(b"1")).is_none());
    }
    let sent = exchange("POST", &[("body_blob", &photo.wire())]);
    let streamed = exchange("GET", &[("response_to_blob", "true")]);
    for (invoke, asked) in [("sent", &sent), ("streamed", &streamed)] {
        let answer = world.ask(&mut bare, HTTP_EXCHANGE, invoke, asked);
        assert_eq!(answer["error"], "unavailable", "{invoke}");
        assert_eq!(answer["attempts"], 0, "{invoke}");
        let Some(Outcome::Done(answer)) = world.host().start(HTTP_EXCHANGE, &start(invoke), asked)
        else {
            panic!("a completion")
        };
        assert!(
            answer.contains(r#""error":"unavailable""#),
            "{invoke}: {answer}"
        );
    }
    let mut unstreamed = world.bare(false);
    unstreamed.set_blobs(Arc::clone(&world.blobs), BLOB_BYTES);
    let answer = world.ask(&mut unstreamed, HTTP_EXCHANGE, "unstreamed", &sent);
    assert_eq!(answer["error"], "unavailable");
    assert!(world.bodies().is_empty());
}
