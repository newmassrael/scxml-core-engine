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
//!
//! A document with a `<parallel>` or a `<history>` is planned by its
//! configuration (`ConfiguredPlan`, docs/adr/0168, stage 3), and held against
//! the general interpreter, whose walk computes every set from the tree and
//! the records at run time: from every configuration and record the run
//! reaches from its start, a step at a time, for every event and every answer
//! of the guards the step asks (a sample of them past [`MOST_CANDIDATES`]),
//! the plan, run as the printed body runs it, and the walk must agree on the
//! journal (the default content of a `<history>` among it), the done events
//! raised, the done event of a `<parallel>` all of whose regions are in a
//! final state among them, the configuration, what each `<history>`
//! recorded, the current state and whether the run ended, a run that ended
//! having exited every state. Past [`MOST_CONFIGURATIONS`] reached the walk
//! stops, so for a larger document this is a sample.

use crate::common;

use std::collections::{BTreeSet, VecDeque};

use sce_build::document_tables::{DocumentTables, StateKind, TransitionOrigin};
use sce_build::effect_plan::{
    is_guarded, members, ConfiguredPlan, Effect, EffectPlan, Plan, TransitionEntry,
};
use sce_rust_runtime::helpers::microstep::{
    enter_initial_configuration, exit_interpreter, microstep, select_transitions, Behaviour,
    Scratch, SliceVec,
};
use sce_rust_runtime::helpers::tables as rt;

use common::journal_machine::{
    done_state_events, parallel_completions, Answers, Buffers, Call, Hooks, Machine, Rng,
};
use common::runtime_tables;

/// The most candidates a cell may hold for every answer of its guards to be
/// run: a cell of `n` is run `2^n` times.
const MOST_CANDIDATES: usize = 10;

/// The answers of the guards a step of a configured document asks that are
/// run when it asks more than [`MOST_CANDIDATES`]: every guard holding, none,
/// and this many drawn from a seed.
const SAMPLED_ANSWERS: usize = 64;

/// The most pairs of a configuration and the records beside it the walk of
/// one configured document reaches before it stops.
const MOST_CONFIGURATIONS: usize = 512;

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
        settled: Vec::new(),
        raises: raises.to_vec(),
        completes: Vec::new(),
        tables: None,
        answers: Answers::Listed(answers),
    }
}

/// What each transition's guard is while `state` is the machine's atomic state,
/// where `In()` makes it: read here from the `cond` as written, which in a
/// document of the null data model is one `In()`, so the plan's own reading is
/// held to another. (A document of the static data model is of the class once
/// it is lowered, which this test's models are not.)
fn settled_in(
    model: &sce_build::model::SCXMLModel,
    doc: &DocumentTables,
    state: u16,
) -> Vec<Option<bool>> {
    let one = regex::Regex::new(r#"^\s*In\(\s*['"]([^'"]+)['"]\s*\)\s*$"#)
        .expect("the pattern of one In()");
    let active: Vec<&str> = configuration(doc, state)
        .into_iter()
        .map(|state| doc.states[usize::from(state)].id.as_str())
        .collect();
    doc.transitions
        .iter()
        .map(|row| {
            let (TransitionOrigin::Written { index_in_source }, Some(source)) =
                (row.origin, row.source)
            else {
                return None;
            };
            let source = &doc.states[usize::from(source)].id;
            let written = &model.states.get(source)?.transitions[usize::from(index_in_source)];
            if !written.cond.contains("In(") {
                return None;
            }
            let asked = one.captures(&written.cond).unwrap_or_else(|| {
                panic!(
                    "this test reads a guard of one In(), not `{}`: teach it the shape",
                    written.cond
                )
            });
            Some(active.contains(&&asked[1]))
        })
        .collect()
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
    let enabled = selected(tables, &mut machine, &mut buffers, event);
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

/// What the walk of `tables` selects for `event` in `machine`, in selection
/// order.
fn selected(
    tables: &rt::DocumentTables<'static>,
    machine: &mut Machine<'_>,
    buffers: &mut Buffers,
    event: u16,
) -> Vec<rt::TransitionId> {
    let Buffers {
        sets,
        walk,
        defaults,
        enabled,
    } = buffers;
    let mut slots = SliceVec::new(enabled);
    select_transitions(
        tables,
        machine,
        rt::EventId(event),
        &mut slots,
        Scratch {
            sets,
            walk,
            history_defaults: defaults,
        },
    );
    slots.to_vec()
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
    // docs/adr/0168, the amendment of 2026-12-17: guards an atomic state
    // settles by `In()`.
    let mut settled_guards = 0usize;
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

            let settled = settled_in(&model, &doc, state);
            settled_guards += settled.iter().flatten().count();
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
                    let step_hooks = Hooks {
                        settled: settled.clone(),
                        ..hooks(&model, &doc, &raises, answers.clone())
                    };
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
    // Its guards may ask `In()`, which each atomic state settles: the unicast
    // session of tests/integration/static_class, in each of its states.
    assert!(
        settled_guards >= 7,
        "{settled_guards} guards were settled by In()"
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

/// What one step of a configured document did: the journal, the events its
/// entries raised in the order raised, the active states afterwards and what
/// each `<history>` recorded, each in document order (nothing for one that
/// never recorded), the state the machine is in after a step that entered
/// states, and whether the run ended.
#[derive(Debug, PartialEq)]
struct ConfiguredStep {
    journal: Vec<Call>,
    raised: Vec<u16>,
    active: Vec<u16>,
    records: Vec<Vec<u16>>,
    current: Option<u16>,
    ended: bool,
}

/// The set of `states`, one bit for each at its `StateId`.
fn set_of(states: &[u16]) -> u128 {
    states.iter().fold(0, |set, &state| set | (1u128 << state))
}

/// A machine of `hooks` whose configuration is `active` and whose
/// `<history>` elements recorded `records`, an empty set for one that never
/// recorded.
fn configured_machine<'h>(
    hooks: &'h Hooks,
    doc: &DocumentTables,
    active: u128,
    records: &[u128],
) -> Machine<'h> {
    let mut machine = Machine::with_histories(hooks, doc.states.len(), doc.histories.len());
    machine
        .store()
        .set_configuration(members(active).map(rt::StateId));
    for (history, &record) in records.iter().enumerate() {
        if record != 0 {
            let states: Vec<u16> = members(record).collect();
            machine.record(history as u16, &states);
        }
    }
    machine
}

/// What `machine` shows after a step that left `current` its state and
/// ended the run or not.
fn walk_result(
    mut machine: Machine<'_>,
    doc: &DocumentTables,
    current: Option<u16>,
    ended: bool,
) -> ConfiguredStep {
    let active = machine.active(doc.states.len());
    let records = (0..doc.histories.len() as u16)
        .map(|history| machine.record_of(history).unwrap_or_default())
        .collect();
    ConfiguredStep {
        journal: machine.journal,
        raised: machine.internal.into_iter().collect(),
        active,
        records,
        current,
        ended,
    }
}

/// The general interpreter's step: `event` offered to a machine whose
/// configuration is `active` and whose `<history>` elements recorded
/// `records`, and the microstep it selects; after a microstep that entered a
/// `<final>` child of the `<scxml>` element, exitInterpreter, since the main
/// event loop takes nothing after it.
fn walked_configured(
    tables: &rt::DocumentTables<'static>,
    doc: &DocumentTables,
    hooks: &Hooks,
    active: u128,
    records: &[u128],
    event: u16,
) -> ConfiguredStep {
    let mut machine = configured_machine(hooks, doc, active, records);
    let mut buffers = Buffers::of(doc);
    let enabled = selected(tables, &mut machine, &mut buffers, event);
    let mut current = None;
    let mut ended = false;
    if !enabled.is_empty() {
        let entered = microstep(tables, &mut machine, &enabled, buffers.scratch());
        current = entered.current.map(|state| state.0);
        if entered.ended_in.is_some() {
            ended = true;
            exit_interpreter(&mut machine);
        }
    }
    walk_result(machine, doc, current, ended)
}

/// The answers run for a step that asks `asked` guards: every one when it
/// asks at most [`MOST_CANDIDATES`], and otherwise every guard holding, none,
/// and [`SAMPLED_ANSWERS`] drawn from a seed of `salt` and `asked`.
fn answer_patterns(asked: usize, salt: u16) -> Vec<Vec<bool>> {
    if asked <= MOST_CANDIDATES {
        return (0u32..(1 << asked))
            .map(|pattern| (0..asked).map(|bit| (pattern >> bit) & 1 == 1).collect())
            .collect();
    }
    let mut rng = Rng(((u64::from(salt) << 32) | asked as u64) | 1);
    let mut patterns = vec![vec![true; asked], vec![false; asked]];
    patterns.extend(
        (0..SAMPLED_ANSWERS).map(|_| (0..asked).map(|_| rng.below(2) == 1).collect::<Vec<bool>>()),
    );
    patterns
}

/// A machine printed from a configured plan, run as its printed body runs it
/// (rust/compiled_configuration.rs.jinja2): each method is the member of that
/// name there, over the plan's sets, and the journal holds every state exited
/// and entered, where the printed body calls the functions of those that
/// have something to run.
struct PlannedRun<'p> {
    plan: &'p ConfiguredPlan,
    done_numbers: &'p [Option<u16>],
    active: u128,
    records: Vec<u128>,
    journal: Vec<Call>,
    raised: Vec<u16>,
    current: Option<u16>,
    ended: bool,
    /// How many transitions to a `<history>` entered what it recorded.
    restored: usize,
    /// How many transitions to a `<history>` that recorded nothing took its
    /// default transition.
    defaulted: usize,
}

impl<'p> PlannedRun<'p> {
    fn new(
        plan: &'p ConfiguredPlan,
        done_numbers: &'p [Option<u16>],
        active: u128,
        records: &[u128],
    ) -> Self {
        Self {
            plan,
            done_numbers,
            active,
            records: records.to_vec(),
            journal: Vec::new(),
            raised: Vec::new(),
            current: None,
            ended: false,
            restored: 0,
            defaulted: 0,
        }
    }

    /// `sce_enter_initial`.
    fn enter_initial(&mut self) {
        let initial = self.plan.initial;
        self.enter_set(initial.enter, initial.by_default, 0);
        self.settle(initial.enter, initial.from);
    }

    /// `sce_enabled`: the transitions the active atomic states enable for
    /// `event`, the `n`-th guard asked answering `answers[n]`, in selection
    /// order once the conflicts are removed as `Enabled::remove_conflicting`
    /// removes them by the plan's relation; and how many were enabled before.
    fn enabled(&mut self, event: u16, answers: &[bool]) -> (Vec<u16>, usize) {
        let plan = self.plan;
        let mut enabled: Vec<u16> = Vec::new();
        let mut asked = 0usize;
        let cell = plan.cells.iter().find(|cell| cell.event == event);
        for ask in cell.map(|cell| cell.asks.as_slice()).unwrap_or_default() {
            if self.active & (1u128 << ask.state) == 0 {
                continue;
            }
            for candidate in &ask.candidates {
                let holds = !candidate.guarded || answers.get(asked).copied().unwrap_or(false);
                asked += 1;
                self.journal
                    .push(Call::Guard(rt::TransitionId(candidate.transition), holds));
                if holds {
                    if !enabled.contains(&candidate.transition) {
                        enabled.push(candidate.transition);
                    }
                    break;
                }
            }
        }
        let selected = enabled.len();
        let mut kept: Vec<u16> = Vec::new();
        for candidate in enabled {
            if kept
                .iter()
                .any(|&other| plan.conflict(other, candidate) == Some(true))
            {
                continue;
            }
            kept.retain(|&other| plan.conflict(other, candidate).is_none());
            kept.push(candidate);
        }
        (kept, selected)
    }

    /// `sce_microstep`, with `sce_record` and each `sce_restore_N`.
    fn microstep(&mut self, transitions: &[u16]) {
        let plan = self.plan;
        let planned = move |transition: u16| {
            plan.transition(transition)
                .expect("a selection enables only the transitions the plan has")
        };
        let before = self.active;
        let exit = transitions
            .iter()
            .fold(0u128, |set, &transition| set | planned(transition).exits)
            & before;
        for history in &plan.histories {
            if history.records != 0 && exit & (1u128 << history.parent) != 0 {
                self.records[usize::from(history.history)] = before & history.records;
            }
        }
        self.exit_set(exit);
        for &transition in transitions {
            if planned(transition).content {
                self.journal
                    .push(Call::Content(rt::TransitionId(transition)));
            }
        }
        let (mut enter, mut by_default, mut owed, mut from) = (0u128, 0u128, 0u128, 0u128);
        for &transition in transitions {
            match &planned(transition).entry {
                TransitionEntry::Nothing => {}
                TransitionEntry::Fixed(entry) => {
                    enter |= entry.enter;
                    by_default |= entry.by_default;
                    owed |= entry.owed;
                    from = entry.from;
                }
                TransitionEntry::History {
                    history,
                    default,
                    above,
                } => {
                    let record = self.records[usize::from(*history)];
                    if record == 0 {
                        self.defaulted += 1;
                        enter |= default.enter;
                        by_default |= default.by_default;
                        owed |= default.owed;
                        from = default.from;
                    } else {
                        self.restored += 1;
                        for step in &plan.histories[usize::from(*history)].restore {
                            if record & step.when != 0 {
                                enter |= step.enter;
                                by_default |= step.by_default;
                            }
                        }
                        enter |= above.enter;
                        by_default |= above.by_default;
                        from = above.from;
                    }
                }
            }
        }
        if enter != 0 {
            self.enter_set(enter, by_default, owed);
            self.settle(enter, from);
        }
    }

    /// `sce_exit_set`.
    fn exit_set(&mut self, exit: u128) {
        let exited: Vec<u16> = members(exit).collect();
        for &state in exited.iter().rev() {
            self.journal.push(Call::Exit(rt::StateId(state)));
        }
        self.active &= !exit;
    }

    /// `sce_enter_set`, with what the entry of a `<final>` raises, as its
    /// printed entry function raises it.
    fn enter_set(&mut self, enter: u128, by_default: u128, owed: u128) {
        let plan = self.plan;
        for state in members(enter) {
            let bit = 1u128 << state;
            self.active |= bit;
            self.journal
                .push(Call::Enter(rt::StateId(state), by_default & bit != 0));
            if let Some(entry) = plan.final_entry(state) {
                let done = entry
                    .done_of
                    .and_then(|parent| self.done_numbers[usize::from(parent)]);
                self.raised.extend(done);
                let completed = entry
                    .completes
                    .filter(|&parallel| self.in_final(parallel))
                    .and_then(|parallel| self.done_numbers[usize::from(parallel)]);
                self.raised.extend(completed);
            }
            for history in plan
                .histories
                .iter()
                .filter(|history| history.parent == state && owed & (1u128 << history.history) != 0)
            {
                self.journal
                    .push(Call::HistoryContent(rt::HistoryId(history.history)));
            }
        }
    }

    /// The `is_in_final_state` the machine's state type answers.
    fn in_final(&self, state: u16) -> bool {
        self.plan
            .in_final
            .iter()
            .find(|in_final| in_final.state == state)
            .and_then(|in_final| in_final.groups.as_ref())
            .is_some_and(|groups| groups.iter().all(|&group| self.active & group != 0))
    }

    /// `sce_settle`.
    fn settle(&mut self, enter: u128, from: u128) {
        let current = self.active & from & self.plan.atomic;
        self.current = Some(current.trailing_zeros() as u16);
        if enter & self.plan.top_finals != 0 {
            self.ended = true;
            let all = self.active;
            self.exit_set(all);
        }
    }

    /// `stop`.
    fn stop(&mut self) {
        let all = self.active;
        self.exit_set(all);
    }

    fn step(self) -> ConfiguredStep {
        ConfiguredStep {
            journal: self.journal,
            raised: self.raised,
            active: members(self.active).collect(),
            records: self
                .records
                .iter()
                .map(|&record| members(record).collect())
                .collect(),
            current: self.current,
            ended: self.ended,
        }
    }
}

#[test]
fn the_plan_of_every_configured_document_does_what_the_general_interpreter_does() {
    let corpus = common::repository::files_git_tracks(&["*.scxml"]);
    let (mut documents, mut consumer_shaped) = (0usize, 0usize);
    let (mut parallel_documents, mut history_documents) = (0usize, 0usize);
    let (mut steps, mut together, mut preempted) = (0usize, 0usize, 0usize);
    let (mut restored, mut defaulted, mut history_contents) = (0usize, 0usize, 0usize);
    let (mut completed, mut ended) = (0usize, 0usize);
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
        // The plan the generator prints the document from, of a document with
        // a `<parallel>` or a `<history>`.
        let Ok(Plan::Configured(plan)) = Plan::of(&model, &doc, &selection, null_event) else {
            continue;
        };
        let tables: &'static rt::DocumentTables<'static> = Box::leak(Box::new(
            runtime_tables::general(&doc, Some(&selection), null_event),
        ));
        assert_eq!(
            tables.check(),
            Ok(()),
            "{name}: the general interpreter's tables"
        );
        let width = plan.width as usize;
        assert!(
            doc.states.len() <= width && doc.histories.len() <= width,
            "{name}: a set of {width} bits holds every state and every <history>"
        );
        for (number, history) in plan.histories.iter().enumerate() {
            assert_eq!(
                usize::from(history.history),
                number,
                "{name}: the plan's <history> elements by HistoryId"
            );
        }
        let raises = done_state_events(&doc, &names);
        let completes = parallel_completions(&doc, &names);
        let done_events = done_numbers(&doc, &names);
        let parallel_done: BTreeSet<u16> = completes
            .iter()
            .flatten()
            .map(|&(_, event)| event)
            .collect();
        let step_hooks = |answers: Vec<bool>| Hooks {
            completes: completes.clone(),
            tables: Some(tables),
            ..hooks(&model, &doc, &raises, answers)
        };
        let never_recorded = vec![0u128; doc.histories.len()];

        // The entry into the initial configuration.
        let entry_hooks = step_hooks(Vec::new());
        let mut machine = configured_machine(&entry_hooks, &doc, 0, &never_recorded);
        let mut buffers = Buffers::of(&doc);
        let entered = enter_initial_configuration(tables, &mut machine, buffers.scratch());
        if entered.ended_in.is_some() {
            exit_interpreter(&mut machine);
        }
        let start = walk_result(
            machine,
            &doc,
            entered.current.map(|state| state.0),
            entered.ended_in.is_some(),
        );
        let mut run = PlannedRun::new(&plan, &done_events, 0, &never_recorded);
        run.enter_initial();
        assert_eq!(
            start,
            run.step(),
            "{name}: the entry into the initial configuration"
        );

        // Every pair of a configuration and the records beside it the run
        // reaches a step at a time, each by the first step that reached it.
        type Reached = (u128, Vec<u128>);
        let reached_by = |step: &ConfiguredStep| -> Reached {
            (
                set_of(&step.active),
                step.records.iter().map(Vec::as_slice).map(set_of).collect(),
            )
        };
        let mut seen: BTreeSet<Reached> = BTreeSet::new();
        let mut queue: VecDeque<Reached> = VecDeque::new();
        if !start.ended {
            seen.insert(reached_by(&start));
            queue.push_back(reached_by(&start));
        }
        while let Some((active, records)) = queue.pop_front() {
            let what = || {
                format!(
                    "{name}: in {:?} with records {:?}",
                    members(active).collect::<Vec<u16>>(),
                    records
                        .iter()
                        .map(|&record| members(record).collect::<Vec<u16>>())
                        .collect::<Vec<_>>()
                )
            };
            // A stopped run exits every active state, the last first.
            let stop_hooks = step_hooks(Vec::new());
            let mut machine = configured_machine(&stop_hooks, &doc, active, &records);
            exit_interpreter(&mut machine);
            let mut run = PlannedRun::new(&plan, &done_events, active, &records);
            run.stop();
            assert_eq!(machine.journal, run.journal, "{}, stopped", what());

            for event in 0..=null_event {
                let asked: usize =
                    plan.cells
                        .iter()
                        .find(|cell| cell.event == event)
                        .map_or(0, |cell| {
                            cell.asks
                                .iter()
                                .filter(|ask| active & (1u128 << ask.state) != 0)
                                .map(|ask| ask.candidates.len())
                                .sum()
                        });
                for answers in answer_patterns(asked, event) {
                    let walk = walked_configured(
                        tables,
                        &doc,
                        &step_hooks(answers.clone()),
                        active,
                        &records,
                        event,
                    );
                    let mut run = PlannedRun::new(&plan, &done_events, active, &records);
                    let (enabled, selected) = run.enabled(event, &answers);
                    assert!(
                        selected <= plan.capacity,
                        "{}, event {event}: {selected} transitions enabled, past the plan's \
                         {}",
                        what(),
                        plan.capacity
                    );
                    if !enabled.is_empty() {
                        run.microstep(&enabled);
                    }
                    restored += run.restored;
                    defaulted += run.defaulted;
                    let planned = run.step();
                    assert_eq!(
                        walk,
                        planned,
                        "{}, event {event}, guards answering {answers:?}",
                        what()
                    );
                    steps += 1;
                    together += usize::from(enabled.len() >= 2);
                    preempted += usize::from(selected > enabled.len());
                    history_contents += walk
                        .journal
                        .iter()
                        .filter(|call| matches!(call, Call::HistoryContent(_)))
                        .count();
                    completed += usize::from(
                        walk.raised
                            .iter()
                            .any(|raised| parallel_done.contains(raised)),
                    );
                    ended += usize::from(walk.ended);
                    if !walk.ended && seen.len() < MOST_CONFIGURATIONS {
                        let next = reached_by(&walk);
                        if seen.insert(next.clone()) {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        documents += 1;
        parallel_documents += usize::from(doc.uses_parallel());
        history_documents += usize::from(doc.uses_history());
        if name.contains("tests/integration/static_class/") {
            consumer_shaped += 1;
        }
    }
    // The plan was held over real documents: the documents of
    // tests/integration/static_class written for it among them, regions that
    // take one event together, a transition preempted by another, a
    // `<history>` that restored what it recorded and one that took its
    // default transition with its content, a `<parallel>` that completed and
    // a run that ended.
    assert!(
        consumer_shaped >= 5,
        "{consumer_shaped} documents of tests/integration/static_class are planned by their \
         configuration"
    );
    assert!(
        documents >= 5 && parallel_documents >= 3 && history_documents >= 3,
        "{documents} configured documents were held, {parallel_documents} with a <parallel> \
         and {history_documents} with a <history>"
    );
    assert!(steps >= 200, "{steps} steps were held");
    assert!(
        together >= 1,
        "{together} steps took two transitions in one microstep"
    );
    assert!(preempted >= 2, "{preempted} steps removed a conflict");
    assert!(
        restored >= 2 && defaulted >= 2,
        "{restored} transitions to a <history> restored a record, {defaulted} took its default"
    );
    assert!(
        history_contents >= 1,
        "{history_contents} default contents of a <history> ran"
    );
    assert!(completed >= 1, "{completed} steps completed a <parallel>");
    assert!(ended >= 1, "{ended} steps ended the run");
}
