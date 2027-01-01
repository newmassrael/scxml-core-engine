// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server's half of the blob routes (docs/adr/0153, D6 and D7; SCE_MESH.md section 22.10), asked
//! over a socket, so that a request may be one no client of the binding makes.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};

use super::*;
use crate::https::blobs::{
    blob_tag, read_answer, BlobMethod, CONTENT_LENGTH_HEADER, CONTENT_RANGE_HEADER, RANGE_HEADER,
    REPR_DIGEST_HEADER,
};
use crate::https::signature::{digest_field, verify_blob_answer};
use crate::peers::{ClientBlobs, ClientUploads};
use sce_rust_crypto::blobs::Reference;
use sce_rust_metrics::{BlobOutcome, BlobTransfer};
use sce_rust_session_store::blob::{Holder as BlobHolder, HolderKind};
use sce_rust_session_store::{BlobUsage, MemoryStore};
use sha2::{Digest as _, Sha256};

const PHONE: BlobHolder<'static> = BlobHolder {
    kind: HolderKind::Client,
    id: "phone/a1",
};
const CHUNK: usize = 1 << 20;

const TERMS: ClientBlobs = ClientBlobs {
    grant_ms: 600_000,
    blob_timeout_ms: 30_000,
    blob_streams: 8,
    uploads: Some(ClientUploads {
        bound: 3 * CHUNK as u32,
        client_blobs: 8,
        client_blob_bytes: 8 * CHUNK as u64,
        new_blobs: None,
    }),
};

/// [`TERMS`], of uploads held to what `say` makes of them.
fn uploads(say: impl FnOnce(&mut ClientUploads)) -> ClientBlobs {
    let mut terms = TERMS;
    say(terms.uploads.as_mut().expect("the machine takes uploads"));
    terms
}

/// The machine [`OPEN`], whose phones hold blobs under `terms`.
fn machine(terms: ClientBlobs) -> Machine {
    let mut phone = OPEN.open_peers[0];
    let PeerLink::HttpsAccept { blobs, .. } = &mut phone.peer.link else {
        unreachable!("the phone is accepted over https")
    };
    *blobs = Some(terms);
    Machine {
        open_peers: Box::leak(Box::new([phone])),
        ..OPEN
    }
}

/// A server that signs, whose instance `phone/a1` is joined and acts for alice.
struct Album {
    proving: Proving,
    trusted: Vec<TrustedKey>,
    offer: u64,
}

/// An answer as it came: its body is cut where the connection ended before its length.
struct Answered {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answered {
    fn header(&self, name: &str) -> Option<String> {
        field_value(&self.headers, name)
    }

    fn is_short(&self) -> bool {
        let length = self.header(CONTENT_LENGTH_HEADER).expect("a length");
        length.parse::<usize>().expect("a number") > self.body.len()
    }
}

impl Album {
    fn of(terms: ClientBlobs) -> Self {
        let key = KeyPair::from_seed(&[3u8; 32]);
        let trusted = alloc::vec![TrustedKey {
            id: "server-2026".to_string(),
            public_key: key.public_key(),
        }];
        let proving = Proving::set(
            ServerSettings {
                signer: Some(ResponseSigner::new("server-2026", key)),
                ..ServerSettings::default()
            },
            Arc::new(MemoryStore::new()),
            Arc::new(TestProof::new(PROOF_KEY, ISSUER, OPEN.name, 60_000)),
            PersonProof::Required,
        );
        let store = Arc::clone(&proving.store) as Arc<dyn BlobStore>;
        let handles = HandleKey::new([5; 32]);
        proving
            .serving
            .server
            .keep_blobs(store, &handles, &machine(terms));
        let offer = proving.join();
        let proof = proving.proof("alice", offer);
        assert_eq!(proving.send(proof, &under_offer(offer)).status, 200);
        Album {
            proving,
            trusted,
            offer,
        }
    }

    /// The request of `method` for `handle`, or for the blobs, under the phone's incarnation, with
    /// `fields` beside what each carries, signed by the phone.
    fn ask(&self, method: BlobMethod, handle: Option<&str>, fields: &[(&str, String)]) -> BlobAsk {
        let under = handle.map(|handle| alloc::format!("/{handle}"));
        let url = alloc::format!(
            "http://{}/sce-mesh/2/phone/a1/blobs{}",
            self.proving.serving.address,
            under.unwrap_or_default()
        );
        let mut headers = alloc::vec![
            (IF_MATCH_HEADER.to_string(), entity_tag(self.offer)),
            (NONCE_HEADER.to_string(), NONCE.to_string()),
        ];
        for (name, value) in fields {
            headers.retain(|(held, _)| held != name);
            headers.push((name.to_string(), value.clone()));
        }
        headers.retain(|(_, value)| !value.is_empty());
        self.signed(BlobAsk {
            method,
            target_uri: normalize_target_uri(&url).expect("a URL"),
            headers,
        })
    }

    fn signed(&self, mut asked: BlobAsk) -> BlobAsk {
        let signature = RequestSigner::new(self.proving.key.clone())
            .sign_blob(&asked, unix_seconds())
            .expect("a nonce");
        asked.headers.extend(signature);
        asked
    }

    /// A connection on which `asked` and then `body` were sent.
    fn open(&self, asked: &BlobAsk, body: &[u8]) -> TcpStream {
        let address = self.proving.serving.address;
        let mut stream = TcpStream::connect(address).expect("a connection");
        let (_, path) = asked
            .target_uri
            .split_once(&address.to_string())
            .expect("the server's own URL");
        let mut head = alloc::format!(
            "{} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n",
            asked.method.name()
        );
        for (name, value) in &asked.headers {
            head.push_str(&alloc::format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        stream.write_all(head.as_bytes()).expect("a head is sent");
        // A server that refused the head may have closed already.
        let _ = stream.write_all(body);
        stream
    }

    /// The answer to `asked`, which its signature proves.
    fn proved(&self, asked: &BlobAsk, stream: TcpStream) -> Answered {
        let answered = answer_of(stream);
        assert_eq!(
            verify_blob_answer(
                &self.trusted,
                answered.status,
                &|name| answered.header(name),
                asked
            ),
            Ok(()),
            "{}: {:?}",
            answered.status,
            answered.headers
        );
        answered
    }

    fn send(
        &self,
        method: BlobMethod,
        handle: Option<&str>,
        fields: &[(&str, String)],
        body: &[u8],
    ) -> Answered {
        let asked = self.ask(method, handle, fields);
        let stream = self.open(&asked, body);
        self.proved(&asked, stream)
    }

    fn upload(&self, bytes: &[u8]) -> Answered {
        self.send(BlobMethod::Upload, None, &declared(bytes), bytes)
    }

    fn uploaded(&self, bytes: &[u8]) -> Reference {
        let answered = self.upload(bytes);
        assert_eq!(answered.status, 200);
        read_answer(&answered.body).expect("a reference")
    }

    fn download(&self, handle: &str, range: Option<&str>) -> Answered {
        let range = range.map(|range| (RANGE_HEADER, range.to_string()));
        self.send(BlobMethod::Download, Some(handle), range.as_slice(), &[])
    }

    fn release(&self, handle: &str) -> u16 {
        self.send(BlobMethod::Release, Some(handle), &[], &[])
            .status
    }

    /// What the phone holds in the store.
    fn usage(&self) -> BlobUsage {
        self.proving
            .store
            .blob_usage(PHONE, unix_millis())
            .expect("reading")
    }

    fn until(&self, what: &str, holds: impl Fn(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !holds(self) {
            assert!(Instant::now() < end, "never came to it: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn counted(&self, transfer: BlobTransfer, outcome: BlobOutcome) -> u64 {
        let counter = Counter::BlobTransfers { transfer, outcome };
        self.proving.recording.counted(counter)
    }
}

/// What the request of an upload of `bytes` says of them.
fn declared(bytes: &[u8]) -> [(&'static str, String); 2] {
    [
        (CONTENT_LENGTH_HEADER, bytes.len().to_string()),
        (CONTENT_DIGEST_HEADER, content_digest(bytes)),
    ]
}

/// Everything that comes on `stream` until it ends, read as one answer.
fn answer_of(mut stream: TcpStream) -> Answered {
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .expect("a bound");
    let (mut read, mut buffer) = (Vec::new(), [0u8; 65_536]);
    // A connection that is reset had its answer before.
    while let Ok(count @ 1..) = stream.read(&mut buffer) {
        read.extend_from_slice(&buffer[..count]);
    }
    let end = read
        .windows(4)
        .position(|four| four == b"\r\n\r\n")
        .expect("a head");
    let head = core::str::from_utf8(&read[..end]).expect("a head is text");
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|line| line.split(' ').nth(1));
    Answered {
        status: status.expect("a status").parse().expect("a number"),
        headers: lines
            .filter_map(|line| line.split_once(':'))
            .map(|(name, value)| (name.to_string(), value.trim().to_string()))
            .collect(),
        body: read.split_off(end + 4),
    }
}

/// `length` bytes no two chunks of which are the same.
fn bytes_of(length: usize) -> Vec<u8> {
    (0..length)
        .map(|at| (at / 251 + at / CHUNK) as u8 ^ at as u8)
        .collect()
}

/// D6: a client is granted what it uploads, to name in an event, and downloads it whole or from a
/// byte on; what it lets go of is unknown to it, as what it never had is; and each answer is signed.
/// The grant says for whom it was given (D8). Red if a chunk is left out, or a part is answered as
/// another.
#[test]
fn a_blob_goes_in_and_comes_out_as_it_was() {
    let album = Album::of(TERMS);
    let bytes = bytes_of(2 * CHUNK + 77);
    let reference = album.uploaded(&bytes);
    assert_eq!(reference.size, bytes.len() as u64);
    assert_eq!(reference.sha256, <[u8; 32]>::from(Sha256::digest(&bytes)));
    let grants = album.proving.store.blob_grants_of(PHONE).expect("reading");
    let by = grants[0].by.as_ref().expect("whom it was given for");
    assert_eq!(
        (
            grants.len(),
            by.instance.as_str(),
            by.person.subject.as_str()
        ),
        (1, "a1", "alice")
    );

    let whole = album.download(&reference.handle, None);
    assert_eq!(whole.status, 200);
    assert!(whole.body == bytes, "the bytes that went in");
    for (name, value) in [
        (REPR_DIGEST_HEADER, digest_field(&reference.sha256)),
        (ETAG_HEADER, blob_tag(&reference.sha256)),
        (CONTENT_LENGTH_HEADER, bytes.len().to_string()),
        ("Cache-Control", "no-store".to_string()),
    ] {
        assert_eq!(whole.header(name), Some(value), "{name}");
    }

    let from = CHUNK + 5;
    let rest = album.download(&reference.handle, Some(&alloc::format!("bytes={from}-")));
    assert_eq!(rest.status, 206);
    assert!(rest.body == bytes[from..], "the bytes from there on");
    assert_eq!(
        rest.header(CONTENT_RANGE_HEADER),
        Some(alloc::format!(
            "bytes {from}-{}/{}",
            bytes.len() - 1,
            bytes.len()
        ))
    );
    assert_eq!(
        rest.header(REPR_DIGEST_HEADER),
        Some(digest_field(&reference.sha256))
    );
    let past = album.download(&reference.handle, Some("bytes=99999999-"));
    assert_eq!(past.status, 416);
    assert_eq!(
        past.header(CONTENT_RANGE_HEADER),
        Some(alloc::format!("bytes */{}", bytes.len()))
    );

    let empty = album.uploaded(&[]);
    let nothing = album.download(&empty.handle, None);
    assert_eq!((nothing.status, nothing.body), (200, Vec::new()));

    assert_eq!(album.release(&reference.handle), 200);
    assert_eq!(album.release(&reference.handle), 200, "a release repeated");
    for handle in [
        reference.handle.as_str(),
        "blob:00112233445566778899aabbccddeeff",
        "x",
    ] {
        assert_eq!(album.download(handle, None).status, 404, "{handle}");
    }
    let of = |outcome| album.counted(BlobTransfer::Download, outcome);
    assert_eq!(
        (
            of(BlobOutcome::Ok),
            of(BlobOutcome::PartialContent),
            of(BlobOutcome::RangeNotSatisfiable),
            of(BlobOutcome::NotFound),
            of(BlobOutcome::Cut)
        ),
        (2, 1, 1, 3, 0)
    );
}

/// D6: what an upload does not say, or says above the bound, is refused before a byte is read; one
/// whose bytes are not those it says, or stop short of them, or take too long, leaves no blob. Red if
/// any of them does.
#[test]
fn an_upload_that_is_not_what_it_says_leaves_nothing() {
    let album = Album::of(ClientBlobs {
        blob_timeout_ms: 400,
        ..TERMS
    });
    let bytes = bytes_of(1_000);
    let says = |fields: &[(&str, String)]| album.send(BlobMethod::Upload, None, fields, &[]).status;
    let [length, digest] = declared(&bytes);
    assert_eq!(says(std::slice::from_ref(&digest)), 411, "no length");
    assert_eq!(says(std::slice::from_ref(&length)), 400, "no digest");
    let above = (CONTENT_LENGTH_HEADER, (3 * CHUNK + 1).to_string());
    assert_eq!(says(&[above, digest.clone()]), 413, "above the bound");

    let other = (CONTENT_DIGEST_HEADER, content_digest(&[1]));
    let differs = album.send(BlobMethod::Upload, None, &[length.clone(), other], &bytes);
    assert_eq!(differs.status, 400, "another digest");

    let slow = album.send(BlobMethod::Upload, None, &declared(&bytes), &bytes[..10]);
    assert_eq!(slow.status, 408, "the rest never came");

    for sent in [0, 1, 999] {
        let asked = album.ask(BlobMethod::Upload, None, &declared(&bytes));
        let stream = album.open(&asked, &bytes[..sent]);
        stream.shutdown(Shutdown::Both).expect("the client goes");
    }
    album.until("each cut upload is over", |album| {
        album.counted(BlobTransfer::Upload, BlobOutcome::Cut) == 3
    });
    album.until("what they staged is nobody's", |album| {
        album.usage() == BlobUsage::default()
    });
    assert!(album
        .proving
        .store
        .blob_grants_of(PHONE)
        .expect("reading")
        .is_empty());
    assert_eq!(
        album.uploaded(&bytes).size,
        1_000,
        "the whole of it is taken"
    );
}

/// D7: a client holds no more blobs and no more bytes than its binding says, its uploads in progress
/// among them, and uploads no faster; what it holds already it may upload again. Red if a bound is
/// not read, or a repeated upload is refused for want of room.
#[test]
fn a_client_holds_no_more_than_it_may() {
    let album = Album::of(uploads(|uploads| {
        uploads.client_blobs = 2;
        uploads.client_blob_bytes = 1_500;
    }));
    let first = album.uploaded(&bytes_of(1_000));
    assert_eq!(album.upload(&bytes_of(501)).status, 507, "past its bytes");
    album.uploaded(&bytes_of(400));
    assert_eq!(album.upload(&bytes_of(1)).status, 507, "past its blobs");
    assert_eq!(album.uploaded(&bytes_of(1_000)), first, "the same again");
    assert_eq!(album.release(&first.handle), 200);
    album.uploaded(&bytes_of(501));

    let album = Album::of(uploads(|uploads| {
        uploads.new_blobs = Some(EdgeRate {
            interval_ms: 60_000,
            burst: 1,
        });
    }));
    album.uploaded(&[1]);
    let limited = album.upload(&[2]);
    assert_eq!(limited.status, 429);
    assert_eq!(limited.header("Retry-After").as_deref(), Some("60"));
}

/// D7: a transfer past `blob_streams` is shed and may be asked for again, and a server that stops
/// waits for the ones in flight. Red if a transfer takes no place, or gives none back.
#[test]
fn a_transfer_past_the_streams_of_its_binding_is_shed() {
    let album = Album::of(ClientBlobs {
        blob_streams: 1,
        ..TERMS
    });
    let bytes = bytes_of(1_000);
    let asked = album.ask(BlobMethod::Upload, None, &declared(&bytes));
    let mut held = album.open(&asked, &bytes[..500]);
    album.until("the first is under way", |album| album.usage().uploads == 1);
    let second = album.upload(&[1]);
    assert_eq!(second.status, 503);
    assert!(second.header("Retry-After").is_some());
    let stopped = |within| {
        let serving = &album.proving.serving;
        serving._runtime.block_on(serving.server.stop(within))
    };
    assert!(
        !stopped(Duration::from_millis(50)),
        "the first is in flight"
    );
    held.write_all(&bytes[500..]).expect("the rest");
    assert_eq!(album.proved(&asked, held).status, 200);
    assert!(stopped(Duration::from_secs(20)));
}

/// D5: a download ends before the first chunk that does not pass its check, short of the length it
/// said, and the next is told before it begins; an upload of the bytes mends the blob. Red if a byte
/// of the changed chunk reaches the client, or the answer ends as a whole one does.
#[test]
fn a_download_ends_short_of_a_changed_chunk() {
    let album = Album::of(TERMS);
    let bytes = bytes_of(2 * CHUNK + 77);
    let reference = album.uploaded(&bytes);
    let store = &album.proving.store;
    let second = store
        .chunks_after(None, 9)
        .expect("reading")
        .into_iter()
        .find(|place| place.index == 1)
        .expect("a second chunk");
    let held = store.chunk(second).expect("reading").expect("it is kept");
    let mut changed = held.clone();
    changed.bytes[7] ^= 1;
    assert!(store
        .reseal_chunk(second, &held, &changed)
        .expect("a write"));

    let cut = album.download(&reference.handle, None);
    assert_eq!(cut.status, 200);
    assert!(cut.is_short());
    assert!(cut.body == bytes[..CHUNK], "the first chunk and no more");
    assert_eq!(album.download(&reference.handle, None).status, 500);
    assert_eq!(
        album.counted(BlobTransfer::Download, BlobOutcome::Corrupt),
        2
    );
    assert_eq!(album.uploaded(&bytes), reference);
    assert!(album.download(&reference.handle, None).body == bytes);
}

/// A client that reads nothing keeps its place no longer than the transfer may take. Red if a
/// download waits on its client for ever.
#[test]
fn a_download_nobody_reads_gives_its_place_back() {
    let album = Album::of(ClientBlobs {
        blob_streams: 1,
        blob_timeout_ms: 400,
        ..TERMS
    });
    let reference = album.uploaded(&bytes_of(3 * CHUNK));
    let asked = album.ask(BlobMethod::Download, Some(&reference.handle), &[]);
    let _unread = album.open(&asked, &[]);
    album.until("its place is free again", |album| {
        let handle = Some("blob:00112233445566778899aabbccddeeff");
        let other = album.ask(BlobMethod::Download, handle, &[]);
        answer_of(album.open(&other, &[])).status == 404
    });
}

/// docs/adr/0113, D4, and docs/adr/0116, D1: a transfer is made under the incarnation that stands,
/// by the key its name is held by, and names which. Red if somebody who signed out, or who never
/// signed in, reaches a blob.
#[test]
fn a_transfer_is_made_by_whoever_stands() {
    let mut album = Album::of(TERMS);
    let reference = album.uploaded(&[1, 2, 3]);
    let asked = |album: &Album, tag: String| {
        let fields = [(IF_MATCH_HEADER, tag)];
        album
            .send(BlobMethod::Download, Some(&reference.handle), &fields, &[])
            .status
    };
    assert_eq!(asked(&album, String::new()), 400, "no incarnation");
    assert_eq!(asked(&album, entity_tag(album.offer + 1)), 412);
    assert_eq!(asked(&album, entity_tag(album.offer)), 200);

    let own = core::mem::replace(&mut album.proving.key, KeyPair::from_seed(&[2u8; 32]));
    let stranger = album.ask(BlobMethod::Download, Some(&reference.handle), &[]);
    let refused = answer_of(album.open(&stranger, &[]));
    assert_eq!(refused.status, 401, "another key");
    assert_eq!(
        refused.header("WWW-Authenticate").as_deref(),
        Some(KEY_SCHEME)
    );
    album.proving.key = own;
    let altered = BlobAsk {
        target_uri: alloc::format!("{}0", stranger.target_uri),
        ..album.ask(BlobMethod::Download, Some(&reference.handle), &[])
    };
    assert_eq!(
        answer_of(album.open(&altered, &[])).status,
        401,
        "another path"
    );

    let left = album
        .proving
        .ask(RequestMethod::Delete, Vec::new(), &under_offer(album.offer));
    assert_eq!(left.status, 200);
    assert_eq!(asked(&album, entity_tag(album.offer)), 412, "signed out");
}

/// A bytes of an upload may come long after its head: whoever left meanwhile is granted nothing. Red
/// if the incarnation is read at the head alone.
#[test]
fn an_upload_of_somebody_who_left_meanwhile_is_no_blob() {
    let album = Album::of(TERMS);
    let bytes = bytes_of(1_000);
    let asked = album.ask(BlobMethod::Upload, None, &declared(&bytes));
    let mut held = album.open(&asked, &bytes[..500]);
    album.until("it is under way", |album| album.usage().uploads == 1);
    let left = album
        .proving
        .ask(RequestMethod::Delete, Vec::new(), &under_offer(album.offer));
    assert_eq!(left.status, 200);
    held.write_all(&bytes[500..]).expect("the rest");
    assert_eq!(album.proved(&asked, held).status, 412);
    assert_eq!(album.usage().blobs, 0);
}

/// A route is told apart by whose name its path holds: the instance called `blobs` has its exchange,
/// a route names the methods it takes, and a machine that takes no upload has no route for one. Red
/// if an instance loses its exchange to the routes.
#[test]
fn a_blob_route_is_no_name_s_exchange() {
    let asks = |album: &Album, method: &str, path: &str| {
        let address = album.proving.serving.address;
        let mut stream = TcpStream::connect(address).expect("a connection");
        write!(
            stream,
            "{method} /sce-mesh/2/{path} HTTP/1.1\r\nHost: {address}\r\nContent-Length: 0\r\n\
             Connection: close\r\n\r\n"
        )
        .expect("a request");
        let answered = answer_of(stream);
        (answered.status, answered.header("Allow"))
    };
    let taking = Album::of(TERMS);
    let handing = Album::of(ClientBlobs {
        uploads: None,
        ..TERMS
    });
    let allow = |methods: &str| Some(methods.to_string());
    let one = "phone/a1/blobs/blob:00112233445566778899aabbccddeeff";
    for (album, method, path, status, allowed) in [
        (&taking, "PUT", "phone/a1/blobs", 405, allow("POST")),
        (&taking, "GET", "phone/a1/blobs", 405, allow("POST")),
        (&taking, "POST", one, 405, allow("GET, DELETE")),
        (&taking, "PUT", "phone/blobs", 405, allow("POST, DELETE")),
        (&taking, "POST", "phone/blobs", 401, None),
        (&taking, "POST", "phone/a1/blobs", 401, None),
        (&taking, "POST", "tablet/a1/blobs", 404, None),
        (&handing, "POST", "phone/a1/blobs", 404, None),
        (&handing, "GET", one, 401, None),
    ] {
        assert_eq!(
            asks(album, method, path),
            (status, allowed),
            "{method} {path}"
        );
    }
}
