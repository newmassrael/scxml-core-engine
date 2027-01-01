// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine served as a pool of sessions, one per key (docs/adr/0107,
//! decision D3; SCE_MESH.md section 14.4, "Keyed session pool").
//!
//! deploy.yaml's `sessions:` says where the key of an envelope is read: a
//! field of its data, or the name of the client whose link it arrived on; or
//! that none is read, and the pool keeps one session, whose key is the empty
//! key, which every input is for ([`KeyFrom::One`], docs/adr/0114, D4).
//! Every key names a session of the machine of its own: a session tree with
//! its own engine, its own Mesh [`Endpoint`] and its own inbox (docs/adr/0084).
//! [`Pool::receive`] places an envelope in the inbox of the session its key
//! names, and [`Pool::run`] runs that session: it takes what its inbox holds
//! one input at a time, in the order it arrived, and runs each to completion
//! before it takes the next. The requests of one key are therefore serialised
//! by the machine's own run to completion, so a rule one key owns (how many
//! members it admits) is a rule of the document and needs no lock; the
//! sessions of different keys run on as many threads as the host runs them on.
//!
//! A session is in memory while it is used. The first input for a key takes
//! the key's lease in the host's [`SessionStore`], then loads the session's
//! last durable checkpoint ([`checkpoint::load`]) and restores its machine
//! from the checkpoint's saved state and its endpoint from the checkpoint's
//! section ([`Endpoint::restore`]), or, when the store holds none, starts the
//! machine from its initial datamodel. A session is kept as its
//! [`Checkpoint`] (SCE_MESH.md section 10.11): its machine's saved state and
//! its endpoint's (the duplicate window, the replies a duplicate request is
//! answered with, what waits for a link) in one write. After every input that
//! took an envelope in or ran a macrostep the pool takes one in the three
//! steps of section 10.11: the machine's saved state and the endpoint sealed
//! with the next number ([`Endpoint::checkpoint`]), the write
//! ([`SessionStore::write`]) carrying the version it was read at and the
//! lease's fence, so a session another process took over is never written by
//! this one, and
//! the endpoint told the checkpoint is durable ([`Endpoint::durable`]), which
//! releases what the input made: nothing a session sends leaves before the
//! checkpoint that holds it is durable. The write is handed to the pool's
//! committer ([`Committer`], docs/adr/0109, D15), which commits the writes of
//! every session handed to it since its last commit in one transaction of the
//! store and answers each once that transaction is durable: the sessions of
//! different keys, run on different threads, share the cost of a commit, and
//! each still releases nothing before the commit that holds it. A run ends at
//! the first write the store fails, since the next may wait for the store as
//! long again (docs/adr/0248, D2): what it did stays in memory unsaved, and
//! what its inbox still holds stays there, until the session's next run. The
//! host's tick ([`Pool::tick`]) names every session, so it brings that run when
//! nothing does sooner. A session
//! that had no event for `idle_ms` and holds nothing pending is saved as a
//! clean checkpoint, dropped from memory, and its lease released
//! ([`Pool::evict_idle`]), so its
//! restore tells no peer it may have lost an envelope. One whose earliest wait
//! comes due while it is out of memory is loaded again ([`Pool::due`]), and its
//! restore arms what came due.
//!
//! What a client can make the pool hold is bounded (docs/adr/0109, D1;
//! SCE_MESH.md section 14.4). At most `sessions.max_live` sessions are in
//! memory: at the bound the session idle longest that holds nothing pending
//! is saved and dropped to make room, and when none can be, an envelope for a
//! key not in memory is shed. At most `sessions.max_inbox` envelopes wait in
//! one session's inbox, and one past it is shed the same way. A session
//! started for a key the store holds nothing for is provisional until its
//! first run ends: if its machine finished in that run it is never written,
//! so a document that answers and finishes on a key it does not know costs
//! the store nothing.
//!
//! A host whose binding acknowledges what it carries (the HTTPS binding's
//! `200`, SCE_MESH.md section 22) acknowledges nothing a crash would lose: it
//! hands the pool each envelope with [`Pool::receive_with_receipt`] and, once
//! the sessions they name have run, asks for the [`Receipt`]s of all that one
//! exchange carried whether it may acknowledge it ([`Pool::acknowledge`]). The
//! run that takes an envelope in settles it when a durable checkpoint holds what
//! the session made of it, leaves it pending while the checkpoint's write failed
//! (a later checkpoint, which the envelope carried again drives, holds it),
//! and loses it when the session is dropped before one does ([`Fate`]). The
//! receipt is the session's own: a session's checkpoint numbers start again
//! when it ends or is taken over, so a number says nothing across sessions.
//!
//! An exchange not acknowledged is carried again whole, so what the pool
//! answers itself, because no session does, is told only by the exchange that
//! acknowledges the request (docs/adr/0248, D5). A request refused for what
//! passes by itself (another process holds the key, a bound of the pool, a store
//! that is away) is not answered: it is lost, and comes again. One refused for
//! good is answered as its exchange is acknowledged, and not before.
//!
//! A client whose `https` accepting binding declares `receipt: durable` has an
//! outbox in the store (docs/adr/0109, D10; [`crate::outbox`]): what a
//! checkpoint holds for it is appended to the outbox by the write that keeps
//! the checkpoint, so the session holds nothing for it once the write answered
//! and the server answers the client's exchanges from the outbox
//! ([`Pool::outboxes`]). The binding's `mailbox` is a window every session
//! shares: an envelope written while the client's outbox and what the sessions
//! produced for it hold `mailbox` is refused at admit as SCE_MESH.md section
//! 16.7 row 9. An entry older than `retain_ms` expires ([`Pool::expire`]), and
//! the session that sent it is told at its next run, as row 15.
//!
//! A session whose machine says facts into the event journal (docs/adr/0114,
//! D1; [`SessionMachine::take_journal`]) has them appended to its own stream,
//! the machine and the key (D2), by the write of the checkpoint that holds the
//! state that said them, so an entry exists exactly when that state does: a
//! write that fails keeps them for the next, and a session that ends appends
//! them by the write that removes it, one the store never held too. The pool
//! keeps its sessions through a handle of its own machine
//! (`SessionStore::machine`), or of a store that keeps one machine.
//!
//! A pool whose machine follows journals (deploy.yaml's `follows:`, docs/adr/0114,
//! D4) reads them from its store ([`KeptIn::journal`]) when the
//! host calls [`Pool::follow`], and hands each entry to the session its key
//! field names; each session keeps the position it took in of each journal in
//! its checkpoint, so an entry handed again takes effect once (module
//! `follow`). What such a session decides is made on what it read
//! (docs/adr/0116, D5): a fact it says records how far it had read each journal
//! it follows, and a request that carries a position of them, in the field
//! deploy.yaml's `sessions.position_from` names, waits in its session's inbox
//! until the reader's mark has passed the position; a position above the
//! journal's horizon is refused where it is received. An envelope read from a
//! queue of a store binding waits so too, and is refused by the session it was
//! sent to, which tells the session that sent it (module `queue`).
//!
//! A request deploy.yaml's `readable:` lists is answered by the pool with a page
//! of a view its session's machine holds, and nothing of it is taken in: it
//! runs no macrostep and is no reason for a checkpoint (docs/adr/0194, D7;
//! module `pages`).
//!
//! A machine bound to an open machine (docs/adr/0113), whose instances no
//! deployment lists, is pooled with the members its store keeps
//! ([`KeptIn::members`]). Its edge judges each exchange of an instance by
//! the member's incarnation and low-water mark and hands the envelope on with
//! that judgement ([`Pool::receive_member`]); the session that runs it judges
//! it again by its completion records, and the write that keeps its checkpoint
//! names every incarnation the run was made under, so the store keeps nothing
//! of a run once one of them ended. Such a write refused is not a lost lease:
//! the session is let go and restored from what the store keeps, and an
//! envelope found fenced is [`Fate::Fenced`], which the edge answers `412`.
//! What concerns one instance reaches only the sessions whose routers bind it
//! (D6): its readiness, the store's latest answer for its member
//! ([`Pool::stand`]), and the end of its membership ([`Pool::end_members`]),
//! which unbinds it and drops what each session kept of it. A session is
//! loaded holding only the instances whose members the store still holds: one
//! its checkpoint binds whose member ended is unbound there, as the end
//! unbinds it (docs/adr/0113, D4 and D6, amended 2026-12-09).
//!
//! [`Pool::stop`] stops the pool in order: it admits nothing, runs what each
//! inbox holds, and saves every session as a clean checkpoint, so a start
//! after it raises no `restored`.
//!
//! A process that loses a key's lease (another process took it over, or a
//! renewal was refused) stops serving the key: the session is dropped without
//! being saved, and every request for it that waits, or that arrives while
//! another process holds the key, is lost, so that its binding carries it
//! again, or, on a binding that acknowledges nothing, is answered with
//! `RpcStatus::Unavailable`, which tells the client to try again.
//!
//! A store that does not answer is waited for once by whoever asks: a run
//! ends at the first call of it that waited and says so ([`Ran`]), a pass
//! over many sessions ends there, and the next goes on after the session that
//! was tried last. What the store refuses concerns the one session it was
//! asked for, and the next is asked for at once (docs/adr/0248, D2 and D4).
//!
//! The pool decides nothing a document can see that a machine not pooled
//! would not see: what reaches a session goes through its own [`Endpoint`],
//! with the duplicate window, the reply matching and the `_event` fields every
//! machine has, and a reply carries the machine's name as its source and goes
//! back on the link its request came in on.
//!
//! Time is the host's, as for an [`Endpoint`]: the pool reads the wall clock
//! of its [`Environment`], and the host calls [`Pool::due`],
//! [`Pool::renew_leases`], [`Pool::evict_idle`] and [`Pool::tick`] on its own
//! schedule, sleeping until [`Pool::next_wake_ms`] in between. A lease runs out
//! by the wall clock, whatever else the host's thread is held up by, so a host
//! that has more than a few sessions renews them on a thread that does nothing
//! else, and sleeps until [`Pool::next_due_ms`] on the one it wakes them on.
//! A host whose store keeps the tables of sessions by their rows calls
//! [`Pool::let_rows_go`] too, which deletes a piece of the rows no session has
//! any more; a table too large for one write is put in the store by pieces
//! (module `staging`). One whose sessions hold references to blobs calls
//! [`Pool::sweep_blobs`], which deletes a piece of what no grant names any
//! more (module `blobs`).
//!
//! The pool reports what it does through the metrics port its committer
//! reports to (docs/adr/0109, D16; [`Pool::new`]): the sessions it holds
//! in memory, each one it loads, restores and evicts, each envelope it sheds
//! and why, and each lease renewal the store refused. [`Pool::health`] says
//! whether it takes work in, whether a stop is going on, and whether its store
//! answers, for the program's readiness check.
//!
//! What the pool decides of one session's slot under the slot's locks
//! (whether an envelope is admitted or meets a bound, how an inbox counts what
//! it holds and when its session may leave the table, the lease the process
//! holds on the key and when it comes due) is the module `slot`'s, a core
//! proved by Verus (docs/adr/0115, D13). What is left here is who holds which
//! lock and when, judged by the model `SessionPool`
//! (docs/formal/SessionPool.tla).

mod slot;

/// The locks and the flags that decide who holds a session's slot, and when
/// (the model `SessionPool`): the table, the `Arc` it shares each slot by,
/// each slot's inbox, `live` and lease locks, the lock of the journals'
/// reader, which holds the table while it hands an entry, the reader's mark
/// and the envelopes noted as waiting for it (docs/adr/0116, D5), which a
/// session's run reads with its inbox held, and the stop's flags. A slot is
/// told apart from another by its serial, never by its `Arc`, so what the
/// loom models explore of a slot's sharing is the text that ships: who clones
/// it out of the table, and when its last holder lets it go.
///
/// A build gets `std`'s and `core`'s. The loom models (`loom_models` in the
/// tests below) build the crate's tests under `--cfg loom` and get loom's,
/// which is how they explore every interleaving of the text that ships; the
/// library is never built with loom's. The pool's other locks (a session's
/// endpoint, the transport, the replies awaited, the clock, the errors) stay
/// `std`'s: each is held under a slot's `live` lock or for a step that takes
/// none of these, so no schedule loom explores leaves a thread waiting on one.
mod sync {
    #[cfg(all(loom, test))]
    pub(super) use loom::sync::atomic::{AtomicBool, AtomicU64};
    #[cfg(all(loom, test))]
    pub(super) use loom::sync::{Arc, Mutex, MutexGuard};

    #[cfg(not(all(loom, test)))]
    pub(super) use core::sync::atomic::{AtomicBool, AtomicU64};
    #[cfg(not(all(loom, test)))]
    pub(super) use std::sync::{Arc, Mutex, MutexGuard};

    /// Let another thread go on while this one waits for a lock it holds: a
    /// sleep of a millisecond, and under loom a yield, which is how loom lets
    /// the holder run.
    #[cfg(all(loom, test))]
    pub(super) fn pause() {
        loom::thread::yield_now();
    }

    /// Let another thread go on while this one waits for a lock it holds: a
    /// sleep of a millisecond.
    #[cfg(not(all(loom, test)))]
    pub(super) fn pause() {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use sce_forge_runtime::codec::SceCursor;
use sce_rust_metrics::{Counter, Eviction, Gauge, Metrics, PoolShed, RestoredFrom};
use sce_rust_runtime::journal::JournalEntry;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::{
    BlobPlaces, MovedRoom, ReadRefused, Reader, SavedInvokes, SavedState, SavedTable, TablePlaces,
};
use sce_rust_runtime::{BlobInTransit, Follower, ObservedChange, Principal, RevokedPerson};
use sce_rust_session_store::blob::GrantChange;
use sce_rust_session_store::{
    AcquireError, Actor, Address, Append, Appended, Change, Conflict, Due, Ended, Enqueue, Expired,
    Fact, FactData, Failure, FailureKind, Held, HeldLease, Journal, JournalStore, KeptIdentity,
    LeaseError, MembershipStore, Observed, OperationIdentity, PersonKey, Published, Read,
    SessionStore, TableWrite, Tenure, Under, Write, WriteError, Written, LATEST_MOMENT,
};
use sha2::{Digest, Sha256};

use crate::addressed::{self, Addressee};
use crate::checkpoint::{self, Checkpoint, EndpointSection, LoadError, Loaded, Unreleased};
use crate::commit::{Committer, HeldTable, HeldWrite};
use crate::endpoint::{
    Endpoint, EngineCall, Environment, Sending, SharedEndpoint, Transport, TransportFailure,
};
use crate::generated::envelope::Envelope;
use crate::generated::pattern_kind::PatternKind;
use crate::generated::payload_codec::PayloadCodec;
use crate::generated::rpc_status::RpcStatus;
use crate::health::Health;
use crate::inbound::ConfigError;
use crate::key;
use crate::outbox::Outboxes;
use crate::peers::{instance_of, KeyFrom, Machine, PeerLink, Sessions};
use crate::router::{payload_text, response_to, within, RouterError, Standing};
use crate::values::{self, Planned, PublishedValues, RowBlobs, Writing};
use blobs::{BlobSide, Ledger, Moved};
use pages::{Asked, Asking, NotAsked, Passing, Unposted};
use slot::{Door, Full, KeyLease};

mod blobs;
mod follow;
mod pages;
mod queue;
mod reader;
mod staging;
mod stores;

pub use follow::{FOLLOW_PAGE, FOLLOW_WINDOW, JOURNAL_ORIGIN_TYPE};
pub use queue::{QUEUE_PAGE, QUEUE_WINDOW};
pub use stores::{KeptIn, PoolStores, StorePart};

/// The most saved sessions one call of [`Pool::due`] loads, and how many sessions the first read
/// of the store's index of what comes due lists ([`Pool::listed_due`]).
const WAKE_BATCH: usize = 256;

/// How many leases [`Pool::renew_leases`] renews in one transaction at most (docs/adr/0248, D3).
/// While one is made, no checkpoint is, of this process or of another that keeps its sessions in
/// the store.
const RENEWED_TOGETHER: usize = 1_000;

/// How many sessions [`Pool::stop`] saves in one transaction at most, whose leases it gives back in
/// the next (docs/adr/0248, D6). It reads its deadline before each, so this bounds what a stop
/// still does past it, and how many sealed checkpoints it holds in memory at once.
const SAVED_TOGETHER: usize = 250;

/// What a stop tells whoever waits for a session it ends.
const STOPPED: &str = "the pool stopped";

/// One session's machine, as the host built it from its generated machine.
///
/// The host implements it for its machine in a few lines: [`Self::run`] hands
/// the calls to the engine (`crate::endpoint::apply_to`) and ticks it, and
/// [`Self::save`] is the generated `save_at`.
pub trait SessionMachine: Send {
    /// Tell the machine `calls`, in order, and run it until it waits: every
    /// macrostep they cause and every delayed send due at `wall_now_ms`, in
    /// milliseconds since the Unix epoch. Answers whether a macrostep ran.
    fn run(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool;

    /// The machine's whole state at a macrostep boundary, its tree of sessions
    /// included, at `wall_now_ms`: what the session's [`Checkpoint`] holds of
    /// the machine. Refused, with the reason, for a machine that cannot be
    /// saved now.
    fn save(&self, wall_now_ms: u64) -> Result<SavedState, String>;

    /// [`Self::save`] of a machine whose tables the store keeps by their rows (docs/adr/0249): its
    /// state without them, and what moved of each since the last [`Self::settle_tables`], every
    /// table named, as far as `room` goes for all of them; one that moved more is given whole. The
    /// generated machine's `PersistentPolicy::save_rows_at`. A machine kept whole has none.
    fn save_rows(
        &self,
        wall_now_ms: u64,
        room: MovedRoom,
    ) -> Result<(SavedState, Vec<SavedTable>), String> {
        let _ = room;
        self.save(wall_now_ms).map(|state| (state, Vec::new()))
    }

    /// The store keeps what [`Self::save_rows`] last answered: what moves from now on is what the
    /// next one names (docs/adr/0249, D3). Told between two runs, and only once the write that
    /// carried it was answered as made.
    fn settle_tables(&mut self) {}

    /// Whether the machine reached a top-level final state: its session is
    /// over, and the next input for its key starts a new one.
    fn finished(&self) -> bool;

    /// The entries of the event journal its runs made since the last take, in
    /// the order made, leaving none (docs/adr/0114, D1): the generated
    /// machine's `EngineState::take_journal`. The pool appends them by the
    /// write of the checkpoint that holds the state that made them, so an entry
    /// exists exactly when that state does. A machine that says no fact makes
    /// none.
    fn take_journal(&mut self) -> Vec<JournalEntry> {
        Vec::new()
    }

    /// The changes of other systems the pulls of its runs took in and the observations its runs
    /// said since the last take, in the order taken and said, each with its observed stream (the
    /// one its call names, or the one the pool names the machine, [`Sessions::observes`]), leaving
    /// none (docs/adr/0243, D2; docs/adr/0238, step 8): the generated machine's
    /// `EngineState::take_observed`. The pool appends them by the write of the checkpoint that
    /// holds the state that took them in or said them, with the cursors ([`Self::cursors`]) in the
    /// same write. A machine that pulls nothing and says no observation answers none.
    fn take_observed(&mut self) -> Vec<ObservedChange> {
        Vec::new()
    }

    /// The cursor of each observed stream its calls pull, by the stream's name (docs/adr/0243,
    /// D2): what the checkpoint keeps beside the state. Empty for a machine that pulls nothing.
    fn cursors(&self) -> BTreeMap<String, Vec<u8>> {
        BTreeMap::new()
    }

    /// Hold `cursors`, the cursors the checkpoint it was restored from keeps (docs/adr/0243,
    /// D2), as its own: what its next call of each stream reads.
    fn restore_cursors(&mut self, cursors: BTreeMap<String, Vec<u8>>) {
        let _ = cursors;
    }

    /// Whether its configuration takes an entry of `journal`, a journal its machine follows
    /// (docs/adr/0243, D5): the generated machine's `EngineState::takes`. While it does not, the
    /// pool hands it no entry of the journal, which waits in its inbox unread, with every later
    /// one of its key, so its position does not pass them; at the first macrostep after which it
    /// takes the journal again, the pool hands them, in order. A machine whose document names no
    /// state that takes the journal takes its entries in every configuration.
    fn takes(&self, journal: &str) -> bool {
        let _ = journal;
        true
    }

    /// Whether a call of a seam that waits, which a session of its tree started, is running
    /// (docs/adr/0243, D1): the generated machine's `EngineState::runs_seam_calls`. What the call
    /// answers reaches this machine alone, so the pool keeps the session in memory while one runs:
    /// let go, it would leave the answer to a machine that is gone, and the call to be made again by
    /// the restore its checkpoint is due for at once ([`Checkpoint::earliest_due`]), again and
    /// again. A machine that makes no such call has none running.
    fn runs_seam_calls(&self) -> bool {
        false
    }

    /// The journals for whose entries its calls are made (`sce:for`, docs/adr/0243, D6): the
    /// generated policy's `CARRIES`. The pool names the store and the machine to such a machine
    /// ([`Self::follow`]), and lets go of what a call kept for an entry by the write that leaves the
    /// entry. A machine whose document makes no such call carries none.
    fn carries(&self) -> &'static [&'static str] {
        &[]
    }

    /// Name the calls it makes for the entries it carries out by `follower` (docs/adr/0243, D6),
    /// whose positions are the ones the checkpoint it was restored from keeps: the generated
    /// machine's `EngineState::follow`. Called before its first run, of a machine that carries
    /// some journal ([`Self::carries`]).
    fn follow(&mut self, follower: Follower) {
        let _ = follower;
    }

    /// It takes the entry at `position` of `journal` in its next run (docs/adr/0243, D6): the
    /// generated machine's `Engine::took_entry`, called before the run that raises the entry's
    /// event and after every run before it, so that a call the entry's macrostep starts is made for
    /// that entry, and `_x.position` reads its position from that macrostep on (docs/adr/0116,
    /// "Amendment of 2026-12-25").
    fn took_entry(&mut self, journal: &str, position: u64) {
        let _ = (journal, position);
    }

    /// Hold `position`, the greatest position of the entries the checkpoint it was restored from
    /// says its session took in, as what `_x.position` reads (docs/adr/0116, "Amendment of
    /// 2026-12-25"): the generated machine's `Engine::restore_position`. Called before its first
    /// run, of a session that took in any.
    fn restore_position(&mut self, position: u64) {
        let _ = position;
    }

    /// Hold for `reader`, which asks by the request `event` at `wall_now_ms`, the viewer it is of a
    /// view with one (docs/adr/0194, D7): the generated policy's `hold_reader`, called before
    /// [`Self::answer_read`] of the same request. Refused where nobody the pool was told of asks, and
    /// where the view keeps its most viewers and this is none of them. No input of the machine reads
    /// what is held, and no checkpoint holds it. A machine whose views have no viewer holds none.
    fn hold_reader(
        &mut self,
        event: &str,
        reader: &Reader<'_>,
        wall_now_ms: u64,
    ) -> Result<(), ReadRefused> {
        let _ = (event, reader, wall_now_ms);
        Ok(())
    }

    /// Let go of each viewer held for reads that has not read for the `read_hold_ms` the deployment
    /// writes, at `wall_now_ms`, and answer the moment the next one is let go of
    /// ([`Self::hold_reader`]): the generated policy's `let_readers_go`. `None` where none is held.
    fn let_readers_go(&mut self, wall_now_ms: u64) -> Option<u64> {
        let _ = wall_now_ms;
        None
    }

    /// The page of a view the machine holds that `reader` asks for by the request `event` with
    /// `data`, as the JSON of the reply (docs/adr/0194, D7): the generated policy's `answer_read`.
    /// Asked between two runs, of a request deploy.yaml's `readable:` lists
    /// ([`Sessions::readable`]), and changes nothing. `Some(Err(_))` where `data` is no value of the
    /// request's schema, or `reader` is a viewer not held; `None` for a machine that answers no such
    /// request.
    fn answer_read(
        &self,
        event: &str,
        reader: &Reader<'_>,
        data: &str,
    ) -> Option<Result<String, ReadRefused>> {
        let _ = (event, reader, data);
        None
    }
}

/// The endpoint a session's machine is registered with
/// (`crate::endpoint::register`): its own, on the pool's transport.
pub type SessionEndpoint<T, E> = SharedEndpoint<SessionTransport<T>, E>;

/// How the host builds the machine of a session.
///
/// Both calls name the session by the tenure the pool holds it in ([`Tenure::key`]), one for each
/// time the session is loaded. A host that keeps requests for the session's operations (an
/// outbound exchange's, docs/adr/0150, D6) keeps them in it, and tells it of each start: the pool
/// then deletes a request with the checkpoint that holds the end of its operation
/// ([`Tenure::over`]). One that hands it on to nothing has its requests kept until the session is
/// removed, or leaves the entry of the journal they were kept for.
pub trait SessionFactory<T, E>: Send + Sync {
    /// The machine of one session.
    type Machine: SessionMachine;

    /// Where a saved state of such a machine, and an event it takes or says, holds a reference to
    /// a blob (docs/adr/0153, D4): the generated policy's `BLOBS`. A pool whose sessions may hold
    /// one needs a store that keeps blobs ([`StorePart::Blobs`]). None for a machine that holds
    /// none.
    fn blobs(&self) -> &'static BlobPlaces {
        const { &BlobPlaces::NONE }
    }

    /// A machine for `tenure`'s session started from the document's initial datamodel at
    /// `wall_now_ms`, its Mesh sends and requests registered with `endpoint`.
    fn start(
        &self,
        tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<Self::Machine, String>;

    /// A machine for `tenure`'s session standing where `state`, the saved state of the
    /// session's last durable [`Checkpoint`], left one, restored at
    /// `wall_now_ms` (so a send that came due while it was out of memory comes
    /// due now), its Mesh sends and requests registered with `endpoint`. The
    /// pool restores the endpoint from the same checkpoint once this answers.
    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<Self::Machine, String>;

    /// [`Self::restore`] from a state whose tables the store keeps by their rows, which stand at
    /// `places` there (docs/adr/0249, D4): `state` holds the tables put together, and a machine
    /// that keeps them so settles each at its places, so that its next save names what moved
    /// alone. A machine kept whole has no use for them.
    fn restore_rows(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        places: &TablePlaces,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<Self::Machine, String> {
        let _ = places;
        self.restore(tenure, state, endpoint, wall_now_ms)
    }
}

/// How a pool holds its keys' leases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolConfig {
    /// This process's name as the holder of a lease: one that no other
    /// process serving the same store uses.
    pub owner: String,
    /// How long a lease lasts unless it is renewed, in milliseconds.
    pub lease_ttl_ms: u64,
    /// How long after its last grant or renewal a lease is renewed: above
    /// zero and below [`Self::lease_ttl_ms`], so that a lease is renewed
    /// before it runs out.
    pub renew_every_ms: u64,
}

/// Why a pool could not be built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PoolConfigError {
    /// The machine's deployment declares no `sessions:`.
    NotPooled { machine: String },
    /// The store keeps the sessions of another machine
    /// (`SessionStore::machine`, docs/adr/0114, D2): a session of this pool is
    /// this machine and its key.
    StoreOfAnotherMachine { machine: String, store: String },
    /// The renewal period is zero, or not below the lease's length.
    Renewal {
        renew_every_ms: u64,
        lease_ttl_ms: u64,
    },
    /// A session's router could not be built from the machine.
    Router(ConfigError),
    /// The machine needs its store to keep `parts` beside its sessions, all it needs and was not
    /// given ([`StorePart::needed_by`]).
    Missing {
        machine: String,
        parts: Vec<StorePart>,
    },
    /// The store the pool was given is not the one the pools of the process bound over the store
    /// joined, or did not answer its identity (docs/adr/0182, D1), for `reason`.
    StoreNotJoined { machine: String, reason: String },
}

/// What went wrong that only the host can act on. None of it reaches a
/// document; a request it concerns is answered with a failure status.
#[derive(Debug)]
pub enum PoolError {
    /// Bytes from `peer` that are not an envelope, so no key can be read
    /// from them.
    Malformed { peer: String },
    /// A reply from `peer` to no request a session of the pool waits on: a
    /// late one, whose request was answered, cancelled or expired.
    UnroutedReply { peer: String },
    /// An envelope from `peer` that is not a request and names no session.
    Unkeyed {
        peer: String,
        event: String,
        reason: String,
    },
    /// An envelope for `key` that is not a request, dropped because this
    /// process does not serve the key now: its session could not be loaded, or
    /// the pool had no room for it and the store was away when it was to save
    /// another to make some (docs/adr/0248, D4). A request the host reads the
    /// receipt of is told here too when what refused it passes, as it is not
    /// answered then and comes again (D5).
    Dropped {
        key: String,
        event: String,
        reason: String,
    },
    /// An envelope for `key` shed at a bound of what the pool holds in memory
    /// (`sessions.max_live` or `sessions.max_inbox`, docs/adr/0109, D1): no
    /// session took it in. A request the host does not acknowledge by
    /// receipt is answered `Unavailable` instead of told here.
    Shed {
        key: String,
        event: String,
        reason: String,
    },
    /// Another process holds the lease on `key`.
    LeaseHeld { key: String, held: Held },
    /// This process lost the lease on `key`, and stopped serving it.
    LeaseLost { key: String, reason: String },
    /// The store failed; `key` is the session it concerned, if one.
    Store {
        key: Option<String>,
        failure: Failure,
    },
    /// The host could not build the machine of `key`.
    NotBuilt { key: String, reason: String },
    /// The machine of `key` could not be saved; it stays in memory and is
    /// saved at its next chance.
    NotSaved { key: String, reason: String },
    /// A failure reply to `peer` could not be sent.
    NotAnswered { peer: String, reason: String },
    /// What the endpoint of the session `key` reported to its host.
    Endpoint { key: String, error: RouterError },
    /// The entry at `position` of the journal `journal`, which the machine follows
    /// (docs/adr/0114, D4), can be handed to no session, for `reason`: its schema is no kind of
    /// entry the build described, its data no value of its record, or its key unreadable. The
    /// reader passes it.
    Unfollowed {
        journal: String,
        position: u64,
        reason: String,
    },
    /// A checkpoint of the session `key` was not kept: the run it holds was made under the
    /// incarnation `incarnation` of a member that stands under `current` now, or under none
    /// (docs/adr/0113, D5). The session is restored from what the store keeps; what it took in
    /// since its last durable checkpoint is lost, and its senders carry it again.
    Fenced {
        key: String,
        incarnation: u64,
        current: Option<u64>,
    },
    /// A write of the session `key` was not made: it gives a grant of a blob the store collected
    /// since the run took its reference in (docs/adr/0153, D4). The session is restored from what
    /// the store keeps, as one whose write was fenced is, and a reference to that blob names nothing
    /// in the run that is made again.
    BlobCollected { key: String },
    /// An envelope for `key` that is not a request, dropped for the position of the journals the
    /// machine follows it carries in the field `sessions.position_from` names (docs/adr/0116,
    /// D5), for `reason`: it is no position, it is above the journal's horizon, which no answer
    /// told. A request is answered with a failure status instead.
    Unpositioned {
        key: String,
        event: String,
        reason: String,
    },
    /// The envelope numbered `number` in `client`'s outbox, appended at `at_ms`, was let go by the
    /// store without `client` acknowledging it: it was kept longer than the binding's `retain_ms`
    /// (docs/adr/0109, D10), or `client` is an instance whose incarnation ended (docs/adr/0116,
    /// D1). Under the number `0`, which no outbox gives, it was never in one: it was written for an
    /// incarnation that had ended when the store was given it, at `at_ms`. `sender`, the session that
    /// sent it, is told at its next run, as SCE_MESH.md section 16.7 row 15; `None` for an answer the
    /// pool made in a session's place.
    OutboxExpired {
        client: String,
        number: u64,
        at_ms: u64,
        sender: Option<String>,
    },
}

/// What [`Pool::stop`] did with each session it held in memory.
#[derive(Debug, Default)]
pub struct StopReport {
    /// The sessions saved as a clean checkpoint and dropped, their leases released, or left to run
    /// out when the store was away for that: their restore raises no `restored` (SCE_MESH.md
    /// section 16.7 row 17).
    pub saved: Vec<String>,
    /// The sessions not saved by the stop, each with the reason: each restores from its last
    /// durable checkpoint, which is not clean, and raises `restored` as after a crash. Those the
    /// stop did not come to by its deadline, or before the store was away, share one reason.
    pub not_saved: Vec<(String, String)>,
}

/// The transport of a session's endpoint: the pool's own, through which every
/// session sends, which notes the request each session sends so that its
/// reply reaches the session that waits for it.
pub struct SessionTransport<T> {
    key: String,
    inner: Arc<Mutex<T>>,
    replies: Replies,
    /// The outboxes of the clients whose binding is durable (docs/adr/0109, D10).
    outboxes: Option<Arc<Outboxes>>,
}

impl<T: Transport> Transport for SessionTransport<T> {
    fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
        self.transmit_attempt(peer, Sending::new(bytes))
    }

    /// The pool's own transport's transmission, what the endpoint knows of the envelope handed on,
    /// after the request it carries is noted and unless a durable outbox keeps it.
    fn transmit_attempt(
        &mut self,
        peer: &str,
        sending: Sending<'_>,
    ) -> Result<(), TransportFailure> {
        if let Some(wire_id) = request_id(sending.bytes) {
            lock(&self.replies).insert(wire_id, self.key.clone());
        }
        // A client with a durable outbox has every envelope a checkpoint released in its outbox
        // already, appended by the write that made that checkpoint durable. What else the
        // endpoint sends it (a reply a duplicate request is answered with) is a copy of one its
        // outbox holds until it acknowledges it, or one it took in before it did.
        if self
            .outboxes
            .as_ref()
            .is_some_and(|outboxes| outboxes.keeps(peer))
        {
            return Ok(());
        }
        lock(&self.inner).transmit_attempt(peer, sending)
    }

    /// The pool's own transport's way to one member (docs/adr/0085, section 3.4). A pooled machine
    /// binds no causal group (the deploy refuses one, since a pool would be as many replicas as it
    /// holds sessions), so no session answers a vector; what one would hand here is original
    /// changes, no request a reply must find its session by, and nothing a durable outbox keeps.
    fn transmit_to(
        &mut self,
        peer: &str,
        member: &str,
        bytes: &[u8],
    ) -> Result<(), TransportFailure> {
        lock(&self.inner).transmit_to(peer, member, bytes)
    }
}

/// What became of an envelope handed to the pool, as a host that acknowledges
/// what its binding carried reads it: SCE_MESH.md section 10.11 acknowledges
/// nothing before a checkpoint that holds it is durable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// Not settled: its session has not taken it in yet, or took it in and
    /// holds it in memory, the checkpoint that holds it not written.
    Pending,
    /// Settled, and the host may acknowledge it: a durable checkpoint holds
    /// what its session made of it, or the pool answered or dropped it for
    /// good without a session (a request answered with a failure status, bytes
    /// that are not an envelope, a reply to no request, an envelope no key can
    /// be read from), which receiving it again would not change.
    Settled,
    /// Answered by the pool itself, a request whose answer waits here until
    /// what carried it is acknowledged ([`Pool::acknowledge`]): refused for
    /// good (its key cannot be read, it carries a position no answer told, or
    /// its session cannot be built), or answered with a page of a view
    /// (docs/adr/0194, D7). Acknowledged, it is [`Fate::Settled`]; not, it is
    /// [`Fate::Lost`], and the answer is not sent.
    Answered,
    /// Lost: the session that took it in was dropped before a checkpoint
    /// holding it was durable (its lease was lost, or its end was not
    /// written), or it was dropped unanswered for what passes by itself: this
    /// process does not serve its key now, a bound of the pool, or a store that
    /// was away. The host does not acknowledge it, and its sender carries it
    /// again.
    Lost,
    /// Fenced: it was taken in by its edge under an incarnation of its instance's membership that
    /// the store no longer holds, the member standing under `current` (docs/adr/0113, D4 and D5),
    /// and nothing of it was taken in. The host answers its exchange `412`, and the instance
    /// learns that what it waited on has an unknown outcome.
    Fenced { current: u64 },
}

/// Whether a host may acknowledge what carried several envelopes, an exchange
/// of the `https` binding, by what became of all of them
/// ([`Pool::acknowledge`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acknowledgement {
    /// Each is settled, and those the pool answers itself are answered: it is
    /// acknowledged, and its sender carries none of them again.
    Given,
    /// One is not: it is not acknowledged, its sender carries all of them again,
    /// and the pool sent none of its own answers.
    Withheld,
    /// One was made under an incarnation of its instance's membership that ended, the member
    /// standing under `current` ([`Fate::Fenced`]): what carried it is answered `412`.
    Fenced { current: u64 },
}

/// The receipt of one envelope handed to the pool
/// ([`Pool::receive_with_receipt`]): what became of it, settled by the run of
/// the session it names. Its clones read the same fate.
#[derive(Debug, Clone)]
pub struct Receipt {
    held: Arc<Mutex<Settling>>,
}

/// What a [`Receipt`] holds of its envelope, behind its pointer: an envelope that waits in an inbox
/// is no larger for it.
#[derive(Debug)]
struct Settling {
    fate: Fate,
    /// What [`Receipt::store_away`] answers.
    store_away: bool,
    /// Whether it is [`Fate::Lost`] as one no session took in, and the store was not away for it
    /// ([`Receipt::turned_away`]).
    turned_away: bool,
    /// Whether the host reads the receipt, by which what the pool does not take in is carried again
    /// or answered with its exchange, where it is answered at once otherwise.
    acknowledged: bool,
    /// The pool's answer to a request that is [`Fate::Answered`].
    answer: Option<Answer>,
}

/// An answer the pool makes in a session's place: an envelope for `peer`.
#[derive(Debug)]
struct Answer {
    peer: String,
    /// The incarnation the request it answers was made under, when `peer` is an instance whose
    /// edge judged it: the one it is written for (docs/adr/0116, D1).
    under: Option<u64>,
    bytes: Vec<u8>,
}

impl Receipt {
    fn new(fate: Fate) -> Self {
        Self::of(fate, false)
    }

    /// The receipt of an envelope just handed in, which the host reads where it is
    /// `acknowledged`.
    fn pending(acknowledged: bool) -> Self {
        Self::of(Fate::Pending, acknowledged)
    }

    fn of(fate: Fate, acknowledged: bool) -> Self {
        Self {
            held: Arc::new(Mutex::new(Settling {
                fate,
                store_away: false,
                turned_away: false,
                acknowledged,
                answer: None,
            })),
        }
    }

    /// Whether the host reads the receipt.
    fn acknowledged(&self) -> bool {
        lock(&self.held).acknowledged
    }

    /// The store was away when it was asked for the envelope
    /// ([`Self::store_away`]).
    fn found_store_away(&self) {
        lock(&self.held).store_away = true;
    }

    /// The receipt of an envelope the host did not hand the pool, so that what
    /// carried it is not acknowledged: one left after the store was away for
    /// another of the same exchange ([`Self::store_away`]).
    pub fn untaken() -> Self {
        Self::new(Fate::Lost)
    }

    /// Whether the envelope was not taken in because the store was away when
    /// the pool asked it: for room in memory, whether the position the
    /// envelope carries can come, or, once its session was to run, for that
    /// session. A host that hands on more of one exchange would wait for the
    /// store as long again for each, as it would after a run that ended
    /// [`Ran::StoreAway`] (docs/adr/0248, D4), so it hands on no more and
    /// counts what is left as [`Self::untaken`]. One that was taken in names a
    /// session, and its run says it.
    pub fn store_away(&self) -> bool {
        lock(&self.held).store_away
    }

    /// What became of the envelope so far. Once it is no longer
    /// [`Fate::Pending`] it does not change.
    pub fn fate(&self) -> Fate {
        lock(&self.held).fate
    }

    /// Settle a pending envelope as `fate`; a settled or lost one stays as it
    /// is.
    fn settle(&self, fate: Fate) {
        let mut held = lock(&self.held);
        if held.fate == Fate::Pending {
            held.fate = fate;
        }
    }

    /// Lose a pending envelope that no session took in, so that its sender carries it again. Where
    /// the store was not away for it, what else its exchange carried need not wait for it
    /// ([`Pool::acknowledge_in_part`]).
    fn turn_away(&self) {
        let mut held = lock(&self.held);
        if held.fate == Fate::Pending {
            held.fate = Fate::Lost;
            held.turned_away = !held.store_away;
        }
    }

    /// Whether no session took the envelope in, and not because the store was away: another process
    /// holds its key, a bound of the pool turned it away, or its session could not be built.
    fn turned_away(&self) -> bool {
        lock(&self.held).turned_away
    }

    /// End a pending request with `answer`, kept for what carried it to be
    /// acknowledged.
    fn answer_with(&self, answer: Answer) {
        let mut held = lock(&self.held);
        if held.fate == Fate::Pending {
            held.fate = Fate::Answered;
            held.answer = Some(answer);
        }
    }

    /// The answer the pool owes a request it answered, for the caller to send or
    /// to drop, and to [`Self::conclude`] it.
    fn take_answer(&self) -> Option<Answer> {
        lock(&self.held).answer.take()
    }

    /// End a request the pool answered as `fate`, its answer sent or dropped.
    fn conclude(&self, fate: Fate) {
        let mut held = lock(&self.held);
        if held.fate == Fate::Answered {
            held.fate = fate;
        }
    }
}

/// What a run of a session found the store to be ([`Pool::run`]), for a host that
/// runs one session after another for somebody who waits (docs/adr/0248, D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ran {
    /// The run ended as its session does, or because the store refused this
    /// session something: what the next one asks is its own matter.
    Done,
    /// The store was away for a call of it, and the run ended there. The next
    /// session's would wait as long, so a host hands what is left to threads
    /// nobody waits for.
    StoreAway,
}

impl Ran {
    /// What a run that ended at a failure of this kind found.
    fn failed(kind: FailureKind) -> Self {
        match kind {
            FailureKind::Away => Ran::StoreAway,
            FailureKind::Refused => Ran::Done,
        }
    }
}

/// The session each request a session sent waits in, by the request's wire
/// `invoke_id`.
type Replies = Arc<Mutex<BTreeMap<[u8; 16], String>>>;

/// A session's slot as the table and each call that acts on it share it.
type SharedSlot<M, T, E> = sync::Arc<Slot<M, T, E>>;

/// A slot and the fence its lease is held by, as leases are renewed together.
type HeldSlot<'a, M, T, E> = (u64, &'a Slot<M, T, E>);

/// Every session the pool holds, in memory or about to be, by key.
type Table<M, T, E> = BTreeMap<String, SharedSlot<M, T, E>>;

/// One input of a session's inbox, applied by the session's owner-thread
/// operation of the same name.
enum Input {
    Envelope {
        peer: String,
        bytes: Vec<u8>,
        receipt: Receipt,
        /// For an instance of an open machine whose edge judged it, the incarnation it took the
        /// envelope in under and the store's answer for its member then (docs/adr/0113, D4 and
        /// D5); boxed, as the person beside it is, so that whom the member's incarnation acts for
        /// (`Standing::behind`) makes no other input larger.
        judged: Option<Box<(u64, Standing)>>,
        /// For an instance whose incarnation acts for a person, the person, as the edge read the
        /// delegation its store holds (docs/adr/0116, D1 and D3); boxed, as an event's person is,
        /// so that an envelope said for nobody costs its inbox one pointer.
        acting: Option<Box<Principal>>,
        /// The position of the journals the machine follows that the envelope waits for the
        /// pool's reader to pass before its session takes it (docs/adr/0116, D5); `None` for one
        /// that carries none, or one the reader had passed when it was received.
        after: Option<u64>,
    },
    /// The store's latest answer for the member whose instance is the peer named
    /// (docs/adr/0113, D5).
    Stand(String, Standing),
    /// The membership of the instance named ended under the incarnation given (docs/adr/0113, D4):
    /// its binding and what the router keeps of it are let go, unless it stands under a later one
    /// by then ([`Endpoint::end_member`]).
    EndMember(String, u64),
    Ready(String),
    NotReady(String),
    /// Let time pass for the session's endpoint, which reads the clock as it is run: an inbox holds
    /// one at most ([`Inbox::tell`]).
    Tick,
    /// Load the session: one of its waits came due while it was out of memory.
    Wake,
    /// An expiry noted an envelope the session sent that its client never acknowledged
    /// (docs/adr/0109, D10): read the session's notes and tell its machine.
    Notes,
    /// An entry of a journal the machine follows (docs/adr/0114, D4; module `follow`); boxed, so
    /// that an inbox's inputs stay the size of an envelope.
    Followed(Box<follow::Followed>),
    /// An envelope a session of a peer bound over the store sent this session, read from the
    /// queue of the two (docs/adr/0182, D3; module `queue`); boxed as an entry is.
    Queued(Box<queue::Queued>),
    /// A request the pool answers with a page of a view (docs/adr/0194, D7; module `pages`); boxed
    /// as an entry is.
    Page(Box<Asked>),
}

impl Input {
    /// Whether the input counts toward the inbox's bound as an envelope does: an envelope, or an
    /// entry of a followed journal, which waits as an envelope does so that a follower that cannot
    /// keep up stops the reader at the bound (docs/adr/0114, D4), unless it was told past the
    /// bound to a session whose envelopes wait for the reader (docs/adr/0116, D5;
    /// `Followed::counted`). An envelope of a queue waits as an entry does (docs/adr/0182, D3), and
    /// a request for a page of a view as the envelope it is (docs/adr/0194, A7).
    /// What the inbox's [`Door`] counts as `bounded` is decided here.
    fn waits_as_an_envelope(&self) -> bool {
        match self {
            Input::Envelope { .. } | Input::Page(_) => true,
            Input::Followed(entry) => entry.counted,
            Input::Queued(queued) => queued.counted,
            _ => false,
        }
    }

    /// Make the input one the inbox's bound does not count: a row a reader hands past the bound
    /// to a session whose envelopes wait for the reader of the journals (docs/adr/0116, D5).
    fn uncount(&mut self) {
        match self {
            Input::Followed(entry) => entry.counted = false,
            Input::Queued(queued) => queued.counted = false,
            _ => {}
        }
    }

    /// The receipt of the input when it is a row of a stream a reader reads, of which its session
    /// keeps one position (module `reader`): a session that takes one in takes none before it
    /// afterwards. `None` for every other input.
    fn row(&self) -> Option<&Receipt> {
        match self {
            Input::Followed(entry) => Some(&entry.receipt),
            Input::Queued(queued) => Some(&queued.receipt),
            Input::Envelope { .. }
            | Input::Page(_)
            | Input::Stand(..)
            | Input::EndMember(..)
            | Input::Ready(_)
            | Input::NotReady(_)
            | Input::Tick
            | Input::Wake
            | Input::Notes => None,
        }
    }

    /// The position of the journals the machine follows that the input, an envelope received or
    /// read from a queue, waits for the pool's reader to pass (docs/adr/0116, D5 and its
    /// "Amendment of 2026-12-25"); `None` for one that waits for none.
    fn awaited(&self) -> Option<u64> {
        match self {
            Input::Envelope { after, .. } => *after,
            Input::Queued(queued) => queued.judged.after,
            Input::Page(asked) => asked.after,
            _ => None,
        }
    }

    /// Whether a session is begun for the input where the store holds none of its key: an envelope,
    /// a row of a stream a reader reads, and the wake, which the pool puts in an inbox it made for a
    /// session that is due. A request for a page begins none, since a page of a state nobody made
    /// says no more than that there is none (docs/adr/0194, "Decided while building", item 46); and
    /// what the pool tells a session is of one that is.
    fn begins_a_session(&self) -> bool {
        match self {
            Input::Envelope { .. } | Input::Followed(_) | Input::Queued(_) | Input::Wake => true,
            Input::Page(_)
            | Input::Stand(..)
            | Input::EndMember(..)
            | Input::Ready(_)
            | Input::NotReady(_)
            | Input::Tick
            | Input::Notes => false,
        }
    }

    /// Whether the input is an envelope that waits for the pool's reader to pass a position above
    /// `mark` (docs/adr/0116, D5).
    fn waits_on_reader(&self, mark: u64) -> bool {
        self.awaited().is_some_and(|after| after > mark)
    }
}

/// A session's inbox: what it holds, in the order it took it, and its
/// [`Door`], which decides what it takes and counts it, the two moved
/// together here alone. Closed once the session left the table: nothing is
/// posted to it after that, since posts and removals both hold the table.
struct Inbox {
    queue: VecDeque<Input>,
    door: Door,
    /// The entries of followed journals the session's last run left in it, its configuration
    /// taking none of their journals (docs/adr/0243, D5): what [`Gauge::HeldEntries`] holds of it.
    held: usize,
    /// Whether an [`Input::Tick`] waits in it.
    ticked: bool,
    /// What names what it holds of the streams a reader reads, apart from what any other inbox of
    /// the pool holds and from what this one held before its rows were taken back
    /// ([`Inbox::rows_back`]): a row behind one that is out goes into the inbox that one went to
    /// only while it is still named as it was then (module `reader`). Drawn from
    /// [`Pool::serials`]; read and moved with the pool's table held.
    serial: u64,
}

impl Inbox {
    fn new(serial: u64) -> Self {
        Self {
            queue: VecDeque::new(),
            door: Door::open(),
            held: 0,
            ticked: false,
            serial,
        }
    }

    /// Take back every row of a stream a reader reads that waits in it, for the reader to hand
    /// again, and name what it takes of them from here on by `serial`. Its other inputs keep
    /// their order.
    fn rows_back(&mut self, serial: u64) -> Vec<Input> {
        self.serial = serial;
        let (rows, kept): (Vec<Input>, Vec<Input>) = core::mem::take(&mut self.queue)
            .into_iter()
            .partition(|input| input.row().is_some());
        self.queue = kept.into();
        for row in &rows {
            self.door.took(row.waits_as_an_envelope());
        }
        rows
    }

    /// Count again the entries of followed journals it holds, once a run of its session took
    /// what it could, so that each is one its configuration does not take; answer by how much
    /// the count moved, for [`Gauge::HeldEntries`].
    fn count_held(&mut self) -> i64 {
        let held = self
            .queue
            .iter()
            .filter(|input| matches!(input, Input::Followed(_)))
            .count();
        let moved =
            i64::try_from(held).unwrap_or(i64::MAX) - i64::try_from(self.held).unwrap_or(i64::MAX);
        self.held = held;
        moved
    }

    /// The entries it was last counted holding ([`Self::count_held`]), given up as the inbox is
    /// closed and what it holds handed back.
    fn forget_held(&mut self) -> usize {
        core::mem::take(&mut self.held)
    }

    /// Put `input`, the envelope or followed journal entry [`slot::admission`]
    /// admitted, `door` being the inbox's door after it.
    fn admitted(&mut self, door: Door, input: Input) {
        self.door = door;
        self.queue.push_back(input);
    }

    /// Put `input`, an input the inbox's bound does not count ([`Door::tell`]), in
    /// the inbox: one the pool makes itself, or an entry of a followed journal
    /// handed past the bound (docs/adr/0116, D5). A tick beside one that waits
    /// is not put: the clock is read when the first is run, and no bound counts
    /// them, so a session whose runs end at a store that fails (docs/adr/0248,
    /// D2) would be left more of them than it takes.
    fn tell(&mut self, input: Input) {
        if matches!(input, Input::Tick) && core::mem::replace(&mut self.ticked, true) {
            return;
        }
        self.door.tell();
        self.queue.push_back(input);
    }

    /// Take the oldest input the session's owner may apply while the pool's reader has passed
    /// `mark` (docs/adr/0116, D5) and the session's configuration takes the journals `takes`
    /// says it takes (docs/adr/0243, D5). What waits and what is taken past it is [`Passing`]'s: an
    /// entry of a journal taken is taken past every envelope that waits, so that the session takes
    /// in what the reader must hand it for the mark to rise.
    fn take(&mut self, mark: u64, takes: impl Fn(&str) -> bool) -> Option<Input> {
        let index = self.takeable(mark, takes)?;
        self.take_at(index)
    }

    /// Take the input at `index` of the queue.
    fn take_at(&mut self, index: usize) -> Option<Input> {
        let input = self.queue.remove(index)?;
        self.door.took(input.waits_as_an_envelope());
        if matches!(input, Input::Tick) {
            self.ticked = false;
        }
        Some(input)
    }

    /// Whether it holds an input a session is begun for ([`Input::begins_a_session`]).
    fn begins_a_session(&self) -> bool {
        self.queue.iter().any(Input::begins_a_session)
    }

    /// Take every input before the first a session is begun for, in their order, whether it waits
    /// or not: what it holds for a session that is not.
    fn take_unbegun(&mut self) -> Vec<Input> {
        let mut taken = Vec::new();
        while self
            .queue
            .front()
            .is_some_and(|input| !input.begins_a_session())
        {
            taken.extend(self.take_at(0));
        }
        taken
    }

    /// Where the oldest input [`Self::take`] takes at `mark`, of a session whose configuration
    /// takes the journals `takes` says, is in the queue.
    fn takeable(&self, mark: u64, takes: impl Fn(&str) -> bool) -> Option<usize> {
        let mut passing = Passing::at(mark);
        self.queue
            .iter()
            .position(|input| passing.takes(input, &takes))
    }

    /// Whether the oldest input [`Self::take`] takes at `mark`, of a session whose configuration
    /// takes the journals `takes` says, is an entry of a followed journal.
    fn next_is_entry(&self, mark: u64, takes: impl Fn(&str) -> bool) -> bool {
        self.takeable(mark, takes)
            .is_some_and(|index| matches!(self.queue[index], Input::Followed(_)))
    }

    /// Whether an envelope it holds waits for the reader to pass a position above `mark`.
    fn waits_on_reader(&self, mark: u64) -> bool {
        self.queue.iter().any(|input| input.waits_on_reader(mark))
    }

    fn is_empty(&self) -> bool {
        self.door.is_empty()
    }

    /// Close the inbox for its session to leave the table, when it holds
    /// nothing ([`Door::retire`]): whether it is closed, now or before.
    fn retire(&mut self) -> bool {
        self.door.retire()
    }

    /// Close the inbox whatever it holds, and hand back what it held for the
    /// pool to answer ([`Door::close`]).
    fn close(&mut self) -> VecDeque<Input> {
        self.door.close();
        self.ticked = false;
        core::mem::take(&mut self.queue)
    }
}

/// One key's session: its inbox, which any thread posts to, its machine,
/// which the thread that runs it owns for as long as it runs it, and its
/// lease, which the thread that renews leases reads too.
struct Slot<M, T, E> {
    key: String,
    /// What names this slot apart from every other the pool made, before or since
    /// (`Pool::new_slot`): a removal takes the slot the table holds for the key out only when
    /// it is this one.
    serial: u64,
    /// The entry the store indexes the key under ([`SessionStore::indexed`]):
    /// what its listing of dues names the session by.
    indexed: String,
    inbox: sync::Mutex<Inbox>,
    live: sync::Mutex<Option<Live<M, T, E>>>,
    lease: sync::Mutex<KeyLease>,
}

impl<M, T, E> Slot<M, T, E> {
    fn new(key: &str, serial: u64, indexed: String) -> Self {
        Self {
            key: key.to_string(),
            serial,
            indexed,
            inbox: sync::Mutex::new(Inbox::new(serial)),
            live: sync::Mutex::new(None),
            lease: sync::Mutex::new(KeyLease::unheld()),
        }
    }
}

/// A session in memory.
struct Live<M, T, E> {
    machine: M,
    endpoint: SessionEndpoint<T, E>,
    /// The holding of the session under the lease it was loaded with, and what its host kept for
    /// its operations in it (docs/adr/0150, the amendment of 2026-12-27).
    tenure: Arc<Tenure>,
    /// The version of the session the store holds, `0` for none yet.
    version: u64,
    /// The number of the last checkpoint the endpoint was sealed or restored
    /// with, `0` before the first: the next is sealed with one above it.
    sequence: u64,
    /// The earliest wait of the machine's state last saved. Not the checkpoint's due, which the
    /// store keeps: what the endpoint held when it was sealed (a send not yet released) is due at
    /// once for a process that restores it, and this one released it when the write answered.
    earliest_due: Option<u64>,
    /// When it last had an event: an envelope, or a macrostep a wait ran.
    last_active_ms: u64,
    /// The moment the next viewer its machine holds for reads is let go of
    /// ([`SessionMachine::let_readers_go`]); `None` while it holds none. It keeps the session in
    /// memory for nothing: what it holds is derived, and is built again by the next read.
    readers_until: Option<u64>,
    /// Whether a macrostep ran since the state was last saved.
    dirty: bool,
    /// What the store is known to keep of the session: what the last write of it kept, and nothing
    /// before the first, or once a save was not answered as made, until one is.
    kept: Option<Kept>,
    /// The tables of the session the store holds by their rows, by name (docs/adr/0249): those the
    /// last write of it answered as made left there, or the load found.
    held_tables: Vec<String>,
    /// What the store said binds those rows, at that write or load, which the next write is handed
    /// ([`Write::bound`]).
    bound: Vec<u8>,
    /// The receipts of the envelopes taken in since the last durable
    /// checkpoint, settled by the next one.
    unsaved: Vec<Receipt>,
    /// Started for a key the store held nothing for, and in its first run: it
    /// is written only if that run does not end in a top-level final state
    /// (docs/adr/0109, D1), so a key a document refuses costs the store
    /// nothing.
    provisional: bool,
    /// The last of the session's notes its machine was told (docs/adr/0109,
    /// D10): the next write takes every note up to it, in the transaction that
    /// keeps what the machine made of them.
    notes_through: u64,
    /// Whether the last write of it kept a note for it: of an envelope the write was given for an
    /// incarnation of a client that had ended, which no outbox took (docs/adr/0116, D1). Read in the
    /// run that made the write; a session let go of before was made due at once by the store.
    noted: bool,
    /// The entries of the event journal its runs made that no durable write
    /// appended yet (docs/adr/0114, D1), each with what it was decided having
    /// read (docs/adr/0116, D5): the next write of the session, which keeps the
    /// state that made them, appends them.
    facts: Vec<Said>,
    /// The changes of other systems the pulls of its runs took in, and the observations its runs
    /// said, that no durable write appended yet (docs/adr/0243, D2; docs/adr/0238, step 8): the
    /// next write of the session, which keeps the state that took them in or said them and the
    /// cursors past them, appends them.
    observed: Vec<ObservedChange>,
    /// The persons its runs said stand no more, whom no durable write ended yet (docs/adr/0238,
    /// step 8): the next write of the session, which keeps the state that said so, ends every
    /// incarnation that acts for one of them.
    revoked: Vec<RevokedPerson>,
    /// The entries it left of the journals its calls carry out (docs/adr/0243, D6), by their
    /// positions, that no durable write left yet: the next write of the session, which keeps the
    /// position past them, lets go of what those calls kept, but for an entry a call is still in
    /// hand for, which a later write leaves.
    left: Vec<u64>,
    /// For each journal the session follows, the position of the last entry it
    /// took in (docs/adr/0114, D4): written with what it did, in the checkpoint.
    followed: BTreeMap<String, u64>,
    /// For each queue the session receives from, by its sending machine, the position of the
    /// last envelope it took in (docs/adr/0182, D3): written with what it did, in the checkpoint.
    queues: BTreeMap<String, u64>,
    /// The incarnations the run since the last durable checkpoint was made under, each with its
    /// member's name (docs/adr/0113, D5): every checkpoint sealed since names them, and the write
    /// that keeps one keeps nothing once the store no longer holds one of them.
    under: BTreeSet<(String, u64)>,
    /// For each value its sessions publish (docs/adr/0152, D2), the row the last write of it this
    /// process made kept: absent before its first, when only the store knows what the changelog
    /// holds ([`values::writing`]).
    published: BTreeMap<&'static str, Option<Vec<u8>>>,
    /// What the sessions of its tree hold of blobs (docs/adr/0153); `None` for a machine that holds
    /// no reference to one.
    blobs: Option<Arc<Ledger>>,
}

impl<M: SessionMachine, T, E> Live<M, T, E> {
    /// Have the machine let go of each viewer it holds for reads whose last one is past at `now`,
    /// and note when the next is (docs/adr/0194, D7).
    fn let_readers_go(&mut self, now: u64) {
        self.readers_until = self.machine.let_readers_go(now);
    }
}

/// What a write of a session kept, as much of it as tells whether another would keep anything else
/// (docs/adr/0238, step 8, item 18): all the checkpoint said but its number, and the last of the
/// session's notes the write took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kept {
    checkpoint: [u8; 32],
    notes_through: u64,
}

/// What the pool answers a request with when it cannot serve its session.
struct Refusal {
    /// `RpcStatus::Unavailable` for what passes by itself, and for nothing else ([`Self::passes`]).
    status: RpcStatus,
    reason: String,
    /// The store was away when it was asked, so whoever asks it for the next session waits as long
    /// again (docs/adr/0248, D4).
    store_away: bool,
}

impl Refusal {
    fn new(status: RpcStatus, reason: String) -> Self {
        Self {
            status,
            reason,
            store_away: false,
        }
    }

    fn unavailable(reason: String) -> Self {
        Self::new(RpcStatus::Unavailable, reason)
    }

    /// Whether what refused the request passes by itself: another process holds the key, the pool
    /// is at a bound or stops, the store is away. The same request made later may be served.
    fn passes(&self) -> bool {
        self.status == RpcStatus::Unavailable
    }

    /// Whether a request refused so comes again by itself, and is therefore not to be told that it
    /// failed: what refused it passes, and its host reads the `receipt`, so that what carried it is
    /// not acknowledged and is carried again (docs/adr/0248, D5). One refused for good would be
    /// refused each time, and is answered.
    fn comes_again(&self, receipt: &Receipt) -> bool {
        receipt.acknowledged() && self.passes()
    }
}

/// Why the session of a key is not in memory after a load ([`Pool::load`]).
enum NotLoaded {
    /// The store holds none, and nothing its inbox holds begins one
    /// ([`Input::begins_a_session`]).
    Unbegun,
    /// It could not be, and what its inbox holds is refused so.
    Refused(Refusal),
}

impl From<Refusal> for NotLoaded {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// How a run of a session ended.
enum Served {
    /// Its inbox is empty and its machine waits.
    Waiting,
    /// The store failed to keep it, in this way (docs/adr/0248, D2): it stays in memory unsaved
    /// and its inbox keeps what it holds, for its next run.
    Unsaved(FailureKind),
    /// Its machine reached a top-level final state.
    Finished,
    /// Its lease is no longer this process's, for this reason.
    Lost(String),
    /// A write of it was refused for an incarnation the store no longer holds (docs/adr/0113,
    /// D5), or for a blob it no longer keeps (docs/adr/0153, D4): it is restored from what the store
    /// keeps.
    Fenced,
}

/// Why a session is let go before a durable checkpoint held all it took in ([`Pool::let_go`]).
/// `pool/tests/dropping.rs` runs each and holds what is handed again to its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LetGo {
    /// A write of it was refused for an incarnation that ended (docs/adr/0113, D5), or for a blob
    /// that was collected (docs/adr/0153, D4).
    Fenced,
    /// Its machine finished, and its removal was not made: the store failed or refused it, or the
    /// lease it is made under was gone.
    NotRemoved,
    /// Its key is no longer this process's to serve.
    KeyLost,
    /// The pool stopped, and its clean checkpoint was not kept.
    Stopped,
}

/// Which checkpoint of a session the pool takes (SCE_MESH.md section 10.11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Take {
    /// One when an input changed the session since its last checkpoint.
    IfChanged,
    /// A clean one, whatever changed: the session is dropped from memory once
    /// it is durable, so its endpoint takes nothing in after it.
    Clean,
}

/// What became of a session the pool took a checkpoint of ([`Pool::checkpoint`]).
enum Checkpointed {
    /// A durable checkpoint holds it as was asked.
    Saved,
    /// Nothing was written, as nothing was to be (docs/adr/0238, step 8, item 18): the store holds
    /// it as its last kept write left it, or its machine finished, and its removal is what is
    /// written next. A place that asks for a checkpoint goes on as after one that was saved.
    Unchanged,
    /// No checkpoint of it could be made: its machine's state was not saved, or its endpoint not
    /// sealed. The store was asked for nothing, so its run goes on, unsaved.
    NotMade,
    /// The store was away, for this reason, and the next session's save would wait as long
    /// (docs/adr/0248, D4); or the stop that saves it had no time left. It is unsaved, and what it made held, until a later write keeps it: one
    /// over the version this one was made over, which the store refuses if it kept this one after
    /// all.
    Away(String),
    /// The store refused what this session holds, and no other's. It is unsaved, as one the store
    /// was away for is.
    Refused,
    /// The store refused it for an incarnation it no longer holds (docs/adr/0113, D5), or for a blob
    /// it no longer keeps (docs/adr/0153, D4): nothing of
    /// the run since the last durable checkpoint is kept, and the session is to be let go of and
    /// restored from what the store keeps.
    Fenced,
    /// This process no longer holds its key, for this reason.
    Lost(String),
}

/// A checkpoint of a session that is sealed and whose write is not answered yet: what
/// [`Pool::conclude`] tells the session by once it is.
struct SealedCheckpoint {
    /// Its number, which the endpoint is told once it is durable.
    sequence: u64,
    /// When it was taken.
    now: u64,
    /// The earliest wait of the machine state it holds.
    earliest_due: Option<u64>,
    /// What its write does to the changelog of each value the session publishes.
    planned: Vec<Planned>,
    /// What its write appends to the outboxes of durable clients.
    outbound: Vec<Unreleased>,
    /// What its write appends to the queues of machines bound over the store.
    outgoing: Vec<checkpoint::Append>,
    /// The tables its write leaves in the store by their rows.
    tables: Vec<String>,
    /// What its write keeps, by which the next checkpoint tells whether it would keep anything else.
    keeping: Kept,
    /// The entries of the journals it carries out that its write leaves.
    left: Vec<u64>,
    /// The operations its write says the session is done with.
    over: Vec<KeptIdentity>,
    /// What its write makes of the grants the sessions of the tree hold.
    blobs: Vec<Moved>,
}

/// A session [`Pool::stop`] saves, taken out of its slot, whose lock it keeps: a run that waits for
/// the lock finds the inbox closed once it has it.
struct StoppingSession<'a, M, T, E> {
    slot: &'a SharedSlot<M, T, E>,
    live: sync::MutexGuard<'a, Option<Live<M, T, E>>>,
    session: Live<M, T, E>,
}

/// Why what a checkpoint writes of the values its session publishes is not decided.
enum Unplanned {
    /// The machine's saved state holds no value of one, for this reason.
    NoValue(String),
    /// The store did not say whether it holds the changelog of one.
    Unread(Failure),
}

/// A request an envelope carries, as much of it as a reply needs.
struct Request {
    invoke_id: [u8; 16],
    event: String,
}

impl Full {
    /// Why the envelope was shed, as the pool reports it (docs/adr/0109, D16).
    fn shed(self) -> PoolShed {
        match self {
            Full::Inbox => PoolShed::MaxInbox,
            Full::Live => PoolShed::MaxLive,
            Full::Stopping => PoolShed::Stopping,
        }
    }

    /// The reason a shed envelope is told or answered with.
    fn reason(self, sessions: &Sessions) -> String {
        match self {
            Full::Stopping => "the pool is stopping, and admits nothing".to_string(),
            Full::Inbox => alloc::format!(
                "its session's inbox holds {} envelopes, the most it takes",
                sessions.max_inbox
            ),
            Full::Live => alloc::format!(
                "the pool holds {} sessions in memory, the most it holds, and none is \
                 quiet enough to save and drop",
                sessions.max_live
            ),
        }
    }
}

/// What became of an envelope handed to the inbox of its session ([`Pool::post_bounded`]).
enum Posted {
    /// It waits there.
    Waits,
    /// No session took it in.
    TurnedAway(Input, Unposted),
}

/// An input no session took in that somebody is owed an answer to, as much of it as answers it.
struct Untaken {
    peer: String,
    under: Option<u64>,
    receipt: Receipt,
    event: String,
    /// The request it is, when it is one.
    request: Option<Request>,
}

impl Untaken {
    /// What answers `input`; `None` for one nobody waits for, and for bytes that are no
    /// envelope, which are lost.
    fn of(input: Input) -> Option<Self> {
        match input {
            Input::Envelope {
                peer,
                bytes,
                receipt,
                judged,
                ..
            } => {
                let Ok(envelope) = Envelope::decode(&mut SceCursor::new(&bytes)) else {
                    receipt.turn_away();
                    return None;
                };
                Some(Self {
                    peer,
                    under: made_under(judged.map(|judged| *judged)),
                    receipt,
                    event: envelope.event_type.to_string(),
                    request: request_of(&envelope),
                })
            }
            Input::Page(asked) => Some(Self::from(*asked)),
            // docs/adr/0114, D4: an entry no session took in is handed again by the reader;
            // docs/adr/0182, D3: so is an envelope of a queue.
            Input::Followed(entry) => {
                entry.receipt.settle(Fate::Lost);
                None
            }
            Input::Queued(queued) => {
                queued.receipt.settle(Fate::Lost);
                None
            }
            Input::Stand(..)
            | Input::EndMember(..)
            | Input::Ready(_)
            | Input::NotReady(_)
            | Input::Tick
            | Input::Wake
            | Input::Notes => None,
        }
    }
}

impl From<Asked> for Untaken {
    fn from(asked: Asked) -> Self {
        Self {
            peer: asked.peer,
            under: made_under(asked.judged),
            receipt: asked.receipt,
            event: asked.request.event.clone(),
            request: Some(asked.request),
        }
    }
}

/// What became of the room a pool was asked to make for one more session ([`Pool::make_room`]).
enum Room {
    /// There is room.
    Made,
    /// None of its sessions is quiet, or none of those that are could be saved.
    Full,
    /// The store was away, for this reason, when one was to be saved.
    StoreAway(String),
}

/// What became of a session the pool tried to save and drop ([`Pool::evict`]).
struct Evicted {
    /// Whether it left the table.
    left: bool,
    /// Why the store was away, when it was, whether or not the session left: the next one's save
    /// would wait as long.
    store_away: Option<String>,
}

impl Evicted {
    /// A session that stays, `store_away` when the store was.
    fn stays(store_away: Option<String>) -> Self {
        Self {
            left: false,
            store_away,
        }
    }
}

/// Where each pass that asks the store for one thing after another ended, when it ended at a store
/// that was away (docs/adr/0248, D4): the next one goes on after it, so that a store that comes and
/// goes is not asked for the same first ones each time.
#[derive(Default)]
struct LeftOff {
    /// The key of the session [`Pool::evict_idle`] tried last; `None` when its last pass tried
    /// every one.
    idle: Option<String>,
    /// The session [`Pool::make_room`] tried last, by when it last had an event and its key;
    /// `None` when it made room, or tried every one.
    room: Option<(u64, String)>,
    /// The client whose outbox [`Pool::expire`] asked for last; `None` when it asked for every one.
    client: Option<String>,
}

/// `asked`, which is in order, begun after the ones `tried` answers true for, the first of them:
/// they come last.
fn resumed<T>(mut asked: Vec<T>, tried: impl Fn(&T) -> bool) -> Vec<T> {
    let first = asked.partition_point(tried);
    asked.rotate_left(first);
    asked
}

/// Why an envelope names no session.
enum Unplaced {
    /// A reply to no request a session waits on.
    Reply,
    /// No key could be read from it.
    Unkeyed {
        event: String,
        request: Option<Request>,
        reason: String,
    },
}

/// The instances of open machines the pool's sessions hold (docs/adr/0113, D6): the sessions
/// whose routers bind each, which its readiness and the end of its membership reach and no
/// other, and the entry the store keeps each member under, by which an ended one is named.
#[derive(Default)]
struct Known {
    /// The sessions whose routers bind each instance, by the instance's name.
    holders: BTreeMap<String, BTreeSet<String>>,
    /// The instances each session's router binds, by the session's key.
    held: BTreeMap<String, BTreeSet<String>>,
    /// Each instance, by the entry the store keeps its member under
    /// ([`MembershipStore::member_entry`]).
    entries: BTreeMap<String, Noted>,
}

/// An instance the pool noted by the entry of its member.
struct Noted {
    instance: String,
    /// The latest incarnation the pool was told it stands under, `None` before one: the end of an
    /// earlier one, told after it, lets go of nothing.
    under: Option<u64>,
}

/// A machine served as a pool of sessions, one per key. See the module
/// documentation for what it does and when the host calls it.
pub struct Pool<F, T, E>
where
    F: SessionFactory<T, E>,
{
    machine: Machine,
    sessions: Sessions,
    config: PoolConfig,
    factory: F,
    store: Arc<dyn SessionStore>,
    /// The committer every write of a session goes through (docs/adr/0109,
    /// D15), and every acknowledgement of a durable client's outbox.
    committer: Arc<Committer>,
    transport: Arc<Mutex<T>>,
    environment: Mutex<E>,
    table: sync::Mutex<Table<F::Machine, T, E>>,
    /// The peers whose links are ready, which a session's endpoint is told
    /// when it is built.
    ready: Mutex<BTreeSet<String>>,
    replies: Replies,
    /// The keys another process held when this one asked, until when, each
    /// by the entry the store indexes it under.
    deferred: Mutex<BTreeMap<String, u64>>,
    errors: Mutex<Vec<PoolError>>,
    /// The outboxes of the clients whose `https` accepting binding is durable
    /// (docs/adr/0109, D10), which the server answers their exchanges from.
    outboxes: Option<Arc<Outboxes>>,
    /// The members of the open machines the machine is bound to, kept in the pool's own store
    /// (docs/adr/0113, D4); `None` when it is bound to none.
    members: Option<Arc<dyn MembershipStore>>,
    /// The changelogs of the values its sessions publish (docs/adr/0152, D2), kept in the pool's
    /// own store; `None` when they publish none.
    values: Option<Arc<PublishedValues>>,
    /// The instances the sessions hold (docs/adr/0113, D6).
    known: Mutex<Known>,
    /// Whether the one session of a machine that keeps one ([`KeyFrom::One`]) is still to be
    /// started, as far as this process knows ([`Pool::unstarted`]); false for any other machine.
    to_start: AtomicBool,
    /// Set by [`Pool::stop`] with the table held, and read with it held by
    /// every admit: nothing is admitted from then on. Read without it only by
    /// [`Pool::health`], which reports it.
    stopping: sync::AtomicBool,
    /// Set once [`Pool::stop`] ended.
    stopped: sync::AtomicBool,
    /// The last serial the pool gave (`Pool::new_serial`).
    serials: AtomicU64,
    /// How much of the rows of tables it writes at once (docs/adr/0249, D10).
    extents: staging::Extents,
    /// Held by the one pass over the leases there is ([`Pool::renew_leases`]).
    renewing: sync::Mutex<()>,
    /// Where each pass that ended at a store that was away goes on.
    left_off: Mutex<LeftOff>,
    /// The store the journals the machine follows are read from ([`KeptIn::journal`],
    /// docs/adr/0114, D4), and what its reader holds; `None` for a machine that follows none and
    /// is asked at no position of one.
    journal: Option<Arc<dyn JournalStore>>,
    reader: sync::Mutex<reader::Reader<follow::Entry>>,
    /// The reader's mark as the store last kept it (docs/adr/0116, D5): every entry at or below it
    /// was taken in by a durable checkpoint of its session. An envelope that carries a position
    /// at or below it is taken at once; one above it waits. Only rises.
    read_mark: sync::AtomicU64,
    /// The envelopes that wait for the reader, each by the position it carries and the key of
    /// its session, which [`Pool::follow`] answers once the mark passed the position.
    awaiting: sync::Mutex<BTreeSet<(u64, String)>>,
    /// The queues of the machine's store bindings (docs/adr/0182; [`KeptIn::queues`]); `None`
    /// for a machine bound over no store.
    queue_side: Option<queue::QueueSide>,
    /// What the blobs of its sessions are kept by (docs/adr/0153; [`KeptIn::blobs`]); `None` for a
    /// machine that holds no reference to one.
    blob_side: Option<Arc<BlobSide>>,
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// A pool of the sessions of `machine`, whose deployment declares `sessions:`, built by
    /// `factory`, kept in `stores`, sending through `transport` and reading the clock and drawing
    /// ids from `environment`. Each session's checkpoint is written under the key's lease, through
    /// a committer of the pool's own (docs/adr/0109, D15), whose leader waits
    /// `sessions.commit_delay_us` before it takes a batch. What the pool, its committer and its
    /// durable clients' outboxes do is reported to `metrics` (D16); a host that reads none gives
    /// `sce_rust_metrics::none()`.
    ///
    /// `stores` is one store, named as each part of it the host gives the pool
    /// ([`PoolStores::of`]). Any of the parts go together, since one write keeps what a session
    /// made of each; a machine that needs a part it was not given is refused with all it lacks
    /// ([`PoolConfigError::Missing`]), and a part its table states nothing of is left alone.
    pub fn new(
        machine: Machine,
        config: PoolConfig,
        factory: F,
        stores: impl Into<PoolStores>,
        transport: T,
        environment: E,
        metrics: Arc<dyn Metrics>,
    ) -> Result<Self, PoolConfigError> {
        let Some(sessions) = machine.sessions else {
            return Err(PoolConfigError::NotPooled {
                machine: machine.name.to_string(),
            });
        };
        let stores: PoolStores = stores.into();
        let places = factory.blobs();
        let parts = stores.missing_for(&machine, places);
        if !parts.is_empty() {
            return Err(PoolConfigError::Missing {
                machine: machine.name.to_string(),
                parts,
            });
        }
        let PoolStores {
            sessions: store,
            members,
            values,
            queues,
            journal,
            blobs,
        } = stores.for_machine(&machine, places);
        // docs/adr/0114, D2: a store whose handle keeps a named machine's
        // sessions keeps this machine's, or another's would be written.
        if !store.machine().is_empty() && store.machine() != machine.name {
            return Err(PoolConfigError::StoreOfAnotherMachine {
                machine: machine.name.to_string(),
                store: store.machine().to_string(),
            });
        }
        if config.renew_every_ms == 0 || config.renew_every_ms >= config.lease_ttl_ms {
            return Err(PoolConfigError::Renewal {
                renew_every_ms: config.renew_every_ms,
                lease_ttl_ms: config.lease_ttl_ms,
            });
        }
        machine.router().map_err(PoolConfigError::Router)?;
        if let Some((store, queues)) = &queues {
            queue::join(&**store, queues).map_err(|reason| PoolConfigError::StoreNotJoined {
                machine: machine.name.to_string(),
                reason,
            })?;
        }
        let committer = Arc::new(Committer::observed(
            Arc::clone(&store),
            Duration::from_micros(sessions.commit_delay_us),
            metrics,
        ));
        let outboxes = Outboxes::of_machine(&machine, Arc::clone(&committer));
        let blob_side =
            blobs.map(|(store, handles)| Arc::new(BlobSide::new(machine, store, handles, places)));
        Ok(Self {
            machine,
            sessions,
            config,
            factory,
            store,
            committer,
            transport: Arc::new(Mutex::new(transport)),
            environment: Mutex::new(environment),
            table: sync::Mutex::new(BTreeMap::new()),
            ready: Mutex::new(BTreeSet::new()),
            replies: Arc::new(Mutex::new(BTreeMap::new())),
            deferred: Mutex::new(BTreeMap::new()),
            errors: Mutex::new(Vec::new()),
            outboxes,
            members,
            known: Mutex::new(Known::default()),
            to_start: AtomicBool::new(sessions.key_from == KeyFrom::One),
            stopping: sync::AtomicBool::new(false),
            stopped: sync::AtomicBool::new(false),
            serials: AtomicU64::new(0),
            renewing: sync::Mutex::new(()),
            extents: staging::Extents::SHARED,
            left_off: Mutex::new(LeftOff::default()),
            journal,
            reader: sync::Mutex::new(reader::Reader::new()),
            read_mark: sync::AtomicU64::new(0),
            awaiting: sync::Mutex::new(BTreeSet::new()),
            queue_side: queues.map(|(store, queues)| queue::QueueSide {
                store,
                queues,
                readers: sync::Mutex::new(BTreeMap::new()),
            }),
            values: values.map(|store| {
                let blobs = blob_side.clone();
                let blobs = blobs.map(|side| -> Arc<dyn RowBlobs> { side });
                Arc::new(PublishedValues::new(store).telling_blobs_by(blobs))
            }),
            blob_side,
        })
    }

    /// What the pool says of itself to the program's readiness check
    /// (docs/adr/0109, D16): it accepts until [`Self::stop`] begins, is
    /// stopping until that call ends, and its store is reachable when it
    /// answers a read now ([`Committer::store_answers`]). The read blocks for
    /// as long as the store does, so a program on an asynchronous runtime
    /// calls this from a thread that may block.
    pub fn health(&self) -> Health {
        let stopping = self.stopping.load(Ordering::SeqCst);
        Health {
            accepting: !stopping,
            stopping: stopping && !self.stopped.load(Ordering::SeqCst),
            store_reachable: self.committer.store_answers(),
        }
    }

    /// What the pool reports to.
    fn metrics(&self) -> &dyn Metrics {
        self.committer.metrics().as_ref()
    }

    /// The machine the pool serves.
    pub fn machine(&self) -> &Machine {
        &self.machine
    }

    /// The outboxes of the clients whose `https` accepting binding declares `receipt: durable`
    /// (docs/adr/0109, D10; SCE_MESH.md section 10.11), kept in the pool's store; `None` when it
    /// has none. The server answers those clients' exchanges from them
    /// (`HttpsServer::keep_outboxes`).
    pub fn outboxes(&self) -> Option<&Arc<Outboxes>> {
        self.outboxes.as_ref()
    }

    /// The changelogs of the values the sessions publish (docs/adr/0152, D2), which the server
    /// that answers their subscribers reads and is woken by (`HttpsServer::keep_subscriptions`);
    /// `None` for a pool whose sessions publish none.
    pub fn values(&self) -> Option<&Arc<PublishedValues>> {
        self.values.as_ref()
    }

    /// The committer the pool writes its sessions and its clients'
    /// acknowledgements through (docs/adr/0109, D15): what a host reads the
    /// writes waiting for the next commit from ([`Committer::waiting`]).
    pub fn committer(&self) -> &Arc<Committer> {
        &self.committer
    }

    /// Whether the session `key` is in memory. Waits for a run of it that is
    /// going on.
    pub fn is_live(&self, key: &str) -> bool {
        let slot = hold(&self.table).get(key).cloned();
        let mut loaded = false;
        if let Some(slot) = slot {
            loaded = hold(&slot.live).is_some();
        }
        loaded
    }

    /// Envelope `bytes` the transport received from `peer`: placed in the
    /// inbox of the session its key names, whose key is answered so that the
    /// host runs it ([`Self::run`]).
    ///
    /// A reply goes to the session whose request it answers. An envelope
    /// whose key cannot be read is answered, when it is a request, with
    /// `RpcStatus::InvalidArgument`, and otherwise dropped and told to the
    /// host ([`Self::take_errors`]); either way no session is named.
    ///
    /// The pool holds at most `sessions.max_live` sessions in memory and
    /// `sessions.max_inbox` envelopes in one session's inbox (docs/adr/0109,
    /// D1). An envelope for a key not in memory while the pool holds its
    /// most, and none of its sessions can be saved and dropped to make room,
    /// or one past its session's inbox, is shed: a request is answered
    /// `RpcStatus::Unavailable`, which tells its client to try again, and
    /// anything else is dropped and told to the host ([`PoolError::Shed`]).
    pub fn receive(&self, peer: &str, bytes: Vec<u8>) -> Option<String> {
        self.receive_as(peer, bytes, false, None, None).0
    }

    /// [`Self::receive`], with the envelope's [`Receipt`]: once the host has
    /// run the sessions the envelopes of one exchange name, their receipts say
    /// whether it may acknowledge the exchange ([`Self::acknowledge`]).
    ///
    /// No reply tells a client that a request failed which it will send again
    /// and the pool may then serve (docs/adr/0248, D5). A request no session
    /// takes in for what passes by itself (one shed at a bound of what the pool
    /// holds, one whose key another process holds, one the store was away for)
    /// is answered by nothing and is [`Fate::Lost`]: the binding refuses it to
    /// its sender, who carries it again (the `https` binding's `503`). One
    /// refused for good is [`Fate::Answered`], and is answered as its exchange
    /// is acknowledged. An envelope that is no request and names no session is
    /// settled at once.
    pub fn receive_with_receipt(&self, peer: &str, bytes: Vec<u8>) -> (Option<String>, Receipt) {
        self.receive_as(peer, bytes, true, None, None)
    }

    /// [`Self::receive_with_receipt`] for envelope `bytes` of `peer`, an instance of an open
    /// machine (docs/adr/0113, D4 and D5): its edge took it in under the incarnation `made_under`,
    /// while the store held its member as `standing` (`MembershipStore::admit`). The session that
    /// runs it judges both again ([`crate::router::Router::receive_member`]), and what it sends the
    /// instance is written for that incarnation and given to no other (docs/adr/0116, D1). Where the
    /// binding receives durably, the write that keeps what it made of it names the incarnation too,
    /// so nothing of it is kept once the incarnation ended. One the
    /// session finds fenced is [`Fate::Fenced`]; one whose session binds as many instances as
    /// the deployment's `max_instances` is shed, [`Fate::Lost`] (D6).
    pub fn receive_member(
        &self,
        peer: &str,
        made_under: u64,
        standing: Standing,
        bytes: Vec<u8>,
    ) -> (Option<String>, Receipt) {
        self.receive_member_for(peer, made_under, standing, None, bytes)
    }

    /// [`Self::receive_member`] for an instance whose incarnation `made_under` acts for a person
    /// (docs/adr/0116, D1 and D3): `acting` is the person of the delegation the server's store
    /// holds for that incarnation, which the edge read where it took the envelope in
    /// (`Judgement::acting` of the `https` server), or `None` for one that acts for nobody. Each
    /// event the envelope raises in its session carries it, and a document reads it as
    /// `_x.principal` (`Endpoint::receive_member_for`).
    pub fn receive_member_for(
        &self,
        peer: &str,
        made_under: u64,
        standing: Standing,
        acting: Option<Principal>,
        bytes: Vec<u8>,
    ) -> (Option<String>, Receipt) {
        self.know(peer, Some(standing.incarnation));
        self.receive_as(peer, bytes, true, Some((made_under, standing)), acting)
    }

    /// Whether what carried the envelopes of `receipts` may be acknowledged,
    /// asked once the sessions they name have run. It is acknowledged as one or
    /// carried again as one (the `https` binding's `200` or `503`), so the
    /// receipts of all it carried are given together, [`Receipt::untaken`] for
    /// one the host did not hand the pool.
    ///
    /// The requests among them the pool answers itself ([`Fate::Answered`])
    /// are answered here, and only as the acknowledgement is given. One answered
    /// as it was refused would be told that it failed and, were its exchange not
    /// acknowledged for another envelope, be made again by its client's binding,
    /// when what refused it may have ended (docs/adr/0248, D5). When the first
    /// answer cannot leave none does, and the acknowledgement is withheld.
    pub fn acknowledge(&self, receipts: &[Receipt]) -> Acknowledgement {
        self.acknowledge_but(receipts, &[])
    }

    /// [`Self::acknowledge`] for what carried envelopes its sender may be told apart (docs/adr/0248,
    /// the amendment of 2026-12-28 to D5; the `https` binding's `Sce-Mesh-Partial`): the
    /// acknowledgement, and the places in `receipts` of the envelopes it is not of, which their
    /// sender carries again. Left out so is an envelope no session took in because another process
    /// holds its key, a bound of the pool turned it away or its session could not be built: that
    /// says nothing of what was carried beside it, which is acknowledged as if it had been carried
    /// alone.
    ///
    /// Everything else is as there. An envelope its session took in and lost, one whose run is not
    /// done and one the store was away for withhold the acknowledgement from all, as a session or a
    /// store may have failed for more than it.
    pub fn acknowledge_in_part(&self, receipts: &[Receipt]) -> (Acknowledgement, Vec<usize>) {
        let left_out: Vec<usize> = receipts
            .iter()
            .enumerate()
            .filter(|(_, receipt)| receipt.turned_away())
            .map(|(place, _)| place)
            .collect();
        match self.acknowledge_but(receipts, &left_out) {
            Acknowledgement::Given => (Acknowledgement::Given, left_out),
            other => (other, Vec::new()),
        }
    }

    /// The acknowledgement of what carried the envelopes of `receipts` but those at the places
    /// `left_out`, ascending, and what is told with it.
    fn acknowledge_but(&self, receipts: &[Receipt], left_out: &[usize]) -> Acknowledgement {
        let mut given = Acknowledgement::Given;
        for (place, receipt) in receipts.iter().enumerate() {
            if left_out.binary_search(&place).is_ok() {
                continue;
            }
            match receipt.fate() {
                Fate::Settled | Fate::Answered => {}
                Fate::Pending | Fate::Lost => given = Acknowledgement::Withheld,
                Fate::Fenced { current } => {
                    given = Acknowledgement::Fenced { current };
                    break;
                }
            }
        }
        let owed: Vec<Answer> = receipts.iter().filter_map(Receipt::take_answer).collect();
        if given == Acknowledgement::Given && !self.answer(owed) {
            given = Acknowledgement::Withheld;
        }
        let fate = match given {
            Acknowledgement::Given => Fate::Settled,
            Acknowledgement::Withheld | Acknowledgement::Fenced { .. } => Fate::Lost,
        };
        for receipt in receipts {
            receipt.conclude(fate);
        }
        given
    }

    /// [`Self::receive_with_receipt`], where `acknowledged` says whether the
    /// host reads the receipt: what no session takes in is then lost, or
    /// answered with its exchange, rather than answered at once; `judged` and
    /// `acting` are what [`Self::receive_member_for`] was given.
    fn receive_as(
        &self,
        peer: &str,
        bytes: Vec<u8>,
        acknowledged: bool,
        judged: Option<(u64, Standing)>,
        acting: Option<Principal>,
    ) -> (Option<String>, Receipt) {
        let under = made_under(judged);
        let placed = {
            let Ok(envelope) = Envelope::decode(&mut SceCursor::new(&bytes)) else {
                self.error(PoolError::Malformed {
                    peer: peer.to_string(),
                });
                return (None, Receipt::new(Fate::Settled));
            };
            self.place(peer, &envelope).map(|key| {
                // docs/adr/0116, D5: the position of the journals the machine follows that the
                // envelope carries, which it waits for the reader to pass.
                let after = self
                    .position_of(&envelope)
                    .map_err(|reason| Refusal::new(RpcStatus::InvalidArgument, reason))
                    .and_then(|position| self.waits_for(position))
                    .map_err(|refusal| {
                        (
                            request_of(&envelope),
                            envelope.event_type.to_string(),
                            refusal,
                        )
                    });
                let asking = Asking::read(&self.sessions, peer, acting.as_ref(), &envelope);
                (key, after, asking)
            })
        };
        match placed {
            Ok((key, _, Err(refused))) => {
                let receipt = Receipt::pending(acknowledged);
                match refused {
                    NotAsked::Dropped(error) => {
                        receipt.settle(Fate::Settled);
                        self.error(PoolError::Endpoint { key, error });
                    }
                    NotAsked::Refused(request, refusal) => {
                        self.refuse(peer, under, &request, &refusal, &receipt);
                    }
                }
                (None, receipt)
            }
            Ok((key, Err((request, event, refusal)), Ok(_))) => {
                let receipt = Receipt::pending(acknowledged);
                if refusal.store_away {
                    receipt.found_store_away();
                }
                match request.filter(|_| !refusal.comes_again(&receipt)) {
                    Some(request) => self.refuse(peer, under, &request, &refusal, &receipt),
                    None => {
                        // The store did not answer the horizon: the envelope is carried again.
                        if refusal.passes() {
                            receipt.turn_away();
                        } else {
                            receipt.settle(Fate::Settled);
                        }
                        self.error(PoolError::Unpositioned {
                            key,
                            event,
                            reason: refusal.reason,
                        });
                    }
                }
                (None, receipt)
            }
            Ok((key, Ok(after), Ok(asking))) => {
                let receipt = Receipt::pending(acknowledged);
                let input = match asking {
                    Some(asking) => {
                        Input::Page(Box::new(asking.of(peer, receipt.clone(), judged, after)))
                    }
                    None => Input::Envelope {
                        peer: peer.to_string(),
                        bytes,
                        receipt: receipt.clone(),
                        judged: judged.map(Box::new),
                        acting: acting.map(Box::new),
                        after,
                    },
                };
                let posted = match input {
                    Input::Page(_) => self.post_page(&key, input),
                    input => self.post_bounded(&key, input),
                };
                match posted {
                    Posted::Waits => {
                        // Noted once it waits in its inbox, before the host runs its session: a
                        // mark that rose since it was read is read again by the run, and one that
                        // rises later answers the key (`Pool::follow`).
                        if let Some(after) = after {
                            hold(&self.awaiting).insert((after, key.clone()));
                        }
                        (Some(key), receipt)
                    }
                    Posted::TurnedAway(input, why) => {
                        if matches!(why, Unposted::StoreAway(_)) {
                            receipt.found_store_away();
                        }
                        self.turn_away(&key, input, why);
                        (None, receipt)
                    }
                }
            }
            Err(Unplaced::Reply) => {
                self.error(PoolError::UnroutedReply {
                    peer: peer.to_string(),
                });
                (None, Receipt::new(Fate::Settled))
            }
            Err(Unplaced::Unkeyed {
                event,
                request,
                reason,
            }) => {
                let receipt = Receipt::pending(acknowledged);
                match request {
                    Some(request) => {
                        let refusal = Refusal::new(
                            RpcStatus::InvalidArgument,
                            alloc::format!("the request names no session: {reason}"),
                        );
                        self.refuse(peer, under, &request, &refusal, &receipt);
                    }
                    None => {
                        self.error(PoolError::Unkeyed {
                            peer: peer.to_string(),
                            event,
                            reason,
                        });
                        receipt.settle(Fate::Settled);
                    }
                }
                (None, receipt)
            }
        }
    }

    /// `peer`'s link became ready. Every session is told, in order with what
    /// its inbox holds; the keys answered are the sessions to run. Of an
    /// instance of an open machine, only the sessions whose routers bind it are
    /// told (docs/adr/0113, D6), and one that binds it later is told then.
    pub fn peer_ready(&self, peer: &str) -> Vec<String> {
        lock(&self.ready).insert(peer.to_string());
        if self.is_instance(peer) {
            self.know(peer, None);
            return self.tell_holders(peer, || Input::Ready(peer.to_string()));
        }
        self.broadcast(|| Input::Ready(peer.to_string()))
    }

    /// `peer`'s link stopped being ready. Every session is told, as
    /// [`Self::peer_ready`] tells it.
    pub fn peer_not_ready(&self, peer: &str) -> Vec<String> {
        let mut ready = lock(&self.ready);
        ready.remove(peer);
        if !self.is_instance(peer) {
            drop(ready);
            return self.broadcast(|| Input::NotReady(peer.to_string()));
        }
        {
            // An instance no session holds and whose link is not ready is noted no more: the end
            // of its membership, here or in another process, has nothing here to let go.
            let mut known = lock(&self.known);
            if known.holders.get(peer).is_none_or(BTreeSet::is_empty) {
                self.unnote(&mut known, peer);
            }
        }
        drop(ready);
        self.tell_holders(peer, || Input::NotReady(peer.to_string()))
    }

    /// `standing`, the store's latest answer for the member whose instance is `peer`
    /// (`MembershipStore::admit`), told to the sessions whose routers bind it (docs/adr/0113,
    /// D5 and D6): each drops the completion records below its mark, and all of them when it
    /// stands under a later incarnation, and reads its notes: the write that confirmed that one let
    /// go of what the outbox of the last still owed (docs/adr/0116, D1). The keys answered are the
    /// sessions to run.
    pub fn stand(&self, peer: &str, standing: Standing) -> Vec<String> {
        self.stands(peer, standing.incarnation);
        let holders = self.tell_holders(peer, || Input::Stand(peer.to_string(), standing));
        self.tell_sessions(holders.iter().cloned(), || Input::Notes);
        holders
    }

    /// Let go of the members whose leases ended (docs/adr/0113, D4): the store removes at most a
    /// batch of them ([`MembershipStore::end_expired`]), and each session whose router binds one
    /// unbinds it, dropping what it kept of it (its completion records, its place among the
    /// deployment's `max_instances`). Its outbox ends with it, in the write that removes it, so an
    /// instance confirmed again right after that write is handed nothing of the last and loses
    /// nothing of its own (docs/adr/0116, D1): what the outbox still owed is let go as `retain_ms`
    /// lets an entry go and told to the session that sent it (SCE_MESH.md section 16.7 row 15). The
    /// keys answered are the sessions to run. The host calls this on its clock loop's schedule, as it
    /// calls [`Self::expire`]. A stopping pool ends no member: the store keeps each, and its
    /// outbox, for a process that serves the sessions binding it. A session told nothing of an end,
    /// being out of memory or saved by a stop that came between the store's end and the tell,
    /// unbinds the instance when it is next loaded (docs/adr/0113, D4 and D6, amended
    /// 2026-12-09).
    pub fn end_members(&self) -> Vec<String> {
        let Some(members) = &self.members else {
            return Vec::new();
        };
        // Read before the store ends anything: a stopping pool tells no session, so an end it
        // made would reach none of the sessions it saves.
        if self.stopping.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let ended = match members.end_expired(self.wall_now(), WAKE_BATCH) {
            Ok(ended) => ended,
            Err(failure) => {
                self.away(None, failure);
                return Vec::new();
            }
        };
        let mut keys = BTreeSet::new();
        let mut senders = BTreeSet::new();
        for Ended {
            member,
            incarnation,
            undelivered,
        } in ended
        {
            let known = self.forget_member(&member, incarnation);
            if let Some((instance, Some(holders))) = &known {
                lock(&self.ready).remove(instance);
                // A stop that came after the store's end tells no holder, and saves each still
                // binding the instance; its next load unbinds it (`Self::unbind_ended`).
                keys.extend(self.tell_sessions(holders.iter().cloned(), || {
                    Input::EndMember(instance.clone(), incarnation)
                }));
            }
            if let Some(outboxes) = &self.outboxes {
                // One this process does not know is named by what its outbox owed: the entry the
                // store kept it under may say no name.
                let client = match (&known, undelivered.first()) {
                    (Some((instance, _)), _) => instance,
                    (None, Some(expired)) => &expired.client,
                    (None, None) => &member,
                };
                outboxes.ended(client, incarnation, undelivered.len());
            }
            self.expired(undelivered, &mut senders);
        }
        keys.extend(self.tell_notes(senders));
        keys.into_iter().collect()
    }

    /// Forget the instance whose member the store kept under `entry`, and removed under
    /// `incarnation`, and answer its name with the sessions that held it; `None` for one this
    /// process does not know. One that confirmed a later incarnation since the store removed the
    /// member stays known, and is answered with no sessions: the end is not of what they hold.
    fn forget_member(
        &self,
        entry: &str,
        incarnation: u64,
    ) -> Option<(String, Option<BTreeSet<String>>)> {
        let mut known = lock(&self.known);
        let noted = known.entries.get(entry)?;
        if noted.under > Some(incarnation) {
            return Some((noted.instance.clone(), None));
        }
        let instance = known.entries.remove(entry)?.instance;
        let holders = known.holders.remove(&instance).unwrap_or_default();
        for key in &holders {
            if let Some(held) = known.held.get_mut(key) {
                held.remove(&instance);
            }
        }
        Some((instance, Some(holders)))
    }

    /// Whether `peer` names an instance of an open machine the machine is bound to.
    fn is_instance(&self, peer: &str) -> bool {
        instance_of(peer).is_some_and(|(machine, _)| self.machine.open_peer(machine).is_some())
    }

    /// Note the instance `peer` by the entry the store keeps its member under, so that the end
    /// of its membership finds it ([`Self::end_members`]), and that it stands `under` an
    /// incarnation, when one is known.
    fn know(&self, peer: &str, under: Option<u64>) {
        let Some(members) = &self.members else {
            return;
        };
        if !self.is_instance(peer) {
            return;
        }
        let entry = members.member_entry(peer);
        let mut known = lock(&self.known);
        let noted = known.entries.entry(entry).or_insert_with(|| Noted {
            instance: peer.to_string(),
            under: None,
        });
        noted.under = noted.under.max(under);
    }

    /// The instance `peer` stands under `incarnation`, which its edge judged: what is told later of
    /// the end of an earlier one lets go of nothing. One no session holds and whose link is not
    /// ready is not noted, and has nothing to let go.
    fn stands(&self, peer: &str, incarnation: u64) {
        let Some(members) = &self.members else {
            return;
        };
        let entry = members.member_entry(peer);
        if let Some(noted) = lock(&self.known).entries.get_mut(&entry) {
            noted.under = noted.under.max(Some(incarnation));
        }
    }

    /// Put an input made by `input` in the inbox of every session in the table whose router binds
    /// the instance `peer` (docs/adr/0113, D6), and answer their keys.
    fn tell_holders(&self, peer: &str, input: impl Fn() -> Input) -> Vec<String> {
        let holders: Vec<String> = lock(&self.known)
            .holders
            .get(peer)
            .map(|keys| keys.iter().cloned().collect())
            .unwrap_or_default();
        self.tell_sessions(holders, input)
    }

    /// Put an input made by `input` in the inbox of each of the sessions `keys` the table holds,
    /// and answer the keys it was put in for.
    fn tell_sessions(
        &self,
        keys: impl IntoIterator<Item = String>,
        input: impl Fn() -> Input,
    ) -> Vec<String> {
        let table = hold(&self.table);
        // A stopping pool admits no tell, as it admits no envelope. Read with the table held, as
        // `Self::stop` sets it: a tell that found the pool running is in its session's inbox
        // before the stop drains it, so it is applied before the session is saved.
        if self.stopping.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let mut told = Vec::new();
        for key in keys {
            if let Some(slot) = table.get(&key) {
                hold(&slot.inbox).tell(input());
                told.push(key);
            }
        }
        told
    }

    /// The session `key`'s router bound instances since it was last asked (docs/adr/0113, D6):
    /// it holds them from now on ([`Self::hold_bound`]).
    fn learn(&self, key: &str, endpoint: &mut Endpoint<SessionTransport<T>, E>) {
        let bound = endpoint.take_bound();
        self.hold_bound(key, endpoint, bound);
    }

    /// The session `key`'s router binds the instances `bound` (docs/adr/0113, D6): it holds
    /// them from now on, and is told the readiness of each that is ready.
    fn hold_bound(
        &self,
        key: &str,
        endpoint: &mut Endpoint<SessionTransport<T>, E>,
        bound: Vec<String>,
    ) {
        if bound.is_empty() {
            return;
        }
        for instance in &bound {
            self.know(instance, endpoint.stands_under(instance));
        }
        {
            let mut known = lock(&self.known);
            for instance in &bound {
                known
                    .holders
                    .entry(instance.clone())
                    .or_default()
                    .insert(key.to_string());
                known
                    .held
                    .entry(key.to_string())
                    .or_default()
                    .insert(instance.clone());
            }
        }
        let ready: Vec<String> = {
            let ready = lock(&self.ready);
            bound
                .into_iter()
                .filter(|instance| ready.contains(instance))
                .collect()
        };
        for instance in ready {
            endpoint.peer_ready(&instance);
        }
    }

    /// The session `key` left memory: it holds no instance until it is built again
    /// (docs/adr/0113, D6), and no request it sent waits.
    fn forget_session(&self, key: &str) {
        self.forget_replies(key);
        let ready = lock(&self.ready);
        let mut known = lock(&self.known);
        let Some(held) = known.held.remove(key) else {
            return;
        };
        for instance in held {
            let unheld = known.holders.get_mut(&instance).is_some_and(|holders| {
                holders.remove(key);
                holders.is_empty()
            });
            // One no session holds and whose link is not ready is noted no more, as
            // `Self::peer_not_ready` lets it go.
            if unheld && !ready.contains(&instance) {
                self.unnote(&mut known, &instance);
            }
        }
    }

    /// Note the instance `peer` no more in `known`.
    fn unnote(&self, known: &mut Known, peer: &str) {
        known.holders.remove(peer);
        if let Some(members) = &self.members {
            known.entries.remove(&members.member_entry(peer));
        }
    }

    /// Let time pass for every session's endpoint: its ordering gaps, its
    /// transmissions waiting out their backoff and its requests' deadlines
    /// (see [`Endpoint::tick`]). The keys answered are the sessions to run,
    /// every one the pool holds: that run is also what saves a session whose
    /// last save the store failed and takes what its inbox was left with
    /// ([`Self::run`]), so a host that does not tick leaves both to the
    /// session's next input or to [`Self::stop`].
    pub fn tick(&self) -> Vec<String> {
        self.broadcast(|| Input::Tick)
    }

    /// Run the session `key`: load it when it is not in memory, then apply
    /// what its inbox holds one input at a time, each run to completion and
    /// saved, and every delayed send of it that is due. Any thread may run any
    /// session; two runs of one key take turns, and the second finds the work
    /// done. A key the pool holds no session for is not run.
    ///
    /// A run waits for a store that fails once: it ends at the first save, or
    /// the first removal of a session whose machine finished, that the store
    /// did not make, and leaves what the inbox still holds, and the save, to
    /// the key's next run (docs/adr/0248, D2). It takes one input first, so
    /// that an inbox drains while a store stays locked. Answers whether the
    /// store was away, which a host that runs one key after another for
    /// somebody who waits reads (D4).
    pub fn run(&self, key: &str) -> Ran {
        let Some(slot) = hold(&self.table).get(key).cloned() else {
            return Ran::Done;
        };
        let mut live = hold(&slot.live);
        self.run_held(&slot, &mut live, &no_deadline)
    }

    /// [`Self::run`] of `slot`'s session, which its caller holds as `live`, its save going on while
    /// `in_time` ([`Self::checkpoint`]).
    fn run_held(
        &self,
        slot: &SharedSlot<F::Machine, T, E>,
        live: &mut Option<Live<F::Machine, T, E>>,
        in_time: &dyn Fn() -> bool,
    ) -> Ran {
        loop {
            if live.is_none() {
                if self.retire_if_idle(slot) {
                    return Ran::Done;
                }
                // Read before the store is: a session an entry at or below it began is one the
                // store then holds.
                let mark = self.read_mark();
                match self.load(slot) {
                    Ok(loaded) => {
                        *live = Some(loaded);
                        self.metrics().adjust(Gauge::LiveSessions, 1);
                    }
                    Err(NotLoaded::Unbegun) => {
                        self.answer_unbegun(slot, mark);
                        continue;
                    }
                    Err(NotLoaded::Refused(refusal)) => {
                        self.abandon(slot, &refusal);
                        return if refusal.store_away {
                            Ran::StoreAway
                        } else {
                            Ran::Done
                        };
                    }
                }
            }
            let Some(session) = live.as_mut() else {
                return Ran::Done;
            };
            match self.serve(slot, session, in_time) {
                Served::Waiting => return Ran::Done,
                Served::Unsaved(kind) => return Ran::failed(kind),
                Served::Finished => {
                    if let Some(mut finished) = live.take() {
                        self.metrics().adjust(Gauge::LiveSessions, -1);
                        if let Err(kind) = self.finish(slot, &mut finished) {
                            self.retire_if_idle(slot);
                            return Ran::failed(kind);
                        }
                    }
                }
                Served::Lost(reason) => {
                    self.lose(slot, live, reason);
                    return Ran::Done;
                }
                // Loaded again for what its inbox holds, unless the store was away: a load would
                // wait for it as long again, and the next run loads it.
                Served::Fenced => {
                    if self.fence(slot, live).is_some() {
                        self.retire_if_idle(slot);
                        return Ran::StoreAway;
                    }
                }
            }
        }
    }

    /// Let go of `slot`'s session with its lease, a write of it having been
    /// refused for an incarnation the store no longer holds (docs/adr/0113,
    /// D5), or for a blob it no longer keeps (docs/adr/0153, D4): nothing of the run since the last durable checkpoint is kept, and
    /// the key's next run goes on from what the store keeps, the rows of the
    /// streams the pool reads handed again. Answers what
    /// [`Self::release`] does.
    fn fence(
        &self,
        slot: &SharedSlot<F::Machine, T, E>,
        live: &mut Option<Live<F::Machine, T, E>>,
    ) -> Option<String> {
        if let Some(mut fenced) = live.take() {
            self.metrics().adjust(Gauge::LiveSessions, -1);
            self.let_go(slot, &mut fenced, LetGo::Fenced);
        }
        self.forget_session(&slot.key);
        self.release(slot)
    }

    /// The sessions whose earliest wait is due now: those in memory, and
    /// those the store holds out of memory, which are loaded when they are
    /// run. A key another process holds is left to it. The one session of a
    /// machine that keeps one is due too while nobody started it
    /// ([`KeyFrom::One`], docs/adr/0114, D4).
    ///
    /// The store's index of earliest dues says which are due; each is read
    /// only once its key's lease is taken ([`Self::run`]). This is why the
    /// pool does not wake through `checkpoint::wake_due`, which reads every
    /// due session at once: a checkpoint read before the lease may be one
    /// another process has replaced since, and a session in memory here or
    /// leased elsewhere is not to be read at all.
    pub fn due(&self) -> Vec<String> {
        if self.stopping.load(Ordering::SeqCst) {
            return Vec::new();
        }
        let now = self.wall_now();
        let mut keys = Vec::new();
        for slot in self.slots() {
            let Some(live) = try_hold(&slot.live) else {
                continue;
            };
            let due = live.as_ref().and_then(|session| session.earliest_due);
            if due.is_some_and(|due| due <= now) {
                keys.push(slot.key.clone());
            }
        }
        let listed = match self.listed_due(now, now) {
            Ok(listed) => listed,
            Err(failure) => {
                self.error(PoolError::Store { key: None, failure });
                return keys;
            }
        };
        let deferred = lock(&self.deferred).clone();
        let (in_memory, room) = {
            let table = hold(&self.table);
            let in_memory: BTreeSet<String> =
                table.values().map(|slot| slot.indexed.clone()).collect();
            // The pool holds at most `max_live` sessions (docs/adr/0109, D1):
            // the rest come due again at a later call, once room is made.
            let room = slot::room(table.len(), self.sessions.max_live).min(WAKE_BATCH);
            (in_memory, room)
        };
        // The store lists each session by the entry it indexes it under; a
        // store that keeps each key as a keyed digest reads the key from the
        // session it holds (docs/adr/0109, D8). Named outside the table's
        // lock, since naming one reads the store.
        let mut named = Vec::new();
        for listed in listed {
            if named.len() >= room {
                break;
            }
            let held_elsewhere = deferred.get(&listed.key).is_some_and(|until| *until > now);
            if in_memory.contains(&listed.key) || held_elsewhere {
                continue;
            }
            match self.store.key_of(&listed.key) {
                Ok(Some(key)) => named.push((key, listed.key)),
                // Removed since it was listed: nothing comes due.
                Ok(None) => {}
                Err(failure) => {
                    // The rest are still due at the next call (docs/adr/0248, D4).
                    if self.away(None, failure).is_some() {
                        break;
                    }
                }
            }
        }
        let unstarted = self.unstarted(now);
        let mut table = hold(&self.table);
        // Read again with the table held, as `Self::stop` sets it: a stop
        // decided while the store was read admits no session named here.
        if self.stopping.load(Ordering::SeqCst) {
            return Vec::new();
        }
        // So is this: an input may have started the one session since, and it
        // may have ended.
        let unstarted = unstarted.filter(|_| self.to_start.load(Ordering::SeqCst));
        for (key, indexed) in named.into_iter().chain(unstarted) {
            if table.contains_key(&key) {
                continue;
            }
            if slot::room(table.len(), self.sessions.max_live) == 0 {
                break;
            }
            let slot = self.new_slot(&key, indexed);
            hold(&slot.inbox).tell(Input::Wake);
            table.insert(key.clone(), slot);
            keys.push(key);
        }
        keys
    }

    /// The one session of a machine that keeps one, by its key and the entry the store indexes it
    /// under, when nobody started it: the store holds none, this process has had none in memory,
    /// and no other process leases its key past `now`. It starts with its process and not at its
    /// first input, which a machine that acts first would wait for without end: one that pulls an
    /// outside source, or sends after a delay (docs/adr/0114, D4). Once it was started, the store's
    /// index of what comes due holds what it waits for. One that ended starts again at its next
    /// input, or with the next process.
    fn unstarted(&self, now: u64) -> Option<(String, String)> {
        if !self.to_start.load(Ordering::SeqCst) {
            return None;
        }
        let key = String::new();
        let indexed = self.store.indexed(&key);
        let held_elsewhere = lock(&self.deferred)
            .get(&indexed)
            .is_some_and(|until| *until > now);
        if held_elsewhere || hold(&self.table).contains_key(&key) {
            return None;
        }
        match self.store.get(&key) {
            Ok(None) => Some((key, indexed)),
            Ok(Some(_)) => {
                self.to_start.store(false, Ordering::SeqCst);
                None
            }
            Err(failure) => {
                self.away(Some(&key), failure);
                None
            }
        }
    }

    /// What the store lists as due at or before `ms`, earliest first: [`WAKE_BATCH`] sessions, and
    /// more while each of them is one this process passes over at `now`
    /// ([`Self::passes_over`]). The store lists a session in memory by the checkpoint it was last
    /// saved as, which is due at once where it held an envelope, though the session released it when
    /// the write answered; a listing that ended among such sessions would leave every session after
    /// them unwoken for as long as that many stay in memory.
    fn listed_due(&self, ms: u64, now: u64) -> Result<Vec<Due>, Failure> {
        let mut limit = WAKE_BATCH;
        loop {
            let listed = self.store.due_before(ms, limit)?;
            if listed.len() < limit || !self.passes_over(&listed, now) {
                return Ok(listed);
            }
            limit = limit.saturating_mul(4);
        }
    }

    /// Whether each of `listed` is a session this process holds in memory, or one another process
    /// leases past `now`.
    fn passes_over(&self, listed: &[Due], now: u64) -> bool {
        let table = hold(&self.table);
        let in_memory: BTreeSet<&str> = table.values().map(|slot| slot.indexed.as_str()).collect();
        let deferred = lock(&self.deferred);
        listed.iter().all(|listed| {
            in_memory.contains(listed.key.as_str())
                || deferred.get(&listed.key).is_some_and(|until| *until > now)
        })
    }

    /// Renew every lease whose renewal is due, the ones that run out first
    /// before the others, a thousand at most in one transaction
    /// (docs/adr/0248, D3). The keys answered are those whose lease was
    /// lost: the host runs each, which drops its session and answers what waits
    /// for it.
    ///
    /// The pass ends at the first transaction the store was away for, told once
    /// and for no session: the next would wait for the store as long again
    /// (docs/adr/0248, D4). What was not renewed is still due, and the next call
    /// asks for it, the leases that run out first again before the others: a
    /// renewal made before the lease runs out keeps it, and one that comes too
    /// late is refused as lost.
    pub fn renew_leases(&self) -> Vec<String> {
        // One pass at a time: two could renew one lease at two moments, and leave
        // its clock at another one than the store took in last.
        let _pass = hold(&self.renewing);
        let now = self.wall_now();
        // Each lease due, with the moment it came due and the fence it is held
        // by. No lease is locked while the store works, so a session's run reads
        // its fence without waiting for the renewal.
        let mut due = Vec::new();
        for slot in self.slots() {
            let lease = *hold(&slot.lease);
            if let Some(fence) = lease.renewal_due(now, self.config.renew_every_ms) {
                due.push((
                    lease.next_renewal_ms(self.config.renew_every_ms),
                    fence,
                    slot,
                ));
            }
        }
        due.sort_by_key(|(since, ..)| *since);
        let mut lost = Vec::new();
        for together in due.chunks(RENEWED_TOGETHER) {
            let held: Vec<HeldSlot<'_, F::Machine, T, E>> = together
                .iter()
                .map(|(_, fence, slot)| (*fence, &**slot))
                .collect();
            match self.renew_together(&held) {
                Ok(refused) => lost.extend(refused),
                Err(_) => break,
            }
        }
        lost
    }

    /// Renew `held`, leases by the fence each is held by, in one transaction:
    /// the keys of those that were lost, or why the store was away, when it
    /// was, told to the host.
    fn renew_together(
        &self,
        held: &[HeldSlot<'_, F::Machine, T, E>],
    ) -> Result<Vec<String>, String> {
        let asked: Vec<HeldLease<'_>> = held
            .iter()
            .map(|(fence, slot)| HeldLease {
                key: &slot.key,
                fence: *fence,
            })
            .collect();
        // Read before the store is asked: a lease counts from here, however
        // long the store then takes.
        let (now, monotonic) = self.clocks_now();
        let decided = match self.store.renew_many(&asked, self.config.lease_ttl_ms, now) {
            Ok(decided) => decided,
            Err(failure) => {
                return match self.away(None, failure) {
                    Some(reason) => Err(reason),
                    None => Ok(Vec::new()),
                }
            }
        };
        let mut lost = Vec::new();
        for ((fence, slot), decided) in held.iter().zip(decided) {
            match decided {
                Ok(_) => {
                    let mut lease = hold(&slot.lease);
                    lease.renewed(*fence, now);
                    lease.asked_at(*fence, monotonic);
                }
                Err(LeaseError::Lost(why)) => {
                    // Given up while the store worked: refused, and nobody's loss.
                    if !hold(&slot.lease).refused(*fence) {
                        continue;
                    }
                    self.metrics().count(Counter::LeaseRenewalsRefused, 1);
                    self.error(PoolError::LeaseLost {
                        key: slot.key.clone(),
                        reason: why.to_string(),
                    });
                    lost.push(slot.key.clone());
                }
                Err(LeaseError::Failed(failure)) => self.error(PoolError::Store {
                    key: Some(slot.key.clone()),
                    failure,
                }),
            }
        }
        Ok(lost)
    }

    /// Save and drop every session that has had no event for `idle_ms`, holds
    /// nothing in its inbox and whose endpoint is quiet
    /// ([`Endpoint::is_quiet`]), and release its lease; and of each session let
    /// go of the viewers whose last read is past (docs/adr/0194, D7). Its last checkpoint is
    /// clean, since its endpoint takes nothing in after it, so its restore
    /// raises no `restored` row (SCE_MESH.md section 16.7, row 17). A session
    /// being run is not idle. The keys answered are those dropped.
    ///
    /// The sessions are tried in the order of their keys. One the store refuses
    /// stays, and the next is tried; the pass ends at the first save the store
    /// was away for, since the next would wait as long again, and the next pass
    /// goes on after that session (docs/adr/0248, D4).
    pub fn evict_idle(&self) -> Vec<String> {
        let now = self.wall_now();
        let last = lock(&self.left_off).idle.clone();
        let tried = |slot: &SharedSlot<F::Machine, T, E>| {
            last.as_ref().is_some_and(|last| slot.key <= *last)
        };
        let mut evicted = Vec::new();
        let mut left_off = None;
        for slot in resumed(self.slots(), tried) {
            let Some(mut live) = try_hold(&slot.live) else {
                continue;
            };
            if let Some(session) = live.as_mut() {
                session.let_readers_go(now);
            }
            let idle = live.as_ref().is_some_and(|session| {
                now >= session.last_active_ms.saturating_add(self.sessions.idle_ms)
                    && self.is_quiet(&slot, session)
            });
            if !idle {
                continue;
            }
            let became = self.evict(&slot, &mut live, now, Eviction::Idle);
            if became.left {
                evicted.push(slot.key.clone());
            }
            if became.store_away.is_some() {
                left_off = Some(slot.key.clone());
                break;
            }
        }
        lock(&self.left_off).idle = left_off;
        evicted
    }

    /// Save `slot`'s session, which holds nothing pending, as a clean
    /// checkpoint, drop it from memory and release its lease, reporting it
    /// evicted for `why` (docs/adr/0109, D16). One whose save failed stays in
    /// the table, and so does one an input reached while it was saved. One whose
    /// save was refused for an ended incarnation is let go of without it
    /// ([`Self::fence`]). Whether the store was away is answered of whichever
    /// call of it came last, and none is made after one it was away for.
    fn evict(
        &self,
        slot: &SharedSlot<F::Machine, T, E>,
        live: &mut sync::MutexGuard<'_, Option<Live<F::Machine, T, E>>>,
        now: u64,
        why: Eviction,
    ) -> Evicted {
        let Some(session) = live.as_mut() else {
            return Evicted::stays(None);
        };
        match self.checkpoint(slot, session, now, Take::Clean, &no_deadline) {
            Checkpointed::Saved | Checkpointed::Unchanged => {}
            // Not saved: dropped, it would be lost.
            Checkpointed::NotMade | Checkpointed::Refused => return Evicted::stays(None),
            Checkpointed::Away(reason) => return Evicted::stays(Some(reason)),
            Checkpointed::Fenced => {
                let store_away = self.fence(slot, live);
                return Evicted {
                    left: self.retire_if_idle(slot),
                    store_away,
                };
            }
            Checkpointed::Lost(reason) => {
                self.lose(slot, live, reason);
                return Evicted::stays(None);
            }
        }
        let removed = {
            let mut table = hold(&self.table);
            let retired = hold(&slot.inbox).retire();
            if retired {
                remove_slot(&mut table, slot);
            }
            retired
        };
        if !removed {
            // An input arrived while the clean checkpoint was written, and
            // the endpoint takes it in after that checkpoint: one that is
            // not clean replaces it now, so that a restore after a crash
            // still tells the peers an envelope may have been lost.
            session.dirty = true;
            let again = self.checkpoint(slot, session, now, Take::IfChanged, &no_deadline);
            return Evicted::stays(match again {
                // Unsaved, it is saved by the run the input brings.
                Checkpointed::Saved
                | Checkpointed::Unchanged
                | Checkpointed::NotMade
                | Checkpointed::Refused => None,
                Checkpointed::Away(reason) => Some(reason),
                Checkpointed::Fenced => self.fence(slot, live),
                Checkpointed::Lost(reason) => {
                    self.lose(slot, live, reason);
                    None
                }
            });
        }
        **live = None;
        self.metrics().adjust(Gauge::LiveSessions, -1);
        self.metrics().count(Counter::Evictions { reason: why }, 1);
        self.forget_session(&slot.key);
        Evicted {
            left: true,
            store_away: self.release(slot),
        }
    }

    /// The earliest wall-clock moment, in milliseconds since the Unix epoch,
    /// at which [`Self::due`], [`Self::expire`], [`Self::renew_leases`] or
    /// [`Self::evict_idle`] has work; `None` when none of them will. A
    /// session being run is left out: its run reports what it leaves.
    pub fn next_wake_ms(&self) -> Option<u64> {
        let mut next = self.next_due_ms();
        let mut at = |moment: u64| next = Some(next.map_or(moment, |n| n.min(moment)));
        for slot in self.slots() {
            if let Some(renewal) = hold(&slot.lease).next_renewal_ms(self.config.renew_every_ms) {
                at(renewal);
            }
            let Some(live) = try_hold(&slot.live) else {
                continue;
            };
            let Some(session) = live.as_ref() else {
                continue;
            };
            // The session [`Self::evict_idle`] would let go of, and no other: a moment named for one
            // it keeps (an entry of a followed journal that waits, docs/adr/0243, D5; a call that
            // runs, D1) would wake the host again and again once it passed.
            if self.is_quiet(&slot, session) {
                at(session.last_active_ms.saturating_add(self.sessions.idle_ms));
            }
            if let Some(lapse) = session.readers_until {
                at(lapse);
            }
        }
        next
    }

    /// The earliest moment, as [`Self::next_wake_ms`] counts it, at which
    /// [`Self::due`] or [`Self::expire`] has work: the one a host waits for
    /// that renews its leases and lets its idle sessions go on threads apart
    /// from the one it wakes what came due on. Of the sessions out of memory,
    /// one another process leases counts from when its lease runs out:
    /// `checkpoint::next_wake`, the first due of the whole store, would wake
    /// this process again and again for a session it may not serve.
    pub fn next_due_ms(&self) -> Option<u64> {
        // Read before the last moment is found: the store is asked only for what comes sooner.
        let next: Cell<Option<u64>> = Cell::new(None);
        let at = |moment: u64| next.set(Some(next.get().map_or(moment, |n| n.min(moment))));
        for slot in self.slots() {
            let Some(live) = try_hold(&slot.live) else {
                continue;
            };
            if let Some(due) = live.as_ref().and_then(|session| session.earliest_due) {
                at(due);
            }
        }
        // The one session nobody started is due now, or once the lease on its key runs out.
        if self.to_start.load(Ordering::SeqCst) && !hold(&self.table).contains_key("") {
            let leased_until = lock(&self.deferred).get(&self.store.indexed("")).copied();
            at(leased_until.unwrap_or(checkpoint::DUE_AT_ONCE));
        }
        // What comes due past the first moment found is not what the host waits for.
        match self.listed_due(next.get().unwrap_or(LATEST_MOMENT), self.wall_now()) {
            Ok(listed) => {
                let table = hold(&self.table);
                let in_memory: BTreeSet<&str> =
                    table.values().map(|slot| slot.indexed.as_str()).collect();
                let deferred = lock(&self.deferred);
                let first = listed
                    .iter()
                    .filter(|listed| !in_memory.contains(listed.key.as_str()))
                    .map(|listed| {
                        deferred
                            .get(&listed.key)
                            .map_or(listed.due, |until| listed.due.max(*until))
                    })
                    .min();
                if let Some(first) = first {
                    at(first);
                }
            }
            Err(failure) => self.error(PoolError::Store { key: None, failure }),
        }
        // docs/adr/0109, D10: an outbox entry read in this process expires at
        // its moment, which [`Self::expire`] then acts on.
        if let Some(expiry) = self
            .outboxes
            .as_ref()
            .and_then(|outboxes| outboxes.next_expiry_ms())
        {
            at(expiry);
        }
        next.get()
    }

    /// What went wrong that only the host can act on, in the order it arose.
    pub fn take_errors(&self) -> Vec<PoolError> {
        core::mem::take(&mut *lock(&self.errors))
    }

    /// The session `envelope` is for, or why it names none.
    fn place(&self, peer: &str, envelope: &Envelope<'_>) -> Result<String, Unplaced> {
        if envelope.pattern == PatternKind::RpcReply {
            let wire_id: Option<[u8; 16]> = envelope.invoke_id.map(Into::into);
            return wire_id
                .and_then(|wire_id| lock(&self.replies).get(&wire_id).cloned())
                .ok_or(Unplaced::Reply);
        }
        self.key_of(peer, envelope)
            .map_err(|reason| Unplaced::Unkeyed {
                event: envelope.event_type.to_string(),
                request: request_of(envelope),
                reason,
            })
    }

    /// The key `envelope`, which arrived on `peer`'s link, names, or why it
    /// names none.
    fn key_of(&self, peer: &str, envelope: &Envelope<'_>) -> Result<String, String> {
        key::key_of(
            self.sessions.key_from,
            self.sessions.max_key_bytes,
            peer,
            envelope,
        )
    }

    /// The position of the journals the machine follows that `envelope` carries in the field
    /// `sessions.position_from` names (docs/adr/0116, D5): `None` for a pool that names none, or
    /// an envelope whose data has no such field or holds `null` in it; or why it carries none the
    /// pool can read. A machine that names one is pooled with the journal it is a position of
    /// ([`StorePart::Journal`]).
    fn position_of(&self, envelope: &Envelope<'_>) -> Result<Option<AskedAt<'_>>, String> {
        let (Some(field), Some(journal)) = (self.sessions.position_from, self.journal.as_deref())
        else {
            return Ok(None);
        };
        let text = payload_text(envelope).map_err(|codec| {
            alloc::format!("its data is in the {codec} codec, which the pool does not read")
        })?;
        if text.is_empty() {
            return Ok(None);
        }
        let position = position_in(&text, field)?;
        Ok(position.map(|position| AskedAt { position, journal }))
    }

    /// What an envelope asked at `asked`, a position of the journals the machine follows, waits for
    /// (docs/adr/0116, D5): nothing when it carries none, or one the reader's mark has passed; the
    /// position, when it is at or below the journal's horizon, which the reader reaches. Refused
    /// when it is above the horizon: nothing at or below the horizon can still become visible, so
    /// a position above it was told by no answer, and the reader would never pass it; and when the
    /// store did not answer its horizon.
    fn waits_for(&self, asked: Option<AskedAt<'_>>) -> Result<Option<u64>, Refusal> {
        let Some(AskedAt { position, journal }) =
            asked.filter(|asked| asked.position > self.read_mark())
        else {
            return Ok(None);
        };
        // The horizon, which every read answers: past the last position there is, no entry.
        match journal.after(u64::MAX, 0) {
            Ok(page) if position <= page.horizon => Ok(Some(position)),
            Ok(page) => Err(Refusal::new(
                RpcStatus::InvalidArgument,
                alloc::format!(
                    "it carries the position {position} of the journals the machine follows, \
                     above the journal's horizon, {}, which no answer told",
                    page.horizon
                ),
            )),
            Err(failure) => Err(Refusal {
                store_away: self.away(None, failure).is_some(),
                ..Refusal::unavailable("the journal's horizon could not be read".to_string())
            }),
        }
    }

    /// The reader's mark as the store last kept it (docs/adr/0116, D5).
    fn read_mark(&self) -> u64 {
        self.read_mark.load(Ordering::SeqCst)
    }

    /// The reader's mark kept in the store is `mark` (docs/adr/0116, D5): the keys of the sessions
    /// whose envelopes waited for a position at or below it, which the host runs.
    fn passed(&self, mark: u64) -> Vec<String> {
        self.read_mark.fetch_max(mark, Ordering::SeqCst);
        let mut awaiting = hold(&self.awaiting);
        let above = awaiting.split_off(&(mark.saturating_add(1), String::new()));
        core::mem::replace(&mut *awaiting, above)
            .into_iter()
            .map(|(_, key)| key)
            .collect()
    }

    /// Put the envelope `input` in the inbox of the session `key`, which the
    /// table holds from now on if it did not, within the pool's bounds
    /// (docs/adr/0109, D1): past `max_inbox` envelopes in its inbox it is
    /// refused, and a key the table does not hold while it holds `max_live`
    /// is refused unless a session can be saved and dropped to make room. A
    /// refused input comes back with the bound it met, or, when the store was
    /// away as another session was to be saved, with that: whoever sent it
    /// waited one of the store's bounds, and a run of its own session would
    /// wait another (docs/adr/0248, D4).
    fn post_bounded(&self, key: &str, input: Input) -> Posted {
        let input = match self.try_post(key, input) {
            Ok(()) => return Posted::Waits,
            Err((input, full @ Unposted::Full(Full::Live))) => match self.make_room() {
                Room::Made => input,
                Room::Full => return Posted::TurnedAway(input, full),
                Room::StoreAway(reason) => {
                    return Posted::TurnedAway(input, Unposted::StoreAway(reason));
                }
            },
            Err((input, why)) => return Posted::TurnedAway(input, why),
        };
        match self.try_post(key, input) {
            Ok(()) => Posted::Waits,
            Err((input, why)) => Posted::TurnedAway(input, why),
        }
    }

    /// [`Self::post_bounded`] without making room.
    fn try_post(&self, key: &str, input: Input) -> Result<(), (Input, Unposted)> {
        self.try_post_in(&mut hold(&self.table), key, input)
    }

    /// [`Self::try_post`] in `table`, the pool's table locked.
    fn try_post_in(
        &self,
        table: &mut Table<F::Machine, T, E>,
        key: &str,
        input: Input,
    ) -> Result<(), (Input, Unposted)> {
        if !self.lets_wait(table, key, &input) {
            return Err((input, Unposted::ReadsWaiting));
        }
        self.post_in(table, key, input)
            .map(|_| ())
            .map_err(|(input, full)| (input, Unposted::Full(full)))
    }

    /// Whether `input` may wait in the inbox of the session `key` in `table`, the pool's table
    /// locked, beside what waits there: a request for a page does while fewer of its sender's wait
    /// than the deployment lets wait (docs/adr/0194, A7), of no more viewers than a session keeps,
    /// and what its inbox would not hold back, or any other input, always.
    fn lets_wait(&self, table: &Table<F::Machine, T, E>, key: &str, input: &Input) -> bool {
        let Input::Page(asked) = input else {
            return true;
        };
        let Some(readable) = self.sessions.readable(&asked.request.event) else {
            return true;
        };
        let (Some(most), Some(slot)) = (readable.waiting_reads, table.get(key)) else {
            return true;
        };
        let inbox = hold(&slot.inbox);
        let viewers = readable.viewers.map(|viewers| viewers.max_viewers);
        pages::waiting_like(inbox.queue.iter(), input, self.read_mark())
            .is_none_or(|waiting| waiting.admits_another(most, viewers))
    }

    /// Put `input`, an envelope or an entry of a followed journal, in the inbox of the session
    /// `key` in `table`, the pool's table locked, which holds the session from now on if it did
    /// not, as [`slot::admission`] admits it; answer the slot it was put in, or the bound it met with
    /// the input.
    fn post_in(
        &self,
        table: &mut Table<F::Machine, T, E>,
        key: &str,
        input: Input,
    ) -> Result<SharedSlot<F::Machine, T, E>, (Input, Full)> {
        // Read with the table held, as `Self::stop` sets it.
        let stopping = self.stopping.load(Ordering::SeqCst);
        let (live, max_live, max_inbox) =
            (table.len(), self.sessions.max_live, self.sessions.max_inbox);
        if let Some(slot) = table.get(key) {
            let mut inbox = hold(&slot.inbox);
            return match slot::admission(stopping, Some(inbox.door), live, max_live, max_inbox) {
                Ok(door) => {
                    inbox.admitted(door, input);
                    Ok(sync::Arc::clone(slot))
                }
                Err(full) => Err((input, full)),
            };
        }
        match slot::admission(stopping, None, live, max_live, max_inbox) {
            Ok(door) => {
                let slot = self.new_slot(key, self.store.indexed(key));
                hold(&slot.inbox).admitted(door, input);
                table.insert(key.to_string(), sync::Arc::clone(&slot));
                Ok(slot)
            }
            Err(full) => Err((input, full)),
        }
    }

    /// A slot for the session `key`, which the store indexes as `indexed`, under a serial of its
    /// own, so that a slot made for a key that left the table is never taken for the one it left.
    fn new_slot(&self, key: &str, indexed: String) -> SharedSlot<F::Machine, T, E> {
        sync::Arc::new(Slot::new(key, self.new_serial(), indexed))
    }

    /// A serial the pool gave nothing else: the count of those given, raised by one in a single
    /// atomic step, so that two given at once are never one. It only rises, and a `u64` does not
    /// wrap at any rate a pool gives them, so none is given again.
    fn new_serial(&self) -> u64 {
        self.serials.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Save and drop the session that has gone longest without an event and
    /// holds nothing pending, to make room for another (docs/adr/0109, D1); a
    /// session being run is not a candidate. One the store refuses stays, and
    /// the next is tried. The first save the store was away for ends it, since
    /// the next would wait as long again, and the next call goes on after that
    /// session (docs/adr/0248, D4): so a caller waits for the store once.
    fn make_room(&self) -> Room {
        let now = self.wall_now();
        // Each quiet session's slot, with when it last had an event.
        let mut quiet = Vec::new();
        for slot in self.slots() {
            let Some(live) = try_hold(&slot.live) else {
                continue;
            };
            if let Some(session) = live
                .as_ref()
                .filter(|session| self.is_quiet(&slot, session))
            {
                quiet.push((session.last_active_ms, sync::Arc::clone(&slot)));
            }
        }
        quiet.sort_by(|(since, slot), (other_since, other)| {
            (since, &slot.key).cmp(&(other_since, &other.key))
        });
        let last = lock(&self.left_off).room.clone();
        let tried = |(since, slot): &(u64, SharedSlot<F::Machine, T, E>)| {
            last.as_ref()
                .is_some_and(|(last_since, last)| (since, &slot.key) <= (last_since, last))
        };
        let mut room = Room::Full;
        let mut left_off = None;
        for (since, slot) in resumed(quiet, tried) {
            let Some(mut live) = try_hold(&slot.live) else {
                continue;
            };
            let still_quiet = live
                .as_ref()
                .is_some_and(|session| self.is_quiet(&slot, session));
            if !still_quiet {
                continue;
            }
            let became = self.evict(&slot, &mut live, now, Eviction::MaxLive);
            // A session that left as the store went away made room, and what is to come in would
            // wait for the store again: it is answered now, and the one after it finds the room.
            if let Some(reason) = became.store_away {
                left_off = Some((since, slot.key.clone()));
                room = Room::StoreAway(reason);
                break;
            }
            if became.left {
                room = Room::Made;
                break;
            }
        }
        lock(&self.left_off).room = left_off;
        room
    }

    /// Whether `session` holds nothing a later call acts on: its inbox is
    /// empty, its endpoint is quiet ([`Endpoint::is_quiet`]), no call of a
    /// seam that waits runs whose answer only its machine would take
    /// ([`SessionMachine::runs_seam_calls`]), and none it gave up is still in
    /// hand, whose request only this tenure deletes
    /// ([`Tenure::has_one_in_hand`]).
    fn is_quiet(&self, slot: &Slot<F::Machine, T, E>, session: &Live<F::Machine, T, E>) -> bool {
        hold(&slot.inbox).is_empty()
            && lock(&session.endpoint).is_quiet()
            && !session.machine.runs_seam_calls()
            && !session.tenure.has_one_in_hand()
    }

    /// Tell what became of `input`, an envelope for `key` that no session
    /// took in, for `why`. For a host that reads the receipt it is lost, and
    /// its binding refuses it to its sender, who carries it again; otherwise a
    /// request is answered `Unavailable`, and anything else is dropped and
    /// told to the host. A request for a page of a session nobody began is
    /// refused for good, and answered so in both cases. One shed at a bound of the pool
    /// (docs/adr/0109, D1) is counted as shed there (D16) either way. One the
    /// store was away for is answered with the store's reason, as a load the
    /// store failed is, and counts as no shed: the pool may have had room
    /// (docs/adr/0248, D4).
    fn turn_away(&self, key: &str, input: Input, why: Unposted) {
        let Some(untaken) = Untaken::of(input) else {
            return;
        };
        let refusal = why.refusal(&self.sessions);
        match why.shed() {
            Some(reason) => {
                self.metrics().count(Counter::PoolSheds { reason }, 1);
                self.answer_untaken(untaken, &refusal, |event, reason| PoolError::Shed {
                    key: key.to_string(),
                    event,
                    reason,
                });
            }
            None => self.drop_untaken(key, untaken, &refusal),
        }
    }

    /// Answer `untaken`, an input for `key` no session took in, with `refusal` when it is a
    /// request that does not come again by itself ([`Refusal::comes_again`]); anything else is
    /// dropped, told to the host and lost.
    fn drop_untaken(&self, key: &str, untaken: Untaken, refusal: &Refusal) {
        self.answer_untaken(untaken, refusal, |event, reason| PoolError::Dropped {
            key: key.to_string(),
            event,
            reason,
        });
    }

    /// [`Self::drop_untaken`], telling the host what `told` makes of the event and the reason.
    fn answer_untaken(
        &self,
        untaken: Untaken,
        refusal: &Refusal,
        told: impl FnOnce(String, String) -> PoolError,
    ) {
        let Untaken {
            peer,
            under,
            receipt,
            event,
            request,
        } = untaken;
        match request.filter(|_| !refusal.comes_again(&receipt)) {
            Some(request) => self.refuse(&peer, under, &request, refusal, &receipt),
            None => {
                self.error(told(event, refusal.reason.clone()));
                receipt.turn_away();
            }
        }
    }

    /// Put an input made by `input` in every session's inbox, and answer their
    /// keys.
    fn broadcast(&self, input: impl Fn() -> Input) -> Vec<String> {
        let table = hold(&self.table);
        // A stopping pool admits nothing: its sessions are being saved as they
        // stand. Read with the table held, as `Self::stop` sets it.
        if self.stopping.load(Ordering::SeqCst) {
            return Vec::new();
        }
        for slot in table.values() {
            hold(&slot.inbox).tell(input());
        }
        table.keys().cloned().collect()
    }

    /// Expire the outboxes of the pool's durable clients (docs/adr/0109, D10): each entry older
    /// than its binding's `retain_ms` is deleted by the store, which notes it, in the same
    /// transaction, for the session that sent it; each is told to the host
    /// ([`PoolError::OutboxExpired`]). A sender in memory reads its notes at its next run, and the
    /// keys answered are those sessions, to run; one out of memory was made due at once by the
    /// store, and is loaded by [`Self::due`]. The host calls this on its clock loop's schedule
    /// (`Self::next_wake_ms` counts the expiries of the outboxes read in this process).
    ///
    /// The clients are asked for in the order of their names. The pass ends at the first the store
    /// was away for, since the next would wait as long again, and the next pass goes on after that
    /// client; one whose outbox the store refuses does not end it (docs/adr/0248, D4).
    pub fn expire(&self) -> Vec<String> {
        let Some(outboxes) = self.outboxes.as_ref() else {
            return Vec::new();
        };
        let now = self.wall_now();
        let mut clients = outboxes.clients();
        clients.sort_unstable();
        let last = lock(&self.left_off).client.clone();
        let tried = |client: &String| last.as_ref().is_some_and(|last| client <= last);
        let mut senders = BTreeSet::new();
        let mut left_off = None;
        for client in resumed(clients, tried) {
            match outboxes.expire(&client, now, WAKE_BATCH) {
                Ok(expiry) => self.expired(expiry.expired, &mut senders),
                Err(failure) => {
                    if self.away(None, failure).is_some() {
                        left_off = Some(client);
                        break;
                    }
                }
            }
        }
        lock(&self.left_off).client = left_off;
        self.tell_notes(senders)
    }

    /// Tell the host that the store failed, for the session `key` when it concerned one, and answer
    /// why it was away, when it was. What asks the store for one session or one client after another
    /// ends there, since the next call would wait as long; one the store refused concerns nothing
    /// but what was asked, and the next is asked for (docs/adr/0248, D4).
    fn away(&self, key: Option<&str>, failure: Failure) -> Option<String> {
        let away = match failure.kind() {
            FailureKind::Away => Some(failure.to_string()),
            FailureKind::Refused => None,
        };
        self.error(PoolError::Store {
            key: key.map(ToString::to_string),
            failure,
        });
        away
    }

    /// Tell the host each entry of `let_go`, which the store let go of an outbox
    /// ([`PoolError::OutboxExpired`]), and note the session that sent it among `senders`, which read
    /// their notes at their next run.
    fn expired(&self, let_go: Vec<Expired>, senders: &mut BTreeSet<String>) {
        for expired in let_go {
            if let Some(sender) = &expired.entry.sender {
                senders.insert(sender.clone());
            }
            self.error(PoolError::OutboxExpired {
                client: expired.client,
                number: expired.entry.number,
                at_ms: expired.entry.at_ms,
                sender: expired.entry.sender,
            });
        }
    }

    /// Queue the reading of their notes for each of `senders` in memory, and answer their keys,
    /// the sessions to run; one out of memory was made due by the store. A stopping pool tells
    /// none: the store keeps each note, which the session reads when it is next loaded.
    fn tell_notes(&self, senders: BTreeSet<String>) -> Vec<String> {
        self.tell_sessions(senders, || Input::Notes)
    }

    /// Stop the pool in order (docs/adr/0109, D10): admit nothing from now on (what arrives is
    /// shed, [`Fate::Lost`] for a host that reads receipts, `RpcStatus::Unavailable` for a
    /// request it does not), run what each session's inbox holds to completion, then save every
    /// session in memory as a clean checkpoint (SCE_MESH.md section 10.11: its endpoint takes
    /// nothing in after it, so its restore raises no `restored`), drop it and release its lease.
    /// Sessions are saved many in one transaction, and their leases released in the next. One
    /// another thread is in the middle of a run of is waited for, and holds up no other.
    ///
    /// `deadline` is read before each run and before each transaction of saves (docs/adr/0248,
    /// D6): what the store was asked for before it is waited for, and nothing is asked for after
    /// it but to release the leases of the sessions saved last. A store that is away ends the runs,
    /// and then the saves, after one wait each. The report names each session not saved and why,
    /// and each such session restores from its last durable checkpoint with `restored`, as after a
    /// crash.
    ///
    /// The host stops its binding's server first (`HttpsServer::stop`), so that no exchange is
    /// taken in while the sessions are saved, and catches the signal that asks it to stop
    /// (docs/SCE_SERVER_DEPLOY.md, section 4).
    pub fn stop(&self, deadline: Instant) -> StopReport {
        self.stop_while(&|| Instant::now() < deadline)
    }

    /// [`Self::stop`], whose deadline is not over for as long as `in_time` answers true.
    fn stop_while(&self, in_time: &dyn Fn() -> bool) -> StopReport {
        {
            // Set with the table held, as every admit reads it: an admit that
            // found the pool running put its input in an inbox before the
            // inboxes below are read, and one after it is refused.
            let _table = hold(&self.table);
            self.stopping.store(true, Ordering::SeqCst);
        }
        self.drain(in_time);
        let report = self.save_all(in_time);
        // docs/adr/0109, D16: the stop has ended, which `health` reports as stopped.
        self.stopped.store(true, Ordering::SeqCst);
        report
    }

    /// Run what the inboxes hold to completion, while `in_time`. A session another thread runs is
    /// left to it, and run here for what its run leaves. The first run the store was away for is
    /// the last (docs/adr/0248, D4).
    fn drain(&self, in_time: &dyn Fn() -> bool) {
        loop {
            let (mut ran, mut running) = (false, false);
            for slot in self.slots() {
                let Some(mut live) = try_hold(&slot.live) else {
                    running |= self.has_work(&slot, None);
                    continue;
                };
                if !self.has_work(&slot, live.as_ref()) {
                    continue;
                }
                if !in_time() || self.run_held(&slot, &mut live, in_time) == Ran::StoreAway {
                    return;
                }
                ran = true;
            }
            if ran {
                continue;
            }
            if !running || !in_time() {
                return;
            }
            sync::pause();
        }
    }

    /// Whether `slot`'s inbox holds an input a run of its session would take, `session` being that
    /// session, or `None` when it is not loaded or another thread runs it.
    ///
    /// docs/adr/0116, D5: an envelope that waits for a reader a stopping pool no longer runs is not
    /// run for; it is answered as the session ends. docs/adr/0243, D5: nor is an entry the
    /// configuration of a session in memory does not take, which the reader of the next process
    /// hands again. The session is held before its inbox, in the order a run holds them.
    fn has_work(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: Option<&Live<F::Machine, T, E>>,
    ) -> bool {
        hold(&slot.inbox)
            .takeable(self.read_mark(), |journal| {
                session.is_none_or(|session| session.machine.takes(journal))
            })
            .is_some()
    }

    /// Save every session the table holds and let go of it (docs/adr/0248, D6), up to
    /// [`SAVED_TOGETHER`] in one transaction and those no thread runs before those one does, while
    /// `in_time` and until the store is away. What is not saved by then is let go of unsaved.
    fn save_all(&self, in_time: &dyn Fn() -> bool) -> StopReport {
        let slots = self.slots();
        let mut report = StopReport::default();
        let mut left: VecDeque<&SharedSlot<F::Machine, T, E>> = slots.iter().collect();
        // Why no session is saved any more, once none is.
        let mut ended: Option<String> = None;
        while !left.is_empty() {
            if ended.is_none() && !in_time() {
                ended = Some(staging::OUT_OF_TIME.to_string());
            }
            let mut together = Vec::new();
            let mut running = VecDeque::new();
            while together.len() < SAVED_TOGETHER {
                let Some(slot) = left.pop_front() else {
                    break;
                };
                let Some(mut live) = try_hold(&slot.live) else {
                    running.push_back(slot);
                    continue;
                };
                match (live.take(), &ended) {
                    // docs/adr/0116, D5: a session never loaded whose envelopes all wait for the
                    // reader: what its inbox holds is answered, and its senders carry it again.
                    (None, _) => self.abandon(slot, &Refusal::unavailable(STOPPED.to_string())),
                    (Some(session), None) => together.push(StoppingSession {
                        slot,
                        live,
                        session,
                    }),
                    (Some(session), Some(reason)) => {
                        *live = Some(session);
                        self.lose(slot, &mut live, STOPPED.to_string());
                        report.not_saved.push((slot.key.clone(), reason.clone()));
                    }
                }
            }
            left.append(&mut running);
            if !together.is_empty() {
                ended = self.save_together(together, &mut report, in_time);
            } else if ended.is_some() {
                // Only those another thread runs are left.
                for slot in left.drain(..) {
                    let reason = "a run of it was still going when the stop ended".to_string();
                    report.not_saved.push((slot.key.clone(), reason));
                }
            } else if !left.is_empty() {
                sync::pause();
            }
        }
        report
    }

    /// Save each session of `stopping` in one transaction, let go of each, saved or not, and give
    /// back in one more the leases of those the store answered for (docs/adr/0248, D6). Answers why
    /// the store was away, when it was, or that the rows of a session were still being put in it
    /// when `in_time` was over: it is then asked for nothing more, and the leases run out.
    ///
    /// Each session's lock is held until its inbox is closed, so that a run that waits for it does
    /// not load the session again under the lease that was given back.
    fn save_together(
        &self,
        stopping: Vec<StoppingSession<'_, F::Machine, T, E>>,
        report: &mut StopReport,
        in_time: &dyn Fn() -> bool,
    ) -> Option<String> {
        let now = self.wall_now();
        let mut away: Option<String> = None;
        let mut writes = Vec::with_capacity(stopping.len());
        let mut sealed = Vec::with_capacity(stopping.len());
        for mut stopping in stopping {
            let made = match &away {
                Some(reason) => Err(Checkpointed::Away(reason.clone())),
                None => self.seal(
                    stopping.slot,
                    &mut stopping.session,
                    now,
                    Take::Clean,
                    in_time,
                ),
            };
            let made = match made {
                Ok((checkpoint, write)) => {
                    writes.push((stopping.slot.key.clone(), write));
                    Ok(checkpoint)
                }
                Err(became) => {
                    if let Checkpointed::Away(reason) = &became {
                        away = Some(reason.clone());
                    }
                    Err(became)
                }
            };
            sealed.push((stopping, made));
        }
        // None is written when the store was away for what one of them read.
        let mut answers = if away.is_none() {
            self.committer.write_together(writes).into_iter()
        } else {
            Vec::new().into_iter()
        };
        let mut let_go = Vec::with_capacity(sealed.len());
        let mut leases = Vec::with_capacity(sealed.len());
        for (stopping, made) in sealed {
            let StoppingSession {
                slot,
                live,
                mut session,
            } = stopping;
            let became = match made {
                Err(became) => became,
                Ok(checkpoint) => match answers.next() {
                    // One transaction, told to the host once.
                    Some(Err(WriteError::Failed(failure)))
                        if failure.kind() == FailureKind::Away =>
                    {
                        let reason = failure.to_string();
                        if away.is_none() {
                            away = self.away(None, failure);
                        }
                        Checkpointed::Away(reason)
                    }
                    Some(answer) => self.conclude(slot, &mut session, checkpoint, answer),
                    None => Checkpointed::Away(
                        away.clone()
                            .unwrap_or_else(|| "its write was not answered".to_string()),
                    ),
                },
            };
            let unsaved = match became {
                Checkpointed::Saved | Checkpointed::Unchanged => None,
                Checkpointed::NotMade => Some("its checkpoint could not be made".to_string()),
                Checkpointed::Refused => Some("the store refused its checkpoint".to_string()),
                Checkpointed::Fenced => {
                    Some("what its run was made under no longer stands".to_string())
                }
                Checkpointed::Away(reason) | Checkpointed::Lost(reason) => Some(reason),
            };
            self.metrics().adjust(Gauge::LiveSessions, -1);
            if unsaved.is_some() {
                self.let_go(slot, &mut session, LetGo::Stopped);
            }
            self.forget_session(&slot.key);
            if let Some(fence) = hold(&slot.lease).give_up() {
                leases.push(HeldLease {
                    key: &slot.key,
                    fence,
                });
            }
            let_go.push((slot, live, unsaved));
        }
        if away.is_none() && !leases.is_empty() {
            away = self.give_back(&leases);
        }
        // Out of the table; what its inbox still holds, when the runs ended before it was taken,
        // was never admitted, and its sender carries it again.
        for (slot, live, unsaved) in let_go {
            self.abandon(slot, &Refusal::unavailable(STOPPED.to_string()));
            drop(live);
            match unsaved {
                None => report.saved.push(slot.key.clone()),
                Some(reason) => report.not_saved.push((slot.key.clone(), reason)),
            }
        }
        away
    }

    /// Give up `leases` in one transaction. Answers why the store was away, when it was: the leases
    /// then run out by themselves.
    fn give_back(&self, leases: &[HeldLease<'_>]) -> Option<String> {
        let decided = match self.store.release_many(leases) {
            Ok(decided) => decided,
            Err(failure) => return self.away(None, failure),
        };
        for (lease, decided) in leases.iter().zip(decided) {
            match decided {
                // One that was taken over is not this process's to give up.
                Ok(()) | Err(LeaseError::Lost(_)) => {}
                Err(LeaseError::Failed(failure)) => self.error(PoolError::Store {
                    key: Some(lease.key.to_string()),
                    failure,
                }),
            }
        }
        None
    }

    /// Every session the table holds now.
    fn slots(&self) -> Vec<SharedSlot<F::Machine, T, E>> {
        hold(&self.table).values().cloned().collect()
    }

    /// Take `slot` out of the table when its inbox holds nothing, so that it
    /// is not loaded for nothing. True when it is out of the table, taken out
    /// now or before.
    fn retire_if_idle(&self, slot: &SharedSlot<F::Machine, T, E>) -> bool {
        let mut table = hold(&self.table);
        let retired = hold(&slot.inbox).retire();
        if retired {
            remove_slot(&mut table, slot);
        }
        retired
    }

    /// Take `slot`'s key's lease and build its session: restored from the
    /// store when it holds one, and otherwise started, where its inbox holds
    /// what begins one.
    fn load(&self, slot: &Slot<F::Machine, T, E>) -> Result<Live<F::Machine, T, E>, NotLoaded> {
        let key = slot.key.as_str();
        // Read before the store is asked: the term is counted from no later than its answer
        // counts it.
        let (now, monotonic) = self.clocks_now();
        let lease = match self
            .store
            .acquire(key, &self.config.owner, self.config.lease_ttl_ms, now)
        {
            Ok(lease) => lease,
            Err(AcquireError::Held(held)) => {
                lock(&self.deferred).insert(slot.indexed.clone(), held.expires_ms);
                let reason = alloc::format!("another process serves the session: {held}");
                self.error(PoolError::LeaseHeld {
                    key: key.to_string(),
                    held,
                });
                return Err(Refusal::unavailable(reason).into());
            }
            Err(AcquireError::Failed(failure)) => {
                return Err(self.store_failed(key, failure).into());
            }
        };
        lock(&self.deferred).remove(&slot.indexed);
        {
            let mut held = hold(&slot.lease);
            held.granted(lease.fence, now);
            held.asked_at(lease.fence, monotonic);
        }
        let built = self.build(slot, &Arc::new(Tenure::new(key, lease.fence)), now);
        // Started, restored, or refused for good: the one session is not to be started again by
        // itself. One refused for what passes is, and so is one nothing began.
        let to_start = match &built {
            Ok(_) => false,
            Err(NotLoaded::Refused(refusal)) => refusal.passes(),
            Err(NotLoaded::Unbegun) => true,
        };
        if !to_start {
            self.to_start.store(false, Ordering::SeqCst);
        }
        match &built {
            Ok(_) => self.metrics().count(Counter::Loads, 1),
            // Giving the lease up would wait for the store as long again: it is left to run out,
            // which keeps the key from no run of this process (docs/adr/0248, D2).
            Err(NotLoaded::Refused(refusal)) if refusal.store_away => {
                hold(&slot.lease).forget();
            }
            Err(_) => {
                self.release(slot);
            }
        }
        built
    }

    /// The session of `slot` held in `tenure` as its last durable checkpoint holds it, or a new
    /// one where the slot's inbox holds what begins one, at `now`.
    fn build(
        &self,
        slot: &Slot<F::Machine, T, E>,
        tenure: &Arc<Tenure>,
        now: u64,
    ) -> Result<Live<F::Machine, T, E>, NotLoaded> {
        let key = tenure.key();
        let not_built = |reason: String| {
            self.error(PoolError::NotBuilt {
                key: key.to_string(),
                reason: reason.clone(),
            });
            Refusal::new(RpcStatus::InternalError, reason)
        };
        let loaded = checkpoint::load(&*self.store, key).map_err(|error| match error {
            LoadError::Store(failure) => self.store_failed(key, failure),
            unreadable @ LoadError::Unreadable { .. } => not_built(unreadable.to_string()),
        })?;
        if loaded.is_none() && !hold(&slot.inbox).begins_a_session() {
            return Err(NotLoaded::Unbegun);
        }
        let endpoint = self.endpoint_for(key)?;
        if let Some(loaded) = &loaded {
            self.append_held(key, &loaded.checkpoint, now)?;
        }
        // docs/adr/0153, D3: every reference the machine passes is held to what its sessions have
        // grants of, from its first run on, and every one that crosses to or from another party to
        // what that party is given.
        let blobs = match &self.blob_side {
            Some(side) => {
                let checkpoint = loaded.as_ref().map(|loaded| &loaded.checkpoint);
                let ledger = Ledger::load(side, checkpoint, now)
                    .map_err(|failure| self.store_failed(key, failure))?;
                let ledger = Arc::new(ledger);
                let mut endpoint = lock(&endpoint);
                endpoint.open_blob_door(ledger.clone());
                endpoint.hold_blobs_by(ledger.clone());
                Some(ledger)
            }
            None => None,
        };
        let mut machine = match &loaded {
            Some(loaded) => self.restore(tenure, loaded, &endpoint, now),
            None => self.factory.start(tenure, &endpoint, now),
        }
        .map_err(not_built)?;
        // docs/adr/0243, D2: the cursors the checkpoint keeps are the ones its next calls read.
        if let Some(loaded) = &loaded {
            machine.restore_cursors(loaded.checkpoint.pulled.clone());
            // docs/adr/0116, "Amendment of 2026-12-25": and what `_x.position` reads is the
            // greatest position of what it says the session took in.
            if let Some(position) = loaded.checkpoint.followed.values().copied().max() {
                machine.restore_position(position);
            }
        }
        // docs/adr/0243, D6: a call made for an entry is named by the store the journal is in, the
        // machine and the position of the entry the session took last, which its checkpoint keeps.
        if !machine.carries().is_empty() {
            if let Some(journal) = &self.journal {
                let store = journal
                    .store_identity()
                    .map_err(|failure| self.store_failed(key, failure))?;
                machine.follow(Follower {
                    store,
                    machine: self.machine.name.to_string(),
                    taken: loaded
                        .as_ref()
                        .map(|loaded| loaded.checkpoint.followed.clone())
                        .unwrap_or_default(),
                });
            }
        }
        // docs/adr/0109, D16: a restore from a checkpoint that is not clean is the one that
        // raises `restored` (SCE_MESH.md section 16.7 row 17).
        if let Some(loaded) = &loaded {
            let checkpoint = if loaded.checkpoint.clean {
                RestoredFrom::Clean
            } else {
                RestoredFrom::NotClean
            };
            self.metrics().count(Counter::Restores { checkpoint }, 1);
        }
        // docs/adr/0113, D4 and D6, amended 2026-12-09: what the checkpoint binds is checked
        // against the store before the session takes anything in.
        let unbound = self.unbind_ended(key, &mut lock(&endpoint), now)?;
        let (version, sequence, earliest_due) = loaded.as_ref().map_or((0, 0, None), |loaded| {
            (
                loaded.version,
                loaded.checkpoint.sequence,
                // The restore just released what the endpoint held.
                loaded.checkpoint.state.earliest_due(),
            )
        });
        // docs/adr/0109, D10: what an expiry noted for the session is told
        // its machine now, and taken by the write that keeps what it made of it.
        let notes_through = self.raise_notes(key, &mut lock(&endpoint), 0);
        Ok(Live {
            machine,
            endpoint,
            tenure: Arc::clone(tenure),
            version,
            sequence,
            earliest_due,
            last_active_ms: now,
            readers_until: None,
            // A machine just started ran its initial macrostep, which no
            // checkpoint holds yet; one told of notes is to be saved with them
            // taken; one that unbound an ended instance, without it.
            dirty: loaded.is_none() || notes_through > 0 || unbound,
            // The store holds what was loaded, and the restore moved it on from there.
            kept: None,
            held_tables: loaded
                .as_ref()
                .map(|loaded| loaded.tables.clone())
                .unwrap_or_default(),
            bound: loaded
                .as_ref()
                .map(|loaded| loaded.bound.clone())
                .unwrap_or_default(),
            unsaved: Vec::new(),
            provisional: loaded.is_none(),
            notes_through,
            noted: false,
            facts: Vec::new(),
            observed: Vec::new(),
            revoked: Vec::new(),
            left: Vec::new(),
            followed: loaded
                .as_ref()
                .map(|loaded| loaded.checkpoint.followed.clone())
                .unwrap_or_default(),
            queues: loaded
                .as_ref()
                .map(|loaded| loaded.checkpoint.queues.clone())
                .unwrap_or_default(),
            under: BTreeSet::new(),
            published: BTreeMap::new(),
            blobs,
        })
    }

    /// Append to the durable clients' outboxes what `checkpoint`, the last durable checkpoint of
    /// the session `key`, holds for them unreleased (docs/adr/0109, D10): one a build that kept
    /// no outbox for the client wrote, which the restore releases. The pool writes no such
    /// checkpoint, since the write that makes one durable appends what it holds for a durable
    /// client; so a restore after a binding became durable loses nothing the checkpoint held.
    fn append_held(&self, key: &str, checkpoint: &Checkpoint, now: u64) -> Result<(), Refusal> {
        let Some(outboxes) = &self.outboxes else {
            return Ok(());
        };
        let held: Vec<&Unreleased> = checkpoint
            .endpoints
            .iter()
            .flat_map(|section| section.router.unreleased.iter())
            .filter(|unreleased| outboxes.keeps(&unreleased.peer))
            .collect();
        if held.is_empty() {
            return Ok(());
        }
        let incarnation = self.incarnation();
        // docs/adr/0153, D4: its entry holds what the client's own grant still holds of it.
        let named: Vec<Vec<Address>> = match &self.blob_side {
            Some(side) => held
                .iter()
                .map(|sent| side.standing(&sent.peer, &sent.envelope, now))
                .collect::<Result<_, Failure>>()
                .map_err(|failure| self.store_failed(key, failure))?,
            None => held.iter().map(|_| Vec::new()).collect(),
        };
        let appends = self.appends_of(key, &incarnation, held.iter().copied(), &named);
        match self.store.append(&appends, now) {
            Ok(appended) => {
                // The load reads the notes this can have written (`Self::raise_notes`).
                let given = held.iter().copied().map(given_of);
                self.given(outboxes, &appended, given, now, Some(key), false);
                Ok(())
            }
            Err(failure) => Err(self.store_failed(key, failure)),
        }
    }

    /// What `sent`, envelopes of the session `key` for durable clients, appends to their outboxes,
    /// each with the blobs of `blobs` it names.
    fn appends_of<'a>(
        &self,
        key: &'a str,
        incarnation: &'a str,
        sent: impl IntoIterator<Item = &'a Unreleased>,
        blobs: &'a [Vec<Address>],
    ) -> Vec<Append<'a>> {
        sent.into_iter()
            .zip(blobs)
            .map(|(unreleased, blobs)| Append {
                client: &unreleased.peer,
                incarnation,
                sender: Some(key),
                under: unreleased.under,
                addressed: self.addressee(unreleased),
                envelope: &unreleased.envelope,
                blobs,
            })
            .collect()
    }

    /// The refusal of a load of the session `key` the store failed, told to the host.
    fn store_failed(&self, key: &str, failure: Failure) -> Refusal {
        let reason = failure.to_string();
        Refusal {
            store_away: self.away(Some(key), failure).is_some(),
            ..Refusal::unavailable(reason)
        }
    }

    /// Unbind each instance the restored router of the session `key` binds whose member the store
    /// no longer holds at `now` (docs/adr/0113, D4 and D6, amended 2026-12-09): one the store
    /// holds no member of, or holds one whose end is at or before `now`, is unbound as
    /// [`Input::EndMember`] unbinds it, and the session holds each other ([`Self::hold_bound`]), its
    /// router told the standing of its member: what the checkpoint holds for an incarnation that
    /// ended while the session was out of memory is given to no other (docs/adr/0116, D1).
    /// True when one was unbound, which the session's next write keeps.
    fn unbind_ended(
        &self,
        key: &str,
        endpoint: &mut Endpoint<SessionTransport<T>, E>,
        now: u64,
    ) -> Result<bool, Refusal> {
        let Some(members) = &self.members else {
            return Ok(false);
        };
        let mut standing = Vec::new();
        let mut unbound = false;
        for instance in endpoint.take_bound() {
            let held = members
                .membership(&instance)
                .map_err(|failure| self.store_failed(key, failure))?;
            match held.member.filter(|member| member.ends_ms() > now) {
                Some(member) => {
                    endpoint.stand(
                        &instance,
                        Standing {
                            incarnation: member.incarnation,
                            mark: member.mark,
                            behind: member.behind(),
                        },
                    );
                    standing.push(instance);
                }
                None => {
                    endpoint.remove_peer(&instance);
                    unbound = true;
                }
            }
        }
        self.hold_bound(key, endpoint, standing);
        Ok(unbound)
    }

    /// Tell the machine of the session `key`, through `endpoint`, each note an expiry wrote for
    /// it above `told` (docs/adr/0109, D10): an envelope it sent a client that the client never
    /// acknowledged within the binding's `retain_ms`, raised as SCE_MESH.md section 16.7 row 15.
    /// Answers the last note told, which the session's next write takes.
    fn raise_notes(
        &self,
        key: &str,
        endpoint: &mut Endpoint<SessionTransport<T>, E>,
        told: u64,
    ) -> u64 {
        let Some(outboxes) = &self.outboxes else {
            return told;
        };
        let notes = match self.store.notes(key) {
            Ok(notes) => notes,
            Err(failure) => {
                self.error(PoolError::Store {
                    key: Some(key.to_string()),
                    failure,
                });
                return told;
            }
        };
        let now = self.wall_now();
        let mut last = told;
        for note in notes.into_iter().filter(|note| note.id > told) {
            let retain_ms = outboxes.retain_ms(&note.client).unwrap_or(0);
            endpoint.outbox_expired(&note.client, now.saturating_sub(note.at_ms), retain_ms);
            last = last.max(note.id);
        }
        last
    }

    /// What a checkpoint of the session `key` whose machine saved `state` writes of each value
    /// the sessions publish (docs/adr/0152, D2; [`values::writing`]), or why none can be written.
    fn plan_values(
        &self,
        key: &str,
        session: &Live<F::Machine, T, E>,
        state: &SavedState,
    ) -> Result<Vec<Planned>, Unplanned> {
        let Some(published) = &self.values else {
            return Ok(Vec::new());
        };
        self.sessions
            .subscribable
            .iter()
            .map(|value| {
                let in_transit = |held: &str| {
                    let ledger = session.blobs.as_ref()?;
                    ledger.published(&state.session_id, value.value, held)
                };
                let (row, blobs) = values::row_of(state, value, &in_transit)
                    .map_err(Unplanned::NoValue)?
                    .map_or((None, Vec::new()), |(row, blobs)| (Some(row), blobs));
                let held = || {
                    published
                        .store()
                        .changelog(
                            key,
                            Published {
                                value: value.value,
                                viewer: "",
                            },
                        )
                        .map(|head| head.is_some())
                };
                let writing = values::writing(session.published.get(value.value), held, &row)
                    .map_err(Unplanned::Unread)?;
                // docs/adr/0152, D2: a changelog started again has a generation never given
                // before, so a version of the one it replaces means nothing in it.
                let generation = if writing == Writing::Start {
                    lock(&self.environment).envelope_id()
                } else {
                    [0; 16]
                };
                Ok(Planned {
                    value: value.value,
                    row,
                    blobs,
                    writing,
                    generation,
                    markers: value.markers(),
                })
            })
            .collect()
    }

    /// The write that made the session `key`'s version `version` kept `planned`: the rows it
    /// kept are the ones its next checkpoint is measured against, and the server is told of each
    /// value it changed (docs/adr/0152, D5).
    fn published(
        &self,
        key: &str,
        session: &mut Live<F::Machine, T, E>,
        planned: Vec<Planned>,
        version: u64,
    ) {
        for plan in planned {
            if plan.writing != Writing::Nothing {
                if let Some(published) = &self.values {
                    published.changed(key, plan.value, version);
                }
            }
            session.published.insert(plan.value, plan.row);
        }
    }

    /// The incarnation a client's outbox numbers in when this pool's write is the one that opens
    /// it (SCE_MESH.md section 22.3): a fresh UUID of the environment, as 32 lowercase
    /// hexadecimal digits.
    fn incarnation(&self) -> String {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        let drawn = lock(&self.environment).envelope_id();
        let mut text = String::with_capacity(32);
        for byte in drawn {
            text.push(char::from(DIGITS[usize::from(byte >> 4)]));
            text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
        }
        text
    }

    /// Take out of `sections`, the endpoint sections of a checkpoint about to be written, what
    /// they hold unreleased for a durable client (docs/adr/0109, D10): the write appends it to
    /// the client's outbox, so the checkpoint holds nothing for it, and its restore releases
    /// nothing of it again.
    fn outbound(&self, sections: &mut [EndpointSection]) -> Vec<Unreleased> {
        let Some(outboxes) = &self.outboxes else {
            return Vec::new();
        };
        let mut outbound = Vec::new();
        for section in sections {
            let (held, kept): (Vec<Unreleased>, Vec<Unreleased>) =
                core::mem::take(&mut section.router.unreleased)
                    .into_iter()
                    .partition(|unreleased| outboxes.keeps(&unreleased.peer));
            section.router.unreleased = kept;
            outbound.extend(held);
        }
        outbound
    }

    /// Take out of `sections`, the endpoint sections of a checkpoint about to be written, the
    /// answers they hold for clients of the `http_api` door (docs/adr/0238, step 8, item 18): the
    /// exchange an answer goes back on ends with the process, so a restore has nobody to give it
    /// to. The endpoint holds it until the checkpoint is durable, as it holds every envelope.
    fn drop_answers(&self, sections: &mut [EndpointSection]) {
        let answered: Vec<&str> = self
            .machine
            .peers
            .iter()
            .filter(|peer| matches!(peer.link, PeerLink::HttpApi { .. }))
            .map(|peer| peer.name)
            .collect();
        if answered.is_empty() {
            return;
        }
        for section in sections {
            section
                .router
                .unreleased
                .retain(|unreleased| !answered.contains(&unreleased.peer.as_str()));
        }
    }

    /// The machine of the session `key` restored from `loaded` at `now`,
    /// and `endpoint`, the session's new endpoint, restored from the same
    /// checkpoint: what it held unreleased leaves, what it released for the
    /// machine and the machine had not applied is queued for it again, and,
    /// unless the checkpoint is clean, each peer it took envelopes from is
    /// told one may have been lost (SCE_MESH.md section 10.11).
    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        loaded: &Loaded,
        endpoint: &SessionEndpoint<T, E>,
        now: u64,
    ) -> Result<F::Machine, String> {
        let checkpoint = &loaded.checkpoint;
        let machine =
            self.factory
                .restore_rows(tenure, &checkpoint.state, &loaded.places, endpoint, now)?;
        lock(endpoint).restore(checkpoint).map_err(|error| {
            alloc::format!("the session's endpoint cannot be restored: {error}")
        })?;
        Ok(machine)
    }

    /// A session's own endpoint, on the pool's transport, checkpointing, told
    /// which peers are ready.
    fn endpoint_for(&self, key: &str) -> Result<SessionEndpoint<T, E>, Refusal> {
        let mut router = self.machine.router().map_err(|error| {
            Refusal::new(
                RpcStatus::InternalError,
                alloc::format!("the session's router cannot be built: {error:?}"),
            )
        })?;
        // A session is kept only as its checkpoint, so nothing it sends may
        // leave before a durable checkpoint holds it.
        router.enable_checkpoints();
        // docs/adr/0109, D10: what the session sends a durable client takes a
        // place in the client's outbox window, which every session shares.
        if let Some(outboxes) = &self.outboxes {
            let clients: Vec<String> = outboxes
                .bindings()
                .map(|(client, _)| client.to_string())
                .collect();
            for client in clients {
                if let Some(window) = outboxes.window(&client) {
                    router.bound_window(&client, window).map_err(|error| {
                        Refusal::new(
                            RpcStatus::InternalError,
                            alloc::format!(
                                "the session's router cannot keep {client}'s outbox window: \
                                     {error:?}"
                            ),
                        )
                    })?;
                }
            }
            // docs/adr/0113, D4: each instance of an open machine whose binding is durable has an
            // outbox of its own, whose window it takes when the router binds it.
            for open in self.machine.open_peers {
                let machine = open.peer.name;
                if !outboxes.keeps_instances_of(machine) {
                    continue;
                }
                let outboxes = Arc::clone(outboxes);
                router
                    .open_windows(
                        machine,
                        Arc::new(move |instance: &str| outboxes.window(instance)),
                    )
                    .map_err(|error| {
                        Refusal::new(
                            RpcStatus::InternalError,
                            alloc::format!(
                                "the session's router cannot keep the outbox windows of \
                                 {machine}'s instances: {error:?}"
                            ),
                        )
                    })?;
            }
        }
        // docs/adr/0182, D6: what the session sends a session of a peer bound over the store takes
        // a place in the window of the queue to the peer, which every session of the process
        // shares.
        if let Some(side) = &self.queue_side {
            for peer in self.machine.peers {
                let PeerLink::Store { window, .. } = &peer.link else {
                    continue;
                };
                let window = side.queues.window(
                    Arc::clone(&side.store),
                    self.machine.name,
                    peer.name,
                    usize::try_from(*window).unwrap_or(usize::MAX),
                );
                router.bound_window(peer.name, window).map_err(|error| {
                    Refusal::new(
                        RpcStatus::InternalError,
                        alloc::format!(
                            "the session's router cannot keep the window of the queue to {}: \
                                 {error:?}",
                            peer.name
                        ),
                    )
                })?;
            }
        }
        let transport = SessionTransport {
            key: key.to_string(),
            inner: Arc::clone(&self.transport),
            replies: Arc::clone(&self.replies),
            outboxes: self.outboxes.clone(),
        };
        let mut endpoint = Endpoint::new(router, transport, lock(&self.environment).clone());
        // docs/adr/0238, step 8: the stream the machine's observations are entries of, which the
        // endpoint hands it before its first step.
        if let Some(stream) = self.sessions.observes {
            endpoint.observe_into(stream);
        }
        // And the processor of the persons it says stand no more, whom the write of the session
        // ends (`Self::checkpoint`, `Self::finish`).
        endpoint.serve_revocations();
        // An instance of an open machine is told only to a session whose router binds it
        // (docs/adr/0113, D6), once it does (`Self::learn`).
        for peer in lock(&self.ready).iter() {
            if !self.is_instance(peer) {
                endpoint.peer_ready(peer);
            }
        }
        Ok(Arc::new(Mutex::new(endpoint)))
    }

    /// Apply what `slot`'s inbox holds to `session`, then what is due and
    /// what was posted to its machine, taking a checkpoint after each input
    /// that took an envelope in or ran a macrostep. A request for a page it
    /// took and could not answer, its session standing in no state the store
    /// holds, is refused as anything that passes is.
    fn serve(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        in_time: &dyn Fn() -> bool,
    ) -> Served {
        loop {
            let mut asked = Vec::new();
            let served = self.serve_turn(slot, session, &mut asked, in_time);
            for asked in asked {
                let refusal = Refusal::unavailable(
                    "the state its page would show is not kept by the store".to_string(),
                );
                // Its session took it and lost it, for what may have failed for more than it, so
                // nothing carried with it is acknowledged ([`Self::acknowledge_in_part`]).
                if refusal.comes_again(&asked.receipt) {
                    asked.receipt.settle(Fate::Lost);
                }
                self.drop_untaken(&slot.key, Untaken::from(asked), &refusal);
            }
            // docs/adr/0243, D5: a delayed send that came due, or the answer of a call, which no
            // input of the inbox is, can bring the configuration to a state that takes a journal
            // whose entry waits there. The entry is handed at that macrostep's end, in this run:
            // no later one is owed to the key for it.
            let handed = matches!(served, Served::Waiting)
                && hold(&slot.inbox)
                    .takeable(self.read_mark(), |journal| session.machine.takes(journal))
                    .is_some();
            if !handed {
                return served;
            }
        }
    }

    /// One turn of [`Self::serve`]: what the inbox holds that the session
    /// takes, and then one drive of its machine with nothing from the inbox.
    /// The requests for pages it took and did not answer are left in `asked`.
    fn serve_turn(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        asked: &mut Vec<Asked>,
        in_time: &dyn Fn() -> bool,
    ) -> Served {
        let key = slot.key.as_str();
        // Whether what the machine was told before the next entry has run.
        let mut settled = false;
        loop {
            if hold(&slot.lease).is_lost() {
                return Served::Lost("its lease was not renewed".to_string());
            }
            // docs/adr/0243, D5: an entry is handed in a run of its own, after what was posted to
            // the machine, what came due and what its endpoint holds for it: they can leave the
            // state that takes the entry's journal, and the entry then waits. Nor do they read the
            // entry's position (docs/adr/0116, "Amendment of 2026-12-25"), which none of them
            // knows of.
            let entry_next = hold(&slot.inbox)
                .next_is_entry(self.read_mark(), |journal| session.machine.takes(journal));
            if entry_next && !settled {
                settled = true;
                let now = self.wall_now();
                let calls = lock(&session.endpoint).take_calls();
                if self.drive(key, session, calls, now) {
                    session.last_active_ms = now;
                    // It ended before the entry, which waits for the key's next session.
                    if session.machine.finished() {
                        return Served::Finished;
                    }
                }
                continue;
            }
            settled = false;
            // docs/adr/0243, D5: an entry of a journal the configuration does not take waits, and
            // what waits so once the run took what it could is counted held.
            let next = {
                let mut inbox = hold(&slot.inbox);
                let next = inbox.take(self.read_mark(), |journal| session.machine.takes(journal));
                if next.is_none() {
                    let moved = inbox.count_held();
                    if moved != 0 {
                        self.metrics().adjust(Gauge::HeldEntries, moved);
                    }
                }
                next
            };
            let Some(input) = next else {
                break;
            };
            let now = self.wall_now();
            // docs/adr/0153, D3: what a client's envelope names is read before it is taken in, so that
            // one the store was not asked for is carried again.
            if let (
                Some(blobs),
                Input::Envelope {
                    peer,
                    bytes,
                    receipt,
                    ..
                },
            ) = (&session.blobs, &input)
            {
                if let Err(failure) = blobs.arriving(peer, bytes, now) {
                    if self.away(Some(key), failure).is_some() {
                        receipt.found_store_away();
                    }
                    receipt.turn_away();
                    continue;
                }
            }
            let mut event = matches!(input, Input::Envelope { .. });
            // docs/adr/0113, D5 and D4: the store's answer for a member drops completion
            // records, and the end of a membership unbinds its instance, each of which the
            // checkpoint holds.
            // Whatever the binding's receipt, the checkpoint holds the incarnation it stands under.
            let member = matches!(input, Input::Stand(..) | Input::EndMember(..));
            // docs/adr/0194, D7: a request for a page changes nothing the checkpoint holds, and
            // keeps the session it is asked of in memory as any request does.
            let page = matches!(input, Input::Page(_));
            let told = session.notes_through;
            let calls = {
                let mut endpoint = lock(&session.endpoint);
                let mut followed = None;
                match input {
                    // docs/adr/0113, D4 and D5: an instance's envelope is judged under the
                    // incarnation its edge took it in under, whatever its binding's receipt, by its
                    // completion records where the binding receives durably, and by the section 10.5
                    // window elsewhere, as every other envelope is.
                    Input::Envelope {
                        peer,
                        bytes,
                        receipt,
                        judged: Some(judged),
                        acting,
                        ..
                    } => {
                        let (made_under, standing) = *judged;
                        match endpoint.receive_member_for(
                            &peer,
                            made_under,
                            standing,
                            acting.map(|person| *person),
                            bytes,
                        ) {
                            Ok(()) => session.unsaved.push(receipt),
                            // docs/adr/0113, D5: judged again as it runs, it names an incarnation
                            // its member no longer stands under, and nothing of it was taken in.
                            Err(RouterError::Fenced { current, .. }) => {
                                receipt.settle(Fate::Fenced { current });
                            }
                            // D6: the session binds as many instances as the deployment allows, and
                            // none is put out for this one: it is shed, and carried again.
                            Err(refused) => {
                                receipt.turn_away();
                                self.error(PoolError::Endpoint {
                                    key: key.to_string(),
                                    error: refused,
                                });
                            }
                        }
                    }
                    // D6: an instance whose edge judged nothing is held to the bound as one it judged
                    // is, and shed past it.
                    Input::Envelope {
                        peer,
                        bytes,
                        receipt,
                        acting,
                        ..
                    } => match endpoint.receive_within_bound(
                        &peer,
                        acting.map(|person| *person),
                        bytes,
                    ) {
                        Ok(()) => session.unsaved.push(receipt),
                        Err(refused) => {
                            receipt.turn_away();
                            self.error(PoolError::Endpoint {
                                key: key.to_string(),
                                error: refused,
                            });
                        }
                    },
                    Input::Page(page) => asked.push(*page),
                    Input::Stand(peer, standing) => endpoint.stand(&peer, standing),
                    Input::EndMember(peer, incarnation) => {
                        endpoint.end_member(&peer, incarnation);
                    }
                    Input::Ready(peer) => endpoint.peer_ready(&peer),
                    Input::NotReady(peer) => endpoint.peer_not_ready(&peer),
                    Input::Tick => endpoint.tick(),
                    Input::Wake => {}
                    Input::Notes => {
                        session.notes_through = self.raise_notes(key, &mut endpoint, told);
                    }
                    // docs/adr/0114, D4: an entry above the position the session took in of its
                    // journal is told the machine, and the position written with what it did; one
                    // at or below it is a repeat, settled once what holds its position is durable.
                    Input::Followed(entry) => {
                        let taken = session.followed.get(&entry.journal).copied();
                        if taken.is_some_and(|taken| entry.position <= taken) {
                            if session.dirty {
                                session.unsaved.push(entry.receipt);
                            } else {
                                entry.receipt.settle(Fate::Settled);
                            }
                        } else {
                            event = true;
                            if let Some(blobs) = &session.blobs {
                                blobs.cross(&entry.brought);
                            }
                            followed = Some(entry.call());
                            // docs/adr/0243, D6: the run that takes the entry makes its calls
                            // for it, and has left the one before.
                            session.machine.took_entry(&entry.journal, entry.position);
                            if session.machine.carries().contains(&entry.journal.as_str()) {
                                session.left.extend(taken);
                            }
                            session.followed.insert(entry.journal, entry.position);
                            session.unsaved.push(entry.receipt);
                        }
                    }
                    // docs/adr/0182, D3 and D4: an envelope of a queue above the position the
                    // session took in of it is taken in as one from its sending machine's link,
                    // told as sent by the session that sent it, and the position written with what
                    // it did; one at or below it is a repeat, settled once what holds its position
                    // is durable. One refused for its position of the journals (docs/adr/0116,
                    // "Amendment of 2026-12-25") is taken in as well, the machine told nothing: the
                    // write that keeps the position appends the notice of the refusal.
                    Input::Queued(queued) => {
                        let taken = session.queues.get(&queued.from).copied();
                        if taken.is_some_and(|taken| queued.position <= taken) {
                            if session.dirty {
                                session.unsaved.push(queued.receipt);
                            } else {
                                queued.receipt.settle(Fate::Settled);
                            }
                        } else {
                            event = true;
                            let queue::Queued {
                                from,
                                sender,
                                position,
                                envelope,
                                receipt,
                                judged,
                                brought,
                                ..
                            } = *queued;
                            if let Some(blobs) = &session.blobs {
                                blobs.cross(&brought);
                            }
                            match judged.refused {
                                Some(refused) => {
                                    if endpoint.refuse_stored(
                                        &from,
                                        &sender,
                                        &envelope,
                                        &refused.why,
                                    ) {
                                        refused.place.hand_over();
                                    }
                                }
                                None => endpoint.receive_stored(&from, &sender, envelope),
                            }
                            session.queues.insert(from, position);
                            session.unsaved.push(receipt);
                        }
                    }
                }
                let mut calls = endpoint.take_calls();
                calls.extend(followed);
                calls
            };
            if self.drive(key, session, calls, now) || event || page {
                session.last_active_ms = now;
            }
            // An envelope taken in changed what the endpoint holds (its
            // duplicate window, its reply cache), which the checkpoint holds
            // too, even when it ran no macrostep; so did a note told, which
            // the next write takes; so did what concerns a member.
            session.dirty |= event || member || session.notes_through > told;
            // A provisional session is written once its first run ends, and
            // only if its machine is still running then (docs/adr/0109, D1).
            if !session.provisional {
                match self.checkpoint(slot, session, now, Take::IfChanged, in_time) {
                    Checkpointed::Saved | Checkpointed::Unchanged | Checkpointed::NotMade => {}
                    Checkpointed::Away(_) => return Served::Unsaved(FailureKind::Away),
                    Checkpointed::Refused => return Served::Unsaved(FailureKind::Refused),
                    Checkpointed::Fenced => return Served::Fenced,
                    Checkpointed::Lost(reason) => return Served::Lost(reason),
                }
            }
            if session.machine.finished() {
                return Served::Finished;
            }
            self.answer_pages(slot, session, asked);
        }
        // The first run of a provisional session ends here with its machine
        // running: the document keeps the key, and its checkpoint is taken.
        session.provisional = false;
        let mut calls = lock(&session.endpoint).take_calls();
        loop {
            let now = self.wall_now();
            if self.drive(key, session, calls, now) {
                session.last_active_ms = now;
            }
            match self.checkpoint(slot, session, now, Take::IfChanged, in_time) {
                Checkpointed::Saved | Checkpointed::Unchanged | Checkpointed::NotMade => {}
                Checkpointed::Away(_) => return Served::Unsaved(FailureKind::Away),
                Checkpointed::Refused => return Served::Unsaved(FailureKind::Refused),
                Checkpointed::Fenced => return Served::Fenced,
                Checkpointed::Lost(reason) => return Served::Lost(reason),
            }
            // What the checkpoint released and the transport refused at once
            // is a row the machine is told, and so is what no outbox took of what it was
            // given, by the note the write kept of it.
            calls = {
                let mut endpoint = lock(&session.endpoint);
                if core::mem::take(&mut session.noted) {
                    let told = session.notes_through;
                    session.notes_through = self.raise_notes(key, &mut endpoint, told);
                    session.dirty |= session.notes_through > told;
                }
                endpoint.take_calls()
            };
            if calls.is_empty() || session.machine.finished() {
                break;
            }
        }
        self.prune_replies(key, session);
        if session.machine.finished() {
            Served::Finished
        } else {
            self.answer_pages(slot, session, asked);
            Served::Waiting
        }
    }

    /// Tell the machine `calls` and run it until it waits, again for as long
    /// as its endpoint has more for it. True when a macrostep ran.
    fn drive(
        &self,
        key: &str,
        session: &mut Live<F::Machine, T, E>,
        mut calls: Vec<EngineCall>,
        now: u64,
    ) -> bool {
        let mut stepped = false;
        loop {
            stepped |= session.machine.run(calls, now);
            // docs/adr/0114, D1: what the run said is appended with the state
            // it left, by the session's next write; docs/adr/0116, D5: with how
            // far the session had read each journal it follows as it said it.
            let said = session.machine.take_journal();
            if !said.is_empty() {
                let read = reads_of(&session.followed);
                session.facts.extend(said.into_iter().map(|entry| Said {
                    entry,
                    read: read.clone(),
                }));
            }
            // docs/adr/0243, D2, and 0238, step 8: what its pulls took in and what it observed are
            // appended with the state it left, and the cursors past it, by the session's next
            // write.
            session.observed.extend(session.machine.take_observed());
            let mut endpoint = lock(&session.endpoint);
            // docs/adr/0238, step 8: whom the run said stands no more is ended with the state it
            // left, by the session's next write.
            session.revoked.extend(endpoint.take_revoked());
            self.report(key, &mut endpoint);
            self.learn(key, &mut endpoint);
            calls = endpoint.take_calls();
            drop(endpoint);
            if calls.is_empty() {
                break;
            }
        }
        session.dirty |= stepped;
        stepped
    }

    /// Take the checkpoint of `session` that `take` asks for, in the three
    /// steps of SCE_MESH.md section 10.11: it is sealed ([`Self::seal`]), written
    /// ([`SessionStore::write`], through the pool's [`Committer`], with what
    /// other sessions handed it meanwhile, docs/adr/0109, D15), and concluded
    /// once the transaction that holds it is durable ([`Self::conclude`]).
    /// Nothing leaves while the last save is not known to be kept, whatever the
    /// session's state is by then: the next one writes.
    ///
    /// A write that would keep what the last one kept, and nothing beside it,
    /// is not made (docs/adr/0238, step 8, item 18): the checkpoint the store
    /// holds is the one a restart restores, so what the session made since is
    /// released under the lease held, as an answer read from it.
    fn checkpoint(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        now: u64,
        take: Take,
        in_time: &dyn Fn() -> bool,
    ) -> Checkpointed {
        match self.seal(slot, session, now, take, in_time) {
            Ok((sealed, write)) => {
                let written = self.committer.write_held(&slot.key, write);
                self.conclude(slot, session, sealed, written)
            }
            Err(became) => became,
        }
    }

    /// The first step of [`Self::checkpoint`]: the machine's saved state and the
    /// endpoint sealed with the next number ([`Endpoint::checkpoint`]), and the
    /// write that keeps them, over the version the session was read at and
    /// under the key's lease, appending what the checkpoint holds for a durable
    /// client to its outbox; or what became of the session, when there is
    /// nothing to write or no checkpoint could be made. The rows of a table too
    /// large for that write are put in the store beforehand, piece by piece,
    /// while `in_time` (docs/adr/0249, D10; [`staging`]).
    fn seal(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        now: u64,
        take: Take,
        in_time: &dyn Fn() -> bool,
    ) -> Result<(SealedCheckpoint, HeldWrite), Checkpointed> {
        if session.machine.finished() || (take == Take::IfChanged && !session.dirty) {
            return Err(Checkpointed::Unchanged);
        }
        let key = slot.key.as_str();
        let Some(fence) = fence_of(slot) else {
            return Err(Checkpointed::Lost(
                "its lease is no longer held".to_string(),
            ));
        };
        let not_made = |reason: String| {
            self.error(PoolError::NotSaved {
                key: key.to_string(),
                reason,
            });
            Checkpointed::NotMade
        };
        // Known again once this save is answered as made (docs/adr/0248, D2): until then the store
        // may hold this checkpoint or the one before it.
        let kept = session.kept.take();
        let (state, saved_tables) = match session.machine.save_rows(now, self.extents.room()) {
            Ok(saved) => saved,
            Err(reason) => return Err(not_made(reason)),
        };
        // docs/adr/0152, D2: what the write does to the changelog of each value the session
        // publishes, read from the state it keeps.
        let planned = match self.plan_values(key, session, &state) {
            Ok(planned) => planned,
            Err(Unplanned::NoValue(reason)) => return Err(not_made(reason)),
            Err(Unplanned::Unread(failure)) => return Err(self.unsaved(key, failure)),
        };
        // docs/adr/0150, the amendment of 2026-12-27: the operations no restore from this state, and
        // no later step of the session, starts again, whose requests the write deletes; and
        // docs/adr/0243, D6, the entries it left, but for one a call is still in hand for.
        let carried: Vec<u64> = carried_out(&session.machine, &session.followed).collect();
        let over = session
            .tenure
            .over(|operation| started_again(operation, &state, &carried));
        let left: Vec<u64> = session
            .left
            .iter()
            .copied()
            .filter(|position| !session.tenure.carries_out(*position))
            .collect();
        let sequence = session.sequence.saturating_add(1);
        let sealed = {
            let mut endpoint = lock(&session.endpoint);
            let sealed = endpoint.checkpoint(sequence, state, take == Take::Clean);
            // docs/adr/0113, D5: the checkpoint holds the run since the last durable one, so its
            // write names every incarnation that run was made under, those an earlier seal named
            // whose write was not kept included.
            if sealed.is_ok() {
                session
                    .under
                    .extend(endpoint.sealed_under().iter().cloned());
            }
            sealed
        };
        let mut taken = match sealed {
            Ok(taken) => taken,
            Err(error) => return Err(not_made(error.to_string())),
        };
        // docs/adr/0114, D4: the position of each followed journal is written with what its
        // entries did; docs/adr/0182, D3: so is the position of each queue.
        taken.followed.clone_from(&session.followed);
        taken.queues.clone_from(&session.queues);
        // docs/adr/0243, D2: the cursor of each stream pulled is written with the changes its
        // pages took in.
        taken.pulled = session.machine.cursors();
        // docs/adr/0249, D3 to D5: the tables a machine keeps by their rows are written as what
        // moved of them, each named with its count in the checkpoint, and one the store holds that
        // the machine keeps no longer goes.
        if !saved_tables.is_empty() {
            taken.tables = Some(
                saved_tables
                    .iter()
                    .map(|saved| (saved.table.to_string(), saved.rows))
                    .collect(),
            );
        }
        let keeps: Vec<String> = saved_tables
            .iter()
            .map(|saved| saved.table.to_string())
            .collect();
        let gone = session
            .held_tables
            .iter()
            .filter(|held| !keeps.contains(held))
            .map(|held| HeldTable::dropped(held));
        let moved: Vec<HeldTable> = saved_tables
            .into_iter()
            .filter_map(HeldTable::of_saved)
            .chain(gone)
            .collect();
        // Sealed: the endpoint is never sealed with this number again, whether
        // or not the write lands, and a later checkpoint holds what this one
        // holds.
        session.sequence = sequence;
        let moved = self.stage_tables(slot, fence, moved, in_time)?;
        // docs/adr/0109, D10: what the checkpoint holds for a durable client is
        // appended to the client's outbox by the write that keeps it, the
        // transactional outbox: both are durable or neither is.
        let outbound = self.outbound(&mut taken.endpoints);
        // docs/adr/0182, D2: what it holds for a session of a peer bound over the store is
        // appended to the queue of the two by the same write.
        let outgoing = self.outgoing(&mut taken.endpoints);
        self.drop_answers(&mut taken.endpoints);
        // docs/adr/0153, D4: the grants of what the state reaches, and the end of each of what it
        // reaches no more.
        let moved_blobs = session
            .blobs
            .as_ref()
            .map_or_else(Vec::new, |blobs| blobs.plan(&taken, now));
        let (document, checkpoint) = taken.written();
        let keeping = Kept {
            checkpoint,
            notes_through: session.notes_through,
        };
        let write = {
            let incarnation = if outbound.is_empty() {
                String::new()
            } else {
                self.incarnation()
            };
            // docs/adr/0153, D4: each holds the blobs it names from where the write appends it.
            let named = Named::of(
                session.blobs.as_deref(),
                &session.facts,
                &session.observed,
                &outbound,
                &outgoing,
            );
            let appends = self.appends_of(key, &incarnation, &outbound, &named.sent);
            let enqueues = enqueues_of(&outgoing, &named.queued);
            // docs/adr/0114, D1: the facts the state said are appended by the
            // write that keeps it, so both are durable or neither is.
            let facts = facts_of(&session.facts, &named.facts);
            // docs/adr/0243, D2 and D3: the changes the state's pulls took in, and those it said
            // (docs/adr/0238, step 8), are appended by the same write, each under its version.
            let versions = versions_of(&session.observed);
            let observed = observations_of(&session.observed, &versions, &named.observed);
            let revoked = persons_of(&session.revoked);
            let under = unders(&session.under);
            let rows = values::rows_of(&planned);
            let changelogs = values::writes_of(&planned, &rows);
            let tables: Vec<TableWrite<'_>> = moved.iter().map(HeldTable::table).collect();
            let blobs: Vec<GrantChange<'_>> = moved_blobs.iter().map(Moved::change).collect();
            let write = Write {
                change: Change::Keep {
                    state: document.as_bytes(),
                    earliest_due: taken.earliest_due(),
                },
                expected_version: session.version,
                fence,
                outbox: &appends,
                journal: self.journal_of(&facts),
                observed: &observed,
                notes_through: session.notes_through,
                now_ms: now,
                sessions: &[],
                left: &left,
                over: &over,
                under: &under,
                values: &changelogs,
                queue: &enqueues,
                revoked: &revoked,
                tables: &tables,
                blobs: &blobs,
                bound: &session.bound,
            };
            // docs/adr/0238, step 8, item 18: a write that would make nothing durable that is not
            // so already is left out, while this process may answer for the key without asking the
            // store. An envelope the endpoint holds for a peer is one a restart would release, so
            // the checkpoint that holds it is written.
            let nothing_to_keep = kept == Some(keeping)
                && write.keeps_the_state_alone()
                && taken
                    .endpoints
                    .iter()
                    .all(|section| section.router.unreleased.is_empty());
            if nothing_to_keep && self.answers_for(slot) {
                None
            } else {
                Some(HeldWrite::of(&write))
            }
        };
        let Some(write) = write else {
            self.saved(key, session, sequence, keeping);
            return Err(Checkpointed::Unchanged);
        };
        let sealed = SealedCheckpoint {
            sequence,
            now,
            earliest_due: taken.state.earliest_due(),
            planned,
            outbound,
            outgoing,
            tables: keeps,
            keeping,
            left,
            over,
            blobs: moved_blobs,
        };
        match write {
            Ok(write) => Ok((sealed, write)),
            Err(failure) => Err(self.unsaved(key, failure)),
        }
    }

    /// The last step of [`Self::checkpoint`], once the store answered the write
    /// of the checkpoint `sealed` with `written`: a session it keeps is told so,
    /// its endpoint with it ([`Endpoint::durable`]), which releases what the
    /// checkpoint holds.
    fn conclude(
        &self,
        slot: &Slot<F::Machine, T, E>,
        session: &mut Live<F::Machine, T, E>,
        sealed: SealedCheckpoint,
        written: Result<Written, WriteError>,
    ) -> Checkpointed {
        let key = slot.key.as_str();
        match written {
            Ok(written) => {
                session.version = written.version;
                session.machine.settle_tables();
                session.held_tables = sealed.tables;
                session.bound = written.bound;
                self.published(key, session, sealed.planned, written.version);
                session.facts.clear();
                session.observed.clear();
                session.revoked.clear();
                session
                    .left
                    .retain(|position| !sealed.left.contains(position));
                session.tenure.deleted(&sealed.over);
                if let Some(blobs) = &session.blobs {
                    blobs.settle(&sealed.blobs);
                }
                session.under.clear();
                if let Some(outboxes) = &self.outboxes {
                    let given = sealed.outbound.iter().map(given_of);
                    session.noted |= self.given(
                        outboxes,
                        &written.appended,
                        given,
                        sealed.now,
                        Some(key),
                        true,
                    );
                    self.end_unkept_requests(
                        &mut lock(&session.endpoint),
                        &sealed.outbound,
                        &written.appended,
                    );
                }
                self.appended(&sealed.outgoing);
                session.earliest_due = sealed.earliest_due;
                self.saved(key, session, sealed.sequence, sealed.keeping);
                Checkpointed::Saved
            }
            Err(error) => self.not_kept(slot, error),
        }
    }

    /// Whom `unreleased`, which a checkpoint of a session holds for a client, is for: what its address
    /// said, and nobody it is known of where it says nothing and the client's machine is one whose
    /// instances act for persons (docs/adr/0116, the amendment of 2026-12-28).
    fn addressee(&self, unreleased: &Unreleased) -> Addressee {
        addressed::held(
            self.acts_for_persons(&unreleased.peer),
            unreleased.addressed,
        )
    }

    /// Whether `peer` is an instance of an open machine whose instances act for persons.
    fn acts_for_persons(&self, peer: &str) -> bool {
        instance_of(peer)
            .and_then(|(machine, _)| self.machine.open_peer(machine))
            .is_some_and(|open| open.members.person.is_some())
    }

    /// End each request of `sent` that the store kept for nobody, by `appended`, what it answered of
    /// each: at an instance that may act for persons, where the session may never be told who came
    /// after the one it wrote to, no answer to it can come (docs/adr/0116, the amendment of
    /// 2026-12-28). The note the store kept is told apart from it.
    fn end_unkept_requests(
        &self,
        endpoint: &mut Endpoint<SessionTransport<T>, E>,
        sent: &[Unreleased],
        appended: &[Option<Appended>],
    ) {
        let unkept = sent.iter().zip(appended).filter(|(_, kept)| kept.is_none());
        for (unreleased, _) in unkept {
            if self.acts_for_persons(&unreleased.peer) {
                endpoint.request_undelivered(&unreleased.envelope, addressed::NOT_KEPT);
            }
        }
    }

    /// What became of a checkpoint of `slot`'s session the store answered with `error`, told to the
    /// host.
    fn not_kept(&self, slot: &Slot<F::Machine, T, E>, error: WriteError) -> Checkpointed {
        let key = slot.key.as_str();
        match error {
            // docs/adr/0113, D5: the run was made under an incarnation that ended, and nothing of
            // it is kept; the session is restored from what the store keeps (`Served::Fenced`).
            WriteError::Conflict(Conflict::Incarnation { presented, current }) => {
                self.error(PoolError::Fenced {
                    key: key.to_string(),
                    incarnation: presented,
                    current,
                });
                Checkpointed::Fenced
            }
            // docs/adr/0153, D4: nothing of the run is kept either, and it is made again over what
            // the store keeps, where no grant names the blob.
            WriteError::Conflict(Conflict::Collected) => {
                self.error(PoolError::BlobCollected {
                    key: key.to_string(),
                });
                Checkpointed::Fenced
            }
            WriteError::Conflict(conflict) => {
                hold(&slot.lease).lose();
                let reason = alloc::format!("its save was refused: {conflict}");
                self.error(PoolError::LeaseLost {
                    key: key.to_string(),
                    reason: reason.clone(),
                });
                Checkpointed::Lost(reason)
            }
            WriteError::Failed(failure) => self.unsaved(key, failure),
        }
    }

    /// What became of a checkpoint of the session `key` the store failed, told to the host.
    fn unsaved(&self, key: &str, failure: Failure) -> Checkpointed {
        match self.away(Some(key), failure) {
            Some(reason) => Checkpointed::Away(reason),
            None => Checkpointed::Refused,
        }
    }

    /// The store keeps `session` as its checkpoint `sequence` says it, which is `kept`: the session
    /// has nothing left to save, and what the checkpoint held is released.
    fn saved(&self, key: &str, session: &mut Live<F::Machine, T, E>, sequence: u64, kept: Kept) {
        session.kept = Some(kept);
        session.dirty = false;
        // Every envelope taken in so far was taken in before the seal: the
        // checkpoint holds what the session made of each.
        settle_all(&mut session.unsaved, Fate::Settled);
        let mut endpoint = lock(&session.endpoint);
        endpoint.durable(sequence);
        self.report(key, &mut endpoint);
    }

    /// The machine of `slot` finished: its saved session is removed from the
    /// store, when the store holds one, and its lease released. What the inputs since its last
    /// checkpoint made is sealed first and leaves once the removal answered,
    /// as a checkpoint's envelopes leave once it is durable: a process that
    /// fails before restores the session from that checkpoint, and its
    /// machine makes them again. The envelopes taken in since that checkpoint
    /// are settled once the removal answered, and lost when it did not.
    /// Answers how the store failed what it was asked, when it did, and the
    /// run is then over: one that failed the removal is asked for nothing more
    /// (docs/adr/0248, D2), and the lease is left to run out, which keeps the
    /// key from no run of this process.
    fn finish(
        &self,
        slot: &Slot<F::Machine, T, E>,
        finished: &mut Live<F::Machine, T, E>,
    ) -> Result<(), FailureKind> {
        let key = slot.key.as_str();
        let mut ended = false;
        let mut failed = None;
        if let Some(fence) = fence_of(slot) {
            let sequence = finished.sequence.saturating_add(1);
            let mut endpoint = lock(&finished.endpoint);
            let mut sealed = match endpoint.seal(sequence) {
                Ok(section) => Some(section),
                Err(error) => {
                    self.error(PoolError::NotSaved {
                        key: key.to_string(),
                        reason: error.to_string(),
                    });
                    None
                }
            };
            // docs/adr/0113, D5: the removal keeps what the last run made, and names every
            // incarnation the run since the last durable checkpoint was made under.
            if sealed.is_some() {
                finished
                    .under
                    .extend(endpoint.sealed_under().iter().cloned());
            }
            let under = unders(&finished.under);
            // docs/adr/0109, D10: what its last inputs sent a durable client is
            // appended to the client's outbox by the write that removes it.
            let outbound = match sealed.as_mut() {
                Some(section) => self.outbound(core::slice::from_mut(section)),
                None => Vec::new(),
            };
            // docs/adr/0182, D2: and what they sent a session of a peer bound over the store is
            // appended to the queue of the two by it.
            let outgoing = match sealed.as_mut() {
                Some(section) => self.outgoing(core::slice::from_mut(section)),
                None => Vec::new(),
            };
            let now = self.wall_now();
            // docs/adr/0109, D13: the sessions of the machine's tree that
            // started a host-run invoke, whose first results of the key-value
            // feature a store keeps under their identities and deletes with
            // the removal.
            let host_sessions = sessions_with_host_starts(&finished.machine, now);
            let host_session_ids: Vec<&str> = host_sessions.iter().map(String::as_str).collect();
            // A session the store never held (a provisional one whose first
            // run finished, docs/adr/0109, D1) has nothing to remove, and what
            // it sent leaves at once: nothing durable changed, unless a
            // durable client's outbox is appended to, a host operation of it
            // kept a first result, it said a fact (docs/adr/0114, D1), or it
            // sent over a store binding (docs/adr/0182, D2), or its pulls took in a change of
            // another system or it said one (docs/adr/0243, D2; docs/adr/0238, step 8), which the
            // removal appends, or it said that a person stands no more, whom the removal ends.
            let named = Named::of(
                finished.blobs.as_deref(),
                &finished.facts,
                &finished.observed,
                &outbound,
                &outgoing,
            );
            let facts = facts_of(&finished.facts, &named.facts);
            let versions = versions_of(&finished.observed);
            let observed = observations_of(&finished.observed, &versions, &named.observed);
            let revoked = persons_of(&finished.revoked);
            // docs/adr/0243, D6: the removal leaves the entries it carries out, the last it took of
            // each journal among them.
            let mut left = finished.left.clone();
            left.extend(carried_out(&finished.machine, &finished.followed));
            // docs/adr/0150, the amendment of 2026-12-27: and it is done with every operation, those
            // in hand among them, which keep nothing from here on.
            let over = finished.tenure.end();
            // docs/adr/0153, D4: no grant of a session outlives it; what it said and sent holds its
            // own.
            let ended_blobs = finished
                .blobs
                .as_ref()
                .map_or_else(Vec::new, |blobs| blobs.ended(now));
            let blobs: Vec<GrantChange<'_>> = ended_blobs.iter().map(Moved::change).collect();
            let nothing_kept_by_the_removal = host_sessions.is_empty()
                && facts.is_empty()
                && outgoing.is_empty()
                && observed.is_empty()
                && revoked.is_empty()
                && left.is_empty()
                && over.is_empty()
                && blobs.is_empty();
            let removed =
                if finished.version == 0 && outbound.is_empty() && nothing_kept_by_the_removal {
                    Ok(None)
                } else {
                    let incarnation = if outbound.is_empty() {
                        String::new()
                    } else {
                        self.incarnation()
                    };
                    let appends = self.appends_of(key, &incarnation, &outbound, &named.sent);
                    let enqueues = enqueues_of(&outgoing, &named.queued);
                    self.committer
                        .write(
                            key,
                            &Write {
                                outbox: &appends,
                                journal: self.journal_of(&facts),
                                observed: &observed,
                                now_ms: now,
                                sessions: &host_session_ids,
                                left: &left,
                                over: &over,
                                under: &under,
                                queue: &enqueues,
                                revoked: &revoked,
                                blobs: &blobs,
                                ..Write::delete(finished.version, fence)
                            },
                        )
                        .map(Some)
                };
            match removed {
                Ok(written) if sealed.is_some() => {
                    if written.is_some() {
                        self.appended(&outgoing);
                    }
                    // docs/adr/0152, D2: the removal dropped the session's changelogs, so a
                    // subscriber of one is owed its end.
                    if let (Some(written), Some(published)) = (&written, &self.values) {
                        for value in self.sessions.subscribable {
                            published.changed(key, value.value, written.version);
                        }
                    }
                    if let (Some(written), Some(outboxes)) = (written, &self.outboxes) {
                        // The store kept no note: the session it is of has no next run.
                        let given = outbound.iter().map(given_of);
                        self.given(outboxes, &written.appended, given, now, Some(key), true);
                    }
                    endpoint.durable(sequence);
                    self.report(key, &mut endpoint);
                    ended = true;
                }
                Ok(_) => {}
                Err(WriteError::Conflict(Conflict::Collected)) => {
                    self.error(PoolError::BlobCollected {
                        key: key.to_string(),
                    });
                }
                Err(WriteError::Conflict(conflict)) => self.error(PoolError::LeaseLost {
                    key: key.to_string(),
                    reason: alloc::format!("its end was refused: {conflict}"),
                }),
                Err(WriteError::Failed(failure)) => {
                    failed = Some(failure.kind());
                    self.error(PoolError::Store {
                        key: Some(key.to_string()),
                        failure,
                    })
                }
            }
        }
        if ended {
            settle_all(&mut finished.unsaved, Fate::Settled);
        } else {
            self.let_go(slot, finished, LetGo::NotRemoved);
        }
        self.forget_session(key);
        match failed {
            Some(kind) => {
                hold(&slot.lease).forget();
                Err(kind)
            }
            None if self.release(slot).is_some() => Err(FailureKind::Away),
            None => Ok(()),
        }
    }

    /// Drop `slot`'s session, whose key this process no longer serves for
    /// `reason`, without saving it: what it held for a checkpoint is lost with
    /// it, since another process serves the key from its last durable one, and
    /// so are the envelopes it took in since. What its inbox holds is abandoned
    /// for what passes by itself ([`Self::abandon`]).
    fn lose(
        &self,
        slot: &SharedSlot<F::Machine, T, E>,
        live: &mut Option<Live<F::Machine, T, E>>,
        reason: String,
    ) {
        if let Some(mut dropped) = live.take() {
            self.metrics().adjust(Gauge::LiveSessions, -1);
            self.let_go(slot, &mut dropped, LetGo::KeyLost);
        }
        hold(&slot.lease).forget();
        self.forget_session(&slot.key);
        self.abandon(slot, &Refusal::unavailable(reason));
    }

    /// What `dropped`, the session of `slot` let go unsaved for `why`, held since its last durable
    /// checkpoint is lost with it: the envelopes and journal entries it took in, which their senders
    /// and readers hand again; what it produced for a durable client that no write appended, which
    /// gives its window places back (docs/adr/0109, D10), as what it sent the sessions of a peer
    /// bound over the store does (docs/adr/0182, D6); and the facts its runs said that no write
    /// appended (docs/adr/0114, D1). Those facts are not kept for a next write, as a failed write keeps
    /// them: the session is restored from its last durable checkpoint, whose state said none of
    /// them, and an entry exists exactly when the state that said it does. The run that said them
    /// runs again from what is handed again, and says them again.
    ///
    /// Every session let go before a durable checkpoint held what it took in is let go of here: it
    /// is the action `Drop` of docs/formal/StoreQueue.tla, whose part `InOrder` has the key handed
    /// again from the mark. So no row a reader handed it stays for the key's next session, which
    /// would take one in before the lost one and drop that one as a repeat: where the key stays,
    /// its inbox gives the rows back ([`Self::rows_back`]), and where it leaves, all the inbox
    /// holds is answered ([`Self::abandon`]).
    fn let_go(
        &self,
        slot: &Slot<F::Machine, T, E>,
        dropped: &mut Live<F::Machine, T, E>,
        why: LetGo,
    ) {
        settle_all(&mut dropped.unsaved, Fate::Lost);
        match why {
            LetGo::Fenced | LetGo::NotRemoved => self.rows_back(slot),
            // The caller abandons the slot.
            LetGo::KeyLost | LetGo::Stopped => {}
        }
        if let Some(outboxes) = &self.outboxes {
            let endpoint = lock(&dropped.endpoint);
            for client in outboxes.clients() {
                outboxes.unreserve(&client, endpoint.held_for(&client));
            }
        }
        self.unreserve_held(|peer| lock(&dropped.endpoint).held_over_store(peer));
    }

    /// Lose every row of a stream the pool reads that waits in `slot`'s inbox, so that its reader
    /// hands it again behind the one the key's session was let go with. The inbox is named anew
    /// with the table held, as the reader posts: one that found the lost row still out hands no
    /// later one into it.
    fn rows_back(&self, slot: &Slot<F::Machine, T, E>) {
        let (rows, moved) = {
            let _table = hold(&self.table);
            let mut inbox = hold(&slot.inbox);
            let rows = inbox.rows_back(self.new_serial());
            (rows, inbox.count_held())
        };
        if moved != 0 {
            self.metrics().adjust(Gauge::HeldEntries, moved);
        }
        for receipt in rows.iter().filter_map(Input::row) {
            receipt.settle(Fate::Lost);
        }
    }

    /// Hand the host what the endpoint of the session `key` reported to it.
    fn report(&self, key: &str, endpoint: &mut Endpoint<SessionTransport<T>, E>) {
        for error in endpoint.take_host_errors() {
            self.error(PoolError::Endpoint {
                key: key.to_string(),
                error,
            });
        }
    }

    /// Give up `slot`'s lease, if this process holds it. Answers why the store
    /// was away, when it was: the lease then runs out by itself.
    fn release(&self, slot: &Slot<F::Machine, T, E>) -> Option<String> {
        let fence = hold(&slot.lease).give_up()?;
        match self.store.release(&slot.key, fence) {
            // One that was taken over is not this process's to give up.
            Ok(()) | Err(LeaseError::Lost(_)) => None,
            Err(LeaseError::Failed(failure)) => self.away(Some(&slot.key), failure),
        }
    }

    /// Stop serving `slot`'s key: take it out of the table and refuse each
    /// request its inbox held with `refusal`; anything else it held is dropped,
    /// told to the host and lost. So is a request that comes again by itself
    /// ([`Refusal::comes_again`]): a reply would tell its client that it
    /// failed.
    fn abandon(&self, slot: &SharedSlot<F::Machine, T, E>, refusal: &Refusal) {
        let (held, counted) = {
            let mut table = hold(&self.table);
            let (held, counted) = {
                let mut inbox = hold(&slot.inbox);
                let counted = inbox.forget_held();
                (inbox.close(), counted)
            };
            remove_slot(&mut table, slot);
            (held, counted)
        };
        if counted > 0 {
            self.metrics().adjust(
                Gauge::HeldEntries,
                -i64::try_from(counted).unwrap_or(i64::MAX),
            );
        }
        for input in held {
            if refusal.store_away {
                match &input {
                    Input::Envelope { receipt, .. } => receipt.found_store_away(),
                    Input::Page(asked) => asked.receipt.found_store_away(),
                    _ => {}
                }
            }
            if let Some(untaken) = Untaken::of(input) {
                self.drop_untaken(&slot.key, untaken, refusal);
            }
        }
    }

    /// Answer `request`, which arrived on `peer`'s link and, when that is an
    /// instance whose edge judged it, was made `under` an incarnation, with `refusal`: the
    /// reply a requester ends its invocation with, made by the pool because no
    /// session of it answers. For a host that reads the receipt the answer
    /// waits in it for what carried the request to be acknowledged
    /// ([`Self::acknowledge`]). Otherwise it leaves now, and the request is
    /// settled, or lost when the answer could not leave.
    fn refuse(
        &self,
        peer: &str,
        under: Option<u64>,
        request: &Request,
        refusal: &Refusal,
        receipt: &Receipt,
    ) {
        let id = lock(&self.environment).envelope_id();
        let (status, reason) = (refusal.status, refusal.reason.as_str());
        match refusal_envelope(self.machine.name, request, status, reason, id) {
            Ok(bytes) => self.reply(peer, under, bytes, receipt),
            Err(error) => {
                self.error(PoolError::NotAnswered {
                    peer: peer.to_string(),
                    reason: alloc::format!("{error:?}"),
                });
                receipt.settle(Fate::Lost);
            }
        }
    }

    /// Answer the request `receipt` is of with `bytes`, a reply the pool makes itself, as
    /// [`Self::refuse`] answers one.
    fn reply(&self, peer: &str, under: Option<u64>, bytes: Vec<u8>, receipt: &Receipt) {
        let answer = Answer {
            peer: peer.to_string(),
            under,
            bytes,
        };
        if receipt.acknowledged() {
            receipt.answer_with(answer);
        } else {
            let left = self.answer(alloc::vec![answer]);
            receipt.settle(if left { Fate::Settled } else { Fate::Lost });
        }
    }

    /// Send `answers`, which the pool makes in sessions' places, and answer whether the requests
    /// they are to may be acknowledged. A peer whose binding keeps a durable outbox has its own
    /// appended there (docs/adr/0109, D10), all in one transaction, so that what settles a request
    /// is durable too; any other is handed them by the transport. One whose request was made under
    /// an incarnation that ended meanwhile is given to nobody, and told to the host
    /// (docs/adr/0116, D1).
    ///
    /// When the first cannot leave, none does, and the requests may come again. Once one has left
    /// its request may not, so one after it that the transport does not take is told to the host
    /// alone, as a reply a session sends into a full mailbox is lost: its client's deadline ends
    /// the request.
    fn answer(&self, answers: Vec<Answer>) -> bool {
        let (kept, handed): (Vec<Answer>, Vec<Answer>) = answers.into_iter().partition(|answer| {
            self.outboxes
                .as_ref()
                .is_some_and(|outboxes| outboxes.keeps(&answer.peer))
        });
        let mut left = !kept.is_empty();
        if let Err((peer, failure)) = self.append_answers(kept) {
            self.error(PoolError::NotAnswered {
                peer,
                reason: failure.to_string(),
            });
            return false;
        }
        for Answer { peer, under, bytes } in handed {
            let sending = Sending {
                under,
                ..Sending::new(&bytes)
            };
            let sent = lock(&self.transport).transmit_attempt(&peer, sending);
            match sent {
                Ok(()) => left = true,
                Err(failure) => {
                    self.error(PoolError::NotAnswered {
                        peer,
                        reason: alloc::format!("{failure:?}"),
                    });
                    if !left {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Append `answers` to the outboxes of the peers they are for, all or none; the first of the
    /// peers when the store did not.
    fn append_answers(&self, answers: Vec<Answer>) -> Result<(), (String, Failure)> {
        let (Some(outboxes), Some(first)) = (&self.outboxes, answers.first()) else {
            return Ok(());
        };
        let now = self.wall_now();
        let incarnation = self.incarnation();
        // docs/adr/0153, D4: a page names blobs the client was given as it was made.
        let named: Vec<Vec<Address>> = answers
            .iter()
            .map(|answer| {
                let side = self.blob_side.as_ref();
                side.map_or_else(Vec::new, |side| side.said_in(&answer.bytes))
            })
            .collect();
        let appends: Vec<Append<'_>> = answers
            .iter()
            .zip(&named)
            .map(|(answer, blobs)| Append {
                client: &answer.peer,
                incarnation: &incarnation,
                sender: None,
                under: answer.under,
                addressed: Addressee::Incarnation,
                envelope: &answer.bytes,
                blobs,
            })
            .collect();
        let appended = self
            .store
            .append(&appends, now)
            .map_err(|failure| (first.peer.clone(), failure))?;
        let given = answers
            .iter()
            .map(|answer| (answer.peer.as_str(), answer.bytes.as_slice()));
        self.given(outboxes, &appended, given, now, None, false);
        Ok(())
    }

    /// A write was `given` envelopes at `at_ms`, each with its client, which the session `sender`
    /// sent, or the pool in a session's place, and answered `appended` of them: tell the process's
    /// outboxes ([`Outboxes::committed`]), and the host each that was written for an incarnation of
    /// its client that had ended, which none of them took ([`PoolError::OutboxExpired`]). True when
    /// there was one, whose sender the store kept a note for.
    fn given<'a>(
        &self,
        outboxes: &Outboxes,
        appended: &[Option<Appended>],
        given: impl Iterator<Item = (&'a str, &'a [u8])> + Clone,
        at_ms: u64,
        sender: Option<&str>,
        reserved: bool,
    ) -> bool {
        outboxes.committed(appended, given.clone(), at_ms, reserved);
        let mut noted = false;
        for (client, _) in given
            .zip(appended)
            .filter(|(_, kept)| kept.is_none())
            .map(|(given, _)| given)
        {
            noted = true;
            self.error(PoolError::OutboxExpired {
                client: client.to_string(),
                number: 0,
                at_ms,
                sender: sender.map(ToString::to_string),
            });
        }
        noted
    }

    /// Forget every request the session `key` sent.
    fn forget_replies(&self, key: &str) {
        lock(&self.replies).retain(|_, owner| owner != key);
    }

    /// Forget the requests the session `key` sent that no longer wait.
    fn prune_replies(&self, key: &str, session: &Live<F::Machine, T, E>) {
        let endpoint = lock(&session.endpoint);
        lock(&self.replies).retain(|wire_id, owner| owner != key || endpoint.awaits_reply(wire_id));
    }

    fn error(&self, error: PoolError) {
        lock(&self.errors).push(error);
    }

    /// The journal a write of a session of this machine appends `facts` to
    /// (docs/adr/0114, D1 and D2): the session's own stream, its machine and
    /// its key; none when it says no fact.
    fn journal_of<'a>(&'a self, facts: &'a [Fact<'a>]) -> Option<Journal<'a>> {
        (!facts.is_empty()).then_some(Journal {
            machine: self.machine.name,
            facts,
        })
    }

    fn wall_now(&self) -> u64 {
        lock(&self.environment).now_unix_ms()
    }

    /// The host's two clocks: the wall clock, which the store and its other processes count a
    /// lease by, and the monotonic one, as what it is past the least moment it can tell.
    fn clocks_now(&self) -> (u64, u64) {
        let mut environment = lock(&self.environment);
        let monotonic = environment.now_ms().abs_diff(i64::MIN);
        (environment.now_unix_ms(), monotonic)
    }

    /// Whether this process may answer for `slot`'s key from its memory now, asking the store
    /// nothing: the clocks are read here, so whoever asks has what it answers already.
    fn answers_for(&self, slot: &Slot<F::Machine, T, E>) -> bool {
        let (now, monotonic) = self.clocks_now();
        hold(&slot.lease).answers(now, monotonic, self.config.lease_ttl_ms)
    }
}

/// A fact a session's run said that no durable write appended yet: the engine's entry, and how
/// far the session had read each journal it follows when the run said it (docs/adr/0116, D5).
struct Said {
    entry: JournalEntry,
    read: Vec<Read>,
}

/// How far a session whose checkpoint holds `followed` has read each journal it follows
/// (docs/adr/0114, D4), as a fact it says records it (docs/adr/0116, D5): in the order of the
/// journals' names, each once.
fn reads_of(followed: &BTreeMap<String, u64>) -> Vec<Read> {
    followed
        .iter()
        .map(|(journal, through)| Read {
            journal: journal.clone(),
            through: *through,
        })
        .collect()
}

/// The version each change of `observed` is appended under (docs/adr/0243, D3): the one the source
/// stated, or, for a change it stated none of, the SHA-256 of its record's deterministic CBOR. So a
/// record pulled again unchanged is a repeat of its entry, which the store drops, and a record that
/// changed is a new entry; the store's rule for an observation given no version, one entry per
/// origin, is never reached from a pull.
fn versions_of(observed: &[ObservedChange]) -> Vec<Vec<u8>> {
    observed
        .iter()
        .map(|observed| {
            let change = &observed.change;
            if change.version.is_empty() {
                Sha256::digest(&change.entry.data).to_vec()
            } else {
                change.version.clone()
            }
        })
        .collect()
}

/// The changes `observed` holds, in their order, as a write appends them to their observed streams,
/// each under its version of `versions` ([`versions_of`]): said for nobody, and decided having
/// read nothing, as every observation is.
fn observations_of<'a>(
    observed: &'a [ObservedChange],
    versions: &'a [Vec<u8>],
    blobs: &'a [Vec<Address>],
) -> Vec<Observed<'a>> {
    observed
        .iter()
        .zip(versions)
        .zip(blobs)
        .map(|((observed, version), blobs)| Observed {
            name: observed.stream,
            origin: &observed.change.origin,
            version,
            fact: Fact {
                schema: observed.change.entry.schema,
                revision: observed.change.entry.revision,
                data: FactData::Bytes(&observed.change.entry.data),
                valid_ms: observed.change.entry.valid_ms,
                actor: None,
                read: &[],
                blobs,
            },
        })
        .collect()
}

/// The blobs what a run said and sent names, which a write gives each entry and each envelope its own
/// grants of (docs/adr/0153, D4): one list for each, in their order.
struct Named {
    facts: Vec<Vec<Address>>,
    observed: Vec<Vec<Address>>,
    /// The envelopes for durable clients, and those for sessions over the store.
    sent: Vec<Vec<Address>>,
    queued: Vec<Vec<Address>>,
}

impl Named {
    /// What `facts`, `observed`, `outbound` and `outgoing` name of the blobs `ledger` holds them to;
    /// nothing of a machine that holds none.
    fn of(
        ledger: Option<&Ledger>,
        facts: &[Said],
        observed: &[ObservedChange],
        outbound: &[Unreleased],
        outgoing: &[checkpoint::Append],
    ) -> Self {
        let held = |blobs: &[BlobInTransit]| {
            ledger.map_or_else(Vec::new, |ledger| ledger.addresses(blobs))
        };
        let of_event =
            |envelope: &[u8]| ledger.map_or_else(Vec::new, |ledger| ledger.addresses_of(envelope));
        Self {
            facts: facts.iter().map(|said| held(&said.entry.blobs)).collect(),
            observed: observed
                .iter()
                .map(|observed| held(&observed.change.entry.blobs))
                .collect(),
            sent: outbound
                .iter()
                .map(|sent| of_event(&sent.envelope))
                .collect(),
            queued: outgoing
                .iter()
                .map(|sent| of_event(&sent.envelope))
                .collect(),
        }
    }
}

/// The facts `said` holds, in their order, as a write appends them, each with the blobs of `blobs` it
/// names.
fn facts_of<'a>(said: &'a [Said], blobs: &'a [Vec<Address>]) -> Vec<Fact<'a>> {
    said.iter()
        .zip(blobs)
        .map(|(Said { entry, read }, blobs)| Fact {
            schema: entry.schema,
            revision: entry.revision,
            data: FactData::Bytes(&entry.data),
            valid_ms: entry.valid_ms,
            // docs/adr/0116, D7: who the fact was said for, as the engine recorded it from the
            // person the edge stamped on the event that began the macrostep.
            actor: entry.principal.as_deref().map(|person| Actor {
                instance: &person.instance,
                issuer: &person.issuer,
                subject: &person.subject,
                proved_ms: person.proved_ms,
                method: &person.method,
            }),
            // docs/adr/0116, D5: what the decision had read of the journals the session follows.
            read: read.as_slice(),
            blobs,
        })
        .collect()
}

/// The persons `revoked` holds, as a write names whom it ends (docs/adr/0238, step 8).
fn persons_of(revoked: &[RevokedPerson]) -> Vec<PersonKey<'_>> {
    revoked
        .iter()
        .map(|person| PersonKey {
            issuer: &person.issuer,
            subject: &person.subject,
        })
        .collect()
}

/// An envelope a checkpoint held for a client with a durable outbox, with the client, as a write is
/// given it ([`Pool::given`]).
fn given_of(unreleased: &Unreleased) -> (&str, &[u8]) {
    (&unreleased.peer, &unreleased.envelope)
}

/// The incarnation an envelope was made under, of what its edge `judged` ([`Input::Envelope`]).
fn made_under(judged: Option<(u64, Standing)>) -> Option<u64> {
    judged.map(|(made_under, _)| made_under)
}

/// The incarnations `under` holds, each with its member's name, as a write names them
/// (docs/adr/0113, D5).
fn unders(under: &BTreeSet<(String, u64)>) -> Vec<Under<'_>> {
    under
        .iter()
        .map(|(member, incarnation)| Under {
            member: member.as_str(),
            incarnation: *incarnation,
        })
        .collect()
}

/// Settle every receipt of `receipts` as `fate`, and forget them.
fn settle_all(receipts: &mut Vec<Receipt>, fate: Fate) {
    for receipt in receipts.drain(..) {
        receipt.settle(fate);
    }
}

/// The ids of the sessions of `machine`'s tree, its root and every running
/// child its state holds at `wall_now_ms`, that started a host-run `<invoke>`:
/// the only ones a host keeps first results under (docs/adr/0109, D13), and
/// which the write that removes the session deletes them for. Empty when the
/// machine cannot be saved now.
fn sessions_with_host_starts<M: SessionMachine>(machine: &M, wall_now_ms: u64) -> Vec<String> {
    fn gather(state: &SavedState, into: &mut Vec<String>) {
        if !state.host_invoke_starts.is_empty() && !state.session_id.is_empty() {
            into.push(state.session_id.clone());
        }
        if let SavedInvokes::Resumed(children) = &state.invokes {
            for child in children {
                gather(&child.session, into);
            }
        }
    }
    let mut ids = Vec::new();
    // Without the tables a store keeps by their rows, which name no session.
    let room = staging::Extents::SHARED.room();
    if let Ok((state, _)) = machine.save_rows(wall_now_ms, room) {
        gather(&state, &mut ids);
    }
    ids
}

/// The positions of the entries `machine` carries out (`sce:for`, docs/adr/0243, D6): the last its
/// session took, as `followed` holds it, of each journal its calls are made for.
fn carried_out<'a, M: SessionMachine>(
    machine: &'a M,
    followed: &'a BTreeMap<String, u64>,
) -> impl Iterator<Item = u64> + 'a {
    machine
        .carries()
        .iter()
        .filter_map(|journal| followed.get(*journal).copied())
}

/// Whether a session whose store holds `state` may start `operation` again (docs/adr/0150, the
/// amendment of 2026-12-27): an invocation the state holds running, which a restore starts again
/// under its number, and a call made for one of the entries `carried` it carries out, which its
/// document may start again too. An invocation that ended is started no more: the next start of its
/// `<invoke>` takes the next number, and a child started again another id.
fn started_again(operation: &OperationIdentity<'_>, state: &SavedState, carried: &[u64]) -> bool {
    match operation {
        OperationIdentity::Invocation(made) => {
            state.runs_host_invoke(made.session, made.invoke, made.start)
        }
        OperationIdentity::Fact(made) => carried.contains(&made.position),
    }
}

/// The time a save has that no stop makes: as long as it takes.
fn no_deadline() -> bool {
    true
}

/// The fence of the lease `slot` holds, if it holds one.
fn fence_of<M, T, E>(slot: &Slot<M, T, E>) -> Option<u64> {
    hold(&slot.lease).fence()
}

/// Take `slot` out of `table`, if it is still the session the table holds for
/// its key, the slot of its serial: a newer one for the key stays.
fn remove_slot<M, T, E>(table: &mut Table<M, T, E>, slot: &Slot<M, T, E>) {
    if table
        .get(&slot.key)
        .is_some_and(|current| current.serial == slot.serial)
    {
        table.remove(&slot.key);
    }
}

/// The most characters of what is no position a refusal quotes it in: twice those of the last one.
const QUOTED_DIGITS: usize = 40;

/// What an envelope is asked at (docs/adr/0116, D5): a position of the journals its receiver
/// follows, and the store that keeps them.
struct AskedAt<'a> {
    position: u64,
    journal: &'a dyn JournalStore,
}

/// The position of a journal the field `field` of `text`, a JSON object, holds
/// (docs/adr/0116, D5): `None` when it has no such field or holds `null` in it; refused when it
/// holds anything but an unsigned integer that fits a position. The field is a `uint64`, which a
/// machine writes as the text of its digits; a number is read too, as every payload's reader does.
fn position_in(text: &str, field: &str) -> Result<Option<u64>, String> {
    let data = json::parse(text).map_err(|error| alloc::format!("its data is {error}"))?;
    let (digits, form) = match data.member(field) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(digits)) => (digits, "number"),
        Some(Value::Text(digits)) => (digits, "text"),
        Some(_) => {
            return Err(alloc::format!(
                "its field '{field}' is no position of a journal"
            ))
        }
    };
    // The parser takes a '+', which no writer of a 64-bit integer puts before its digits.
    if let (Ok(position), false) = (digits.parse::<u64>(), digits.starts_with('+')) {
        return Ok(Some(position));
    }
    // Quoted only while it is short: a number and a text are as long as their sender wrote them,
    // and the refusal goes back to the sender in a text of its own bound. A text is quoted with its
    // control characters escaped, since the host writes the refusal in its log.
    let held = if digits.len() > QUOTED_DIGITS {
        alloc::format!("a {form} of {} characters", digits.chars().count())
    } else if matches!(data.member(field), Some(Value::Text(_))) {
        alloc::format!("{digits:?}")
    } else {
        digits.clone()
    };
    Err(alloc::format!(
        "its field '{field}' is {held}, which is no position of a journal"
    ))
}

/// The appends to queues `outgoing` makes (docs/adr/0182, D2), in its order, each with the blobs of
/// `blobs` its envelope names.
fn enqueues_of<'a>(
    outgoing: &'a [checkpoint::Append],
    blobs: &'a [Vec<Address>],
) -> Vec<Enqueue<'a>> {
    outgoing
        .iter()
        .zip(blobs)
        .map(|(outgoing, blobs)| Enqueue {
            receiver: &outgoing.receiver,
            key: &outgoing.key,
            envelope: FactData::Bytes(&outgoing.envelope),
            blobs,
        })
        .collect()
}

/// The request `envelope` is, if it is one.
fn request_of(envelope: &Envelope<'_>) -> Option<Request> {
    if envelope.pattern != PatternKind::RpcRequest {
        return None;
    }
    let invoke_id: [u8; 16] = envelope.invoke_id?.into();
    Some(Request {
        invoke_id,
        event: envelope.event_type.to_string(),
    })
}

/// The wire `invoke_id` of the request `bytes` are, if they are one.
fn request_id(bytes: &[u8]) -> Option<[u8; 16]> {
    let envelope = Envelope::decode(&mut SceCursor::new(bytes)).ok()?;
    request_of(&envelope).map(|request| request.invoke_id)
}

/// The reply that ends `request` with `status`: from `machine`, named as the
/// request's reply by the event-name convention (`service.request.X` is
/// answered by `service.response.X`), with `reason` as its message.
fn refusal_envelope(
    machine: &str,
    request: &Request,
    status: RpcStatus,
    reason: &str,
    id: [u8; 16],
) -> Result<Vec<u8>, RouterError> {
    let event = response_to(&request.event);
    Ok(Envelope {
        datacontenttype: PayloadCodec::None,
        rpc_status: Some(status),
        rpc_error_message: Some(within(reason)?),
        ..reply_envelope(machine, &event, request, &id)?
    }
    .encode_to_vec())
}

/// What every reply to `request` the pool makes itself says, as `event` from `machine`: the id of
/// the envelope and whose request it answers.
fn reply_envelope<'a>(
    machine: &'a str,
    event: &'a str,
    request: &'a Request,
    id: &'a [u8; 16],
) -> Result<Envelope<'a>, RouterError> {
    Ok(Envelope {
        id: id.into(),
        source: within(machine)?,
        event_type: within(event)?,
        pattern: PatternKind::RpcReply,
        invoke_id: Some((&request.invoke_id).into()),
        ..Envelope::new()
    })
}

/// `mutex`'s value, whatever a thread that panicked while it held it left:
/// every value here is changed in steps that leave it whole.
fn lock<V>(mutex: &Mutex<V>) -> MutexGuard<'_, V> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// [`lock`], for a lock of [`sync`]: one the loom models explore.
fn hold<V>(mutex: &sync::Mutex<V>) -> sync::MutexGuard<'_, V> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The value of `mutex`, a lock of [`sync`], or `None` while another
/// thread holds it.
fn try_hold<V>(mutex: &sync::Mutex<V>) -> Option<sync::MutexGuard<'_, V>> {
    match mutex.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoint::{MESH_PROCESSOR_TYPE, MESH_RPC_INVOKE_TYPE};
    use crate::inbound::Delivery;
    use crate::peers::{Instances, KeyFrom, OpenPeer, Peer, PeerLink};
    use crate::router::{PeerConfig, Responders};
    use crate::rpc::MESH_EVENT_PARAM;
    use alloc::vec;
    use sce_rust_metrics::recording::Recording;
    use sce_rust_runtime::saved_state::{SavedAct, SavedHostSend, SavedInvokes, SavedSend};
    use sce_rust_runtime::{HostInvokeRequest, HostSendRequest};
    use sce_rust_session_store::{
        Change, Due, Lease, MemoryStore, Stage, Staged, Stored, TableRow, ValueStore, Write,
        Written,
    };
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Condvar;
    use std::time::{Duration, Instant};

    mod addressed;
    mod asking;
    mod away;
    mod carrying;
    mod dropping;
    mod exchanges;
    mod failing;
    mod following;
    mod journal;
    mod keeping;
    mod keeping_rows;
    mod opening;
    mod pulling;
    mod queuing;
    mod reading;
    mod reading_pages;
    mod renewing;
    mod revoking;
    mod stopping;
    mod taking;
    mod together;
    mod unsaved;
    mod unwritten;

    /// The wall clock every test starts at.
    const T0: u64 = 1_700_000_000_000;

    /// How many members a room admits: the rule the room's document owns.
    const LIMIT: u32 = 3;

    /// The clocks every handle of one test reads, and envelope ids that never
    /// repeat across them. The two tell one time until the wall clock is set.
    #[derive(Clone)]
    struct Clock {
        now: Arc<AtomicU64>,
        monotonic: Arc<AtomicU64>,
        ids: Arc<AtomicU64>,
    }

    impl Clock {
        fn new() -> Self {
            Self {
                now: Arc::new(AtomicU64::new(T0)),
                monotonic: Arc::new(AtomicU64::new(T0)),
                ids: Arc::new(AtomicU64::new(0)),
            }
        }

        fn advance(&self, ms: u64) {
            self.now.fetch_add(ms, Ordering::SeqCst);
            self.monotonic.fetch_add(ms, Ordering::SeqCst);
        }

        /// Set the wall clock to `moment`, as an administrator or a time
        /// service does; the monotonic clock knows nothing of it.
        fn set_wall(&self, moment: u64) {
            self.now.store(moment, Ordering::SeqCst);
        }

        fn at(&self) -> u64 {
            self.now.load(Ordering::SeqCst)
        }
    }

    impl Environment for Clock {
        fn now_ms(&mut self) -> i64 {
            i64::try_from(self.monotonic.load(Ordering::SeqCst)).unwrap_or(i64::MAX)
        }
        fn now_unix_ms(&mut self) -> u64 {
            self.at()
        }
        fn envelope_id(&mut self) -> [u8; 16] {
            let n = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
            let mut id = [0xA5; 16];
            id[8..].copy_from_slice(&n.to_be_bytes());
            id
        }
        fn jitter_draw(&mut self) -> i64 {
            0
        }
    }

    /// A transport that records what it was handed; its clones share the
    /// record.
    #[derive(Clone, Default)]
    struct Wire(Handed);

    /// What a test's transport was handed, by peer, in order, shared by its clones.
    type Handed = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

    impl Transport for Wire {
        fn transmit(&mut self, peer: &str, bytes: &[u8]) -> Result<(), TransportFailure> {
            lock(&self.0).push((peer.to_string(), bytes.to_vec()));
            Ok(())
        }

        fn transmit_to(
            &mut self,
            peer: &str,
            member: &str,
            _bytes: &[u8],
        ) -> Result<(), TransportFailure> {
            unreachable!("no session of these tests binds a causal group, so none answers {member} of {peer}")
        }
    }

    /// An envelope a test's transport was handed, as much of it as the tests
    /// read.
    #[derive(Debug)]
    struct Sent {
        /// The envelope's id: what a receiver's duplicate window knows a copy by.
        id: [u8; 16],
        peer: String,
        event: String,
        pattern: PatternKind,
        status: Option<RpcStatus>,
        wire_id: Option<[u8; 16]>,
        /// Why a request was answered with a failure status.
        reason: Option<String>,
        data: String,
    }

    impl Wire {
        /// What the transport was handed since the last call, in order.
        fn take(&self) -> Vec<Sent> {
            core::mem::take(&mut *lock(&self.0))
                .into_iter()
                .map(|(peer, bytes)| {
                    let envelope =
                        Envelope::decode(&mut SceCursor::new(&bytes)).expect("an envelope");
                    Sent {
                        id: envelope.id.into(),
                        peer,
                        event: envelope.event_type.to_string(),
                        pattern: envelope.pattern,
                        status: envelope.rpc_status,
                        wire_id: envelope.invoke_id.map(Into::into),
                        reason: envelope.rpc_error_message.map(|reason| reason.to_string()),
                        data: String::from_utf8_lossy(envelope.data.as_slice()).into_owned(),
                    }
                })
                .collect()
        }
    }

    /// What the room machines of one test report.
    #[derive(Default)]
    struct Probe {
        /// The key of each room machine inside `run` now.
        running: Mutex<Vec<String>>,
        /// Whether two runs of one key were ever inside `run` at once.
        overlapped: AtomicBool,
        /// How many runs reached the meeting point, and its signal.
        met: Mutex<u32>,
        arrived: Condvar,
        /// What each run that reached the meeting point saw there.
        meetings: Mutex<Vec<u32>>,
        started: AtomicU64,
        /// Whether a room is refused where it is started.
        refuses_start: AtomicBool,
        restored: AtomicU64,
        /// The answers of the requests the rooms sent, by room.
        answers: Mutex<Vec<(String, String)>>,
        /// The events a room was told and has no transition for.
        unhandled: Mutex<Vec<String>>,
        /// Whom each of those came from: its `_event.origin` past `mesh://`.
        unhandled_from: Mutex<Vec<String>>,
        /// The `error.communication` events a room was told, each its room, its
        /// `_event.sendid` and its data.
        failed: Mutex<Vec<(String, String, String)>>,
    }

    impl Probe {
        fn enter(&self, key: &str) {
            let mut running = lock(&self.running);
            if running.iter().any(|running| running == key) {
                self.overlapped.store(true, Ordering::SeqCst);
            }
            running.push(key.to_string());
        }

        fn leave(&self, key: &str) {
            let mut running = lock(&self.running);
            if let Some(at) = running.iter().position(|running| running == key) {
                running.remove(at);
            }
        }

        /// Wait, at most five seconds, until two runs reached this point, and
        /// record how many had.
        fn meet(&self) {
            let mut met = lock(&self.met);
            *met += 1;
            self.arrived.notify_all();
            let deadline = Instant::now() + Duration::from_secs(5);
            while *met < 2 {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                met = self
                    .arrived
                    .wait_timeout(met, left)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
            let seen = *met;
            drop(met);
            lock(&self.meetings).push(seen);
        }
    }

    /// The target a room writes to reach `peer`, an `_event.origin` past its `mesh://`: the origin
    /// of an instance as it was given, and a bound peer by its name.
    fn address_of(peer: &str) -> String {
        if peer.contains('/') {
            alloc::format!("mesh://{peer}")
        } else {
            alloc::format!("#{peer}")
        }
    }

    /// A room's machine, written by hand in the shape a generated one has to
    /// the pool: it reads what its endpoint tells it, answers requests through
    /// its endpoint, and keeps reminders that come due on the wall clock.
    struct Room {
        key: String,
        members: u32,
        /// When each reminder comes due, and the peer it is for.
        reminders: Vec<(u64, String)>,
        /// The request a `service.request.relay` made that the room still owes its answer
        /// to: the peer it came from, and its `_event.invokeid`.
        answering: Option<(String, String)>,
        closed: bool,
        endpoint: SessionEndpoint<Wire, Clock>,
        probe: Arc<Probe>,
    }

    impl Room {
        fn send(&self, peer: &str, event: &str, data: &str, invoke_id: &str) {
            lock(&self.endpoint).send(&HostSendRequest {
                processor_type: MESH_PROCESSOR_TYPE.to_string(),
                event_name: event.to_string(),
                target: address_of(peer),
                event_data: data.to_string(),
                invoke_id: invoke_id.to_string(),
                ..HostSendRequest::default()
            });
        }

        /// docs/adr/0182: ask the peer the field `to` of `data` names to admit to the room
        /// its field `join` names.
        fn ask_to_join(&self, data: &str) {
            let field = |name: &str| {
                json::parse(data)
                    .ok()
                    .and_then(|data| match data.member(name) {
                        Some(Value::Text(text)) => Some(text.clone()),
                        _ => None,
                    })
                    .unwrap_or_default()
            };
            let join = alloc::format!(r#"{{"room":{}}}"#, json::quote(&field("join")));
            self.send(&field("to"), "service.request.join", &join, "");
        }

        /// docs/adr/0116, "Amendment of 2026-12-25": ask the decider of the room the field `join`
        /// of `data` names, at the peer of its field `to`, what its field `at` carries as the
        /// position, by a send whose id is the text of its field `id`. The request carries it in
        /// `after`, a name of its own: a pool that reads `after` of what it is asked reads none in
        /// `data`.
        fn ask_after(&self, data: &str) {
            let data = json::parse(data).expect("the client's data");
            let text = |name: &str| match data.member(name) {
                Some(Value::Text(text)) => text.clone(),
                other => panic!("'{name}' is {other:?}"),
            };
            let after = data
                .member("at")
                .map_or_else(|| "null".to_string(), json::write);
            lock(&self.endpoint).send(&HostSendRequest {
                processor_type: MESH_PROCESSOR_TYPE.to_string(),
                event_name: "ask".to_string(),
                target: alloc::format!("#{}", text("to")),
                send_id: text("id"),
                event_data: alloc::format!(
                    r#"{{"room":{},"after":{after}}}"#,
                    json::quote(&text("join"))
                ),
                ..HostSendRequest::default()
            });
        }

        /// Start a request of the peer the target `src` names.
        fn ask_of(&self, src: &str) {
            let mut params = std::collections::HashMap::new();
            params.insert(
                MESH_EVENT_PARAM.to_string(),
                vec!["service.request.lookup".to_string()],
            );
            let started = lock(&self.endpoint).invoke(&HostInvokeRequest {
                processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
                invoke_id: "lookup".to_string(),
                src: src.to_string(),
                params,
                token: 1,
                ..HostInvokeRequest::default()
            });
            assert!(started.refusal.is_none(), "{started:?}");
        }
    }

    impl SessionMachine for Room {
        fn run(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool {
            self.probe.enter(&self.key);
            let mut stepped = false;
            for call in calls {
                stepped = true;
                let event = match call {
                    EngineCall::Raise(event) => event,
                    EngineCall::EndInvoke { data, .. } => {
                        lock(&self.probe.answers).push((self.key.clone(), data));
                        continue;
                    }
                };
                let peer = event
                    .metadata
                    .origin_address()
                    .strip_prefix("mesh://")
                    .unwrap_or_default()
                    .to_string();
                let invoke_id = event.metadata.invoke_id.clone();
                match event.name.as_str() {
                    "service.request.join" => {
                        // Read, wait, write: a second run of the room between
                        // the two would admit past the limit.
                        let members = self.members;
                        std::thread::sleep(Duration::from_millis(2));
                        let admitted = members < LIMIT;
                        if admitted {
                            self.members = members + 1;
                        }
                        let answer = alloc::format!(
                            r#"{{"admitted":{admitted},"members":{}}}"#,
                            self.members
                        );
                        self.send(&peer, "service.response.join", &answer, &invoke_id);
                    }
                    "service.request.leave" => {
                        self.members = self.members.saturating_sub(1);
                        let answer = alloc::format!(r#"{{"members":{}}}"#, self.members);
                        self.send(&peer, "service.response.leave", &answer, &invoke_id);
                    }
                    "service.request.meet" => {
                        self.probe.meet();
                        self.send(&peer, "service.response.meet", "{}", &invoke_id);
                    }
                    "remind" => {
                        let after = json::parse(&event.metadata.data)
                            .ok()
                            .and_then(|data| match data.member("after_ms") {
                                Some(Value::Number(ms)) => ms.parse::<u64>().ok(),
                                _ => None,
                            })
                            .unwrap_or(0);
                        self.reminders.push((wall_now_ms + after, peer));
                    }
                    "ask" => self.ask_of("#other"),
                    // A request of the address the client's event carries as data.
                    "ask.at" => {
                        let data = json::parse(&event.metadata.data).expect("the client's data");
                        match data.member("at") {
                            Some(Value::Text(address)) => self.ask_of(address),
                            other => panic!("'at' is {other:?}"),
                        }
                    }
                    "forward" => self.ask_to_join(&event.metadata.data),
                    "ask.after" => self.ask_after(&event.metadata.data),
                    // A request answered in a later macrostep (SCE_MESH.md section 10.7): the
                    // room keeps whom it answers and the request's invokeid in its state, and
                    // asks the peer for what the answer needs.
                    "service.request.relay" => {
                        self.answering = Some((peer, invoke_id));
                        self.ask_to_join(&event.metadata.data);
                    }
                    // The answer it waited for: the request it kept is answered now, under
                    // the invokeid it kept, not the one of the event being handled.
                    "service.response.join" if self.answering.is_some() => {
                        let (asker, asked) = self.answering.take().unwrap_or_default();
                        self.send(
                            &asker,
                            "service.response.relay",
                            &event.metadata.data,
                            &asked,
                        );
                    }
                    "close" => self.closed = true,
                    other => {
                        if other == "error.communication" {
                            lock(&self.probe.failed).push((
                                self.key.clone(),
                                event.metadata.send_id.clone(),
                                event.metadata.data.clone(),
                            ));
                        }
                        lock(&self.probe.unhandled).push(other.to_string());
                        lock(&self.probe.unhandled_from).push(peer);
                    }
                }
            }
            let (due, waiting): (Vec<_>, Vec<_>) = core::mem::take(&mut self.reminders)
                .into_iter()
                .partition(|(due, _)| *due <= wall_now_ms);
            self.reminders = waiting;
            for (_, peer) in due {
                stepped = true;
                let data = alloc::format!(r#"{{"room":{}}}"#, json::quote(&self.key));
                self.send(&peer, "reminded", &data, "");
            }
            self.probe.leave(&self.key);
            stepped
        }

        /// The room as a generated `save_at` gives a machine: its members as
        /// a variable, and each reminder as a delayed send waiting, earliest
        /// first, so that the checkpoint's earliest due is the first
        /// reminder's.
        fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
            let mut pending: Vec<SavedSend> = self
                .reminders
                .iter()
                .map(|(due, peer)| SavedSend {
                    due: *due,
                    act: SavedAct::Host(SavedHostSend {
                        processor_type: MESH_PROCESSOR_TYPE.to_string(),
                        event: "reminded".to_string(),
                        target: address_of(peer),
                        send_id: alloc::format!("reminder-{due}"),
                        ..SavedHostSend::default()
                    }),
                })
                .collect();
            pending.sort_by_key(|send| send.due);
            let mut variables = vec![(
                "members".to_string(),
                Value::Number(self.members.to_string()),
            )];
            if let Some((asker, asked)) = &self.answering {
                variables.push(("asker".to_string(), Value::Text(asker.clone())));
                variables.push(("asked".to_string(), Value::Text(asked.clone())));
            }
            Ok(SavedState {
                shape: "room".to_string(),
                configuration: vec!["open".to_string()],
                current: "open".to_string(),
                variables,
                history: Vec::new(),
                pending,
                invokes: SavedInvokes::Resumed(Vec::new()),
                session_id: alloc::format!("room-{}", self.key),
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
            })
        }

        fn finished(&self) -> bool {
            self.closed
        }
    }

    /// The request a saved room still owes its answer to: the peer it came from and its
    /// `_event.invokeid`, as `save` keeps them; `None` for a room that owes none.
    fn answering_of(state: &SavedState) -> Option<(String, String)> {
        let text = |id: &str| match state.variable(id) {
            Ok(Value::Text(text)) => Some(text.clone()),
            _ => None,
        };
        Some((text("asker")?, text("asked")?))
    }

    /// The members and reminders of a saved room.
    fn room_of(state: &SavedState) -> Result<(u32, Vec<(u64, String)>), String> {
        let members = match state.variable("members") {
            Ok(Value::Number(digits)) => {
                digits.parse::<u32>().map_err(|error| error.to_string())?
            }
            other => return Err(alloc::format!("its members are {other:?}")),
        };
        let reminders = state
            .pending
            .iter()
            .map(|send| match &send.act {
                SavedAct::Host(host) => host
                    .target
                    .strip_prefix("mesh://")
                    .or_else(|| host.target.strip_prefix('#'))
                    .map(|peer| (send.due, peer.to_string()))
                    .ok_or_else(|| "a reminder for no peer".to_string()),
                other => Err(alloc::format!("a reminder that is {other:?}")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((members, reminders))
    }

    /// The members of the room `store` holds under `key`, read from its last
    /// durable checkpoint.
    fn stored_members(store: &MemoryStore, key: &str) -> u32 {
        let loaded = checkpoint::load(store, key).expect("read").expect("saved");
        room_of(&loaded.checkpoint.state).expect("a room").0
    }

    struct Rooms {
        probe: Arc<Probe>,
    }

    impl SessionFactory<Wire, Clock> for Rooms {
        type Machine = Room;

        fn start(
            &self,
            tenure: &Arc<Tenure>,
            endpoint: &SessionEndpoint<Wire, Clock>,
            _wall_now_ms: u64,
        ) -> Result<Room, String> {
            self.probe.started.fetch_add(1, Ordering::SeqCst);
            if self.probe.refuses_start.load(Ordering::SeqCst) {
                return Err("its parts are not there".to_string());
            }
            Ok(Room {
                key: tenure.key().to_string(),
                members: 0,
                reminders: Vec::new(),
                answering: None,
                closed: false,
                endpoint: Arc::clone(endpoint),
                probe: Arc::clone(&self.probe),
            })
        }

        fn restore(
            &self,
            tenure: &Arc<Tenure>,
            state: &SavedState,
            endpoint: &SessionEndpoint<Wire, Clock>,
            _wall_now_ms: u64,
        ) -> Result<Room, String> {
            let (members, reminders) = room_of(state)?;
            self.probe.restored.fetch_add(1, Ordering::SeqCst);
            Ok(Room {
                key: tenure.key().to_string(),
                members,
                reminders,
                answering: answering_of(state),
                closed: false,
                endpoint: Arc::clone(endpoint),
                probe: Arc::clone(&self.probe),
            })
        }
    }

    const CLIENT: PeerConfig = PeerConfig {
        transport: "wss",
        buffer: None,
        retry: None,
        stamp_sequence: false,
        delivery: Delivery {
            dedup: true,
            ordered: false,
        },
        responders: Responders::Named(&["client"]),
        deadline_ms: None,
        reply_events: &[
            "service.response.join",
            "service.response.leave",
            "service.response.meet",
            "service.response.relay",
        ],
        causal: None,
    };

    /// The rooms server: one session per room, keyed by the `room` field of
    /// what a client sends, idle after a second.
    const ROOMS: Machine = Machine {
        name: "rooms",
        dedup_window: 64,
        gap_timeout_ms: 50,
        peers: &[
            Peer {
                name: "client",
                config: CLIENT,
                link: PeerLink::WssAccept { keepalive_ms: None },
            },
            Peer {
                name: "other",
                config: PeerConfig {
                    responders: Responders::Named(&["other"]),
                    reply_events: &[],
                    ..CLIENT
                },
                link: PeerLink::WssDial {
                    url: "wss://other.example",
                    keepalive_ms: None,
                },
            },
        ],
        open_peers: &[],
        instances: Instances::One,
        sessions: Some(ROOMS_SESSIONS),
    };

    /// [`ROOMS`] as a machine that is one session, whose key is the empty key (deploy.yaml
    /// `sessions: { key_from: none }`, docs/adr/0114, D4).
    const ONE_ROOM: Machine = Machine {
        sessions: Some(Sessions {
            key_from: KeyFrom::One,
            max_key_bytes: 0,
            ..ROOMS_SESSIONS
        }),
        ..ROOMS
    };

    /// How [`ROOMS`] is pooled: by its `room` field, idle after a second, with
    /// deploy.yaml's default bounds.
    const ROOMS_SESSIONS: Sessions = Sessions {
        key_from: KeyFrom::Field("room"),
        max_key_bytes: 16,
        idle_ms: 1_000,
        max_live: 100_000,
        max_inbox: 64,
        commit_delay_us: 0,
        follows: crate::peers::Follows::NONE,
        position_from: None,
        observes: None,
        subscribable: &[],
        readable: &[],
    };

    /// [`ROOMS`] holding at most `max_live` sessions in memory and
    /// `max_inbox` envelopes in one session's inbox.
    fn rooms_bounded(max_live: u32, max_inbox: u32) -> Machine {
        Machine {
            sessions: Some(Sessions {
                max_live,
                max_inbox,
                ..ROOMS_SESSIONS
            }),
            ..ROOMS
        }
    }

    const LEASE_TTL_MS: u64 = 10_000;

    /// A pool of [`ROOMS`] as the process `owner` serves it over `store`, its
    /// links up, and the transport it sends through.
    fn pool(
        owner: &str,
        store: &MemoryStore,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        pool_over(owner, Arc::new(store.clone()), clock, probe)
    }

    /// A pool of [`ROOMS`] as [`pool`] makes one, kept in `store`.
    fn pool_over(
        owner: &str,
        store: Arc<impl SessionStore + 'static>,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        pool_of(ROOMS, owner, store, clock, probe)
    }

    /// A pool of `machine`, a deployment of the rooms, as [`pool`] makes one,
    /// kept in `store`.
    fn pool_of(
        machine: Machine,
        owner: &str,
        store: Arc<impl SessionStore + 'static>,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        pool_with(machine, owner, store, clock, probe, Wire::default())
    }

    /// A pool of `machine` as [`pool_of`] makes one, sending through `wire`.
    fn pool_with(
        machine: Machine,
        owner: &str,
        store: Arc<impl SessionStore + 'static>,
        clock: &Clock,
        probe: &Arc<Probe>,
        wire: Wire,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        let pool = Pool::new(
            machine,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::clone(probe),
            },
            PoolStores::of(store),
            wire.clone(),
            clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        pool.peer_ready("other");
        (pool, wire)
    }

    /// Sixteen bytes that differ in their last four by `n`.
    fn id(tag: u8, n: u32) -> [u8; 16] {
        let mut id = [tag; 16];
        id[12..].copy_from_slice(&n.to_be_bytes());
        id
    }

    /// The `n`th envelope from the client: `event` with `data`, a request
    /// under the wire invoke id `id(0x22, n)` when `request`.
    fn from_client(event: &str, data: &str, n: u32, request: bool) -> Vec<u8> {
        let envelope_id = id(0x11, n);
        let wire_id = id(0x22, n);
        Envelope {
            id: (&envelope_id).into(),
            source: within("client").unwrap(),
            event_type: within(event).unwrap(),
            pattern: if request {
                PatternKind::RpcRequest
            } else {
                PatternKind::FireForget
            },
            datacontenttype: PayloadCodec::Json,
            data: within(data.as_bytes()).unwrap(),
            invoke_id: request.then(|| (&wire_id).into()),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    fn join(room: &str, n: u32) -> Vec<u8> {
        from_client(
            "service.request.join",
            &alloc::format!(r#"{{"room":"{room}"}}"#),
            n,
            true,
        )
    }

    /// Place `bytes` from the client and run the session they name.
    fn deliver(pool: &Pool<Rooms, Wire, Clock>, bytes: Vec<u8>) -> String {
        let key = pool.receive("client", bytes).expect("placed in a session");
        pool.run(&key);
        key
    }

    /// [`ROOMS`] whose sessions publish their `members` to the client (docs/adr/0152, D1), a
    /// number of 32 bits.
    const PUBLISHING: Machine = Machine {
        sessions: Some(Sessions {
            subscribable: PUBLISHED,
            ..ROOMS_SESSIONS
        }),
        ..ROOMS
    };
    const PUBLISHED: &[crate::peers::Subscribable] = &[crate::peers::Subscribable {
        value: "members",
        audience: &["client"],
        tombstones: 4,
        tombstone_retention_ms: 60_000,
        record: r#"{"uint":32}"#,
    }];

    /// docs/adr/0152, D2: a machine whose sessions publish values is pooled only where their
    /// changelogs are kept, and refused by name elsewhere. Red if `Pool::new` builds a pool that
    /// would leave the values unwritten.
    #[test]
    fn a_pool_that_cannot_keep_its_values_is_refused() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let built = Pool::new(
            PUBLISHING,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::clone(&probe),
            },
            PoolStores::of(Arc::new(store)),
            Wire::default(),
            clock,
            sce_rust_metrics::none(),
        );
        match built {
            Err(PoolConfigError::Missing { machine, parts }) => {
                assert_eq!(
                    (machine.as_str(), parts),
                    ("rooms", vec![StorePart::Values])
                );
            }
            Err(other) => panic!("expected the values missing, got {other:?}"),
            Ok(_) => panic!("a publishing machine pooled where its values are not kept"),
        }
    }

    /// docs/adr/0152, D2 and D5: a pool whose sessions publish a value writes the value's
    /// changelog with the checkpoint that made it: the first starts it with the value's one row,
    /// a later one changes the row when the value moved and writes nothing when it did not, and
    /// each change is told to the server with the version of the write that kept it. Red if a
    /// checkpoint leaves the changelog unwritten, starts it again, or tells of a value that did
    /// not move.
    #[test]
    fn a_publishing_pool_writes_each_value_with_the_checkpoint_that_made_it() {
        use sce_rust_session_store::{Cursor, Owed};
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let pool = Pool::new(
            PUBLISHING,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::clone(&probe),
            },
            PoolStores::of(Arc::new(store.clone())).members().values(),
            Wire::default(),
            clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a publishing pool: {error:?}"));
        pool.peer_ready("client");
        pool.peer_ready("other");
        let told: Arc<Mutex<Vec<(String, String, u64)>>> = Arc::default();
        let watched = Arc::clone(&told);
        pool.values()
            .expect("the pool keeps its values")
            .watch(Arc::new(move |key: &str, value: &str, version: u64| {
                lock(&watched).push((key.to_string(), value.to_string(), version));
            }));
        let of = Published {
            value: "members",
            viewer: "",
        };
        let row = |store: &MemoryStore| match store.owed("r1", of, Cursor::Nothing, 8) {
            Ok(Some(Owed::Page {
                rows, last: true, ..
            })) => {
                assert_eq!(rows.len(), 1, "{rows:?}");
                assert_eq!(rows[0].key, crate::values::ONE_ROW);
                rows[0].bytes.clone()
            }
            other => panic!("expected the value's one page, got {other:?}"),
        };

        deliver(&pool, join("r1", 0));
        let started = store
            .changelog("r1", of)
            .expect("read")
            .expect("the first checkpoint starts the changelog");
        assert_eq!(row(&store), [1], "one member");
        assert_eq!(
            *lock(&told),
            [("r1".to_string(), "members".to_string(), started.changed)]
        );

        deliver(&pool, join("r1", 1));
        let changed = store.changelog("r1", of).expect("read").expect("held");
        assert_eq!(changed.generation, started.generation, "not started again");
        assert!(changed.changed > started.changed);
        assert_eq!(row(&store), [2], "two members");
        assert_eq!(lock(&told).len(), 2);

        // A reminder moves the session, not its members: nothing is written of the value.
        deliver(
            &pool,
            from_client("remind", r#"{"room":"r1","after_ms":60000}"#, 2, false),
        );
        assert_eq!(
            store.changelog("r1", of).expect("read").expect("held"),
            changed
        );
        assert_eq!(lock(&told).len(), 2, "{:?}", lock(&told));
        assert!(pool.take_errors().is_empty());
    }

    /// The requests of one key are taken one at a time, however many threads
    /// deliver and run them: the room never admits more than its limit, one
    /// session holds the key, and no two runs of it overlap.
    #[test]
    fn one_key_takes_its_requests_one_at_a_time_and_its_limit_holds() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        let pool = Arc::new(pool);
        let threads: Vec<_> = (0..12u32)
            .map(|n| {
                let pool = Arc::clone(&pool);
                std::thread::spawn(move || {
                    deliver(&pool, join("r1", n));
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no run panicked");
        }
        let replies = wire.take();
        assert_eq!(replies.len(), 12, "{replies:?}");
        let admitted = replies
            .iter()
            .filter(|reply| reply.data.contains(r#""admitted":true"#))
            .count();
        assert_eq!(admitted, LIMIT as usize, "{replies:?}");
        for reply in &replies {
            assert_eq!(reply.pattern, PatternKind::RpcReply);
            assert_eq!(reply.status, Some(RpcStatus::Ok));
            assert_eq!(reply.peer, "client");
        }
        let mut answered: Vec<[u8; 16]> = replies.iter().filter_map(|r| r.wire_id).collect();
        answered.sort_unstable();
        let mut asked: Vec<[u8; 16]> = (0..12u32).map(|n| id(0x22, n)).collect();
        asked.sort_unstable();
        assert_eq!(answered, asked, "each request is answered once");
        assert!(!probe.overlapped.load(Ordering::SeqCst));
        assert_eq!(probe.started.load(Ordering::SeqCst), 1, "one session");
        assert!(pool.take_errors().is_empty());
        assert_eq!(stored_members(&store, "r1"), LIMIT);
    }

    /// Sessions of different keys run beside each other: a run of one key
    /// waits at a meeting point until a run of the other reaches it too, which
    /// it never would if the pool ran one session at a time.
    #[test]
    fn sessions_of_different_keys_run_beside_each_other() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        let pool = Arc::new(pool);
        let threads: Vec<_> = ["r1", "r2"]
            .into_iter()
            .enumerate()
            .map(|(n, room)| {
                let pool = Arc::clone(&pool);
                let n = u32::try_from(n).expect("small");
                std::thread::spawn(move || {
                    let meet = alloc::format!(r#"{{"room":"{room}"}}"#);
                    deliver(&pool, from_client("service.request.meet", &meet, n, true));
                })
            })
            .collect();
        for thread in threads {
            thread.join().expect("no run panicked");
        }
        assert_eq!(*lock(&probe.meetings), vec![2, 2], "both runs met");
        assert_eq!(wire.take().len(), 2);
    }

    /// A store in memory that counts its transactions (docs/adr/0109, D15):
    /// it holds its first commit until the test lets it end, as a slow medium
    /// would, notes the keys each commit kept, and notes for each key how many
    /// envelopes the wire had been handed when the commit that kept its write
    /// ended.
    struct Committing {
        inner: MemoryStore,
        handed: Handed,
        open: Mutex<bool>,
        opened: Condvar,
        /// How many items the commits that began hold.
        entered: AtomicU64,
        /// The keys each commit kept, in the order the commits ended.
        commits: Mutex<Vec<Vec<String>>>,
        /// For each key, the envelopes the wire held when its write was durable.
        durable_at: Mutex<BTreeMap<String, usize>>,
    }

    impl Committing {
        fn over(inner: MemoryStore, wire: &Wire) -> Self {
            Committing {
                inner,
                handed: Arc::clone(&wire.0),
                open: Mutex::new(false),
                opened: Condvar::new(),
                entered: AtomicU64::new(0),
                commits: Mutex::new(Vec::new()),
                durable_at: Mutex::new(BTreeMap::new()),
            }
        }

        fn open(&self) {
            *lock(&self.open) = true;
            self.opened.notify_all();
        }

        fn entered(&self) -> usize {
            usize::try_from(self.entered.load(Ordering::SeqCst)).unwrap_or(usize::MAX)
        }

        /// A commit that kept `keys` ended.
        fn ended(&self, keys: Vec<String>) {
            let handed = lock(&self.handed).len();
            let mut durable_at = lock(&self.durable_at);
            for key in &keys {
                durable_at.insert(key.clone(), handed);
            }
            lock(&self.commits).push(keys);
        }
    }

    impl SessionStore for Committing {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        /// A transaction of one write.
        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.entered.fetch_add(1, Ordering::SeqCst);
            let written = self.inner.write(key, write)?;
            self.ended(vec![key.to_string()]);
            Ok(written)
        }

        fn write_many(
            &self,
            batch: &[sce_rust_session_store::Batched<'_>],
        ) -> Result<Vec<sce_rust_session_store::Decided>, Failure> {
            let before = self.entered.fetch_add(batch.len() as u64, Ordering::SeqCst);
            if before == 0 {
                let deadline = Instant::now() + Duration::from_secs(5);
                let mut open = lock(&self.open);
                while !*open {
                    let left = deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        break;
                    }
                    open = self
                        .opened
                        .wait_timeout(open, left)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0;
                }
            }
            let decided = self.inner.write_many(batch)?;
            let kept = batch
                .iter()
                .zip(&decided)
                .filter_map(|(item, decided)| match (item, decided) {
                    (sce_rust_session_store::Batched::Write { key, .. }, Ok(_)) => {
                        Some(key.to_string())
                    }
                    _ => None,
                })
                .collect();
            self.ended(kept);
            Ok(decided)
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
    }

    /// docs/adr/0109, D15: the checkpoints of sessions of many keys, run on
    /// threads of their own as a server runs its clients' exchanges, are
    /// committed in fewer transactions than inputs: while the first commit is
    /// written, every other session's write waits, and the next commit, which
    /// starts as soon as the first ended, takes them all. No reply leaves
    /// before the commit that holds its session's checkpoint ended. Red if the
    /// pool writes each checkpoint in a transaction of its own (eight commits,
    /// and no write waits for the held one), or tells the endpoint its
    /// checkpoint is durable before the commit answered (a reply handed before
    /// the commit that holds it).
    #[test]
    fn many_sessions_share_a_commit_and_each_reply_waits_for_its_own() {
        const KEYS: u32 = 8;
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let wire = Wire::default();
        let store = Arc::new(Committing::over(MemoryStore::new(), &wire));
        let (pool, wire) = pool_with(ROOMS, "p1", Arc::clone(&store), &clock, &probe, wire);
        let pool = Arc::new(pool);
        let runs: Vec<_> = (0..KEYS)
            .map(|n| {
                let pool = Arc::clone(&pool);
                std::thread::spawn(move || {
                    deliver(&pool, join(&alloc::format!("r{n}"), n));
                })
            })
            .collect();
        // Every session's write handed: one in the commit the store holds, the
        // rest waiting for the next.
        let until = Instant::now() + Duration::from_secs(5);
        while store.entered() + pool.committer().waiting() < KEYS as usize && Instant::now() < until
        {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            store.entered() + pool.committer().waiting(),
            KEYS as usize,
            "every session handed its checkpoint while the first commit was held"
        );
        assert!(
            lock(&wire.0).is_empty(),
            "a reply left before the commit that holds its session's checkpoint ended"
        );
        store.open();
        for run in runs {
            run.join().expect("no run panicked");
        }

        let commits = lock(&store.commits).clone();
        let kept: usize = commits.iter().map(Vec::len).sum();
        assert_eq!(kept, KEYS as usize, "one checkpoint a session: {commits:?}");
        assert!(
            commits.len() < KEYS as usize,
            "{} transactions for {KEYS} inputs: {commits:?}",
            commits.len()
        );
        assert_eq!(
            commits.len(),
            2,
            "the held commit, and one of everything handed while it was written: {commits:?}"
        );
        let durable_at = lock(&store.durable_at).clone();
        let replies = wire.take();
        assert_eq!(replies.len(), KEYS as usize, "{replies:?}");
        for (at, reply) in replies.iter().enumerate() {
            let n = (0..KEYS)
                .find(|&n| reply.wire_id == Some(id(0x22, n)))
                .unwrap_or_else(|| panic!("a reply to no join: {reply:?}"));
            let key = alloc::format!("r{n}");
            let committed = durable_at
                .get(&key)
                .copied()
                .unwrap_or_else(|| panic!("no commit kept {key}'s checkpoint"));
            assert!(
                at >= committed,
                "the reply to {key} was handed as envelope {at}, before the commit holding its \
                 checkpoint ended with {committed} handed"
            );
        }
        assert!(pool.take_errors().is_empty());
    }

    /// While one process holds a key's lease, another does not serve it: its
    /// request is answered `Unavailable`, which tells the client to try again,
    /// it writes nothing, and the holder keeps serving the key.
    #[test]
    fn a_key_leased_to_another_process_is_not_served_here() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, first_wire) = pool("p1", &store, &clock, &probe);
        let (second, second_wire) = pool("p2", &store, &clock, &probe);
        deliver(&first, join("r1", 1));
        assert_eq!(first_wire.take().len(), 1);
        let version = store.get("r1").expect("read").expect("saved").version;

        deliver(&second, join("r1", 2));
        let replies = second_wire.take();
        let [reply] = replies.as_slice() else {
            panic!("one reply, got {replies:?}");
        };
        assert_eq!(reply.pattern, PatternKind::RpcReply);
        assert_eq!(reply.status, Some(RpcStatus::Unavailable));
        assert_eq!(reply.wire_id, Some(id(0x22, 2)));
        assert_eq!(reply.event, "service.response.join");
        assert_eq!(reply.peer, "client");
        assert!(!second.is_live("r1"));
        assert_eq!(
            store.get("r1").expect("read").expect("saved").version,
            version,
            "the second process wrote nothing"
        );
        let errors = second.take_errors();
        assert!(
            matches!(errors.as_slice(), [PoolError::LeaseHeld { key, held }] if key == "r1" && held.owner == "p1"),
            "{errors:?}"
        );

        deliver(&first, join("r1", 3));
        let replies = first_wire.take();
        assert!(
            replies[0].data.contains(r#""members":2"#),
            "the holder still serves the room: {replies:?}"
        );
    }

    /// A process whose lease ran out and was taken over stops serving the key
    /// when its renewal is refused: its session is dropped, and a request it
    /// is handed for the key is answered `Unavailable`. The process that took
    /// the key over restored what the first one saved, and released again
    /// what that checkpoint held (SCE_MESH.md section 10.11): the first
    /// process may have failed between writing it and sending its reply, so
    /// the reply goes again, the same envelope under the same id, which the
    /// client's duplicate window drops.
    #[test]
    fn a_process_whose_lease_was_taken_over_stops_serving_the_key() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, first_wire) = pool("p1", &store, &clock, &probe);
        let (second, second_wire) = pool("p2", &store, &clock, &probe);
        deliver(&first, join("r1", 1));
        let answered = first_wire.take();
        assert_eq!(answered.len(), 1, "{answered:?}");

        clock.advance(LEASE_TTL_MS + 1);
        deliver(&second, join("r1", 2));
        let replies = second_wire.take();
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(
            (replies[0].id, replies[0].wire_id, &replies[0].data),
            (answered[0].id, answered[0].wire_id, &answered[0].data),
            "the restore releases again the reply its checkpoint held"
        );
        assert!(replies[1].data.contains(r#""members":2"#), "{replies:?}");
        assert_eq!(replies[1].wire_id, Some(id(0x22, 2)));
        assert_eq!(probe.restored.load(Ordering::SeqCst), 1);

        assert_eq!(first.renew_leases(), vec!["r1".to_string()]);
        first.run("r1");
        assert!(!first.is_live("r1"));
        deliver(&first, join("r1", 3));
        let replies = first_wire.take();
        assert_eq!(replies.len(), 1, "{replies:?}");
        assert_eq!(replies[0].status, Some(RpcStatus::Unavailable));
        assert!(second.is_live("r1"));
    }

    /// A process that did not learn of a takeover by renewing learns it when
    /// it saves: the save is refused by the fence, and the session is dropped
    /// without its write landing.
    #[test]
    fn a_save_under_a_lease_taken_over_is_refused_and_the_session_dropped() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, first_wire) = pool("p1", &store, &clock, &probe);
        let (second, _second_wire) = pool("p2", &store, &clock, &probe);
        deliver(&first, join("r1", 1));
        clock.advance(LEASE_TTL_MS + 1);
        deliver(&second, join("r1", 2));
        let taken_over = store.get("r1").expect("read").expect("saved");

        deliver(&first, join("r1", 3));
        assert!(!first.is_live("r1"));
        assert_eq!(
            store.get("r1").expect("read").expect("saved"),
            taken_over,
            "the first process's write did not land"
        );
        let errors = first.take_errors();
        assert!(
            errors
                .iter()
                .any(|error| matches!(error, PoolError::LeaseLost { key, .. } if key == "r1")),
            "{errors:?}"
        );
        first_wire.take();
    }

    /// A session with no event for its idle time is saved, dropped and its
    /// lease released; the next request for its key restores it where it
    /// stood. One that waits for an answer is not idle.
    #[test]
    fn an_idle_session_is_saved_dropped_and_restored_by_its_next_request() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r1", 2));
        wire.take();

        clock.advance(999);
        assert!(pool.evict_idle().is_empty(), "idle for less than a second");
        clock.advance(1);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        assert!(!pool.is_live("r1"));
        // Its lease was released: another process may take the key at once.
        let lease = store
            .acquire("r1", "someone", 1, clock.at())
            .expect("released");
        store.release("r1", lease.fence).expect("given back");

        deliver(&pool, join("r1", 3));
        let replies = wire.take();
        assert!(replies[0].data.contains(r#""members":3"#), "{replies:?}");
        assert_eq!(probe.started.load(Ordering::SeqCst), 1);
        assert_eq!(probe.restored.load(Ordering::SeqCst), 1);

        // A session whose request to another machine waits for its answer
        // holds something pending: it stays.
        deliver(&pool, from_client("ask", r#"{"room":"r1"}"#, 4, false));
        let asked = wire.take();
        let [request] = asked.as_slice() else {
            panic!("one request, got {asked:?}");
        };
        assert_eq!(request.peer, "other");
        clock.advance(1_000);
        assert!(pool.evict_idle().is_empty(), "it waits for an answer");
        assert!(pool.is_live("r1"));
    }

    /// A reply reaches the session whose request it answers, though it
    /// carries no key of its own; a reply to no request of the pool reaches
    /// none.
    #[test]
    fn a_reply_reaches_the_session_whose_request_it_answers() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        deliver(&pool, from_client("ask", r#"{"room":"r2"}"#, 1, false));
        let asked = wire.take();
        let wire_id = asked[0].wire_id.expect("a request carries its invoke id");

        let answer = |wire_id: [u8; 16], n: u32| {
            let envelope_id = id(0x33, n);
            Envelope {
                id: (&envelope_id).into(),
                source: within("other").unwrap(),
                event_type: within("service.response.lookup").unwrap(),
                pattern: PatternKind::RpcReply,
                datacontenttype: PayloadCodec::Json,
                data: within(&b"{\"x\":1}"[..]).unwrap(),
                invoke_id: Some((&wire_id).into()),
                rpc_status: Some(RpcStatus::Ok),
                ..Envelope::new()
            }
            .encode_to_vec()
        };
        assert_eq!(
            pool.receive("other", answer(wire_id, 1)),
            Some("r2".to_string())
        );
        pool.run("r2");
        assert_eq!(
            *lock(&probe.answers),
            vec![("r2".to_string(), r#"{"x":1}"#.to_string())]
        );
        assert!(
            lock(&pool.replies).is_empty(),
            "an answered request is forgotten"
        );

        assert_eq!(pool.receive("other", answer([0x44; 16], 2)), None);
        assert!(matches!(
            pool.take_errors().as_slice(),
            [PoolError::UnroutedReply { peer }] if peer == "other"
        ));
    }

    /// A session out of memory is loaded when its first delayed send comes
    /// due, and not before; its restore arms the send, which is delivered
    /// once.
    #[test]
    fn a_session_out_of_memory_is_loaded_when_its_delayed_send_comes_due() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        deliver(
            &pool,
            from_client("remind", r#"{"room":"r1","after_ms":5000}"#, 1, false),
        );
        assert_eq!(
            store.get("r1").expect("read").expect("saved").earliest_due,
            Some(T0 + 5_000)
        );
        let work = pool.next_wake_ms().expect("a lease to renew");
        assert!(work < T0 + 5_000, "the lease, or the idle session, first");
        assert_eq!(pool.next_due_ms(), Some(T0 + 5_000), "neither is due");
        clock.advance(1_000);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        assert_eq!(pool.next_wake_ms(), Some(T0 + 5_000));
        assert_eq!(pool.next_due_ms(), Some(T0 + 5_000), "nor out of memory");

        clock.advance(3_999);
        assert!(pool.due().is_empty(), "not due yet");
        assert!(wire.take().is_empty());

        clock.advance(1);
        assert_eq!(pool.due(), vec!["r1".to_string()]);
        pool.run("r1");
        let sent = wire.take();
        let [reminded] = sent.as_slice() else {
            panic!("one reminder, got {sent:?}");
        };
        assert_eq!(reminded.event, "reminded");
        assert_eq!(reminded.peer, "client");
        assert_eq!(reminded.pattern, PatternKind::FireForget);
        assert_eq!(reminded.data, r#"{"room":"r1"}"#);
        assert_eq!(probe.restored.load(Ordering::SeqCst), 1);
        let loaded = checkpoint::load(&store, "r1")
            .expect("read")
            .expect("saved");
        assert_eq!(
            loaded.checkpoint.state.earliest_due(),
            None,
            "the reminder left the saved state as it was delivered"
        );
        assert!(pool.due().is_empty(), "the session in memory released it");
        pool.run("r1");
        assert!(wire.take().is_empty(), "delivered once");

        // Saved and dropped once idle, the session waits for nothing in the store either.
        clock.advance(1_000);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        assert_eq!(
            store.get("r1").expect("read").expect("saved").earliest_due,
            None
        );
        assert!(pool.due().is_empty());
    }

    /// The store lists first the sessions in memory whose last checkpoint held a reply, each due at
    /// once, and a pool looks past them for what is out of memory: the sessions that come due are
    /// woken, a batch at each look, by the process that holds the others and by one that found each
    /// of them leased. Red if a listing ends at a batch of sessions the pool passes over: a server
    /// that keeps a batch of answered sessions in memory then wakes none that is not. Red if one
    /// look loads all a longer listing holds.
    #[test]
    fn a_session_is_woken_past_a_batch_of_sessions_the_pool_passes_over() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let batch = u32::try_from(WAKE_BATCH).expect("a batch is counted in 32 bits");
        let (first, _) = pool("p1", &store, &clock, &probe);
        for n in 0..=batch {
            let remind = alloc::format!(r#"{{"room":"late{n}","after_ms":5000}}"#);
            deliver(&first, from_client("remind", &remind, n, false));
        }
        clock.advance(1_000);
        assert_eq!(first.evict_idle().len(), WAKE_BATCH + 1);

        clock.advance(3_900);
        for n in 0..batch {
            deliver(&first, join(&alloc::format!("a{n}"), 1_000 + n));
        }
        let listed = store
            .due_before(clock.at(), WAKE_BATCH + 1)
            .expect("the listing");
        assert_eq!(listed.len(), WAKE_BATCH, "each answered room is listed");
        let (second, _) = pool("p2", &store, &clock, &probe);
        for room in second.due() {
            second.run(&room);
        }
        for pool in [&first, &second] {
            assert_eq!(pool.next_due_ms(), Some(T0 + 5_000));
            assert!(pool.due().is_empty(), "nothing is due yet");
        }

        clock.advance(100);
        for pool in [&second, &first] {
            assert_eq!(pool.due().len(), WAKE_BATCH, "a batch at one look");
            assert_eq!(pool.due().len(), 1, "the rest at the next");
            assert!(pool.due().is_empty());
        }
    }

    /// A store that indexes each key apart from it, as one that keeps keyed digests does
    /// (docs/adr/0109, D8): the session `k` is kept under the entry `#k`, which its listing of
    /// dues names, and the key is read back from the store.
    struct IndexedApart {
        inner: MemoryStore,
    }

    impl IndexedApart {
        fn entry(key: &str) -> String {
            alloc::format!("#{key}")
        }
    }

    impl SessionStore for IndexedApart {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(&Self::entry(key))
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.inner.write(&Self::entry(key), write)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            Self::entry(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            Ok(self
                .inner
                .get(indexed)?
                .and(indexed.strip_prefix('#'))
                .map(ToString::to_string))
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
            self.inner.acquire(&Self::entry(key), owner, ttl_ms, now_ms)
        }

        fn renew(
            &self,
            key: &str,
            fence: u64,
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Lease, LeaseError> {
            self.inner.renew(&Self::entry(key), fence, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.inner.release(&Self::entry(key), fence)
        }
    }

    /// docs/adr/0109, D8: a store that lists what comes due by an entry other than the key, a
    /// keyed digest of it, wakes the session by the key it names for that entry; a session in
    /// memory or held elsewhere is told apart by its entry, so it is neither loaded twice nor
    /// woken early.
    #[test]
    fn a_session_listed_by_an_entry_apart_from_its_key_is_woken_by_its_key() {
        let (inner, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(IndexedApart {
            inner: inner.clone(),
        });
        let (pool, wire) = pool_over("p1", store, &clock, &probe);
        deliver(
            &pool,
            from_client("remind", r#"{"room":"r1","after_ms":5000}"#, 1, false),
        );
        assert!(inner.get("r1").expect("read").is_none());
        assert_eq!(
            inner
                .due_before(LATEST_MOMENT, 10)
                .expect("the listing")
                .into_iter()
                .map(|due| due.key)
                .collect::<Vec<_>>(),
            ["#r1"],
            "the store lists the session by its entry"
        );
        clock.advance(1_000);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        assert_eq!(pool.next_wake_ms(), Some(T0 + 5_000));
        clock.advance(4_000);
        assert_eq!(
            pool.due(),
            vec!["r1".to_string()],
            "the session is woken by the key its entry names"
        );
        assert!(
            pool.due().is_empty(),
            "the entry the store still lists is told apart as the session the pool holds"
        );
        pool.run("r1");
        let sent = wire.take();
        let [reminded] = sent.as_slice() else {
            panic!("one reminder, got {sent:?}");
        };
        assert_eq!(reminded.data, r#"{"room":"r1"}"#);
        assert_eq!(probe.restored.load(Ordering::SeqCst), 1);
    }

    /// A store that, once armed, takes one write and then fails its process: the write is
    /// durable, and the pool never hears it answered, so it releases nothing the write held.
    struct DiesAfterWrite {
        inner: MemoryStore,
        armed: AtomicBool,
    }

    impl SessionStore for DiesAfterWrite {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            let written = self.inner.write(key, write);
            let kept = matches!(write.change, Change::Keep { .. });
            if kept && written.is_ok() && self.armed.swap(false, Ordering::SeqCst) {
                panic!("the process fails after the write landed");
            }
            written
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            self.inner.indexed(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            self.inner.key_of(indexed)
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
    }

    /// A process that fails after the checkpoint that delivers a session's last delayed send is
    /// durable, and before the send left, leaves a session whose machine waits for nothing and
    /// whose checkpoint holds the send. The store lists it as due at once, so the next process
    /// loads it at its first look at what came due, and the restore delivers the send, once.
    #[test]
    fn a_send_held_by_a_durable_checkpoint_leaves_after_its_process_failed() {
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(DiesAfterWrite {
            inner: MemoryStore::new(),
            armed: AtomicBool::new(false),
        });
        let shared = Arc::clone(&store);
        let (first, first_wire) = pool_over("p1", Arc::clone(&shared), &clock, &probe);
        deliver(
            &first,
            from_client("remind", r#"{"room":"r1","after_ms":5000}"#, 1, false),
        );
        clock.advance(5_000);
        assert_eq!(first.due(), vec!["r1".to_string()]);
        store.armed.store(true, Ordering::SeqCst);
        let failed =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| first.run("r1"))).is_err();
        assert!(failed, "the store did not fail the process");
        assert!(first_wire.take().is_empty(), "the reminder never left");
        drop(first);
        assert_eq!(
            store
                .inner
                .get("r1")
                .expect("read")
                .expect("saved")
                .earliest_due,
            Some(checkpoint::DUE_AT_ONCE),
            "the checkpoint holding the reminder is due at once"
        );

        let (second, second_wire) = pool_over("p1", shared, &clock, &probe);
        assert_eq!(second.due(), vec!["r1".to_string()]);
        second.run("r1");
        let sent = second_wire.take();
        let [reminded] = sent.as_slice() else {
            panic!("one reminder, got {sent:?}");
        };
        assert_eq!(reminded.event, "reminded");
        assert_eq!(reminded.peer, "client");
        assert!(second.due().is_empty());
        second.run("r1");
        assert!(second_wire.take().is_empty(), "delivered once");
        clock.advance(1_000);
        assert_eq!(second.evict_idle(), vec!["r1".to_string()]);
        assert_eq!(
            store
                .inner
                .get("r1")
                .expect("read")
                .expect("saved")
                .earliest_due,
            None,
            "saved once it released the reminder, the session waits for nothing"
        );
        assert!(second.due().is_empty());
    }

    /// docs/adr/0116, D5: a position is read as a 64-bit integer crosses, the text of its digits as
    /// a machine writes one, or a number; absent and `null` are no position asked for, and anything
    /// else is refused. Red for the first line if only a number is read: every request a generated
    /// client sends with a position would be refused.
    #[test]
    fn a_position_is_read_as_a_64_bit_integer_crosses() {
        let read = |after: &str| position_in(&alloc::format!(r#"{{"after":{after}}}"#), "after");
        assert_eq!(read(r#""18446744073709551615""#), Ok(Some(u64::MAX)));
        assert_eq!(read("7"), Ok(Some(7)));
        assert_eq!(read("null"), Ok(None));
        assert_eq!(position_in(r#"{"room":"r1"}"#, "after"), Ok(None));
        for refused in [
            r#""18446744073709551616""#,
            r#""+7""#,
            r#""""#,
            r#""seven""#,
            "-1",
            "1.5",
            "true",
        ] {
            assert!(read(refused).is_err(), "{refused}");
        }
    }

    /// The refusal of a value that is no position quotes it while it is short, and names its length
    /// past that, whichever form it came in. Red if either form is quoted whole, or a text as it
    /// stands: a client would choose the length of what the host logs and of what it is answered,
    /// or write a line of its own there.
    #[test]
    fn a_refused_position_is_quoted_only_while_it_is_short() {
        let refused = |after: &str| {
            position_in(&alloc::format!(r#"{{"after":{after}}}"#), "after")
                .expect_err("no position of a journal")
        };
        let (short, long) = ("9".repeat(QUOTED_DIGITS), "9".repeat(QUOTED_DIGITS + 1));
        for (value, quoted) in [
            (short.clone(), short.clone()),
            (
                alloc::format!(r#""{short}""#),
                alloc::format!(r#""{short}""#),
            ),
            (r#""7\n8""#.to_string(), r#""7\n8""#.to_string()),
        ] {
            assert_eq!(
                refused(&value),
                alloc::format!("its field 'after' is {quoted}, which is no position of a journal")
            );
        }
        for (value, form) in [
            (long.clone(), "number"),
            (alloc::format!(r#""{long}""#), "text"),
        ] {
            assert_eq!(
                refused(&value),
                alloc::format!(
                    "its field 'after' is a {form} of 41 characters, which is no position of a \
                     journal"
                )
            );
        }
    }

    /// An envelope whose key cannot be read names no session: a request is
    /// answered `InvalidArgument`, anything else is dropped and told to the
    /// host. A key may be an integer, and is its digits.
    #[test]
    fn an_envelope_whose_key_cannot_be_read_names_no_session() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        for (n, data) in [
            r#"{"who":"x"}"#,
            r#"{"room":"a room name far over sixteen bytes"}"#,
            r#"{"room":true}"#,
            r#"{"room":""}"#,
        ]
        .into_iter()
        .enumerate()
        {
            let n = u32::try_from(n).expect("small");
            assert_eq!(
                pool.receive("client", from_client("service.request.join", data, n, true)),
                None,
                "{data}"
            );
            let replies = wire.take();
            assert_eq!(replies.len(), 1, "{data}: {replies:?}");
            assert_eq!(
                replies[0].status,
                Some(RpcStatus::InvalidArgument),
                "{data}"
            );
            assert_eq!(replies[0].wire_id, Some(id(0x22, n)));
        }
        assert!(pool.take_errors().is_empty());

        assert_eq!(
            pool.receive("client", from_client("remind", "{}", 9, false)),
            None
        );
        assert!(matches!(
            pool.take_errors().as_slice(),
            [PoolError::Unkeyed { event, .. }] if event == "remind"
        ));
        assert!(wire.take().is_empty());

        assert_eq!(
            pool.receive(
                "client",
                from_client("service.request.join", r#"{"room":7}"#, 10, true)
            ),
            Some("7".to_string())
        );
        assert_eq!(pool.receive("client", vec![0xFF]), None);
        assert!(matches!(
            pool.take_errors().as_slice(),
            [PoolError::Malformed { peer }] if peer == "client"
        ));
    }

    /// A keyed pool takes no client for another (SCE_MESH.md sections 10.9, invariant 10, and
    /// 22.1): `other`, writing the client's name as its source, reaches the session its key
    /// names and is refused there, before the session's machine or the client's duplicate
    /// window sees it; the client's own copy is then taken in and answered once. Red if the
    /// router takes `source` over the link: the forgery then joins the room as the client and
    /// its reply goes to `other`, and the client's own request is dropped as a duplicate.
    #[test]
    fn a_keyed_pool_takes_no_client_for_another() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        let key = pool
            .receive("other", join("r1", 1))
            .expect("placed in the session its key names");
        pool.run(&key);
        assert!(wire.take().is_empty(), "nothing answers the forgery");
        let errors = pool.take_errors();
        assert!(
            matches!(
                errors.as_slice(),
                [PoolError::Endpoint {
                    key,
                    error: RouterError::SourceNotLink { peer, source },
                }] if key == "r1" && peer == "other" && source == "client"
            ),
            "{errors:?}"
        );

        deliver(&pool, join("r1", 1));
        let replies = wire.take();
        assert_eq!(replies.len(), 1, "{replies:?}");
        assert_eq!(replies[0].wire_id, Some(id(0x22, 1)));
        assert_eq!(stored_members(&store, "r1"), 1, "the client joined once");
    }

    /// A session whose machine finished is removed from the store and from
    /// memory, and the next request for its key starts a new one.
    #[test]
    fn a_finished_session_is_removed_and_its_key_starts_again() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        deliver(&pool, from_client("close", r#"{"room":"r1"}"#, 2, false));
        assert!(!pool.is_live("r1"));
        assert_eq!(store.get("r1").expect("read"), None);
        deliver(&pool, join("r1", 3));
        let replies = wire.take();
        assert!(replies[1].data.contains(r#""members":1"#), "{replies:?}");
        assert_eq!(probe.started.load(Ordering::SeqCst), 2);
    }

    /// What the pool tells a session is of the one there is, and begins no other: with everything it
    /// tells left in the inbox behind the event that ended the session, the key leaves the table,
    /// nothing is started and the store holds nothing of it; the next request starts a new one. Red
    /// if any of them begins a session, which is then saved and sends what its first step does.
    #[test]
    fn what_a_session_is_told_begins_no_other_once_it_ended() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _) = pool("p1", &store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        let close = from_client("close", r#"{"room":"r1"}"#, 2, false);
        assert_eq!(pool.receive("client", close).as_deref(), Some("r1"));
        assert_eq!(pool.tick(), ["r1"]);
        assert_eq!(pool.peer_not_ready("other"), ["r1"]);
        assert_eq!(pool.peer_ready("other"), ["r1"]);
        let instance = || "phone/a1".to_string();
        let standing = Standing {
            incarnation: 1,
            mark: 1,
            behind: None,
        };
        let told: [&dyn Fn() -> Input; 3] = [
            &|| Input::Notes,
            &|| Input::Stand(instance(), standing),
            &|| Input::EndMember(instance(), 1),
        ];
        for tell in told {
            assert_eq!(pool.tell_sessions(["r1".to_string()], tell), ["r1"]);
        }
        pool.run("r1");
        assert!(hold(&pool.table).is_empty());
        assert_eq!(store.get("r1").expect("read"), None);
        assert_eq!(probe.started.load(Ordering::SeqCst), 1);
        deliver(&pool, join("r1", 3));
        assert_eq!(probe.started.load(Ordering::SeqCst), 2);
    }

    /// A store that counts the checkpoints `inner` kept. A checkpoint's version
    /// counts none: a store takes it from the one counter that numbers a
    /// lease's fence and a member's incarnation too.
    struct Counting {
        inner: Arc<dyn SessionStore>,
        puts: AtomicU64,
    }

    impl Counting {
        fn over(inner: Arc<dyn SessionStore>) -> Arc<Self> {
            Arc::new(Self {
                inner,
                puts: AtomicU64::new(0),
            })
        }
    }

    impl SessionStore for Counting {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            let written = self.inner.write(key, write)?;
            if matches!(write.change, Change::Keep { .. }) {
                self.puts.fetch_add(1, Ordering::SeqCst);
            }
            Ok(written)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            self.inner.indexed(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            self.inner.key_of(indexed)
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

        fn renew_many(
            &self,
            held: &[HeldLease<'_>],
            ttl_ms: u64,
            now_ms: u64,
        ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
            self.inner.renew_many(held, ttl_ms, now_ms)
        }

        fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
            self.inner.release(key, fence)
        }
    }

    /// docs/adr/0109, D1: a session started for a key the store holds nothing
    /// for is written only if its first run does not end in a final state. A
    /// request for an unknown key that the document answers and finishes on
    /// is answered at once and writes nothing; a key the document keeps is
    /// written once its first run ends. Red if the pool checkpoints a
    /// provisional session inside its first run: the finished room is then
    /// written before it is removed.
    #[test]
    fn a_key_whose_document_answers_and_finishes_leaves_the_store_unwritten() {
        let (inner, clock) = (MemoryStore::new(), Clock::new());
        let probe = Arc::new(Probe::default());
        let store = Counting::over(Arc::new(inner.clone()));
        let (pool, wire) = pool_over("p1", store.clone(), &clock, &probe);
        let key = pool.receive("client", join("r9", 1)).expect("placed");
        assert_eq!(
            pool.receive("client", from_client("close", r#"{"room":"r9"}"#, 2, false)),
            Some(key.clone())
        );
        pool.run(&key);
        let replies = wire.take();
        assert_eq!(replies.len(), 1, "the answer left: {replies:?}");
        assert_eq!(replies[0].status, Some(RpcStatus::Ok));
        assert_eq!(store.puts.load(Ordering::SeqCst), 0, "nothing was written");
        assert_eq!(inner.get("r9").expect("read"), None);
        assert!(!pool.is_live("r9"));
        let lease = inner
            .acquire("r9", "someone", 1, clock.at())
            .expect("its lease was released");
        inner.release("r9", lease.fence).expect("given back");

        deliver(&pool, join("r1", 3));
        assert_eq!(
            store.puts.load(Ordering::SeqCst),
            1,
            "a kept key is written"
        );
        assert_eq!(stored_members(&inner, "r1"), 1);
        assert!(pool.take_errors().is_empty());
    }

    /// docs/adr/0109, D1: at `max_live`, the session that has gone longest
    /// without an event and holds nothing pending is saved and dropped to make
    /// room for a key not in memory. Red if the pool admits a key past its
    /// bound: three sessions are then in memory.
    #[test]
    fn a_pool_at_max_live_saves_and_drops_its_longest_idle_quiet_session() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool_of(
            rooms_bounded(2, 64),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        deliver(&pool, join("r1", 1));
        clock.advance(10);
        deliver(&pool, join("r2", 2));
        clock.advance(10);
        deliver(&pool, join("r3", 3));
        assert_eq!(wire.take().len(), 3);
        assert!(!pool.is_live("r1"), "the longest idle made room");
        assert!(pool.is_live("r2"));
        assert!(pool.is_live("r3"));
        assert_eq!(
            stored_members(&store, "r1"),
            1,
            "saved before it was dropped"
        );
        assert!(pool.take_errors().is_empty());
    }

    /// docs/adr/0109, D1: at `max_live` with no session quiet enough to drop,
    /// an envelope for a key not in memory is shed: a request a host does not
    /// acknowledge by receipt is answered `Unavailable`, and one it does is
    /// lost unanswered, so its binding refuses it and its client carries it
    /// again. Red if the pool admits a key past its bound.
    #[test]
    fn a_pool_at_max_live_with_no_quiet_session_sheds_a_new_key() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool_of(
            rooms_bounded(1, 64),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        // r1 waits for an answer from another machine: it is not quiet.
        deliver(&pool, from_client("ask", r#"{"room":"r1"}"#, 1, false));
        assert_eq!(wire.take().len(), 1, "its request left");

        assert_eq!(pool.receive("client", join("r2", 2)), None);
        let replies = wire.take();
        let [reply] = replies.as_slice() else {
            panic!("one reply, got {replies:?}");
        };
        assert_eq!(reply.status, Some(RpcStatus::Unavailable));
        assert_eq!(reply.wire_id, Some(id(0x22, 2)));

        let (key, receipt) = pool.receive_with_receipt("client", join("r3", 3));
        assert_eq!(key, None);
        assert_eq!(receipt.fate(), Fate::Lost);
        assert!(
            wire.take().is_empty(),
            "a shed the binding refuses is not answered"
        );
        assert!(matches!(
            pool.take_errors().as_slice(),
            [PoolError::Shed { key, .. }] if key == "r3"
        ));
        assert!(pool.is_live("r1"));
        assert!(!pool.is_live("r2") && !pool.is_live("r3"));
        assert_eq!(store.get("r3").expect("read"), None);
    }

    /// docs/adr/0109, D1: a session's inbox takes at most `max_inbox`
    /// envelopes; one past it is shed as a key past `max_live` is, and what
    /// the inbox took is served. Red if the inbox takes past its bound: four
    /// requests are then answered `Ok`.
    #[test]
    fn an_envelope_past_max_inbox_is_shed() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool_of(rooms_bounded(16, 2), "p1", Arc::new(store), &clock, &probe);
        assert_eq!(
            pool.receive("client", join("r1", 1)),
            Some("r1".to_string())
        );
        assert_eq!(
            pool.receive("client", join("r1", 2)),
            Some("r1".to_string())
        );
        assert_eq!(pool.receive("client", join("r1", 3)), None);
        let shed = wire.take();
        assert_eq!(shed.len(), 1, "{shed:?}");
        assert_eq!(shed[0].status, Some(RpcStatus::Unavailable));
        assert_eq!(shed[0].wire_id, Some(id(0x22, 3)));
        let (key, receipt) = pool.receive_with_receipt("client", join("r1", 4));
        assert_eq!((key, receipt.fate()), (None, Fate::Lost));

        pool.run("r1");
        let served = wire.take();
        assert_eq!(served.len(), 2, "{served:?}");
        assert!(served
            .iter()
            .all(|reply| reply.status == Some(RpcStatus::Ok)));
        assert!(matches!(
            pool.take_errors().as_slice(),
            [PoolError::Shed { key, .. }] if key == "r1"
        ));
    }

    /// A link's readiness reaches every session: one that is lost is told to
    /// each as the row a machine is told.
    #[test]
    fn a_link_lost_is_told_to_every_session() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = pool("p1", &store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r2", 2));
        let keys = pool.peer_not_ready("client");
        assert_eq!(keys, vec!["r1".to_string(), "r2".to_string()]);
        for key in &keys {
            pool.run(key);
        }
        assert_eq!(
            *lock(&probe.unhandled),
            vec![
                "error.communication".to_string(),
                "error.communication".to_string()
            ]
        );
        assert_eq!(pool.tick(), keys);
    }

    /// What a store is given to do as a piece is asked for, told how many were before it.
    type AtPiece = Mutex<Option<Box<dyn Fn(usize) + Send>>>;

    /// A store whose saves fail while `failing` is set, and whose removals fail
    /// while `failing_removals` is, as a medium that is down fails them: nothing is
    /// written. While `unanswered` is set too, what failed was written all the
    /// same and only the answer lost, as when a commit fails while it is being
    /// made durable.
    #[derive(Default)]
    struct Flaky {
        inner: MemoryStore,
        failing: AtomicBool,
        failing_removals: AtomicBool,
        unanswered: AtomicBool,
        /// What each save it was asked for did to the tables of its session (docs/adr/0249), one
        /// that failed included, in the order asked; and each piece of a table it was given to
        /// stage, as a save of its own.
        tables: Mutex<Vec<Vec<String>>>,
        /// What is done as a piece is asked for, before it is staged, by how many were before it.
        at_piece: AtPiece,
        pieces: AtomicU64,
        /// The rows of a table are the least work to it from the last to the first.
        backwards: bool,
    }

    impl SessionStore for Flaky {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn load(&self, key: &str) -> Result<Option<sce_rust_session_store::Loaded>, Failure> {
            self.inner.load(key)
        }

        fn stage(&self, key: &str, stage: &Stage<'_>) -> Result<Staged, WriteError> {
            lock(&self.tables).push(vec![keeping_rows::told_of(stage)]);
            let before = self.pieces.fetch_add(1, Ordering::SeqCst);
            if let Some(at_piece) = &*lock(&self.at_piece) {
                at_piece(usize::try_from(before).unwrap_or(usize::MAX));
            }
            if self.failing.load(Ordering::SeqCst) {
                return Err(Failure::new("the medium is down").into());
            }
            self.inner.stage(key, stage)
        }

        fn arrange(&self, _key: &str, _table: &str, rows: &mut [TableRow]) {
            if self.backwards {
                rows.reverse();
            }
        }

        fn let_go(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
            self.inner.let_go(now_ms, limit)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            let fails = match write.change {
                Change::Keep { .. } => {
                    lock(&self.tables).push(write.tables.iter().map(keeping_rows::told).collect());
                    &self.failing
                }
                Change::Remove => &self.failing_removals,
            };
            if !fails.load(Ordering::SeqCst) {
                return self.inner.write(key, write);
            }
            if self.unanswered.load(Ordering::SeqCst) {
                self.inner.write(key, write)?;
            }
            Err(WriteError::Failed(Failure::new("the medium is down")))
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            self.inner.indexed(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            self.inner.key_of(indexed)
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
    }

    /// Nothing a session sends leaves before a checkpoint that holds it is
    /// durable (SCE_MESH.md section 10.11): a reply whose checkpoint the store
    /// failed to write is held, and leaves, before the next reply, with the
    /// next checkpoint the store writes.
    #[test]
    fn a_reply_leaves_only_once_a_checkpoint_that_holds_it_is_durable() {
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(Flaky {
            failing: AtomicBool::new(true),
            ..Flaky::default()
        });
        let shared = Arc::clone(&store);
        let (pool, wire) = pool_over("p1", shared, &clock, &probe);

        deliver(&pool, join("r1", 1));
        assert!(
            wire.take().is_empty(),
            "the reply left before a checkpoint holding it was written"
        );
        let errors = pool.take_errors();
        assert!(
            !errors.is_empty()
                && errors.iter().all(
                    |error| matches!(error, PoolError::Store { key: Some(key), .. } if key == "r1")
                ),
            "each failed write is told to the host: {errors:?}"
        );
        assert!(pool.is_live("r1"), "an unsaved session stays in memory");
        clock.advance(1_000);
        assert!(
            pool.evict_idle().is_empty(),
            "a session holding a reply for its checkpoint is not dropped"
        );

        store.failing.store(false, Ordering::SeqCst);
        deliver(&pool, join("r1", 2));
        let replies = wire.take();
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(replies[0].wire_id, Some(id(0x22, 1)));
        assert!(replies[0].data.contains(r#""members":1"#), "{replies:?}");
        assert_eq!(replies[1].wire_id, Some(id(0x22, 2)));
        assert!(replies[1].data.contains(r#""members":2"#), "{replies:?}");
        assert_eq!(stored_members(&store.inner, "r1"), 2);
    }

    /// An envelope's receipt is settled once a durable checkpoint holds what
    /// its session made of it (SCE_MESH.md section 10.11), and stays pending
    /// while the store fails the write: a host that acknowledges only settled
    /// envelopes acknowledges nothing a crash would lose. The copy its sender
    /// carries again, which the duplicate window drops, drives the checkpoint
    /// that settles both, and the reply leaves once. One the pool answers
    /// without a session, and the one that ends its session, are settled too.
    #[test]
    fn an_envelope_is_settled_only_once_a_durable_checkpoint_holds_it() {
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(Flaky {
            failing: AtomicBool::new(true),
            ..Flaky::default()
        });
        let shared = Arc::clone(&store);
        let (pool, wire) = pool_over("p1", shared, &clock, &probe);

        let (key, first) = pool.receive_with_receipt("client", join("r1", 1));
        assert_eq!(key.as_deref(), Some("r1"));
        assert_eq!(first.fate(), Fate::Pending, "its session has not run");
        pool.run("r1");
        assert_eq!(
            first.fate(),
            Fate::Pending,
            "settled though no checkpoint holding it was written"
        );
        assert!(wire.take().is_empty());

        store.failing.store(false, Ordering::SeqCst);
        let (_, again) = pool.receive_with_receipt("client", join("r1", 1));
        pool.run("r1");
        assert_eq!(first.fate(), Fate::Settled);
        assert_eq!(again.fate(), Fate::Settled);
        let replies = wire.take();
        assert_eq!(replies.len(), 1, "the reply leaves once: {replies:?}");
        assert_eq!(replies[0].wire_id, Some(id(0x22, 1)));
        assert_eq!(stored_members(&store.inner, "r1"), 1, "taken in once");
        pool.take_errors();

        let (key, unkeyed) = pool.receive_with_receipt(
            "client",
            from_client("service.request.join", r#"{"who":"x"}"#, 2, true),
        );
        assert_eq!(key, None);
        assert_eq!(
            unkeyed.fate(),
            Fate::Answered,
            "refused for good, which receiving it again would not change"
        );
        assert!(
            wire.take().is_empty(),
            "answered before its exchange is acknowledged"
        );
        assert_eq!(
            pool.acknowledge(core::slice::from_ref(&unkeyed)),
            Acknowledgement::Given
        );
        assert_eq!(unkeyed.fate(), Fate::Settled);
        assert_eq!(wire.take()[0].status, Some(RpcStatus::InvalidArgument));
        let (_, malformed) = pool.receive_with_receipt("client", vec![0xFF]);
        assert_eq!(malformed.fate(), Fate::Settled);

        let (_, closing) =
            pool.receive_with_receipt("client", from_client("close", r#"{"room":"r1"}"#, 3, false));
        pool.run("r1");
        assert_eq!(
            closing.fate(),
            Fate::Settled,
            "its session's end was written"
        );
        assert_eq!(store.get("r1").expect("read"), None);
    }

    /// An envelope a session took in is lost when the session is dropped
    /// before a checkpoint holding it is durable: here its write was refused
    /// by the fence of the process that took the key over. While that process
    /// holds the key, a request and an envelope that is none are dropped and
    /// lost alike, so that a host acknowledges neither, and the client is not
    /// told of a request it will send again (docs/adr/0248, D5).
    #[test]
    fn an_envelope_a_dropped_session_took_in_is_lost() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, first_wire) = pool("p1", &store, &clock, &probe);
        let (second, _second_wire) = pool("p2", &store, &clock, &probe);
        let (_, kept) = first.receive_with_receipt("client", join("r1", 1));
        first.run("r1");
        assert_eq!(kept.fate(), Fate::Settled);
        first_wire.take();
        clock.advance(LEASE_TTL_MS + 1);
        deliver(&second, join("r1", 2));

        let (_, refused) = first.receive_with_receipt("client", join("r1", 3));
        first.run("r1");
        assert_eq!(
            refused.fate(),
            Fate::Lost,
            "its checkpoint's write was refused by the fence"
        );
        assert!(!first.is_live("r1"));
        assert!(first_wire.take().is_empty(), "its reply never left");

        let (_, request) = first.receive_with_receipt("client", join("r1", 4));
        let (_, event) = first.receive_with_receipt(
            "client",
            from_client("remind", r#"{"room":"r1","after_ms":5}"#, 5, false),
        );
        first.run("r1");
        assert_eq!(
            (request.fate(), event.fate()),
            (Fate::Lost, Fate::Lost),
            "dropped while another serves r1"
        );
        let replies = first_wire.take();
        assert!(
            replies.is_empty(),
            "told of a request that comes again: {replies:?}"
        );
        assert_eq!(
            kept.fate(),
            Fate::Settled,
            "a settled receipt stays settled"
        );
    }

    /// A session is kept with its endpoint: a duplicate of a request it
    /// answered before it was dropped from memory is answered, once it is
    /// restored, with the first reply, and its machine does not take the
    /// request in again. A session dropped while idle is kept as a clean
    /// checkpoint, so its restore tells no peer an envelope may have been lost.
    #[test]
    fn a_restored_session_answers_a_duplicate_request_with_its_first_reply() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool("p1", &store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        let first = wire.take();
        assert_eq!(first.len(), 1, "{first:?}");

        clock.advance(1_000);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        deliver(&pool, join("r1", 1));
        let again = wire.take();
        assert_eq!(again.len(), 1, "{again:?}");
        assert_eq!(again[0].wire_id, first[0].wire_id);
        assert_eq!(again[0].data, first[0].data);
        assert_eq!(probe.restored.load(Ordering::SeqCst), 1);
        assert_eq!(
            stored_members(&store, "r1"),
            1,
            "the machine took the request in once"
        );
        assert!(
            lock(&probe.unhandled).is_empty(),
            "a clean checkpoint's restore raises no restored row: {:?}",
            lock(&probe.unhandled)
        );
    }

    /// [`ROOMS`] whose client reaches it over an `https` accepting binding under `receipt:
    /// durable` (docs/adr/0109, D10): its outbox holds `mailbox` envelopes at most, each kept
    /// `retain_ms` unless the client acknowledges it.
    fn rooms_durable(mailbox: u32, retain_ms: u64) -> Machine {
        let peers: &'static [Peer] = Box::leak(Box::new([
            Peer {
                name: "client",
                config: PeerConfig {
                    transport: "https",
                    ..CLIENT
                },
                link: PeerLink::HttpsAccept {
                    listen: "127.0.0.1:9443",
                    authenticator: crate::peers::HttpsAuthenticator::Bearer,
                    max_hold_ms: 1_000,
                    max_body_bytes: 65_536,
                    absence_ms: 60_000,
                    mailbox,
                    max_clients: 16,
                    max_response_bytes: 65_536,
                    rate: crate::peers::EdgeRates::NONE,
                    trusted_proxies: &[],
                    sign: None,
                    max_skew_ms: 300_000,
                    fresh_ms: None,
                    receipt: crate::peers::Receipt::Durable {
                        window: 256,
                        retry_ms: 1_000,
                    },
                    retain_ms,
                    blobs: None,
                },
            },
            ROOMS.peers[1],
        ]));
        Machine { peers, ..ROOMS }
    }

    /// The envelopes the store's outbox of the client holds, as `(number, event)`.
    fn outboxed(store: &MemoryStore) -> Vec<(u64, String)> {
        outboxed_of(store, "client")
    }

    /// The envelopes the store's outbox of `client` holds, as `(number, event)`.
    fn outboxed_of(store: &MemoryStore, client: &str) -> Vec<(u64, String)> {
        store
            .outbox(client)
            .expect("the outbox read")
            .map(|outbox| {
                outbox
                    .entries
                    .iter()
                    .map(|entry| {
                        let envelope = Envelope::decode(&mut SceCursor::new(&entry.envelope))
                            .expect("an envelope");
                        (entry.number, envelope.event_type.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// docs/adr/0107, D5 (amended 2026-12-25): a session in memory when another process takes its
    /// key over restores from a checkpoint that is not clean. It is told `restored` of a client
    /// over `wss`, whose link acknowledged what the lost run took in, and not of a client over an
    /// `https` binding the pool accepts, which answers an exchange once a durable checkpoint holds
    /// what it carried. Red if `Machine::router` tells the router of no such binding.
    #[test]
    fn a_takeover_tells_a_session_of_no_loss_from_a_client_over_https() {
        for (machine, told) in [(ROOMS, 1), (rooms_durable(8, 60_000), 0)] {
            let (store, clock, probe) =
                (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
            let (first, _wire) = pool_of(machine, "p1", Arc::new(store.clone()), &clock, &probe);
            deliver(&first, join("r1", 1));
            clock.advance(LEASE_TTL_MS + 1);
            let (second, _wire) = pool_of(machine, "p2", Arc::new(store.clone()), &clock, &probe);
            deliver(&second, join("r1", 2));
            assert_eq!(probe.restored.load(Ordering::SeqCst), 1);
            assert_eq!(
                lock(&probe.unhandled).len(),
                told,
                "{} told of {:?}",
                machine.peers[0].config.transport,
                lock(&probe.unhandled)
            );
        }
    }

    /// docs/adr/0109, D10: what a session sends a durable client is appended to the client's
    /// outbox by the write that keeps the session's checkpoint, and by no other path: nothing of
    /// it reaches the transport, the checkpoint holds nothing for it, and the outboxes the server
    /// answers from hold it under the store's number. Red if `Pool::checkpoint` writes without
    /// the appends `Pool::outbound` takes out of the checkpoint.
    #[test]
    fn a_reply_to_a_durable_client_is_appended_by_the_write_of_its_checkpoint() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = pool_of(
            rooms_durable(8, 60_000),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        deliver(&pool, join("r1", 1));
        assert!(
            wire.take().is_empty(),
            "nothing for the durable client went through the transport"
        );
        assert_eq!(
            outboxed(&store),
            vec![(1, "service.response.join".to_string())]
        );
        let outbox = store
            .outbox("client")
            .expect("the outbox read")
            .expect("the outbox the write opened");
        assert_eq!(outbox.entries[0].sender.as_deref(), Some("r1"));
        assert_eq!(outbox.entries[0].at_ms, T0);
        let loaded = checkpoint::load(&store, "r1")
            .expect("read")
            .expect("saved");
        assert!(
            loaded
                .checkpoint
                .endpoints
                .iter()
                .all(|section| section.router.unreleased.is_empty()),
            "the checkpoint holds nothing for the client: its outbox does"
        );
        let outboxes = pool.outboxes().expect("the pool keeps the client's outbox");
        let incarnation = outboxes
            .open("client", None, "ffffffffffffffffffffffffffffffff", T0)
            .expect("the client's exchange opens its outbox");
        assert_eq!(incarnation, outbox.incarnation, "the store's incarnation");
        let carried = outboxes.response("client", 65_536).expect("an outbox held");
        assert_eq!(carried.first, Some(1));
        assert_eq!(carried.body, outbox.entries[0].envelope);
        assert_eq!(
            outboxes.entries("client"),
            Some(crate::outbox::HeldOutbox {
                incarnation: outbox.incarnation.clone(),
                envelopes: vec![(1, outbox.entries[0].envelope.clone())],
            })
        );
    }

    /// docs/adr/0109, D10: `mailbox` is the durable window of the client, shared by every
    /// session: a reply admitted while the client's outbox holds `mailbox` envelopes is refused
    /// at admit as row 9 and told to the session that sent it, nothing is appended for it, and
    /// an acknowledgement makes room again. Red if `write_envelope` takes no place in the
    /// window, or `Outboxes::reserve` counts what the store holds or what is reserved apart.
    #[test]
    fn a_send_past_a_durable_clients_window_is_refused_at_admit_until_an_ack_makes_room() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = pool_of(
            rooms_durable(2, 60_000),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r2", 2));
        assert_eq!(outboxed(&store).len(), 2, "two sessions, one window");
        assert!(lock(&probe.unhandled).is_empty());
        deliver(&pool, join("r3", 3));
        assert_eq!(
            outboxed(&store).len(),
            2,
            "a reply past the window is not appended"
        );
        assert_eq!(
            lock(&probe.unhandled).as_slice(),
            ["error.communication".to_string()],
            "the session that sent it is told, as row 9"
        );
        let outboxes = pool.outboxes().expect("the pool keeps the client's outbox");
        let incarnation = outboxes
            .open("client", None, "ffffffffffffffffffffffffffffffff", T0)
            .expect("the outbox opened");
        assert_eq!(
            outboxes
                .acknowledge("client", &incarnation, 1, T0)
                .expect("an acknowledgement"),
            1
        );
        deliver(&pool, join("r3", 4));
        assert_eq!(
            outboxed(&store)
                .iter()
                .map(|(number, _)| *number)
                .collect::<Vec<_>>(),
            vec![2, 3],
            "the place the acknowledgement freed was taken, numbered on"
        );
    }

    /// docs/adr/0109, D10: an outbox entry kept longer than `retain_ms` is deleted by the expiry
    /// and told to the host; the session that sent it is told as row 15 at its next run, whether
    /// it was in memory or out of it (the store made it due at once), and the write that keeps
    /// what its machine made of it takes the note. Red if `Pool::build` or `Input::Notes` raises
    /// no row, or the write of `Pool::checkpoint` does not take the notes it told.
    #[test]
    fn an_entry_past_retain_ms_expires_and_its_sender_is_told_at_its_next_run() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = pool_of(
            rooms_durable(8, 1_500),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r2", 2));
        clock.advance(1_001);
        deliver(&pool, join("r1", 3));
        assert_eq!(pool.evict_idle(), vec!["r2".to_string()]);
        clock.advance(600);
        assert_eq!(
            pool.expire(),
            vec!["r1".to_string()],
            "the sender in memory is run"
        );
        let expired: Vec<(u64, Option<String>)> = pool
            .take_errors()
            .into_iter()
            .filter_map(|error| match error {
                PoolError::OutboxExpired {
                    client,
                    number,
                    sender,
                    ..
                } if client == "client" => Some((number, sender)),
                _ => None,
            })
            .collect();
        assert_eq!(
            expired,
            vec![(1, Some("r1".to_string())), (2, Some("r2".to_string()))]
        );
        assert_eq!(
            outboxed(&store)
                .iter()
                .map(|(number, _)| *number)
                .collect::<Vec<_>>(),
            vec![3],
            "the young entry stays"
        );
        pool.run("r1");
        assert!(
            pool.due().contains(&"r2".to_string()),
            "the sender out of memory is due at once"
        );
        pool.run("r2");
        assert_eq!(
            lock(&probe.unhandled).as_slice(),
            [
                "error.communication".to_string(),
                "error.communication".to_string()
            ],
            "each sender is told once"
        );
        for key in ["r1", "r2"] {
            assert!(
                store.notes(key).expect("the notes").is_empty(),
                "the write of {key} took its note"
            );
        }
    }

    /// docs/adr/0109, D10: an orderly stop admits nothing more, saves every session in memory as
    /// a clean checkpoint and releases its lease; a pool started on the store after it restores
    /// each without `restored`. Red if `Pool::stop` takes its checkpoints as `Take::IfChanged`,
    /// or leaves a session in memory.
    #[test]
    fn a_stop_saves_every_session_clean_and_a_start_after_it_raises_no_restored() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, wire) = pool("p1", &store, &clock, &probe);
        deliver(&first, join("r1", 1));
        deliver(&first, join("r2", 2));
        wire.take();
        let report = first.stop(Instant::now() + Duration::from_secs(5));
        let mut saved = report.saved.clone();
        saved.sort();
        assert_eq!(saved, vec!["r1".to_string(), "r2".to_string()]);
        assert!(report.not_saved.is_empty(), "{:?}", report.not_saved);
        for key in ["r1", "r2"] {
            assert!(!first.is_live(key), "{key} is dropped");
            let loaded = checkpoint::load(&store, key).expect("read").expect("saved");
            assert!(loaded.checkpoint.clean, "{key}'s last checkpoint is clean");
        }
        assert_eq!(
            first.receive("client", join("r3", 3)),
            None,
            "a stopped pool admits nothing"
        );
        assert_eq!(
            wire.take()
                .iter()
                .map(|sent| sent.status)
                .collect::<Vec<_>>(),
            vec![Some(RpcStatus::Unavailable)],
            "a request it does not admit is answered as unavailable"
        );

        let (again, _) = pool("p1", &store, &clock, &probe);
        deliver(&again, join("r1", 4));
        deliver(&again, join("r2", 5));
        assert!(
            lock(&probe.unhandled).is_empty(),
            "a restore from a clean checkpoint raises no restored row: {:?}",
            lock(&probe.unhandled)
        );
        assert_eq!(probe.restored.load(Ordering::SeqCst), 2);
    }

    /// The pool a [`StopsWhileNaming`] store stops, once it is armed.
    type Stopper = Mutex<Option<std::sync::Weak<Pool<Rooms, Wire, Clock>>>>;

    /// A store that stops the pool it is armed with the first time it is asked which key an
    /// entry names: a stop decided while `Pool::due` reads the store, outside the table's lock.
    struct StopsWhileNaming {
        inner: MemoryStore,
        pool: Stopper,
    }

    impl SessionStore for StopsWhileNaming {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.inner.write(key, write)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            self.inner.indexed(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            let armed = lock(&self.pool).take();
            if let Some(pool) = armed.and_then(|pool| pool.upgrade()) {
                pool.stop(Instant::now() + Duration::from_secs(5));
            }
            self.inner.key_of(indexed)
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
    }

    /// docs/adr/0109, D10: a stop decided while `Pool::due` names from the store what came due,
    /// outside the table's lock, admits no session it named: the stop is read with the table
    /// held, as every admit reads it, and the session stays out of memory for the process that
    /// serves the key next. Red if `Pool::due` reads the stop only before it reads the store.
    #[test]
    fn a_stop_decided_while_due_reads_the_store_admits_nothing_it_named() {
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(StopsWhileNaming {
            inner: MemoryStore::new(),
            pool: Mutex::new(None),
        });
        let (pool, _wire) = pool_over("p1", Arc::clone(&store), &clock, &probe);
        deliver(
            &pool,
            from_client("remind", r#"{"room":"r1","after_ms":5000}"#, 1, false),
        );
        clock.advance(1_000);
        assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
        clock.advance(4_000);
        let pool = Arc::new(pool);
        *lock(&store.pool) = Some(Arc::downgrade(&pool));
        assert!(
            pool.due().is_empty(),
            "a session named after the stop was decided was admitted"
        );
        assert!(pool.health().stopped(), "{:?}", pool.health());
        assert!(
            hold(&pool.table).is_empty(),
            "the stopped pool holds a session it named"
        );
        assert!(!pool.is_live("r1"));
    }

    #[test]
    fn a_machine_not_pooled_or_a_renewal_not_below_the_lease_is_refused() {
        let store = Arc::new(MemoryStore::new());
        let config = PoolConfig {
            owner: "p1".to_string(),
            lease_ttl_ms: 1_000,
            renew_every_ms: 999,
        };
        let build = |machine: Machine, config: PoolConfig| {
            Pool::new(
                machine,
                config,
                Rooms {
                    probe: Arc::new(Probe::default()),
                },
                PoolStores::of(Arc::clone(&store)),
                Wire::default(),
                Clock::new(),
                sce_rust_metrics::none(),
            )
            .err()
        };
        assert_eq!(
            build(
                Machine {
                    sessions: None,
                    ..ROOMS
                },
                config.clone()
            ),
            Some(PoolConfigError::NotPooled {
                machine: "rooms".to_string()
            })
        );
        for renew_every_ms in [0, 1_000] {
            assert_eq!(
                build(
                    ROOMS,
                    PoolConfig {
                        renew_every_ms,
                        ..config.clone()
                    }
                ),
                Some(PoolConfigError::Renewal {
                    renew_every_ms,
                    lease_ttl_ms: 1_000
                })
            );
        }
        assert!(build(ROOMS, config).is_none());
    }

    /// A pool of `machine` as [`pool_of`] makes one, reporting to a recording adapter it answers
    /// with (docs/adr/0109, D16).
    fn pool_recorded(
        machine: Machine,
        owner: &str,
        store: Arc<impl SessionStore + 'static>,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire, Arc<Recording>) {
        let recording = Arc::new(Recording::new());
        let wire = Wire::default();
        let pool = Pool::new(
            machine,
            PoolConfig {
                owner: owner.to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::clone(probe),
            },
            PoolStores::of(store),
            wire.clone(),
            clock.clone(),
            Arc::clone(&recording) as Arc<dyn Metrics>,
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        pool.peer_ready("other");
        (pool, wire, recording)
    }

    /// docs/adr/0109, D16: each session the pool brings into memory is a load, one restored from
    /// a clean checkpoint is a clean restore, one saved and dropped as idle is an idle eviction,
    /// and the live sessions rise and fall with them. Red if `Pool::run`, `Pool::load`,
    /// `Pool::build` or `Pool::evict` stops reporting what it did.
    #[test]
    fn a_pool_reports_each_session_it_loads_restores_and_evicts() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire, recording) =
            pool_recorded(ROOMS, "p1", Arc::new(store.clone()), &clock, &probe);
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r2", 2));
        wire.take();
        assert_eq!(recording.counted(Counter::Loads), 2);
        assert_eq!(recording.level(Gauge::LiveSessions), 2);
        assert_eq!(
            recording.counted_in(&sce_rust_metrics::POOL_RESTORES),
            0,
            "both were started"
        );

        clock.advance(1_000);
        let mut evicted = pool.evict_idle();
        evicted.sort();
        assert_eq!(evicted, vec!["r1".to_string(), "r2".to_string()]);
        assert_eq!(
            recording.counted(Counter::Evictions {
                reason: Eviction::Idle
            }),
            2
        );
        assert_eq!(recording.level(Gauge::LiveSessions), 0);

        deliver(&pool, join("r1", 3));
        assert_eq!(recording.counted(Counter::Loads), 3);
        assert_eq!(
            recording.counted(Counter::Restores {
                checkpoint: RestoredFrom::Clean
            }),
            1
        );
        assert_eq!(
            recording.counted(Counter::Restores {
                checkpoint: RestoredFrom::NotClean
            }),
            0
        );
        assert_eq!(recording.level(Gauge::LiveSessions), 1);
        assert_eq!(recording.peak(Gauge::LiveSessions), 2);
    }

    /// docs/adr/0109, D16: a session restored from a checkpoint written while it ran (another
    /// process took its key over) is a restore that is not clean, the one that raises `restored`;
    /// the process that lost the key reports the renewal the store refused, and the session it
    /// dropped leaves its live sessions. Red if `Pool::build` reports every restore as clean, or
    /// `Pool::renew_leases` reports no refusal.
    #[test]
    fn a_pool_reports_a_restore_that_raises_restored_and_a_renewal_refused() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (first, first_wire, first_recording) =
            pool_recorded(ROOMS, "p1", Arc::new(store.clone()), &clock, &probe);
        let (second, second_wire, second_recording) =
            pool_recorded(ROOMS, "p2", Arc::new(store.clone()), &clock, &probe);
        deliver(&first, join("r1", 1));
        first_wire.take();
        clock.advance(LEASE_TTL_MS + 1);
        deliver(&second, join("r1", 2));
        second_wire.take();
        assert_eq!(
            second_recording.counted(Counter::Restores {
                checkpoint: RestoredFrom::NotClean
            }),
            1
        );

        assert_eq!(first.renew_leases(), vec!["r1".to_string()]);
        assert_eq!(first_recording.counted(Counter::LeaseRenewalsRefused), 1);
        first.run("r1");
        assert_eq!(
            first_recording.level(Gauge::LiveSessions),
            0,
            "the session whose key it lost left memory"
        );
        assert_eq!(second_recording.counted(Counter::LeaseRenewalsRefused), 0);
        assert_eq!(second_recording.level(Gauge::LiveSessions), 1);
    }

    /// docs/adr/0109, D16: an envelope shed at `max_live` and one shed at `max_inbox` are each
    /// reported under their own bound, and nothing else is reported shed. Red if `Pool::turn_away`
    /// reports another bound than the one `Pool::try_post` met.
    #[test]
    fn a_pool_reports_each_envelope_it_sheds_by_the_bound_it_met() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire, recording) =
            pool_recorded(rooms_bounded(1, 1), "p1", Arc::new(store), &clock, &probe);
        // r1 waits for an answer from another machine: it is not quiet, so no room is made.
        deliver(&pool, from_client("ask", r#"{"room":"r1"}"#, 1, false));
        assert_eq!(pool.receive("client", join("r2", 2)), None);
        assert_eq!(
            recording.counted(Counter::PoolSheds {
                reason: PoolShed::MaxLive
            }),
            1
        );
        assert_eq!(
            pool.receive("client", join("r1", 3)),
            Some("r1".to_string())
        );
        assert_eq!(pool.receive("client", join("r1", 4)), None);
        assert_eq!(
            recording.counted(Counter::PoolSheds {
                reason: PoolShed::MaxInbox
            }),
            1
        );
        assert_eq!(recording.counted_in(&sce_rust_metrics::POOL_SHEDS), 2);
        pool.run("r1");
        wire.take();
        assert_eq!(recording.counted_in(&sce_rust_metrics::POOL_SHEDS), 2);
    }

    /// docs/adr/0109, D16: the process holds its durable client's outbox and reports its depth
    /// as the envelopes it holds, through reads, appends, an acknowledgement and an expiry, and
    /// each entry the expiry deleted. Red if `Outboxes` moves the depth in one of those paths and
    /// not in its reverse, or `Outboxes::expire` reports no expiry.
    #[test]
    fn a_pool_reports_its_durable_clients_outbox_depth_and_expiries() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire, recording) = pool_recorded(
            rooms_durable(8, 1_500),
            "p1",
            Arc::new(store.clone()),
            &clock,
            &probe,
        );
        let outboxes = Arc::clone(pool.outboxes().expect("the client's outbox"));
        let held = || {
            outboxes
                .entries("client")
                .map_or(0, |kept| kept.envelopes.len() as i64)
        };
        deliver(&pool, join("r1", 1));
        deliver(&pool, join("r2", 2));
        let incarnation = outboxes
            .open("client", None, "ffffffffffffffffffffffffffffffff", T0)
            .expect("the outbox opened");
        assert_eq!(held(), 2);
        assert_eq!(recording.level(Gauge::OutboxDepth), held());

        clock.advance(1_001);
        deliver(&pool, join("r1", 3));
        assert_eq!(held(), 3);
        assert_eq!(recording.level(Gauge::OutboxDepth), held());

        outboxes
            .acknowledge("client", &incarnation, 1, clock.at())
            .expect("an acknowledgement");
        assert_eq!(held(), 2);
        assert_eq!(recording.level(Gauge::OutboxDepth), held());

        clock.advance(600);
        assert_eq!(
            pool.expire(),
            vec!["r2".to_string()],
            "only r2's entry is past retain_ms; r1's first was acknowledged"
        );
        assert_eq!(recording.counted(Counter::OutboxExpiries), 1);
        assert_eq!(held(), 1);
        assert_eq!(recording.level(Gauge::OutboxDepth), held());
    }

    /// A store whose listing of dues fails while `failing` is set, as a medium that cannot be
    /// read: what a readiness check reads.
    struct Unlisted {
        inner: MemoryStore,
        failing: AtomicBool,
    }

    impl SessionStore for Unlisted {
        fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
            self.inner.get(key)
        }

        fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
            self.inner.write(key, write)
        }

        fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
            if self.failing.load(Ordering::SeqCst) {
                return Err(Failure::new("the medium cannot be read"));
            }
            self.inner.due_before(ms, limit)
        }

        fn indexed(&self, key: &str) -> String {
            self.inner.indexed(key)
        }

        fn key_of(&self, indexed: &str) -> Result<Option<String>, Failure> {
            self.inner.key_of(indexed)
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
    }

    /// docs/adr/0109, D16: a pool accepts and reaches its store while it serves, is unready while
    /// its store cannot be read, says it is stopping while a stop waits for a run, and stopped
    /// once the stop ended, after which an envelope is shed as the pool stopping. Red if
    /// `Pool::health` reads its state from another flag than the stop sets, or does not ask the
    /// store.
    #[test]
    fn a_pool_says_whether_it_accepts_stops_and_reaches_its_store() {
        let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
        let store = Arc::new(Unlisted {
            inner: MemoryStore::new(),
            failing: AtomicBool::new(false),
        });
        let (pool, wire, recording) =
            pool_recorded(ROOMS, "p1", Arc::clone(&store), &clock, &probe);
        assert_eq!(
            pool.health(),
            Health {
                accepting: true,
                stopping: false,
                store_reachable: true,
            }
        );
        assert!(pool.health().ready());
        store.failing.store(true, Ordering::SeqCst);
        assert!(!pool.health().store_reachable);
        assert!(
            !pool.health().ready(),
            "a pool whose store fails is unready"
        );
        store.failing.store(false, Ordering::SeqCst);

        deliver(&pool, join("r1", 1));
        wire.take();
        let pool = Arc::new(pool);
        let slot = hold(&pool.table).get("r1").cloned().expect("r1's slot");
        // A run of r1 is going on: the stop waits for it until its deadline.
        let running = hold(&slot.live);
        let stopper = {
            let pool = Arc::clone(&pool);
            std::thread::spawn(move || pool.stop(Instant::now() + Duration::from_millis(300)))
        };
        let until = Instant::now() + Duration::from_secs(5);
        let mut seen = pool.health();
        while !seen.stopping && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
            seen = pool.health();
        }
        assert!(seen.stopping && !seen.accepting, "{seen:?}");
        let report = stopper.join().expect("the stop did not panic");
        drop(running);
        assert_eq!(report.not_saved.len(), 1, "{:?}", report.not_saved);
        let stopped = pool.health();
        assert!(stopped.stopped(), "{stopped:?}");
        assert!(!stopped.ready());

        assert_eq!(pool.receive("client", join("r2", 2)), None);
        assert_eq!(
            recording.counted(Counter::PoolSheds {
                reason: PoolShed::Stopping
            }),
            1
        );
    }

    /// The open machine `phone`, whose instances post to the rooms over `https` under
    /// `receipt: durable` and are judged by their completion records (docs/adr/0113, D5): one
    /// of them is a member at once, as a member a minute after its last exchange.
    const PHONE: OpenPeer = OpenPeer {
        peer: Peer {
            name: "phone",
            config: PeerConfig {
                transport: "https",
                responders: Responders::Instance,
                ..CLIENT
            },
            link: PeerLink::HttpsAccept {
                listen: "0.0.0.0:8443",
                authenticator: crate::peers::HttpsAuthenticator::Key,
                max_hold_ms: 30_000,
                max_body_bytes: 1_048_576,
                absence_ms: 120_000,
                mailbox: 1024,
                max_clients: 100_000,
                max_response_bytes: 1_048_576,
                rate: crate::peers::EdgeRates::DEFAULT,
                trusted_proxies: &[],
                sign: None,
                max_skew_ms: 300_000,
                fresh_ms: None,
                receipt: crate::peers::Receipt::Durable {
                    window: 1024,
                    retry_ms: 1_000,
                },
                retain_ms: 60_000,
                blobs: None,
            },
        },
        members: crate::peers::Members {
            lease_ms: 60_000,
            provisional_ms: 60_000,
            max_instances: 1,
            max_subscriptions: 0,
            person: None,
        },
    };

    /// The rooms, bound to the instances of [`PHONE`] as well as to the client.
    const OPEN_ROOMS: Machine = Machine {
        open_peers: &[PHONE],
        ..ROOMS
    };

    /// A pool of [`OPEN_ROOMS`] over `store`, which keeps the members of `phone` too.
    fn open_pool(
        store: &MemoryStore,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        open_pool_of(OPEN_ROOMS, store, clock, probe)
    }

    /// A pool of `rooms`, bound to an open machine, over `store`, which keeps its members too.
    fn open_pool_of(
        rooms: Machine,
        store: &MemoryStore,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        let wire = Wire::default();
        let pool = Pool::new(
            rooms,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::clone(probe),
            },
            PoolStores::of(Arc::new(store.clone())).members(),
            wire.clone(),
            clock.clone(),
            sce_rust_metrics::none(),
        )
        .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
        pool.peer_ready("client");
        (pool, wire)
    }

    /// The request the instance `instance` of `phone` numbered `number` in its incarnation: a
    /// join of `room`, under the wire invoke id `id(0x44, number)`.
    fn from_instance(instance: &str, room: &str, number: u32) -> Vec<u8> {
        let data = alloc::format!(r#"{{"room":"{room}"}}"#);
        sent_by(instance, "service.request.join", &data, number, true)
    }

    /// The envelope the instance `instance` of `phone` numbered `number` in its incarnation:
    /// `event` with `data`, a request under the wire invoke id `id(0x44, number)` when `request`.
    fn sent_by(instance: &str, event: &str, data: &str, number: u32, request: bool) -> Vec<u8> {
        let (envelope_id, wire_id) = (id(0x33, number), id(0x44, number));
        Envelope {
            id: (&envelope_id).into(),
            source: within("phone").unwrap(),
            instance: Some(within(instance).unwrap()),
            event_type: within(event).unwrap(),
            pattern: if request {
                PatternKind::RpcRequest
            } else {
                PatternKind::FireForget
            },
            datacontenttype: PayloadCodec::Json,
            data: within(data.as_bytes()).unwrap(),
            invoke_id: request.then(|| (&wire_id).into()),
            sequence_no: Some(u64::from(number)),
            ..Envelope::new()
        }
        .encode_to_vec()
    }

    /// The request of `phone/a1` numbered `number` that r1 answers in a later macrostep: once the
    /// client answered what r1 asks it for ([`the_client_answers_r1`]).
    fn relayed_by_a1(number: u32) -> Vec<u8> {
        let data = r#"{"room":"r1","to":"client","join":"r9"}"#;
        sent_by("a1", "service.request.relay", data, number, true)
    }

    /// What r1 waits for to answer the request of [`relayed_by_a1`], the client's `n`th envelope.
    fn the_client_answers_r1(n: u32) -> Vec<u8> {
        from_client("service.response.join", r#"{"room":"r1"}"#, n, false)
    }

    /// An instance that stands under `incarnation` and has every answer it was given.
    fn standing(incarnation: u64) -> Standing {
        Standing {
            incarnation,
            mark: 1,
            behind: None,
        }
    }

    /// The incarnation `store` makes `member` a member under, at the clock's moment: the offer a
    /// join with `nonce` drew, confirmed by the exchange that names it.
    fn joined(store: &MemoryStore, member: &str, nonce: &str, clock: &Clock) -> u64 {
        let terms = PHONE.members.terms();
        let offered = store
            .offer(member, nonce, terms.provisional_ms, clock.at())
            .expect("a join is answered");
        match store
            .admit(member, offered.incarnation, 1, terms, clock.at())
            .expect("an exchange is judged")
        {
            sce_rust_session_store::Admission::Confirmed { .. } => offered.incarnation,
            other => panic!("the offer of {member} was not confirmed: {other:?}"),
        }
    }

    /// docs/adr/0113, D5, and docs/formal/OpenInstances.tla, `OpenInstances_without_recheck`:
    /// the write that keeps a session's checkpoint names the incarnation each envelope it took in
    /// was taken in under, and keeps nothing once the store no longer holds one. The session is
    /// restored from what the store keeps and what it took in is lost to its sender, who carries
    /// it again; an envelope its session then finds fenced is told as fenced, which the edge
    /// answers `412`. Red if the pool's write names no incarnation: the join made under the
    /// ended incarnation is kept, and the room holds two members.
    #[test]
    fn a_run_under_an_incarnation_that_ended_is_not_kept_and_its_session_is_restored() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = open_pool(&store, &clock, &probe);
        let first = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let standing = Standing {
            incarnation: first,
            mark: 1,
            behind: None,
        };
        let (key, taken) =
            pool.receive_member("phone/a1", first, standing, from_instance("a1", "r1", 1));
        assert_eq!(key.as_deref(), Some("r1"));
        pool.run("r1");
        assert_eq!(taken.fate(), Fate::Settled);
        assert_eq!(stored_members(&store, "r1"), 1);
        assert!(
            wire.take().is_empty(),
            "an instance's replies are kept in its outbox"
        );
        let replies = outboxed_of(&store, "phone/a1");
        assert_eq!(replies.len(), 1, "{replies:?}");

        // The instance joins again, which ends its first incarnation, while its next request,
        // taken in by the edge under the first, waits for its session.
        let second = joined(&store, "phone/a1", "n2", &clock);
        let (_, late) =
            pool.receive_member("phone/a1", first, standing, from_instance("a1", "r1", 2));
        pool.run("r1");
        assert_eq!(late.fate(), Fate::Lost, "its sender carries it again");
        assert_eq!(
            stored_members(&store, "r1"),
            1,
            "nothing of the run under the ended incarnation is kept"
        );
        assert!(
            pool.take_errors().iter().any(|error| matches!(
                error,
                PoolError::Fenced { key, incarnation, current }
                    if key == "r1" && *incarnation == first && *current == Some(second)
            )),
            "the refused write is told"
        );
        assert!(
            outboxed_of(&store, "phone/a1").is_empty(),
            "the first incarnation's outbox ended with it, and no reply left for what was not kept"
        );

        // Carried again with the store's latest answer, its restored session fences it.
        let (_, again) = pool.receive_member(
            "phone/a1",
            first,
            Standing {
                incarnation: second,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 2),
        );
        pool.run("r1");
        assert_eq!(again.fate(), Fate::Fenced { current: second });
        assert_eq!(stored_members(&store, "r1"), 1);
    }

    /// docs/adr/0113, D4 and D6: what concerns one instance (its readiness, the store's answer
    /// for its member) reaches only the sessions whose routers bind it, and the end of its
    /// membership unbinds it there, so the next instance takes its place among the deployment's
    /// `max_instances`. Red if readiness is told to every session, or if an ended member stays
    /// bound: the next instance's request is then shed.
    #[test]
    fn an_instance_reaches_only_the_sessions_that_bind_it_and_its_end_unbinds_it() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        deliver(&pool, join("r2", 1));
        let a1 = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let (key, _) = pool.receive_member(
            "phone/a1",
            a1,
            Standing {
                incarnation: a1,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(
            pool.peer_not_ready("phone/a1"),
            vec!["r1".to_string()],
            "r2 binds no instance and is not told"
        );
        assert_eq!(pool.peer_ready("phone/a1"), vec!["r1".to_string()]);
        assert_eq!(
            pool.stand(
                "phone/a1",
                Standing {
                    incarnation: a1,
                    mark: 2,
                    behind: None,
                }
            ),
            vec!["r1".to_string()]
        );
        pool.run("r1");
        assert!(pool.end_members().is_empty(), "the member stands");

        clock.advance(PHONE.members.lease_ms + 1);
        assert_eq!(pool.end_members(), vec!["r1".to_string()]);
        pool.run("r1");
        assert!(
            pool.peer_ready("phone/a1").is_empty(),
            "no session binds it any more"
        );
        let b2 = joined(&store, "phone/b2", "n1", &clock);
        let (_, next) = pool.receive_member(
            "phone/b2",
            b2,
            Standing {
                incarnation: b2,
                mark: 1,
                behind: None,
            },
            from_instance("b2", "r1", 1),
        );
        pool.run("r1");
        assert_eq!(next.fate(), Fate::Settled, "{:?}", pool.take_errors());
        assert_eq!(stored_members(&store, "r1"), 2);
    }

    /// docs/adr/0113, D4, and docs/adr/0109, D10: an instance of an open machine whose binding is
    /// durable keeps its replies in an outbox of its own, which ends with its membership: what it
    /// still owes is let go and told to the session that sent it, as SCE_MESH.md section 16.7 row
    /// 15, and the outbox is closed, so the instance's next incarnation is handed nothing the one
    /// before was owed. Red if `end_members` leaves the outbox standing, or if the pool sends an
    /// instance's reply on the transport instead of keeping it.
    #[test]
    fn an_instances_outbox_ends_with_its_membership() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = open_pool(&store, &clock, &probe);
        let a1 = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let (key, taken) = pool.receive_member(
            "phone/a1",
            a1,
            Standing {
                incarnation: a1,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
        assert!(wire.take().is_empty(), "kept in its outbox, not sent");
        assert_eq!(outboxed_of(&store, "phone/a1").len(), 1);

        clock.advance(PHONE.members.lease_ms + 1);
        let run = pool.end_members();
        assert!(run.contains(&"r1".to_string()), "{run:?}");
        assert!(
            store.outbox("phone/a1").expect("the outbox read").is_none(),
            "the outbox ended with the member"
        );
        assert!(
            pool.take_errors().iter().any(|error| matches!(
                error,
                PoolError::OutboxExpired { client, sender, .. }
                    if client == "phone/a1" && sender.as_deref() == Some("r1")
            )),
            "what it still owed is told"
        );
    }

    /// docs/adr/0116, D6: a revocation the host makes of its store (`end_revoked`) ends the
    /// incarnation at once, and the sweep that follows tells it as it tells one whose lease ran out,
    /// though no lease did: the session that binds the instance unbinds it, and is told what the
    /// outbox still owed. Red if the store removes the member itself: no sweep finds it, and the
    /// session holds the instance, and its place among the deployment's, for good.
    #[test]
    fn an_incarnation_a_host_revokes_is_told_by_the_next_sweep() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        let a1 = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        pool.receive_member("phone/a1", a1, standing(a1), from_instance("a1", "r1", 1));
        pool.run("r1");
        assert_eq!(outboxed_of(&store, "phone/a1").len(), 1);

        let ended = store
            .end_revoked(sce_rust_session_store::Revocation::Instance("phone/a1"))
            .expect("the store ends it");
        assert_eq!(ended.len(), 1);
        assert_eq!(pool.end_members(), ["r1"]);
        pool.run("r1");
        assert!(!binds(&store, "r1", "phone/a1"));
        assert!(
            pool.peer_ready("phone/a1").is_empty(),
            "no session binds it"
        );
        assert!(
            pool.take_errors().iter().any(|error| matches!(
                error,
                PoolError::OutboxExpired { client, sender, .. }
                    if client == "phone/a1" && sender.as_deref() == Some("r1")
            )),
            "what it still owed is told"
        );
        assert!(pool.end_members().is_empty(), "and told once");
    }

    /// docs/adr/0116, D1: an instance that joined again, for another person it may be, is given
    /// nothing its last incarnation was sent, before any sweep of members ran: the confirmation let
    /// go of what the outbox still owed, and the session that sent it is told as SCE_MESH.md section
    /// 16.7 row 15 once the pool is told of the confirmation. Red if a confirmation leaves the outbox
    /// standing: the next exchange carries the reply the last incarnation was owed; and if
    /// `Pool::stand` leaves the notes unread: the session goes on as if its reply had been taken.
    #[test]
    fn an_instance_confirmed_again_is_given_nothing_it_was_sent_before() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        let first = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let standing = |incarnation| Standing {
            incarnation,
            mark: 1,
            behind: None,
        };
        let (key, taken) = pool.receive_member(
            "phone/a1",
            first,
            standing(first),
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
        let outboxes = pool.outboxes().expect("the pool keeps the outboxes");
        let carried = |under: u64| {
            outboxes
                .open("phone/a1", Some(under), &epoch_of(under), clock.at())
                .expect("the exchange opens the outbox");
            outboxes
                .response("phone/a1", 65_536)
                .expect("an outbox held")
        };
        assert_eq!(carried(first).first, Some(1), "the reply it is owed");

        let second = joined(&store, "phone/a1", "n2", &clock);
        let given = carried(second);
        assert_eq!((given.first, given.body), (None, Vec::new()));
        assert_eq!(given.incarnation, epoch_of(second), "an outbox of its own");

        assert!(lock(&probe.unhandled).is_empty());
        assert_eq!(
            pool.stand("phone/a1", standing(second)),
            vec!["r1".to_string()]
        );
        pool.run("r1");
        assert_eq!(
            lock(&probe.unhandled).as_slice(),
            ["error.communication".to_string()],
            "the session that sent the reply is told it was not taken"
        );
        assert!(
            store.notes("r1").expect("the notes").is_empty(),
            "and its write took the note"
        );
    }

    /// docs/adr/0116, D1: what a session writes for an instance is written for the incarnation the
    /// session knows, and an outbox takes nothing written for one that ended. So what a session told
    /// nothing yet of the instance's next confirmation sends it (an event, and the answer of a
    /// request the last incarnation made) is kept for nobody: the write that would keep it notes it
    /// for the session, whose machine is told of each in the same run as SCE_MESH.md section 16.7
    /// row 15, and the host is told of each. Once the session is told, or takes something of the next
    /// incarnation in, what it sends is that one's. Red if the pool's write names no incarnation, or
    /// the store appends what is written for one that ended: the next incarnation, which may act for
    /// another person, is then handed the last one's reminder and answer; and if the notes of a write
    /// are left to the next run: the machine is told nothing here.
    #[test]
    fn an_instance_confirmed_again_is_sent_nothing_meant_for_its_last_incarnation() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        let first = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let remind = sent_by("a1", "remind", r#"{"room":"r1","after_ms":5000}"#, 1, false);
        for bytes in [remind, relayed_by_a1(2)] {
            let (key, taken) = pool.receive_member("phone/a1", first, standing(first), bytes);
            pool.run(key.as_deref().expect("placed"));
            assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
        }
        assert!(outboxed_of(&store, "phone/a1").is_empty(), "nothing is due");

        let second = joined(&store, "phone/a1", "n2", &clock);
        clock.advance(5_000);
        for key in pool.due() {
            pool.run(&key);
        }
        assert!(outboxed_of(&store, "phone/a1").is_empty(), "the reminder");
        assert_eq!(
            lock(&probe.unhandled).as_slice(),
            ["error.communication"],
            "the session is told in the run that sent it"
        );
        deliver(&pool, the_client_answers_r1(1));
        assert!(outboxed_of(&store, "phone/a1").is_empty(), "the answer");
        assert_eq!(
            lock(&probe.unhandled).as_slice(),
            ["error.communication", "error.communication"]
        );
        assert!(
            store.notes("r1").expect("the notes").is_empty(),
            "its writes took them"
        );
        let told = pool.take_errors();
        let let_go = |error: &&PoolError| {
            matches!(
                error,
                PoolError::OutboxExpired { client, number: 0, sender: Some(sender), .. }
                    if client == "phone/a1" && sender == "r1"
            )
        };
        assert_eq!(told.iter().filter(let_go).count(), 2, "{told:?}");

        // Told of the confirmation, the session goes on with the instance that stands.
        for key in pool.stand("phone/a1", standing(second)) {
            pool.run(&key);
        }
        assert_eq!(lock(&probe.unhandled).len(), 2, "nothing is told twice");
        let (_, taken) = pool.receive_member(
            "phone/a1",
            second,
            standing(second),
            from_instance("a1", "r1", 1),
        );
        pool.run("r1");
        assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
        assert_eq!(
            outboxed_of(&store, "phone/a1"),
            [(1, "service.response.join".to_string())]
        );
    }

    /// docs/adr/0116, D1: a refusal the pool answers in a session's place waits for its exchange to
    /// be acknowledged, and is written for the incarnation the request was made under. Red if
    /// `Pool::append_answers` names none: the instance's next incarnation is then answered a request
    /// it never made.
    #[test]
    fn a_refusal_the_pool_makes_is_not_given_to_the_next_incarnation() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        let first = joined(&store, "phone/a1", "n1", &clock);
        let (key, refused) = pool.receive_member(
            "phone/a1",
            first,
            standing(first),
            sent_by("a1", "service.request.join", "{}", 1, true),
        );
        assert_eq!(
            (key, refused.fate()),
            (None, Fate::Answered),
            "no room named"
        );
        joined(&store, "phone/a1", "n2", &clock);
        assert_eq!(pool.acknowledge(&[refused]), Acknowledgement::Given);
        assert!(outboxed_of(&store, "phone/a1").is_empty());
        let told = pool.take_errors();
        assert!(
            matches!(
                told.as_slice(),
                [PoolError::OutboxExpired { client, number: 0, sender: None, .. }]
                    if client == "phone/a1"
            ),
            "{told:?}"
        );
    }

    /// docs/adr/0116, D1: a session out of memory while its instance was confirmed again was told
    /// nothing of it, and answers a request of the last incarnation in the run that loads it. The
    /// load tells its router what the store holds, whatever the binding's receipt, so the answer is
    /// one to a request the instance has not made. Red if `Pool::unbind_ended` tells the endpoint
    /// nothing of a member that stands.
    #[test]
    fn a_session_loaded_after_a_confirmation_answers_the_last_incarnation_nothing() {
        for durable in [true, false] {
            let (store, clock, probe) =
                (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
            let pool = || {
                if durable {
                    open_pool(&store, &clock, &probe)
                } else {
                    transport_pool(&store, &clock, &probe)
                }
            };
            let first = joined(&store, "phone/a1", "n1", &clock);
            let (saves, _wire) = pool();
            let (key, taken) =
                saves.receive_member("phone/a1", first, standing(first), relayed_by_a1(1));
            saves.run(key.as_deref().expect("placed"));
            assert_eq!(taken.fate(), Fate::Settled, "{:?}", saves.take_errors());
            let stopped = saves.stop(Instant::now() + Duration::from_secs(5));
            assert_eq!(stopped.saved, ["r1"]);

            joined(&store, "phone/a1", "n2", &clock);
            let (loads, wire) = pool();
            deliver(&loads, the_client_answers_r1(1));
            assert!(
                probed_relay_is_answered(&store),
                "r1 took the client's answer in"
            );
            assert!(
                outboxed_of(&store, "phone/a1").is_empty(),
                "durable: {durable}"
            );
            assert!(
                wire.take().iter().all(|sent| sent.peer != "phone/a1"),
                "durable: {durable}"
            );
        }
    }

    /// Whether r1, as `store` keeps it, owes nobody the answer of a relayed request any more.
    fn probed_relay_is_answered(store: &MemoryStore) -> bool {
        let loaded = checkpoint::load(store, "r1").expect("read").expect("saved");
        answering_of(&loaded.checkpoint.state).is_none()
    }

    /// The incarnation an outbox opened under the membership `incarnation` numbers in, for a test.
    fn epoch_of(incarnation: u64) -> String {
        alloc::format!("{incarnation:032x}")
    }

    /// docs/adr/0113, D4: a pool that stopped ends no member whose lease ran out, since it can
    /// tell no session of the end; the store keeps the member for a process that serves the
    /// sessions binding it. Red if `Pool::end_members` reads no stop: the store then ends the
    /// member, and the session saved by the stop binds it with nothing left to end it.
    #[test]
    fn a_stopped_pool_ends_no_member() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        let a1 = joined(&store, "phone/a1", "n1", &clock);
        pool.peer_ready("phone/a1");
        let (key, _) = pool.receive_member(
            "phone/a1",
            a1,
            Standing {
                incarnation: a1,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(
            pool.stop(Instant::now() + Duration::from_secs(5)).saved,
            ["r1"]
        );
        clock.advance(PHONE.members.lease_ms + 1);
        assert!(
            pool.end_members().is_empty(),
            "a stopped pool told a session"
        );
        let ended = store
            .end_expired(clock.at(), WAKE_BATCH)
            .expect("the store answers");
        assert_eq!(
            ended
                .iter()
                .map(|ended| ended.member.as_str())
                .collect::<Vec<_>>(),
            ["phone/a1"],
            "the stopped pool ended the member in the store"
        );
    }

    /// Whether the last durable checkpoint of the session `key` binds `peer`.
    fn binds(store: &MemoryStore, key: &str, peer: &str) -> bool {
        checkpoint::load(store, key)
            .expect("read")
            .expect("saved")
            .checkpoint
            .endpoints
            .iter()
            .any(|section| section.router.peers.iter().any(|bound| bound.peer == peer))
    }

    /// r1, a session of a pool over `store`, binds the instance phone/a1, whose member joined at
    /// the clock's moment, and is saved by the pool's stop: the process that served it serves
    /// nothing more, and the next one keeps no session in memory.
    fn bound_and_saved(store: &MemoryStore, clock: &Clock, probe: &Arc<Probe>) {
        let (pool, _wire) = open_pool(store, clock, probe);
        let a1 = joined(store, "phone/a1", "n1", clock);
        pool.peer_ready("phone/a1");
        let (key, taken) = pool.receive_member(
            "phone/a1",
            a1,
            Standing {
                incarnation: a1,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
        assert_eq!(
            pool.stop(Instant::now() + Duration::from_secs(5)).saved,
            ["r1"]
        );
        assert!(
            binds(store, "r1", "phone/a1"),
            "the saved session binds the instance"
        );
    }

    /// The request of the instance phone/b2, which joins now, to join r1 in `pool`, run: settled
    /// only when r1 binds no other instance, since the deployment allows one.
    fn b2_joins_r1(pool: &Pool<Rooms, Wire, Clock>, store: &MemoryStore, clock: &Clock) -> Fate {
        let b2 = joined(store, "phone/b2", "n1", clock);
        let (_, taken) = pool.receive_member(
            "phone/b2",
            b2,
            Standing {
                incarnation: b2,
                mark: 1,
                behind: None,
            },
            from_instance("b2", "r1", 1),
        );
        pool.run("r1");
        taken.fate()
    }

    /// docs/adr/0113, D4 and D6, amended 2026-12-09: the end of a membership the store made while
    /// no session in memory bound its instance reaches the session that binds it when it is
    /// loaded, which unbinds it there, so the next instance takes its place among the
    /// deployment's `max_instances`. Red if `Pool::build` leaves what the restored router binds
    /// as it is (`Pool::unbind_ended` not called): the next instance's request is then shed.
    #[test]
    fn an_end_made_while_its_session_was_out_of_memory_unbinds_the_instance_at_its_load() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        bound_and_saved(&store, &clock, &probe);
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        clock.advance(PHONE.members.lease_ms + 1);
        assert!(
            pool.end_members().is_empty(),
            "no session in memory binds the instance"
        );
        assert_eq!(
            store.membership("phone/a1").expect("read").member,
            None,
            "the store ended the member"
        );
        assert!(
            binds(&store, "r1", "phone/a1"),
            "nothing told the saved session"
        );
        assert_eq!(
            b2_joins_r1(&pool, &store, &clock),
            Fate::Settled,
            "{:?}",
            pool.take_errors()
        );
        assert!(
            !binds(&store, "r1", "phone/a1"),
            "the load unbound the ended instance, and the write kept it"
        );
        assert_eq!(stored_members(&store, "r1"), 2);
    }

    /// docs/adr/0113, D4 and D6, amended 2026-12-09: a session saved by a stop while it bound an
    /// instance whose lease then ran out unbinds it when it is loaded, though no pool removed the
    /// member: a member whose end is past is no member, swept or not. Red if the load reads only
    /// whether the store holds a member (`member.ends_ms() > now` dropped): the next instance's
    /// request is then shed.
    #[test]
    fn a_member_that_ran_out_and_was_not_swept_is_unbound_at_its_sessions_load() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        bound_and_saved(&store, &clock, &probe);
        clock.advance(PHONE.members.lease_ms + 1);
        assert!(
            store.membership("phone/a1").expect("read").member.is_some(),
            "no pool removed the member"
        );
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        assert_eq!(
            b2_joins_r1(&pool, &store, &clock),
            Fate::Settled,
            "{:?}",
            pool.take_errors()
        );
        assert!(!binds(&store, "r1", "phone/a1"));
    }

    /// docs/adr/0113, D4 and D6, amended 2026-12-09: an instance whose member stands stays bound
    /// when its session is loaded, and the session holds it, so that its readiness reaches the
    /// session. Red if the load unbinds every instance it reads, or holds none of those it keeps
    /// (`Pool::hold_bound` not called from `Pool::unbind_ended`): readiness then reaches no
    /// session.
    #[test]
    fn a_member_that_stands_stays_bound_and_held_at_its_sessions_load() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        bound_and_saved(&store, &clock, &probe);
        let (pool, _wire) = open_pool(&store, &clock, &probe);
        deliver(&pool, join("r1", 1));
        assert!(pool.is_live("r1"));
        assert!(
            binds(&store, "r1", "phone/a1"),
            "the instance whose member stands is bound"
        );
        assert_eq!(pool.peer_ready("phone/a1"), vec!["r1".to_string()]);
    }

    /// A pool whose machine is bound to an open machine, over a store of which one kind of call
    /// fails while the others are answered.
    mod half_down {
        use super::failing::HalfDown;
        use super::*;
        use sce_rust_session_store::{Cursor, Owed};

        /// A pool of [`OPEN_ROOMS`] over `store`, which keeps the members of `phone` too.
        pub(super) fn open_pool_over(
            store: &Arc<HalfDown>,
            clock: &Clock,
            probe: &Arc<Probe>,
        ) -> Pool<Rooms, Wire, Clock> {
            let pool = Pool::new(
                OPEN_ROOMS,
                PoolConfig {
                    owner: "p1".to_string(),
                    lease_ttl_ms: LEASE_TTL_MS,
                    renew_every_ms: 3_000,
                },
                Rooms {
                    probe: Arc::clone(probe),
                },
                PoolStores::of(Arc::clone(store)).members(),
                Wire::default(),
                clock.clone(),
                sce_rust_metrics::none(),
            )
            .unwrap_or_else(|error| panic!("a pooled machine: {error:?}"));
            pool.peer_ready("client");
            pool
        }

        /// docs/adr/0248, D2 and D4: the first checkpoint this process makes of a session asks the
        /// store whether it holds the changelogs of the values the session publishes. A store that
        /// is away then failed the checkpoint: the run ends there with its next input left, says
        /// so, and tells the host once; the next run keeps both inputs. Red if the pool takes it
        /// for a checkpoint it could not make itself, and goes on to the next input to ask the
        /// store again.
        #[test]
        fn a_run_ends_at_a_changelog_the_store_was_away_for() {
            let store = Arc::new(HalfDown::default());
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            let pool = Pool::new(
                PUBLISHING,
                PoolConfig {
                    owner: "p1".to_string(),
                    lease_ttl_ms: LEASE_TTL_MS,
                    renew_every_ms: 3_000,
                },
                Rooms {
                    probe: Arc::clone(&probe),
                },
                PoolStores::of(Arc::clone(&store)).members().values(),
                Wire::default(),
                clock.clone(),
                sce_rust_metrics::none(),
            )
            .unwrap_or_else(|error| panic!("a publishing pool: {error:?}"));
            pool.peer_ready("client");
            let kept = || {
                let of = Published {
                    value: "members",
                    viewer: "",
                };
                match store.inner.owed("r1", of, Cursor::Nothing, 8) {
                    Ok(Some(Owed::Page { rows, .. })) => rows[0].bytes.clone(),
                    other => panic!("expected the value's one page, got {other:?}"),
                }
            };
            deliver(&pool, join("r1", 1));
            clock.advance(ROOMS_SESSIONS.idle_ms);
            assert_eq!(pool.evict_idle(), ["r1"]);
            assert_eq!(kept(), [1]);

            store.unlisted.store(true, Ordering::SeqCst);
            for n in [2, 3] {
                assert!(pool.receive("client", join("r1", n)).is_some());
            }
            assert_eq!(pool.run("r1"), Ran::StoreAway);
            let errors = pool.take_errors();
            assert!(
                matches!(errors.as_slice(), [PoolError::Store { key: Some(key), .. }] if key == "r1"),
                "told once: {errors:?}"
            );

            store.unlisted.store(false, Ordering::SeqCst);
            assert_eq!(pool.run("r1"), Ran::Done);
            assert_eq!(kept(), [3], "the member of each input");
            assert!(pool.take_errors().is_empty());
        }

        /// docs/adr/0113, D4 and D6, amended 2026-12-09: a load whose store cannot answer for the
        /// members of the instances the checkpoint binds is refused, as every read of the store a
        /// load makes is, and told to the host. Red if `Pool::unbind_ended` takes a failed read
        /// for a member that stands, or for one that ended: the session is then loaded with its
        /// bindings unchecked.
        #[test]
        fn a_load_whose_bindings_cannot_be_checked_is_refused() {
            let store = Arc::new(HalfDown {
                unread: AtomicBool::new(true),
                ..HalfDown::default()
            });
            let inner = &store.inner;
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            bound_and_saved(inner, &clock, &probe);
            let pool = open_pool_over(&store, &clock, &probe);
            let key = pool
                .receive("client", join("r1", 1))
                .expect("placed in a session");
            pool.run(&key);
            assert!(
                !pool.is_live("r1"),
                "a session whose bindings were not checked was loaded"
            );
            let errors = pool.take_errors();
            assert!(
                errors.iter().any(
                    |error| matches!(error, PoolError::Store { key: Some(key), .. } if key == "r1")
                ),
                "the failed read is told: {errors:?}"
            );
            assert!(
                binds(inner, "r1", "phone/a1"),
                "nothing of the refused load is kept"
            );
        }

        /// docs/adr/0248, D2, and docs/adr/0113, D5: a session whose save failed holds a run made
        /// under an incarnation, and may sit idle with it. Once that incarnation ended, the clean
        /// checkpoint it is to be let go with is refused, and it is let go of all the same, with
        /// its lease and without that run: what it took in is lost to its sender. Red if
        /// `Pool::evict` keeps it in memory, where what is not to be kept goes on being served.
        #[test]
        fn an_idle_session_whose_unsaved_run_is_fenced_is_let_go_without_it() {
            let store = Arc::new(HalfDown::default());
            let inner = &store.inner;
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            let pool = open_pool_over(&store, &clock, &probe);
            deliver(&pool, join("r1", 1));
            let first = joined(inner, "phone/a1", "n1", &clock);
            pool.peer_ready("phone/a1");

            store.unsaved.store(true, Ordering::SeqCst);
            let note = Envelope {
                id: (&id(0x33, 1)).into(),
                source: within("phone").unwrap(),
                instance: Some(within("a1").unwrap()),
                event_type: within("note").unwrap(),
                pattern: PatternKind::FireForget,
                datacontenttype: PayloadCodec::Json,
                data: within(&br#"{"room":"r1"}"#[..]).unwrap(),
                sequence_no: Some(1),
                ..Envelope::new()
            }
            .encode_to_vec();
            let standing = Standing {
                incarnation: first,
                mark: 1,
                behind: None,
            };
            let (_, noted) = pool.receive_member("phone/a1", first, standing, note);
            pool.run("r1");
            assert_eq!(noted.fate(), Fate::Pending, "its save failed");
            pool.take_errors();

            let second = joined(inner, "phone/a1", "n2", &clock);
            store.unsaved.store(false, Ordering::SeqCst);
            clock.advance(1_000);
            assert_eq!(pool.evict_idle(), ["r1".to_string()]);
            assert!(!pool.is_live("r1"));
            assert_eq!(noted.fate(), Fate::Lost, "its sender carries it again");
            assert!(
                matches!(
                    pool.take_errors().as_slice(),
                    [PoolError::Fenced { key, incarnation, current }]
                        if key == "r1" && *incarnation == first && *current == Some(second)
                ),
                "the refused save is told, and nothing else failed"
            );
            assert!(
                !binds(inner, "r1", "phone/a1"),
                "nothing of the run under the ended incarnation is kept"
            );
            inner
                .acquire("r1", "another", 1, clock.at())
                .expect("its lease was given up");
        }

        /// docs/adr/0248, D4: a run whose save was refused for an ended incarnation lets its session
        /// go, and ends there when the store is away as the lease is given back: loading the session
        /// again for what waits would ask the store once more. The next run loads it. Red if the run
        /// goes on to that load.
        #[test]
        fn a_run_that_was_fenced_ends_at_a_store_that_is_away() {
            let store = Arc::new(HalfDown::default());
            let inner = &store.inner;
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            let pool = open_pool_over(&store, &clock, &probe);
            deliver(&pool, join("r1", 1));
            let first = joined(inner, "phone/a1", "n1", &clock);
            pool.peer_ready("phone/a1");
            let standing = Standing {
                incarnation: first,
                mark: 1,
                behind: None,
            };
            let (_, late) =
                pool.receive_member("phone/a1", first, standing, from_instance("a1", "r1", 1));
            let (_, waits) = pool.receive_with_receipt("client", join("r1", 2));
            joined(inner, "phone/a1", "n2", &clock);

            store.unreleased.store(true, Ordering::SeqCst);
            pool.run("r1");
            assert_eq!((late.fate(), waits.fate()), (Fate::Lost, Fate::Pending));
            assert!(!pool.is_live("r1"), "loaded again while the store was away");
            let errors = pool.take_errors();
            assert!(
                matches!(
                    errors.as_slice(),
                    [PoolError::Fenced { key, .. }, PoolError::Store { key: Some(of), .. }]
                        if key == "r1" && of == "r1"
                ),
                "{errors:?}"
            );

            store.unreleased.store(false, Ordering::SeqCst);
            pool.run("r1");
            assert_eq!(waits.fate(), Fate::Settled);
            assert_eq!(stored_members(inner, "r1"), 2);
        }

        /// docs/adr/0113, D4, and docs/adr/0116, D1: an instance may be confirmed again, and sent an
        /// envelope, between the write of the sweep that removed its member and the pool's reading of
        /// what that write answered. The envelope is the new incarnation's and stays: the outbox of
        /// the last ended in the write that removed it, and what it owed is told all the same. A
        /// sweep the store is away for ends nothing, and the next one ends it. Red if the pool ends
        /// the outbox by a call of its own after the sweep's: the new incarnation's envelope is then
        /// let go with what the last was owed.
        #[test]
        fn a_sweep_takes_nothing_from_an_instance_confirmed_since_its_write() {
            const FOR_THE_NEXT: &[u8] = b"for the next incarnation";
            let store = Arc::new(HalfDown::default());
            let inner = &store.inner;
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            let pool = open_pool_over(&store, &clock, &probe);
            let first = joined(inner, "phone/a1", "n1", &clock);
            pool.peer_ready("phone/a1");
            let standing = Standing {
                incarnation: first,
                mark: 1,
                behind: None,
            };
            let (_, taken) =
                pool.receive_member("phone/a1", first, standing, from_instance("a1", "r1", 1));
            pool.run("r1");
            assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());
            let owed = || -> Vec<Vec<u8>> {
                let held = inner.outbox("phone/a1").expect("the outbox read");
                let entries = held.map(|outbox| outbox.entries).unwrap_or_default();
                entries.into_iter().map(|entry| entry.envelope).collect()
            };
            assert_eq!(owed().len(), 1, "the reply the instance is owed");
            clock.advance(PHONE.members.lease_ms + 1);

            store.unswept.store(true, Ordering::SeqCst);
            assert!(pool.end_members().is_empty());
            assert_eq!(owed().len(), 1, "nothing ended");
            let errors = pool.take_errors();
            assert!(
                matches!(errors.as_slice(), [PoolError::Store { key: None, .. }]),
                "the store is asked once: {errors:?}"
            );

            store.unswept.store(false, Ordering::SeqCst);
            let since = clock.clone();
            *lock(&store.swept) = Some(Box::new(move |inner| {
                let outbox = epoch_of(joined(inner, "phone/a1", "n2", &since));
                let sent = Append {
                    client: "phone/a1",
                    incarnation: &outbox,
                    sender: None,
                    under: None,
                    envelope: FOR_THE_NEXT,
                    addressed: Addressee::Incarnation,
                    blobs: &[],
                };
                inner.append(&[sent], since.at()).expect("an envelope kept");
            }));
            assert_eq!(pool.end_members(), ["r1"]);
            assert_eq!(
                owed(),
                [FOR_THE_NEXT],
                "what the instance that stands is owed"
            );
            assert!(
                pool.take_errors().iter().any(|error| matches!(
                    error,
                    PoolError::OutboxExpired { client, sender, .. }
                        if client == "phone/a1" && sender.as_deref() == Some("r1")
                )),
                "what the last incarnation was owed is told"
            );
        }

        /// docs/adr/0113, D4, and docs/adr/0116, D1: an instance may be confirmed again, and its
        /// session run for it, between the write of the sweep that removed its member and the pool's
        /// reading of what that write answered: the pool is told the end of an incarnation its
        /// session holds no more. Red if the end names no incarnation (`Pool::forget_member` and
        /// `Endpoint::end_member` unbinding whoever the instance is by then): the session forgets the
        /// instance that stands, whose readiness and next standing no session is then told.
        #[test]
        fn an_end_told_after_the_next_confirmation_ends_nothing_of_it() {
            let store = Arc::new(HalfDown::default());
            let inner = &store.inner;
            let (clock, probe) = (Clock::new(), Arc::new(Probe::default()));
            let pool = Arc::new(open_pool_over(&store, &clock, &probe));
            let first = joined(inner, "phone/a1", "n1", &clock);
            pool.peer_ready("phone/a1");
            pool.receive_member(
                "phone/a1",
                first,
                standing(first),
                from_instance("a1", "r1", 1),
            );
            pool.run("r1");
            clock.advance(PHONE.members.lease_ms + 1);

            let (since, told) = (clock.clone(), Arc::clone(&pool));
            *lock(&store.swept) = Some(Box::new(move |inner| {
                let second = joined(inner, "phone/a1", "n2", &since);
                told.stand("phone/a1", standing(second));
                let (_, taken) = told.receive_member(
                    "phone/a1",
                    second,
                    standing(second),
                    from_instance("a1", "r1", 1),
                );
                told.run("r1");
                assert_eq!(taken.fate(), Fate::Settled, "{:?}", told.take_errors());
            }));
            for key in pool.end_members() {
                pool.run(&key);
            }
            assert_eq!(stored_members(inner, "r1"), 2);
            assert!(binds(inner, "r1", "phone/a1"), "the instance that stands");
            assert_eq!(outboxed_of(inner, "phone/a1").len(), 1, "its own answer");
            assert_eq!(pool.peer_not_ready("phone/a1"), ["r1"], "held still");
        }
    }

    /// docs/adr/0113, D4: a pool keeps the members of the open machines its machine is bound to,
    /// so one given a store without them is refused. Red if `StorePart::needed_by` leaves them out.
    #[test]
    fn a_machine_bound_to_an_open_machine_is_pooled_only_with_its_members() {
        let refused = Pool::new(
            OPEN_ROOMS,
            PoolConfig {
                owner: "p1".to_string(),
                lease_ttl_ms: LEASE_TTL_MS,
                renew_every_ms: 3_000,
            },
            Rooms {
                probe: Arc::new(Probe::default()),
            },
            PoolStores::of(Arc::new(MemoryStore::new())),
            Wire::default(),
            Clock::new(),
            sce_rust_metrics::none(),
        );
        assert!(matches!(
            refused,
            Err(PoolConfigError::Missing { machine, parts })
                if machine == "rooms" && parts == [StorePart::Members]
        ));
    }

    /// The rooms, bound to the instances of [`PHONE`] under a `transport` receipt.
    const TRANSPORT_ROOMS: Machine = Machine {
        open_peers: &[OpenPeer {
            peer: Peer {
                link: PeerLink::HttpsAccept {
                    listen: "0.0.0.0:8443",
                    authenticator: crate::peers::HttpsAuthenticator::Key,
                    max_hold_ms: 30_000,
                    max_body_bytes: 1_048_576,
                    absence_ms: 120_000,
                    mailbox: 1024,
                    max_clients: 100_000,
                    max_response_bytes: 1_048_576,
                    rate: crate::peers::EdgeRates::DEFAULT,
                    trusted_proxies: &[],
                    sign: None,
                    max_skew_ms: 300_000,
                    fresh_ms: None,
                    receipt: crate::peers::Receipt::Transport,
                    retain_ms: 60_000,
                    blobs: None,
                },
                ..PHONE.peer
            },
            ..PHONE
        }],
        ..ROOMS
    };

    /// A pool of [`TRANSPORT_ROOMS`] over `store`, which keeps the members of `phone` too.
    fn transport_pool(
        store: &MemoryStore,
        clock: &Clock,
        probe: &Arc<Probe>,
    ) -> (Pool<Rooms, Wire, Clock>, Wire) {
        open_pool_of(TRANSPORT_ROOMS, store, clock, probe)
    }

    /// docs/adr/0116, D1, for a binding that takes a `transport` receipt, whose instances answer in
    /// a mailbox and not in an outbox: a session told that its instance was confirmed again keeps
    /// open no request the last incarnation made, so what it answers one leaves for nobody; and an
    /// envelope an edge took in under the last incarnation is fenced as it runs, as one judged by
    /// completion records is. Red if `Router::stand` ends only completion records, which such a
    /// binding keeps none of, or if the pool hands the session the envelope without its judgement.
    #[test]
    fn an_instance_under_a_transport_receipt_confirmed_again_is_answered_nothing_of_the_last() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, wire) = transport_pool(&store, &clock, &probe);
        let first = joined(&store, "phone/a1", "n1", &clock);
        let (key, taken) =
            pool.receive_member("phone/a1", first, standing(first), relayed_by_a1(1));
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(taken.fate(), Fate::Settled, "{:?}", pool.take_errors());

        let second = joined(&store, "phone/a1", "n2", &clock);
        let (_, late) = pool.receive_member(
            "phone/a1",
            first,
            standing(first),
            from_instance("a1", "r1", 2),
        );
        assert_eq!(
            pool.stand("phone/a1", standing(second)),
            vec!["r1".to_string()]
        );
        // The edge read the store's answer before the confirmation, and its envelope waits ahead of
        // the word of it: the session takes it in as its last act for that incarnation.
        pool.run("r1");
        assert_eq!(late.fate(), Fate::Settled);
        wire.take();
        deliver(&pool, the_client_answers_r1(1));
        assert!(probed_relay_is_answered(&store), "r1 took the answer in");
        let sent = wire.take();
        assert!(sent.iter().all(|sent| sent.peer != "phone/a1"), "{sent:?}");

        let (_, fenced) = pool.receive_member(
            "phone/a1",
            first,
            standing(first),
            from_instance("a1", "r1", 3),
        );
        pool.run("r1");
        assert_eq!(fenced.fate(), Fate::Fenced { current: second });
        assert_eq!(stored_members(&store, "r1"), 1, "of the late one alone");
    }

    /// docs/adr/0113, D5: an instance whose binding takes a `transport` receipt is admitted by its
    /// edge and taken in by the section 10.5 window, whose guarantee it has; completion records
    /// are a `durable` receipt's. Red if the pool hands such an envelope to the records: the
    /// router refuses it as not durable, nothing is taken in, and the room stays empty though its
    /// envelope is settled.
    #[test]
    fn an_instance_under_a_transport_receipt_is_taken_in_by_the_window() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = transport_pool(&store, &clock, &probe);
        let incarnation = joined(&store, "phone/a1", "n1", &clock);
        let (key, taken) = pool.receive_member(
            "phone/a1",
            incarnation,
            Standing {
                incarnation,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(taken.fate(), Fate::Settled);
        assert_eq!(stored_members(&store, "r1"), 1, "{:?}", pool.take_errors());
    }

    /// docs/adr/0113, D6: an instance under a `transport` receipt is held to `max_instances` as
    /// one judged by its records is: the envelope of one past the bound is shed, lost to its edge,
    /// which answers `503` so that its sender carries it again, and no instance that stands is put
    /// out for it. Red if the pool takes the router's refusal as a host error and settles the
    /// envelope: the edge then answers `200` for what no session took in.
    #[test]
    fn an_instance_under_a_transport_receipt_past_the_bound_is_shed() {
        let (store, clock, probe) = (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
        let (pool, _wire) = transport_pool(&store, &clock, &probe);
        let a1 = joined(&store, "phone/a1", "n1", &clock);
        let (key, first) = pool.receive_member(
            "phone/a1",
            a1,
            Standing {
                incarnation: a1,
                mark: 1,
                behind: None,
            },
            from_instance("a1", "r1", 1),
        );
        pool.run(key.as_deref().expect("placed"));
        assert_eq!(first.fate(), Fate::Settled);
        // The session r1 binds a1, as many instances as the deployment's `max_instances` allows;
        // the edge of another instance admitted it under an incarnation of its own.
        let (_, past) = pool.receive_member(
            "phone/b2",
            a1 + 1,
            Standing {
                incarnation: a1 + 1,
                mark: 1,
                behind: None,
            },
            from_instance("b2", "r1", 1),
        );
        pool.run("r1");
        assert_eq!(past.fate(), Fate::Lost, "shed, and carried again");
        assert!(
            pool.take_errors().iter().any(|error| matches!(
                error,
                PoolError::Endpoint {
                    key,
                    error: RouterError::InstancesFull { .. },
                } if key == "r1"
            )),
            "the shed is told"
        );
        assert_eq!(stored_members(&store, "r1"), 1, "a1 is not put out");
    }

    /// The loom models of who holds the pool's locks, and when (docs/adr/0115, D13; the model
    /// `SessionPool`, docs/formal/SessionPool.tla): a stop racing a post, the wake of a session
    /// that came due, a tell to the sessions that bind an instance, and an entry of a followed
    /// journal handed to the session its key names, under every
    /// interleaving, within three preemptions, of the locks, the flags and the slots' `Arc` of
    /// `sync`, which this build takes from loom. What each asserts
    /// holds under every schedule: once `Pool::stop` returned nothing more is admitted, every
    /// input admitted before it was applied or answered once, and no session is left in memory.
    /// And a request that waits for the journals' reader racing the reader's mark passing it
    /// (docs/adr/0116, D5), over the mark and the requests noted as waiting, which are of `sync`
    /// too: it is taken once, and nothing waits once both sides ran.
    /// And a renewal of a lease, which the pool asks the store for with the lease unlocked, racing
    /// the release of that lease and the grant of the next (docs/adr/0248, D3): what the store
    /// answers is about the lease that was asked for, and moves no other.
    ///
    /// Bounded at three preemptions, as the bounded inbox ring's models are
    /// (`backends/rust/runtime/src/inbox/ring.rs`). Built only as the crate's tests under
    /// `--cfg loom` and run by name, `pool::tests::loom_models` (`scripts/gates/forge-rust.sh`
    /// gives the command). The pool's other tests are not run in that build: loom's locks exist
    /// only inside a model.
    #[cfg(all(loom, test))]
    mod loom_models {
        use super::following::{say, view_of, views};
        use super::*;
        use loom::thread;

        /// Run `body` under every interleaving within the preemption bound.
        fn model(body: impl Fn() + Sync + Send + 'static) {
            let mut builder = loom::model::Builder::new();
            builder.preemption_bound = Some(3);
            builder.check(body);
        }

        /// The client's `n`th envelope, a `remind` of `room` due at once: applied, the room
        /// sends one `reminded`; not a request, so one the pool does not take in is told to
        /// the host.
        fn remind_now(room: &str, n: u32) -> Vec<u8> {
            from_client(
                "remind",
                &alloc::format!(r#"{{"room":"{room}","after_ms":0}}"#),
                n,
                false,
            )
        }

        /// How many reminders of `room` the transport was handed.
        fn reminded(sent: &[Sent], room: &str) -> usize {
            let data = alloc::format!(r#"{{"room":"{room}"}}"#);
            sent.iter()
                .filter(|sent| sent.event == "reminded" && sent.data == data)
                .count()
        }

        /// How many envelopes for `key` the pool told the host it shed or dropped.
        fn told(errors: &[PoolError], key: &str) -> usize {
            errors
                .iter()
                .filter(|error| {
                    matches!(
                        error,
                        PoolError::Shed { key: of, .. } | PoolError::Dropped { key: of, .. }
                            if of == key
                    )
                })
                .count()
        }

        /// No session of `key` is in memory, and no slot the table holds has an input
        /// waiting: the stop left nothing behind it.
        fn assert_nothing_left<F: SessionFactory<Wire, Clock>>(
            pool: &Pool<F, Wire, Clock>,
            key: &str,
        ) {
            assert!(
                !pool.is_live(key),
                "a session was in memory after the stop returned"
            );
            assert!(
                pool.slots().iter().all(|slot| hold(&slot.inbox).is_empty()),
                "an input waits in a pool that stopped"
            );
        }

        /// A post for r1 races a stop. Admitted before the stop, it is applied, by the poster's
        /// run or the stop's drain, and the stop saves the session and drops it; refused, it is
        /// told to the host. Either way once, and a post made after the stop returned is refused.
        /// Fails if a post reads the stop before it holds the table: it is then admitted after
        /// the stop drained and saved, and its session loaded after the stop returned.
        #[test]
        fn a_post_racing_a_stop_is_served_before_it_or_refused_once() {
            model(|| {
                let (store, clock, probe) =
                    (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
                let (pool, wire) = pool("p1", &store, &clock, &probe);
                let pool = loom::sync::Arc::new(pool);
                let poster = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        if let Some(key) = pool.receive("client", remind_now("r1", 1)) {
                            pool.run(&key);
                        }
                    })
                };
                pool.stop(Instant::now() + Duration::from_secs(30));
                assert_eq!(
                    pool.receive("client", remind_now("r2", 2)),
                    None,
                    "a post made after the stop returned was admitted"
                );
                poster.join().expect("the poster");
                assert_nothing_left(&pool, "r1");
                let errors = pool.take_errors();
                assert_eq!(
                    reminded(&wire.take(), "r1") + told(&errors, "r1"),
                    1,
                    "the post was not applied or told once: {errors:?}"
                );
                assert_eq!(told(&errors, "r2"), 1, "{errors:?}");
            });
        }

        /// r1 is out of memory and its reminder came due; a call of `Pool::due` and the run of
        /// what it names race a stop. The wake is admitted before the stop, and the stop's drain
        /// or the waker's run fires the reminder and the stop saves the session; or it is not,
        /// and the store still lists the reminder for the process that serves the key next.
        /// Either way once, and a call of `Pool::due` after the stop returned wakes nothing.
        /// Fails if `Pool::due` reads the stop only before it reads the store: the wake is then
        /// admitted after the stop drained and saved, and its session loaded after it returned.
        #[test]
        fn a_wake_racing_a_stop_fires_before_it_or_stays_due() {
            model(|| {
                let (store, clock, probe) =
                    (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
                let (pool, wire) = pool("p1", &store, &clock, &probe);
                deliver(
                    &pool,
                    from_client("remind", r#"{"room":"r1","after_ms":5000}"#, 1, false),
                );
                clock.advance(1_000);
                assert_eq!(pool.evict_idle(), vec!["r1".to_string()]);
                clock.advance(4_000);
                wire.take();
                let pool = loom::sync::Arc::new(pool);
                let waker = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        for key in pool.due() {
                            pool.run(&key);
                        }
                    })
                };
                pool.stop(Instant::now() + Duration::from_secs(30));
                assert!(
                    pool.due().is_empty(),
                    "a wake made after the stop returned was admitted"
                );
                waker.join().expect("the waker");
                assert_nothing_left(&pool, "r1");
                let fired = reminded(&wire.take(), "r1");
                let listed = store
                    .due_before(LATEST_MOMENT, 8)
                    .expect("the listing")
                    .iter()
                    .any(|due| due.key == "r1");
                assert_eq!(
                    fired + usize::from(listed),
                    1,
                    "the reminder fired {fired} times, and the store lists it: {listed}"
                );
            });
        }

        /// The end of phone/a1's membership under `a1`, as `Pool::end_members` tells it.
        fn a1_ended(a1: u64) -> Input {
            Input::EndMember("phone/a1".to_string(), a1)
        }

        /// r1 binds the instance phone/a1, and a tell of the end of its membership to the
        /// sessions that bind it (`Pool::tell_holders`, the path of `Pool::end_members`) races a
        /// stop. Told before the stop, it is applied, by the teller's run or the stop's drain,
        /// before the stop saves r1, whose checkpoint then binds a1 no more; refused, no key is
        /// answered and the checkpoint binds it still. A tell made after the stop returned is
        /// refused. Fails if a tell reads the stop before it holds the table: it then reaches
        /// r1's inbox after the stop drained it, and the stop saves r1 without it.
        #[test]
        fn a_tell_racing_a_stop_is_applied_before_it_or_refused() {
            model(|| {
                let (store, clock, probe) =
                    (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
                let (pool, _wire) = open_pool(&store, &clock, &probe);
                let a1 = joined(&store, "phone/a1", "n1", &clock);
                pool.peer_ready("phone/a1");
                let (key, _) = pool.receive_member(
                    "phone/a1",
                    a1,
                    Standing {
                        incarnation: a1,
                        mark: 1,
                        behind: None,
                    },
                    from_instance("a1", "r1", 1),
                );
                pool.run(key.as_deref().expect("placed"));
                assert!(binds(&store, "r1", "phone/a1"), "r1 binds the instance");
                let pool = loom::sync::Arc::new(pool);
                let teller = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        let told = pool.tell_holders("phone/a1", || a1_ended(a1));
                        for key in &told {
                            pool.run(key);
                        }
                        told
                    })
                };
                pool.stop(Instant::now() + Duration::from_secs(30));
                assert!(
                    pool.tell_holders("phone/a1", || a1_ended(a1)).is_empty(),
                    "a tell made after the stop returned was admitted"
                );
                let told = teller.join().expect("the teller");
                assert_nothing_left(&pool, "r1");
                let bound = binds(&store, "r1", "phone/a1");
                assert_eq!(
                    bound,
                    told.is_empty(),
                    "the tell answered {told:?}, and the saved session binds the instance: {bound}"
                );
            });
        }

        /// r1 binds the instance phone/a1, whose lease ran out, and `Pool::end_members` races a
        /// stop. An end the store made before the stop is told r1, and applied by the ender's run
        /// or the stop's drain before the stop saves r1; a stop that came first ends nothing, and
        /// one that came between the store's end and the tell is told to no session, so r1 is
        /// saved binding a1. Either way the process that loads r1 next unbinds a1, and the next
        /// instance takes its place. Fails if `Pool::end_members` tells without the stop read
        /// with the table held (the tell then waits in r1's inbox after the stop drained it), or
        /// if a load keeps an ended instance bound (docs/adr/0113, D4 and D6, amended 2026-12-09).
        #[test]
        fn an_end_of_a_membership_racing_a_stop_is_applied_before_it_or_at_the_next_load() {
            model(|| {
                let (store, clock, probe) =
                    (MemoryStore::new(), Clock::new(), Arc::new(Probe::default()));
                let (pool, _wire) = open_pool(&store, &clock, &probe);
                let a1 = joined(&store, "phone/a1", "n1", &clock);
                pool.peer_ready("phone/a1");
                let (key, _) = pool.receive_member(
                    "phone/a1",
                    a1,
                    Standing {
                        incarnation: a1,
                        mark: 1,
                        behind: None,
                    },
                    from_instance("a1", "r1", 1),
                );
                pool.run(key.as_deref().expect("placed"));
                assert!(binds(&store, "r1", "phone/a1"), "r1 binds the instance");
                clock.advance(PHONE.members.lease_ms + 1);
                let pool = loom::sync::Arc::new(pool);
                let ender = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        let told = pool.end_members();
                        for key in &told {
                            pool.run(key);
                        }
                        told
                    })
                };
                pool.stop(Instant::now() + Duration::from_secs(30));
                assert!(
                    pool.end_members().is_empty(),
                    "an end was told after the stop returned"
                );
                let told = ender.join().expect("the ender");
                assert_nothing_left(&pool, "r1");
                assert_eq!(
                    binds(&store, "r1", "phone/a1"),
                    told.is_empty(),
                    "the end was told {told:?}: the saved session binds the instance unless it was"
                );
                // The process that serves r1 next.
                let (next, _wire) = open_pool(&store, &clock, &probe);
                assert_eq!(
                    b2_joins_r1(&next, &store, &clock),
                    Fate::Settled,
                    "{:?}",
                    next.take_errors()
                );
                assert!(
                    !binds(&store, "r1", "phone/a1"),
                    "the next load left the ended instance bound"
                );
            });
        }

        /// An entry of the tellers' journal for r1, read by the views' reader (`Pool::follow`, the
        /// post of `Pool::post_followed`), races a stop. Handed before the stop, it is taken in,
        /// by the follower's run or the stop's drain, and the view the stop saves holds it and its
        /// position; refused, no view is saved and the reader keeps no mark past it, so the
        /// process that follows the journal next hands it again. Either way once, and a call of
        /// `Pool::follow` after the stop returned hands nothing. Fails if a followed entry is
        /// admitted without the stop read with the table held: it is then put in a slot made
        /// after the stop drained and saved its sessions, and waits there after it returned.
        #[test]
        fn a_followed_entry_racing_a_stop_is_taken_before_it_or_handed_again() {
            model(|| {
                let (store, clock) = (MemoryStore::new(), Clock::new());
                say(&store, &clock, &[("r1", "a")]);
                let pool = loom::sync::Arc::new(views("p1", &store, &clock, 64));
                let follower = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        for key in pool.follow() {
                            pool.run(&key);
                        }
                    })
                };
                pool.stop(Instant::now() + Duration::from_secs(30));
                assert!(
                    pool.follow().is_empty(),
                    "an entry was handed after the stop returned"
                );
                follower.join().expect("the follower");
                assert_nothing_left(&pool, "r1");
                let saved = checkpoint::load(&store.of_machine("views"), "r1").expect("read");
                if saved.is_some() {
                    assert_eq!(
                        view_of(&store, "r1"),
                        (
                            vec!["a".to_string()],
                            "journal://tellers/r1/1".to_string(),
                            Some(1)
                        ),
                        "the view the stop saved did not take the entry in once"
                    );
                } else {
                    assert_eq!(
                        store.read_through("views").expect("the mark"),
                        0,
                        "the reader passed an entry no view took in"
                    );
                }
            });
        }

        /// A request for r1 that carries the position 1 of the tellers' journal, which the
        /// deciders follow, races the reader's mark rising past it (`Pool::passed`, with which
        /// `Pool::follow` ends, docs/adr/0116, D5). Admitted after the mark rose, it is taken at
        /// once; admitted before, it waits in r1's inbox, noted for the reader, and is taken by its
        /// poster's run, which reads the mark with the inbox held, or by the run of the key the
        /// rise answers. Either way it is decided once, and nothing waits in the inbox once both
        /// sides ran. Fails if the rise reads the noted requests before it raises the mark: a
        /// request noted between the two is answered by neither side, its poster's run having
        /// read the mark below its position, and it waits for ever. Fails too if an admitted
        /// request that waits is not noted for the reader.
        #[test]
        fn a_request_racing_the_readers_mark_is_taken_once() {
            model(|| {
                let (store, clock) = (MemoryStore::new(), Clock::new());
                reading::say(&store, &clock, 1, &[("r1", "a")]);
                let (pool, _wire) =
                    reading::deciders(reading::deciders_machine(Some("after"), 64), &store, &clock);
                let pool = loom::sync::Arc::new(pool);
                let poster = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || {
                        let (key, receipt) = pool.receive_with_receipt(
                            "client",
                            reading::ask(r#"{"room":"r1","after":1}"#, 1),
                        );
                        if let Some(key) = key {
                            pool.run(&key);
                        }
                        receipt
                    })
                };
                for key in pool.passed(1) {
                    pool.run(&key);
                }
                let receipt = poster.join().expect("the poster");
                assert_eq!(
                    receipt.fate(),
                    Fate::Settled,
                    "the request that waited for the reader was not taken"
                );
                assert!(
                    pool.slots().iter().all(|slot| hold(&slot.inbox).is_empty()),
                    "an input waits after both sides ran"
                );
                assert_eq!(
                    reading::decisions(&store, "r1").len(),
                    1,
                    "the request was not decided once"
                );
                assert!(pool.take_errors().is_empty());
            });
        }

        /// A store in memory that a renewal and a release each reach as a step of its own, so that
        /// what another thread does between a lease read and the store asked is explored. The other
        /// calls are none: the committer asks for a write with a lock held that is not loom's.
        struct Stepped {
            inner: MemoryStore,
            step: loom::sync::Mutex<()>,
        }

        impl Stepped {
            fn new() -> Arc<Self> {
                Arc::new(Self {
                    inner: MemoryStore::new(),
                    step: loom::sync::Mutex::new(()),
                })
            }

            fn step(&self) {
                drop(self.step.lock());
            }
        }

        impl SessionStore for Stepped {
            fn get(&self, key: &str) -> Result<Option<Stored>, Failure> {
                SessionStore::get(&self.inner, key)
            }

            fn write(&self, key: &str, write: &Write<'_>) -> Result<Written, WriteError> {
                self.inner.write(key, write)
            }

            fn due_before(&self, ms: u64, limit: usize) -> Result<Vec<Due>, Failure> {
                self.inner.due_before(ms, limit)
            }

            fn indexed_after(
                &self,
                after: Option<&str>,
                limit: usize,
            ) -> Result<Vec<String>, Failure> {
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
                self.step();
                self.inner.renew(key, fence, ttl_ms, now_ms)
            }

            fn renew_many(
                &self,
                held: &[HeldLease<'_>],
                ttl_ms: u64,
                now_ms: u64,
            ) -> Result<Vec<Result<Lease, LeaseError>>, Failure> {
                self.step();
                self.inner.renew_many(held, ttl_ms, now_ms)
            }

            fn release(&self, key: &str, fence: u64) -> Result<(), LeaseError> {
                self.step();
                self.inner.release(key, fence)
            }
        }

        /// How long after it was granted a lease comes due for renewal, as `pool_over` gives it.
        const RENEW_EVERY_MS: u64 = 3_000;

        /// The pool of the process p1 over `store`, holding r1, whose lease has just come due for
        /// renewal.
        fn r1_due(store: &Arc<Stepped>, clock: &Clock) -> Pool<Rooms, Wire, Clock> {
            let (pool, _wire) =
                pool_over("p1", Arc::clone(store), clock, &Arc::new(Probe::default()));
            deliver(&pool, join("r1", 1));
            clock.advance(RENEW_EVERY_MS);
            pool
        }

        /// The renewal of r1's lease races the eviction of r1, which gives the lease up. Renewed
        /// before the store took it back or refused after, it is no loss of the key: none is told,
        /// and another process takes the key at once. Fails if a refused renewal is told as a loss
        /// whatever the session holds by then.
        #[test]
        fn a_renewal_racing_an_eviction_loses_no_key() {
            model(|| {
                let (store, clock) = (Stepped::new(), Clock::new());
                let pool = loom::sync::Arc::new(r1_due(&store, &clock));
                let renewer = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || pool.renew_leases())
                };
                assert_eq!(pool.evict_idle(), ["r1"]);
                let lost = renewer.join().expect("the renewer");
                assert!(lost.is_empty(), "{lost:?} was told as lost");
                let errors = pool.take_errors();
                assert!(errors.is_empty(), "{errors:?}");
                store
                    .inner
                    .acquire("r1", "p2", LEASE_TTL_MS, clock.at())
                    .expect("a lease given up is another's to take at once");
            });
        }

        /// The renewal of r1's lease races a run in which r1's machine finishes, which gives the
        /// lease up, and is started again for the join behind the end, under a new lease and in the
        /// same slot. Whichever lease the renewal was asked for, and whatever the store said of it,
        /// the session holds the new one from the moment it was granted, and renews it when it
        /// comes due from then. Fails if an answer is given to whatever lease the session holds by
        /// then: the refusal of the first loses the second, and its renewal counts the second from
        /// a moment before its grant.
        #[test]
        fn a_renewal_racing_the_next_grant_leaves_it_as_it_was_granted() {
            model(|| {
                let (store, clock) = (Stepped::new(), Clock::new());
                let pool = loom::sync::Arc::new(r1_due(&store, &clock));
                for input in [
                    from_client("close", r#"{"room":"r1"}"#, 2, false),
                    join("r1", 3),
                ] {
                    assert_eq!(pool.receive("client", input), Some("r1".to_string()));
                }
                let renewer = {
                    let pool = loom::sync::Arc::clone(&pool);
                    thread::spawn(move || pool.renew_leases())
                };
                // The clock moves once the renewer may have read it.
                assert!(pool.is_live("r1"));
                clock.advance(100);
                pool.run("r1");
                let lost = renewer.join().expect("the renewer");
                assert!(lost.is_empty(), "{lost:?} was told as lost");

                let slots = pool.slots();
                let [r1] = slots.as_slice() else {
                    panic!("{} sessions, where r1 alone is held", slots.len());
                };
                assert_eq!(
                    hold(&r1.lease).next_renewal_ms(RENEW_EVERY_MS),
                    Some(T0 + RENEW_EVERY_MS + 100 + RENEW_EVERY_MS),
                    "the new lease does not count from its grant"
                );
                clock.advance(RENEW_EVERY_MS);
                assert!(pool.renew_leases().is_empty(), "the new lease was lost");
                let errors = pool.take_errors();
                assert!(errors.is_empty(), "{errors:?}");
            });
        }
    }
}
