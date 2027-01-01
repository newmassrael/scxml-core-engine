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
//! * **A client asks by handles of its own.** Its envelope names a blob by the handle the client was
//!   given, which the store is asked for before the envelope is taken in ([`Ledger::arriving`]), and
//!   what it is sent names one the same way ([`BlobCrossing`]). Each blob it names or is told of is
//!   leased to it again by the session's next write.
//! * **A host answers in transit.** What an invocation made is held for it where its result is kept
//!   (`ExchangeStore::keep_result`), and the write that keeps the session past the invocation gives
//!   the session its own grant as that one ends ([`BlobDoor::brought`]).
//! * **A published value is a carrier.** Its row in the changelog names its blobs in transit and holds
//!   a grant of each ([`Ledger::published`]); a subscriber is told of them by handles of its own, and
//!   leased them, as the row leaves the store ([`RowBlobs`]), with no session asked.
//!
//! What a session knows of its blobs is read from the store when it is loaded, and is its [`Ledger`]'s
//! from then on.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::{Arc, Mutex};

use sce_forge_runtime::codec::SceCursor;
use sce_rust_runtime::record_cbor;
use sce_rust_runtime::saved_state::{
    blobs_reached, BlobHolder, BlobName, BlobPaths, BlobPlaces, NamedBlob, SavedInvokes, SavedState,
};
use sce_rust_runtime::{BlobDoor, BlobInTransit};
use sce_rust_session_store::blob::{
    address_named, named_by, BlobHandles, Grant, GrantChange, GrantPlace, Holder, HolderKind,
};
use sce_rust_session_store::{Address, BlobForm, BlobStore, Conflict, Failure, ValueRow};

use super::reader::Unhanded;
use super::{lock, Pool, SessionFactory};
use crate::checkpoint::Checkpoint;
use crate::endpoint::{BlobCrossing, Environment, Told, Transport};
use crate::generated::envelope::Envelope;
use crate::peers::{instance_of, BlobReach, Machine, PeerLink, Subscribable};
use crate::router::payload_text;
use crate::values::RowBlobs;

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

/// Why an event is refused that names a blob its sender does not hold: the same words whether or not
/// the store has the blob.
const UNKNOWN: &str = "it names a blob its sender does not hold (unknown_blob)";

/// What a pool keeps the blobs of its sessions by.
pub(super) struct BlobSide {
    /// The pool's machine, whose peers a reference crosses to and from.
    machine: Machine,
    store: Arc<dyn BlobStore>,
    handles: Arc<dyn BlobHandles>,
    /// Where a state of the pool's machine holds a reference.
    places: &'static BlobPlaces,
    /// Where an event a session of its tree takes or says holds one.
    events: BlobPaths,
    /// Where a variable of the pool's machine holds one.
    variables: BlobPaths,
}

impl BlobSide {
    pub(super) fn new(
        machine: Machine,
        store: Arc<dyn BlobStore>,
        handles: Arc<dyn BlobHandles>,
        places: &'static BlobPlaces,
    ) -> Self {
        Self {
            machine,
            store,
            handles,
            places,
            events: BlobPaths::of_events(places),
            variables: BlobPaths::of_variables(places),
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

    /// What `peer`, as the router names it, does with a reference: what its binding says, or that of
    /// the machine whose instance or session it is.
    fn reach(&self, peer: &str) -> BlobReach {
        let bound = |name: &str| {
            let peers = self.machine.peers;
            peers.iter().find(|bound| bound.name == name)
        };
        let of_instance = || {
            let (machine, _) = instance_of(peer)?;
            self.machine.open_peer(machine).map(|open| &open.peer)
        };
        let of_session = || {
            let (machine, _) = peer.split_once('/')?;
            bound(machine).filter(|bound| matches!(bound.link, PeerLink::Store { .. }))
        };
        bound(peer)
            .or_else(of_instance)
            .or_else(of_session)
            .map_or(BlobReach::Nothing, |bound| bound.link.blob_reach())
    }

    /// The reference `peer` is told `blob` by, and `named` the grant it is leased; one that names
    /// nothing for a party that cannot ask the store, and where there is no blob.
    fn reference_for(
        &self,
        peer: &str,
        blob: Option<Blob>,
        named: &mut BTreeMap<GrantPlace, Blob>,
    ) -> NamedBlob {
        let (Some(blob), BlobReach::Client { .. }) = (blob, self.reach(peer)) else {
            return NamedBlob::nothing();
        };
        let handle = self.handle(client(peer), &blob.address);
        named.insert(place(client(peer), handle.clone()), blob);
        NamedBlob {
            handle,
            blob: blob.in_transit(),
        }
    }

    /// The lease, from `now` on, of each blob of `named`, which clients named or were told of.
    fn leases<'k>(
        &'k self,
        named: &'k BTreeMap<GrantPlace, Blob>,
        now: u64,
    ) -> impl Iterator<Item = Moved> + 'k {
        named.iter().filter_map(move |(place, blob)| {
            let BlobReach::Client { lease_ms } = self.reach(&place.holder) else {
                return None;
            };
            Some(Moved::Leased {
                place: place.clone(),
                address: blob.address,
                until_ms: now.saturating_add(lease_ms),
            })
        })
    }

    /// Begin the lease of each blob of `named` at `now`, for what is told in no write of a session:
    /// `false`, leasing none, when the store keeps one of them no more.
    fn lease(&self, named: &BTreeMap<GrantPlace, Blob>, now: u64) -> Result<bool, Failure> {
        let leases: Vec<Moved> = self.leases(named, now).collect();
        if leases.is_empty() {
            return Ok(true);
        }
        let changes: Vec<GrantChange<'_>> = leases.iter().map(Moved::change).collect();
        self.store.change_grants(&changes)
    }

    /// The blob `holder` has under `handle` at `now`. A handle says of which blob it was made, so a
    /// grant changed on the medium to name another is none, and neither is one of a blob whose row was.
    fn held(&self, holder: Holder<'_>, handle: &str, now: u64) -> Result<Option<Blob>, Failure> {
        let held = self.store.held_blob(holder, handle, now)?;
        Ok(held
            .filter(|held| matches!(held.form, BlobForm::Clear { .. }))
            .filter(|held| handle == self.handle(holder, &held.address))
            .map(|held| Blob {
                address: held.address,
                size: held.size,
            }))
    }

    /// The blobs `holder` has a grant of at `now`.
    fn granted(&self, holder: Holder<'_>, now: u64) -> Result<Vec<(GrantPlace, Blob)>, Failure> {
        let mut granted = Vec::new();
        for row in self.store.blob_grants_of(holder)? {
            if let Some(blob) = self.held(holder, &row.place.handle, now)? {
                granted.push((row.place, blob));
            }
        }
        Ok(granted)
    }

    /// The handles the event of `envelope`, one a client sent or is sent, names blobs by, each once.
    fn handles_in(&self, envelope: &[u8]) -> BTreeSet<String> {
        let mut handles = BTreeSet::new();
        if let Some((event, data)) = event_of(envelope) {
            self.events.each(&event, &data, &mut |name| {
                if let BlobName::Handle { handle, .. } = name {
                    handles.insert(handle.to_string());
                }
            });
        }
        handles
    }

    /// The blobs that `peer` has a grant of at `now` among those `envelope`, which its session sent it
    /// before, names: what the envelope may still hold of them.
    pub(super) fn standing(
        &self,
        peer: &str,
        envelope: &[u8],
        now: u64,
    ) -> Result<Vec<Address>, Failure> {
        let mut standing = Vec::new();
        for handle in self.handles_in(envelope) {
            if let Some(blob) = self.held(client(peer), &handle, now)? {
                standing.push(blob.address);
            }
        }
        Ok(standing)
    }

    /// The addresses of the blobs `envelope`, which the pool wrote, names, each once.
    pub(super) fn said_in(&self, envelope: &[u8]) -> Vec<Address> {
        let mut addresses = Vec::new();
        if let Some((event, data)) = event_of(envelope) {
            self.events.each(&event, &data, &mut |name| {
                if let Some(address) = said(name).and_then(|blob| address_named(&blob.sha256)) {
                    if !addresses.contains(&address) {
                        addresses.push(address);
                    }
                }
            });
        }
        addresses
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

impl RowBlobs for BlobSide {
    fn named_by(&self, value: &str) -> bool {
        self.variables.any_below(value)
    }

    fn told(
        &self,
        subscriber: &str,
        value: &Subscribable,
        row: &ValueRow,
        now: u64,
    ) -> Result<Option<Vec<u8>>, Failure> {
        // Bytes of another record are read by a client that has that one, as they always are: what
        // they name is in transit, and no handle of anybody.
        let Ok(data) = record_cbor::decode(&row.bytes, value.record) else {
            return Ok(Some(row.bytes.clone()));
        };
        let mut named = BTreeMap::new();
        let renamed = self.variables.renamed(value.value, &data, &mut |name| {
            let blob = match name {
                // The row holds what its write said it names, whatever its bytes say since.
                BlobName::InTransit(blob) => address_named(&blob.sha256)
                    .filter(|address| row.blobs.contains(address))
                    .map(|address| Blob {
                        address,
                        size: blob.size,
                    }),
                BlobName::Handle { .. } => None,
            };
            Some(self.reference_for(subscriber, blob, &mut named))
        });
        let Some(renamed) = renamed else {
            return Ok(Some(row.bytes.clone()));
        };
        if !self.lease(&named, now)? {
            return Ok(None);
        }
        record_cbor::encode(&renamed, value.record)
            .map(Some)
            .map_err(Failure::refused)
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
    Given {
        place: GrantPlace,
        address: Address,
    },
    Ended {
        place: GrantPlace,
    },
    /// A client named the blob, or was told of it: it has it for that long from now.
    Leased {
        place: GrantPlace,
        address: Address,
        until_ms: u64,
    },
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
            Moved::Leased {
                place,
                address,
                until_ms,
            } => GrantChange::Lease {
                address,
                holder: of(place),
                handle: &place.handle,
                until_ms: *until_ms,
                sealed: &[],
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
    /// The blobs clients named to the sessions, or were told of, since the last write kept, each by
    /// the handle of its client.
    named: BTreeMap<GrantPlace, Blob>,
    /// Those of them named by an envelope that waits for the one before it, as the last checkpoint
    /// planned holds them: what the event is taken in by once it is let go.
    waiting: BTreeSet<GrantPlace>,
    /// How many bytes each blob has that a host completed an invocation of a session with since the
    /// last write kept and the session has not taken in yet, by the session and the blob.
    brought: BTreeMap<(String, Address), u64>,
    /// The grants of sessions that a host was asked to end: nothing the session still says by their
    /// handles names a blob, and the next write ends each.
    released: BTreeSet<GrantPlace>,
}

/// What the sessions of one key's tree hold of blobs while this process serves the key: the door
/// their references pass as they run, and what the next write makes of their grants.
pub(super) struct Ledger {
    side: Arc<BlobSide>,
    known: Mutex<Known>,
}

impl Ledger {
    /// What the store holds at `now` for the tree whose state `checkpoint` keeps; nothing for one just
    /// started.
    pub(super) fn load(
        side: &Arc<BlobSide>,
        checkpoint: Option<&Checkpoint>,
        now: u64,
    ) -> Result<Self, Failure> {
        let mut known = Known::default();
        for (place, session) in checkpoint
            .map(|checkpoint| sessions_of(&checkpoint.state))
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
        let ledger = Self {
            side: Arc::clone(side),
            known: Mutex::new(known),
        };
        for (peer, envelope) in checkpoint.into_iter().flat_map(out_of_order) {
            ledger.arriving(peer, envelope, now)?;
        }
        Ok(ledger)
    }

    /// `peer` sent `envelope`, which a session of the tree is about to take in: each blob it names by
    /// a handle the client has at `now` is one it brings. The store is asked here, where the caller can
    /// leave the envelope to its sender, and not where its event is judged ([`BlobCrossing::arrives`]).
    pub(super) fn arriving(&self, peer: &str, envelope: &[u8], now: u64) -> Result<(), Failure> {
        let BlobReach::Client { .. } = self.side.reach(peer) else {
            return Ok(());
        };
        for handle in self.side.handles_in(envelope) {
            if let Some(blob) = self.side.held(client(peer), &handle, now)? {
                let named = place(client(peer), handle);
                lock(&self.known).named.insert(named, blob);
            }
        }
        Ok(())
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

    /// [`Self::addresses`] of what the event of `envelope`, which a session sent, names.
    pub(super) fn addresses_of(&self, envelope: &[u8]) -> Vec<Address> {
        let mut addresses = self.side.said_in(envelope);
        let known = lock(&self.known);
        addresses.retain(|address| known.crossed.contains_key(address));
        addresses
    }

    /// What the write that keeps `checkpoint` at `now` makes of the grants: a grant for each reference
    /// it reaches that the store holds none for, the end of each it reaches no more, and the lease of
    /// each blob a client named or was told of. Until the write is told kept ([`Self::settle`]) the
    /// store may hold either.
    pub(super) fn plan(&self, checkpoint: &Checkpoint, now: u64) -> Vec<Moved> {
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
                for address in self.side.said_in(answer) {
                    if let Some((place, blob)) = self.given(known, holder, &address) {
                        reached.insert(place, blob);
                    }
                }
            }
            // What its endpoint holds for the machine, which takes it in after the write.
            for (event, data) in told_to(checkpoint) {
                let holder = Holder {
                    kind: HolderKind::Session,
                    id: &state.session_id,
                };
                self.side.events.each(event, data, &mut |name| {
                    if let Some((place, blob)) = self.names(known, holder, name) {
                        reached.insert(place, blob);
                    }
                });
            }
        }
        known.waiting = out_of_order(checkpoint)
            .flat_map(|(peer, envelope)| {
                let handles = self.side.handles_in(envelope).into_iter();
                handles.map(move |handle| place(client(peer), handle))
            })
            .collect();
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
        moved.extend(self.side.leases(&known.named, now));
        moved
    }

    /// `data`, what the variable `variable` of the root session `session` holds, as the row it is
    /// published by: each reference in transit, and the addresses of the blobs it names then. `None`
    /// where it holds none.
    pub(super) fn published(
        &self,
        session: &str,
        variable: &str,
        data: &str,
    ) -> Option<(String, Vec<Address>)> {
        let holder = Holder {
            kind: HolderKind::Session,
            id: session,
        };
        let known = lock(&self.known);
        let mut addresses = Vec::new();
        let renamed = self.side.variables.renamed(variable, data, &mut |name| {
            let held = match name {
                BlobName::Handle { .. } => self.names(&known, holder, name),
                // A document wrote it by hand.
                BlobName::InTransit(_) => None,
            };
            let Some((_, blob)) = held else {
                return Some(NamedBlob::nothing());
            };
            if !addresses.contains(&blob.address) {
                addresses.push(blob.address);
            }
            Some(NamedBlob::in_transit(blob.in_transit()))
        })?;
        Some((renamed, addresses))
    }

    /// The end of every grant of the tree, for the write that removes its session at `now`, and the
    /// lease of each blob a client named to it or was told of by it since the write before.
    pub(super) fn ended(&self, now: u64) -> Vec<Moved> {
        let known = lock(&self.known);
        let held = known.grants.iter();
        let mut moved: Vec<Moved> = held
            .filter(|(_, held)| held.in_store != InStore::No)
            .map(|(place, _)| Moved::Ended {
                place: place.clone(),
            })
            .collect();
        moved.extend(self.side.leases(&known.named, now));
        moved
    }

    /// `page`, the data of the event `event` the host answers `peer` with at `now` in a session's
    /// place, each reference a session of the tree holds as `peer` is to have it, whose lease of it the
    /// store has given before this answers. The references of the page are read off a state the store
    /// keeps, so nothing else holds them: one collected meanwhile refuses the page.
    pub(super) fn page(
        &self,
        peer: &str,
        event: &str,
        page: &str,
        now: u64,
    ) -> Result<Option<String>, Failure> {
        let mut named = BTreeMap::new();
        let renamed = {
            let known = lock(&self.known);
            let held: BTreeMap<&str, Blob> = known
                .grants
                .iter()
                .filter(|(place, _)| {
                    place.kind == HolderKind::Session && !known.released.contains(place)
                })
                .map(|(place, held)| (place.handle.as_str(), held.blob))
                .collect();
            self.side.events.renamed(event, page, &mut |name| {
                let blob = match name {
                    BlobName::Handle { handle, .. } => held.get(handle).copied(),
                    BlobName::InTransit(_) => None,
                };
                Some(self.side.reference_for(peer, blob, &mut named))
            })
        };
        if !self.side.lease(&named, now)? {
            return Err(Failure::refused(Conflict::Collected));
        }
        Ok(renamed)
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
                // The client's, and no session's.
                Moved::Leased { .. } => {}
            }
        }
        known.grants.retain(|_, held| held.in_store != InStore::No);
        let grants = &known.grants;
        known.released.retain(|place| grants.contains_key(place));
        known.brought.clear();
        known.crossed = carried(&known.grants);
        let waiting = &known.waiting;
        known.named.retain(|place, _| waiting.contains(place));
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
                if known.released.contains(&place) {
                    return None;
                }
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
        let place = place(holder, handle.to_string());
        if known.released.contains(&place) {
            return None;
        }
        let blob = known.grants.get(&place)?.blob;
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
        known.brought.remove(&(session.to_string(), blob.address));
        known.released.remove(&place);
        let in_store = InStore::No;
        known
            .grants
            .entry(place)
            .or_insert(Granted { blob, in_store });
        Some(handle)
    }

    fn brought(&self, session: &str, blob: &BlobInTransit) {
        let Some(address) = address_named(&blob.sha256) else {
            return;
        };
        let mut known = lock(&self.known);
        known.crossed.insert(address, blob.size);
        known
            .brought
            .insert((session.to_string(), address), blob.size);
    }

    fn usage(&self, session: &str, more: Option<&BlobInTransit>) -> u64 {
        let known = lock(&self.known);
        let mut of_session: BTreeMap<Address, u64> = known
            .grants
            .iter()
            .filter(|(place, _)| {
                place.kind == HolderKind::Session
                    && place.holder == session
                    && !known.released.contains(place)
            })
            .map(|(_, held)| (held.blob.address, held.blob.size))
            .collect();
        let brought = known.brought.iter();
        of_session.extend(
            brought
                .filter(|((holder, _), _)| holder == session)
                .map(|((_, address), size)| (*address, *size)),
        );
        of_session.extend(more.and_then(|more| Some((address_named(&more.sha256)?, more.size))));
        of_session
            .values()
            .fold(0, |sum, size| sum.saturating_add(*size))
    }

    fn release(&self, session: &str, blob: &BlobInTransit) -> bool {
        let Some(address) = address_named(&blob.sha256) else {
            return false;
        };
        let holder = Holder {
            kind: HolderKind::Session,
            id: session,
        };
        let place = place(holder, self.side.handle(holder, &address));
        let mut known = lock(&self.known);
        known.grants.contains_key(&place) && known.released.insert(place)
    }
}

impl BlobCrossing for Ledger {
    fn leaves(&self, peer: &str, event: &str, data: &str) -> Option<String> {
        // Its envelope waits in the queue of the two, in transit.
        if let BlobReach::Store = self.side.reach(peer) {
            return None;
        }
        let mut known = lock(&self.known);
        let known = &mut *known;
        self.side.events.renamed(event, data, &mut |name| {
            let address = match name {
                BlobName::InTransit(blob) => address_named(&blob.sha256),
                // Nothing leaves a session by its handle.
                BlobName::Handle { .. } => None,
            };
            let blob = address.and_then(|address| {
                let size = *known.crossed.get(&address)?;
                Some(Blob { address, size })
            });
            Some(self.side.reference_for(peer, blob, &mut known.named))
        })
    }

    fn arrives(&self, peer: &str, event: &str, data: &str) -> Result<Option<String>, &'static str> {
        // What the envelope held was told apart when it was read ([`BlobSide::brought`]).
        if let BlobReach::Store = self.side.reach(peer) {
            return Ok(None);
        }
        let mut known = lock(&self.known);
        let known = &mut *known;
        let mut unknown = false;
        let renamed = self.side.events.renamed(event, data, &mut |name| {
            let blob = match name {
                BlobName::Handle { handle, .. } => {
                    let named = place(client(peer), handle.to_string());
                    known.named.get(&named).copied()
                }
                // A digest is no proof that its blob may be had.
                BlobName::InTransit(_) => None,
            };
            let Some(blob) = blob else {
                unknown = true;
                return None;
            };
            known.crossed.insert(blob.address, blob.size);
            Some(NamedBlob::in_transit(blob.in_transit()))
        });
        if unknown {
            Err(UNKNOWN)
        } else {
            Ok(renamed)
        }
    }

    fn repeats(&self, peer: &str, envelope: &[u8]) {
        let BlobReach::Client { .. } = self.side.reach(peer) else {
            return;
        };
        let addresses = self.side.said_in(envelope);
        let mut known = lock(&self.known);
        let known = &mut *known;
        for address in addresses {
            // The kept answer holds it.
            if let Some(size) = known.crossed.get(&address).copied() {
                let blob = Some(Blob { address, size });
                self.side.reference_for(peer, blob, &mut known.named);
            }
        }
    }
}

/// The client whose events the router names `peer`'s.
fn client(peer: &str) -> Holder<'_> {
    Holder {
        kind: HolderKind::Client,
        id: peer,
    }
}

/// The blob the fields of a reference say, whatever handle stands beside them.
fn said(name: BlobName<'_>) -> Option<BlobInTransit> {
    match name {
        BlobName::Handle { said, .. } => said,
        BlobName::InTransit(blob) => Some(blob),
    }
}

/// The envelopes `checkpoint` holds that arrived before the one they follow, each with who sent it.
fn out_of_order(checkpoint: &Checkpoint) -> impl Iterator<Item = (&str, &[u8])> {
    let senders = checkpoint
        .endpoints
        .iter()
        .flat_map(|section| &section.router.senders);
    senders.flat_map(|sender| {
        let held = sender.held.iter();
        held.map(|held| (sender.source.as_str(), held.envelope.as_slice()))
    })
}

/// The events the endpoints of `checkpoint` hold for the machine, each with its data.
fn told_to(checkpoint: &Checkpoint) -> impl Iterator<Item = (&str, &str)> {
    let calls = checkpoint.endpoints.iter().flat_map(|held| &held.calls);
    calls.filter_map(|told| match told {
        Told::Event { name, data, .. } => Some((name.as_str(), data.as_str())),
        // The answer to a request of the machine holds no reference: what it answers with is the
        // value of a parameter, which is no record.
        Told::End { .. } => None,
    })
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
    use crate::checkpoint::{EndpointSection, HeldState, ReplyState, RouterState, SenderState};
    use crate::generated::payload_codec::PayloadCodec;
    use crate::inbound::Delivery;
    use crate::peers::{
        ClientBlobs, EdgeRates, HttpsAuthenticator, Instances, KeyFrom, Members, OpenPeer, Peer,
        Receipt,
    };
    use crate::router::{within, PeerConfig, Responders};
    use alloc::format;
    use alloc::vec;
    use sce_rust_runtime::json::Value;
    use sce_rust_runtime::saved_state::{BlobPlace, HeldStep, SavedEvent};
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
        requests: &[],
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
        Arc::new(BlobSide::new(ROOMS, store, Arc::new(Spelled), &SHELF))
    }

    const LINK: PeerConfig = PeerConfig {
        transport: "https",
        buffer: None,
        retry: None,
        stamp_sequence: false,
        delivery: Delivery {
            dedup: true,
            ordered: false,
        },
        responders: Responders::Instance,
        deadline_ms: None,
        reply_events: &[],
        causal: None,
    };

    /// The accepting side of a binding whose clients ask the store for blobs, each leased a tenth of
    /// a second, under `receipt`, which keeps what it sends a client for a second at most.
    const fn https(receipt: Receipt) -> PeerLink {
        PeerLink::HttpsAccept {
            listen: "127.0.0.1:9443",
            authenticator: HttpsAuthenticator::Key,
            max_hold_ms: 1_000,
            max_body_bytes: 65_536,
            absence_ms: 60_000,
            mailbox: 4,
            max_clients: 16,
            max_response_bytes: 65_536,
            rate: EdgeRates::NONE,
            trusted_proxies: &[],
            sign: None,
            max_skew_ms: 300_000,
            fresh_ms: None,
            receipt,
            retain_ms: 1_000,
            blobs: Some(ClientBlobs {
                grant_ms: 100,
                blob_timeout_ms: 1_000,
                blob_streams: 1,
                uploads: None,
            }),
        }
    }

    /// A pool whose sessions send to those of `lobby` over the store, to the instances of `phone`
    /// and to `kiosk`, which ask the store, and to `radio`, which cannot.
    const ROOMS: Machine = Machine {
        name: "rooms",
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: &[
            Peer {
                name: "lobby",
                config: LINK,
                link: PeerLink::Store {
                    window: 4,
                    key_from: KeyFrom::Field("room"),
                    max_key_bytes: 16,
                },
            },
            Peer {
                name: "kiosk",
                config: LINK,
                link: https(Receipt::Durable {
                    window: 4,
                    retry_ms: 1_000,
                }),
            },
            Peer {
                name: "radio",
                config: LINK,
                link: PeerLink::WssAccept { keepalive_ms: None },
            },
        ],
        open_peers: &[OpenPeer {
            peer: Peer {
                name: "phone",
                config: LINK,
                link: https(Receipt::Transport),
            },
            members: Members {
                lease_ms: 60_000,
                provisional_ms: 60_000,
                max_instances: 2,
                max_subscriptions: 0,
                person: None,
            },
        }],
        instances: Instances::One,
        sessions: None,
    };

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

    /// The data of `photo.added` whose picture is the blob at `address`, by `handle`.
    fn photo(handle: &str, address: &Address) -> String {
        format!(r#"{{"photo":{}}}"#, reference(handle, address))
    }

    fn reference(handle: &str, address: &Address) -> String {
        format!(
            r#"{{"handle":"{handle}","size":"8","sha256":"{}"}}"#,
            named_by(address)
        )
    }

    fn envelope(address: &Address) -> Vec<u8> {
        envelope_of("", address)
    }

    /// The envelope of [`photo`].
    fn envelope_of(handle: &str, address: &Address) -> Vec<u8> {
        let data = photo(handle, address);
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

        let lost = ledger.plan(&checkpoint(&a, None), 0);
        assert!(matches!(lost.as_slice(), [Moved::Given { address, .. }] if *address == A));
        let again = ledger.plan(&checkpoint(&a, None), 0);
        assert_eq!(again, lost, "the store may hold it or not");
        write(&store, &again).expect("a write");
        ledger.settle(&again);
        assert_eq!(holders(&store, &A), [(ROOM.kind, ROOM.id.to_string())]);
        assert_eq!(holders(&store, &B), []);
        assert_eq!(ledger.plan(&checkpoint(&a, None), 0), []);
        assert_eq!(ledger.held(ROOM.id, &b), None, "let go unwritten");

        ledger.cross(&[blob(B)]);
        ledger.take(ROOM.id, &in_transit(&B)).expect("it crossed");
        let moved = ledger.plan(&checkpoint(&b, None), 0);
        assert!(
            matches!(moved.as_slice(), [Moved::Ended { place }, Moved::Given { address, .. }]
                if place.handle == a && *address == B),
            "{moved:?}"
        );
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        assert_eq!(holders(&store, &A), []);
        assert_eq!(holders(&store, &B), [(ROOM.kind, ROOM.id.to_string())]);

        let ended = ledger.ended(0);
        assert!(matches!(ended.as_slice(), [Moved::Ended { place }] if place.handle == b));
    }

    /// What a host made for a session counts as the session's from when it answered, is the
    /// session's to take in, and is held by the write that keeps what took it in or the answer still
    /// queued. Red if a blob is counted twice, or is charged to another session; if the answer gives
    /// no right to take it in; or if the event that carries it is kept and its blob is not.
    #[test]
    fn what_a_host_brought_is_the_sessions_to_take_in() {
        let store = uploaded();
        let side = side(&store);
        let ledger = Ledger::load(&side, None, 0).expect("nothing to read");
        assert_eq!(ledger.usage(ROOM.id, None), 0);
        assert_eq!(ledger.usage(ROOM.id, Some(&in_transit(&A))), 8);
        ledger.brought(ROOM.id, &in_transit(&A));
        assert_eq!(ledger.usage(ROOM.id, None), 8);
        assert_eq!(ledger.usage(ROOM.id, Some(&in_transit(&A))), 8, "one blob");
        assert_eq!(ledger.usage(ROOM.id, Some(&in_transit(&B))), 16);
        assert_eq!(ledger.usage("s2", None), 0, "another session's");

        let mut waits = checkpoint("", None);
        waits.state.external.push(SavedEvent {
            name: "photo.added".to_string(),
            data: photo("", &A),
            ..SavedEvent::default()
        });
        let moved = ledger.plan(&waits, 0);
        assert!(matches!(moved.as_slice(), [Moved::Given { address, .. }] if *address == A));
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        let ledger = Ledger::load(&side, Some(&waits), 0).expect("its grants");
        assert_eq!(ledger.usage(ROOM.id, None), 8);
        let handle = ledger
            .take(ROOM.id, &in_transit(&A))
            .expect("it is its own");
        assert_eq!(ledger.usage(ROOM.id, None), 8);
        assert_eq!(ledger.plan(&checkpoint(&handle, None), 0), []);
    }

    /// A release ends the grant with the next write, though the state still says the handle, and the
    /// blob given again is held again. Red if the handle names the blob on, if the released one is
    /// charged, or if the write keeps the grant because a variable still says it.
    #[test]
    fn a_released_blob_is_the_sessions_no_more() {
        let store = uploaded();
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        assert!(!ledger.release(ROOM.id, &in_transit(&A)), "it had none");
        ledger.cross(&[blob(A)]);
        let handle = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        let held = checkpoint(&handle, None);
        let moved = ledger.plan(&held, 0);
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);

        assert!(!ledger.release("s2", &in_transit(&A)), "another session's");
        assert!(ledger.release(ROOM.id, &in_transit(&A)));
        assert!(!ledger.release(ROOM.id, &in_transit(&A)), "once");
        assert_eq!(ledger.held(ROOM.id, &handle), None);
        assert_eq!(ledger.usage(ROOM.id, None), 0);
        let moved = ledger.plan(&held, 0);
        assert!(matches!(moved.as_slice(), [Moved::Ended { place }] if place.handle == handle));

        ledger.brought(ROOM.id, &in_transit(&A));
        let again = ledger.take(ROOM.id, &in_transit(&A));
        assert_eq!(again, Some(handle), "made again before the write");
        assert_eq!(
            ledger.plan(&held, 0).len(),
            1,
            "the store may hold it or not"
        );
        let moved = ledger.plan(&held, 0);
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        assert_eq!(holders(&store, &A), [(ROOM.kind, ROOM.id.to_string())]);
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
        let moved = ledger.plan(&checkpoint(&handle, None), 0);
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
        let moved = ledger.plan(&kept, 0);
        write(&store, &moved).expect("a write");
        let of_room = |kind| vec![(kind, ROOM.id.to_string())];
        assert_eq!(holders(&store, &A), of_room(HolderKind::Session));
        assert_eq!(holders(&store, &B), of_room(HolderKind::KeptReply));

        let restored = Ledger::load(&side, Some(&kept), 0).expect("its grants");
        assert_eq!(restored.plan(&kept, 0), []);
        assert_eq!(restored.held(ROOM.id, &handle), Some(in_transit(&A)));
        assert_eq!(restored.addresses_of(&envelope(&B)), [B], "sent again");
        let moved = restored.plan(&checkpoint(&handle, None), 0);
        write(&store, &moved).expect("a write");
        assert_eq!(holders(&store, &B), []);
    }

    /// D3: a grant is held to its handle, which its blob is a part of. Red if a grant changed on the
    /// medium to name another blob hands its holder that one.
    #[test]
    fn a_grant_of_another_blob_under_a_handle_is_none() {
        let store = uploaded();
        let kept = checkpoint("", None);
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
        let ledger = Ledger::load(&side(&store), Some(&kept), 0).expect("its grants");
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

    /// What `ledger` hands `peer` of `photo.added` whose picture is A, which a session of it held.
    fn told(ledger: &Ledger, peer: &str) -> Option<String> {
        ledger.leaves(peer, "photo.added", &photo("", &A))
    }

    /// The end of the grant `holder` has of A, where it has one.
    fn ends(store: &MemoryStore, holder: Holder<'_>) -> Option<Option<u64>> {
        let place = place(holder, Spelled.handle(holder, &A));
        let row = store.blob_grant(&place).expect("a read")?;
        Some(row.until_ms)
    }

    const KIOSK: Holder<'static> = Holder {
        kind: HolderKind::Client,
        id: "kiosk",
    };

    /// D3 and D4: what a session sends a client names the blob by the client's own handle, with the size
    /// and the digest the store has, and the write that keeps the run leases it to the client: for as
    /// long as the envelope may wait, and `grant_ms` after. Red if the session's or an empty handle
    /// crosses, if the client is given no grant, or one that ends before the envelope reaches it; if
    /// what goes over the store is renamed, or a party that cannot ask the store is told of the blob.
    #[test]
    fn a_client_is_told_of_a_blob_by_a_handle_of_its_own_and_leased_it() {
        let store = uploaded();
        let other = Holder {
            id: "phone/b2",
            ..UPLOADER
        };
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        ledger.cross(&[blob(A)]);
        for client in [other, KIOSK] {
            let handle = Spelled.handle(client, &A);
            assert_eq!(told(&ledger, client.id), Some(photo(&handle, &A)));
            let sent = envelope_of(&handle, &A);
            assert_eq!(ledger.addresses_of(&sent), [A], "its envelope holds it");
        }
        assert_eq!(told(&ledger, "lobby"), None, "it waits in transit");
        assert_eq!(told(&ledger, "lobby/r2"), None);
        let nothing = r#"{"photo":{"handle":"","size":"0","sha256":""}}"#;
        assert_eq!(told(&ledger, "radio").as_deref(), Some(nothing));
        let of_none = ledger.leaves(KIOSK.id, "photo.added", &photo("", &B));
        assert_eq!(of_none.as_deref(), Some(nothing), "no session held it");

        let moved = ledger.plan(&checkpoint("", None), 50);
        assert_eq!(ledger.plan(&checkpoint("", None), 50), moved, "until kept");
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        assert_eq!(ends(&store, other), Some(Some(150)));
        assert_eq!(ends(&store, KIOSK), Some(Some(1_150)));
        assert_eq!(ledger.plan(&checkpoint("", None), 60), []);

        // And by the write that removes the session.
        ledger.cross(&[blob(A)]);
        told(&ledger, other.id);
        write(&store, &ledger.ended(70)).expect("a write");
        assert_eq!(ends(&store, other), Some(Some(170)));
    }

    /// D3: an event of a client brings the blobs the client has a grant of, each by the client's own
    /// handle, and its lease is begun again. Red if the digest beside a handle is believed, if a
    /// handle of another client, of nobody or one whose lease ended brings a blob, or if naming a blob
    /// leaves its lease to run out.
    #[test]
    fn an_event_of_a_client_brings_the_blobs_the_client_holds() {
        let store = uploaded();
        let of_phone = Spelled.handle(UPLOADER, &A);
        let of_kiosk = Spelled.handle(KIOSK, &A);
        let given = GrantChange::Give {
            address: &A,
            grant: Grant {
                holder: KIOSK,
                handle: &of_kiosk,
                until_ms: Some(40),
                by: None,
                sealed: &[],
            },
        };
        assert!(store.change_grants(&[given]).expect("a grant"));
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        // The fields beside the handle say another blob.
        let arrived = |peer: &str, handle: &str, now: u64| {
            let envelope = envelope_of(handle, &B);
            ledger.arriving(peer, &envelope, now).expect("a read");
            ledger.arrives(peer, "photo.added", &photo(handle, &B))
        };
        for (peer, handle) in [
            (KIOSK.id, of_phone.as_str()),
            ("phone/b2", of_phone.as_str()),
            (UPLOADER.id, "hand-written"),
            (UPLOADER.id, ""),
            ("radio", of_phone.as_str()),
            ("nobody", of_phone.as_str()),
        ] {
            assert_eq!(arrived(peer, handle, 39), Err(UNKNOWN), "{peer} {handle}");
        }
        assert_eq!(arrived(KIOSK.id, &of_kiosk, 40), Err(UNKNOWN), "it ended");
        assert_eq!(ledger.take(ROOM.id, &in_transit(&A)), None, "none crossed");

        for (client, handle) in [(UPLOADER, &of_phone), (KIOSK, &of_kiosk)] {
            let taken = Ok(Some(photo("", &A)));
            assert_eq!(arrived(client.id, handle, 39), taken);
        }
        let of_room = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        let moved = ledger.plan(&checkpoint(&of_room, None), 39);
        write(&store, &moved).expect("a write");
        ledger.settle(&moved);
        assert_eq!(ends(&store, KIOSK), Some(Some(1_139)));
        assert_eq!(ends(&store, UPLOADER), Some(None), "one that has no end");
        assert_eq!(ends(&store, ROOM), Some(None));
        let again = ledger.arrives(KIOSK.id, "photo.added", &photo(&of_kiosk, &A));
        assert_eq!(again, Err(UNKNOWN), "the store is asked of each envelope");

        // What a sibling sends over the store was told apart as it was read.
        let stored = ledger.arrives("lobby", "photo.added", &photo("", &B));
        assert_eq!(stored, Ok(None));
    }

    /// D4: an envelope that waits for the one before it is taken in by what it named as it arrived,
    /// whichever write or restore comes between, and its client keeps the blob meanwhile. Red if its
    /// event is refused once it is let go, or if the lease runs out while it waits.
    #[test]
    fn an_envelope_held_past_a_gap_brings_its_blobs_when_it_is_let_go() {
        let store = uploaded();
        let side = side(&store);
        let handle = Spelled.handle(UPLOADER, &A);
        let envelope = envelope_of(&handle, &A);
        let mut kept = checkpoint("", None);
        let sender = &mut kept.endpoints[0].router.senders[0];
        sender.source = UPLOADER.id.to_string();
        sender.held = vec![HeldState {
            sequence: 2,
            arrived: 0,
            envelope: envelope.clone(),
        }];
        let ledger = Ledger::load(&side, None, 0).expect("nothing to read");
        let taken = || ledger.arrives(UPLOADER.id, "photo.added", &photo(&handle, &A));
        ledger.arriving(UPLOADER.id, &envelope, 0).expect("a read");
        for now in [10, 20] {
            let moved = ledger.plan(&kept, now);
            assert!(
                matches!(moved.as_slice(), [Moved::Leased { place, until_ms, .. }]
                    if place.handle == handle && *until_ms == now + 100),
                "{moved:?}"
            );
            ledger.settle(&moved);
        }
        assert_eq!(taken(), Ok(Some(photo("", &A))));

        let restored = Ledger::load(&side, Some(&kept), 0).expect("its grants");
        let let_go = restored.arrives(UPLOADER.id, "photo.added", &photo(&handle, &A));
        assert_eq!(let_go, Ok(Some(photo("", &A))));

        // Once it is let go its client holds the blob by its lease alone.
        ledger.settle(&ledger.plan(&checkpoint("", None), 30));
        assert_eq!(ledger.plan(&checkpoint("", None), 40), []);
        assert_eq!(taken(), Err(UNKNOWN));
    }

    /// D4: an event its endpoint holds for the machine is the session's, whose write gives it the grant.
    /// Red if what was taken in and not told by the time a checkpoint is made is held by nobody.
    #[test]
    fn an_event_the_machine_is_not_told_yet_is_held_by_its_session() {
        let store = uploaded();
        let side = side(&store);
        let ledger = Ledger::load(&side, None, 0).expect("nothing to read");
        ledger.cross(&[blob(A)]);
        let mut kept = checkpoint("", None);
        kept.endpoints[0].calls = vec![Told::Event {
            name: "photo.added".to_string(),
            data: photo("", &A),
            source: UPLOADER.id.to_string(),
            send_id: String::new(),
            invoke_id: String::new(),
            principal: None,
        }];
        write(&store, &ledger.plan(&kept, 0)).expect("a write");
        assert_eq!(holders(&store, &A), [(ROOM.kind, ROOM.id.to_string())]);
        let restored = Ledger::load(&side, Some(&kept), 0).expect("its grants");
        let handle = restored.take(ROOM.id, &in_transit(&A));
        assert_eq!(handle, Some(Spelled.handle(ROOM, &A)));
    }

    /// D4: an answer kept for a client's request that comes again holds the blob it names by the
    /// client's handle, and a repeat begins the client's lease again. Red if the answer holds nothing,
    /// so that the repeat names a blob that is gone, or if the client is told again of one it may
    /// not ask for any more.
    #[test]
    fn an_answer_kept_for_a_client_holds_its_blob_and_leases_it_again() {
        let store = uploaded();
        let side = side(&store);
        let handle = Spelled.handle(KIOSK, &A);
        let answer = envelope_of(&handle, &A);
        let mut kept = checkpoint("", Some(answer.clone()));
        kept.endpoints[0].router.senders[0].source = KIOSK.id.to_string();
        let ledger = Ledger::load(&side, None, 0).expect("nothing to read");
        ledger.cross(&[blob(A)]);
        told(&ledger, KIOSK.id);
        write(&store, &ledger.plan(&kept, 0)).expect("a write");
        let held = [(HolderKind::KeptReply, ROOM.id.to_string())];
        assert_eq!(holders(&store, &A), held);
        assert_eq!(ends(&store, KIOSK), Some(Some(1_100)));

        let restored = Ledger::load(&side, Some(&kept), 0).expect("its grants");
        assert_eq!(restored.plan(&kept, 500), []);
        restored.repeats(KIOSK.id, &answer);
        restored.repeats("radio", &answer);
        let moved = restored.plan(&kept, 500);
        assert_eq!(moved.len(), 1, "{moved:?}");
        write(&store, &moved).expect("a write");
        assert_eq!(ends(&store, KIOSK), Some(Some(1_600)));
    }

    /// D3: a page names a blob by the handle of who asked for it, whose lease the store has given by the
    /// time the page leaves, since no write of the session follows it. Red if the session's own handle
    /// is answered, which its client asks the store by in vain; if one the session does not hold is
    /// named; or if the page is answered though the blob was collected.
    #[test]
    fn a_page_names_blobs_by_the_handles_of_who_asked() {
        let store = uploaded();
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        ledger.cross(&[blob(A)]);
        let of_room = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        let page =
            |peer: &str, handle: &str| ledger.page(peer, "photo.added", &photo(handle, &A), 10);
        let of_phone = Spelled.handle(UPLOADER, &A);
        let of_kiosk = Spelled.handle(KIOSK, &A);
        let answered = page(KIOSK.id, &of_room).expect("its lease");
        assert_eq!(answered, Some(photo(&of_kiosk, &A)));
        assert_eq!(ends(&store, KIOSK), Some(Some(1_110)), "given already");
        assert_eq!(ledger.side.said_in(&envelope_of(&of_kiosk, &A)), [A]);

        let nothing = r#"{"photo":{"handle":"","size":"0","sha256":""}}"#;
        let of_no_session = page(KIOSK.id, "hand-written").expect("nothing to lease");
        assert_eq!(of_no_session.as_deref(), Some(nothing));
        let of_radio = page("radio", &of_room).expect("nothing to lease");
        assert_eq!(of_radio.as_deref(), Some(nothing));

        // The session's own grant is not written yet, so the blob ends with the two others.
        let ends = [UPLOADER, KIOSK].map(|holder| GrantChange::EndAll { holder });
        assert!(store.change_grants(&ends).expect("their ends"));
        let collected = page(UPLOADER.id, &of_room).expect_err("nobody keeps it");
        assert!(
            collected.to_string().contains("kept no more"),
            "{collected}"
        );
        assert_ne!(of_phone, of_kiosk);
    }

    /// D4: an envelope an earlier checkpoint held for a client is kept in the client's outbox with what
    /// the client's grants still hold of it. Red if it is appended with a blob that may be gone, which
    /// refuses it, and with it the load of its session.
    #[test]
    fn an_envelope_released_late_holds_what_its_client_still_has() {
        let store = uploaded();
        let side = side(&store);
        let handle = Spelled.handle(KIOSK, &A);
        let given = GrantChange::Lease {
            address: &A,
            holder: KIOSK,
            handle: &handle,
            until_ms: 40,
            sealed: &[],
        };
        assert!(store.change_grants(&[given]).expect("a lease"));
        let standing = |peer: &str, now: u64| {
            side.standing(peer, &envelope_of(&handle, &A), now)
                .expect("a read")
        };
        assert_eq!(standing(KIOSK.id, 39), [A]);
        assert_eq!(standing(KIOSK.id, 40), Vec::<Address>::new());
        assert_eq!(standing(UPLOADER.id, 0), Vec::<Address>::new());
    }

    /// The picture as a session of the machine publishes it.
    const PICTURE: Subscribable = Subscribable {
        value: "picture",
        audience: &["phone"],
        tombstones: 4,
        tombstone_retention_ms: 1_000,
        record: r#"{"record":[["handle",false,{"text":64},null],["size",false,{"uint":64},null],["sha256",false,{"text":64},null]]}"#,
    };

    fn row_of(data: &str, blobs: &[Address]) -> ValueRow {
        let bytes = record_cbor::encode(data, PICTURE.record).expect("a picture");
        ValueRow::new(vec![0x80], 1, bytes, blobs.to_vec())
    }

    /// D3: a published value names a blob in transit, and its row is to hold what it names. Red if the
    /// session's handle is published, which every subscriber would be told; if a digest a document
    /// wrote is given a grant; or if the row holds no blob of those it names.
    #[test]
    fn a_published_value_names_its_blobs_in_transit() {
        let store = uploaded();
        let ledger = Ledger::load(&side(&store), None, 0).expect("nothing to read");
        ledger.cross(&[blob(A)]);
        let of_room = ledger.take(ROOM.id, &in_transit(&A)).expect("it crossed");
        let held = reference(&of_room, &A);
        let (data, blobs) = ledger
            .published(ROOM.id, "picture", &held)
            .expect("it holds a reference");
        assert_eq!((data, blobs), (reference("", &A), vec![A]));
        let nothing = r#"{"handle":"","size":"0","sha256":""}"#.to_string();
        for written in [reference("", &A), reference("hand-written", &A)] {
            let published = ledger.published(ROOM.id, "picture", &written);
            assert_eq!(published, Some((nothing.clone(), Vec::new())), "{written}");
        }
        assert_eq!(ledger.published(ROOM.id, "count", "3"), None);
        assert!(ledger.side.named_by("picture") && !ledger.side.named_by("count"));
    }

    /// D3 and D4: a row leaves for a subscriber with each of its blobs by a handle of the subscriber's
    /// own, whose lease has begun by then. Red if the row's bytes are believed for a blob the row holds
    /// no grant of, if a party that cannot ask the store is told of one, or if a row whose blob was
    /// collected is told as if it still named one.
    #[test]
    fn a_subscriber_is_told_of_the_blobs_of_a_row_by_its_own_handles() {
        let store = uploaded();
        let side = side(&store);
        let told = |subscriber: &str, row: &ValueRow| {
            side.told(subscriber, &PICTURE, row, 10)
                .expect("the store answers")
        };
        let bytes = |data: &str| row_of(data, &[]).bytes;
        let row = row_of(&reference("", &A), &[A]);
        let of_phone = Spelled.handle(UPLOADER, &A);
        let of_kiosk = Spelled.handle(KIOSK, &A);
        assert_eq!(told(KIOSK.id, &row), Some(bytes(&reference(&of_kiosk, &A))));
        assert_eq!(ends(&store, KIOSK), Some(Some(1_110)));
        assert_eq!(ends(&store, UPLOADER), Some(None));

        let nothing = bytes(r#"{"handle":"","size":"0","sha256":""}"#);
        assert_eq!(told("radio", &row), Some(nothing.clone()));
        let unheld = row_of(&reference("", &B), &[A]);
        assert_eq!(told(KIOSK.id, &unheld), Some(nothing.clone()));
        let by_handle = row_of(&reference(&of_phone, &A), &[A]);
        assert_eq!(told(KIOSK.id, &by_handle), Some(nothing));
        let other = ValueRow {
            bytes: vec![0x01],
            ..row.clone()
        };
        assert_eq!(
            told(KIOSK.id, &other),
            Some(vec![0x01]),
            "of another record"
        );

        let ends = [UPLOADER, KIOSK].map(|holder| GrantChange::EndAll { holder });
        assert!(store.change_grants(&ends).expect("their ends"));
        assert_eq!(told(KIOSK.id, &row), None, "the row was replaced since");
    }
}
