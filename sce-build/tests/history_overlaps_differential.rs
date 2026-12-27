// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The queue's and the inbox's history checkers held equal to their definition
//! where an answer turns on which operations overlap.
//!
//! A refused push, an empty pop and a post refused as full are judged by the
//! operations of other participants that overlap them. The checkers find those
//! by bisection. Each reference below is the sequential object written out
//! again, with every such question answered by a look at every operation, and
//! the two are compared on generated histories: runs of the object, which are
//! linearizable by construction, and the same runs after one change, many of
//! which are not. Among them are operations that end at the instant another
//! begins, and operations that never returned.
//!
//! The form of a history has no operation without a return: `returned` is
//! required, and a run that ends with one under way can write it only as the
//! end of the clock, which is how it is generated here.
//!
//! A bisection needs the operations of a participant in order and apart. The
//! checkers hold a history to that before they ask any other question of it
//! (`history_common::check_clock` for the queue, `check_run_clock` for the
//! inbox), and the last test here is that such a history is answered as
//! malformed.
//!
//! Everything is deterministic: one seeded generator and no clock.

use std::collections::{HashSet, VecDeque};

use sce_build::history_common::{Timed, Verdict};
use sce_build::{inbox_history as inbox, queue_history as queue};

/// SplitMix64: a whole run is the seed it starts from.
struct Rng(u64);

impl Rng {
    /// A number in `0..bound`; the bound is not zero.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % bound
    }

    fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        self.below(denominator) < numerator
    }

    fn index(&mut self, len: usize) -> usize {
        self.below(len as u64) as usize
    }
}

/// One operation of a run before it is given anything to do.
#[derive(Debug, Clone, Copy)]
struct Slot {
    who: usize,
    invoked: u64,
    returned: u64,
}

impl Timed for Slot {
    fn invoked(&self) -> u64 {
        self.invoked
    }

    fn returned(&self) -> u64 {
        self.returned
    }
}

/// The operations of a run in the order they take effect. Operation `step`
/// takes effect at `100 + 4 * step`, inside its interval, and a participant's
/// own intervals are pulled apart between their instants, so an operation that
/// returned before another was invoked took effect before it. In some runs a
/// participant's last operation never returns.
fn slots(rng: &mut Rng, participants: usize, operations: usize) -> Vec<Slot> {
    const SPREAD: u64 = 14;
    let effect = |step: usize| 100 + 4 * step as u64;
    let mut slots: Vec<Slot> = (0..operations)
        .map(|step| Slot {
            who: rng.index(participants),
            invoked: effect(step) - rng.below(SPREAD + 1),
            returned: effect(step) + 1 + rng.below(SPREAD),
        })
        .collect();
    for who in 0..participants {
        let own: Vec<usize> = (0..operations).filter(|&at| slots[at].who == who).collect();
        for pair in own.windows(2) {
            let limit = (effect(pair[0]) + effect(pair[1])) / 2;
            slots[pair[0]].returned = slots[pair[0]].returned.min(limit);
            slots[pair[1]].invoked = slots[pair[1]].invoked.max(limit + 1);
        }
        if let Some(&last) = own.last() {
            if rng.chance(1, 4) {
                slots[last].returned = u64::MAX;
            }
        }
    }
    slots
}

/// Whether two operations overlap. One that returned at the instant the other
/// was invoked does not.
fn overlap(a: &impl Timed, b: &impl Timed) -> bool {
    a.invoked() < b.returned() && b.invoked() < a.returned()
}

/// Whether no operation still to be placed returned before `op` was invoked.
fn may_come<T: Timed>(participants: &[Vec<T>], frontier: &[usize], op: &T) -> bool {
    participants
        .iter()
        .zip(frontier)
        .flat_map(|(ops, &placed)| &ops[placed..])
        .all(|other| other.returned() > op.invoked())
}

/// What the generated histories were like, so that a generator that stopped
/// writing the cases this file is about fails instead of passing.
#[derive(Debug, Default)]
struct Written {
    linearizable: usize,
    not_linearizable: usize,
    /// Another participant's operation returned at the instant one was invoked.
    touching: usize,
    never_returned: usize,
    /// The answer would be another if nothing were known of the overlaps.
    decided_by_overlaps: usize,
}

impl Written {
    fn record<T: Timed>(&mut self, participants: &[Vec<T>], answer: bool, blind: bool) {
        if answer {
            self.linearizable += 1;
        } else {
            self.not_linearizable += 1;
        }
        let ops = || participants.iter().flatten();
        self.touching += usize::from(ops().any(|a| ops().any(|b| a.returned() == b.invoked())));
        self.never_returned += usize::from(ops().any(|op| op.returned() == u64::MAX));
        self.decided_by_overlaps += usize::from(answer != blind);
    }

    fn assert_each_case_was_written(&self) {
        for count in [
            self.linearizable,
            self.not_linearizable,
            self.touching,
            self.never_returned,
            self.decided_by_overlaps,
        ] {
            assert!(count >= 100, "{self:?}");
        }
    }
}

fn answer(verdict: &Verdict) -> bool {
    match verdict {
        Verdict::Linearizable => true,
        Verdict::NotLinearizable { .. } => false,
        Verdict::Malformed(why) => panic!("a generated history can be a run: {why}"),
    }
}

// ───────────────────────────────── the queue ─────────────────────────────────

/// Whether `history`, of a queue that refuses a push when full and is never
/// closed, is linearizable, by the definition.
fn queue_by_definition(history: &queue::History) -> bool {
    let everyone = || history.participants.iter().flatten();
    let excused = |op: &queue::Operation| {
        history.empty_pops == queue::EmptyPops::WhileAPushIsInFlight
            && op.outcome == queue::Outcome::Empty
            && everyone().any(|o| matches!(o.call, queue::Call::Push(_)) && overlap(o, op))
    };
    let participants: Vec<Vec<queue::Operation>> = history
        .participants
        .iter()
        .map(|ops| ops.iter().filter(|op| !excused(op)).copied().collect())
        .collect();
    let slots_held = |who: usize, op: &queue::Operation| match history.refusal {
        queue::Refusal::AtCapacity => 0,
        queue::Refusal::WhileSlotsAreHeld => participants
            .iter()
            .enumerate()
            .filter(|(other, ops)| *other != who && ops.iter().any(|o| overlap(o, op)))
            .count(),
    };

    let start = (vec![0_usize; participants.len()], VecDeque::new());
    let mut seen = HashSet::from([start.clone()]);
    let mut open = vec![start];
    while let Some((frontier, held)) = open.pop() {
        if frontier
            .iter()
            .zip(&participants)
            .all(|(placed, ops)| *placed == ops.len())
        {
            return true;
        }
        for (who, ops) in participants.iter().enumerate() {
            let Some(op) = ops.get(frontier[who]) else {
                continue;
            };
            if !may_come(&participants, &frontier, op) {
                continue;
            }
            let mut held = held.clone();
            let room = held.len() < history.capacity;
            let agrees = match (op.call, op.outcome) {
                (queue::Call::Push(value), queue::Outcome::Pushed) => {
                    held.push_back(value);
                    room
                }
                (queue::Call::Push(_), queue::Outcome::Full) => {
                    held.len() + slots_held(who, op) >= history.capacity
                }
                (queue::Call::Pop, queue::Outcome::Popped(value)) => {
                    held.pop_front() == Some(value)
                }
                (queue::Call::Pop, queue::Outcome::Empty) => held.is_empty(),
                other => panic!("the generator writes no {other:?}"),
            };
            if !agrees {
                continue;
            }
            let mut frontier = frontier.clone();
            frontier[who] += 1;
            if seen.insert((frontier.clone(), held.clone())) {
                open.push((frontier, held));
            }
        }
    }
    false
}

/// A run of a queue: each operation answered as the queue may answer it at the
/// instant it takes effect.
fn queue_run(rng: &mut Rng) -> queue::History {
    let participants = 3;
    let slots = slots(rng, participants, 10);
    let pushes: Vec<bool> = slots.iter().map(|_| rng.chance(3, 5)).collect();
    let capacity = 1 + rng.index(3);
    let refusal = if rng.chance(1, 5) {
        queue::Refusal::AtCapacity
    } else {
        queue::Refusal::WhileSlotsAreHeld
    };
    let empty_pops = if rng.chance(1, 2) {
        queue::EmptyPops::Exact
    } else {
        queue::EmptyPops::WhileAPushIsInFlight
    };
    let mut held: VecDeque<u64> = VecDeque::new();
    let mut lists = vec![Vec::new(); participants];
    for (step, slot) in slots.iter().enumerate() {
        let beside_a_push = |who: usize| {
            slots
                .iter()
                .zip(&pushes)
                .any(|(other, push)| *push && other.who == who && overlap(other, slot))
        };
        // The participants whose push is under way hold a slot each at the
        // least; the ones whose pop is may, and are left to the reference.
        let holding = match refusal {
            queue::Refusal::AtCapacity => 0,
            queue::Refusal::WhileSlotsAreHeld => (0..participants)
                .filter(|&who| who != slot.who && beside_a_push(who))
                .count(),
        };
        let (call, outcome) = if pushes[step] {
            let value = step as u64 + 1;
            let may_refuse = held.len() + holding >= capacity;
            let outcome = if held.len() == capacity || (may_refuse && rng.chance(2, 3)) {
                queue::Outcome::Full
            } else {
                held.push_back(value);
                queue::Outcome::Pushed
            };
            (queue::Call::Push(value), outcome)
        } else {
            let excused = empty_pops == queue::EmptyPops::WhileAPushIsInFlight
                && (0..participants).any(beside_a_push);
            let outcome = if excused && rng.chance(1, 2) {
                queue::Outcome::Empty
            } else {
                held.pop_front()
                    .map_or(queue::Outcome::Empty, queue::Outcome::Popped)
            };
            (queue::Call::Pop, outcome)
        };
        lists[slot.who].push(queue::Operation {
            call,
            outcome,
            invoked: slot.invoked,
            returned: slot.returned,
        });
    }
    queue::History {
        capacity,
        refusal,
        on_full: queue::OnFull::Refuse,
        closable: false,
        empty_pops,
        participants: lists,
        drained: None,
    }
}

/// An interval made as short as one tick at either end. It stays inside what it
/// was, so its participant's operations stay in order and apart.
fn shortened(rng: &mut Rng, invoked: &mut u64, returned: &mut u64) {
    if rng.chance(1, 2) {
        *returned = *invoked + 1;
    } else {
        *invoked = *returned - 1;
    }
}

/// One operation shortened, or answered as it was not.
fn change_the_queue_run(rng: &mut Rng, history: &mut queue::History) {
    let who = rng.index(history.participants.len());
    let ops = &mut history.participants[who];
    if ops.is_empty() {
        return;
    }
    let at = rng.index(ops.len());
    let op = &mut ops[at];
    if rng.chance(1, 2) {
        shortened(rng, &mut op.invoked, &mut op.returned);
        return;
    }
    op.outcome = match op.outcome {
        queue::Outcome::Pushed => queue::Outcome::Full,
        queue::Outcome::Full => queue::Outcome::Pushed,
        queue::Outcome::Popped(_) => queue::Outcome::Empty,
        queue::Outcome::Empty => queue::Outcome::Popped(1),
        other => panic!("the generator writes no {other:?}"),
    };
}

#[test]
fn a_queue_history_is_judged_as_a_look_at_every_operation_judges_it() {
    let mut written = Written::default();
    for seed in 0..4_000 {
        let mut rng = Rng(seed);
        let mut history = queue_run(&mut rng);
        assert!(
            queue_by_definition(&history),
            "seed {seed}: a run of the queue is linearizable: {history:?}"
        );
        for changes in 0..3 {
            if changes > 0 {
                change_the_queue_run(&mut rng, &mut history);
            }
            let expected = queue_by_definition(&history);
            assert_eq!(
                answer(&queue::check(&history)),
                expected,
                "seed {seed}, {changes} changes: {history:?}"
            );
            let blind = queue_by_definition(&queue::History {
                refusal: queue::Refusal::AtCapacity,
                empty_pops: queue::EmptyPops::Exact,
                ..history.clone()
            });
            written.record(&history.participants, expected, blind);
        }
    }
    written.assert_each_case_was_written();
}

/// A participant that retries a refused push beside one that is stopped
/// inside its own: the queue holds one of two elements throughout, so every
/// refusal needs the stopped one's slot. The last is refused when that push
/// returned at the instant it was invoked, and allowed one tick later.
#[test]
fn a_push_refused_after_the_one_beside_it_returned_is_not_linearizable() {
    const REFUSALS: u64 = 400;
    let last_invoked = 10 + 2 * REFUSALS;
    let run = |stopped_returned: u64| {
        let push = |value, outcome, invoked, returned| queue::Operation {
            call: queue::Call::Push(value),
            outcome,
            invoked,
            returned,
        };
        let mut retries = vec![push(1, queue::Outcome::Pushed, 1, 2)];
        for retry in 0..=REFUSALS {
            let invoked = 10 + 2 * retry;
            retries.push(push(2, queue::Outcome::Full, invoked, invoked + 1));
        }
        let stopped = vec![push(3, queue::Outcome::Full, 5, stopped_returned)];
        let history = queue::History {
            capacity: 2,
            refusal: queue::Refusal::WhileSlotsAreHeld,
            on_full: queue::OnFull::Refuse,
            closable: false,
            empty_pops: queue::EmptyPops::Exact,
            participants: vec![retries, stopped],
            drained: None,
        };
        let judged = answer(&queue::check(&history));
        assert_eq!(judged, queue_by_definition(&history));
        judged
    };
    assert!(run(u64::MAX), "the push beside them never returned");
    assert!(run(last_invoked + 1), "the last refusal overlaps it");
    assert!(!run(last_invoked), "nothing overlaps the last refusal");
}

// ───────────────────────────────── the inbox ─────────────────────────────────

/// The sessions of a generated tree, each its own place.
const SESSIONS: usize = 2;

/// An operation of an inbox history, whoever made it.
#[derive(Debug, Clone, Copy)]
enum Step {
    Owner(inbox::OwnerOperation),
    Post(inbox::Post),
}

impl Timed for Step {
    fn invoked(&self) -> u64 {
        match self {
            Step::Owner(op) => op.invoked,
            Step::Post(post) => post.invoked,
        }
    }

    fn returned(&self) -> u64 {
        match self {
            Step::Owner(op) => op.returned,
            Step::Post(post) => post.returned,
        }
    }
}

/// The owner's operations and each poster's, as the reference counts them.
fn steps(history: &inbox::History) -> Vec<Vec<Step>> {
    let owner = history.owner.iter().copied().map(Step::Owner).collect();
    let posters = history
        .posters
        .iter()
        .map(|posts| posts.iter().copied().map(Step::Post).collect());
    std::iter::once(owner).chain(posters).collect()
}

/// A place in the reference's search of an inbox history.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Reached {
    frontier: Vec<usize>,
    waiting: [VecDeque<u64>; SESSIONS],
    ended: [bool; SESSIONS],
}

/// Whether `history`, whose posts name only sessions of the tree and whose
/// own events are distinct, is linearizable, by the definition. Without
/// `under_way` a post is full only when its session's inbox is.
fn inbox_by_definition(history: &inbox::History, ending: inbox::Ending, under_way: bool) -> bool {
    let participants = steps(history);
    let start = Reached {
        frontier: vec![0; participants.len()],
        waiting: Default::default(),
        ended: [false; SESSIONS],
    };
    let mut seen = HashSet::from([start.clone()]);
    let mut open = vec![start];
    while let Some(state) = open.pop() {
        let all_placed = state
            .frontier
            .iter()
            .zip(&participants)
            .all(|(placed, ops)| *placed == ops.len());
        let left = state.waiting.iter().any(|held| !held.is_empty());
        if all_placed && (ending == inbox::Ending::CutShort || !left) {
            return true;
        }
        for (who, ops) in participants.iter().enumerate() {
            let Some(step) = ops.get(state.frontier[who]) else {
                continue;
            };
            if !may_come(&participants, &state.frontier, step) {
                continue;
            }
            let mut next = state.clone();
            next.frontier[who] += 1;
            let agrees = match step {
                Step::Post(post) => {
                    let session = post.session as usize;
                    let ended = state.ended[session];
                    let closed = ended && history.closes;
                    match post.outcome {
                        inbox::Delivery::Taken => {
                            next.waiting[session].push_back(post.input);
                            !closed
                        }
                        inbox::Delivery::Refused(inbox::Refusal::Ended) => closed,
                        inbox::Delivery::Refused(inbox::Refusal::Unknown) => {
                            ended && post.door == inbox::Door::Addressed
                        }
                        inbox::Delivery::Refused(inbox::Refusal::Full) => {
                            let others = participants
                                .iter()
                                .zip(&state.frontier)
                                .enumerate()
                                .filter(|(other, _)| under_way && *other != who)
                                .flat_map(|(_, (ops, &placed))| &ops[placed..])
                                .filter(|other| match other {
                                    Step::Post(other) => {
                                        other.session == post.session
                                            && other.invoked < post.returned
                                    }
                                    Step::Owner(_) => false,
                                })
                                .count();
                            let holds = (state.waiting[session].len() + others) as u64;
                            !closed && history.capacity.is_some_and(|capacity| holds >= capacity)
                        }
                    }
                }
                Step::Owner(op) => match op.call {
                    inbox::OwnerCall::Enqueue {
                        session,
                        item,
                        source: inbox::Source::Posted,
                    } => next.waiting[session as usize].pop_front() == Some(item),
                    inbox::OwnerCall::Enqueue {
                        session,
                        source: inbox::Source::Own,
                        ..
                    } => {
                        let session = session as usize;
                        !state.ended[session] && state.waiting[session].is_empty()
                    }
                    inbox::OwnerCall::End { session } => {
                        next.ended[session as usize] = true;
                        !state.ended[session as usize]
                    }
                },
            };
            if agrees && seen.insert(next.clone()) {
                open.push(next);
            }
        }
    }
    false
}

/// What the owner does next, or nothing when every session has ended and holds
/// nothing.
fn owner_call(
    rng: &mut Rng,
    step: usize,
    waiting: &mut [VecDeque<u64>; SESSIONS],
    ended: &mut [bool; SESSIONS],
) -> Option<inbox::OwnerCall> {
    let first = rng.index(SESSIONS);
    for session in [first, 1 - first] {
        let name = session as u64;
        if !ended[session] && rng.chance(1, 6) {
            ended[session] = true;
            return Some(inbox::OwnerCall::End { session: name });
        }
        if let Some(item) = waiting[session].pop_front() {
            return Some(inbox::OwnerCall::Enqueue {
                session: name,
                item,
                source: inbox::Source::Posted,
            });
        }
        if !ended[session] {
            return Some(inbox::OwnerCall::Enqueue {
                session: name,
                item: 1_000 + step as u64,
                source: inbox::Source::Own,
            });
        }
    }
    None
}

/// A run of the inboxes of two sessions, cut short after its last operation.
fn inbox_run(rng: &mut Rng) -> inbox::History {
    let posters = 3;
    let slots = slots(rng, posters + 1, 11);
    let named: Vec<usize> = slots.iter().map(|_| rng.index(SESSIONS)).collect();
    let capacity = 1 + rng.below(3);
    let closes = rng.chance(1, 2);
    let mut waiting: [VecDeque<u64>; SESSIONS] = Default::default();
    let mut ended = [false; SESSIONS];
    let mut owner = Vec::new();
    let mut lists = vec![Vec::new(); posters];
    for (step, slot) in slots.iter().enumerate() {
        if slot.who == 0 {
            if let Some(call) = owner_call(rng, step, &mut waiting, &mut ended) {
                owner.push(inbox::OwnerOperation {
                    call,
                    invoked: slot.invoked,
                    returned: slot.returned,
                });
            }
            continue;
        }
        let session = named[step];
        let input = step as u64 + 1;
        let door = if rng.chance(1, 2) {
            inbox::Door::Addressed
        } else {
            inbox::Door::Handle
        };
        let under_way = (step + 1..slots.len())
            .filter(|&later| {
                let other = slots[later];
                other.who != 0
                    && other.who != slot.who
                    && named[later] == session
                    && other.invoked < slot.returned
            })
            .count();
        let may_refuse = (waiting[session].len() + under_way) as u64 >= capacity;
        let gone = ended[session] && door == inbox::Door::Addressed;
        let outcome = if ended[session] && closes {
            inbox::Delivery::Refused(inbox::Refusal::Ended)
        } else if gone && rng.chance(1, 2) {
            inbox::Delivery::Refused(inbox::Refusal::Unknown)
        } else if may_refuse && rng.chance(2, 3) {
            inbox::Delivery::Refused(inbox::Refusal::Full)
        } else {
            waiting[session].push_back(input);
            inbox::Delivery::Taken
        };
        lists[slot.who - 1].push(inbox::Post {
            session: session as u64,
            input,
            door,
            outcome,
            invoked: slot.invoked,
            returned: slot.returned,
        });
    }
    inbox::History {
        sessions: (0..SESSIONS as u64).collect(),
        closes,
        capacity: Some(capacity),
        owner,
        posters: lists,
    }
}

/// One post shortened, or answered as it was not, or an operation the owner
/// made left out.
fn change_the_inbox_run(rng: &mut Rng, history: &mut inbox::History) {
    if !history.owner.is_empty() && rng.chance(1, 6) {
        let at = rng.index(history.owner.len());
        history.owner.remove(at);
        return;
    }
    let who = rng.index(history.posters.len());
    let posts = &mut history.posters[who];
    if posts.is_empty() {
        return;
    }
    let at = rng.index(posts.len());
    let post = &mut posts[at];
    if rng.chance(1, 2) {
        shortened(rng, &mut post.invoked, &mut post.returned);
        return;
    }
    post.outcome = match post.outcome {
        inbox::Delivery::Taken => inbox::Delivery::Refused(inbox::Refusal::Full),
        inbox::Delivery::Refused(_) => inbox::Delivery::Taken,
    };
}

#[test]
fn an_inbox_history_is_judged_as_a_look_at_every_operation_judges_it() {
    let mut written = Written::default();
    for seed in 0..4_000 {
        let mut rng = Rng(seed);
        let mut history = inbox_run(&mut rng);
        assert!(
            inbox_by_definition(&history, inbox::Ending::CutShort, true),
            "seed {seed}: a run of the inboxes is linearizable: {history:?}"
        );
        for changes in 0..3 {
            if changes > 0 {
                change_the_inbox_run(&mut rng, &mut history);
            }
            for ending in [inbox::Ending::CutShort, inbox::Ending::Whole] {
                let expected = inbox_by_definition(&history, ending, true);
                assert_eq!(
                    answer(&inbox::check_ending(&history, ending)),
                    expected,
                    "seed {seed}, {changes} changes, {ending:?}: {history:?}"
                );
                let blind = inbox_by_definition(&history, ending, false);
                written.record(&steps(&history), expected, blind);
            }
        }
    }
    written.assert_each_case_was_written();
}

/// A poster that retries a post refused as full beside one that is stopped
/// inside its own: the inbox of one holds nothing throughout, so every refusal
/// needs the stopped post under way. The first is refused when that post was
/// invoked at the instant it returned, and allowed one tick earlier.
#[test]
fn a_post_refused_as_full_before_the_one_beside_it_began_is_not_linearizable() {
    const REFUSALS: u64 = 400;
    let run = |stopped_invoked: u64| {
        let post = |input, outcome, invoked, returned| inbox::Post {
            session: 0,
            input,
            door: inbox::Door::Handle,
            outcome,
            invoked,
            returned,
        };
        let full = inbox::Delivery::Refused(inbox::Refusal::Full);
        let retries = (0..REFUSALS)
            .map(|retry| post(2 + retry, full, 10 + 3 * retry, 12 + 3 * retry))
            .collect();
        let stopped = vec![post(1, inbox::Delivery::Taken, stopped_invoked, u64::MAX)];
        let history = inbox::History {
            sessions: vec![0],
            closes: false,
            capacity: Some(1),
            owner: Vec::new(),
            posters: vec![retries, stopped],
        };
        let judged = answer(&inbox::check_ending(&history, inbox::Ending::CutShort));
        let expected = inbox_by_definition(&history, inbox::Ending::CutShort, true);
        assert_eq!(judged, expected);
        judged
    };
    assert!(run(11), "the first refusal overlaps the post beside it");
    assert!(!run(12), "nothing overlaps the first refusal");
}

// ─────────────────────────── what the bisection needs ────────────────────────

/// A participant's operations that overlap, that touch at one instant or that
/// are out of order are answered as malformed, whatever they answered.
#[test]
fn a_participant_whose_operations_are_not_in_order_and_apart_is_malformed() {
    let judged = |intervals: [(u64, u64); 2]| {
        let ops = intervals.map(|(invoked, returned)| queue::Operation {
            call: queue::Call::Push(1),
            outcome: queue::Outcome::Pushed,
            invoked,
            returned,
        });
        let queue = queue::check(&queue::History {
            capacity: 2,
            refusal: queue::Refusal::WhileSlotsAreHeld,
            on_full: queue::OnFull::Refuse,
            closable: false,
            empty_pops: queue::EmptyPops::WhileAPushIsInFlight,
            participants: vec![Vec::new(), ops.to_vec()],
            drained: None,
        });
        let mut input = 0;
        let posts = intervals.map(|(invoked, returned)| {
            input += 1;
            inbox::Post {
                session: 0,
                input,
                door: inbox::Door::Handle,
                outcome: inbox::Delivery::Taken,
                invoked,
                returned,
            }
        });
        let inbox = inbox::check_ending(
            &inbox::History {
                sessions: vec![0],
                closes: false,
                capacity: Some(1),
                owner: Vec::new(),
                posters: vec![posts.to_vec()],
            },
            inbox::Ending::CutShort,
        );
        [queue, inbox]
    };
    for verdict in judged([(1, 2), (3, 4)]) {
        assert!(answer(&verdict), "{verdict:?}");
    }
    for intervals in [
        [(1, 4), (3, 6)],
        [(1, 2), (2, 3)],
        [(5, 6), (1, 2)],
        [(1, u64::MAX), (3, 4)],
    ] {
        for verdict in judged(intervals) {
            assert!(
                matches!(verdict, Verdict::Malformed(_)),
                "{intervals:?}: {verdict:?}"
            );
        }
    }
}
