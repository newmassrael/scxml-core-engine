// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The plan a compiled machine is printed from does what the class walker does,
//! for every pair of a state and an event of every document of the compiled
//! class (docs/adr/0159, decision 5).
//!
//! The printed body is the plan, and the plan is made from the document's
//! tables (`sce_build::effect_plan`). Here the tables are built again from one
//! model, as the generator builds them, and the runtime's own row walk is run
//! over them with a machine that keeps a journal of every call the walk makes
//! of it (the guards asked and what each answered, every exit, every
//! transition's content, every entry), and whose entry into a `<final>` child
//! of a compound state raises `done.state.<id>` where the machine numbers it.
//! From every state the machine can be in and for every event the machine
//! numbers, the null event among them, the walk's selection and microstep and
//! the plan's cell are run under every answer the cell's guards can give, and
//! must agree on the journal, the done events raised, in order, the
//! configuration they leave and whether the run ended (docs/adr/0168, stage 2,
//! step 4: the plan says which `<final>` raises which state's done event). The entry into the
//! initial configuration and the exit of a stopped run are held the same way.
//! The states and events are finite, so for each document this is a proof and
//! not a sample.
//!
//! A state that invokes (docs/adr/0168, stage 2, step 5) defers its
//! invocations in its entry and cancels them in its exit, which the journal
//! holds as that state's entry and exit; the plan names those states
//! (`EffectPlan::invoking`), held here to be exactly the states that invoke in
//! the model, and the journal already holds that every step that leaves one
//! exits it. The starts
//! themselves happen once the macrostep is complete, outside the one step
//! this proof takes, and are held by the runtime's differential test.

mod common;

use sce_build::document_tables::{DocumentTables, StateKind};
use sce_build::effect_plan::{is_guarded, Effect, EffectPlan};
use sce_rust_runtime::helpers::microstep::{
    enter_initial_configuration, exit_interpreter, microstep, select_transitions, Behaviour,
    Scratch, SliceVec,
};
use sce_rust_runtime::helpers::tables as rt;

use common::journal_machine::{done_state_events, Answers, Buffers, Call, Hooks, Machine};
use common::runtime_tables;

/// The most candidates a cell may hold for every answer of its guards to be
/// run: a cell of `n` is run `2^n` times.
const MOST_CANDIDATES: usize = 10;

/// What one step did: the journal, the done events it raised in the order
/// raised, the active states afterwards in document order, and whether the run
/// ended.
#[derive(Debug, PartialEq)]
struct Step {
    journal: Vec<Call>,
    raised: Vec<u16>,
    active: Vec<u16>,
    ended: bool,
}

/// The active states of a machine whose atomic state is `state`, in document
/// order.
fn configuration(doc: &DocumentTables, state: u16) -> Vec<u16> {
    let mut chain: Vec<u16> = Vec::new();
    let mut current = Some(state);
    while let Some(id) = current {
        chain.push(id);
        current = doc.states[usize::from(id)].parent;
    }
    chain.reverse();
    chain
}

/// A machine of `hooks` whose configuration is `state` and its ancestors, or
/// nothing when `state` is `None`.
fn machine_in<'h>(hooks: &'h Hooks, doc: &DocumentTables, state: Option<u16>) -> Machine<'h> {
    let mut machine = Machine::new(hooks, doc.states.len());
    let active = state
        .map(|state| configuration(doc, state))
        .unwrap_or_default();
    machine
        .store()
        .set_configuration(active.into_iter().map(rt::StateId));
    machine
}

/// The hooks of `doc`: every guard as `model` says, answering `answers` in
/// the order asked, and each state's entry raising what `raises` says, the
/// done event of a `<final>` below a state (`done_state_events`).
fn hooks(
    model: &sce_build::model::SCXMLModel,
    doc: &DocumentTables,
    raises: &[Option<u16>],
    answers: Vec<bool>,
) -> Hooks {
    Hooks {
        guarded: (0..doc.transitions.len())
            .map(|transition| is_guarded(model, doc, transition as u16))
            .collect(),
        raises: raises.to_vec(),
        answers: Answers::Listed(answers),
    }
}

/// For each state of `doc`, the number its machine, whose events are
/// `names`, gives that state's `done.state` event, if it numbers one.
fn done_numbers(doc: &DocumentTables, names: &[String]) -> Vec<Option<u16>> {
    doc.states
        .iter()
        .map(|row| {
            let done = format!("done.state.{}", row.id);
            names
                .iter()
                .position(|name| *name == done)
                .map(|event| event as u16)
        })
        .collect()
}

/// The done events `effect`'s entries raise, in order, as the plan says
/// which `<final>` raises which state's (`EffectPlan::finals`), numbered
/// by `done_numbers`.
fn raised_by(plan: &EffectPlan, effect: &Effect, done_numbers: &[Option<u16>]) -> Vec<u16> {
    effect
        .entries
        .iter()
        .filter_map(|step| plan.final_entry(step.state)?.done_of)
        .filter_map(|parent| done_numbers[usize::from(parent)])
        .collect()
}

/// The class walker's step: `event` offered to a machine whose atomic state is
/// `state`, and the microstep it selects.
fn walked(
    tables: &rt::DocumentTables<'static>,
    doc: &DocumentTables,
    hooks: &Hooks,
    state: u16,
    event: u16,
) -> Step {
    let mut machine = machine_in(hooks, doc, Some(state));
    let mut buffers = Buffers::of(doc);
    let enabled: Vec<rt::TransitionId> = {
        let Buffers {
            sets,
            walk,
            defaults,
            enabled,
        } = &mut buffers;
        let mut slots = SliceVec::new(enabled);
        select_transitions(
            tables,
            &mut machine,
            rt::EventId(event),
            &mut slots,
            Scratch {
                sets,
                walk,
                history_defaults: defaults,
            },
        );
        slots.to_vec()
    };
    let ended = !enabled.is_empty()
        && microstep(tables, &mut machine, &enabled, buffers.scratch())
            .ended_in
            .is_some();
    let active = machine.active(doc.states.len());
    Step {
        journal: machine.journal,
        raised: machine.internal.into_iter().collect(),
        active,
        ended,
    }
}

/// The calls `effect` makes, in its order.
fn calls(effect: &Effect) -> Vec<Call> {
    effect
        .exits
        .iter()
        .map(|&state| Call::Exit(rt::StateId(state)))
        .chain(
            effect
                .content
                .map(|transition| Call::Content(rt::TransitionId(transition))),
        )
        .chain(
            effect
                .entries
                .iter()
                .map(|step| Call::Enter(rt::StateId(step.state), step.by_default)),
        )
        .collect()
}

/// The plan's step: the cell of `state` for `event`, its candidates asked in
/// order and the `n`-th guard answering `answers[n]`, and the effect of the
/// first that holds.
fn planned(
    plan: &EffectPlan,
    doc: &DocumentTables,
    done_numbers: &[Option<u16>],
    state: u16,
    event: u16,
    answers: &[bool],
) -> Step {
    let mut journal: Vec<Call> = Vec::new();
    let cell = plan
        .state(state)
        .and_then(|plan_state| plan_state.cells.iter().find(|cell| cell.event == event));
    for (asked, candidate) in cell
        .map(|cell| cell.candidates.as_slice())
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let holds = !candidate.guarded || answers.get(asked).copied().unwrap_or(false);
        journal.push(Call::Guard(rt::TransitionId(candidate.transition), holds));
        if holds {
            let effect = &plan.effects[candidate.effect];
            journal.extend(calls(effect));
            return Step {
                journal,
                raised: raised_by(plan, effect, done_numbers),
                active: configuration(doc, effect.next),
                ended: effect.ends,
            };
        }
    }
    Step {
        journal,
        raised: Vec::new(),
        active: configuration(doc, state),
        ended: false,
    }
}

#[test]
fn the_plan_of_every_document_of_the_class_does_what_the_class_walker_does() {
    let corpus = common::repository::files_git_tracks(&["*.scxml"]);
    let (mut documents, mut consumer_shaped, mut pairs) = (0usize, 0usize, 0usize);
    // docs/adr/0168, stage 2: documents of the class a guard of which reads
    // the typed payload of the event its transition takes.
    let mut payload_guarded = 0usize;
    // docs/adr/0168, stage 2: documents of the class that keep time, whose
    // content arms or cancels a delayed send or which sample a turn.
    let mut timed = 0usize;
    // docs/adr/0168, stage 2: documents of the class that complete a
    // macrostep, and those among them a state of which answers the null event.
    let (mut macrosteps, mut eventless_documents) = (0usize, 0usize);
    // docs/adr/0168, stage 2, step 4: documents of the class a `<final>` of
    // which raises its parent's done event, and the steps that raised one.
    let (mut done_documents, mut done_steps) = (0usize, 0usize);
    // docs/adr/0168, stage 2, step 5: documents of the class that invoke.
    let mut invoking_documents = 0usize;
    let (mut taken, mut contents, mut by_default, mut ended) = (0usize, 0usize, 0usize, 0usize);
    for path in &corpus {
        let Some(model) = runtime_tables::generatable(path) else {
            continue;
        };
        let name = path.display().to_string();
        let doc = DocumentTables::of(&model)
            .unwrap_or_else(|refusal| panic!("{name}: no tables: {refusal}"));
        let names = runtime_tables::event_names(&model);
        let selection = runtime_tables::selection(&doc, &model, &names);
        let null_event = u16::try_from(names.len()).expect("a machine numbers its events in a u16");
        let Ok(plan) = EffectPlan::of(&model, &doc, &selection, null_event) else {
            continue;
        };
        let paths = doc
            .entry_paths()
            .expect("a document of the class fixes its sets");
        let tables = runtime_tables::row_walk(&doc, &paths, &selection, null_event);
        assert_eq!(tables.check(), Ok(()), "{name}: the class walker's tables");
        let raises = done_state_events(&doc, &names);
        let done_events = done_numbers(&doc, &names);
        // The runtime answers the tables' part of the class as the plan does:
        // the compiled class, and the reactive one exactly where no state
        // answers the null event and no `<final>` is below a state
        // (docs/adr/0168, stage 2).
        assert!(
            tables.compiled_class(),
            "{name}: of the generator's compiled class and not of the runtime's"
        );
        let eventless = plan
            .states
            .iter()
            .flat_map(|plan_state| &plan_state.cells)
            .any(|cell| cell.event == null_event);
        let finals_end_the_run = doc
            .states
            .iter()
            .all(|row| row.kind != StateKind::Final || row.parent.is_none());
        assert_eq!(
            tables.reactive_class(),
            !eventless && finals_end_the_run,
            "{name}: of the reactive class exactly where no state answers the null event and \
             every <final> ends the run"
        );

        // The entry into the initial configuration.
        let entry_hooks = hooks(&model, &doc, &raises, Vec::new());
        let mut machine = machine_in(&entry_hooks, &doc, None);
        let mut buffers = Buffers::of(&doc);
        let entered = enter_initial_configuration(&tables, &mut machine, buffers.scratch());
        let active = machine.active(doc.states.len());
        assert_eq!(
            Step {
                journal: machine.journal,
                raised: machine.internal.into_iter().collect(),
                active,
                ended: entered.ended_in.is_some(),
            },
            Step {
                journal: calls(&plan.initial),
                raised: raised_by(&plan, &plan.initial, &done_events),
                active: configuration(&doc, plan.initial.next),
                ended: plan.initial.ends,
            },
            "{name}: the entry into the initial configuration"
        );

        for plan_state in &plan.states {
            let state = plan_state.state;
            // A stopped run exits every active state, the atomic one first.
            let stop_hooks = hooks(&model, &doc, &raises, Vec::new());
            let mut machine = machine_in(&stop_hooks, &doc, Some(state));
            exit_interpreter(&mut machine);
            let stop: Vec<Call> = plan_state
                .stop_exits
                .iter()
                .map(|&exited| Call::Exit(rt::StateId(exited)))
                .collect();
            assert_eq!(machine.journal, stop, "{name}: stopped in state {state}");

            for event in 0..=null_event {
                let asked = plan_state
                    .cells
                    .iter()
                    .find(|cell| cell.event == event)
                    .map_or(0, |cell| cell.candidates.len());
                assert!(
                    asked <= MOST_CANDIDATES,
                    "{name}: state {state} asks {asked} guards for event {event}"
                );
                for pattern in 0u32..(1 << asked) {
                    let answers: Vec<bool> =
                        (0..asked).map(|bit| (pattern >> bit) & 1 == 1).collect();
                    let step_hooks = hooks(&model, &doc, &raises, answers.clone());
                    let walk = walked(&tables, &doc, &step_hooks, state, event);
                    let plan_step = planned(&plan, &doc, &done_events, state, event, &answers);
                    assert_eq!(
                        walk, plan_step,
                        "{name}: state {state}, event {event}, guards answering {answers:?}"
                    );
                    pairs += 1;
                    if walk.active != configuration(&doc, state)
                        || walk
                            .journal
                            .iter()
                            .any(|call| !matches!(call, Call::Guard(..)))
                    {
                        taken += 1;
                    }
                    contents += walk
                        .journal
                        .iter()
                        .filter(|call| matches!(call, Call::Content(_)))
                        .count();
                    by_default += walk
                        .journal
                        .iter()
                        .filter(|call| matches!(call, Call::Enter(_, true)))
                        .count();
                    ended += usize::from(walk.ended);
                    done_steps += usize::from(!walk.raised.is_empty());
                }
            }
        }
        documents += 1;
        if name.contains("tests/integration/static_class/") {
            consumer_shaped += 1;
        }
        if !model.entry_event_schemas().is_empty()
            && model
                .states
                .values()
                .flat_map(|state| &state.transitions)
                .any(|transition| transition.cond.contains("_event.data"))
        {
            payload_guarded += 1;
        }
        timed += usize::from(plan.keeps_time);
        macrosteps += usize::from(plan.macrostep);
        eventless_documents += usize::from(eventless);
        done_documents += usize::from(plan.finals.iter().any(|entry| entry.done_of.is_some()));
        // The states the plan defers and cancels invocations in are exactly
        // those that invoke, and a machine with one keeps time and completes
        // macrosteps, which its children's starts and ticks need.
        let invoking_in_model: Vec<u16> = doc
            .states
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                model
                    .states
                    .get(&row.id)
                    .is_some_and(|state| !state.invokes.is_empty())
            })
            .map(|(number, _)| u16::try_from(number).expect("a StateId is a u16"))
            .collect();
        assert_eq!(
            plan.invoking, invoking_in_model,
            "{name}: the states whose entry defers an invocation"
        );
        if !plan.invoking.is_empty() {
            assert!(
                plan.keeps_time && plan.macrostep,
                "{name}: a machine that invokes keeps time and completes macrosteps"
            );
            invoking_documents += 1;
        }
    }
    // The plan was held over real documents: the consumer-shaped document of
    // the class among them, and transitions taken, content run, states entered
    // by default and runs ended.
    assert!(
        consumer_shaped >= 1,
        "a document of tests/integration/static_class is of the class"
    );
    // Its guards may read the typed payload of the event their transition
    // takes: the two scouting machines of tests/integration/static_class.
    assert!(
        payload_guarded >= 2,
        "{payload_guarded} documents of the class read a payload in a guard"
    );
    // It may keep time: the keep-alive and the settle timer of
    // tests/integration/static_class arm and cancel delayed sends. (The lease
    // beside them is of the class once its <assign>s are lowered, which the
    // generator does and this test's models are not.)
    assert!(timed >= 2, "{timed} documents of the class keep time");
    // It may complete a macrostep: the eventless chain, the eventless raise and
    // the eventless loop of tests/integration/static_class answer the null
    // event, and the machine that raises events answered in turn raises them.
    // (The eventless transition a raised event's content enables is of the
    // class once its <assign>s are lowered, as the lease is.)
    assert!(
        eventless_documents >= 3,
        "{eventless_documents} documents of the class answer the null event"
    );
    assert!(
        macrosteps >= 4,
        "{macrosteps} documents of the class complete a macrostep"
    );
    // A `<final>` below a state may raise its parent's done event: the done
    // events in order and the chain of done events of
    // tests/integration/static_class.
    assert!(
        done_documents >= 2 && done_steps >= 2,
        "{done_documents} documents of the class raise a done event, in {done_steps} steps"
    );
    // A state may invoke a child session: the children heard from, cancelled,
    // talked to and started in order of tests/integration/static_class. (The
    // child heard from as it ends writes the id of its start to an
    // `idlocation`, which is of the class once the static lowering wrote it,
    // which the generator does and this test's models are not.)
    assert!(
        invoking_documents >= 3,
        "{invoking_documents} documents of the class invoke"
    );
    assert!(
        documents >= 3,
        "{documents} documents of the compiled class were held"
    );
    assert!(pairs >= 100, "{pairs} pairs were held");
    assert!(taken >= 20, "{taken} steps took a transition");
    assert!(contents >= 5, "{contents} contents ran");
    assert!(
        by_default >= 3,
        "{by_default} states were entered by default"
    );
    assert!(ended >= 2, "{ended} steps ended the run");
}
