// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generated machine served as the session of a keyed pool (docs/adr/0112).
//!
//! [`Pool`](crate::pool::Pool) runs each session through a
//! [`SessionMachine`] a [`SessionFactory`] builds. For a machine the
//! generator wrote, nothing of that depends on the document: [`Served`] is the
//! factory and [`ServedMachine`] the machine, over any policy whose machine
//! can be saved ([`PersistentPolicy`]). A deployment gives them what it varies
//! through a [`SessionHost`]: the policy of each session (the values its
//! deployment supplies, docs/adr/0109, D12) and the host operations it
//! registers.
//!
//! What it does, in this order, is what lets a session's checkpoint
//! (SCE_MESH.md section 10.11) and its machine's restore (docs/adr/0109, D11)
//! meet:
//!
//! 1. The engine measures time on a clock the adapter owns
//!    ([`SceClock::Manual`]), read as milliseconds since the Unix epoch and
//!    moved to the pool's wall clock at every run, so a delayed send the
//!    machine arms is saved as the wall-clock moment it comes due and a
//!    restore arms it against the same clock.
//! 2. A start builds the engine, sets the clock, registers the session's
//!    endpoint (`endpoint::register`) and then the host's operations, and
//!    only then initializes, so that what the initial configuration sends or
//!    starts reaches both. The host is handed the tenure the pool holds the
//!    session in with each of the two (docs/adr/0150, the amendment of
//!    2026-12-27), so that what it keeps for the session's operations is kept
//!    under the session's lease and deleted with the checkpoint that holds
//!    their end.
//! 3. A restore carries the saved state into this version of the document
//!    (`PersistentPolicy::restore_rows_boxed`, which applies the migration the
//!    document declares), and registers the endpoint and the host's operations
//!    before the machine takes any event: an invocation the saved state held
//!    running starts again at the top of the first macrostep it drives. A state
//!    no step carries is refused with its reason, and the pool answers each
//!    request for the key as one it could not serve.
//! 4. A run hands the endpoint's calls to the engine (`endpoint::apply_to`),
//!    moves its clock to the wall clock and ticks it until nothing more is due
//!    at that instant. The engine takes in too what was posted to its inbox
//!    since the last run, the answer of a call of a seam that waits among it
//!    (docs/adr/0243, D1), and the pool saves such a run as it saves one that was
//!    handed calls. A host that registers something that posts installs a waker
//!    on the inbox (`EngineInbox::wake_with`) and runs the key it wakes for.
//! 5. A save is the generated `save_at` at the engine's own instant, which its last run moved
//!    to the wall clock, so a delayed send is saved as the moment it comes due. For a machine
//!    whose tables the store keeps by their rows (docs/adr/0249) it is `save_rows_at`, which
//!    gives what moved of each table beside the state, and the pool settles them once the write
//!    that carried it is answered as made.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::marker::PhantomData;
use core::mem::MaybeUninit;

use sce_rust_runtime::saved_state::{
    BlobPlaces, MovedRoom, PersistentPolicy, ReadRefused, Reader, SavedState, SavedTable,
    StateRefusal, TablePlaces,
};
use sce_rust_runtime::{Engine, SceClock};
use sce_rust_session_store::Tenure;

use crate::endpoint::{self, EngineCall, Environment, SharedEndpoint, Transport};
use crate::pool::{SessionEndpoint, SessionFactory, SessionMachine};

/// The most ticks one run takes at one instant. A tick takes every event that
/// is due when it begins; a send armed with no delay by that tick is due at
/// the same instant, and is taken by the next. A document that keeps arming
/// one is left to its next run, which the pool makes at the earliest due the
/// session's checkpoint names, rather than run without end.
pub const TICKS_PER_RUN: usize = 64;

/// What a deployment gives the machine of each session.
///
/// Both calls are made for a start and for a restore alike, so a session is
/// built around the same values and serves the same operations whether it was
/// started in this process or restored from the store. Each names the session
/// by the tenure its pool holds it in ([`Tenure::key`]), which is one for the
/// two calls of a session and another when the session is loaded again: a host
/// whose operations keep requests hands it to what serves them (the reference
/// host's `serve_under`, the runner of its seams' calls, the world an exchange
/// is made in).
pub trait SessionHost<P: PersistentPolicy>: Send + Sync {
    /// Build in `slot` the policy the machine of `tenure`'s session is built around: the
    /// generated `<Machine>Policy::new_in_place(slot)`, or one given the values
    /// its deployment supplies. The slot is the policy field of the box the
    /// session's engine is built in, so no copy of the machine is made on a
    /// stack (docs/adr/0175, D6). Refused, with the reason, when it cannot be
    /// built; the pool serves no session for the key then.
    fn build_policy<'s>(
        &self,
        tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<P>,
    ) -> Result<&'s mut P, String>;

    /// Register on `engine`, the machine of `tenure`'s session, the host operations the
    /// deployment serves it (`Engine::register_invoker`, an event processor):
    /// called after its Mesh endpoint is registered and before it takes its
    /// first event.
    fn register(&self, tenure: &Arc<Tenure>, engine: &mut Engine<P>);
}

/// The [`SessionFactory`] of a generated machine whose policy is `P`, built
/// for each session as `host` says.
pub struct Served<P, H> {
    host: H,
    machine: PhantomData<fn() -> P>,
}

impl<P, H> Served<P, H> {
    /// The factory of sessions of `P`'s machine, each given what `host` gives.
    pub fn new(host: H) -> Self {
        Self {
            host,
            machine: PhantomData,
        }
    }

    /// What the factory gives each session.
    pub fn host(&self) -> &H {
        &self.host
    }
}

/// One session's generated machine, kept in the box it was built in.
pub struct ServedMachine<P: PersistentPolicy> {
    engine: Box<Engine<P>>,
}

impl<P: PersistentPolicy> ServedMachine<P> {
    /// The engine, for a host that reads what the machine holds.
    pub fn engine(&self) -> &Engine<P> {
        &self.engine
    }
}

impl<P, H, T, E> SessionFactory<T, E> for Served<P, H>
where
    P: PersistentPolicy,
    Engine<P>: Send,
    H: SessionHost<P>,
    T: Transport + 'static,
    E: Environment + 'static,
{
    type Machine = ServedMachine<P>;

    fn blobs(&self) -> &'static BlobPlaces {
        P::BLOBS
    }

    fn start(
        &self,
        tenure: &Arc<Tenure>,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<ServedMachine<P>, String> {
        ServedMachine::start(
            tenure.key(),
            |slot| self.host.build_policy(tenure, slot),
            endpoint,
            |engine| self.host.register(tenure, engine),
            wall_now_ms,
        )
    }

    fn restore(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<ServedMachine<P>, String> {
        self.restore_rows(tenure, state, &TablePlaces::new(), endpoint, wall_now_ms)
    }

    /// The module's step 3, whose machine settles its tables at `places` when it keeps them by
    /// their rows and the state is of its own version (docs/adr/0249, D4 and D5).
    fn restore_rows(
        &self,
        tenure: &Arc<Tenure>,
        state: &SavedState,
        places: &TablePlaces,
        endpoint: &SessionEndpoint<T, E>,
        wall_now_ms: u64,
    ) -> Result<ServedMachine<P>, String> {
        let mut engine = P::restore_rows_boxed(
            |slot| {
                self.host
                    .build_policy(tenure, slot)
                    .map_err(StateRefusal::new)
            },
            state,
            places,
            SceClock::Manual(wall_now_ms.saturating_mul(1_000)),
            wall_now_ms,
        )
        .map_err(|refusal| refusal.reason().to_string())?;
        endpoint::register(&mut engine, endpoint);
        self.host.register(tenure, &mut engine);
        Ok(ServedMachine { engine })
    }
}

impl<P: PersistentPolicy> ServedMachine<P> {
    /// The machine `name` started (the module's steps 1 and 2): built in a box around the
    /// policy `build` writes, its clock at the wall clock's `wall_now_ms`, served by `endpoint`
    /// and then by the operations `register` registers, initialized and settled. Each session a
    /// [`Served`] factory starts is one, and so is the machine a page's node hosts
    /// (`crate::page`, docs/adr/0117, D11), over the endpoint of its own link. Refused, with the
    /// reason, when the policy is not built or the machine does not start.
    pub fn start<T, E>(
        name: &str,
        build: impl FnOnce(&mut MaybeUninit<P>) -> Result<&mut P, String>,
        endpoint: &SharedEndpoint<T, E>,
        register: impl FnOnce(&mut Engine<P>),
        wall_now_ms: u64,
    ) -> Result<Self, String>
    where
        T: Transport + 'static,
        E: Environment + 'static,
    {
        let mut engine = Engine::new_boxed_with(build)?;
        // The engine's clock counts microseconds; it starts at the wall's.
        engine.set_clock(SceClock::Manual(wall_now_ms.saturating_mul(1_000)));
        endpoint::register(&mut engine, endpoint);
        register(&mut engine);
        engine
            .initialize()
            .map_err(|failure| format!("the machine of {name} did not start: {failure:?}"))?;
        let mut machine = ServedMachine { engine };
        machine.settle();
        Ok(machine)
    }

    /// Hand the engine `calls`, the endpoint's (`endpoint::apply_to`), move its clock to the
    /// wall clock's `wall_now_ms` and tick it until nothing more is due at that instant (the
    /// module's step 4): whether the engine was told anything, something came due, or a session
    /// of its tree took in an input posted to its inbox.
    pub fn drive(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool {
        let told = !calls.is_empty();
        let taken = self.engine.inputs_taken();
        endpoint::apply_to(&mut self.engine, calls);
        let now = self.engine.now_us();
        let elapsed = wall_now_ms.saturating_mul(1_000).saturating_sub(now);
        let came_due = self
            .engine
            .time_until_next_scheduled_us()
            .is_some_and(|after| after <= elapsed);
        // The clock moves to the wall clock and the engine ticks once at it;
        // a wall clock read behind the engine's leaves the engine where it is.
        if elapsed > 0 {
            self.engine.advance_time_us(elapsed);
        } else {
            self.engine.tick();
        }
        self.settle();
        told || came_due || self.engine.inputs_taken() != taken
    }

    /// Raise the external event `name` with `data`, its JSON text, as a host raises one it
    /// names (`Engine::raise_external_by_name`), and drive the machine at `wall_now_ms`: an
    /// event the document takes from no one is not taken.
    pub fn raise(&mut self, name: &str, data: &str, wall_now_ms: u64) {
        self.engine.raise_external_by_name(name, data);
        self.drive(Vec::new(), wall_now_ms);
    }

    /// Tick while something is due at the engine's instant, at most
    /// [`TICKS_PER_RUN`] times.
    fn settle(&mut self) {
        for _ in 0..TICKS_PER_RUN {
            if self.engine.time_until_next_scheduled_ms() != Some(0) {
                return;
            }
            self.engine.tick();
        }
    }
}

impl<P: PersistentPolicy> SessionMachine for ServedMachine<P>
where
    Engine<P>: Send,
{
    fn run(&mut self, calls: Vec<EngineCall>, wall_now_ms: u64) -> bool {
        self.drive(calls, wall_now_ms)
    }

    /// The generated `save_at` at the engine's own instant, not at `wall_now_ms`: the engine's
    /// clock is the wall clock as of its last run (the module's step 1), so each delayed send is
    /// saved as the wall-clock moment it comes due. Saved at a later wall clock, every send
    /// would be written as due that much later, and moved again at each stop.
    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        P::save_at(&self.engine, self.engine.now_ms())
            .map_err(|refusal| refusal.reason().to_string())
    }

    /// The generated `save_rows_at` at the instant [`Self::save`] saves at.
    fn save_rows(
        &self,
        _wall_now_ms: u64,
        room: MovedRoom,
    ) -> Result<(SavedState, Vec<SavedTable>), String> {
        P::save_rows_at(&self.engine, self.engine.now_ms(), room)
            .map_err(|refusal| refusal.reason().to_string())
    }

    fn settle_tables(&mut self) {
        P::settle_tables(&mut self.engine);
    }

    fn finished(&self) -> bool {
        self.engine.is_in_final_state()
    }

    /// The facts the engine's macrosteps said since the last take (docs/adr/0114, D1), which the
    /// pool appends with the state that said them, each with whom it was said for as the pool
    /// records a person (docs/adr/0116, D7).
    fn take_journal(&mut self) -> Vec<sce_rust_runtime::journal::JournalEntry> {
        self.engine
            .take_journal()
            .into_iter()
            .map(sce_rust_runtime::journal::JournalEntry::into_record)
            .collect()
    }

    /// The changes the pulls of the engine's calls took in since the last take (docs/adr/0243,
    /// D2), which the pool appends with the state that took them in.
    fn take_observed(&mut self) -> Vec<sce_rust_runtime::ObservedChange> {
        self.engine.take_observed()
    }

    /// The cursors the engine holds, which the pool writes in the same checkpoint.
    fn cursors(&self) -> alloc::collections::BTreeMap<String, Vec<u8>> {
        self.engine.cursors().clone()
    }

    /// The cursors the checkpoint the engine was restored from keeps.
    fn restore_cursors(&mut self, cursors: alloc::collections::BTreeMap<String, Vec<u8>>) {
        self.engine.restore_cursors(cursors);
    }

    /// Whether the engine's configuration takes an entry of `journal` (docs/adr/0243, D5).
    fn takes(&self, journal: &str) -> bool {
        self.engine.takes(journal)
    }

    /// Whether a call of a seam that waits, of any session of the engine's tree, is running
    /// (docs/adr/0243, D1).
    fn runs_seam_calls(&self) -> bool {
        self.engine.runs_seam_calls()
    }

    /// The journals for whose entries the document's calls are made (docs/adr/0243, D6).
    fn carries(&self) -> &'static [&'static str] {
        P::CARRIES
    }

    /// What names the engine's calls made for entries, with the entries the checkpoint keeps.
    fn follow(&mut self, follower: sce_rust_runtime::Follower) {
        self.engine.follow(follower);
    }

    /// The entry the engine's next run takes.
    fn took_entry(&mut self, journal: &str, position: u64) {
        self.engine.took_entry(journal, position);
    }

    /// The greatest position of the entries the checkpoint keeps (docs/adr/0116, "Amendment of
    /// 2026-12-25").
    fn restore_position(&mut self, position: u64) {
        self.engine.restore_position(position);
    }

    /// The generated `hold_reader` of the viewer who asks (docs/adr/0194, D7).
    fn hold_reader(
        &mut self,
        event: &str,
        reader: &Reader<'_>,
        wall_now_ms: u64,
    ) -> Result<(), ReadRefused> {
        P::hold_reader(&mut self.engine, event, reader, wall_now_ms)
    }

    /// The generated `let_readers_go` (docs/adr/0194, D7).
    fn let_readers_go(&mut self, wall_now_ms: u64) -> Option<u64> {
        P::let_readers_go(&mut self.engine, wall_now_ms)
    }

    /// The page the generated `answer_read` reads out of the engine as it stands (docs/adr/0194,
    /// D7).
    fn answer_read(
        &self,
        event: &str,
        reader: &Reader<'_>,
        data: &str,
    ) -> Option<Result<String, ReadRefused>> {
        P::answer_read(&self.engine, event, reader, data)
    }
}
