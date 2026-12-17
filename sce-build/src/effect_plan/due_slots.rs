// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The delayed sends of a compiled machine, allocated to slots when the
//! document is generated (docs/adr/0168, "The delayed sends of a compiled
//! machine as slots, and `In()`").
//!
//! A pending send is named by its id and its event, and a name waits from the
//! `<send>` that arms it to the `<cancel>` of its id. Where each may be
//! waiting is a forward analysis over the plan's effects, and two that may
//! wait together have two slots: the allocation of registers by the colouring
//! of their interference graph (Chaitin et al., "Register Allocation via
//! Coloring", Computer Languages 1981). A machine whose sends are allocated
//! keeps one instant for each slot and no queue.
//!
//! An event being taken takes no name away. A host may tell the machine any
//! event of it, the one its timer sends among them, while the timer waits, so
//! only a `<cancel>` ends a wait for certain. A name that may be armed while it
//! waits is therefore not one instant: the runtime's scheduler keeps a second
//! entry and fires both (docs/adr/0132), and the document keeps that scheduler
//! ([`KeptScheduler`]).

use std::collections::{BTreeMap, BTreeSet};

use super::{written, Effect, PlanState};
use crate::document_tables::DocumentTables;
use crate::model::{Action, BlockRole, SCXMLModel, State};
use crate::scheduler_bound::send_key;

/// The most slots a machine has: the rank a slot keeps in the order of arming
/// is one byte.
pub const MOST_SLOTS: usize = u8::MAX as usize;

/// How a machine keeps the delayed sends its content arms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DelayedSends {
    /// Its content arms none.
    None,
    /// Each in a slot of its own or of one it never waits with.
    Slots(DueSlots),
    /// In the runtime's scheduler.
    Scheduler(KeptScheduler),
}

/// The slots of one document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueSlots {
    /// How many there are.
    pub count: usize,
    /// Every name a `<send>` arms, in the order the document arms them.
    pub names: Vec<DueName>,
}

/// One name a `<send>` arms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DueName {
    /// The id it is armed under, written or given by the parser.
    pub id: String,
    /// The event it sends.
    pub event: String,
    /// Its slot.
    pub slot: usize,
    /// The atomic states it may be waiting in while the machine rests there, by
    /// `StateId` in ascending order. No other name of its slot waits in any of
    /// them.
    pub waits_in: Vec<u16>,
}

/// Why a document keeps the runtime's scheduler.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KeptScheduler {
    /// A name may be armed while it is already waiting.
    #[error(
        "the `<send>` of `{event}` under the id `{id}` may be armed while one is still waiting, \
         which is a second entry; a `<cancel>` of the id before it in its block keeps it one"
    )]
    ArmedTwice {
        /// The id.
        id: String,
        /// The event.
        event: String,
    },
    /// An id is known only as the machine runs.
    #[error("a `<cancel sendidexpr>` or a `<send idlocation>` names a send as it runs")]
    ComputedId,
    /// The document invokes, so its delayed events wait with the metadata they
    /// were sent with.
    #[error("the document invokes, and a delayed event keeps the metadata it was sent with")]
    Invokes,
    /// More sends wait together than slots are numbered.
    #[error("{0} sends may wait together, more than the slots a machine numbers")]
    TooMany(usize),
}

impl DelayedSends {
    /// How the machine of `model` keeps its delayed sends, from its plan: the
    /// entry `initial`, each state the machine can be in, and the effects their
    /// candidates take. `invokes` says whether the document invokes.
    pub(super) fn of(
        model: &SCXMLModel,
        tables: &DocumentTables,
        initial: &Effect,
        states: &[PlanState],
        effects: &[Effect],
        invokes: bool,
    ) -> Self {
        let names = match names(model, tables) {
            Ok(names) if names.is_empty() => return Self::None,
            Ok(_) if invokes => return Self::Scheduler(KeptScheduler::Invokes),
            Ok(names) => names,
            Err(kept) => return Self::Scheduler(kept),
        };
        let mut analysis = Analysis {
            model,
            tables,
            names,
            twice: None,
            together: BTreeSet::new(),
        };
        let waiting = analysis.waiting(initial, states, effects);
        if let Some(twice) = analysis.twice {
            let (id, event) = analysis.names.swap_remove(twice);
            return Self::Scheduler(KeptScheduler::ArmedTwice { id, event });
        }
        let slots = analysis.coloured();
        let count = slots.iter().max().map_or(0, |last| last + 1);
        if count > MOST_SLOTS {
            return Self::Scheduler(KeptScheduler::TooMany(count));
        }
        let names = analysis
            .names
            .into_iter()
            .zip(slots)
            .enumerate()
            .map(|(number, ((id, event), slot))| DueName {
                id,
                event,
                slot,
                waits_in: waiting
                    .iter()
                    .filter(|(_, names)| names.contains(&number))
                    .map(|(state, _)| *state)
                    .collect(),
            })
            .collect();
        Self::Slots(DueSlots { count, names })
    }
}

impl DueSlots {
    /// The slots a `<cancel>` of `id` empties, in ascending order: those of
    /// every name of it. None of them holds a name of another id wherever such
    /// a `<cancel>` runs.
    pub fn of_id(&self, id: &str) -> BTreeSet<usize> {
        self.names
            .iter()
            .filter(|name| name.id == id)
            .map(|name| name.slot)
            .collect()
    }
}

/// Every name a delayed `<send>` of `model` arms, once each, in document
/// order: a state's entry, its initial content, its exit and its transitions.
fn names(
    model: &SCXMLModel,
    tables: &DocumentTables,
) -> Result<Vec<(String, String)>, KeptScheduler> {
    let mut names: Vec<(String, String)> = Vec::new();
    let mut computed = false;
    for row in &tables.states {
        let Some(state) = model.states.get(&row.id) else {
            continue;
        };
        let content = state
            .on_entry_blocks
            .iter()
            .flatten()
            .chain(&state.initial_transition_actions)
            .chain(state.on_exit_blocks.iter().flatten())
            .chain(
                state
                    .transitions
                    .iter()
                    .flat_map(|transition| &transition.actions),
            );
        for action in content {
            action.walk(&mut |action| match action.action_type.as_str() {
                "send" if action.delays() => match send_key(action) {
                    Some(id) => {
                        let name = (id.to_string(), action.event.clone());
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    None => computed = true,
                },
                "cancel" => computed |= action.sendid.is_empty(),
                _ => {}
            });
        }
    }
    // A document that arms nothing keeps nothing, whatever it cancels.
    if computed && !names.is_empty() {
        return Err(KeptScheduler::ComputedId);
    }
    Ok(names)
}

/// The names that may be waiting, by their number.
type Waiting = BTreeSet<usize>;

/// The walk of the plan's effects over the names that may be waiting.
struct Analysis<'m> {
    model: &'m SCXMLModel,
    tables: &'m DocumentTables,
    names: Vec<(String, String)>,
    /// The first name met that may be armed while it waits.
    twice: Option<usize>,
    /// Each pair of names that need two slots, the lower number first.
    together: BTreeSet<(usize, usize)>,
}

impl<'m> Analysis<'m> {
    /// What may be waiting while the machine rests in each atomic state it can
    /// reach: the least solution of the plan's flow, whose sets only grow.
    fn waiting(
        &mut self,
        initial: &Effect,
        states: &[PlanState],
        effects: &[Effect],
    ) -> BTreeMap<u16, Waiting> {
        let mut waiting: BTreeMap<u16, Waiting> = BTreeMap::new();
        loop {
            let mut reached: Vec<(u16, Waiting)> =
                vec![(initial.next, self.effect(initial, Waiting::new()))];
            for state in states {
                let Some(before) = waiting.get(&state.state).cloned() else {
                    continue;
                };
                for candidate in state.cells.iter().flat_map(|cell| &cell.candidates) {
                    let effect = &effects[candidate.effect];
                    reached.push((effect.next, self.effect(effect, before.clone())));
                }
            }
            let mut grown = false;
            for (state, names) in reached {
                let known = waiting.len();
                let held = waiting.entry(state).or_default();
                let before = held.len();
                held.extend(names);
                grown |= held.len() != before;
                grown |= waiting.len() != known;
            }
            if !grown {
                break;
            }
        }
        // The exits of a machine stopped where it rests, which are those of a
        // run that ended there too, and what waits there.
        for state in states {
            if let Some(mut names) = waiting.get(&state.state).cloned() {
                self.meet(&names);
                self.exits(&state.stop_exits, &mut names);
            }
        }
        waiting
    }

    /// What may be waiting after `effect`, taken with `waiting` waiting.
    fn effect(&mut self, effect: &Effect, mut waiting: Waiting) -> Waiting {
        self.exits(&effect.exits, &mut waiting);
        if let Some(transition) = effect
            .content
            .and_then(|content| written(self.model, self.tables, content))
        {
            self.block(&transition.actions, &mut waiting);
        }
        for step in &effect.entries {
            let Some(state) = self.state(step.state) else {
                continue;
            };
            for block in &state.on_entry_blocks {
                self.block(block, &mut waiting);
            }
            if step.by_default {
                self.block(&state.initial_transition_actions, &mut waiting);
            }
        }
        waiting
    }

    /// The exits of `states`, in their order.
    fn exits(&mut self, states: &[u16], waiting: &mut Waiting) {
        for &number in states {
            if let Some(state) = self.state(number) {
                for block in &state.on_exit_blocks {
                    self.block(block, waiting);
                }
            }
        }
    }

    /// The written state numbered `number`.
    fn state(&self, number: u16) -> Option<&'m State> {
        let row = self.tables.states.get(usize::from(number))?;
        self.model.states.get(&row.id)
    }

    /// One block of content. Content of the class cannot fail, so every block
    /// runs to its end.
    fn block(&mut self, actions: &[Action], waiting: &mut Waiting) {
        for action in actions {
            match action.action_type.as_str() {
                "send" if action.delays() => {
                    let armed = send_key(action).and_then(|id| {
                        self.names
                            .iter()
                            .position(|(known, event)| known == id && *event == action.event)
                    });
                    if let Some(armed) = armed {
                        if !waiting.insert(armed) {
                            self.twice.get_or_insert(armed);
                        }
                        self.meet(waiting);
                    }
                }
                "cancel" => {
                    let (of_id, others): (Waiting, Waiting) = (0..self.names.len())
                        .filter(|&name| {
                            self.names[name].0 == action.sendid || waiting.contains(&name)
                        })
                        .partition(|&name| self.names[name].0 == action.sendid);
                    // The slots of the id are emptied here, whichever of its
                    // names waits.
                    for &cancelled in &of_id {
                        for &other in &others {
                            self.apart(cancelled, other);
                        }
                    }
                    *waiting = others;
                }
                "if" => {
                    // The `<else>` is listed whether or not it is written, and
                    // an empty one is the way past every branch.
                    let mut after = Waiting::new();
                    for branch in action.nested_blocks() {
                        if branch.role != BlockRole::Body {
                            let mut taken = waiting.clone();
                            self.block(branch.actions, &mut taken);
                            after.extend(taken);
                        }
                    }
                    *waiting = after;
                }
                _ => {}
            }
        }
    }

    /// Every two of `waiting` need two slots.
    fn meet(&mut self, waiting: &Waiting) {
        for &one in waiting {
            for &other in waiting.range(one + 1..) {
                self.together.insert((one, other));
            }
        }
    }

    /// `one` and `other` need two slots.
    fn apart(&mut self, one: usize, other: usize) {
        self.together.insert((one.min(other), one.max(other)));
    }

    /// The slot of each name: in document order, the lowest one no name it
    /// needs a slot apart from has.
    fn coloured(&self) -> Vec<usize> {
        let mut slots: Vec<usize> = Vec::with_capacity(self.names.len());
        for name in 0..self.names.len() {
            let taken: BTreeSet<usize> = (0..name)
                .filter(|&earlier| self.together.contains(&(earlier, name)))
                .map(|earlier| slots[earlier])
                .collect();
            let free = (0..)
                .find(|slot| !taken.contains(slot))
                .unwrap_or(taken.len());
            slots.push(free);
        }
        slots
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect_plan::EffectPlan;
    use crate::parser::SCXMLParser;

    /// How the machine of `states` keeps its delayed sends.
    fn kept(initial: &str, states: &str) -> DelayedSends {
        let text = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                      datamodel="null" initial="{initial}">{states}</scxml>"#
        );
        let mut model = SCXMLParser::new()
            .parse_string(&text, "due_slots")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "");
        let tables = DocumentTables::of(&model).expect("tables");
        let events = crate::generator::rust_numbered_events(&model);
        let selection = tables.selection(&model, &events).expect("selection");
        let null_event = u16::try_from(events.len()).expect("events");
        EffectPlan::of(&model, &tables, &selection, null_event)
            .expect("of the class")
            .delayed_sends
    }

    /// The slots of `states`, and each name's, as `id -> slot`.
    fn slots(initial: &str, states: &str) -> (usize, Vec<(String, usize)>) {
        match kept(initial, states) {
            DelayedSends::Slots(slots) => (
                slots.count,
                slots
                    .names
                    .into_iter()
                    .map(|name| (name.id, name.slot))
                    .collect(),
            ),
            other => panic!("not in slots: {other:?}"),
        }
    }

    fn named(names: &[(&str, usize)]) -> Vec<(String, usize)> {
        names
            .iter()
            .map(|(id, slot)| (id.to_string(), *slot))
            .collect()
    }

    /// A state that arms `id` and cancels it as it is left for `next`.
    fn timed(id: &str, next: &str) -> String {
        format!(
            r#"<state id="{id}">
                 <onentry><send event="{id}.late" id="{id}" delay="1s"/></onentry>
                 <onexit><cancel sendid="{id}"/></onexit>
                 <transition event="{id}.late" target="{next}"/>
                 <transition event="go" target="{next}"/>
               </state>"#
        )
    }

    /// The timers of two states that are never active together share a slot,
    /// and the slot's event is the active state's. Red if a `<cancel>` stops
    /// ending a wait.
    #[test]
    fn two_sends_that_never_wait_together_share_a_slot() {
        let states = format!("{}{}", timed("a", "b"), timed("b", "a"));
        assert_eq!(slots("a", &states), (1, named(&[("a", 0), ("b", 0)])));
        let DelayedSends::Slots(slots) = kept("a", &states) else {
            panic!("in slots");
        };
        assert_eq!(slots.names[0].waits_in, [0]);
        assert_eq!(slots.names[1].waits_in, [1]);
        assert_eq!(slots.names[1].event, "b.late");
    }

    /// Two timers of one state, and a parent's with its child's, have a slot
    /// each. Red if names that wait together are not set apart.
    #[test]
    fn two_sends_that_may_wait_together_have_two_slots() {
        let one_state = r#"<state id="a">
          <onentry>
            <send event="x" id="x" delay="1s"/>
            <send event="y" id="y" delay="2s"/>
          </onentry>
          <onexit><cancel sendid="x"/><cancel sendid="y"/></onexit>
          <transition event="x" target="b"/><transition event="y" target="b"/>
        </state><state id="b"/>"#;
        assert_eq!(slots("a", one_state), (2, named(&[("x", 0), ("y", 1)])));

        let nested = format!(
            r#"<state id="top" initial="a">
                 <onentry><send event="end" id="end" delay="9s"/></onentry>
                 <onexit><cancel sendid="end"/></onexit>
                 <transition event="end" target="over"/>
                 {}{}
               </state><state id="over"/>"#,
            timed("a", "b"),
            timed("b", "a")
        );
        assert_eq!(
            slots("top", &nested),
            (2, named(&[("end", 0), ("a", 1), ("b", 1)]))
        );
    }

    /// A send left waiting as its state is exited waits in the next one, so it
    /// is apart from that one's, and entering its state again may arm it twice.
    #[test]
    fn a_send_no_exit_cancels_waits_on() {
        let outlives = r#"<state id="a">
          <onentry><send event="x" id="x" delay="1s"/></onentry>
          <transition event="go" target="b"/>
        </state>
        <state id="b">
          <onentry><send event="y" id="y" delay="1s"/></onentry>
          <onexit><cancel sendid="y"/></onexit>
          <transition event="x" target="c"/>
        </state><state id="c"/>"#;
        assert_eq!(slots("a", outlives), (2, named(&[("x", 0), ("y", 1)])));

        let again = r#"<state id="a">
          <onentry><send event="x" id="x" delay="1s"/></onentry>
          <transition event="go" target="b"/>
        </state>
        <state id="b"><transition event="back" target="a"/></state>"#;
        assert_eq!(
            kept("a", again),
            DelayedSends::Scheduler(KeptScheduler::ArmedTwice {
                id: "x".to_string(),
                event: "x".to_string(),
            })
        );
    }

    /// A timer armed again by a transition on its own event is one entry only
    /// behind a `<cancel>`, since a host may tell the event while it waits. Red
    /// if taking an event is read as taking its timer away.
    #[test]
    fn a_re_arm_is_one_entry_behind_a_cancel() {
        let beat = |cancel: &str| {
            format!(
                r#"<state id="a">
                     <onentry><send event="beat" id="t" delay="1s"/></onentry>
                     <onexit><cancel sendid="t"/></onexit>
                     <transition event="beat">{cancel}<send event="beat" id="t" delay="1s"/></transition>
                     <transition event="stop" target="b"/>
                   </state><state id="b"/>"#
            )
        };
        assert_eq!(
            slots("a", &beat(r#"<cancel sendid="t"/>"#)),
            (1, named(&[("t", 0)]))
        );
        assert_eq!(
            kept("a", &beat("")),
            DelayedSends::Scheduler(KeptScheduler::ArmedTwice {
                id: "t".to_string(),
                event: "beat".to_string(),
            })
        );
    }

    /// One id of two events is two names, which a `<cancel>` of the id takes
    /// together, and a `<cancel>` that runs while another send waits leaves
    /// that one its slot. Red if the cancelled names stop being set apart from
    /// what waits where the `<cancel>` runs.
    #[test]
    fn a_cancel_empties_no_slot_of_another_id() {
        let states = r#"<state id="a">
          <onentry><send event="x" id="t" delay="1s"/></onentry>
          <onexit><cancel sendid="t"/></onexit>
          <transition event="x" target="b"/>
        </state>
        <state id="b">
          <onentry>
            <send event="y" id="u" delay="1s"/>
            <cancel sendid="t"/>
          </onentry>
          <onexit><cancel sendid="u"/></onexit>
          <transition event="y" target="a"/>
        </state>"#;
        assert_eq!(slots("a", states), (2, named(&[("t", 0), ("u", 1)])));
        let DelayedSends::Slots(slots) = kept("a", states) else {
            panic!("in slots");
        };
        assert_eq!(slots.of_id("t"), BTreeSet::from([0]));
        assert_eq!(slots.of_id("u"), BTreeSet::from([1]));
        assert!(slots.of_id("nobody").is_empty());
    }

    /// A branch that arms and one that does not are joined: the send may wait
    /// after the `<if>`. Red if an `<if>` with no `<else>` is read as taken.
    #[test]
    fn the_branches_of_an_if_are_joined() {
        let states = r#"<state id="a">
          <onentry>
            <send event="x" id="x" delay="1s"/>
            <if cond="In('b')"><cancel sendid="x"/></if>
            <send event="y" id="y" delay="1s"/>
          </onentry>
          <transition event="y" target="b"/>
        </state><state id="b"/>"#;
        assert_eq!(slots("a", states), (2, named(&[("x", 0), ("y", 1)])));
        let both = states.replace(
            r#"<cancel sendid="x"/></if>"#,
            r#"<cancel sendid="x"/><else/><cancel sendid="x"/></if>"#,
        );
        assert_eq!(slots("a", &both), (1, named(&[("x", 0), ("y", 0)])));
    }

    /// A document that arms nothing keeps nothing, whatever it cancels.
    #[test]
    fn a_document_that_arms_nothing_keeps_nothing() {
        let states = r#"<state id="a">
          <onentry><cancel sendid="x"/></onentry>
          <transition event="go" target="b"/>
        </state><state id="b"/>"#;
        assert_eq!(kept("a", states), DelayedSends::None);
    }
}
