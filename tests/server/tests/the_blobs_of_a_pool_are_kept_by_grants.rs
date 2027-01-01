// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blobs two generated machines hand on are kept by the grants of what holds them
//! (docs/adr/0153, D3 and D4): the sessions, and everything that carries a reference while no
//! session holds it.
//!
//! The machines are those of tests/server/deployments/album, pooled in the test's own process over
//! one sealed store, under a clock the test moves. Instances of two open machines ask an album for
//! acts on photos they uploaded and let go of: one is bound durably, so that what it is answered
//! waits in its outbox and is kept as a completion record, and the other is not, so that its answers
//! are kept for its repeats alone.

use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use sce_rust_crypto::blobs::BlobError;
use sce_rust_mesh::endpoint::Environment;
use sce_rust_mesh::inbound::Standing;
use sce_rust_mesh::peers::Machine;
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolError, PoolStores, SessionFactory};
use sce_rust_mesh::queues::Queues;
use sce_rust_mesh::router::RouterError;
use sce_rust_mesh::served::{Served, SessionHost};
use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::Engine;
use sce_rust_session_store::blob::{GrantPlace, Holder, HolderKind};
use sce_rust_session_store::{Address, Admission, MembershipStore, SessionStore, Tenure};
use sce_server_suite::album::{
    act_data, held_by, look_data, name_of, Named, Photos, ACT, ACTED, ALBUMS, FRAMES, LOOK, LOOKED,
    PHONE, REMINDED,
};
use sce_server_suite::clock::wall_ms;
use sce_server_suite::scratch::Scratch;
use sce_server_suite::servers::album::program::album_mesh_peers::MACHINE as ALBUM_MACHINE;
use sce_server_suite::servers::album::program::album_sm::AlbumPolicy;
use sce_server_suite::servers::album::program::frame_mesh_peers::MACHINE as FRAME_MACHINE;
use sce_server_suite::servers::album::program::frame_sm::FramePolicy;
use sce_server_suite::wire::{self, unhex, Ids, Recording, Request, Seen, Speaker};

/// An instance that asks an album over the binding that is not durable.
const VIEWER: Speaker = Speaker {
    machine: "viewer",
    instance: Some("v1"),
};

/// The album most scenarios ask, and the frame its photos are for.
const ALBUM: &str = "summer";
const FRAME: &str = "hall";

/// How long a client has what it uploaded: past the end of every scenario.
const GRANT_MS: u64 = 600_000;

/// The time of the scenario, in milliseconds since the Unix epoch, which moves when it says.
#[derive(Clone)]
struct Clock(Arc<AtomicU64>);

impl Clock {
    fn now(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }

    fn pass(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.now()).expect("a time of this age")
    }

    fn now_unix_ms(&mut self) -> u64 {
        self.now()
    }

    fn envelope_id(&mut self) -> [u8; 16] {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let mut id = [0xee; 16];
        id[8..].copy_from_slice(&NEXT.fetch_add(1, Ordering::Relaxed).to_be_bytes());
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// A host that gives a session its machine and nothing beside it.
struct Bare;

impl SessionHost<AlbumPolicy> for Bare {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<AlbumPolicy>,
    ) -> Result<&'s mut AlbumPolicy, String> {
        Ok(AlbumPolicy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<AlbumPolicy>) {}
}

impl SessionHost<FramePolicy> for Bare {
    fn build_policy<'s>(
        &self,
        _tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<FramePolicy>,
    ) -> Result<&'s mut FramePolicy, String> {
        Ok(FramePolicy::new_in_place(slot))
    }

    fn register(&self, _tenure: &Arc<Tenure>, _engine: &mut Engine<FramePolicy>) {}
}

type Pooled<P> = Pool<Served<P, Bare>, Recording, Clock>;

/// An instance of an open machine that has joined, and what it was told so far.
struct Asker {
    speaker: Speaker,
    name: String,
    ids: Ids,
    standing: Standing,
    /// The number of the last envelope of its outbox it has read.
    read: u64,
}

struct World {
    photos: Photos,
    clock: Clock,
    albums: Pooled<AlbumPolicy>,
    frames: Pooled<FramePolicy>,
    /// What the albums sent over the binding that is not durable.
    sent: Recording,
    _scratch: Scratch,
}

/// Run `keys` in `pool`, which has nothing to tell its host of it.
fn run<F>(pool: &Pool<F, Recording, Clock>, keys: impl IntoIterator<Item = String>)
where
    F: SessionFactory<Recording, Clock>,
{
    for key in keys {
        pool.run(&key);
    }
    let errors = pool.take_errors();
    assert!(errors.is_empty(), "{errors:?}");
}

impl World {
    fn new(name: &str) -> World {
        let scratch = Scratch::new(name);
        let photos = Photos::open(&scratch.store()).expect("a sealed store");
        let clock = Clock(Arc::new(AtomicU64::new(wall_ms())));
        let (queues, sent) = (Queues::new(), Recording::default());
        let stores = |machine: &str| -> PoolStores {
            PoolStores::of(Arc::new(photos.of(machine)))
                .members()
                .values()
                .queues(Arc::clone(&queues))
                .journal()
                .blobs(Arc::new(photos.handles().clone()))
                .into()
        };
        World {
            albums: pooled(ALBUM_MACHINE, stores(ALBUMS), &sent, &clock),
            frames: pooled(FRAME_MACHINE, stores(FRAMES), &Recording::default(), &clock),
            photos,
            clock,
            sent,
            _scratch: scratch,
        }
    }

    /// `speaker`, joined as the edge has it join.
    fn joined(&self, speaker: Speaker, nonce: u64) -> Asker {
        let name = name_of(speaker);
        let open = ALBUM_MACHINE
            .open_peers
            .iter()
            .find(|open| open.peer.name == speaker.machine)
            .expect("the album is bound to it");
        let (store, terms) = (self.photos.of(ALBUMS), open.members.terms());
        let now = self.clock.now();
        let offered = store
            .offer(&name, "a nonce", terms.provisional_ms, now)
            .expect("the store offers");
        let admitted = store
            .admit(&name, offered.incarnation, 1, terms, now)
            .expect("the store admits");
        assert!(
            matches!(admitted, Admission::Confirmed { .. }),
            "{admitted:?}"
        );
        let standing = Standing {
            incarnation: offered.incarnation,
            mark: 1,
            behind: None,
        };
        run(&self.albums, self.albums.stand(&name, standing));
        run(&self.albums, self.albums.peer_ready(&name));
        Asker {
            speaker,
            ids: Ids::of(speaker, nonce),
            name,
            standing,
            read: 0,
        }
    }

    /// The blob `bytes`, uploaded by `asker`.
    fn upload(&self, asker: &Asker, bytes: &[u8]) -> Value {
        let now = self.clock.now();
        self.photos.upload(&asker.name, bytes, GRANT_MS, now)
    }

    /// Hand the albums the envelope `bytes` of `asker`, run the session it names, and answer what
    /// `asker` was told and what the pool told its host.
    fn hand(&self, asker: &mut Asker, bytes: &[u8]) -> (Vec<Seen>, Vec<PoolError>) {
        let (key, _) = self.albums.receive_member(
            &asker.name,
            asker.standing.incarnation,
            asker.standing,
            bytes.to_vec(),
        );
        if let Some(key) = key {
            self.albums.run(&key);
        }
        (self.told(asker), self.albums.take_errors())
    }

    /// `asker` makes the request `request` to be told of a photo: what it is answered now.
    fn looks(&self, asker: &mut Asker, request: &Request) -> Vec<Seen> {
        let (told, errors) = self.hand(asker, &request.bytes);
        assert!(errors.is_empty(), "{errors:?}");
        for looked in &told {
            assert_eq!(
                (looked.event.as_str(), looked.wire_id),
                (LOOKED, Some(request.wire_id))
            );
        }
        told
    }

    /// What `asker` was told since it was last asked, in its outbox or sent to it.
    fn told(&self, asker: &mut Asker) -> Vec<Seen> {
        if asker.speaker == VIEWER {
            let sent = self.sent.take().into_iter();
            return sent
                .map(|(peer, seen)| {
                    assert_eq!(peer, asker.name);
                    seen
                })
                .collect();
        }
        let outbox = self.photos.of(ALBUMS).outbox(&asker.name);
        let Some(outbox) = outbox.expect("the store answers") else {
            return Vec::new();
        };
        let read = core::mem::replace(&mut asker.read, outbox.next - 1);
        let entries = outbox.entries.into_iter();
        entries
            .filter(|entry| entry.number > read)
            .map(|entry| wire::read(entry.envelope).expect("an envelope"))
            .collect()
    }

    /// `asker` acknowledges every envelope it was told of.
    fn acknowledged(&self, asker: &Asker) {
        let outbox = self.photos.of(ALBUMS).outbox(&asker.name);
        let incarnation = outbox
            .expect("the store answers")
            .expect("an outbox")
            .incarnation;
        self.albums
            .outboxes()
            .expect("a durable binding")
            .acknowledge(&asker.name, &incarnation, asker.read, self.clock.now())
            .expect("the store deletes them");
    }

    /// `asker` asks `album` for `act`, and is answered.
    fn asks(&self, asker: &mut Asker, album: &str, act: &str, photo: Option<&Value>, text: &str) {
        let data = act_data(album, act, photo, FRAME, text);
        let request = wire::request(&mut asker.ids, ACT, &data);
        let (told, errors) = self.hand(asker, &request.bytes);
        assert!(errors.is_empty(), "{errors:?}");
        let [answer] = told.as_slice() else {
            panic!("{act} is answered once: {told:?}");
        };
        assert_eq!(answer.event, ACTED);
        assert_eq!(answer.wire_id, Some(request.wire_id));
        assert!(answer.is_ok_reply(), "{act}: {answer:?}");
    }

    /// Delete every blob nobody holds.
    fn sweep(&self) {
        while self.albums.sweep_blobs() {}
    }

    /// What holds the blob of `photo`.
    fn holders(&self, photo: &Value) -> Vec<GrantPlace> {
        let of = self.photos.grants().remove(&address_of(photo));
        of.into_iter().flatten().collect()
    }

    /// The kinds of what holds the blob of `photo` once `asker` let go of it and the blobs nobody
    /// holds are deleted.
    fn kinds_left(&self, asker: &Asker, photo: &Value) -> Vec<HolderKind> {
        self.photos.let_go(&asker.name);
        self.sweep();
        let holders = self.holders(photo).into_iter();
        holders.map(|place| place.kind).collect()
    }

    fn read(&self, kind: HolderKind, id: &str, handle: &str) -> Result<Vec<u8>, BlobError> {
        let holder = Holder { kind, id };
        self.photos.read(holder, handle, self.clock.now())
    }

    /// What the store keeps of the session `key` of `machine`.
    fn state(&self, machine: &str, key: &str) -> SavedState {
        let state = self.photos.state(machine, key);
        state.unwrap_or_else(|| panic!("the store keeps no {machine} {key}"))
    }

    /// The bytes the session `key` of `machine` reads by what its variable `variable` holds.
    fn read_by(&self, machine: &str, key: &str, variable: &str) -> Vec<u8> {
        let state = self.state(machine, key);
        let named = held_in(&state, variable);
        self.read(HolderKind::Session, &state.session_id, &named.handle)
            .unwrap_or_else(|error| panic!("{machine} {key} reads its {variable}: {error}"))
    }

    /// The bytes `asker` reads by the photo the event `seen` carries.
    fn read_from(&self, asker: &Asker, seen: &Seen) -> Vec<u8> {
        let named = Named::in_data(&seen.data).expect("the event names a photo");
        self.read(HolderKind::Client, &asker.name, &named.handle)
            .unwrap_or_else(|error| panic!("{} reads what it was told: {error}", asker.name))
    }
}

fn pooled<P>(machine: Machine, stores: PoolStores, sent: &Recording, clock: &Clock) -> Pooled<P>
where
    Served<P, Bare>: SessionFactory<Recording, Clock>,
    Bare: SessionHost<P>,
    P: sce_rust_runtime::saved_state::PersistentPolicy,
{
    Pool::new(
        machine,
        PoolConfig {
            owner: "server".to_string(),
            lease_ttl_ms: 600_000,
            renew_every_ms: 300_000,
        },
        Served::new(Bare),
        stores,
        sent.clone(),
        clock.clone(),
        sce_rust_metrics::none(),
    )
    .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"))
}

/// The one reference the variable `variable` of `state` holds.
fn held_in(state: &SavedState, variable: &str) -> Named {
    let held = held_by(state).remove(variable).unwrap_or_default();
    let mut held = held.into_iter();
    match (held.next(), held.next()) {
        (Some(named), None) => named,
        other => panic!("{variable} holds {other:?}"),
    }
}

fn address_of(photo: &Value) -> Address {
    let named = Named::of(photo).expect("a reference");
    unhex(&named.sha256)
        .and_then(|digest| digest.try_into().ok())
        .expect("a digest")
}

/// A photo an album says into its journal is kept by the entry when its uploader let go of it and
/// the album is gone, and a frame that reads the journal only then takes it; the photo the album
/// held itself goes with it. Red if an entry holds no grant of its own, if the end of a session ends
/// what its facts name, or if it leaves what the session held.
#[test]
fn a_blob_a_fact_names_outlives_its_session() {
    let world = World::new("noted-photos");
    let mut phone = world.joined(PHONE, 1);
    let noted = world.upload(&phone, b"noted");
    let held = world.upload(&phone, b"held to the end");
    world.asks(&mut phone, ALBUM, "note", Some(&noted), "");
    world.asks(&mut phone, ALBUM, "keep", Some(&held), "");
    let kinds = world.kinds_left(&phone, &held);
    assert_eq!(kinds, [HolderKind::Session]);

    let last = world.upload(&phone, b"in its hand as it ends");
    world.asks(&mut phone, ALBUM, "close", Some(&last), "");
    assert!(
        world.photos.state(ALBUMS, ALBUM).is_none(),
        "the album ended"
    );
    assert_eq!(world.kinds_left(&phone, &noted), [HolderKind::JournalEntry]);
    assert_eq!(world.holders(&held), [], "it went with the album");
    assert_eq!(world.photos.count(), 1, "the store keeps the noted one");

    run(&world.frames, world.frames.follow());
    assert_eq!(world.read_by(FRAMES, FRAME, "noted"), b"noted");
}

/// Each holder of one blob asks for it by a handle of its own, which no other reads it by, and a
/// reference is translated as it crosses. The text of another's handle names nothing: a request that
/// carries one is refused, and a reference an album makes of one fails its send, while one it makes
/// of its own is carried. Red if a handle crosses as it is, if it is not held to who asks by it, or
/// if a reference the session does not hold leaves it.
#[test]
fn a_handle_is_its_holders_alone() {
    let world = World::new("photos-by-handle");
    let mut phone = world.joined(PHONE, 1);
    let photo = world.upload(&phone, b"seen by three");
    world.asks(&mut phone, ALBUM, "keep", Some(&photo), "");
    world.asks(&mut phone, ALBUM, "hang", Some(&photo), "");
    run(&world.frames, world.frames.read_queues());

    let (album, frame) = (world.state(ALBUMS, ALBUM), world.state(FRAMES, FRAME));
    let of_phone = Named::of(&photo).expect("a reference");
    let of_album = held_in(&album, "kept");
    let of_frame = held_in(&frame, "hung");
    let holders = [
        (HolderKind::Client, phone.name.as_str(), &of_phone),
        (HolderKind::Session, album.session_id.as_str(), &of_album),
        (HolderKind::Session, frame.session_id.as_str(), &of_frame),
    ];
    for (kind, id, own) in holders {
        for (_, whose, named) in holders {
            assert_eq!(named.sha256, own.sha256, "one blob");
            let read = world.read(kind, id, &named.handle);
            if whose == id {
                assert_eq!(read.expect("its own"), b"seen by three");
            } else {
                let error = read.expect_err("another's handle");
                assert!(matches!(error, BlobError::Unknown), "{error}");
            }
        }
    }

    // A client that learned another's handle asks an album to keep what it names.
    for learned in [&of_album, &of_frame] {
        let Value::Object(mut members) = photo.clone() else {
            unreachable!("a reference is an object");
        };
        members[0].1 = Value::Text(learned.handle.clone());
        let data = act_data(ALBUM, "keep", Some(&Value::Object(members)), FRAME, "");
        let request = wire::request(&mut phone.ids, ACT, &data);
        let (told, errors) = world.hand(&mut phone, &request.bytes);
        let [answer] = told.as_slice() else {
            panic!("answered once: {told:?}");
        };
        let why = answer.reason.as_deref().unwrap_or_default();
        assert!(
            !answer.is_ok_reply() && why.contains("unknown_blob"),
            "{answer:?}"
        );
        let [PoolError::Endpoint { key, error }] = errors.as_slice() else {
            panic!("the host is told once: {errors:?}");
        };
        assert_eq!(key, ALBUM);
        assert!(
            matches!(error, RouterError::EventNotAdmitted { .. }),
            "{error:?}"
        );
    }
    let kept = held_in(&world.state(ALBUMS, ALBUM), "kept");
    assert_eq!(kept, of_album, "the album holds what it held");

    // An album makes a reference of a text it was given: of the frame's handle, then of its own.
    world.asks(&mut phone, ALBUM, "forge", None, &of_frame.handle);
    assert_eq!(world.frames.read_queues(), [""; 0], "nothing was sent");
    let album = world.state(ALBUMS, ALBUM);
    let errors = album.variable("errors").expect("a variable of it");
    assert_eq!(*errors, Value::Number("1".to_string()), "the send failed");
    world.asks(&mut phone, ALBUM, "forge", None, &of_album.handle);
    assert_eq!(world.frames.read_queues(), [FRAME]);
}

/// What carries a reference holds its blob while no session does: the album keeps nothing of the
/// photo it hands on, and its uploader lets go of it, before who it is for takes it in and reads it
/// whole. Red for a carrier that is not given a grant by the write that keeps it.
#[test]
fn a_reference_in_transit_is_held_by_its_carrier() {
    let world = World::new("photos-in-transit");
    let mut phone = world.joined(PHONE, 1);
    let mut viewer = world.joined(VIEWER, 2);

    // An envelope to another session, in the queue of the binding over the store.
    let photo = world.upload(&phone, b"to a frame");
    world.asks(&mut phone, ALBUM, "hang", Some(&photo), "");
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::SessionEnvelope]);
    run(&world.frames, world.frames.read_queues());
    world.sweep();
    assert_eq!(world.read_by(FRAMES, FRAME, "hung"), b"to a frame");

    // An entry of the journal, which a frame follows.
    let photo = world.upload(&phone, b"to who follows");
    world.asks(&mut phone, ALBUM, "note", Some(&photo), "");
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::JournalEntry]);
    run(&world.frames, world.frames.follow());
    world.sweep();
    assert_eq!(world.read_by(FRAMES, FRAME, "noted"), b"to who follows");

    // A delayed send, and the envelope it becomes, in the outbox of its client.
    let photo = world.upload(&phone, b"a second later");
    world.asks(&mut phone, ALBUM, "remind", Some(&photo), "");
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::DelayedSend]);
    world.clock.pass(1_000);
    run(&world.albums, world.albums.due());
    world.sweep();
    let told = world.told(&mut phone);
    let [reminded] = told.as_slice() else {
        panic!("reminded once: {told:?}");
    };
    assert_eq!(reminded.event, REMINDED);
    assert_eq!(world.read_from(&phone, reminded), b"a second later");
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::OutboxEnvelope]);

    // An event to a child and the delayed one it answers its parent with.
    let photo = world.upload(&phone, b"to a child and back");
    world.asks(&mut phone, ALBUM, "lend", Some(&photo), "");
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::DelayedSend]);
    world.clock.pass(500);
    run(&world.albums, world.albums.due());
    world.sweep();
    let kept = world.read_by(ALBUMS, ALBUM, "kept");
    assert_eq!(kept, b"to a child and back");

    // The answer of a request, in the outbox of an instance that is bound durably and in the
    // request's completion record. A repeat of the request has the instance read by it again.
    let photo = world.upload(&phone, b"answered in an outbox");
    let look = wire::request(&mut phone.ids, LOOK, &look_data(ALBUM, &photo));
    let told = world.looks(&mut phone, &look);
    let [looked] = told.as_slice() else {
        panic!("answered once: {told:?}");
    };
    let kinds = world.kinds_left(&phone, &photo);
    assert_eq!(kinds, [HolderKind::OutboxEnvelope, HolderKind::Completion]);
    assert_eq!(
        world.looks(&mut phone, &look),
        [],
        "its outbox holds the one"
    );
    assert_eq!(world.read_from(&phone, looked), b"answered in an outbox");
    world.acknowledged(&phone);
    assert_eq!(world.kinds_left(&phone, &photo), [HolderKind::Completion]);

    // The answer an instance that is not bound durably is given, kept for a repeat of its request.
    let photo = world.upload(&viewer, b"answered twice");
    let look = wire::request(&mut viewer.ids, LOOK, &look_data(ALBUM, &photo));
    for _ in 0..2 {
        let told = world.looks(&mut viewer, &look);
        let [looked] = told.as_slice() else {
            panic!("answered each time: {told:?}");
        };
        assert_eq!(world.read_from(&viewer, looked), b"answered twice");
        assert_eq!(world.kinds_left(&viewer, &photo), [HolderKind::KeptReply]);
    }
}

/// An album whose first event ends it is never written, and holds nothing of the photo it was given
/// afterwards. Red if a run that is not written leaves a grant, or what it took in is given one.
#[test]
fn a_run_never_written_ends_its_grants() {
    let world = World::new("photos-never-written");
    let mut phone = world.joined(PHONE, 1);
    let photo = world.upload(&phone, b"in its hand as it ends");
    world.asks(&mut phone, ALBUM, "close", Some(&photo), "");
    assert!(
        world.photos.state(ALBUMS, ALBUM).is_none(),
        "nothing is written of the album"
    );
    assert_eq!(world.kinds_left(&phone, &photo), []);
    assert_eq!(world.photos.count(), 0, "the store keeps no blob");
}
