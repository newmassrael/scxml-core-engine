// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The outboxes of a server's clients under `receipt: durable` (docs/adr/0109, D10; SCE_MESH.md
//! sections 10.11 and 22.3), as the process holds them: a cache of what the session store keeps.
//!
//! What a session of a keyed pool sends a client whose `https` accepting binding is durable is
//! appended to the client's outbox by the same store write that keeps the session's checkpoint
//! (`SessionStore::write`), so the client's mailbox holds nothing a crash of the server could lose,
//! and the session holds nothing for it once the write answered. [`Outboxes`] is what the pool and
//! the server share of it:
//!
//! - **A cache of the store.** A client's outbox is read from the store at its first use in the
//!   process, and kept in step after: the pool adds what each write appended
//!   ([`Outboxes::committed`]), and an acknowledgement deletes in the store first and then here
//!   ([`Outboxes::acknowledge`]). The server answers an exchange from it
//!   ([`Outboxes::response`]), and is woken when an append arrives ([`Outboxes::watch`]), which
//!   ends a held exchange.
//! - **No number is passed over.** A client acknowledges by the last number it was handed, which
//!   deletes every entry up to it, so a response that began past an entry, or left one out, would
//!   have the client acknowledge what it never saw. The writes of several sessions are made durable
//!   in one order and told here in another, by the thread of each: an append told before the one it
//!   follows waits for it, and is carried only behind it.
//! - **The durable window.** The binding's `mailbox` bounds the client's outbox together with what
//!   the pool's sessions produced for it and no write appended yet. Every session's router takes a
//!   place for each envelope it writes to the client ([`Outboxes::window`], a
//!   [`crate::router::Window`]), and one that finds none is refused as SCE_MESH.md section 16.7
//!   row 9 at admit: a send that was never accepted is told, and nothing accepted is dropped. The
//!   place is given back when the envelope is acknowledged, or when the session that held it was
//!   dropped before any write appended it ([`Outboxes::unreserve`]).
//! - **Expiry.** An entry older than the binding's `retain_ms` is deleted by the store, which
//!   notes it for the session that sent it in the same transaction ([`Outboxes::expire`]).
//!
//! The numbering is the store's: an outbox numbers in the incarnation it was opened in, and a
//! restart keeps both, so a client acknowledges across a restart of its server.
//!
//! What the process holds of the outboxes is reported to the committer's metrics
//! (docs/adr/0109, D16): every envelope the cache takes or lets go moves
//! `sce_pool_outbox_depth`, and every entry an expiry deleted moves `sce_pool_outbox_expiries`.

use alloc::collections::{BTreeMap, VecDeque};
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::sync::{Mutex, MutexGuard, PoisonError};

use sce_rust_metrics::{Counter, Gauge, Metrics};
use sce_rust_session_store::{Appended, Expiry, Failure, Outbox, SessionStore};

use crate::commit::Committer;
use crate::peers::{instance_of, Machine, PeerLink, Receipt};
use crate::router::Window;

/// What an accepting binding under `receipt: durable` keeps of one client (docs/adr/0109, D10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutboxBinding {
    /// deploy.yaml's `mailbox`: the durable window, the envelopes the client's outbox and what is
    /// produced for it and not yet appended hold at most.
    pub window: usize,
    /// deploy.yaml's `retain_ms`: how long an entry is kept unless the client acknowledges it.
    pub retain_ms: u64,
}

/// What the server is told when an append arrives for a client: the client's name.
pub type Wake = Arc<dyn Fn(&str) + Send + Sync>;

/// The outboxes of a server's durable clients. See the module documentation.
pub struct Outboxes {
    /// The committer of the store the outboxes are kept in: an acknowledgement is committed
    /// through it, with the checkpoints of the pool's sessions (docs/adr/0109, D15); a read goes
    /// to its store directly.
    committer: Arc<Committer>,
    bindings: BTreeMap<String, OutboxBinding>,
    /// The open machines whose instances each keep an outbox of their own, named by the pair
    /// `<machine>/<instance>`, by machine (docs/adr/0113, D4): one ends with its member's lease
    /// ([`Outboxes::end`]).
    open: BTreeMap<String, OutboxBinding>,
    clients: Mutex<BTreeMap<String, Client>>,
    wake: Mutex<Option<Wake>>,
}

/// One client's outbox as the process holds it.
#[derive(Default)]
struct Client {
    /// What the store holds, once read.
    held: Option<Held>,
    /// The places taken by what the sessions produced for the client that no write appended yet.
    reserved: usize,
}

impl Client {
    /// How many envelopes the process holds of the outbox: what it adds to
    /// `sce_pool_outbox_depth`.
    fn depth(&self) -> usize {
        self.held.as_ref().map_or(0, Held::depth)
    }
}

/// What the store holds of one client's outbox, as far as the process was told.
struct Held {
    incarnation: String,
    /// Every entry the outbox holds numbered below `next`, oldest first.
    entries: VecDeque<Cached>,
    /// The number the next append in the outbox's order takes: every one below it was read of the
    /// store or told since.
    next: u64,
    /// The appends told before one they follow, by number, each above `next`. The one missing is
    /// told by the thread whose write made it, or was made by another process, and is then read of
    /// the store at the client's next exchange ([`Outboxes::open`]).
    ahead: BTreeMap<u64, Cached>,
}

/// An entry of an outbox: its number, when it was appended, and its envelope.
struct Cached {
    number: u64,
    at_ms: u64,
    envelope: Vec<u8>,
}

impl Held {
    fn of(outbox: Outbox) -> Self {
        Held {
            incarnation: outbox.incarnation,
            entries: outbox
                .entries
                .into_iter()
                .map(|entry| Cached {
                    number: entry.number,
                    at_ms: entry.at_ms,
                    envelope: entry.envelope,
                })
                .collect(),
            next: outbox.next,
            ahead: BTreeMap::new(),
        }
    }

    /// How many envelopes the process holds of the outbox.
    fn depth(&self) -> usize {
        self.entries.len() + self.ahead.len()
    }

    /// Whether an append was told whose predecessor was not.
    fn misses_one(&self) -> bool {
        !self.ahead.is_empty()
    }

    /// The oldest entry the process holds.
    fn oldest(&self) -> Option<&Cached> {
        self.entries.front().or_else(|| self.ahead.values().next())
    }

    /// A write of this process appended `entry`: take it, and every one that waited for it, behind
    /// the entries it follows. One numbered below `next` was in the outbox as it was read, and is
    /// held, or was acknowledged or expired since.
    fn appended(&mut self, entry: Cached) {
        if entry.number < self.next {
            return;
        }
        self.ahead.insert(entry.number, entry);
        while let Some(entry) = self.ahead.remove(&self.next) {
            self.next = entry.number.saturating_add(1);
            self.entries.push_back(entry);
        }
    }
}

/// What a response carries of an outbox (SCE_MESH.md section 22.3): the incarnation it numbers
/// in, the number of its first envelope (`None` when it carries none), and the envelopes as a
/// CBOR sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    pub incarnation: String,
    pub first: Option<u64>,
    pub body: Vec<u8>,
}

/// What the process holds of one client's outbox ([`Outboxes::entries`]): the incarnation it
/// numbers in, and its envelopes with their numbers, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldOutbox {
    pub incarnation: String,
    pub envelopes: Vec<(u64, Vec<u8>)>,
}

impl Outboxes {
    /// The outboxes of the clients `bindings` names, kept in the store `committer` commits to.
    pub fn new(committer: Arc<Committer>, bindings: BTreeMap<String, OutboxBinding>) -> Self {
        Outboxes {
            committer,
            bindings,
            open: BTreeMap::new(),
            clients: Mutex::new(BTreeMap::new()),
            wake: Mutex::new(None),
        }
    }

    /// The store the outboxes are kept in.
    fn store(&self) -> &dyn SessionStore {
        self.committer.store().as_ref()
    }

    /// What the outboxes report to: their committer's metrics (docs/adr/0109, D16).
    fn metrics(&self) -> &dyn Metrics {
        self.committer.metrics().as_ref()
    }

    /// A client's outbox went from `before` envelopes held in the process to `after`
    /// (docs/adr/0109, D16).
    fn moved(&self, before: usize, after: usize) {
        if before != after {
            let delta = i64::try_from(after).unwrap_or(i64::MAX)
                - i64::try_from(before).unwrap_or(i64::MAX);
            self.metrics().adjust(Gauge::OutboxDepth, delta);
        }
    }

    /// The outboxes of `machine`'s clients whose `https` accepting binding declares `receipt:
    /// durable`, and of each instance of an open machine bound so (docs/adr/0113, D4), kept in
    /// the store `committer` commits to; `None` when it has none.
    pub fn of_machine(machine: &Machine, committer: Arc<Committer>) -> Option<Arc<Self>> {
        let durable = |peer: &crate::peers::Peer| match peer.link {
            PeerLink::HttpsAccept {
                receipt: Receipt::Durable { .. },
                mailbox,
                retain_ms,
                ..
            } => Some((
                peer.name.to_string(),
                OutboxBinding {
                    window: mailbox as usize,
                    retain_ms,
                },
            )),
            _ => None,
        };
        let bindings: BTreeMap<String, OutboxBinding> =
            machine.peers.iter().filter_map(durable).collect();
        let open: BTreeMap<String, OutboxBinding> = machine
            .open_peers
            .iter()
            .filter_map(|open| durable(&open.peer))
            .collect();
        (!bindings.is_empty() || !open.is_empty()).then(|| {
            Arc::new(Self {
                open,
                ..Self::new(committer, bindings)
            })
        })
    }

    /// What `client`'s binding keeps of it: its own, or its open machine's when it is an instance
    /// of one (docs/adr/0113, D4).
    fn binding(&self, client: &str) -> Option<&OutboxBinding> {
        self.bindings
            .get(client)
            .or_else(|| instance_of(client).and_then(|(machine, _)| self.open.get(machine)))
    }

    /// Whether each instance of the open machine `machine` keeps an outbox of its own.
    pub fn keeps_instances_of(&self, machine: &str) -> bool {
        self.open.contains_key(machine)
    }

    /// Every client the process holds an outbox of, or took a place in one's window for, and every
    /// listed client whose binding keeps one: what an expiry looks at, and what a session let go
    /// gives back the places of.
    pub fn clients(&self) -> Vec<String> {
        let held = lock(&self.clients);
        let mut clients: Vec<String> = self.bindings.keys().cloned().collect();
        for client in held.keys() {
            if !self.bindings.contains_key(client) {
                clients.push(client.clone());
            }
        }
        clients
    }

    /// Whether the store the outboxes are kept in answers a read now ([`Committer::store_answers`]):
    /// what the server's readiness asks of a durable binding (docs/adr/0109, D16).
    pub fn store_answers(&self) -> bool {
        self.committer.store_answers()
    }

    /// Whether `client`'s binding keeps a durable outbox.
    pub fn keeps(&self, client: &str) -> bool {
        self.binding(client).is_some()
    }

    /// Every client whose binding keeps a durable outbox, with what it keeps.
    pub fn bindings(&self) -> impl Iterator<Item = (&str, &OutboxBinding)> + '_ {
        self.bindings
            .iter()
            .map(|(client, binding)| (client.as_str(), binding))
    }

    /// Call `wake` with a client's name whenever an append to its outbox arrives, once the
    /// outbox holds it: the server ends a held exchange of the client with it.
    pub fn watch(&self, wake: Wake) {
        *lock(&self.wake) = Some(wake);
    }

    /// The window of `client`'s outbox, which every session's router takes a place in for each
    /// envelope it writes to the client (`Router::bound_window`); `None` when the client's
    /// binding keeps no outbox.
    pub fn window(self: &Arc<Self>, client: &str) -> Option<Arc<dyn Window>> {
        self.keeps(client).then(|| {
            let window: Arc<dyn Window> = Arc::new(ClientWindow {
                outboxes: Arc::clone(self),
                client: client.to_string(),
            });
            window
        })
    }

    /// Take a place for one more envelope to `client`, or answer how many the window holds
    /// when it holds its most. An outbox not read yet is read first, so that what a restart kept
    /// counts; one that cannot be read is answered as a full window, so that no envelope is
    /// accepted that the bound cannot be kept for.
    fn reserve(&self, client: &str) -> Result<(), u32> {
        let Some(binding) = self.binding(client).copied() else {
            return Ok(());
        };
        let full = |depth: usize| u32::try_from(depth).unwrap_or(u32::MAX);
        let mut clients = lock(&self.clients);
        let slot = clients.entry(client.to_string()).or_default();
        if slot.held.is_none() {
            // One the store holds none of is empty until the first append opens it, and is read
            // again then.
            match self.store().outbox(client) {
                Ok(outbox) => {
                    slot.held = outbox.map(Held::of);
                    self.moved(0, slot.depth());
                }
                Err(_) => return Err(full(binding.window)),
            }
        }
        let depth = slot.depth() + slot.reserved;
        if depth >= binding.window {
            return Err(full(depth));
        }
        slot.reserved += 1;
        Ok(())
    }

    /// Give back `places` taken for `client` by envelopes no write will append: their session
    /// was dropped before a durable write held them.
    pub fn unreserve(&self, client: &str, places: usize) {
        if let Some(held) = lock(&self.clients).get_mut(client) {
            held.reserved = held.reserved.saturating_sub(places);
        }
    }

    /// A write appended `appended` at `at_ms`, the envelopes `envelopes` in the same order: keep
    /// them for the clients' exchanges, give back the places they took when they were `reserved`
    /// at admit (an answer the host made in a session's place took none), and wake each client's
    /// held exchange.
    pub fn committed(
        &self,
        appended: &[Appended],
        envelopes: &[Vec<u8>],
        at_ms: u64,
        reserved: bool,
    ) {
        let mut woken: Vec<String> = Vec::new();
        {
            let mut clients = lock(&self.clients);
            for (kept, envelope) in appended.iter().zip(envelopes) {
                let client = clients.entry(kept.client.clone()).or_default();
                let before = client.depth();
                if reserved {
                    client.reserved = client.reserved.saturating_sub(1);
                }
                match client.held.as_mut() {
                    Some(held) if held.incarnation == kept.incarnation => held.appended(Cached {
                        number: kept.number,
                        at_ms,
                        envelope: envelope.clone(),
                    }),
                    // The outbox ended and was opened again: which numbering stands is read of the
                    // store.
                    Some(_) => client.held = None,
                    // Read at its first use, this append among its entries.
                    None => {}
                }
                self.moved(before, client.depth());
                if !woken.contains(&kept.client) {
                    woken.push(kept.client.clone());
                }
            }
        }
        let wake = lock(&self.wake).clone();
        if let Some(wake) = wake {
            for client in &woken {
                wake(client);
            }
        }
    }

    /// The outbox of `client` for its exchange: read from the store when the process holds none, or
    /// misses an entry of it that another process appended, and opened in `incarnation` at `now_ms`
    /// when the store holds none either. Answers the incarnation it numbers in.
    pub fn open(&self, client: &str, incarnation: &str, now_ms: u64) -> Result<String, Failure> {
        let mut clients = lock(&self.clients);
        if let Some(held) = clients
            .get(client)
            .and_then(|held| held.held.as_ref())
            .filter(|held| !held.misses_one())
        {
            return Ok(held.incarnation.clone());
        }
        let outbox = self.store().open_outbox(client, incarnation, now_ms)?;
        let held = Held::of(outbox);
        let opened = held.incarnation.clone();
        let slot = clients.entry(client.to_string()).or_default();
        let before = slot.depth();
        slot.held = Some(held);
        self.moved(before, slot.depth());
        Ok(opened)
    }

    /// Delete from `client`'s outbox, in the store and then here, every entry numbered at most
    /// `through`, when `incarnation` is the one it numbers in (SCE_MESH.md section 22.3): the
    /// acknowledgement of the binding. The places the entries held in the window are free again.
    /// The deletion is committed through the pool's committer, so it waits for the commit that
    /// holds it: a caller on an asynchronous runtime calls this from a thread that may block.
    pub fn acknowledge(
        &self,
        client: &str,
        incarnation: &str,
        through: u64,
        now_ms: u64,
    ) -> Result<u64, Failure> {
        // docs/adr/0109, D15: committed with the checkpoints the pool's sessions hand the
        // committer meanwhile, and answered once that commit is durable.
        let deleted = self
            .committer
            .acknowledge(client, incarnation, through, now_ms)?;
        let mut clients = lock(&self.clients);
        if let Some(held) = clients
            .get_mut(client)
            .and_then(|held| held.held.as_mut())
            .filter(|held| held.incarnation == incarnation)
        {
            let before = held.depth();
            while held
                .entries
                .front()
                .is_some_and(|entry| entry.number <= through)
            {
                held.entries.pop_front();
            }
            held.ahead.retain(|number, _| *number > through);
            self.moved(before, held.depth());
        }
        Ok(deleted)
    }

    /// Whether `client`'s outbox holds an envelope: what ends a held exchange. One that waits for
    /// the one before it ends it too: the client's next exchange reads what is missing
    /// ([`Self::open`]).
    pub fn holds(&self, client: &str) -> bool {
        lock(&self.clients)
            .get(client)
            .and_then(|held| held.held.as_ref())
            .is_some_and(|held| held.depth() > 0)
    }

    /// What a response to `client` carries (SCE_MESH.md section 22.3): the oldest envelopes of its
    /// outbox that fit in `most` bytes, and always the first, so that an envelope larger than the
    /// bound still leaves; and none past a number the outbox does not hold, since a response names
    /// its first number alone and the client counts on from it. `None` when the process holds no
    /// outbox of the client: one not opened.
    pub fn response(&self, client: &str, most: usize) -> Option<Carried> {
        let clients = lock(&self.clients);
        let held = clients.get(client)?.held.as_ref()?;
        let first = held.entries.front().map(|entry| entry.number);
        let mut next = first;
        let mut body = Vec::new();
        for entry in &held.entries {
            let full = !body.is_empty() && body.len().saturating_add(entry.envelope.len()) > most;
            if full || next != Some(entry.number) {
                break;
            }
            body.extend_from_slice(&entry.envelope);
            next = entry.number.checked_add(1);
        }
        Some(Carried {
            incarnation: held.incarnation.clone(),
            first,
            body,
        })
    }

    /// What the process holds of `client`'s outbox, its incarnation and its envelopes by number,
    /// oldest first, up to the first the process was not told of: for a host that carries the
    /// binding's exchanges itself and frames them as it frames them. `None` when the process holds
    /// no outbox of the client: one not opened.
    pub fn entries(&self, client: &str) -> Option<HeldOutbox> {
        let clients = lock(&self.clients);
        let held = clients.get(client)?.held.as_ref()?;
        Some(HeldOutbox {
            incarnation: held.incarnation.clone(),
            envelopes: held
                .entries
                .iter()
                .map(|entry| (entry.number, entry.envelope.clone()))
                .collect(),
        })
    }

    /// Expire `client`'s outbox at `now_ms`: the store deletes at most `limit` of its entries
    /// older than the binding's `retain_ms`, notes each for the session that sent it, and closes
    /// the outbox once it holds nothing and nothing touched it for as long (docs/adr/0109, D10).
    /// What the store deleted is let go here too.
    pub fn expire(&self, client: &str, now_ms: u64, limit: usize) -> Result<Expiry, Failure> {
        let Some(binding) = self.binding(client) else {
            return Ok(Expiry::default());
        };
        self.expire_before(client, now_ms.saturating_sub(binding.retain_ms), limit)
    }

    /// End `client`'s outbox, the outbox of an instance of an open machine whose membership
    /// ended (docs/adr/0113, D4: a member's records, window and outbox end with its lease). What
    /// it still owes is let go as `retain_ms` lets an entry go, at most `limit` entries a call,
    /// each noted in the same transaction for the session that sent it, which is told as
    /// SCE_MESH.md section 16.7 row 15; and the outbox is closed once it holds nothing, so the
    /// instance's next exchange opens one in another incarnation. A client whose binding keeps no
    /// outbox has none to end.
    pub fn end(&self, client: &str, limit: usize) -> Result<Expiry, Failure> {
        if !self.keeps(client) {
            return Ok(Expiry::default());
        }
        self.expire_before(client, u64::MAX, limit)
    }

    /// Let go of at most `limit` entries of `client`'s outbox appended before `before_ms`, in
    /// the store and then here, closing it once it holds nothing and nothing touched it since.
    fn expire_before(&self, client: &str, before: u64, limit: usize) -> Result<Expiry, Failure> {
        let expiry = self.store().expire(client, before, limit)?;
        if !expiry.expired.is_empty() {
            let expired = u64::try_from(expiry.expired.len()).unwrap_or(u64::MAX);
            self.metrics().count(Counter::OutboxExpiries, expired);
        }
        let mut clients = lock(&self.clients);
        if let Some(held) = clients.get_mut(client) {
            let depth = held.depth();
            if expiry.closed {
                held.held = None;
            } else if let Some(cached) = held.held.as_mut() {
                let kept = |number: u64| {
                    !expiry
                        .expired
                        .iter()
                        .any(|expired| expired.entry.number == number)
                };
                cached.entries.retain(|entry| kept(entry.number));
                cached.ahead.retain(|number, _| kept(*number));
            }
            self.moved(depth, held.depth());
        }
        Ok(expiry)
    }

    /// The retain of `client`'s binding, in milliseconds, when it keeps an outbox.
    pub fn retain_ms(&self, client: &str) -> Option<u64> {
        self.binding(client).map(|binding| binding.retain_ms)
    }

    /// The earliest moment an entry the process holds comes to expire, in milliseconds since the
    /// Unix epoch: what a host's clock loop wakes for. Outboxes not read in this process are not
    /// counted; the host calls the pool's expiry on its own schedule besides.
    pub fn next_expiry_ms(&self) -> Option<u64> {
        let clients = lock(&self.clients);
        clients
            .iter()
            .filter_map(|(client, held)| {
                let retain = self.binding(client)?.retain_ms;
                let first = held.held.as_ref()?.oldest()?;
                Some(first.at_ms.saturating_add(retain))
            })
            .min()
    }
}

/// The window of one client's outbox, as a session's router takes places in it.
struct ClientWindow {
    outboxes: Arc<Outboxes>,
    client: String,
}

impl Window for ClientWindow {
    fn reserve(&self) -> Result<(), u32> {
        self.outboxes.reserve(&self.client)
    }
}

/// `mutex`'s value, whatever a thread that panicked while it held it left: every value here is
/// changed in steps that leave it whole.
fn lock<V>(mutex: &Mutex<V>) -> MutexGuard<'_, V> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_session_store::{Append, MemoryStore};
    use std::time::Duration;

    const PHONE: &str = "phone";
    const FIRST: &str = "a1";
    const ALL: usize = 1_024;
    const RETAIN_MS: u64 = 1_000;

    fn outboxes(store: &MemoryStore) -> Outboxes {
        let binding = OutboxBinding {
            window: 8,
            retain_ms: RETAIN_MS,
        };
        Outboxes::new(
            Arc::new(Committer::new(Arc::new(store.clone()), Duration::ZERO)),
            [(PHONE.to_string(), binding)].into_iter().collect(),
        )
    }

    /// The one-byte envelope `byte` appended for the phone in `store` at `at_ms`, as a write of any
    /// process appends one, and the bytes it is.
    fn append(store: &MemoryStore, byte: u8, at_ms: u64) -> (Vec<Appended>, [Vec<u8>; 1]) {
        let envelope = [byte];
        let appended = store
            .append(
                &[Append {
                    client: PHONE,
                    incarnation: FIRST,
                    sender: None,
                    envelope: &envelope,
                }],
                at_ms,
            )
            .expect("an append");
        (appended, [envelope.to_vec()])
    }

    /// The first number the phone is answered, and the envelopes behind it.
    fn answered(outboxes: &Outboxes) -> (Option<u64>, Vec<u8>) {
        let carried = outboxes.response(PHONE, ALL).expect("an opened outbox");
        (carried.first, carried.body)
    }

    fn open(outboxes: &Outboxes) {
        let opened = outboxes.open(PHONE, FIRST, 0).expect("the outbox opened");
        assert_eq!(opened, FIRST);
    }

    /// Two writes of two sessions become durable in one order, and the thread of the second is the
    /// first to tell it. Red if the second is carried then: the phone would acknowledge its number,
    /// which deletes the first, an envelope it never saw.
    #[test]
    fn an_append_told_before_the_one_it_follows_is_carried_behind_it() {
        let store = MemoryStore::new();
        let outboxes = outboxes(&store);
        open(&outboxes);
        let first = append(&store, 1, 0);
        let second = append(&store, 2, 0);
        let third = append(&store, 3, 0);

        outboxes.committed(&second.0, &second.1, 0, false);
        assert_eq!(answered(&outboxes), (None, vec![]));
        outboxes.committed(&third.0, &third.1, 0, false);
        assert_eq!(answered(&outboxes), (None, vec![]));
        assert_eq!(
            outboxes.next_expiry_ms(),
            Some(RETAIN_MS),
            "one that waits comes to expire as the others do"
        );

        outboxes.committed(&first.0, &first.1, 0, false);
        assert_eq!(answered(&outboxes), (Some(1), vec![1, 2, 3]));

        // What the phone was handed is all an acknowledgement of it deletes.
        outboxes.acknowledge(PHONE, FIRST, 3, 0).expect("the store");
        assert_eq!(answered(&outboxes), (None, vec![]));
        let fourth = append(&store, 4, 0);
        outboxes.committed(&fourth.0, &fourth.1, 0, false);
        assert_eq!(answered(&outboxes), (Some(4), vec![4]));
    }

    /// The entry another process appended is told to no thread of this one. Red if the exchange
    /// that finds it missing does not read the outbox again: the phone would be owed what follows
    /// it for as long as the process lives, or be handed it with the missing one passed over.
    #[test]
    fn an_entry_another_process_appended_is_read_at_the_next_exchange() {
        let store = MemoryStore::new();
        let outboxes = outboxes(&store);
        open(&outboxes);
        append(&store, 1, 0);
        let second = append(&store, 2, 0);
        outboxes.committed(&second.0, &second.1, 0, false);
        assert_eq!(answered(&outboxes), (None, vec![]));
        assert!(outboxes.holds(PHONE), "the exchange held meanwhile ends");
        open(&outboxes);
        assert_eq!(answered(&outboxes), (Some(1), vec![1, 2]));
    }

    /// An outbox read between a write and the word of it holds what the write appended. Red if the
    /// word adds it again, or gives up what was read.
    #[test]
    fn an_append_the_outbox_was_read_with_is_held_once() {
        let store = MemoryStore::new();
        let outboxes = outboxes(&store);
        let first = append(&store, 1, 0);
        let second = append(&store, 2, 0);
        open(&outboxes);
        outboxes.committed(&second.0, &second.1, 0, false);
        outboxes.committed(&first.0, &first.1, 0, false);
        assert_eq!(answered(&outboxes), (Some(1), vec![1, 2]));
    }

    /// An entry whose writer read the clock before the one ahead of it expires before it, and leaves
    /// a number no entry has. Red if a response goes on past it: the phone would count what follows
    /// under the number of what expired.
    #[test]
    fn a_response_ends_at_a_number_no_entry_has() {
        let store = MemoryStore::new();
        let outboxes = outboxes(&store);
        append(&store, 1, 20);
        append(&store, 2, 10);
        append(&store, 3, 20);
        open(&outboxes);
        let expiry = outboxes
            .expire(PHONE, RETAIN_MS + 11, 8)
            .expect("the store");
        assert_eq!(expiry.expired.len(), 1);
        assert_eq!(answered(&outboxes), (Some(1), vec![1]));
        outboxes.acknowledge(PHONE, FIRST, 1, 0).expect("the store");
        assert_eq!(answered(&outboxes), (Some(3), vec![3]));
    }

    /// Red if an entry that waits for the one before it outlives its expiry in the process, or an
    /// acknowledgement that covers it: its expiry would be due for ever.
    #[test]
    fn an_entry_that_waits_is_let_go_with_the_store() {
        let store = MemoryStore::new();
        let outboxes = outboxes(&store);
        open(&outboxes);
        append(&store, 1, 0);
        let second = append(&store, 2, 0);
        append(&store, 3, 20);
        outboxes.committed(&second.0, &second.1, 0, false);
        let expiry = outboxes.expire(PHONE, RETAIN_MS + 1, 8).expect("the store");
        assert_eq!(expiry.expired.len(), 2);
        assert!(!expiry.closed, "the third entry is kept");
        assert_eq!(outboxes.next_expiry_ms(), None);

        let fourth = append(&store, 4, 20);
        outboxes.committed(&fourth.0, &fourth.1, 20, false);
        outboxes.acknowledge(PHONE, FIRST, 4, 0).expect("the store");
        assert_eq!(outboxes.next_expiry_ms(), None);
        assert!(!outboxes.holds(PHONE));
    }
}
