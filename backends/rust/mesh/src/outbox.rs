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
//! - **No client waits for another's read.** An outbox is read with the table of them let go of, so a
//!   store that keeps one read waiting holds up no exchange that is answered from memory, which a
//!   server looks up on the threads its runtime shares (docs/adr/0248, D1). What is told of the
//!   outbox meanwhile is taken in by what was read of it.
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
//! `sce_pool_outbox_depth`, and every entry the store let go of undelivered, past its retain or with
//! the membership it was kept for, moves `sce_pool_outbox_expiries`.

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
    /// `<machine>/<instance>`, by machine (docs/adr/0113, D4): one ends in the write that ends its
    /// member's incarnation ([`Outboxes::ended`], [`Outboxes::open`]).
    open: BTreeMap<String, OutboxBinding>,
    clients: Mutex<BTreeMap<String, Client>>,
    wake: Mutex<Option<Wake>>,
}

/// One client's outbox as the process holds it.
#[derive(Default)]
struct Client {
    /// The latest incarnation of its instance's membership an exchange opened the outbox under
    /// ([`Outboxes::open`]); `None` before one, and for a client that is no instance.
    under: Option<u64>,
    /// What the store holds, once read.
    held: Option<Held>,
    /// The places taken by what the sessions produced for the client that no write appended yet.
    reserved: usize,
    /// How many reads of the outbox go on now ([`BeingRead`]).
    reading: usize,
    /// What was told of the outbox while one goes on, oldest first; nothing while none does. A read
    /// that began at a length of it takes in what follows ([`Client::take`]).
    meanwhile: Vec<Told>,
    /// How many reads were taken in, by which a read knows that another was since it began.
    taken: u64,
}

/// A change of a client's outbox the store has made, told to the process that holds it.
#[derive(Debug, Clone)]
enum Told {
    /// `entry` was appended to the outbox that numbers in `incarnation`.
    Appended { incarnation: String, entry: Cached },
    /// Every entry numbered at most `through` in `incarnation` was acknowledged and deleted.
    Acknowledged { incarnation: String, through: u64 },
    /// The entries of these numbers were deleted by an expiry.
    Expired(Vec<u64>),
    /// The outbox ended: an expiry closed it, its instance's membership ended ([`Outboxes::ended`]),
    /// or a later incarnation of the instance was confirmed ([`Outboxes::stand_under`]); the
    /// client's next exchange opens another.
    Closed,
}

impl Client {
    /// How many envelopes the process holds of the outbox: what it adds to
    /// `sce_pool_outbox_depth`.
    fn depth(&self) -> usize {
        self.held.as_ref().map_or(0, Held::depth)
    }

    /// Take in `told`, and keep it for the reads that go on.
    fn tell(&mut self, told: Told) {
        if self.reading > 0 {
            self.meanwhile.push(told.clone());
        }
        if self.held.as_mut().is_some_and(|held| !held.take_in(told)) {
            self.held = None;
        }
    }

    /// Hold `outbox`, what a read answered that began once `taken` reads had been taken in and
    /// `since` changes told, with every change told while it went on. Whether it is what stands:
    /// false when another read was taken in meanwhile, when what was told says that the outbox read
    /// ended, or when the store held none and something was told of one.
    fn take(&mut self, outbox: Option<Outbox>, taken: u64, since: usize) -> bool {
        if self.taken != taken {
            return false;
        }
        let mut meanwhile = self.meanwhile.iter().skip(since).cloned();
        let Some(outbox) = outbox else {
            return meanwhile.next().is_none();
        };
        let mut held = Held::of(outbox);
        if !meanwhile.all(|told| held.take_in(told)) {
            return false;
        }
        self.held = Some(held);
        self.taken += 1;
        true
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
#[derive(Debug, Clone)]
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

    /// Take in `told`, a change the store made before the outbox was read of it or after. Whether the
    /// outbox still stands: false when it ended, or when an entry was appended in another
    /// incarnation than its own, so that which numbering stands is read of the store.
    fn take_in(&mut self, told: Told) -> bool {
        match told {
            Told::Appended { incarnation, entry } => {
                if incarnation != self.incarnation {
                    return false;
                }
                self.appended(entry);
            }
            Told::Acknowledged {
                incarnation,
                through,
            } => {
                // One of another incarnation deleted nothing of this one.
                if incarnation == self.incarnation {
                    self.let_go(|number| number <= through);
                }
            }
            Told::Expired(numbers) => self.let_go(|number| numbers.contains(&number)),
            Told::Closed => return false,
        }
        true
    }

    /// Let go of the entries whose numbers the store `deleted`.
    fn let_go(&mut self, deleted: impl Fn(u64) -> bool) {
        self.entries.retain(|entry| !deleted(entry.number));
        self.ahead.retain(|number, _| !deleted(*number));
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
        // One the store holds none of is empty until the first append opens it, and is read again
        // then.
        if self
            .ensure_held(client, false, || self.store().outbox(client))
            .is_err()
        {
            return Err(full(binding.window));
        }
        let mut clients = lock(&self.clients);
        let slot = clients.entry(client.to_string()).or_default();
        let depth = slot.depth() + slot.reserved;
        if depth >= binding.window {
            return Err(full(depth));
        }
        slot.reserved += 1;
        Ok(())
    }

    /// See to it that the process holds `client`'s outbox, by `read` when it holds none, or, when it
    /// is to be `whole`, when it misses an entry another process appended. The table is let go of
    /// while the store works, and what is told of the outbox meanwhile is taken in by what was read.
    /// Read again only when that says the outbox read is not the one that stands, or when another
    /// read of it was taken in. Afterwards the process holds it, or the store held none.
    fn ensure_held(
        &self,
        client: &str,
        whole: bool,
        read: impl Fn() -> Result<Option<Outbox>, Failure>,
    ) -> Result<(), Failure> {
        loop {
            let (taken, since) = {
                let mut clients = lock(&self.clients);
                let slot = clients.entry(client.to_string()).or_default();
                if slot
                    .held
                    .as_ref()
                    .is_some_and(|held| !(whole && held.misses_one()))
                {
                    return Ok(());
                }
                slot.reading += 1;
                (slot.taken, slot.meanwhile.len())
            };
            // Ended after the table is let go of below, and when the store fails or panics.
            let _reading = BeingRead {
                outboxes: self,
                client,
            };
            let outbox = read()?;
            let mut clients = lock(&self.clients);
            let slot = clients.entry(client.to_string()).or_default();
            let before = slot.depth();
            let stands = slot.take(outbox, taken, since);
            self.moved(before, slot.depth());
            if stands {
                return Ok(());
            }
        }
    }

    /// Give back `places` taken for `client` by envelopes no write will append: their session
    /// was dropped before a durable write held them.
    pub fn unreserve(&self, client: &str, places: usize) {
        if let Some(held) = lock(&self.clients).get_mut(client) {
            held.reserved = held.reserved.saturating_sub(places);
        }
    }

    /// A write was `given` envelopes at `at_ms`, each with its client, and answered for each in the
    /// same order what it appended, or `None` for one its client's outbox did not take, which was
    /// written for an incarnation of the client that ended (docs/adr/0116, D1): keep what was
    /// appended for the clients' exchanges, give back the places all of them took when they were
    /// `reserved` at admit (an answer the host made in a session's place took none), count what no
    /// outbox took among the envelopes let go undelivered, and wake each held exchange of a client
    /// that something was appended for.
    pub fn committed<'a>(
        &self,
        appended: &[Option<Appended>],
        given: impl IntoIterator<Item = (&'a str, &'a [u8])>,
        at_ms: u64,
        reserved: bool,
    ) {
        self.count_expired(appended.iter().filter(|kept| kept.is_none()).count());
        let mut woken: Vec<String> = Vec::new();
        {
            let mut clients = lock(&self.clients);
            for (kept, (peer, envelope)) in appended.iter().zip(given) {
                let client = clients.entry(peer.to_string()).or_default();
                let before = client.depth();
                if reserved {
                    client.reserved = client.reserved.saturating_sub(1);
                }
                let Some(kept) = kept else {
                    continue;
                };
                // An outbox the process holds none of is read at its first use, this append among
                // its entries.
                client.tell(Told::Appended {
                    incarnation: kept.incarnation.clone(),
                    entry: Cached {
                        number: kept.number,
                        at_ms,
                        envelope: envelope.to_vec(),
                    },
                });
                self.moved(before, client.depth());
                if !woken.iter().any(|woken| woken == peer) {
                    woken.push(peer.to_string());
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

    /// The outbox of `client` for its exchange, which an instance of an open machine makes `under`
    /// an incarnation of its membership and any other client under none: read from the store when the
    /// process holds none, or misses an entry of it that another process appended, or holds the one
    /// of an incarnation before it (docs/adr/0116, D1), and opened in `incarnation` at `now_ms` when
    /// the store holds none either. Answers the incarnation it numbers in.
    pub fn open(
        &self,
        client: &str,
        under: Option<u64>,
        incarnation: &str,
        now_ms: u64,
    ) -> Result<String, Failure> {
        self.stand_under(client, under);
        loop {
            self.ensure_held(client, true, || {
                self.store()
                    .open_outbox(client, incarnation, now_ms)
                    .map(Some)
            })?;
            if let Some(held) = lock(&self.clients)
                .get(client)
                .and_then(|slot| slot.held.as_ref())
            {
                return Ok(held.incarnation.clone());
            }
            // It ended as soon as it was held, and is opened again.
        }
    }

    /// An exchange of `client` is made `under` an incarnation of its membership. The write that
    /// confirmed it ended the outbox the store kept for the one before
    /// ([`sce_rust_session_store::Admission::Confirmed`]), in whichever process that was, so what
    /// this one read before is let go of, and is read of the store again: what was sent to one
    /// incarnation is never given to the next (docs/adr/0116, D1). An incarnation before the latest
    /// changes nothing.
    fn stand_under(&self, client: &str, under: Option<u64>) {
        let mut clients = lock(&self.clients);
        let slot = clients.entry(client.to_string()).or_default();
        if slot.under >= under {
            return;
        }
        slot.under = under;
        let before = slot.depth();
        slot.tell(Told::Closed);
        self.moved(before, slot.depth());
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
        self.tell(
            client,
            Told::Acknowledged {
                incarnation: incarnation.to_string(),
                through,
            },
        );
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
        let before_ms = now_ms.saturating_sub(binding.retain_ms);
        let expiry = self.store().expire(client, before_ms, limit)?;
        self.count_expired(expiry.expired.len());
        if expiry.closed {
            self.tell(client, Told::Closed);
        } else if !expiry.expired.is_empty() {
            let numbers = expiry.expired.iter().map(|expired| expired.entry.number);
            self.tell(client, Told::Expired(numbers.collect()));
        }
        Ok(expiry)
    }

    /// The store removed the member `client` is an instance under `incarnation`, and ended its
    /// outbox in the same write (docs/adr/0113, D4;
    /// [`sce_rust_session_store::Ended::undelivered`]): count the `undelivered` envelopes that write
    /// let go of, and let go of what the process holds of the outbox. One of a later incarnation,
    /// which an exchange can have opened before this is told, stays as it is.
    pub(crate) fn ended(&self, client: &str, incarnation: u64, undelivered: usize) {
        self.count_expired(undelivered);
        let mut clients = lock(&self.clients);
        let Some(slot) = clients.get_mut(client) else {
            return;
        };
        if slot.under > Some(incarnation) {
            return;
        }
        let before = slot.depth();
        slot.tell(Told::Closed);
        self.moved(before, slot.depth());
    }

    /// Count `expired` envelopes the store let go of undelivered, or took into no outbox.
    fn count_expired(&self, expired: usize) {
        if expired > 0 {
            let expired = u64::try_from(expired).unwrap_or(u64::MAX);
            self.metrics().count(Counter::OutboxExpiries, expired);
        }
    }

    /// Tell `client`'s outbox, if the process holds or reads it, of a change the store made.
    fn tell(&self, client: &str, told: Told) {
        let mut clients = lock(&self.clients);
        if let Some(slot) = clients.get_mut(client) {
            let before = slot.depth();
            slot.tell(told);
            self.moved(before, slot.depth());
        }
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

/// One read of `client`'s outbox that goes on, whose end is told however it ends, so that what is
/// told of the outbox is kept for no read that is over.
struct BeingRead<'a> {
    outboxes: &'a Outboxes,
    client: &'a str,
}

impl Drop for BeingRead<'_> {
    fn drop(&mut self) {
        if let Some(slot) = lock(&self.outboxes.clients).get_mut(self.client) {
            slot.reading = slot.reading.saturating_sub(1);
            if slot.reading == 0 {
                slot.meanwhile.clear();
            }
        }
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
    use sce_rust_metrics::recording::Recording;
    use sce_rust_session_store::{
        AcquireError, Addressee, Admission, Append, Due, Lease, LeaseError, MembershipStore,
        MemoryStore, Stored, Terms, Write, WriteError, Written,
    };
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
    fn append(store: &MemoryStore, byte: u8, at_ms: u64) -> (Vec<Option<Appended>>, [u8; 1]) {
        let envelope = [byte];
        let appended = store
            .append(
                &[Append {
                    client: PHONE,
                    incarnation: FIRST,
                    sender: None,
                    under: None,
                    envelope: &envelope,
                    addressed: Addressee::Incarnation,
                    blobs: &[],
                }],
                at_ms,
            )
            .expect("an append");
        (appended, envelope)
    }

    /// Tell `outboxes` that the write that appended `sent` at `at_ms` is durable.
    fn told(outboxes: &Outboxes, sent: &(Vec<Option<Appended>>, [u8; 1]), at_ms: u64) {
        outboxes.committed(&sent.0, [(PHONE, sent.1.as_slice())], at_ms, false);
    }

    /// The first number the phone is answered, and the envelopes behind it.
    fn answered(outboxes: &Outboxes) -> (Option<u64>, Vec<u8>) {
        let carried = outboxes.response(PHONE, ALL).expect("an opened outbox");
        (carried.first, carried.body)
    }

    fn open(outboxes: &Outboxes) {
        let opened = outboxes
            .open(PHONE, None, FIRST, 0)
            .expect("the outbox opened");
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

        told(&outboxes, &second, 0);
        assert_eq!(answered(&outboxes), (None, vec![]));
        told(&outboxes, &third, 0);
        assert_eq!(answered(&outboxes), (None, vec![]));
        assert_eq!(
            outboxes.next_expiry_ms(),
            Some(RETAIN_MS),
            "one that waits comes to expire as the others do"
        );

        told(&outboxes, &first, 0);
        assert_eq!(answered(&outboxes), (Some(1), vec![1, 2, 3]));

        // What the phone was handed is all an acknowledgement of it deletes.
        outboxes.acknowledge(PHONE, FIRST, 3, 0).expect("the store");
        assert_eq!(answered(&outboxes), (None, vec![]));
        let fourth = append(&store, 4, 0);
        told(&outboxes, &fourth, 0);
        assert_eq!(answered(&outboxes), (Some(4), vec![4]));
    }

    /// docs/adr/0116, D1: an envelope written for an incarnation of its client that ended is in no
    /// outbox, and the write that was given it says so: its place in the window is given back, it is
    /// counted among those let go undelivered, and no exchange carries it or is woken for it. Red if
    /// the place stays taken: the window then fills with envelopes no acknowledgement deletes; and
    /// if what a write did not append is told as appended.
    #[test]
    fn an_envelope_no_outbox_took_gives_its_place_back_and_is_carried_by_nothing() {
        let store = MemoryStore::new();
        let recording = Arc::new(Recording::default());
        let outboxes = Outboxes::new(
            Arc::new(Committer::observed(
                Arc::new(store.clone()),
                Duration::ZERO,
                Arc::clone(&recording) as Arc<dyn Metrics>,
            )),
            [(
                PHONE.to_string(),
                OutboxBinding {
                    window: 1,
                    retain_ms: RETAIN_MS,
                },
            )]
            .into_iter()
            .collect(),
        );
        open(&outboxes);
        let woken = Arc::new(Mutex::new(Vec::new()));
        let wakes = Arc::clone(&woken);
        outboxes.watch(Arc::new(move |client: &str| {
            lock(&wakes).push(client.to_string());
        }));
        outboxes.reserve(PHONE).expect("a place");
        assert_eq!(outboxes.reserve(PHONE), Err(1), "the window is full");

        outboxes.committed(&[None], [(PHONE, [9].as_slice())], 0, true);
        assert_eq!(answered(&outboxes), (None, vec![]));
        assert!(lock(&woken).is_empty(), "nothing arrived");
        assert_eq!(recording.counted(Counter::OutboxExpiries), 1);
        outboxes.reserve(PHONE).expect("the place it gave back");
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
        told(&outboxes, &second, 0);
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
        told(&outboxes, &second, 0);
        told(&outboxes, &first, 0);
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
        told(&outboxes, &second, 0);
        let expiry = outboxes.expire(PHONE, RETAIN_MS + 1, 8).expect("the store");
        assert_eq!(expiry.expired.len(), 2);
        assert!(!expiry.closed, "the third entry is kept");
        assert_eq!(outboxes.next_expiry_ms(), None);

        let fourth = append(&store, 4, 20);
        told(&outboxes, &fourth, 20);
        outboxes.acknowledge(PHONE, FIRST, 4, 0).expect("the store");
        assert_eq!(outboxes.next_expiry_ms(), None);
        assert!(!outboxes.holds(PHONE));
    }

    /// The incarnation `store` confirmed the phone under at `now_ms`, by a join with `nonce` and the
    /// exchange that names its offer.
    fn confirmed(store: &MemoryStore, nonce: &str, now_ms: u64) -> u64 {
        let terms = Terms {
            lease_ms: RETAIN_MS,
            provisional_ms: RETAIN_MS,
            max_members: 1,
            proof_required: false,
        };
        let offered = store
            .offer(PHONE, nonce, terms.provisional_ms, now_ms)
            .expect("a join is answered");
        let admitted = store
            .admit(PHONE, offered.incarnation, 1, terms, now_ms)
            .expect("an exchange is judged");
        assert!(
            matches!(admitted, Admission::Confirmed { .. }),
            "{admitted:?}"
        );
        offered.incarnation
    }

    /// docs/adr/0116, D1: what was sent to one incarnation of an instance is never given to the next,
    /// which may act for another person, in the process that confirmed it and in one that held the
    /// outbox and was told nothing. Red if `Outboxes::open` answers what the process held before the
    /// exchange's incarnation, or `MembershipStore::admit` leaves the outbox standing.
    #[test]
    fn an_outbox_held_of_one_incarnation_is_not_the_next_ones() {
        const SECOND: &str = "b2";
        let store = MemoryStore::new();
        let first = confirmed(&store, "n1", 0);
        let processes = [outboxes(&store), outboxes(&store)];
        append(&store, 1, 0);
        for outboxes in &processes {
            let opened = outboxes
                .open(PHONE, Some(first), FIRST, 0)
                .expect("the outbox opened");
            assert_eq!(opened, FIRST);
            assert_eq!(answered(outboxes), (Some(1), vec![1]));
        }

        let second = confirmed(&store, "n2", 10);
        for outboxes in &processes {
            let opened = outboxes
                .open(PHONE, Some(second), SECOND, 10)
                .expect("the outbox opened");
            assert_eq!(opened, SECOND, "the next incarnation's outbox is another");
            assert_eq!(answered(outboxes), (None, vec![]));
        }

        // What is sent from now on is the next one's, and a late exchange of the last changes
        // nothing of what the process holds for it.
        let sent = append(&store, 2, 20);
        told(&processes[0], &sent, 20);
        processes[0]
            .open(PHONE, Some(first), FIRST, 20)
            .expect("the outbox opened");
        assert_eq!(answered(&processes[0]), (Some(1), vec![2]));
    }

    /// docs/adr/0113, D4: the store ended the outbox of a member it removed in the write that removed
    /// it, and the process lets go of what it held of it, each envelope that was not taken counted. An
    /// exchange of the instance's next incarnation can have opened its outbox before the process reads
    /// what that write answered: that outbox stays. Red if `Outboxes::ended` leaves what the process
    /// held, which its next expiry would be reckoned from, or counts nothing; and if it reads no
    /// incarnation: the next one's exchange is answered from an outbox let go of.
    #[test]
    fn the_end_of_a_membership_lets_go_of_its_outbox_and_of_no_later_one() {
        const SECOND: &str = "b2";
        let store = MemoryStore::new();
        let recording = Arc::new(Recording::default());
        let binding = OutboxBinding {
            window: 8,
            retain_ms: RETAIN_MS,
        };
        let outboxes = Outboxes::new(
            Arc::new(Committer::observed(
                Arc::new(store.clone()),
                Duration::ZERO,
                Arc::clone(&recording) as Arc<dyn Metrics>,
            )),
            [(PHONE.to_string(), binding)].into_iter().collect(),
        );
        let first = confirmed(&store, "n1", 0);
        append(&store, 1, 0);
        outboxes
            .open(PHONE, Some(first), FIRST, 0)
            .expect("the outbox opened");
        assert_eq!(recording.level(Gauge::OutboxDepth), 1);

        let ended = store.end_expired(RETAIN_MS, 8).expect("a sweep");
        assert_eq!(ended.len(), 1);
        outboxes.ended(PHONE, first, ended[0].undelivered.len());
        assert_eq!(outboxes.response(PHONE, ALL), None);
        assert_eq!(recording.level(Gauge::OutboxDepth), 0);
        assert_eq!(recording.counted(Counter::OutboxExpiries), 1);

        let second = confirmed(&store, "n2", RETAIN_MS);
        outboxes
            .open(PHONE, Some(second), SECOND, RETAIN_MS)
            .expect("the outbox opened");
        let sent = append(&store, 2, RETAIN_MS);
        told(&outboxes, &sent, RETAIN_MS);
        outboxes.ended(PHONE, first, 0);
        assert_eq!(answered(&outboxes), (Some(1), vec![2]));
        assert_eq!(recording.counted(Counter::OutboxExpiries), 1);
    }

    /// What a test has happen between the store's answer to an opening and its reader's taking it.
    type Between = Box<dyn FnOnce() + Send>;

    /// A store that answers the opening of an outbox and has `between` happen before the caller is
    /// given the answer, once.
    struct AnswersThen {
        inner: MemoryStore,
        between: Mutex<Option<Between>>,
    }

    impl SessionStore for AnswersThen {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            SessionStore::get(&self.inner, key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.inner.write(key, write)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed_after(&self, after: Option<&str>, limit: usize) -> Result<Vec<String>, Failure> {
            self.inner.indexed_after(after, limit)
        }

        fn acquire(
            &self,
            key: &str,
            owner: &str,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, AcquireError> {
            self.inner.acquire(key, owner, ttl_ms, now_ms)
        }

        fn renew(
            &self,
            key: &str,
            fence: u64,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, LeaseError> {
            self.inner.renew(key, fence, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.inner.release(key, fence)
        }

        fn open_outbox(
            &self,
            client: &str,
            incarnation: &str,
            now_ms: u64,
        ) -> Result<Outbox, Failure> {
            let opened = self.inner.open_outbox(client, incarnation, now_ms);
            let between = lock(&self.between).take();
            if let Some(between) = between {
                between();
            }
            opened
        }

        fn acknowledge(
            &self,
            client: &str,
            incarnation: &str,
            through: u64,
            now_ms: u64,
        ) -> Result<u64, Failure> {
            self.inner.acknowledge(client, incarnation, through, now_ms)
        }

        fn expire(&self, client: &str, before_ms: u64, limit: usize) -> Result<Expiry, Failure> {
            self.inner.expire(client, before_ms, limit)
        }
    }

    /// The outboxes kept in `store`, the first opening of one of which has `between` happen before
    /// what the store answered is held.
    fn read_with(
        store: &MemoryStore,
        between: impl FnOnce(&Outboxes) + Send + 'static,
    ) -> Arc<Outboxes> {
        let answers = Arc::new(AnswersThen {
            inner: store.clone(),
            between: Mutex::new(None),
        });
        let binding = OutboxBinding {
            window: 8,
            retain_ms: RETAIN_MS,
        };
        let outboxes = Arc::new(Outboxes::new(
            Arc::new(Committer::new(
                Arc::clone(&answers) as Arc<dyn SessionStore>,
                Duration::ZERO,
            )),
            [(PHONE.to_string(), binding)].into_iter().collect(),
        ));
        let told = Arc::clone(&outboxes);
        *lock(&answers.between) = Some(Box::new(move || between(&told)));
        outboxes
    }

    /// The table of outboxes is let go of while the store reads one (docs/adr/0248, D1), so an
    /// append and an acknowledgement are told of an outbox whose reading is not over. Red if what
    /// was read is held as it was read: the phone would be handed again what it acknowledged, and
    /// never what was appended.
    #[test]
    fn what_is_told_of_an_outbox_while_it_is_read_is_held_with_it() {
        let store = MemoryStore::new();
        append(&store, 1, 0);
        append(&store, 2, 0);
        let outboxes = read_with(&store, {
            let store = store.clone();
            move |outboxes| {
                let third = append(&store, 3, 0);
                told(outboxes, &third, 0);
                outboxes.acknowledge(PHONE, FIRST, 1, 0).expect("the store");
            }
        });
        open(&outboxes);
        assert_eq!(answered(&outboxes), (Some(2), vec![2, 3]));
        assert!(
            lock(&outboxes.clients)
                .get(PHONE)
                .is_some_and(|slot| slot.reading == 0 && slot.meanwhile.is_empty()),
            "what was told is kept for no read that is over"
        );
    }

    /// An outbox that an expiry closes while it is read is opened again. Red if the one read is
    /// held: the exchange would number in an incarnation the store no longer holds.
    #[test]
    fn an_outbox_that_ends_while_it_is_read_is_opened_again() {
        const SECOND: &str = "b2";
        let store = MemoryStore::new();
        store.open_outbox(PHONE, FIRST, 0).expect("the store");
        let outboxes = read_with(&store, |outboxes| {
            let expiry = outboxes.expire(PHONE, RETAIN_MS + 1, 8).expect("the store");
            assert!(expiry.closed, "nothing touched it for as long as it keeps");
        });
        let opened = outboxes
            .open(PHONE, None, SECOND, RETAIN_MS + 1)
            .expect("the outbox opened");
        assert_eq!(opened, SECOND);
    }
}
