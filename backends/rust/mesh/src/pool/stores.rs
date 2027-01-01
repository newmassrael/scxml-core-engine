// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a pool keeps its sessions in (docs/adr/0107, D3): one store, as each of the parts the
//! deployment of its machine may need.
//!
//! A session's checkpoint, what it sent a machine bound over the store, the values it published
//! and the incarnations it ran under are kept by one write of one store, or none of them is. So
//! every part of a [`PoolStores`] is one handle: [`PoolStores::of`] takes it, and each part it is
//! named for is a contract that handle implements. What a machine needs is read from its table, and
//! from where its sessions hold references to blobs, by [`StorePart::needed_by`] alone; a pool is given what its store keeps, and
//! [`Pool::new`](super::Pool::new) refuses a machine that needs more, naming all of it.

use alloc::vec::Vec;
use std::sync::Arc;

use sce_rust_runtime::saved_state::BlobPlaces;
use sce_rust_session_store::blob::BlobHandles;
use sce_rust_session_store::{
    BlobStore, JournalStore, MembershipStore, PublishingStore, QueueStore, SessionStore,
};

use crate::peers::{Machine, PeerLink};
use crate::queues::Queues;

/// What a machine may need its store to keep beside its sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorePart {
    /// The members of the open machines it is bound to (docs/adr/0113, D4):
    /// [`KeptIn::members`].
    Members,
    /// The changelogs of the values its sessions publish (docs/adr/0152, D2), and its members'
    /// subscriptions to them: [`KeptIn::values`].
    Values,
    /// The queues of its bindings over the store (docs/adr/0182, D1): [`KeptIn::queues`].
    Queues,
    /// The journals it follows, which a position it is asked at is one of (docs/adr/0114, D4;
    /// docs/adr/0116, D5): [`KeptIn::journal`].
    Journal,
    /// The blobs its sessions hold references to, and the grants of them (docs/adr/0153):
    /// [`KeptIn::blobs`].
    Blobs,
}

impl StorePart {
    /// Every part there is.
    pub const EVERY: [StorePart; 5] = [
        StorePart::Members,
        StorePart::Values,
        StorePart::Queues,
        StorePart::Journal,
        StorePart::Blobs,
    ];

    /// Whether `machine`, whose sessions hold references to blobs at `places`, needs its store to
    /// keep the part. Its table does not say where they are: what its sessions are built by does
    /// ([`SessionFactory::blobs`](super::SessionFactory::blobs)).
    pub fn needed_by(self, machine: &Machine, places: &BlobPlaces) -> bool {
        match self {
            StorePart::Members => !machine.open_peers.is_empty(),
            StorePart::Values => machine
                .sessions
                .is_some_and(|sessions| !sessions.subscribable.is_empty()),
            StorePart::Queues => machine
                .peers
                .iter()
                .any(|peer| matches!(peer.link, PeerLink::Store { .. })),
            StorePart::Journal => machine.sessions.is_some_and(|sessions| {
                !sessions.follows.journals.is_empty() || sessions.position_from.is_some()
            }),
            StorePart::Blobs => places.any(),
        }
    }
}

/// The store of a pool, as each part of it the pool was given. See the module documentation.
pub struct PoolStores {
    pub(super) sessions: Arc<dyn SessionStore>,
    pub(super) members: Option<Arc<dyn MembershipStore>>,
    pub(super) values: Option<Arc<dyn PublishingStore>>,
    pub(super) queues: Option<(Arc<dyn QueueStore>, Arc<Queues>)>,
    pub(super) journal: Option<Arc<dyn JournalStore>>,
    pub(crate) blobs: Option<(Arc<dyn BlobStore>, Arc<dyn BlobHandles>)>,
}

impl PoolStores {
    /// `store`, which keeps the sessions, and keeps beside them what the parts named of what this
    /// answers say.
    pub fn of<S: SessionStore + 'static>(store: Arc<S>) -> KeptIn<S> {
        KeptIn {
            stores: PoolStores {
                sessions: store.clone(),
                members: None,
                values: None,
                queues: None,
                journal: None,
                blobs: None,
            },
            store,
        }
    }

    /// The parts `machine`, which holds references to blobs at `places`, needs and these stores
    /// lack, all of them.
    pub(super) fn missing_for(&self, machine: &Machine, places: &BlobPlaces) -> Vec<StorePart> {
        StorePart::EVERY
            .into_iter()
            .filter(|part| part.needed_by(machine, places) && !self.keeps(*part))
            .collect()
    }

    /// Whether `part` was named of the store.
    pub fn keeps(&self, part: StorePart) -> bool {
        match part {
            StorePart::Members => self.members.is_some(),
            StorePart::Values => self.values.is_some(),
            StorePart::Queues => self.queues.is_some(),
            StorePart::Journal => self.journal.is_some(),
            StorePart::Blobs => self.blobs.is_some(),
        }
    }

    /// These stores without the parts `machine` does not need: a pool does nothing of a part its
    /// machine does not state.
    pub(super) fn for_machine(self, machine: &Machine, places: &BlobPlaces) -> Self {
        let needed = |part: StorePart| part.needed_by(machine, places);
        Self {
            sessions: self.sessions,
            members: self.members.filter(|_| needed(StorePart::Members)),
            values: self.values.filter(|_| needed(StorePart::Values)),
            queues: self.queues.filter(|_| needed(StorePart::Queues)),
            journal: self.journal.filter(|_| needed(StorePart::Journal)),
            blobs: self.blobs.filter(|_| needed(StorePart::Blobs)),
        }
    }
}

/// One store being given to a pool, part by part: each part is a contract `S` implements, so one
/// it does not keep is refused where the program is compiled.
pub struct KeptIn<S> {
    store: Arc<S>,
    stores: PoolStores,
}

impl<S> KeptIn<S> {
    /// The store keeps the members of the open machines the machine is bound to
    /// (docs/adr/0113): a write made under an incarnation is judged in its own transaction (D5),
    /// and the pool lets go of what its sessions hold of a member whose lease ended
    /// ([`Pool::end_members`](super::Pool::end_members)).
    pub fn members(mut self) -> Self
    where
        S: MembershipStore + 'static,
    {
        self.stores.members = Some(self.store.clone());
        self
    }

    /// The store keeps the changelogs of the values the sessions publish, and their subscribers'
    /// subscriptions (docs/adr/0152): each changelog is written by the write that keeps the
    /// checkpoint that made it (D2). The server that answers the subscribers reads them from
    /// [`Pool::values`](super::Pool::values).
    pub fn values(mut self) -> Self
    where
        S: PublishingStore + 'static,
    {
        self.stores.values = Some(self.store.clone());
        self
    }

    /// The store keeps the queues of the machine's bindings over it (docs/adr/0182): what a
    /// session sends a peer bound so is appended by the write that keeps the checkpoint that sent
    /// it (D2), and [`Pool::read_queues`](super::Pool::read_queues) hands each session what its
    /// peers' sessions queued for it (D3). `queues` is what the pools of the process bound over
    /// one store share: a pool over a store whose identity is not the one they joined is refused,
    /// as one whose store does not answer it is.
    pub fn queues(mut self, queues: Arc<Queues>) -> Self
    where
        S: QueueStore + 'static,
    {
        self.stores.queues = Some((self.store.clone(), queues));
        self
    }

    /// The store keeps the journals the machine follows (docs/adr/0114, D4), which the pools of
    /// the followed machines write through their own handles of it: the host calls
    /// [`Pool::follow`](super::Pool::follow) on its schedule.
    pub fn journal(mut self) -> Self
    where
        S: JournalStore + 'static,
    {
        self.stores.journal = Some(self.store.clone());
        self
    }

    /// The store keeps the blobs the machine's sessions hold references to (docs/adr/0153): each
    /// session's grants are written by the write that keeps the checkpoint that names them (D4),
    /// and `handles`, the store's handle key, makes what each holder asks by (D3). Every process
    /// over the store makes them by one key.
    pub fn blobs(mut self, handles: Arc<dyn BlobHandles>) -> Self
    where
        S: BlobStore + 'static,
    {
        self.stores.blobs = Some((self.store.clone(), handles));
        self
    }
}

impl<S> From<KeptIn<S>> for PoolStores {
    fn from(kept: KeptIn<S>) -> Self {
        kept.stores
    }
}
