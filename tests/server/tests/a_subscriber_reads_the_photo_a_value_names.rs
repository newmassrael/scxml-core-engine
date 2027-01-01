// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A published value that names a blob holds it for its subscribers, and each is told of it by a
//! handle of its own (docs/adr/0153, D3 and D4; docs/adr/0152).
//!
//! An instance of an open machine has an album publish a photo it uploaded, lets go of it, and only
//! then subscribes to the album's cover, over the binding of the server generated from
//! tests/server/deployments/album.
//!
//! The same instance moves the photo itself through that server's blob routes (D6).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sce_rust_crypto::blobs::Reference;
use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::endpoint::{Transport, ValueAsk};
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::blobs::BlobFailure;
use sce_rust_mesh::https::client::{BlobClient, ClientSettings, HttpsClient};
use sce_rust_mesh::https::signature::RequestSigner;
use sce_rust_mesh::https::{Credential, HttpsTransport};
use sce_rust_mesh::link::LinkEvent;
use sce_rust_mesh::peers::{KeyFrom, Subscribed};
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::blob::{Holder, HolderKind};
use sce_server_suite::album::{
    act_data, door_in, name_of, photo_of, Named, Photos, ACT, COVER, DOOR, DOOR_SEED,
};
use sce_server_suite::clock::wall_ms;
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::sealed;
use sce_server_suite::servers::album::program::album_mesh_peers::MACHINE as ALBUM_MACHINE;
use sce_server_suite::wire::{self, Ids, Speaker};

const SERVER: Program = sce_server_suite::program!(album);

const VIEWER: Speaker = Speaker {
    machine: "viewer",
    instance: Some("v1"),
};

const ALBUM: &str = "summer";

/// How long the server may take to serve, and to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long the server holds an exchange that has nothing to answer: the client stops no sooner.
const HOLD: Duration = Duration::from_millis(500);

/// The seed of the key the instance proves its name with.
const OWN: [u8; 32] = [0x21; 32];

/// The instance, joined, and what its link told it.
struct Viewer {
    client: HttpsClient,
    blobs: BlobClient,
    told: Receiver<LinkEvent>,
    /// What it was told while it waited for something else, in order: the answer to a request and
    /// the value the request changed come over two exchanges, either first.
    passed: RefCell<VecDeque<LinkEvent>>,
    ids: Ids,
}

impl Viewer {
    fn new(server: &ServerProcess) -> Viewer {
        let address = server
            .address("127.0.0.1:9442")
            .unwrap_or_else(|why| panic!("{why}"));
        let adapter = HyperTransport::new(
            AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            },
            sce_rust_tls::default_provider(),
        )
        .expect("an adapter");
        let port = Arc::new(adapter);
        let sessions = ALBUM_MACHINE.sessions.expect("the albums are pooled");
        let [cover] = sessions.subscribable else {
            panic!("an album publishes one value");
        };
        let (tell, told) = mpsc::channel();
        let client = HttpsClient::start(
            ClientSettings {
                hold: HOLD,
                instance: VIEWER.instance.map(str::to_string),
                verify: Some(vec![TrustedKey {
                    id: DOOR.to_string(),
                    public_key: KeyPair::from_seed(&DOOR_SEED).public_key(),
                }]),
                subscribed: vec![Subscribed {
                    value: cover.value,
                    key_from: KeyFrom::Field("album"),
                    record: cover.record,
                }],
                ..ClientSettings::new(
                    format!("http://{address}"),
                    VIEWER.machine,
                    SERVER.declared.name,
                    Credential::Key(RequestSigner::new(KeyPair::from_seed(&OWN))),
                )
            },
            Arc::clone(&port) as Arc<dyn HttpsTransport>,
            move |event| {
                // A scenario that stopped listening has ended.
                let _ = tell.send(event);
            },
        )
        .expect("a client");
        Viewer {
            blobs: client.blobs(port, PATIENCE),
            client,
            told,
            passed: RefCell::default(),
            ids: Ids::of(VIEWER, 1),
        }
    }

    /// The next thing it is told that `picked` picks, of what it was told and nothing picked first.
    fn hears<T>(&self, what: &str, picked: impl Fn(&LinkEvent) -> Option<T>) -> T {
        let mut passed = self.passed.borrow_mut();
        let found = passed
            .iter()
            .enumerate()
            .find_map(|(at, event)| picked(event).map(|picked| (at, picked)));
        if let Some((at, picked)) = found {
            passed.remove(at);
            return picked;
        }
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let event = self
                .told
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("it was told no {what} in time"));
            if let LinkEvent::Unsubscribed(_, value, why) = &event {
                panic!("the subscription to {value} ended: {why}");
            }
            if let Some(picked) = picked(&event) {
                return picked;
            }
            passed.push_back(event);
        }
    }

    /// Has the album publish `photo`, or none.
    fn shows(&mut self, photo: Option<&Value>) {
        let data = act_data(ALBUM, "show", photo, "", "");
        let request = wire::request(&mut self.ids, ACT, &data);
        self.client
            .transport()
            .transmit(SERVER.declared.name, &request.bytes)
            .expect("the client takes the request");
        let answer = self.hears("answer", |event| match event {
            LinkEvent::Received(_, bytes) => wire::read(bytes.clone()),
            _ => None,
        });
        assert_eq!(answer.wire_id, Some(request.wire_id));
        assert!(answer.is_ok_reply(), "{answer:?}");
    }

    /// Subscribes to the album's cover.
    fn subscribes(&self) {
        let asked = ValueAsk {
            value: COVER,
            ends: false,
            data: r#"{"album":"summer"}"#,
        };
        let transport = &mut self.client.transport();
        assert!(
            matches!(
                transport.subscribe(SERVER.declared.name, &asked),
                Some(Ok(()))
            ),
            "the client subscribes"
        );
    }

    /// What the album's cover is told to be next, its photo if it has one.
    fn cover(&self) -> Option<Named> {
        let told = self.hears("cover", |event| match event {
            LinkEvent::Notified(_, value, data) if value == COVER => Some(data.clone()),
            _ => None,
        });
        let data = json::parse(&told).expect("a record as JSON");
        Named::of(data.member("photo")?)
    }
}

/// The server over the store in `scratch`, taking work in, and the photos it keeps.
fn serving(scratch: &Scratch) -> (Photos, ServerProcess) {
    let options = ServerOptions {
        members: vec![sealed::wrapped_in(scratch), door_in(scratch)],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let photos = Photos::open(&scratch.store()).unwrap_or_else(|error| panic!("{error}"));
    let server = ServerProcess::start(&options)
        .unwrap_or_else(|error| panic!("the server did not start: {error}"));
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
    (photos, server)
}

/// Red if a row holds no grant of its own, if a subscriber is told the handle of another or one it
/// has no grant under, or if a row that is replaced goes on holding what it named.
#[test]
fn a_subscriber_reads_the_photo_a_value_names() {
    let scratch = Scratch::new("photo-published");
    let (photos, server) = serving(&scratch);
    let mut viewer = Viewer::new(&server);
    let name = name_of(VIEWER);
    let of_viewer = Holder {
        kind: HolderKind::Client,
        id: &name,
    };
    let kinds = || -> Vec<HolderKind> {
        let held = photos.held().into_values().flatten();
        held.map(|(kind, _)| kind).collect()
    };

    let photo = photos.upload(&name, b"on the cover", 600_000, wall_ms());
    viewer.shows(Some(&photo));
    photos.let_go(&name);
    photos.sweep(wall_ms());
    assert_eq!(kinds(), [HolderKind::Session, HolderKind::ChangelogRow]);

    viewer.subscribes();
    let named = viewer.cover().expect("the cover has a photo");
    let read = photos.read(of_viewer, &named.handle, wall_ms());
    assert_eq!(read.expect("the blob it was told of"), b"on the cover");

    // The album shows none.
    viewer.shows(None);
    assert_eq!(viewer.cover(), None);
    photos.let_go(&name);
    photos.sweep(wall_ms());
    assert_eq!(kinds(), [], "nothing names it any more");
    assert_eq!(photos.count(), 0);
    viewer.client.stop();
}

/// D6: an instance uploads a photo to the generated server, has an album publish it, lets go of it,
/// and downloads it by the handle the album's subscribers are told; what it has let go of is refused
/// to it, and what its deployment does not take is refused. Red if the server serves no blob route,
/// makes the handles of its clients under another key than its pool's, goes on handing a released
/// blob, gives a subscriber no lease of what it tells it, or takes more than its document bounds.
///
/// It lets go before it subscribes: a client that holds a value leases again, at each exchange,
/// every blob the value names (docs/adr/0153, D4), so a release made while it holds the cover stands
/// only until the next exchange.
#[test]
fn a_photo_is_uploaded_to_an_album_and_downloaded_from_its_cover() {
    let scratch = Scratch::new("photo-moved");
    let (photos, server) = serving(&scratch);
    let mut viewer = Viewer::new(&server);
    viewer.hears("server", |event| {
        matches!(event, LinkEvent::Ready(_)).then_some(())
    });

    let given = viewer
        .blobs
        .upload(&mut Cursor::new(b"from a phone"))
        .expect("the server takes the photo");
    viewer.shows(Some(&photo_of(&given)));
    let refused = |asked: &str, outcome: Result<(), BlobFailure>| match outcome {
        Err(BlobFailure::Refused {
            status,
            proved: true,
            ..
        }) => status,
        other => panic!("{asked} was not refused by the server: {other:?}"),
    };

    viewer.blobs.release(&given.handle).expect("it lets go");
    let gone = viewer.blobs.download(&given).fetch(&mut Vec::new());
    assert_eq!(
        refused("the download of a released blob", gone),
        404,
        "the client holds it no more"
    );
    photos.sweep(wall_ms());
    assert_eq!(photos.count(), 1, "the album does");

    viewer.subscribes();
    let told = viewer.cover().expect("the cover has a photo");
    let shown = Reference {
        handle: told.handle,
        ..given.clone()
    };
    let mut bytes = Vec::new();
    let downloaded = viewer.blobs.download(&shown).fetch(&mut bytes);
    assert_eq!(downloaded, Ok(()));
    assert_eq!(bytes, b"from a phone");

    let large = viewer.blobs.upload(&mut Cursor::new([0; 1_001]));
    let large = large.map(|_| ());
    assert_eq!(
        refused("the upload of 1001 bytes", large),
        413,
        "past the document's bound"
    );
    viewer.client.stop();
}
