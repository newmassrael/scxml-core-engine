// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a crowd of the to-do list costs: the envelopes its network carries for each change, and
// what the world it runs in keeps of them.
//
// A change on a causal route (docs/adr/0085, section 3.2) is sent once to every other member of
// the view, and the layer below the list repairs a member that lacks it by the anti-entropy
// summary, `causalVector`: every member sends its vector to the group on a period, each vector
// names one repair partner, and only that partner answers it, with every change of its log the
// vector lacks, sent to the vector's sender alone (section 3.4, pull anti-entropy with a named
// partner). What that rule lets a change cost is a function of the view's size, and these tests
// hold a crowd to it, so that a layer that repairs more than the rule says turns them red
// whatever time a run takes. They hold the world to what
// it keeps by what it is asked for, not by a number of bytes: no line of its traffic unless a
// test asks for the record, and one entry of the list's oracle for each change made, however
// many times the network carried it.

mod common;

use common::crowd::*;
use common::*;
use sce_forge_runtime::codec::SceCursor;
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_world::{Event, Fate, Monitor, Outcome, World};

/// How long a change takes to reach every member and every member's answer to come back, well
/// inside a vector's period: twice the latency and more.
const SETTLE_MS: i64 = 4 * LATENCY_MS;

/// The members: enough that a cost growing with the square of the view stands apart from one
/// growing with the view, few enough that a debug build runs the crowd in moments.
const MEMBERS: usize = 16;

/// The changes made, one after another.
const CHANGES: usize = 12;

/// Every two members are this far apart, over links that keep order, lose nothing and repeat
/// nothing: the schedule of a run is then the one the bound below is worked out for.
const LATENCY_MS: i64 = 5;

/// What the network carried for the list, counted as each envelope was handed to a link: each
/// copy of a change, sent first or again in a repair, and each copy of a vector. Two numbers,
/// however much the network carries.
#[derive(Debug, Default)]
struct Carried {
    changes: usize,
    vectors: usize,
}

impl Monitor for Carried {
    fn observe(&mut self, event: &Event<'_>) {
        if !matches!(event.fate, Fate::Sent { .. }) {
            return;
        }
        let Ok(envelope) = Envelope::decode(&mut SceCursor::new(event.bytes)) else {
            return;
        };
        if envelope.pattern == PatternKind::CausalVector {
            self.vectors += 1;
        } else if envelope.event_type == "record_list.change" {
            self.changes += 1;
        }
    }
}

/// The crowd, at rest, every member joined.
fn crowd_of(names: &[String]) -> World {
    crowd_group_world(1, names, LATENCY_MS, TodoPeer::new, "todo.join", |node| {
        format!(r#"{{"node":"{node}"}}"#)
    })
}

/// The changes, one after another, each by the next member, each made in the instant every
/// member sends its vector, and each left until no layer has work.
fn make_changes(world: &mut World, names: &[String]) {
    for (made, who) in names.iter().cycle().take(CHANGES).enumerate() {
        world.advance_ms(VECTOR_EVERY_MS);
        let id = 1 + u64::try_from(made % 3).expect("a small count");
        let value = i64::try_from(made).expect("a small count");
        todo_set(world, who, id, DUE, value);
        assert_eq!(
            world.run_until_quiet(600_000),
            Outcome::Quiet,
            "change {made}"
        );
    }
}

/// What one change may cost under the repair rule, in this schedule, for a view of `n`
/// (docs/adr/0085, section 3.4, "What it costs"). The change is sent once to each other member:
/// `n - 1`. It is made in the instant every member sends its vector, so the `n - 1` vectors of
/// the others lack it, and they reach every member before the change does, since they were sent
/// first over links that keep order and take the same time: the author is the one member whose
/// log holds the change when they arrive. Each vector names one partner, and only the vectors
/// that name the author are answered, each by one copy to its sender alone: at most `n - 1`. A
/// change costs at most `2(n - 1)` copies of it. The vectors are two rounds of `n(n - 1)`: the
/// one the change was made in, and the one a period later that every member sends while its log
/// still holds the change, after which the change is stable everywhere and no layer has work.
///
/// Red if a member a vector does not name answers it, or answers it to the group: under the rule
/// of section 3.2 the author answers each of the `n - 1` vectors to every other member, `(n -
/// 1)^2` copies and `n(n - 1)` in all, past `2(n - 1)` for every view of more than two. Red too if a layer answers a
/// vector with a change the vector holds, sends its vector more often than its period, or answers
/// a repair with another; and, with the run past its limit, if a change never becomes stable.
#[test]
fn a_change_in_a_crowd_costs_no_more_envelopes_than_the_repair_rule_lets_it() {
    let names = crowd(MEMBERS);
    let mut world = crowd_of(&names);
    let carried = world.watch(Carried::default());
    make_changes(&mut world, &names);

    let n = MEMBERS;
    let (changes, vectors) = {
        let carried = carried.lock();
        (carried.changes, carried.vectors)
    };
    assert!(
        changes >= CHANGES * (n - 1),
        "{changes} copies of {CHANGES} changes: one did not reach every member"
    );
    assert!(
        changes <= CHANGES * 2 * (n - 1),
        "{changes} copies of {CHANGES} changes among {n} members, past the {} the rule allows",
        CHANGES * 2 * (n - 1)
    );
    assert!(
        vectors <= CHANGES * 2 * n * (n - 1),
        "{vectors} vectors for {CHANGES} changes among {n} members, past the {} the rule allows",
        CHANGES * 2 * n * (n - 1)
    );
    for who in &names {
        let layer = world.causal_layer(who, PEOPLE).expect("a layer");
        assert_eq!(
            layer.log_len(),
            0,
            "{who} keeps a change every member holds"
        );
    }
    let list = agreed_todos_among(&mut world, &names);
    assert_eq!(list, todo_oracle(&world));
    assert!(world.host_errors().is_empty());
}

/// Where the network carried the copies of the list's changes: the member each copy was handed
/// to a link for, a copy a link lost not among them.
#[derive(Debug, Default)]
struct CopiesTo {
    to: Vec<String>,
}

impl Monitor for CopiesTo {
    fn observe(&mut self, event: &Event<'_>) {
        if !matches!(event.fate, Fate::Sent { .. }) {
            return;
        }
        let Ok(envelope) = Envelope::decode(&mut SceCursor::new(event.bytes)) else {
            return;
        };
        if envelope.event_type == "record_list.change" {
            self.to.push(event.to.to_string());
        }
    }
}

/// A change one member lost is repaired by one copy, from the partner that member's next vector
/// names, to that member alone (docs/adr/0085, section 3.4). The change is made between two
/// rounds of vectors, on links that lose nothing but the one from its author to the member that
/// loses it, which carries again before the next round; in that round only the member that lost
/// the change sends a vector that lacks it, and every other member holds it. So the network
/// carries `n - 2` copies as the change is sent and one as it is repaired, and one copy reaches
/// that member. Red under the rule of section 3.2, where each of the `n - 1` members that hold
/// the change answers that vector to the group, `(n - 1)^2` copies; red too if the partner
/// answers to the group (`n - 1` copies of one answer), or if a member the vector does not name
/// answers it to its sender (`n - 1` copies reach the member).
#[test]
fn a_change_one_member_lost_is_repaired_by_one_copy_to_that_member_alone() {
    let names = crowd(MEMBERS);
    let mut world = crowd_of(&names);
    let (author, lost) = (&names[0], &names[MEMBERS - 1]);
    // A round of vectors at the end of a period, and nothing in flight after it.
    world.advance_ms(VECTOR_EVERY_MS);
    assert_eq!(world.run_until_quiet(60_000), Outcome::Quiet);
    let copies = world.watch(CopiesTo::default());
    world.degrade(author, lost, 100, 0);
    todo_set(&mut world, author, 1, DUE, 7);
    world.advance_ms(SETTLE_MS);
    world.degrade(author, lost, 0, 0);
    assert_eq!(world.run_until_quiet(600_000), Outcome::Quiet);

    let to = copies.lock().to.clone();
    let n = MEMBERS;
    let reached = to.iter().filter(|member| *member == lost).count();
    assert_eq!(
        reached, 1,
        "{reached} copies of the change reached {lost}, which lost it: {to:?}"
    );
    assert_eq!(
        to.len(),
        n - 1,
        "{} copies of one change among {n} members, where it was sent to {} and repaired once",
        to.len(),
        n - 2
    );
    for who in &names {
        let layer = world.causal_layer(who, PEOPLE).expect("a layer");
        assert_eq!(
            layer.log_len(),
            0,
            "{who} keeps a change every member holds"
        );
    }
    let list = agreed_todos_among(&mut world, &names);
    assert_eq!(list, todo_oracle(&world));
    assert!(world.host_errors().is_empty());
}

/// A crowd's world keeps no line of what its network carried, and the list's oracle keeps one
/// entry for each change made: what the world holds grows with the changes, not with the copies
/// of them the rule above sends. Red if a world keeps its record unasked, or if the oracle's
/// monitor keeps every copy it is shown.
#[test]
fn a_crowds_world_keeps_one_entry_a_change_and_no_line_of_its_traffic() {
    let names = crowd(MEMBERS);
    let mut world = crowd_of(&names);
    let carried = world.watch(Carried::default());
    make_changes(&mut world, &names);

    assert!(
        !world.keeps_record(),
        "a crowd's world keeps every envelope its network carried"
    );
    let carried = carried.lock().changes;
    let kept = world
        .watched::<ChangesSent>()
        .expect("a crowd's world shows its network to the list's oracle")
        .lock()
        .changes()
        .len();
    assert!(
        carried >= CHANGES * (MEMBERS - 1),
        "{carried} copies of {CHANGES} changes"
    );
    assert_eq!(
        kept, CHANGES,
        "the oracle keeps {kept} entries for {CHANGES} changes the network carried {carried} times"
    );
}
