// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A published value that names a blob holds it for its subscribers, and each is told of it by a
//! handle of its own (docs/adr/0153, D3 and D4; docs/adr/0152).
//!
//! An instance of an open machine has an album publish a photo it uploaded, lets go of it, and only
//! then subscribes to the album's cover, over the binding of the server generated from
//! tests/server/deployments/album.

use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::endpoint::{Transport, ValueAsk};
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::client::{ClientSettings, HttpsClient};
use sce_rust_mesh::https::signature::RequestSigner;
use sce_rust_mesh::https::Credential;
use sce_rust_mesh::link::LinkEvent;
use sce_rust_mesh::peers::{KeyFrom, Subscribed};
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::blob::{Holder, HolderKind};
use sce_server_suite::album::{
    act_data, door_in, name_of, Named, Photos, ACT, COVER, DOOR, DOOR_SEED,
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
    told: Receiver<LinkEvent>,
    ids: Ids,
}

impl Viewer {
    fn new(server: &ServerProcess) -> Viewer {
        let address = server
            .address("127.0.0.1:9442")
            .unwrap_or_else(|why| panic!("{why}"));
        let port = HyperTransport::new(
            AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            },
            sce_rust_tls::default_provider(),
        )
        .expect("an adapter");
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
            Arc::new(port),
            move |event| {
                // A scenario that stopped listening has ended.
                let _ = tell.send(event);
            },
        )
        .expect("a client");
        Viewer {
            client,
            told,
            ids: Ids::of(VIEWER, 1),
        }
    }

    /// The next thing it is told that `picked` picks.
    fn hears<T>(&self, what: &str, picked: impl Fn(LinkEvent) -> Option<T>) -> T {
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
            if let Some(picked) = picked(event) {
                return picked;
            }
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
            LinkEvent::Received(_, bytes) => wire::read(bytes),
            _ => None,
        });
        assert_eq!(answer.wire_id, Some(request.wire_id));
        assert!(answer.is_ok_reply(), "{answer:?}");
    }

    /// What the album's cover is told to be next, its photo if it has one.
    fn cover(&self) -> Option<Named> {
        let told = self.hears("cover", |event| match event {
            LinkEvent::Notified(_, value, data) if value == COVER => Some(data),
            _ => None,
        });
        let data = json::parse(&told).expect("a record as JSON");
        Named::of(data.member("photo")?)
    }
}

/// Red if a row holds no grant of its own, if a subscriber is told the handle of another or one it
/// has no grant under, or if a row that is replaced goes on holding what it named.
#[test]
fn a_subscriber_reads_the_photo_a_value_names() {
    let scratch = Scratch::new("photo-published");
    let options = ServerOptions {
        members: vec![sealed::wrapped_in(&scratch), door_in(&scratch)],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let photos = Photos::open(&scratch.store()).unwrap_or_else(|error| panic!("{error}"));
    let server = ServerProcess::start(&options)
        .unwrap_or_else(|error| panic!("the server did not start: {error}"));
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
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

    let asked = ValueAsk {
        value: COVER,
        ends: false,
        data: r#"{"album":"summer"}"#,
    };
    assert!(
        matches!(
            viewer
                .client
                .transport()
                .subscribe(SERVER.declared.name, &asked),
            Some(Ok(()))
        ),
        "the client subscribes"
    );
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
