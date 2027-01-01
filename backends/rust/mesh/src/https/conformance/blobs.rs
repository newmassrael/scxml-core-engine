// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kit's part for an adapter that carries blobs too (docs/adr/0153, D6): a [`BlobTransport`]
//! between a client and a server that signs, over each version of HTTP the binding serves.

use std::io::{self, Read, Seek, SeekFrom};

use sce_rust_crypto::blobs::{HandleKey, Reference};
use sce_rust_session_store::blob::{Holder, HolderKind, CHUNK_BYTES};
use sce_rust_session_store::{BlobStore, BlobUsage, MemoryStore};
use sha2::{Digest as _, Sha256};

use super::*;
use crate::https::blobs::BlobFailure;
use crate::https::client::{BlobClient, BlobTransport};
use crate::peers::{
    ClientBlobs, ClientUploads, EdgeRates, HttpsAuthenticator, Instances, Machine, Peer, PeerLink,
    Receipt,
};

/// The client `phone` as the store knows it.
const PHONE: Holder<'static> = Holder {
    kind: HolderKind::Client,
    id: "phone",
};

const TERMS: ClientBlobs = ClientBlobs {
    grant_ms: 600_000,
    // Also how long what a cut upload left is kept, which the kit waits for.
    blob_timeout_ms: 5_000,
    blob_streams: 8,
    uploads: Some(ClientUploads {
        bound: 3 * CHUNK_BYTES as u32,
        client_blobs: 64,
        client_blob_bytes: 256 * CHUNK_BYTES as u64,
        new_blobs: None,
    }),
};

/// The server machine, whose client `phone` uploads and downloads.
fn cloud() -> Machine {
    let phone = Peer {
        name: "phone",
        config: peer_config("phone", None),
        link: PeerLink::HttpsAccept {
            listen: "127.0.0.1:0",
            authenticator: HttpsAuthenticator::Bearer,
            max_hold_ms: 2_000,
            max_body_bytes: 1_048_576,
            absence_ms: 120_000,
            mailbox: 1024,
            max_clients: 16,
            max_response_bytes: 1_048_576,
            rate: EdgeRates::NONE,
            trusted_proxies: &[],
            sign: Some("kit-server"),
            max_skew_ms: 300_000,
            fresh_ms: None,
            receipt: Receipt::Transport,
            retain_ms: 60_000,
            blobs: Some(TERMS),
        },
    };
    Machine {
        name: "cloud",
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: Box::leak(Box::new([phone])),
        open_peers: &[],
        instances: Instances::One,
        sessions: None,
    }
}

/// A server over one version of HTTP, the store it keeps blobs in, and its client.
struct Album {
    bench: Bench,
    store: Arc<MemoryStore>,
    client: ClientSide,
    blobs: BlobClient,
}

impl Album {
    /// An album whose server speaks `version` alone, as TLS names it.
    fn over<H: Harness>(harness: &H, version: &'static [u8]) -> Album
    where
        H::Transport: BlobTransport,
    {
        let store = Arc::new(MemoryStore::new());
        let kept = Arc::clone(&store) as Arc<dyn BlobStore>;
        let (signer, trusted) = kit_signer();
        let bench = Bench::build(
            move |runtime, listener, tls, server| {
                server.keep_blobs(kept, &HandleKey::new([5; 32]), &cloud());
                let mut tls = (*tls).clone();
                tls.alpn_protocols = alloc::vec![version.to_vec()];
                serve_tls(runtime, listener, Arc::new(tls), server);
            },
            Some(signer),
        );
        let port = Arc::new(harness.transport(&[bench.authority.der()], None));
        let client =
            ClientSide::start_verifying(bench.base(), Arc::clone(&port), None, Some(trusted));
        let blobs = client.client.blobs(port, PATIENCE);
        Album {
            bench,
            store,
            client,
            blobs,
        }
    }

    /// How many blobs the client was granted.
    fn grants(&self) -> usize {
        self.store.blob_grants_of(PHONE).expect("reading").len()
    }

    fn until_nothing_is_kept(&self) {
        let deadline = Instant::now() + PATIENCE;
        let now = || {
            let since = SystemTime::now().duration_since(UNIX_EPOCH);
            u64::try_from(since.expect("a clock").as_millis()).expect("a moment")
        };
        while self.store.blob_usage(PHONE, now()).expect("reading") != BlobUsage::default() {
            assert!(Instant::now() < deadline, "what was cut is still kept");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Change a byte of the second chunk the store keeps.
    fn change_second_chunk(&self) {
        let places = self.store.chunks_after(None, 9).expect("reading");
        let second = places.into_iter().find(|place| place.index == 1);
        let second = second.expect("a second chunk");
        let held = self.store.chunk(second).expect("reading").expect("a chunk");
        let mut changed = held.clone();
        changed.bytes[7] ^= 1;
        let written = self.store.reseal_chunk(second, &held, &changed);
        assert!(written.expect("a write"));
    }

    /// The client moved blobs, and its exchanges go as before.
    fn stop(self) {
        ping_pong(&self.bench, self.client).stop();
    }
}

/// Run `scenario` over each version of HTTP the binding serves.
fn over_each_version<H: Harness>(harness: &H, scenario: impl Fn(&Album))
where
    H::Transport: BlobTransport,
{
    for version in [b"h2".as_slice(), b"http/1.1"] {
        let album = Album::over(harness, version);
        scenario(&album);
        album.stop();
    }
}

/// `length` bytes no two chunks of which are the same.
fn bytes_of(length: usize) -> Vec<u8> {
    (0..length)
        .map(|at| (at / 251 + at / CHUNK_BYTES) as u8 ^ at as u8)
        .collect()
}

/// What goes wrong with an upload's bytes once the request said what they are.
#[derive(Debug, Clone, Copy)]
enum Wrong {
    /// They stop after so many.
    Stop(usize),
    /// The one at this place is another.
    Byte(usize),
}

/// A source that is read well once, and then goes wrong.
struct Goes {
    wrong: Wrong,
    bytes: Vec<u8>,
    at: usize,
    hashed: bool,
}

impl Goes {
    fn wrong(bytes: &[u8], wrong: Wrong) -> Goes {
        Goes {
            wrong,
            bytes: bytes.to_vec(),
            at: 0,
            hashed: false,
        }
    }
}

impl Read for Goes {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let end = match self.wrong {
            Wrong::Stop(after) if self.hashed => after,
            _ => self.bytes.len(),
        };
        if self.at == end && end < self.bytes.len() {
            return Err(io::Error::other("the source went away"));
        }
        let read = buffer.len().min(end - self.at);
        buffer[..read].copy_from_slice(&self.bytes[self.at..self.at + read]);
        self.at += read;
        Ok(read)
    }
}

impl Seek for Goes {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        if let SeekFrom::Start(at) = to {
            self.at = usize::try_from(at).expect("a place in memory");
            if let (Wrong::Byte(at), false) = (self.wrong, self.hashed) {
                self.bytes[at] ^= 1;
            }
            self.hashed = true;
        }
        Ok(self.at as u64)
    }
}

/// D6: an upload is the client's once it is whole. One the client gives up at any point, one whose
/// bytes are not those its head named, and one longer than the machine takes leave no blob, and the
/// client is told which it was; the same bytes, sent whole, are granted.
pub fn an_upload_is_whole_or_absent<H: Harness>(harness: &H)
where
    H::Transport: BlobTransport,
{
    over_each_version(harness, |album| {
        let bytes = bytes_of(2 * CHUNK_BYTES + 77);
        for after in [0, 1, CHUNK_BYTES + 1, bytes.len() - 1] {
            let cut = album
                .blobs
                .upload(&mut Goes::wrong(&bytes, Wrong::Stop(after)));
            assert_eq!(
                cut,
                Err(BlobFailure::Local("the source went away".to_string())),
                "cut after {after}"
            );
        }
        let refused = |upload, expected: u16| match upload {
            Err(BlobFailure::Refused {
                status,
                proved: true,
                ..
            }) => assert_eq!(status, expected),
            other => panic!("not refused with {expected}: {other:?}"),
        };
        let another = Wrong::Byte(CHUNK_BYTES + 5);
        refused(album.blobs.upload(&mut Goes::wrong(&bytes, another)), 400);
        let above = bytes_of(3 * CHUNK_BYTES + 1);
        refused(album.blobs.upload(&mut io::Cursor::new(above)), 413);
        album.until_nothing_is_kept();
        assert_eq!(album.grants(), 0);

        for bytes in [bytes, Vec::new()] {
            let granted = album
                .blobs
                .upload(&mut io::Cursor::new(&bytes))
                .expect("the whole of it is taken");
            assert_eq!(granted.size, bytes.len() as u64);
            assert_eq!(granted.sha256, <[u8; 32]>::from(Sha256::digest(&bytes)));
        }
        assert_eq!(album.grants(), 2);
    });
}

/// D5 and D6: a download is the bytes that were uploaded, to the last. Where a chunk of the blob has
/// changed, the answer ends short of it and the client is told so, whichever way its version of HTTP
/// ends a stream; no byte of that chunk arrives, and the same download goes on once the blob is
/// mended. What the client let go of it gets no more.
pub fn a_download_streams_and_ends_short_on_a_changed_chunk<H: Harness>(harness: &H)
where
    H::Transport: BlobTransport,
{
    over_each_version(harness, |album| {
        let bytes = bytes_of(2 * CHUNK_BYTES + 77);
        let upload = || -> Reference {
            let granted = album.blobs.upload(&mut io::Cursor::new(&bytes));
            granted.expect("the whole of it is taken")
        };
        let reference = upload();
        let mut written = Vec::new();
        let whole = album.blobs.download(&reference).fetch(&mut written);
        assert_eq!(whole, Ok(()));
        assert!(written == bytes, "the bytes that went in");

        album.change_second_chunk();
        let mut download = album.blobs.download(&reference);
        let mut written = Vec::new();
        assert_eq!(download.fetch(&mut written), Err(BlobFailure::Cut));
        assert_eq!(download.at(), CHUNK_BYTES as u64);
        assert!(
            written == bytes[..CHUNK_BYTES],
            "the first chunk and no more"
        );
        assert_eq!(upload(), reference, "the same bytes mend the blob");
        assert_eq!(download.fetch(&mut written), Ok(()));
        assert!(written == bytes, "the rest of it");

        assert_eq!(album.blobs.release(&reference.handle), Ok(()));
        let gone = album.blobs.download(&reference).fetch(&mut Vec::new());
        assert!(
            matches!(
                gone,
                Err(BlobFailure::Refused {
                    status: 404,
                    proved: true,
                    ..
                })
            ),
            "{gone:?}"
        );
    });
}
