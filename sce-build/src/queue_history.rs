// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A linearizability checker for queue histories (SCE Protocol-Synthesis
//! RFC §synth-5-P, verification layer 2), and the one JSON format a history
//! is written in.
//!
//! A history is what the participants of one run observed: for each
//! participant, its operations in program order, each with the instant it
//! was invoked and the instant it returned, both read from one clock every
//! participant shares. The history is linearizable when its operations can
//! be put in one sequence that
//!
//! - keeps every operation that returned before another was invoked ahead
//!   of it, and
//! - is a run of the sequential bounded FIFO of the queue's capacity, in
//!   which each operation gives the result it was observed to give, a
//!   refused push judged as the history's [`Refusal`] says.
//!
//! The sequential bounded FIFO is ADR 0157 D1's: a sequence of at most the
//! capacity, a count of the elements it lost and a closed flag, under the
//! full policy the queue declares ([`OnFull`]). A push that meets a full
//! queue is refused ([`Outcome::Full`]), dropped ([`Outcome::Dropped`]) or
//! evicts the oldest element and hands it back ([`Outcome::Evicted`]); a
//! closable queue answers [`Outcome::Closed`] to every push after its close
//! and to a pop once it holds nothing; [`Call::Lost`] reads the count as an
//! operation of the object; and what a drain at the end handed back
//! ([`History::drained`]) is the sequence the run left. Every value is
//! judged by its identity, so Conservation (every element pushed ends with
//! exactly one owner) is part of what the search checks: a value popped
//! twice, popped and evicted, drained and popped, or handed back by an
//! eviction the sequence could not have made has no sequence that explains
//! it.
//!
//! [`check`] searches for that sequence — Wing and Gong's search, with the
//! memo of states already explored that Lowe added — and says which
//! operations it could not get past when there is none.
//!
//! Nothing here knows an implementation or a language. A history recorded
//! in this shape is judged by this one search, whichever backend ran: the
//! stress run of each backend writes the JSON form ([`History::to_json`],
//! read by [`History::from_json`], described by
//! `tests/forge/conformance/queue_history.schema.json`), and
//! `sce-codegen check-queue-history` judges the files. The checker lives in
//! this crate, and not in a backend's tests, because that command is the one
//! binary every backend's job already has.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::history_common::{check_clock, may_come_next, Timed};
pub use crate::history_common::{HistoryError, Verdict};

/// What an operation asked of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Call {
    /// Push this value.
    Push(u64),
    /// Pop the oldest value.
    Pop,
    /// Close the queue (ADR 0157 D1). Only a closable queue has the
    /// operation.
    Close,
    /// Read how many elements the queue has lost (ADR 0157 D1). Only a
    /// queue whose full policy loses one has the operation.
    Lost,
}

/// What an operation was observed to return.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// The push took its value.
    Pushed,
    /// The push was refused because the queue held its capacity, and its
    /// value was handed back ([`OnFull::Refuse`]).
    Full,
    /// The push met a full queue that drops the newest element: its value
    /// was handed back and counted as lost ([`OnFull::DropNewest`]).
    Dropped,
    /// The push met a full queue that evicts the oldest element: it took its
    /// value and handed back this one, the oldest, counted as lost
    /// ([`OnFull::EvictOldest`]).
    Evicted(u64),
    /// A push to a closed queue, its value handed back; or a pop of a closed
    /// queue that holds nothing.
    Closed,
    /// The pop returned this value.
    Popped(u64),
    /// The pop found the queue empty, and it was not closed.
    Empty,
    /// The close was done. A second close changes nothing and answers the
    /// same.
    Done,
    /// The count of lost elements, as the read found it.
    Lost(u64),
}

/// What a queue does with a push that meets it full: ADR 0157 D1's policy,
/// fixed for the object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum OnFull {
    /// The push is refused and keeps its value. Nothing is lost, so the
    /// queue has no count to read.
    #[default]
    Refuse,
    /// The push's value is handed back and counted as lost.
    DropNewest,
    /// The oldest element is handed back and counted as lost, and the push
    /// takes its value.
    EvictOldest,
}

/// One observed operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation {
    pub call: Call,
    pub outcome: Outcome,
    /// Clock reading taken immediately before the call.
    pub invoked: u64,
    /// Clock reading taken immediately after it returned.
    pub returned: u64,
}

/// When a queue may refuse a push.
///
/// The sequential queue refuses a push exactly when it holds its capacity.
/// A concurrent queue whose slots are handed back one at a time cannot always
/// do the same: a pop that has taken its element out of the queue still holds
/// the slot it was in until it has handed the slot back, and a push that has
/// taken a free slot holds it until it has published its element. A push
/// that looks for a slot in that window finds none, and refusing it is all a
/// lock-free queue can do, since waiting for a participant that may be
/// stopped is not lock-free. The element count the refusal can be blamed on
/// is therefore short by at most the slots those other operations hold.
///
/// A push that drops its value ([`Outcome::Dropped`]) is a refusal reported
/// as a loss (ADR 0157 D2), and is judged by the same rule; a declared
/// `fullness="exact"` is [`Refusal::AtCapacity`]. An eviction is judged at
/// the capacity under both, since every row that evicts is exact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A push is refused only when the queue holds its capacity. The one
    /// producer and one consumer of a Lamport ring keep this: its slot is
    /// handed back by the same store that retires the element.
    AtCapacity,
    /// A push is also refused while operations of other participants that
    /// overlap it hold the slots the queue is short of: at most one slot per
    /// other participant, since a participant has one operation in flight.
    /// Capacity is exact at rest, and a refusal that no overlapping
    /// operation could explain is still a violation.
    WhileSlotsAreHeld,
}

/// When a queue may answer a pop with "empty".
///
/// The sequential queue answers empty exactly when it holds nothing. The Vyukov
/// intrusive list does not keep that (SCE Protocol-Synthesis RFC §synth-5-P,
/// Algorithm selection): a producer swaps itself into the tail and only then
/// links its predecessor to itself, and until that second step every element
/// pushed after it is unreachable from the head, so a pop that begins in the
/// window answers empty while elements whose pushes have completed sit behind
/// the stalled one. That is why the row's pop is `blocking`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EmptyPops {
    /// A pop answers empty only when the queue holds nothing.
    #[default]
    Exact,
    /// A pop is also excused for answering empty when it overlaps a push: a
    /// push whose interval has not ended before the pop began is a producer that
    /// may be stalled between its two steps, and what it hides is exactly what a
    /// completed push behind it left unreachable. An empty answer that no
    /// overlapping push could explain is still a violation.
    WhileAPushIsInFlight,
}

/// Everything one run observed.
#[derive(Debug, Clone)]
pub struct History {
    /// The capacity of the sequential queue the run is judged against.
    pub capacity: usize,
    /// When a push may be refused.
    pub refusal: Refusal,
    /// What a push that meets the queue full does.
    pub on_full: OnFull,
    /// Whether the queue declares a close (ADR 0157 D2, `<sce:closable/>`):
    /// only then may a history hold [`Call::Close`] and [`Outcome::Closed`].
    pub closable: bool,
    /// When a pop may answer empty.
    pub empty_pops: EmptyPops,
    /// One list per participant, in that participant's program order.
    pub participants: Vec<Vec<Operation>>,
    /// What the drain that tore the queue down after the run handed back,
    /// oldest first, or `None` when the run did not drain it. A drain is the
    /// last operation on the object by definition (ADR 0157 D1), so it is
    /// judged against the sequence every other operation left, and carries no
    /// clock readings of its own.
    pub drained: Option<Vec<u64>>,
}

impl Timed for Operation {
    fn invoked(&self) -> u64 {
        self.invoked
    }

    fn returned(&self) -> u64 {
        self.returned
    }
}

/// Judge `history`.
pub fn check(history: &History) -> Verdict {
    if let Err(why) = well_formed(history) {
        return Verdict::Malformed(why);
    }

    // An empty answer the history's `EmptyPops` excuses constrains nothing, so
    // it is taken out before the search; the others are judged as written.
    let excused;
    let participants = match history.empty_pops {
        EmptyPops::Exact => &history.participants,
        EmptyPops::WhileAPushIsInFlight => {
            excused = without_excused_empty_pops(&history.participants);
            &excused
        }
    };
    let held = slots_other_participants_may_hold(participants, history.refusal);
    let required = pushes_each_push_must_follow(participants);
    let start = State {
        frontier: vec![0; participants.len()],
        object: Sequential::default(),
    };
    let mut seen: HashSet<State> = HashSet::new();
    seen.insert(start.clone());
    let mut deepest = start.frontier.clone();
    let mut stack = vec![Frame {
        state: start,
        next_choice: 0,
    }];

    while let Some(frame) = stack.last_mut() {
        if frame
            .state
            .frontier
            .iter()
            .zip(participants)
            .all(|(placed, ops)| *placed == ops.len())
        {
            // Every operation is placed. A drain at the end hands back the
            // sequence this order left, so an order that left another one is
            // not the run's, and the search goes on from the one before it.
            let drain_agrees = match &history.drained {
                None => true,
                Some(drained) => frame.state.object.queue.iter().eq(drained.iter()),
            };
            if drain_agrees {
                return Verdict::Linearizable;
            }
            stack.pop();
            continue;
        }

        let mut successor = None;
        while frame.next_choice < participants.len() {
            let who = frame.next_choice;
            frame.next_choice += 1;
            let Some(op) = participants[who].get(frame.state.frontier[who]) else {
                continue;
            };
            if !may_come_next(participants, &frame.state.frontier, who, op) {
                continue;
            }
            if !required[who][frame.state.frontier[who]]
                .iter()
                .zip(&frame.state.frontier)
                .all(|(needed, placed)| placed >= needed)
            {
                continue;
            }
            let slack = held[who][frame.state.frontier[who]];
            let Some(object) = apply(&frame.state.object, op, history.capacity, slack) else {
                continue;
            };
            let mut frontier = frame.state.frontier.clone();
            frontier[who] += 1;
            let next = State { frontier, object };
            if seen.insert(next.clone()) {
                successor = Some(next);
                break;
            }
        }

        match successor {
            Some(state) => {
                if state.frontier.iter().sum::<usize>() > deepest.iter().sum::<usize>() {
                    deepest = state.frontier.clone();
                }
                stack.push(Frame {
                    state,
                    next_choice: 0,
                });
            }
            None => {
                stack.pop();
            }
        }
    }

    Verdict::NotLinearizable {
        explored: seen.len(),
        deepest,
    }
}

/// ADR 0157 D1's state: the sequence the queue holds, the count of the
/// elements it lost, and whether it is closed.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct Sequential {
    queue: VecDeque<u64>,
    lost: u64,
    closed: bool,
}

/// A point in the search: how many of each participant's operations are
/// placed, and the sequential queue those placements produced.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct State {
    frontier: Vec<usize>,
    object: Sequential,
}

struct Frame {
    state: State,
    /// The participant whose next operation the search tries next from here.
    next_choice: usize,
}

/// For each operation, how many slots the operations of other participants
/// may hold while it runs, which is how short of the capacity the queue may
/// be when that operation is a refused push.
///
/// Zero everywhere under [`Refusal::AtCapacity`]. Under
/// [`Refusal::WhileSlotsAreHeld`] it is, for a push observed refused or
/// dropped, the number of other participants with any operation overlapping
/// it, and zero for every other operation: only a refusal has a count to
/// explain.
fn slots_other_participants_may_hold(
    participants: &[Vec<Operation>],
    refusal: Refusal,
) -> Vec<Vec<usize>> {
    participants
        .iter()
        .enumerate()
        .map(|(who, ops)| {
            ops.iter()
                .map(|op| {
                    if refusal != Refusal::WhileSlotsAreHeld
                        || !matches!(op.outcome, Outcome::Full | Outcome::Dropped)
                    {
                        return 0;
                    }
                    participants
                        .iter()
                        .enumerate()
                        .filter(|(other, others)| {
                            *other != who
                                && others
                                    .iter()
                                    .any(|o| o.invoked < op.returned && op.invoked < o.returned)
                        })
                        .count()
                })
                .collect()
        })
        .collect()
}

/// Whether `op` is a push that put its value into the queue: one that
/// answered `Pushed`, or one that evicted the oldest element to make room.
fn enqueued(op: &Operation) -> Option<u64> {
    match (op.call, op.outcome) {
        (Call::Push(value), Outcome::Pushed | Outcome::Evicted(_)) => Some(value),
        _ => None,
    }
}

/// For each push, how many of each participant's operations must already be
/// placed before it may be: the pushes of every value whose pop returned before
/// the pop of this push's value was invoked.
///
/// A sequential queue returns values in the order it took them, so when one pop
/// returned before another was invoked the first pop's value was pushed before
/// the second's, whatever the real-time order of the two pushes. An eviction
/// takes the oldest and keeps that order. The search would otherwise place
/// overlapping pushes in either order and learn that it chose wrongly only when
/// the pops are reached, and a queue whose capacity does not bound its contents
/// (the intrusive list) lets it choose wrongly exponentially many times. Only a
/// value pushed once and popped once is used: with a repeated value the pop
/// does not say which push it took, and the rule would be a guess. Every entry
/// is zero for an operation that is not such a push.
fn pushes_each_push_must_follow(participants: &[Vec<Operation>]) -> Vec<Vec<Vec<usize>>> {
    let mut pushes: HashMap<u64, Option<(usize, usize)>> = HashMap::new();
    let mut pops: HashMap<u64, Option<(u64, u64)>> = HashMap::new();
    for (who, ops) in participants.iter().enumerate() {
        for (at, op) in ops.iter().enumerate() {
            if let Some(value) = enqueued(op) {
                let entry = pushes.entry(value).or_insert(Some((who, at)));
                if *entry != Some((who, at)) {
                    *entry = None;
                }
            } else if let (Call::Pop, Outcome::Popped(value)) = (op.call, op.outcome) {
                let seen = pops.contains_key(&value);
                pops.insert(
                    value,
                    if seen {
                        None
                    } else {
                        Some((op.invoked, op.returned))
                    },
                );
            }
        }
    }
    // A popped value and where it was pushed, for the values the rule can use.
    let usable: Vec<(u64, u64, u64, (usize, usize))> = pops
        .iter()
        .filter_map(|(value, pop)| match (pop, pushes.get(value)) {
            (Some((invoked, returned)), Some(Some(at))) => Some((*value, *invoked, *returned, *at)),
            _ => None,
        })
        .collect();
    participants
        .iter()
        .map(|ops| {
            ops.iter()
                .map(|op| {
                    let mut needed = vec![0; participants.len()];
                    if let Some(value) = enqueued(op) {
                        if let Some((_, invoked, _, _)) = usable.iter().find(|u| u.0 == value) {
                            for (_, _, returned, (who, at)) in &usable {
                                if returned < invoked {
                                    needed[*who] = needed[*who].max(at + 1);
                                }
                            }
                        }
                    }
                    needed
                })
                .collect()
        })
        .collect()
}

/// `participants` without the pops that answered empty and overlap a push
/// ([`EmptyPops::WhileAPushIsInFlight`]): a push whose interval does not end
/// before the pop began and does not begin after the pop ended. Each
/// participant's other operations keep their order.
fn without_excused_empty_pops(participants: &[Vec<Operation>]) -> Vec<Vec<Operation>> {
    participants
        .iter()
        .map(|ops| {
            ops.iter()
                .copied()
                .filter(|op| {
                    !(op.outcome == Outcome::Empty
                        && participants.iter().flatten().any(|other| {
                            matches!(other.call, Call::Push(_))
                                && other.invoked < op.returned
                                && op.invoked < other.returned
                        }))
                })
                .collect()
        })
        .collect()
}

/// The sequential queue after `op`, or `None` when the sequential queue
/// would not give the outcome `op` was observed to give: one row of ADR 0157
/// D1's table each. `slack` is how many slots other participants' operations
/// may be holding, which only a refused or dropped push can draw on. Which
/// outcomes the queue's policy and close allow is [`well_formed`]'s, so a
/// row here is judged only on the state.
fn apply(object: &Sequential, op: &Operation, capacity: usize, slack: usize) -> Option<Sequential> {
    let open = !object.closed;
    let held = object.queue.len();
    let mut next = object.clone();
    match (op.call, op.outcome) {
        (Call::Push(_), Outcome::Closed) if object.closed => {}
        (Call::Push(value), Outcome::Pushed) if open && held < capacity => {
            next.queue.push_back(value);
        }
        (Call::Push(_), Outcome::Full) if open && held + slack >= capacity => {}
        (Call::Push(_), Outcome::Dropped) if open && held + slack >= capacity => {
            next.lost = next.lost.saturating_add(1);
        }
        (Call::Push(value), Outcome::Evicted(oldest))
            if open && held == capacity && object.queue.front() == Some(&oldest) =>
        {
            next.queue.pop_front();
            next.queue.push_back(value);
            next.lost = next.lost.saturating_add(1);
        }
        (Call::Pop, Outcome::Popped(value)) if object.queue.front() == Some(&value) => {
            next.queue.pop_front();
        }
        (Call::Pop, Outcome::Empty) if open && held == 0 => {}
        (Call::Pop, Outcome::Closed) if object.closed && held == 0 => {}
        (Call::Close, Outcome::Done) => next.closed = true,
        (Call::Lost, Outcome::Lost(count)) if object.lost == count => {}
        _ => return None,
    }
    Some(next)
}

/// Why `op` cannot be an operation of the queue `history` describes, or
/// `None` when it can: a call answered with an outcome no such call gives, or
/// an outcome the queue's type has no arm for (ADR 0157 D1, "The outcome type
/// is the policy's").
fn foreign_outcome(history: &History, op: &Operation) -> Option<&'static str> {
    let policy = history.on_full;
    match (op.call, op.outcome) {
        (Call::Push(_), Outcome::Pushed) | (Call::Pop, Outcome::Popped(_) | Outcome::Empty) => None,
        (Call::Push(_), Outcome::Full) => (policy != OnFull::Refuse)
            .then_some("which only a queue that refuses a full push answers"),
        (Call::Push(_), Outcome::Dropped) => (policy != OnFull::DropNewest)
            .then_some("which only a queue that drops the newest element answers"),
        (Call::Push(_), Outcome::Evicted(_)) => (policy != OnFull::EvictOldest)
            .then_some("which only a queue that evicts the oldest element answers"),
        (Call::Push(_) | Call::Pop, Outcome::Closed) | (Call::Close, Outcome::Done) => {
            (!history.closable).then_some("which only a closable queue answers")
        }
        (Call::Lost, Outcome::Lost(_)) => (policy == OnFull::Refuse)
            .then_some("which a queue that refuses a full push, and so loses nothing, never reads"),
        _ => Some("which that call never answers"),
    }
}

fn well_formed(history: &History) -> Result<(), String> {
    check_clock(&history.participants)?;
    for (who, ops) in history.participants.iter().enumerate() {
        for (at, op) in ops.iter().enumerate() {
            if let Some(why) = foreign_outcome(history, op) {
                return Err(format!(
                    "participant {who} operation {at} is a {:?} that returned {:?}, {why}",
                    op.call, op.outcome
                ));
            }
        }
    }
    Ok(())
}

// ─────────────────────────────── The JSON form ───────────────────────────────

/// The version of the JSON form this module reads and writes. A reader that
/// meets another refuses the file instead of guessing at it.
pub const HISTORY_FORMAT_VERSION: u64 = 1;

/// The document as it sits in a file. Unknown fields are refused, so a field
/// a writer adds that this reader would drop is an error and not a silent
/// loss of what the writer meant.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryDocument {
    version: u64,
    capacity: usize,
    refusal: RefusalWire,
    /// What a push that meets the queue full does. Absent means `refuse`, so a
    /// document written before the field existed reads the same.
    #[serde(default, skip_serializing_if = "OnFullWire::is_refuse")]
    on_full: OnFullWire,
    /// Whether the queue declares a close. Absent means it does not.
    #[serde(default, skip_serializing_if = "is_false")]
    closable: bool,
    /// When a pop may answer empty. Absent means `exact`, the sequential
    /// queue's rule, so a document written before the field existed reads the
    /// same.
    #[serde(default, skip_serializing_if = "EmptyPopsWire::is_exact")]
    empty_pops: EmptyPopsWire,
    participants: Vec<Vec<OperationWire>>,
    /// What a drain after the run handed back, oldest first. Absent when the
    /// run did not drain the queue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drained: Option<Vec<u64>>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Serialize, Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "kebab-case")]
enum OnFullWire {
    #[default]
    Refuse,
    DropNewest,
    EvictOldest,
}

impl OnFullWire {
    fn is_refuse(&self) -> bool {
        matches!(self, OnFullWire::Refuse)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "kebab-case")]
enum EmptyPopsWire {
    #[default]
    Exact,
    WhileAPushIsInFlight,
}

impl EmptyPopsWire {
    fn is_exact(&self) -> bool {
        matches!(self, EmptyPopsWire::Exact)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(rename_all = "kebab-case")]
enum RefusalWire {
    AtCapacity,
    WhileSlotsAreHeld,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum CallWire {
    Push,
    Pop,
    Close,
    Lost,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum OutcomeWire {
    Pushed,
    Full,
    Dropped,
    Evicted,
    Closed,
    Popped,
    Empty,
    Done,
    Lost,
}

/// One operation. `value` is the value pushed (a push), the value returned (a
/// pop that popped) or the count read (a read of the loss count), and is
/// absent from every other pop and from a close. `evicted` is the oldest
/// element an evicting push handed back, and is written by an eviction alone.
#[derive(Serialize, Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct OperationWire {
    call: CallWire,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    value: Option<u64>,
    outcome: OutcomeWire,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evicted: Option<u64>,
    invoked: u64,
    returned: u64,
}

impl History {
    /// Read a history from its JSON form.
    ///
    /// Refuses a document that is not JSON, names another version, has a field
    /// this format does not, or states an operation that cannot be one: a push
    /// without its value, a pop that popped without its value, a pop that
    /// found the queue empty or closed and names one, an eviction without the
    /// element it evicted, a read of the loss count without the count, or a
    /// call paired with an outcome another call has. What this checks is the
    /// shape; whether the times are those of a run, and whether the queue's
    /// policy and close allow each outcome, is [`check`]'s `Malformed`.
    pub fn from_json(text: &str) -> Result<History, HistoryError> {
        let document: HistoryDocument = serde_json::from_str(text)
            .map_err(|e| HistoryError(format!("not a queue history: {e}")))?;
        if document.version != HISTORY_FORMAT_VERSION {
            return Err(HistoryError(format!(
                "version {} is not the version this reader reads ({HISTORY_FORMAT_VERSION})",
                document.version
            )));
        }
        let mut participants = Vec::with_capacity(document.participants.len());
        for (who, operations) in document.participants.iter().enumerate() {
            let mut observed = Vec::with_capacity(operations.len());
            for (at, operation) in operations.iter().enumerate() {
                let place = format!("participants[{who}][{at}]");
                observed.push(operation.observed(&place)?);
            }
            participants.push(observed);
        }
        Ok(History {
            capacity: document.capacity,
            refusal: match document.refusal {
                RefusalWire::AtCapacity => Refusal::AtCapacity,
                RefusalWire::WhileSlotsAreHeld => Refusal::WhileSlotsAreHeld,
            },
            on_full: match document.on_full {
                OnFullWire::Refuse => OnFull::Refuse,
                OnFullWire::DropNewest => OnFull::DropNewest,
                OnFullWire::EvictOldest => OnFull::EvictOldest,
            },
            closable: document.closable,
            empty_pops: match document.empty_pops {
                EmptyPopsWire::Exact => EmptyPops::Exact,
                EmptyPopsWire::WhileAPushIsInFlight => EmptyPops::WhileAPushIsInFlight,
            },
            participants,
            drained: document.drained,
        })
    }

    /// Write the history in its JSON form, as [`History::from_json`] reads it.
    pub fn to_json(&self) -> String {
        let document = HistoryDocument {
            version: HISTORY_FORMAT_VERSION,
            capacity: self.capacity,
            refusal: match self.refusal {
                Refusal::AtCapacity => RefusalWire::AtCapacity,
                Refusal::WhileSlotsAreHeld => RefusalWire::WhileSlotsAreHeld,
            },
            on_full: match self.on_full {
                OnFull::Refuse => OnFullWire::Refuse,
                OnFull::DropNewest => OnFullWire::DropNewest,
                OnFull::EvictOldest => OnFullWire::EvictOldest,
            },
            closable: self.closable,
            empty_pops: match self.empty_pops {
                EmptyPops::Exact => EmptyPopsWire::Exact,
                EmptyPops::WhileAPushIsInFlight => EmptyPopsWire::WhileAPushIsInFlight,
            },
            participants: self
                .participants
                .iter()
                .map(|operations| operations.iter().map(OperationWire::of).collect())
                .collect(),
            drained: self.drained.clone(),
        };
        serde_json::to_string_pretty(&document).expect("a history serialises")
    }
}

impl OperationWire {
    fn of(operation: &Operation) -> OperationWire {
        let (call, pushed) = match operation.call {
            Call::Push(value) => (CallWire::Push, Some(value)),
            Call::Pop => (CallWire::Pop, None),
            Call::Close => (CallWire::Close, None),
            Call::Lost => (CallWire::Lost, None),
        };
        let (outcome, answered, evicted) = match operation.outcome {
            Outcome::Pushed => (OutcomeWire::Pushed, None, None),
            Outcome::Full => (OutcomeWire::Full, None, None),
            Outcome::Dropped => (OutcomeWire::Dropped, None, None),
            Outcome::Evicted(oldest) => (OutcomeWire::Evicted, None, Some(oldest)),
            Outcome::Closed => (OutcomeWire::Closed, None, None),
            Outcome::Popped(value) => (OutcomeWire::Popped, Some(value), None),
            Outcome::Empty => (OutcomeWire::Empty, None, None),
            Outcome::Done => (OutcomeWire::Done, None, None),
            Outcome::Lost(count) => (OutcomeWire::Lost, Some(count), None),
        };
        OperationWire {
            call,
            value: pushed.or(answered),
            outcome,
            evicted,
            invoked: operation.invoked,
            returned: operation.returned,
        }
    }

    fn observed(&self, place: &str) -> Result<Operation, HistoryError> {
        let refuse = |reason: &str| HistoryError(format!("{place}: {reason}"));
        if self.evicted.is_some() && self.outcome != OutcomeWire::Evicted {
            return Err(refuse("only an eviction names the element it evicted"));
        }
        use CallWire as C;
        use OutcomeWire as O;
        let (call, outcome) = match (self.call, self.outcome, self.value) {
            (C::Push, O::Pushed | O::Full | O::Dropped | O::Evicted | O::Closed, None) => {
                return Err(refuse("a push names the value it pushed"));
            }
            (C::Push, O::Pushed, Some(value)) => (Call::Push(value), Outcome::Pushed),
            (C::Push, O::Full, Some(value)) => (Call::Push(value), Outcome::Full),
            (C::Push, O::Dropped, Some(value)) => (Call::Push(value), Outcome::Dropped),
            (C::Push, O::Evicted, Some(value)) => match self.evicted {
                Some(oldest) => (Call::Push(value), Outcome::Evicted(oldest)),
                None => return Err(refuse("an eviction names the element it evicted")),
            },
            (C::Push, O::Closed, Some(value)) => (Call::Push(value), Outcome::Closed),
            (C::Push, O::Popped | O::Empty | O::Done | O::Lost, _) => {
                return Err(refuse(
                    "a push is pushed, full, dropped, evicted or closed, not popped, empty, done \
                     or lost",
                ));
            }
            (C::Pop, O::Popped, Some(value)) => (Call::Pop, Outcome::Popped(value)),
            (C::Pop, O::Popped, None) => {
                return Err(refuse("a pop that popped names the value it returned"));
            }
            (C::Pop, O::Empty, None) => (Call::Pop, Outcome::Empty),
            (C::Pop, O::Empty, Some(_)) => {
                return Err(refuse("a pop that found the queue empty names no value"));
            }
            (C::Pop, O::Closed, None) => (Call::Pop, Outcome::Closed),
            (C::Pop, O::Closed, Some(_)) => {
                return Err(refuse("a pop that found the queue closed names no value"));
            }
            (C::Pop, O::Pushed | O::Full | O::Dropped | O::Evicted | O::Done | O::Lost, _) => {
                return Err(refuse(
                    "a pop is popped, empty or closed, not pushed, full, dropped, evicted, done \
                     or lost",
                ));
            }
            (C::Close, O::Done, None) => (Call::Close, Outcome::Done),
            (C::Close, O::Done, Some(_)) => return Err(refuse("a close names no value")),
            (C::Close, _, _) => return Err(refuse("a close is done, and answers nothing else")),
            (C::Lost, O::Lost, Some(count)) => (Call::Lost, Outcome::Lost(count)),
            (C::Lost, O::Lost, None) => {
                return Err(refuse("a read of the loss count names the count it read"));
            }
            (C::Lost, _, _) => {
                return Err(refuse(
                    "a read of the loss count answers lost, and nothing else",
                ));
            }
        };
        Ok(Operation {
            call,
            outcome,
            invoked: self.invoked,
            returned: self.returned,
        })
    }
}
