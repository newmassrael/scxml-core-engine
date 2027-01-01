// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blobs the sessions of a pool hold (docs/adr/0153, D3 and D4; the protocol is
//! docs/formal/BlobStore.tla).
//!
//! A session asks for a blob by a handle, which is the grant of that session alone. So a reference
//! is translated where it crosses, by the door the machine was given ([`BlobDoor`]), and the store
//! holds a grant for everything that keeps one. Every grant a session of a key's tree has, and every
//! one of a send its state keeps waiting, is written by the write that keeps its checkpoint:
//!
//! * **What the checkpoint reaches is what is held.** The write names each reference of the state it
//!   keeps, and of the answers kept beside it, that the store holds no grant of yet, and ends each
//!   grant they name no more
//!   ([`Ledger::plan`]). A reference a run took in and let go is never written; neither is any of a
//!   run that is not kept.
//! * **What is written beside the state has its own.** An entry of the journal, an observation and an
//!   envelope to a session of another machine name the blobs they hold in transit, and the same
//!   write gives each its grant as it appends it ([`Ledger::addresses`]).
//! * **A digest proves nothing.** A reference in transit is taken in only where the blob is known to
//!   have crossed: a session of the tree held it where it left, or the envelope, the entry or the
//!   waiting send that brought it holds a grant of it ([`BlobSide::brought`]).
//!
//! What a session knows of its blobs is read from the store when it is loaded, and is its [`Ledger`]'s
//! from then on.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::{Arc, Mutex};

use sce_forge_runtime::codec::SceCursor;
use sce_rust_runtime::saved_state::{
    blobs_reached, BlobHolder, BlobName, BlobPaths, BlobPlaces, SavedInvokes, SavedState,
};
use sce_rust_runtime::{BlobDoor, BlobInTransit};
use sce_rust_session_store::blob::{
    address_named, named_by, BlobHandles, Grant, GrantChange, GrantPlace, Holder, HolderKind,
};
use sce_rust_session_store::{Address, BlobForm, BlobStore, Failure};

use super::reader::Unhanded;
use super::{lock, Pool, SessionFactory};
use crate::checkpoint::Checkpoint;
use crate::endpoint::{Environment, Transport};
use crate::generated::envelope::Envelope;
use crate::router::payload_text;

/// How many rows [`Pool::sweep_blobs`] deletes in one transaction at most: a chunk of a blob is one,
/// of at most a mebibyte, and every save of a session waits for it.
const SWEPT_TOGETHER: usize = 8;

/// A blob that is kept: its address, and how many bytes the store says it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Blob {
    address: Address,
    size: u64,
}

impl Blob {
    /// How a reference in transit says it.
    fn in_transit(self) -> BlobInTransit {
        BlobInTransit {
            size: self.size,
            sha256: named_by(&self.address),
        }
    }
}

/// What a pool keeps the blobs of its sessions by.
pub(super) struct BlobSide {
    store: Arc<dyn BlobStore>,
    handles: Arc<dyn BlobHandles>,
    /// Where a state of the pool's machine holds a reference.
    places: &'static BlobPlaces,
    /// Where an event a session of its tree takes or says holds one.
    events: BlobPaths,
}

impl BlobSide {
    pub(super) fn new(
        store: Arc<dyn BlobStore>,
        handles: Arc<dyn BlobHandles>,
        places: &'static BlobPlaces,
    ) -> Self {
        Self {
            store,
            handles,
            places,
            events: BlobPaths::of_events(places),
        }
    }

    /// The handle `holder` has the blob of `address` by: the store's own of what the store names.
    fn handle(&self, holder: Holder<'_>, address: &Address) -> String {
        if holder.kind.is_the_stores() {
            named_by(address)
        } else {
            self.handles.handle(holder, address)
        }
    }

    /// The blobs `holder` has a grant of at `now`. A handle says of which blob it was made, so a grant
    /// changed on the medium to name another is none, and neither is one of a blob whose row was.
    fn granted(&self, holder: Holder<'_>, now: u64) -> Result<Vec<(GrantPlace, Blob)>, Failure> {
        let mut granted = Vec::new();
        for row in self.store.blob_grants_of(holder)? {
            if row.place.handle != self.handle(holder, &row.address) {
                continue;
            }
            let held = self.store.held_blob(holder, &row.place.handle, now)?;
            if let Some(held) = held.filter(|held| matches!(held.form, BlobForm::Clear { .. })) {
                let (address, size) = (held.address, held.size);
                granted.push((row.place, Blob { address, size }));
            }
        }
        Ok(granted)
    }

    /// The blobs `carrier` holds, an entry the store keeps whose event `event` with `data` a session is
    /// about to take in: the store is asked only where the data names one.
    pub(super) fn brought(
        &self,
        carrier: Holder<'_>,
        event: &str,
        data: &str,
        now: u64,
    ) -> Result<Vec<Blob>, Failure> {
        let mut named = false;
        self.events.each(event, data, &mut |_| named = true);
        if !named {
            return Ok(Vec::new());
        }
        let granted = self.granted(carrier, now)?;
        Ok(granted.into_iter().map(|(_, blob)| blob).collect())
    }
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// Delete what nobody holds any more of the blobs of the store, one piece of it: the grants whose
    /// end came, the uploads nobody finished, and the blobs of which no grant is left (docs/adr/0153,
    /// D4). Whether there is more; the host calls this on its own schedule until there is none, and
    /// again now and then. What is not deleted yet is read by nobody.
    pub fn sweep_blobs(&self) -> bool {
        let Some(side) = &self.blob_side else {
            return false;
        };
        match side.store.sweep_blobs(self.wall_now(), SWEPT_TOGETHER) {
            Ok(more) => more,
            Err(failure) => {
                self.away(None, failure);
                false
            }
        }
    }

    /// [`BlobSide::brought`] of a row a reader is about to hand. A store that did not answer is told
    /// to the host, and the row waits for the next reading.
    pub(super) fn brought(
        &self,
        side: &BlobSide,
        carrier: Holder<'_>,
        event: &str,
        data: &str,
    ) -> Result<Vec<Blob>, Unhanded> {
        side.brought(carrier, event, data, self.wall_now())
            .map_err(|failure| match self.away(None, failure) {
                Some(_) => Unhanded::StoreAway,
                None => Unhanded::NotNow,
            })
    }
}

/// The event `envelope` carries and its data as the machine reads it; `None` for bytes that are no
/// envelope, and for data no machine is handed.
pub(super) fn event_of(envelope: &[u8]) -> Option<(String, String)> {
    let envelope = Envelope::decode(&mut SceCursor::new(envelope)).ok()?;
    let data = payload_text(&envelope).ok()?;
    Some((envelope.event_type.to_string(), data))
}

/// Whether the store holds a grant, as far as this process knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InStore {
    /// It was taken in by the run since the last write.
    No,
    Yes,
    /// A write that gives or ends it was made and not answered as kept: the next one says it again.
    Unsure,
}

#[derive(Debug, Clone, Copy)]
struct Granted {
    blob: Blob,
    in_store: InStore,
}

/// A change a write makes to the grants of a session, as [`Ledger::settle`] is told of it once it is
/// kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Moved {
    Given { place: GrantPlace, address: Address },
    Ended { place: GrantPlace },
}

impl Moved {
    /// The change as a write names it.
    pub(super) fn change(&self) -> GrantChange<'_> {
        fn of(place: &GrantPlace) -> Holder<'_> {
            Holder {
                kind: place.kind,
                id: &place.holder,
            }
        }
        match self {
            Moved::Given { place, address } => GrantChange::Give {
                address,
                grant: Grant {
                    holder: of(place),
                    handle: &place.handle,
                    until_ms: None,
                    by: None,
                    sealed: &[],
                },
            },
            Moved::Ended { place } => GrantChange::End {
                holder: of(place),
                handle: &place.handle,
            },
        }
    }
}

#[derive(Default)]
struct Known {
    /// The grants of the sessions of the tree, of the sends their states keep waiting, and of the
    /// answers the host keeps for requests that come again.
    grants: BTreeMap<GrantPlace, Granted>,
    /// How many bytes each blob has that a session of the tree may be given: one a session held where
    /// it left since the last write kept, and one a carrier holds.
    crossed: BTreeMap<Address, u64>,
}

/// What the sessions of one key's tree hold of blobs while this process serves the key: the door
/// their references pass as they run, and what the next write makes of their grants.
pub(super) struct Ledger {
    side: Arc<BlobSide>,
    known: Mutex<Known>,
}

impl Ledger {
    /// What the store holds at `now` for the tree whose state is `state`; nothing for one just started.
    pub(super) fn load(
        side: &Arc<BlobSide>,
        state: Option<&SavedState>,
        now: u64,
    ) -> Result<Self, Failure> {
        let mut known = Known::default();
        for (place, session) in state
            .map(sessions_of)
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            // What a session answered is kept by the host for the whole tree, under its root.
            let kinds: &[HolderKind] = if place == 0 {
                &[
                    HolderKind::Session,
                    HolderKind::DelayedSend,
                    HolderKind::KeptReply,
                    HolderKind::Completion,
                ]
            } else {
                &[HolderKind::Session, HolderKind::DelayedSend]
            };
            for kind in kinds {
                let holder = Holder {
                    kind: *kind,
                    id: session,
                };
                for (place, blob) in side.granted(holder, now)? {
                    let in_store = InStore::Yes;
                    known.grants.insert(place, Granted { blob, in_store });
                }
            }
        }
        known.crossed = carried(&known.grants);
        Ok(Self {
            side: Arc::clone(side),
            known: Mutex::new(known),
        })
    }

    /// A session takes in what a carrier that holds `blobs` brought ([`BlobSide::brought`]).
    pub(super) fn cross(&self, blobs: &[Blob]) {
        let crossed = blobs.iter().map(|blob| (blob.address, blob.size));
        lock(&self.known).crossed.extend(crossed);
    }

    /// The address of each of `blobs`, which something written beside the state names in transit, each
    /// once: one that did not cross is a digest somebody wrote, and is given no grant.
    pub(super) fn addresses<'b>(
        &self,
        blobs: impl IntoIterator<Item = &'b BlobInTransit>,
    ) -> Vec<Address> {
        let known = lock(&self.known);
        let mut addresses = Vec::new();
        for address in blobs
            .into_iter()
            .filter_map(|blob| address_named(&blob.sha256))
        {
            if known.crossed.contains_key(&address) && !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        addresses
    }

    /// [`Self::addresses`] of what the event of `envelope` names.
    pub(super) fn addresses_of(&self, envelope: &[u8]) -> Vec<Address> {
        let Some((event, data)) = event_of(envelope) else {
            return Vec::new();
        };
        let mut named = Vec::new();
        self.side.events.each(&event, &data, &mut |name| {
            if let BlobName::InTransit(blob) = name {
                named.push(blob);
            }
        });
        self.addresses(&named)
    }

    /// What the write that keeps `checkpoint` makes of the grants: a grant for each reference it
    /// reaches that the store holds none for, and the end of each it reaches no more. Until the write
    /// is told kept ([`Self::settle`]) the store may hold either.
    pub(super) fn plan(&self, checkpoint: &Checkpoint) -> Vec<Moved> {
        let state = &checkpoint.state;
        let mut known = lock(&self.known);
        let known = &mut *known;
        let mut reached = BTreeMap::new();
        blobs_reached(self.side.places, state, &mut |holder, name| {
            let holder = match holder {
                BlobHolder::Session(id) => Holder {
                    kind: HolderKind::Session,
                    id,
                },
                BlobHolder::Waiting { session: id, .. } => Holder {
                    kind: HolderKind::DelayedSend,
                    id,
                },
            };
            if let Some((place, blob)) = self.names(known, holder, name) {
                reached.insert(place, blob);
            }
        });
        if self.side.events.any() {
            for (kind, answer) in answers_of(checkpoint) {
                let holder = Holder {
                    kind,
                    id: &state.session_id,
                };
                let Some((event, data)) = event_of(answer) else {
                    continue;
                };
                self.side.events.each(&event, &data, &mut |name| {
                    if let Some((place, blob)) = self.names(known, holder, name) {
                        reached.insert(place, blob);
                    }
                });
            }
        }
        let mut moved = Vec::new();
        for (place, held) in &mut known.grants {
            if held.in_store != InStore::No && !reached.contains_key(place) {
                held.in_store = InStore::Unsure;
                let place = place.clone();
                moved.push(Moved::Ended { place });
            }
        }
        for (place, blob) in reached {
            let in_store = InStore::No;
            let held = known
                .grants
                .entry(place.clone())
                .or_insert(Granted { blob, in_store });
            if held.in_store != InStore::Yes {
                held.in_store = InStore::Unsure;
                let address = blob.address;
                moved.push(Moved::Given { place, address });
            }
        }
        moved
    }

    /// The end of every grant of the tree, for the write that removes its session.
    pub(super) fn ended(&self) -> Vec<Moved> {
        lock(&self.known)
            .grants
            .iter()
            .filter(|(_, held)| held.in_store != InStore::No)
            .map(|(place, _)| Moved::Ended {
                place: place.clone(),
            })
            .collect()
    }

    /// The write that made `moved` is kept. What the run took in and its state does not reach is held
    /// by nobody, and what crossed since the write before is taken in by now.
    pub(super) fn settle(&self, moved: &[Moved]) {
        let mut known = lock(&self.known);
        let known = &mut *known;
        for moved in moved {
            match moved {
                Moved::Given { place, .. } => {
                    if let Some(held) = known.grants.get_mut(place) {
                        held.in_store = InStore::Yes;
                    }
                }
                Moved::Ended { place } => {
                    known.grants.remove(place);
                }
            }
        }
        known.grants.retain(|_, held| held.in_store != InStore::No);
        known.crossed = carried(&known.grants);
    }

    /// The grant `name` is, of a reference `holder` holds, and its blob; `None` where it has none: a
    /// reference a document wrote by hand.
    fn names(
        &self,
        known: &Known,
        holder: Holder<'_>,
        name: BlobName<'_>,
    ) -> Option<(GrantPlace, Blob)> {
        match name {
            BlobName::Handle { handle, .. } => {
                let place = place(holder, handle.to_string());
                let held = known.grants.get(&place)?.blob;
                Some((place, held))
            }
            BlobName::InTransit(blob) => self.given(known, holder, &address_named(&blob.sha256)?),
        }
    }

    /// The grant `holder` has of the blob of `address`, or has from now on where the blob crossed.
    fn given(
        &self,
        known: &Known,
        holder: Holder<'_>,
        address: &Address,
    ) -> Option<(GrantPlace, Blob)> {
        let place = place(holder, self.side.handle(holder, address));
        let blob = match known.grants.get(&place) {
            Some(held) => held.blob,
            None => Blob {
                address: *address,
                size: *known.crossed.get(address)?,
            },
        };
        Some((place, blob))
    }
}

impl BlobDoor for Ledger {
    fn held(&self, session: &str, handle: &str) -> Option<BlobInTransit> {
        let mut known = lock(&self.known);
        let holder = Holder {
            kind: HolderKind::Session,
            id: session,
        };
        let blob = known.grants.get(&place(holder, handle.to_string()))?.blob;
        known.crossed.insert(blob.address, blob.size);
        Some(blob.in_transit())
    }

    fn take(&self, session: &str, blob: &BlobInTransit) -> Option<String> {
        let mut known = lock(&self.known);
        let holder = Holder {
            kind: HolderKind::Session,
            id: session,
        };
        let (place, blob) = self.given(&known, holder, &address_named(&blob.sha256)?)?;
        let handle = place.handle.clone();
        let in_store = InStore::No;
        known
            .grants
            .entry(place)
            .or_insert(Granted { blob, in_store });
        Some(handle)
    }
}

fn place(holder: Holder<'_>, handle: String) -> GrantPlace {
    GrantPlace {
        kind: holder.kind,
        holder: holder.id.to_string(),
        handle,
    }
}

/// The blobs of those of `grants` a carrier holds, which whoever takes the carrier in is given.
fn carried(grants: &BTreeMap<GrantPlace, Granted>) -> BTreeMap<Address, u64> {
    grants
        .iter()
        .filter(|(place, _)| place.kind != HolderKind::Session)
        .map(|(_, held)| (held.blob.address, held.blob.size))
        .collect()
}

/// The answers `checkpoint` keeps for requests that come again, each as its envelope, with the kind of
/// what holds it: a reply kept in its sender's window (docs/adr/0107, D4), and the completion record of
/// an instance's request (docs/adr/0113, D5).
fn answers_of(checkpoint: &Checkpoint) -> impl Iterator<Item = (HolderKind, &[u8])> {
    checkpoint
        .endpoints
        .iter()
        .flat_map(|section| &section.router.senders)
        .flat_map(|sender| {
            let replies = sender
                .replies
                .iter()
                .filter_map(|kept| Some((HolderKind::KeptReply, kept.reply.as_deref()?)));
            let records = sender
                .records
                .iter()
                .flat_map(|records| &records.kept)
                .filter_map(|kept| Some((HolderKind::Completion, kept.reply.as_deref()?)));
            replies.chain(records)
        })
}

/// The ids of the sessions whose states `state` holds, the root's first.
fn sessions_of(state: &SavedState) -> Vec<&str> {
    let mut sessions = Vec::new();
    let mut left = alloc::vec![state];
    while let Some(state) = left.pop() {
        sessions.push(state.session_id.as_str());
        // A state of the first format holds nothing of a child but its id.
        if let SavedInvokes::Resumed(children) = &state.invokes {
            left.extend(children.iter().map(|child| &child.session));
        }
    }
    sessions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checkpoint::{EndpointSection, ReplyState, RouterState, SenderState};
    use crate::generated::payload_codec::PayloadCodec;
    use crate::router::within;
    use alloc::format;
    use alloc::vec;
    use sce_rust_runtime::json::Value;
    use sce_rust_runtime::saved_state::{BlobPlace, HeldStep};
    use sce_rust_session_store::blob_conformance::{holders_of, keep_one};
    use sce_rust_session_store::{MemoryStore, SessionStore, Write, WriteError};

    /// A machine that holds a picture, and sends and takes one in `photo.added`.
    static SHELF: BlobPlaces = BlobPlaces {
        variables: &[BlobPlace {
            of: "picture",
            path: &[],
        }],
        events: &[BlobPlace {
            of: "photo.added",
            path: &[HeldStep::Field("photo")],
        }],
        children: &[],
    };

    const A: Address = [0xA1; 32];
    const B: Address = [0xB2; 32];
    const UPLOADER: Holder<'static> = Holder {
        kind: HolderKind::Client,
        id: "phone/a1",
    };
    const ROOM: Holder<'static> = Holder {
        kind: HolderKind::Session,
        id: "s1",
    };

    /// Handles that spell out their holder and their blob, in place of a key's.
    struct Spelled;

    impl BlobHandles for Spelled {
        fn handle(&self, holder: Holder<'_>, address: &Address) -> String {
            format!("{}/{}/{}", holder.kind.number(), holder.id, address[0])
        }
    }

    fn side(store: &MemoryStore) -> Arc<BlobSide> {
        let store: Arc<dyn BlobStore> = Arc::new(store.clone());
        Arc::new(BlobSide::new(store, Arc::new(Spelled), &SHELF))
    }

    /// A store in which a client uploaded the blobs at A and B.
    fn uploaded() -> MemoryStore {
        let store = MemoryStore::new();
        for address in [A, B] {
            keep_one(
                &store,
                &address,
                UPLOADER,
                &Spelled.handle(UPLOADER, &address),
            );
        }
        store
    }

    fn in_transit(address: &Address) -> BlobInTransit {
        BlobInTransit {
            size: 8,
            sha256: named_by(address),
        }
    }

    fn blob(address: Address) -> Blob {
        Blob { address, size: 8 }
    }

    /// The checkpoint of the session `s1` whose picture is the blob it has under `handle`, which keeps
    /// `reply` for a request that comes again.
    fn checkpoint(handle: &str, reply: Option<Vec<u8>>) -> Checkpoint {
        let picture = Value::Object(vec![
            ("handle".to_string(), Value::Text(handle.to_string())),
            ("size".to_string(), Value::Text("8".to_string())),
            ("sha256".to_string(), Value::Text(String::new())),
        ]);
        Checkpoint {
            sequence: 1,
            clean: false,
            state: SavedState {
                shape: "shelf".to_string(),
                configuration: vec!["open".to_string()],
                current: "open".to_string(),
                variables: vec![("picture".to_string(), picture)],
                history: Vec::new(),
                pending: Vec::new(),
                invokes: SavedInvokes::Resumed(Vec::new()),
                session_id: ROOM.id.to_string(),
                incarnation: None,
                invoke_starts: Vec::new(),
                host_invokes: Vec::new(),
                host_invoke_starts: Vec::new(),
                host_invoke_token: 0,
                auto_send_seq: 0,
                external: Vec::new(),
                links: Vec::new(),
                revisions: Vec::new(),
                features: None,
            },
            endpoints: vec![EndpointSection {
                machine: "rooms".to_string(),
                router: RouterState {
                    senders: vec![SenderState {
                        source: "lobby".to_string(),
                        window: Vec::new(),
                        next: None,
                        held: Vec::new(),
                        replies: vec![ReplyState {
                            request: [1; 16],
                            invoke: [2; 16],
                            reply,
                        }],
                        durable: false,
                        records: None,
                    }],
                    ..RouterState::default()
                },
                retries: Vec::new(),
                calls: Vec::new(),
                values: Vec::new(),
            }],
            followed: BTreeMap::new(),
            queues: BTreeMap::new(),
            pulled: BTreeMap::new(),
            tables: None,
        }
    }

    fn envelope(address: &Address) -> Vec<u8> {
        let data = format!(
            r#"{{"photo":{{"handle":"","size":"8","sha256":"{}"}}}}"#,
            named_by(address)
        );
        Envelope {
            source: within("rooms").expect("a machine's name"),
            event_type: within("photo.added").expect("an event's name"),
            datacontenttype: PayloadCodec::Json,
            data: within(data.as_bytes()).expect("data within its bound"),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// Make `moved` in `store`, as the write of a session does.
    fn write(store: &MemoryStore, moved: &[Moved]) -> Result<(), WriteError> {
        let lease = store.acquire("r1", "p1", 1_000, 0).expect("a lease");
        let version = store
            .get("r1")
            .expect("a read")
            .map_or(0, |held| held.version);
        let blobs: Vec<GrantChange<'_>> = moved.iter().map(Moved::change).collect();
        store
            .write(
                "r1",
                &Write {
                    blobs: &blobs,
                    ..Write::put(b"state", None, version, lease.fence)
                },
            )
            .map(|_| ())
    }

    /// Who holds the blob at `address` beside who uploaded it.
    fn holders(store: &MemoryStore, address: &Address) -> Vec<(HolderKind, String)> {
        holders_of(store, address)
            .into_iter()
            .filter(|place| place.kind != UPLOADER.kind)
            .map(|place| (place.kind, place.holder))
            .collect()
    }

    /// D4: the write that keeps a state gives a grant for each reference it reaches and ends each it
    /// reaches no more, once each when it is kept and again while it is not known to be. Red if a
    /// reference taken in and let go in one run is written, if a write whose answer was lost is taken
    /// for made, or if one that is kept is made again.
    #[test]
    fn a_write_gives_what_its_state_reaches_and_ends_what_it_left() {
        let store = uploaded();
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        ledger.cross(&[blob(A), blob(B)]);
        let [a, b] = [A, B].map(|address| {
            ledger
                .take(ROOM.id, &in_transit(&address))
                .expect("it crossed")
        });
        assert_eq!(a, Spelled.handle(ROOM, &A));

        let lost = ledger.plan(&checkpoint(&a, None));
        assert!(matches!(lost.as_slice(), [Moved::Given { address, .. }] if *address == A));
        let again = ledger.plan(&checkpoint(&a, None));
        assert_eq!(again, lost, "the store may hold it or not");
        write(&store, &again).expect("a write");
        ledger.settle(&again);
        assert_eq!(holders(&store, &A), [(ROOM.kind, ROOM.id.to_string())]);
        assert_eq!(holders(&store, &B), []);
        assert_eq!(ledger.plan(&checkpoint(&a, None)), []);
        assert_eq!(ledger.held(ROOM.id, &b), None, "let go unwritten");

        ledger.cross(&[blob(B)]);
        ledger.take(ROOM.id, &in_transit(&B)).expect("it crossed");
        let moved = ledger.plan(&checkpoint(&b, None));
        assert!(
            matches!(moved.as_slice(), [Moved::Ended { place }, Moved::Given { address, .. }]
                if place.handle == a && *address == B),
            "{moved:?}"
        );
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        assert_eq!(holders(&store, &A), []);
        assert_eq!(holders(&store, &B), [(ROOM.kind, ROOM.id.to_string())]);

        let ended = ledger.ended();
        assert!(matches!(ended.as_slice(), [Moved::Ended { place }] if place.handle == b));
    }

    /// D3: a digest is no proof that its blob may be had. A session is given a reference in transit
    /// where the blob crossed: a session of its tree held it where it left, or a carrier brought it. Red
    /// if one that did not is taken in, or is given to what is written beside the state.
    #[test]
    fn a_digest_somebody_wrote_gives_nothing() {
        let store = uploaded();
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        assert_eq!(ledger.take(ROOM.id, &in_transit(&A)), None);
        assert_eq!(ledger.addresses(&[in_transit(&A)]), Vec::<Address>::new());
        assert_eq!(ledger.addresses_of(&envelope(&A)), Vec::<Address>::new());
        assert_eq!(ledger.held(ROOM.id, &Spelled.handle(ROOM, &A)), None);

        ledger.cross(&[blob(A)]);
        let handle = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        assert_eq!(ledger.addresses_of(&envelope(&A)), [A]);
        assert_eq!(ledger.addresses(&[in_transit(&A), in_transit(&A)]), [A]);
        assert_eq!(ledger.held("s2", &handle), None, "another session's");

        // A child the session hands it to, while no write was made.
        let moved = ledger.plan(&checkpoint(&handle, None));
        ledger.settle(&moved);
        assert_eq!(
            ledger.take("s2", &in_transit(&A)),
            None,
            "it crossed before"
        );
        assert_eq!(ledger.held(ROOM.id, &handle), Some(in_transit(&A)));
        let of_child = ledger.take("s2", &in_transit(&A)).expect("it crossed");
        assert_ne!(of_child, handle);
    }

    /// D4: an answer kept for a request that comes again holds what it names, and a restore finds it,
    /// with what the state holds, in the store. Red if the blob of an answer is collected while the
    /// answer may be sent again, or if a session that is loaded holds nothing until it is written.
    #[test]
    fn what_a_checkpoint_keeps_is_held_again_after_a_restore() {
        let store = uploaded();
        let side = side(&store);
        let ledger = Ledger::load(&side, None, 0).expect("nothing to read");
        ledger.cross(&[blob(A), blob(B)]);
        let handle = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        let kept = checkpoint(&handle, Some(envelope(&B)));
        let moved = ledger.plan(&kept);
        write(&store, &moved).expect("a write");
        let of_room = |kind| vec![(kind, ROOM.id.to_string())];
        assert_eq!(holders(&store, &A), of_room(HolderKind::Session));
        assert_eq!(holders(&store, &B), of_room(HolderKind::KeptReply));

        let restored = Ledger::load(&side, Some(&kept.state), 0).expect("its grants");
        assert_eq!(restored.plan(&kept), []);
        assert_eq!(restored.held(ROOM.id, &handle), Some(in_transit(&A)));
        assert_eq!(restored.addresses_of(&envelope(&B)), [B], "sent again");
        let moved = restored.plan(&checkpoint(&handle, None));
        write(&store, &moved).expect("a write");
        assert_eq!(holders(&store, &B), []);
    }

    /// D3: a grant is held to its handle, which its blob is a part of. Red if a grant changed on the
    /// medium to name another blob hands its holder that one.
    #[test]
    fn a_grant_of_another_blob_under_a_handle_is_none() {
        let store = uploaded();
        let state = checkpoint("", None).state;
        let of_a = Spelled.handle(ROOM, &A);
        let given = GrantChange::Give {
            address: &B,
            grant: Grant {
                holder: ROOM,
                handle: &of_a,
                until_ms: None,
                by: None,
                sealed: &[],
            },
        };
        assert!(store.change_grants(&[given]).expect("a grant"));
        let ledger = Ledger::load(&side(&store), Some(&state), 0).expect("its grants");
        assert_eq!(ledger.held(ROOM.id, &of_a), None);
    }

    /// D4: a carrier is asked what it holds where its event names a blob, and answers its own alone.
    #[test]
    fn a_carrier_brings_the_blobs_it_holds() {
        let store = uploaded();
        let side = side(&store);
        let (event, data) = event_of(&envelope(&A)).expect("an envelope");
        let brought = |holder| side.brought(holder, &event, &data, 0).expect("a read");
        assert_eq!(brought(ROOM), []);
        let handle = Spelled.handle(ROOM, &A);
        let given = GrantChange::Give {
            address: &A,
            grant: Grant {
                holder: ROOM,
                handle: &handle,
                until_ms: None,
                by: None,
                sealed: &[],
            },
        };
        assert!(store.change_grants(&[given]).expect("a grant"));
        assert_eq!(brought(ROOM), [blob(A)]);
        let named_nothing = side.brought(ROOM, "photo.removed", &data, 0);
        assert_eq!(named_nothing.expect("nothing is asked"), []);
    }
}
