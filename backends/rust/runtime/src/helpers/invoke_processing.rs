// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! §scxml-6.4: Invoke processing algorithms — Single Source of Truth
//!
//! 1:1 port of C++ `sce/include/core/InvokeProcessingAlgorithms.h` and
//! `sce/include/common/FinalizeHelper.h`.
//!
//! Provides higher-level helpers used by generated invoke code:
//! - [`drain_and_raise_child_events`]: drain child-to-parent event queue and raise with metadata
//! - [`raise_done_invoke`]: generate done.invoke.{id} event when child completes
//! - [`InvokingSession`]: what the generated invocations ask of the session
//!   that invoked the child, the engine's state or a compiled machine's run
//! - [`HandedValues`]: the values a parent handed a child, which the child's
//!   start takes by the ids of its top-level `<data>`
//!
//! SCE Protocol-Synthesis RFC §synth-5-J-2 (lines 2006-2011): the entire module is gated to
//! `cfg(feature = "std")` because `Arc`/`Mutex`/`Vec`/`HashMap` are
//! `alloc`-coupled. Author-side `<invoke>` is rejected up-front by
//! `validate_no_std_compatibility` (diagnostic `codegen/no-std-invoke-not-supported`),
//! so under `--no-std` no generated code reaches this module.

#![cfg(feature = "std")]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::clock::SceClock;
use crate::event::{EventMetadata, EventWithMetadata};
use crate::invoke::ChildSession;
use crate::policy::StatePolicy;
use crate::{Engine, EngineState};

/// Type alias for the shared child-to-parent event queue.
///
/// Matches the `parent_external_queue` field on generated policies.
pub type ParentEventQueue = Arc<Mutex<Vec<(String, String)>>>;

/// The buffer a child just built sends its `#_parent` events into, which its
/// parent drains after every drive of it: one for each child, made empty.
pub fn new_parent_event_queue() -> ParentEventQueue {
    Arc::new(Mutex::new(Vec::new()))
}

/// The event an invoking session queues, of its policy's types.
pub type SessionEvent<H> = EventWithMetadata<
    <<H as InvokingSession>::Policy as StatePolicy>::Event,
    <<H as InvokingSession>::Policy as StatePolicy>::Payload,
>;

/// What the generated invocations of a session ask of the session that invoked
/// the child: the queues the child's events and its errors reach,
/// and what a child is given when it starts. One interface for the two hosts a
/// generated policy runs under, `EngineState` and the run of a machine printed
/// as its own transition body (`CompiledRun`, docs/adr/0168, stage 2, step 5),
/// so the policy's starts, ticks and drains of its children are one body for
/// both forms of its machine. The method names are the engine's own, which the
/// templates call them by.
///
/// A session that answers it is one that invokes: a host has no use for it.
pub trait InvokingSession {
    /// The policy of the session that invoked the child.
    type Policy: StatePolicy;

    /// Put `event`, an error the invocation raised for this session, on its
    /// internal queue, as [`EngineState::raise`] does.
    fn raise(&mut self, event: SessionEvent<Self>);

    /// Put `event`, an event the child sent `#_parent` or its
    /// `done.invoke.<id>`, on this session's external queue, as
    /// [`EngineState::raise_external_with_meta`] does.
    fn raise_external_with_meta(&mut self, event: SessionEvent<Self>);

    /// Raise `event`, an `error.*` event an invocation raised for this
    /// session, with the `reason` and the `detail` it records, the event
    /// built in this call's frame, as [`EngineState::raise_platform_error`]
    /// builds it (docs/adr/0175, D8): the call the generated invocations raise
    /// an error by.
    fn raise_platform_error(
        &mut self,
        event: <Self::Policy as StatePolicy>::Event,
        reason: crate::ErrorReason,
        detail: &str,
    );

    /// The clock a child started now reads, this session's own, as
    /// [`EngineState::clock`] answers.
    fn clock(&self) -> SceClock;

    /// The buffer the child about to start sends its `#_parent` events into,
    /// as [`EngineState::get_external_queue_handle`] makes it.
    fn get_external_queue_handle(&self) -> ParentEventQueue;

    /// Give `child`, which the invoke `invoke_id` is starting from the
    /// document whose stem is `document`, the Mesh router this session's
    /// factory answers, as [`EngineState::start_child_mesh`] does.
    fn start_child_mesh<Q: StatePolicy>(
        &mut self,
        child: &mut Engine<Q>,
        invoke_id: &str,
        document: &str,
    );

    /// Hand `child` the host invokers of this session's tree, as
    /// [`EngineState::share_host_invokers_with`] does.
    fn share_host_invokers_with<Q: StatePolicy>(&self, child: &mut Engine<Q>);

    /// Put `child`'s inbox in this session's tree's directory, as
    /// [`EngineState::share_tree_inboxes_with`] does.
    fn share_tree_inboxes_with<Q: StatePolicy>(&self, child: &mut Engine<Q>);
}

/// The engine's state answers every call by its own method of the same name.
impl<P: StatePolicy> InvokingSession for EngineState<P> {
    type Policy = P;

    fn raise(&mut self, event: SessionEvent<Self>) {
        EngineState::<P>::raise(self, event);
    }

    fn raise_external_with_meta(&mut self, event: SessionEvent<Self>) {
        EngineState::<P>::raise_external_with_meta(self, event);
    }

    fn raise_platform_error(&mut self, event: P::Event, reason: crate::ErrorReason, detail: &str) {
        EngineState::<P>::raise_platform_error(self, event, reason, detail);
    }

    fn clock(&self) -> SceClock {
        EngineState::<P>::clock(self)
    }

    fn get_external_queue_handle(&self) -> ParentEventQueue {
        EngineState::<P>::get_external_queue_handle(self)
    }

    fn start_child_mesh<Q: StatePolicy>(
        &mut self,
        child: &mut Engine<Q>,
        invoke_id: &str,
        document: &str,
    ) {
        EngineState::<P>::start_child_mesh(self, child, invoke_id, document);
    }

    fn share_host_invokers_with<Q: StatePolicy>(&self, child: &mut Engine<Q>) {
        EngineState::<P>::share_host_invokers_with(self, child);
    }

    fn share_tree_inboxes_with<Q: StatePolicy>(&self, child: &mut Engine<Q>) {
        EngineState::<P>::share_tree_inboxes_with(self, child);
    }
}

/// docs/adr/0045, section 3: refuse the save of the child the invoke
/// `invoke_id` started while an event it sent to `#_parent` is still in its
/// buffer, `queue`, neither in the child's past nor in the parent's queue.
///
/// The generated parent drains the buffer after every drive of the child, so a
/// tree saved at a boundary of its root holds nothing in transit, and this is
/// never reached by generated code: a refusal is a defect of the generator,
/// never a timing a host can meet, and leaving the event out would lose it.
pub fn nothing_in_transit(
    queue: &Option<ParentEventQueue>,
    invoke_id: &str,
) -> Result<(), crate::saved_state::StateRefusal> {
    let held = queue
        .as_ref()
        .map_or(0, |q| q.lock().expect(PARENT_QUEUE_HELD).len());
    if held == 0 {
        Ok(())
    } else {
        Err(crate::saved_state::StateRefusal::new(format!(
            "{held} event(s) the child '{invoke_id}' sent to its parent are in transit, which \
             the generated parent drains after every drive of its child"
        )))
    }
}

/// Why a child's buffer of events for its parent can always be locked: no
/// thread holds it across a panic, so a poisoned one is a defect.
const PARENT_QUEUE_HELD: &str =
    "a child's buffer of events for its parent is never held across a panic";

/// §scxml-6.4: Drain child-to-parent events and raise them in the parent engine.
///
/// 1:1 port of the C++ event draining pattern from `InvokeProcessingAlgorithms`.
/// Replaces 3 inline code blocks per invoke (after init, before tick, after tick).
///
/// # Arguments
/// - `queue`: child's `parent_external_queue` (populated by child's `#_parent` send)
/// - `active_invokes`: parent's active invoke tracking map
/// - `invoke_key`: invoke element ID (e.g., `"_invoke_0"`) to look up metadata
/// - `engine`: the parent's session, the engine's state or a compiled run,
///   for `raise_external_with_meta`
pub fn drain_and_raise_child_events<H: InvokingSession>(
    queue: &Option<ParentEventQueue>,
    active_invokes: &HashMap<String, ChildSession>,
    invoke_key: &str,
    engine: &mut H,
) {
    let parent_events: Vec<(String, String)> = if let Some(ref q) = queue {
        let mut locked = q.lock().unwrap();
        locked.drain(..).collect()
    } else {
        Vec::new()
    };

    for (ev_name, ev_data) in parent_events {
        // §scxml-3.12.1 + §scxml-5.10: the child names the event, and its names are
        // not the parent's, so one the parent does not write reaches it as the
        // event of the longest prefix it does, under the name the child sent.
        // docs/adr/0090, section 2: the SCXML processor writes the child's
        // published location as the origin, and its id as the sender the
        // parent's `<finalize>` finds it by.
        let child = active_invokes.get(invoke_key);
        let sender = child.map_or("", |cs| cs.session_id.as_str());
        let mut metadata = EventMetadata::sent_by_session("", sender);
        metadata.data = ev_data;
        metadata.invoke_id = child.map_or_else(String::new, |cs| cs.invoke_id.clone());
        if let Some(meta) = EngineState::<H::Policy>::arriving_event(&ev_name, metadata) {
            engine.raise_external_with_meta(meta);
        }
    }
}

/// §scxml-6.4: Raise done.invoke event when child reaches final state.
///
/// Tries specific `done.invoke.{invoke_id}` first, falls back to generic `done.invoke`.
/// This handles both event naming patterns at runtime, replacing conditional template logic.
///
/// `donedata` is the child's stashed top-level `<final>` payload (from
/// [`EngineState::donedata_at_final`](crate::EngineState::donedata_at_final)). It is
/// lifted onto `_event.data` per §scxml-5.5 + 6.3.1. Pass an empty string
/// when the child has no `<donedata>`. `engine` is the parent's session, the
/// engine's state or a compiled run.
pub fn raise_done_invoke<H: InvokingSession>(invoke_id: &str, donedata: String, engine: &mut H) {
    let specific = format!("done.invoke.{}", invoke_id);
    // §scxml-5.10: `_event.name` is the specific name, whichever descriptor of the
    // document (`done.invoke.<id>`, `done.invoke`, `done`) it was matched through.
    let metadata = EventMetadata {
        invoke_id: invoke_id.to_string(),
        data: donedata,
        ..Default::default()
    };
    if let Some(meta) = EngineState::<H::Policy>::arriving_event(&specific, metadata) {
        engine.raise_external_with_meta(meta);
    }
}

/// Start `child`, a session this one invokes, once it was given its clock,
/// its Mesh router, the tree's host invokers and the tree's inboxes.
///
/// The child establishes its script session as the first step of its start
/// (docs/adr/0096). A child whose session cannot be established is refused
/// its start, and what it was given is withdrawn: its router is told the
/// session ended and its inbox leaves the tree's directory. The failure, as a
/// [`ScriptSessionFailure`](crate::ScriptSessionFailure) whatever the child's
/// policy names it, is for the generated parent, which keeps no child and
/// raises `error.execution` naming the invoke and the step that failed.
pub fn start_child<Q: StatePolicy>(
    child: &mut Engine<Q>,
) -> Result<(), crate::ScriptSessionFailure> {
    match child.initialize() {
        Ok(()) => Ok(()),
        Err(failure) => {
            child.withdraw_unstarted_child();
            Err(failure.into())
        }
    }
}

/// §scxml-6.4: the values an invoking session handed a child session, by name,
/// held by the child until its start takes them (docs/adr/0098).
///
/// The parent hands every name its `<param>`s and `namelist` evaluated. Which
/// of them the child takes is the child's to decide, because only the child's
/// own document says what its top-level `<data>` are: its start takes the
/// value handed under the id of each top-level `<data>` it declares, as that
/// `<data>`'s initial value in place of its own, which is then not evaluated.
/// A value no top-level `<data>` takes is dropped with this set when the start
/// ends, and is never added to the child's datamodel. A state's `<data>` takes
/// nothing from it.
#[derive(Debug, Default)]
pub struct HandedValues {
    values: Vec<(String, crate::scripting::ScriptValue)>,
}

impl HandedValues {
    /// Hand `value` under `name`. A name handed again holds the later value,
    /// as the later of two `<param>`s of one name is evaluated last.
    pub fn hand(&mut self, name: &str, value: crate::scripting::ScriptValue) {
        match self.values.iter_mut().find(|(held, _)| held == name) {
            Some((_, held)) => *held = value,
            None => self.values.push((name.to_string(), value)),
        }
    }

    /// The value handed under `id`, taken out of the set: the initial value of
    /// the top-level `<data>` of that id, or `None` when nothing was handed
    /// under it and the `<data>` takes its own.
    pub fn take(&mut self, id: &str) -> Option<crate::scripting::ScriptValue> {
        let at = self.values.iter().position(|(name, _)| name == id)?;
        Some(self.values.swap_remove(at).1)
    }

    /// Whether no value is held: nothing was handed, or the start took or
    /// dropped all of it.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// §scxml-6.4 + SCE_ACCEPTED_SUBSET.md §2.13: the stem of the document a
/// hybrid `<invoke>`'s evaluated `srcexpr` names — what the value is matched
/// against the declared `sce:candidates` by.
///
/// An expression is free to compute `file:x.scxml`, `./x.scxml`, an absolute
/// path or a Windows one for the same document, so the value is reduced to
/// what the build named the generated child by: the last path segment, without
/// a `file:` scheme and without its extension. A leading dot is a name, not an
/// extension — the reading `Path::file_stem` gives the candidate's stem when
/// the build derives it (`InvokeCandidate::from_path` in `sce-build`) — so the
/// two cannot disagree about which document a value names.
///
/// One derivation for every generated hybrid invoke: each template used to
/// carry its own copy of these four steps.
pub fn document_stem(value: &str) -> &str {
    let name = value
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(value)
        .trim_start_matches("file:");
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::{document_stem, HandedValues};
    use crate::json::{parse, Value};
    use crate::scripting::ScriptValue;

    #[test]
    fn a_handed_value_is_taken_once_by_its_id() {
        let mut handed = HandedValues::default();
        handed.hand("seen", ScriptValue::Int(7));
        handed.hand("other", ScriptValue::String("x".to_string()));
        assert_eq!(handed.take("seen"), Some(ScriptValue::Int(7)));
        assert_eq!(
            handed.take("seen"),
            None,
            "a value is the initial value of one <data> and is taken once"
        );
        assert!(!handed.is_empty(), "`other` is still held");
    }

    #[test]
    fn an_id_nothing_was_handed_under_takes_nothing() {
        let mut handed = HandedValues::default();
        handed.hand("seen", ScriptValue::Int(7));
        assert_eq!(handed.take("unseen"), None);
        assert_eq!(handed.take("seen"), Some(ScriptValue::Int(7)));
        assert!(handed.is_empty());
    }

    #[test]
    fn a_name_handed_twice_holds_the_later_value() {
        let mut handed = HandedValues::default();
        handed.hand("seen", ScriptValue::Int(1));
        handed.hand("seen", ScriptValue::Int(2));
        assert_eq!(handed.take("seen"), Some(ScriptValue::Int(2)));
        assert!(
            handed.is_empty(),
            "the second value replaced the first, so one value was held"
        );
    }

    /// tests/document_stem/document_stem.json: the cases every engine's reader
    /// of a hybrid invoke's value, and the build's reader of each candidate,
    /// are measured against, read with this crate's own JSON parser.
    #[test]
    fn a_value_is_reduced_to_the_one_stem_every_engine_reduces_it_to() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/document_stem/document_stem.json"
        );
        let table = std::fs::read_to_string(path).expect("the shared document-stem table");
        let Value::Object(members) = parse(&table).expect("the table is JSON") else {
            panic!("the table is an object");
        };
        let Some((_, Value::Array(cases))) = members.iter().find(|(key, _)| key == "cases") else {
            panic!("the table has cases");
        };
        assert!(cases.len() >= 15, "the table lost cases: {}", cases.len());
        for case in cases {
            let Value::Object(fields) = case else {
                panic!("a case is an object");
            };
            let text = |name: &str| match fields.iter().find(|(key, _)| key == name) {
                Some((_, Value::Text(text))) => text.as_str(),
                other => panic!("a case's {name} is text, got {other:?}"),
            };
            assert_eq!(
                document_stem(text("value")),
                text("stem"),
                "{}: {:?}",
                text("name"),
                text("value")
            );
        }
    }
}
