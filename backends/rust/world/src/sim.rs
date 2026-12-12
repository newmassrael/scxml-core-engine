// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The Rust lane's simulation host (docs/adr/0178, D2 and D3; every rule it
//! keeps is a section of docs/SCE_SIM_HOST.md, named where it is kept).
//!
//! A [`Host`] runs a deployment of generated machines and of posters to their
//! doors in one thread, on a clock it owns, and chooses each step from a seed
//! or replays the steps a script names. Every run writes its schedule
//! (`sce-sim-schedule.v1`), byte for byte the schedule the C11 host
//! (`backends/c/sim`) writes of the same run; the hosts' conformance kit
//! (`tests/forge/conformance/sim_host`) holds both to it.
//!
//! * **A machine** is a generated engine the host starts on its own clock
//!   ([`SceClock::Manual`]), with its inbox ([`BoundedInbox`]) attached and an
//!   external-event budget of one, so that one step of it is one drive: a
//!   `tick` for a machine that schedules, a `step` for one that does not
//!   (section 2.1). The inbox port (`sce_rust_runtime::inbox_port`) tells the
//!   host what entered the machine's external queue during the step.
//! * **A poster** posts its inputs, in order, each through its session's
//!   handle, and each post is two steps: its `Begin` and its `Post`, at the
//!   two linearization points of `InboxService.tla` (section 2.2).
//! * **A world call** a machine's seam makes of its simulated world within the
//!   machine's step is answered by the world with one of the answers its
//!   postcondition admits, chosen by the host ([`WorldChoices`], section 2.4).
//! * **An invocation actor** ends the invocations of one type the host serves
//!   for one machine, each with one of the completions it was given (section
//!   2.5).
//! * **Time** moves only when no actor has a step to take, to the instant the
//!   earliest delayed send is due (section 2.3). The host sets every
//!   machine's clock itself before the machine starts, and moves it with its
//!   own, so no machine of it reads the wall clock: the C11 host's
//!   `wall_clock` end is one this host never meets.
//!
//! This host stands beside a [`World`](crate::World) and does not replace it: a
//! world's network keeps drawing its delays and losses as it did, which are
//! choices of the rows `link` and `mesh` of docs/adr/0178, D2, whose hosts
//! come in later order steps of that record.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::io::Write;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::inbox_port::Entered;
use sce_rust_runtime::{
    BoundedInbox, Engine, Hal, HostInvokeEvent, InboxInput, InboxInputOf, InboxRefusal, SceClock,
    StatePolicy,
};

mod generator;
mod schedule;

pub use generator::{Pct, SplitMix64};
use schedule::Told;
pub use schedule::{
    read_script, DoorAction, Entry, InvocationEnding, Kind, Outcome, Reason, Via, FORMAT,
    SCHEDULE_VERSION,
};

/// The status of the schedule's wire schema (SCE_WIRE_CONTRACTS.md), which
/// `schemas/sce-sim-schedule.v1.schema.json` declares as its
/// `x-sce-schema-status`.
pub const SCHEDULE_SCHEMA_STATUS: &str = "pre-release";

/// The bound on a machine's steps in a row when a run names none (section 5).
pub const DEFAULT_MACHINE_STEPS: u64 = 10_000;

/// How many things one machine step may tell before the host runs out of room
/// for them, unless a host is made with another room
/// ([`Host::with_told_room`]): the C11 host's default.
pub const TOLD_ROOM: usize = 64;

/// How the host chooses its steps (section 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Strategy {
    /// Each step's actor and alternative drawn from the seed, each runnable
    /// actor as likely as another (section 4.1).
    Uniform {
        /// The generator's seed.
        seed: u64,
    },
    /// The priorities and change points of `pct(depth, steps)` drawn from the
    /// seed, and the runnable actor of the highest priority taken (section
    /// 4.2).
    Pct {
        /// The generator's seed.
        seed: u64,
        /// The depth, `d`: the change points are `d - 1`.
        depth: u32,
        /// The steps the change points are drawn in, `k`.
        steps: u64,
    },
    /// The entries of a schedule, replayed in order (section 6).
    Script(Vec<Entry>),
}

impl Strategy {
    /// The seed the generator starts from; a script draws nothing.
    fn seed(&self) -> u64 {
        match self {
            Strategy::Uniform { seed } | Strategy::Pct { seed, .. } => *seed,
            Strategy::Script(_) => 0,
        }
    }
}

/// The bounds a run ends at (section 5); a bound of 0 is no bound.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bounds {
    /// The actor steps of the run.
    pub steps: u64,
    /// The entries of its schedule.
    pub entries: u64,
    /// The instant its clock may move to.
    pub time_ms: u64,
    /// A machine's steps in a row; [`DEFAULT_MACHINE_STEPS`] when 0.
    pub machine_steps: u64,
}

/// `limit` as a bound, which is none when it is 0 (section 5).
fn named(limit: u64) -> Option<u64> {
    (limit != 0).then_some(limit)
}

/// One run of a host's deployment.
#[derive(Debug, Clone)]
pub struct Run<'a> {
    /// The name the schedule gives the deployment.
    pub deployment: &'a str,
    /// How the steps are chosen.
    pub strategy: Strategy,
    /// Where the run ends.
    pub bounds: Bounds,
}

/// A bound a run ended at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bound {
    /// [`Bounds::steps`].
    Steps,
    /// [`Bounds::entries`].
    Entries,
    /// [`Bounds::time_ms`].
    TimeMs,
    /// A machine step told more than the host has room for; the step was
    /// taken and counted and is not written.
    Told,
}

impl Bound {
    /// The bound's name in the schedule.
    pub const fn name(self) -> &'static str {
        match self {
            Bound::Steps => "steps",
            Bound::Entries => "entries",
            Bound::TimeMs => "time_ms",
            Bound::Told => "told",
        }
    }
}

/// Why a script's entry was refused (section 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    /// The deployment has no actor of that number and kind.
    NoSuchActor,
    /// The actor has no step to take now.
    ActorNotRunnable,
    /// The actor's next step is not the one named.
    ActionNotOffered,
    /// The step is offered, and not with the outcome named.
    OutcomeNotOffered,
    /// The clock does not move now, or not to the instant named.
    TimeNotOffered,
}

impl Why {
    /// The reason's name in the schedule.
    pub const fn name(self) -> &'static str {
        match self {
            Why::NoSuchActor => "no_such_actor",
            Why::ActorNotRunnable => "actor_not_runnable",
            Why::ActionNotOffered => "action_not_offered",
            Why::OutcomeNotOffered => "outcome_not_offered",
            Why::TimeNotOffered => "time_not_offered",
        }
    }
}

/// How a run ended (section 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum End {
    /// No actor had a step to take and nothing was due.
    Quiescent,
    /// The run reached a bound.
    Bound {
        /// The bound.
        bound: Bound,
        /// Its value.
        limit: u64,
    },
    /// A machine took as many steps in a row as the bound on them.
    Loop {
        /// The machine, by its actor number.
        actor: usize,
        /// Its steps in a row.
        steps: u64,
    },
    /// An entry of the script was refused.
    Refused {
        /// The entry, by its place in the script.
        entry: usize,
        /// Why.
        why: Why,
    },
    /// The script's entries were all replayed.
    ScriptEnd,
}

/// What a run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ran {
    /// How it ended.
    pub end: End,
    /// The actor steps it took.
    pub steps: u64,
    /// The entries of its schedule.
    pub entries: u64,
    /// The instant its clock stood at at its end.
    pub now_ms: u64,
    /// Whether the whole schedule was written: false once a write failed, and
    /// the run wrote nothing more from there.
    pub written: bool,
}

/// Why a host did not run, or did not take an actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotRun(pub &'static str);

impl fmt::Display for NotRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for NotRun {}

/// One input a poster posts: its number in the deployment, the machine it is
/// posted to by that machine's actor number, and the input itself, which is
/// an event of that machine's inbox (`InboxInputOf` its policy).
pub struct Input {
    input: u64,
    session: usize,
    value: Box<dyn Any>,
}

impl Input {
    /// The input numbered `input`, `value`, posted to the machine `session`.
    pub fn new<I: Any>(input: u64, session: usize, value: I) -> Input {
        Input {
            input,
            session,
            value: Box::new(value),
        }
    }
}

/// What the host does with a machine, whatever its policy.
trait Hosted {
    /// One drive at the budget of one external event (section 2.1), and what
    /// entered its external queue during it.
    fn drive(&mut self) -> Vec<Entered>;
    /// Whether either of its queues holds an event.
    fn queued(&self) -> bool;
    /// How long until its earliest delayed send is due, if one is scheduled.
    fn until_due_ms(&self) -> Option<u64>;
    /// Whether its run has ended.
    fn ended(&self) -> bool;
    /// Its clock moves to the host's `now_ms`.
    fn follow(&mut self, now_ms: u64);
    /// The door a poster posts `value` through to this machine; `None` when
    /// `value` is no event of its inbox.
    fn door(&self, value: Box<dyn Any>) -> Option<Box<dyn Door>>;
    /// End the invocation `running` of the type `processor_type` as
    /// `completion` says (section 2.5), and what entered its external queue as
    /// it did.
    ///
    /// # Panics
    ///
    /// When the machine refuses the ending, which it does only of an
    /// invocation it does not run: the host ends only the invocations its
    /// invoker was told the start of and not the cancel, of a machine whose
    /// run has not ended.
    fn end_invocation(
        &mut self,
        processor_type: &str,
        running: &Running,
        completion: &Completion,
    ) -> Vec<Entered>;
}

/// A machine whose policy is `P`, and its inbox.
struct HostedEngine<P: StatePolicy + 'static, W: 'static, const N: usize> {
    engine: Engine<P>,
    inbox: &'static BoundedInbox<P, N, W>,
    /// What the inbox port told since the drive began.
    entered: Arc<Mutex<Vec<Entered>>>,
}

impl<P, W, const N: usize> Hosted for HostedEngine<P, W, N>
where
    P: StatePolicy + 'static,
    W: Hal + 'static,
    InboxInputOf<P>: Send,
{
    fn drive(&mut self) -> Vec<Entered> {
        self.entered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        if P::NEEDS_EVENT_SCHEDULER {
            self.engine.tick();
        } else {
            self.engine.step();
        }
        std::mem::take(&mut *self.entered.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn queued(&self) -> bool {
        self.engine.has_queued_events()
    }

    fn until_due_ms(&self) -> Option<u64> {
        self.engine.time_until_next_scheduled_ms()
    }

    fn ended(&self) -> bool {
        !self.engine.is_running() || self.engine.is_in_final_state()
    }

    fn follow(&mut self, now_ms: u64) {
        // The engine's clock counts microseconds; the host's, milliseconds.
        self.engine
            .follow_clock(SceClock::Manual(now_ms.saturating_mul(1_000)));
    }

    fn door(&self, value: Box<dyn Any>) -> Option<Box<dyn Door>> {
        let input = *value.downcast::<InboxInputOf<P>>().ok()?;
        // A post through a handle to an inbox that never closes is refused
        // only for room (docs/adr/0147, D1): an event is such a post, and a
        // host-run invocation's ending, which the inbox may refuse for the
        // session it names, is not.
        if matches!(input, InboxInput::HostInvokeEnding { .. }) {
            return None;
        }
        Some(Box::new(InboxDoor {
            inbox: self.inbox,
            input,
        }))
    }

    fn end_invocation(
        &mut self,
        processor_type: &str,
        running: &Running,
        completion: &Completion,
    ) -> Vec<Entered> {
        self.entered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        let ended = if completion.done {
            self.engine.complete_host_invoke_in(
                &running.session_id,
                processor_type,
                &running.invoke,
                running.token,
                &completion.data,
            )
        } else {
            self.engine.fail_host_invoke_in(
                &running.session_id,
                processor_type,
                &running.invoke,
                running.token,
                &completion.data,
            )
        };
        if let Err(refusal) = ended {
            panic!(
                "the machine refused the ending of an invocation the host recorded as running: {}",
                refusal.reason()
            );
        }
        std::mem::take(&mut *self.entered.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// A poster's way into one machine's inbox, for one input.
trait Door {
    /// Post the input, and what the door decided.
    fn post(&self) -> Outcome;
    /// Count a refusal as full the door did not give (docs/adr/0178, D5).
    fn count_refusal(&self);
}

/// The door of the inbox `inbox`, for the input `input`.
struct InboxDoor<P: StatePolicy + 'static, W: 'static, const N: usize> {
    inbox: &'static BoundedInbox<P, N, W>,
    input: InboxInputOf<P>,
}

impl<P: StatePolicy + 'static, W: Hal + 'static, const N: usize> Door for InboxDoor<P, W, N> {
    fn post(&self) -> Outcome {
        match self.inbox.post(self.input.clone()) {
            Ok(()) => Outcome::Taken,
            Err(InboxRefusal::Full(_)) => Outcome::Refused(Reason::Full),
            Err(InboxRefusal::EngineGone(_)) => Outcome::Refused(Reason::Ended),
            Err(InboxRefusal::UnknownSession(_)) => Outcome::Refused(Reason::Unknown),
        }
    }

    fn count_refusal(&self) {
        self.inbox.count_refusal();
    }
}

/// A machine of the deployment.
struct Machine {
    hosted: Box<dyn Hosted>,
    /// What its inbox holds at most.
    capacity: usize,
    /// The inputs its inbox took and its external queue has not, in the order
    /// it took them.
    held: VecDeque<u64>,
    /// Its steps in a row (section 5).
    streak: u64,
    /// Its run has ended, and it takes no more steps.
    ended: bool,
    /// The types the host serves it (section 2.5), each with the invocations
    /// of it the machine runs.
    serving: Vec<(String, Runs)>,
}

impl Machine {
    /// How long until its earliest delayed send is due; none for a machine
    /// whose run has ended, which takes no more steps.
    fn until_due_ms(&self) -> Option<u64> {
        if self.ended {
            None
        } else {
            self.hosted.until_due_ms()
        }
    }

    /// Section 2: whether it has a step to take at the present instant.
    fn runnable(&self) -> bool {
        !self.ended
            && (!self.held.is_empty() || self.hosted.queued() || self.until_due_ms() == Some(0))
    }

    /// One step, and what it told (section 2.1); `None` when it told more than
    /// `room` things, or entered an input its inbox was not posted.
    fn step(&mut self, room: usize) -> Option<Vec<Told>> {
        let entered = self.hosted.drive();
        self.streak += 1;
        self.tell_entered(entered, room)
    }

    /// What a step tells of `entered`, the things that entered its external
    /// queue during it, and of its end when its run ended (sections 2.1 and
    /// 2.5); `None` when that is more than `room` things, or an input its
    /// inbox was not posted entered.
    fn tell_entered(&mut self, entered: Vec<Entered>, room: usize) -> Option<Vec<Told>> {
        let mut told = Vec::new();
        let mut past_room = false;
        for from in entered {
            let item = match from {
                Entered::Own => Told::Own,
                // The inputs enter in the order the inbox took them, which is
                // the order the host posted them in.
                Entered::Posted => match self.held.pop_front() {
                    Some(input) => Told::Enter(input),
                    None => {
                        past_room = true;
                        continue;
                    }
                },
            };
            tell(&mut told, &mut past_room, room, item);
        }
        if !self.ended && self.hosted.ended() {
            self.ended = true;
            tell(&mut told, &mut past_room, room, Told::End);
        }
        if past_room {
            None
        } else {
            Some(told)
        }
    }
}

/// Keep `item`, if `told` has room for it.
fn tell(told: &mut Vec<Told>, past_room: &mut bool, room: usize, item: Told) {
    if told.len() >= room {
        *past_room = true;
    } else {
        told.push(item);
    }
}

/// One input of a poster, and the door it is posted through.
struct Posted {
    input: u64,
    session: usize,
    door: Box<dyn Door>,
}

/// A poster of the deployment.
struct Poster {
    inputs: Vec<Posted>,
    /// The input it posts next.
    next: usize,
    /// Its post of that input began and is not decided.
    under_way: bool,
}

impl Poster {
    /// The input it posts next, if any is left.
    fn current(&self) -> Option<&Posted> {
        self.inputs.get(self.next)
    }
}

/// One invocation a machine runs of a type the host serves (section 2.5), as
/// its start told the host's invoker.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Running {
    /// The invocation's id.
    invoke: String,
    /// Which start of it this is.
    token: u64,
    /// The session that started it.
    session_id: String,
}

/// The invocations a machine runs of one type the host serves, in the order
/// they started: what the host's invoker of that type keeps.
type Runs = Arc<Mutex<Vec<Running>>>;

/// How an invocation actor may end an invocation (section 2.5): its
/// completion with `done.invoke.<id>` or its failure with `error.invoke.<id>`,
/// and the `_event.data` of that event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    done: bool,
    data: String,
}

impl Completion {
    /// The invocation completes, with `data` as the `_event.data` of its
    /// `done.invoke.<id>`.
    pub fn done(data: impl Into<String>) -> Completion {
        Completion {
            done: true,
            data: data.into(),
        }
    }

    /// The invocation fails, with `data` as the `_event.data` of its
    /// `error.invoke.<id>`.
    pub fn failed(data: impl Into<String>) -> Completion {
        Completion {
            done: false,
            data: data.into(),
        }
    }
}

/// An invocation actor of the deployment (section 2.5): it ends the
/// invocations of one type its machine runs, each with one of its completions.
struct Invocation {
    /// The machine, by its actor number.
    session: usize,
    /// The type it ends the invocations of.
    processor_type: String,
    /// The invocations of that type the machine runs.
    runs: Runs,
    /// The completions it ends one with.
    completions: Vec<Completion>,
}

impl Invocation {
    /// The invocations it may end, in the order they started.
    fn running(&self) -> Vec<Running> {
        self.runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The alternatives of its step: each invocation it may end with each of
    /// its completions, alternative `a` the invocation `a / C` and the
    /// completion `a % C` of `C` completions.
    fn alternatives(&self) -> u64 {
        (self.running().len() * self.completions.len()) as u64
    }
}

/// An actor of the deployment, by the number the host gave it.
enum Actor {
    Machine(Machine),
    Poster(Poster),
    Invocation(Invocation),
}

/// The answer a simulated world gave to one world call within a machine's
/// step, which the step's entries write after the machine's (section 2.4).
struct Answered {
    module: String,
    action: String,
    answer: String,
    alternatives: u64,
}

/// A world call's answer a script names (section 6).
struct ScriptedCall {
    actor: usize,
    module: String,
    action: String,
    answer: String,
}

/// The world calls a script names after a machine's entry: the entries of
/// kind `world_call` that follow it, and whether another entry follows them.
struct Scripted {
    /// The machine whose step is under way.
    actor: usize,
    /// The place in the script of the first of them.
    first: usize,
    calls: VecDeque<ScriptedCall>,
    more: bool,
}

impl Scripted {
    /// What the script `entries` names after the entry before `first`, the
    /// machine `actor`'s.
    fn after(actor: usize, entries: &[Entry], first: usize) -> Scripted {
        let rest = entries.get(first..).unwrap_or(&[]);
        let calls: VecDeque<ScriptedCall> = rest
            .iter()
            .map_while(|entry| match entry {
                Entry::WorldCall {
                    actor,
                    module,
                    action,
                    answer,
                } => Some(ScriptedCall {
                    actor: *actor,
                    module: module.clone(),
                    action: action.clone(),
                    answer: answer.clone(),
                }),
                _ => None,
            })
            .collect();
        let more = calls.len() < rest.len();
        Scripted {
            actor,
            first,
            calls,
            more,
        }
    }

    /// The answer, among `answers`, the script names to the world call
    /// `action` of `module`, the `made`-th of the step; the run's end when it
    /// names none of them (section 6).
    fn next(
        &mut self,
        made: usize,
        module: &str,
        action: &str,
        answers: &[String],
    ) -> Result<usize, End> {
        let entry = self.first + made;
        let refused = |why| End::Refused { entry, why };
        let Some(call) = self.calls.pop_front() else {
            return Err(if self.more {
                refused(Why::ActionNotOffered)
            } else {
                End::ScriptEnd
            });
        };
        if call.actor != self.actor || call.module != module || call.action != action {
            return Err(refused(Why::ActionNotOffered));
        }
        answers
            .iter()
            .position(|offered| schedule::same_answer(offered, &call.answer))
            .ok_or_else(|| refused(Why::OutcomeNotOffered))
    }
}

/// How the answers of a step's world calls are chosen.
enum Choosing {
    /// A machine's start, of which no entry is written: a world call made in
    /// it is answered with the first answer, and the host refuses the machine.
    Start,
    /// Drawn from the run's generator, lent for the step.
    Seed(SplitMix64),
    /// Named by the script.
    Script(Scripted),
}

/// What the host lends the simulated worlds for one step of a machine.
struct Lent {
    choosing: Choosing,
    /// The answers given, in the order the calls were made.
    answered: Vec<Answered>,
    /// The run's end, when the script refused a call's answer.
    end: Option<End>,
}

impl Lent {
    fn new(choosing: Choosing) -> Lent {
        Lent {
            choosing,
            answered: Vec::new(),
            end: None,
        }
    }

    fn choose(&mut self, module: &str, action: &str, answers: &[String]) -> usize {
        if self.end.is_some() {
            return 0;
        }
        let made = self.answered.len();
        let at = match &mut self.choosing {
            Choosing::Start => 0,
            Choosing::Seed(rng) => rng.below(answers.len() as u64) as usize,
            Choosing::Script(script) => match script.next(made, module, action, answers) {
                Ok(at) => at,
                Err(end) => {
                    self.end = Some(end);
                    return 0;
                }
            },
        };
        self.answered.push(Answered {
            module: module.to_string(),
            action: action.to_string(),
            answer: answers[at].clone(),
            alternatives: answers.len() as u64,
        });
        at
    }
}

/// The host's choice of the answers of the world calls the simulated worlds
/// of its machines make (section 2.4): what a generated simulated world is
/// given as its chooser, `move |module, action, answers|
/// choices.choose(module, action, answers)`.
#[derive(Clone, Default)]
pub struct WorldChoices {
    lent: Arc<Mutex<Option<Lent>>>,
}

impl fmt::Debug for WorldChoices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorldChoices").finish_non_exhaustive()
    }
}

impl WorldChoices {
    /// The answer, by its place among `answers`, to the world call `action` of
    /// the contract module `module`: drawn from the run's seed, or the one the
    /// script names. `answers` are the texts of the answers the call's
    /// postcondition admits, in the order the world tried them; when a script
    /// names none of them, the run ends refused there, and the call is
    /// answered with the first.
    ///
    /// # Panics
    ///
    /// When `answers` is empty, or no step of one of the host's machines is
    /// under way: a simulated world is answered only within one.
    pub fn choose(&self, module: &str, action: &str, answers: &[String]) -> usize {
        assert!(
            !answers.is_empty(),
            "a world call of {module} with no answer its postcondition admits"
        );
        let mut lent = self.lent.lock().unwrap_or_else(PoisonError::into_inner);
        lent.as_mut()
            .expect("a world call outside a machine's step: a simulated world is answered only within one of the host's")
            .choose(module, action, answers)
    }

    /// Lend `choosing` to the worlds for one step.
    fn lend(&self, choosing: Choosing) {
        *self.lent.lock().unwrap_or_else(PoisonError::into_inner) = Some(Lent::new(choosing));
    }

    /// Take back what was lent for the step.
    fn take_back(&self) -> Lent {
        self.lent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_else(|| Lent::new(Choosing::Start))
    }
}

/// What a run holds while it goes on.
struct Pass<'p, 'd, 'w> {
    run: &'p Run<'d>,
    out: &'w mut dyn Write,
    rng: SplitMix64,
    pct: Option<Pct>,
    steps: u64,
    entries: u64,
    /// The entries of the script replayed.
    replayed: usize,
    /// The writer has taken every line so far.
    writing: bool,
}

impl Pass<'_, '_, '_> {
    fn write(&mut self, text: &str) {
        if self.writing && self.out.write_all(text.as_bytes()).is_err() {
            self.writing = false;
        }
    }

    /// Write the entry `text` on a line of its own.
    fn entry(&mut self, text: &str) {
        let line = format!("{}{text}", schedule::entry_lead(self.entries));
        self.write(&line);
        self.entries += 1;
    }
}

/// The simulation host: a deployment of machines and posters, the clock they
/// run on, and the one run it makes of them.
pub struct Host {
    now_ms: u64,
    room: usize,
    actors: Vec<Actor>,
    choices: WorldChoices,
    ran: bool,
}

impl Host {
    /// A host with no actor, whose clock stands at `start_ms`.
    pub fn new(start_ms: u64) -> Host {
        Host::with_told_room(start_ms, TOLD_ROOM)
    }

    /// A host with room for `room` things told by one machine step: a step
    /// that tells more ends the run at the bound `told` (section 5).
    pub fn with_told_room(start_ms: u64, room: usize) -> Host {
        Host {
            now_ms: start_ms,
            room,
            actors: Vec::new(),
            choices: WorldChoices::default(),
            ran: false,
        }
    }

    /// The choice of the answers of its machines' world calls, which each
    /// simulated world of them is made with (section 2.4).
    pub fn world_choices(&self) -> WorldChoices {
        self.choices.clone()
    }

    /// The instant the host's clock stands at.
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// Add the machine `engine`, not started, whose inbox is `inbox`: the host
    /// starts it on its own clock with `inbox` attached and an external-event
    /// budget of one. Its actor number, or why it was not taken: it had
    /// started, its start was refused, or its start called a simulated world.
    /// A trace port set on it before is told its start.
    ///
    /// # Panics
    ///
    /// As [`Engine::attach_inbox`] does, when the engine's own inbox was made.
    pub fn add_machine<P, W, const N: usize>(
        &mut self,
        engine: Engine<P>,
        inbox: &'static BoundedInbox<P, N, W>,
    ) -> Result<usize, NotRun>
    where
        P: StatePolicy,
        W: Hal + 'static,
        InboxInputOf<P>: Send,
    {
        self.add_machine_serving(engine, inbox, &[])
    }

    /// [`Host::add_machine`], for a machine the host serves the invocation
    /// types `types` of (section 2.5): an invocation of one of them the
    /// machine starts runs until an invocation actor of that type
    /// ([`Host::add_invocation`]) ends it, or the machine cancels it.
    ///
    /// # Panics
    ///
    /// As [`Engine::attach_inbox`] does, when the engine's own inbox was made,
    /// and as
    /// [`EngineState::register_invoker`](sce_rust_runtime::EngineState::register_invoker)
    /// does, for a type of the prefix SCE reserves.
    pub fn add_machine_serving<P, W, const N: usize>(
        &mut self,
        mut engine: Engine<P>,
        inbox: &'static BoundedInbox<P, N, W>,
        types: &[&str],
    ) -> Result<usize, NotRun>
    where
        P: StatePolicy,
        W: Hal + 'static,
        InboxInputOf<P>: Send,
    {
        if engine.is_running() {
            return Err(NotRun(
                "a machine that had started: the host starts each machine on its clock",
            ));
        }
        let mut serving = Vec::with_capacity(types.len());
        for processor_type in types {
            let runs: Runs = Arc::default();
            let record = Arc::clone(&runs);
            engine.register_invoker(processor_type, move |event| {
                let mut runs = record.lock().unwrap_or_else(PoisonError::into_inner);
                match event {
                    HostInvokeEvent::Start(request) => runs.push(Running {
                        invoke: request.invoke_id,
                        token: request.token,
                        session_id: request.session_id,
                    }),
                    HostInvokeEvent::Cancel(cancel) => {
                        runs.retain(|running| running.token != cancel.token);
                    }
                }
                // It completes later, when an invocation actor ends it.
                None
            });
            serving.push(((*processor_type).to_string(), runs));
        }
        let entered: Arc<Mutex<Vec<Entered>>> = Arc::default();
        let port = Arc::clone(&entered);
        engine.set_inbox_port(move |from| {
            port.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(from);
        });
        engine.set_clock(SceClock::Manual(self.now_ms.saturating_mul(1_000)));
        engine.attach_inbox(inbox);
        engine.set_max_external_events_per_call(NonZeroU32::MIN);
        // A start is no step, and no entry is written of it, so a world call
        // made in it has no entry a script could name (section 2.4).
        self.choices.lend(Choosing::Start);
        let started = engine.initialize();
        let start_called = !self.choices.take_back().answered.is_empty();
        if started.is_err() {
            return Err(NotRun("a machine's start was refused"));
        }
        if start_called {
            return Err(NotRun(
                "a machine whose start calls a simulated world, which is answered only within a step",
            ));
        }
        let ended = !engine.is_running() || engine.is_in_final_state();
        self.actors.push(Actor::Machine(Machine {
            hosted: Box::new(HostedEngine {
                engine,
                inbox,
                entered,
            }),
            capacity: N,
            held: VecDeque::new(),
            streak: 0,
            ended,
            serving,
        }));
        Ok(self.actors.len() - 1)
    }

    /// Add a poster of `inputs`, which it posts in order. Its actor number, or
    /// why it was not taken: an input names a session that is no machine added
    /// before it, or is no event of that machine's inbox.
    pub fn add_poster(&mut self, inputs: Vec<Input>) -> Result<usize, NotRun> {
        let mut posted = Vec::with_capacity(inputs.len());
        for input in inputs {
            let Some(Actor::Machine(machine)) = self.actors.get(input.session) else {
                return Err(NotRun(
                    "a poster's input names a session that is no machine added before it",
                ));
            };
            let Some(door) = machine.hosted.door(input.value) else {
                return Err(NotRun(
                    "a poster's input is no event of the inbox of the machine it names",
                ));
            };
            posted.push(Posted {
                input: input.input,
                session: input.session,
                door,
            });
        }
        self.actors.push(Actor::Poster(Poster {
            inputs: posted,
            next: 0,
            under_way: false,
        }));
        Ok(self.actors.len() - 1)
    }

    /// Add an invocation actor, which ends the invocations of the type
    /// `processor_type` the machine `session` runs, each with one of
    /// `completions` (section 2.5). Its actor number, or why it was not taken:
    /// it has no completion, `session` is no machine added before it, or the
    /// host serves that machine no such type ([`Host::add_machine_serving`]).
    pub fn add_invocation(
        &mut self,
        session: usize,
        processor_type: &str,
        completions: Vec<Completion>,
    ) -> Result<usize, NotRun> {
        if completions.is_empty() {
            return Err(NotRun("an invocation actor with no completion"));
        }
        let Some(machine) = self.machine(session) else {
            return Err(NotRun(
                "an invocation actor's session is no machine added before it",
            ));
        };
        let Some((_, runs)) = machine
            .serving
            .iter()
            .find(|(served, _)| served == processor_type)
        else {
            return Err(NotRun(
                "an invocation actor's type is not one the host serves its machine",
            ));
        };
        let runs = Arc::clone(runs);
        self.actors.push(Actor::Invocation(Invocation {
            session,
            processor_type: processor_type.to_string(),
            runs,
            completions,
        }));
        Ok(self.actors.len() - 1)
    }

    /// Run the deployment once as `run` says, and write its schedule to `out`
    /// (section 7). What the run did, or why it was not run: a host runs once,
    /// and a deployment of no actor, or a pct of no depth or no steps, is not
    /// run.
    pub fn run(&mut self, run: &Run<'_>, out: &mut dyn Write) -> Result<Ran, NotRun> {
        if self.ran {
            return Err(NotRun("a host runs its deployment once"));
        }
        if self.actors.is_empty() {
            return Err(NotRun("the deployment has no actor"));
        }
        let mut rng = SplitMix64::new(run.strategy.seed());
        let pct = match &run.strategy {
            Strategy::Pct { depth, steps, .. } => Some(
                Pct::draw(&mut rng, self.actors.len(), *depth, *steps)
                    .ok_or(NotRun("pct's depth or steps is none"))?,
            ),
            Strategy::Uniform { .. } | Strategy::Script(_) => None,
        };
        self.ran = true;
        let mut pass = Pass {
            run,
            out,
            rng,
            pct,
            steps: 0,
            entries: 0,
            replayed: 0,
            writing: true,
        };
        pass.write(&schedule::header(run.deployment, &run.strategy));
        let end = loop {
            if let Some(end) = self.step(&mut pass) {
                break end;
            }
        };
        let ending = schedule::ending(pass.entries, &end);
        pass.write(&ending);
        Ok(Ran {
            end,
            steps: pass.steps,
            entries: pass.entries,
            now_ms: self.now_ms,
            written: pass.writing,
        })
    }

    /// The runnable actors, in actor order.
    fn runnable(&self) -> Vec<usize> {
        (0..self.actors.len())
            .filter(|&k| self.actor_runnable(k))
            .collect()
    }

    /// Section 2: whether the actor `k` has a step to take at the present
    /// instant. An invocation actor has one while its machine runs an
    /// invocation of its type and its machine's run has not ended (section
    /// 2.5).
    fn actor_runnable(&self, k: usize) -> bool {
        match self.actors.get(k) {
            Some(Actor::Machine(machine)) => machine.runnable(),
            Some(Actor::Poster(poster)) => poster.current().is_some(),
            Some(Actor::Invocation(invocation)) => {
                self.machine(invocation.session)
                    .is_some_and(|machine| !machine.ended)
                    && !invocation.running().is_empty()
            }
            None => false,
        }
    }

    /// The earliest instant a machine's delayed send is due, if one is
    /// scheduled.
    fn earliest_due(&self) -> Option<u64> {
        self.actors
            .iter()
            .filter_map(|actor| match actor {
                Actor::Machine(machine) => machine.until_due_ms(),
                Actor::Poster(_) | Actor::Invocation(_) => None,
            })
            .min()
            .map(|until| self.now_ms + until)
    }

    /// Move the clock to `to_ms`, and every machine's with it.
    fn advance(&mut self, to_ms: u64) {
        self.now_ms = to_ms;
        for actor in &mut self.actors {
            if let Actor::Machine(machine) = actor {
                machine.hosted.follow(to_ms);
            }
        }
    }

    /// The machine of the actor number `session`, which a poster's input names.
    fn machine(&self, session: usize) -> Option<&Machine> {
        match self.actors.get(session) {
            Some(Actor::Machine(machine)) => Some(machine),
            _ => None,
        }
    }

    /// The other posts under way to the machine `session`, besides the one of
    /// the poster `poster`: `InboxService.tla`'s `UnderWay`.
    fn under_way(&self, poster: usize, session: usize) -> usize {
        self.actors
            .iter()
            .enumerate()
            .filter(|(k, actor)| match actor {
                Actor::Poster(other) => {
                    *k != poster
                        && other.under_way
                        && other
                            .current()
                            .is_some_and(|posted| posted.session == session)
                }
                Actor::Machine(_) | Actor::Invocation(_) => false,
            })
            .count()
    }

    /// Section 2.2: whether the decision of the poster `k`'s post under way
    /// offers a refusal as full the door did not give: the inbox has room, and
    /// what it holds with the other posts under way to it reaches its
    /// capacity.
    fn full_offered(&self, k: usize) -> bool {
        let Some(Actor::Poster(poster)) = self.actors.get(k) else {
            return false;
        };
        let Some(session) = poster.current().map(|posted| posted.session) else {
            return false;
        };
        let Some(machine) = self.machine(session) else {
            return false;
        };
        machine.held.len() < machine.capacity
            && machine.held.len() + self.under_way(k, session) >= machine.capacity
    }

    /// The alternatives of the actor `k`'s next step (section 2.2).
    fn alternatives(&self, k: usize) -> u64 {
        match self.actors.get(k) {
            Some(Actor::Poster(poster)) if poster.under_way && self.full_offered(k) => 2,
            Some(Actor::Invocation(invocation)) => invocation.alternatives(),
            _ => 1,
        }
    }

    /// Section 5, in order: a loop, quiescence, a named bound, a script, a
    /// seed. The run's end, or `None` when it goes on.
    fn step(&mut self, pass: &mut Pass<'_, '_, '_>) -> Option<End> {
        let run = pass.run;
        let machine_steps = named(run.bounds.machine_steps).unwrap_or(DEFAULT_MACHINE_STEPS);
        for (k, actor) in self.actors.iter_mut().enumerate() {
            let Actor::Machine(machine) = actor else {
                continue;
            };
            if !machine.runnable() {
                machine.streak = 0;
            } else if machine.streak >= machine_steps {
                return Some(End::Loop {
                    actor: k,
                    steps: machine.streak,
                });
            }
        }
        let runnable = self.runnable();
        let due = self.earliest_due();
        let script = match &run.strategy {
            Strategy::Script(entries) => Some(entries.as_slice()),
            Strategy::Uniform { .. } | Strategy::Pct { .. } => None,
        };
        let next_entry = script.and_then(|entries| entries.get(pass.replayed).cloned());
        if runnable.is_empty() && due.is_none() && next_entry.is_none() {
            return Some(End::Quiescent);
        }
        if let Some(limit) = named(run.bounds.steps) {
            if pass.steps >= limit {
                return Some(End::Bound {
                    bound: Bound::Steps,
                    limit,
                });
            }
        }
        if let Some(limit) = named(run.bounds.entries) {
            if pass.entries >= limit {
                return Some(End::Bound {
                    bound: Bound::Entries,
                    limit,
                });
            }
        }
        if script.is_some() {
            return match next_entry {
                Some(entry) => self.replay(pass, entry, runnable.len() as u64),
                None => Some(End::ScriptEnd),
            };
        }
        if runnable.is_empty() {
            // Next-event time advance (section 2.3): no choice, and no draw.
            let Some(to_ms) = due else {
                return Some(End::Quiescent);
            };
            if let Some(limit) = named(run.bounds.time_ms) {
                if to_ms > limit {
                    return Some(End::Bound {
                        bound: Bound::TimeMs,
                        limit,
                    });
                }
            }
            self.advance(to_ms);
            pass.entry(&schedule::time_entry(to_ms));
            return None;
        }
        // Section 3: which actor, then which alternative.
        let k = match &pass.pct {
            Some(pct) => pct.choose(&runnable),
            None => runnable[pass.rng.below(runnable.len() as u64) as usize],
        };
        let alternative = pass.rng.below(self.alternatives(k));
        self.take(pass, k, alternative, runnable.len() as u64)
    }

    /// Take the step of the actor `k` with the alternative `alternative`,
    /// chosen among `actors` runnable actors. The run's end, or `None` when it
    /// goes on.
    fn take(
        &mut self,
        pass: &mut Pass<'_, '_, '_>,
        k: usize,
        alternative: u64,
        actors: u64,
    ) -> Option<End> {
        match self.actors.get(k) {
            Some(Actor::Machine(_)) => {
                if let Some(end) = self.machine_step(pass, k, actors) {
                    return Some(end);
                }
            }
            Some(Actor::Poster(poster)) if poster.under_way => {
                let alternatives = self.alternatives(k);
                self.post(pass, k, alternative, actors, alternatives);
            }
            Some(Actor::Poster(_)) => self.begin(pass, k, actors),
            Some(Actor::Invocation(_)) => {
                if let Some(end) = self.end_invocation(pass, k, alternative, actors) {
                    return Some(end);
                }
            }
            None => return None,
        }
        // Count the step, and lower the priority of the actor that reached a
        // change point of pct (section 4.2).
        pass.steps += 1;
        if let Some(pct) = pass.pct.as_mut() {
            pct.after_step(k, pass.steps);
        }
        None
    }

    /// The machine `k`'s step, chosen among `actors` runnable actors, and its
    /// entry, followed by an entry of each world call it made (section 2.4).
    /// The end at the bound `told` when the step told more than the host has
    /// room for, or where the script named no answer of a call: the step is
    /// counted and neither it nor its calls are written (sections 5 and 6).
    fn machine_step(&mut self, pass: &mut Pass<'_, '_, '_>, k: usize, actors: u64) -> Option<End> {
        let room = self.room;
        let Some(Actor::Machine(machine)) = self.actors.get_mut(k) else {
            return None;
        };
        // The step's world calls draw from the run's generator after the draws
        // that chose the step, or take the entries of the script that follow
        // the machine's.
        let scripted = matches!(pass.run.strategy, Strategy::Script(_));
        let choosing = match &pass.run.strategy {
            Strategy::Script(entries) => {
                Choosing::Script(Scripted::after(k, entries, pass.replayed))
            }
            Strategy::Uniform { .. } | Strategy::Pct { .. } => {
                Choosing::Seed(std::mem::replace(&mut pass.rng, SplitMix64::new(0)))
            }
        };
        self.choices.lend(choosing);
        let told = machine.step(room);
        let lent = self.choices.take_back();
        if let Choosing::Seed(rng) = lent.choosing {
            pass.rng = rng;
        }
        if let Some(end) = lent.end {
            pass.steps += 1;
            return Some(end);
        }
        let Some(told) = told else {
            pass.steps += 1;
            return Some(End::Bound {
                bound: Bound::Told,
                limit: room as u64,
            });
        };
        pass.entry(&schedule::machine_entry(k, actors, &told));
        for answered in &lent.answered {
            pass.entry(&schedule::world_call_entry(
                k,
                &answered.module,
                &answered.action,
                &answered.answer,
                answered.alternatives,
            ));
        }
        if scripted {
            pass.replayed += lent.answered.len();
        }
        None
    }

    /// The invocation actor `k`'s step with the alternative `alternative`,
    /// chosen among `actors` runnable actors (section 2.5): it ends one
    /// invocation its machine runs with one of its completions, and writes
    /// what the machine's queue was told as it did. The end at the bound
    /// `told` when that is more than the host has room for: the step is
    /// counted and not written (section 5).
    fn end_invocation(
        &mut self,
        pass: &mut Pass<'_, '_, '_>,
        k: usize,
        alternative: u64,
        actors: u64,
    ) -> Option<End> {
        let room = self.room;
        let Some(Actor::Invocation(invocation)) = self.actors.get(k) else {
            return None;
        };
        let alternatives = invocation.alternatives();
        let completions = invocation.completions.len() as u64;
        let completion = invocation.completions[(alternative % completions) as usize].clone();
        let running = invocation
            .runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove((alternative / completions) as usize);
        let session = invocation.session;
        let processor_type = invocation.processor_type.clone();
        let Some(Actor::Machine(machine)) = self.actors.get_mut(session) else {
            return None;
        };
        let entered = machine
            .hosted
            .end_invocation(&processor_type, &running, &completion);
        let Some(told) = machine.tell_entered(entered, room) else {
            pass.steps += 1;
            return Some(End::Bound {
                bound: Bound::Told,
                limit: room as u64,
            });
        };
        let ending = InvocationEnding {
            session,
            processor_type,
            invoke: running.invoke,
            done: completion.done,
            data: completion.data,
        };
        pass.entry(&schedule::host_invocation_entry(
            k,
            &ending,
            actors,
            alternatives,
            &told,
        ));
        None
    }

    /// The poster `k`'s `Begin`, chosen among `actors` runnable actors.
    fn begin(&mut self, pass: &mut Pass<'_, '_, '_>, k: usize, actors: u64) {
        let Some(Actor::Poster(poster)) = self.actors.get_mut(k) else {
            return;
        };
        let Some(posted) = poster.inputs.get(poster.next) else {
            return;
        };
        let (input, session) = (posted.input, posted.session);
        poster.under_way = true;
        pass.entry(&schedule::door_entry(
            k,
            DoorAction::Begin,
            session,
            input,
            actors,
            1,
        ));
    }

    /// The poster `k`'s `Post`, decided by the alternative `alternative` of
    /// section 2.2: the door's answer (0) or a refusal as full the door did not
    /// give (1).
    fn post(
        &mut self,
        pass: &mut Pass<'_, '_, '_>,
        k: usize,
        alternative: u64,
        actors: u64,
        alternatives: u64,
    ) {
        let Some(Actor::Poster(poster)) = self.actors.get_mut(k) else {
            return;
        };
        let Some(posted) = poster.inputs.get(poster.next) else {
            return;
        };
        let (input, session) = (posted.input, posted.session);
        let outcome = if alternative == 0 {
            posted.door.post()
        } else {
            posted.door.count_refusal();
            Outcome::Refused(Reason::Full)
        };
        poster.under_way = false;
        poster.next += 1;
        if outcome == Outcome::Taken {
            if let Some(Actor::Machine(machine)) = self.actors.get_mut(session) {
                machine.held.push_back(input);
            }
        }
        pass.entry(&schedule::door_entry(
            k,
            DoorAction::Post(outcome),
            session,
            input,
            actors,
            alternatives,
        ));
    }

    /// Replay the script's entry `entry`, among `actors` runnable actors, or
    /// refuse it (section 6). The run's end, or `None` when it goes on.
    fn replay(&mut self, pass: &mut Pass<'_, '_, '_>, entry: Entry, actors: u64) -> Option<End> {
        let at = pass.replayed;
        let refused = |why| Some(End::Refused { entry: at, why });
        let actor = match entry {
            Entry::Time { to_ms } => {
                let offered = actors == 0
                    && self
                        .earliest_due()
                        .is_some_and(|due| to_ms > self.now_ms && to_ms <= due);
                if !offered {
                    return refused(Why::TimeNotOffered);
                }
                if let Some(limit) = named(pass.run.bounds.time_ms) {
                    if to_ms > limit {
                        return Some(End::Bound {
                            bound: Bound::TimeMs,
                            limit,
                        });
                    }
                }
                self.advance(to_ms);
                pass.entry(&schedule::time_entry(to_ms));
                pass.replayed += 1;
                return None;
            }
            // A kind of choice this host offers none of, or a world call's
            // answer no machine's step it follows made the call of (section
            // 2.4).
            Entry::Other { .. } | Entry::WorldCall { .. } => return refused(Why::ActionNotOffered),
            Entry::HostInvocation { actor, ref ending } => {
                return match self.ending_offered(actor, ending) {
                    Ok(alternative) => {
                        pass.replayed += 1;
                        self.take(pass, actor, alternative, actors)
                    }
                    Err(why) => refused(why),
                };
            }
            Entry::Machine { actor } | Entry::Door { actor, .. } => actor,
        };
        let alternative = match (entry, self.actors.get(actor)) {
            (Entry::Machine { .. }, Some(Actor::Machine(machine))) => {
                if !machine.runnable() {
                    return refused(Why::ActorNotRunnable);
                }
                0
            }
            (
                Entry::Door {
                    action,
                    session,
                    input,
                    via,
                    ..
                },
                Some(Actor::Poster(poster)),
            ) => {
                let Some(posted) = poster.current() else {
                    return refused(Why::ActorNotRunnable);
                };
                let is_post = matches!(action, DoorAction::Post(_));
                if is_post != poster.under_way
                    || session != posted.session
                    || input != posted.input
                    || via != Via::Handle
                {
                    return refused(Why::ActionNotOffered);
                }
                match action {
                    DoorAction::Begin => 0,
                    DoorAction::Post(outcome) => {
                        match self.outcome_offered(actor, posted.session, outcome) {
                            Ok(alternative) => alternative,
                            Err(why) => return refused(why),
                        }
                    }
                }
            }
            _ => return refused(Why::NoSuchActor),
        };
        pass.replayed += 1;
        self.take(pass, actor, alternative, actors)
    }

    /// Whether the invocation actor `k` may end an invocation as `ending`
    /// says, and by which alternative (section 2.5).
    fn ending_offered(&self, k: usize, ending: &InvocationEnding) -> Result<u64, Why> {
        let Some(Actor::Invocation(invocation)) = self.actors.get(k) else {
            return Err(Why::NoSuchActor);
        };
        if !self.actor_runnable(k) {
            return Err(Why::ActorNotRunnable);
        }
        if ending.session != invocation.session
            || ending.processor_type != invocation.processor_type
        {
            return Err(Why::ActionNotOffered);
        }
        let Some(running) = invocation
            .running()
            .iter()
            .position(|running| running.invoke == ending.invoke)
        else {
            return Err(Why::ActionNotOffered);
        };
        let Some(completion) = invocation.completions.iter().position(|completion| {
            completion.done == ending.done && completion.data == ending.data
        }) else {
            return Err(Why::OutcomeNotOffered);
        };
        let completions = invocation.completions.len();
        Ok((running * completions + completion) as u64)
    }

    /// Whether the post under way of the poster `poster` to the machine
    /// `session` may be decided as `outcome`, and by which alternative.
    fn outcome_offered(&self, poster: usize, session: usize, outcome: Outcome) -> Result<u64, Why> {
        let room = self
            .machine(session)
            .is_some_and(|machine| machine.held.len() < machine.capacity);
        match outcome {
            Outcome::Taken if room => Ok(0),
            Outcome::Refused(Reason::Full) if !room => Ok(0),
            Outcome::Refused(Reason::Full) if self.full_offered(poster) => Ok(1),
            _ => Err(Why::OutcomeNotOffered),
        }
    }
}
