// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The image of a test suite (docs/adr/0242, D3): the binary surface the
//! documents of a suite are read into, whose layout docs/SCE_SUITE_IMAGE.md
//! states.
//!
//! The image holds, for each component, the rows of [`DocumentTables::of`] in
//! the bits of docs/adr/0224 section 1 (the ones `sce/engine/tables.h` reads),
//! the selection rows over the component's events, and the bounds of a
//! microstep; the descriptors of the types its documents reach; the tables of
//! the configurations, the test cases and the suite; and its provenance. The
//! same documents and the same provenance give the same bytes.

use std::collections::BTreeMap;
use std::fmt;

use crate::document_tables::{DocumentTables, StateKind, TablesError, TargetRef};
use crate::microstep_bounds::MicrostepBounds;
use crate::model::SCXMLModel;
use program::{ImageProgram, StateProgram, TransitionProgram};
use template::ImageTemplate;

mod codec;
pub mod codec_program;
pub mod program;
pub mod tables;
pub mod template;
pub mod types;

use tables::{ImageConfiguration, ImageSuiteTable, ImageTestCase};
use types::TypeDescriptor;

/// The version of the layout this build writes and reads.
pub const SUITE_IMAGE_VERSION: u16 = 1;

/// The stability of the surface, which docs/SCE_SUITE_IMAGE.md states in its
/// `x-sce-schema-status` line (SCE_WIRE_CONTRACTS.md).
pub const SUITE_IMAGE_STATUS: &str = "pre-release";

/// The first eight bytes of an image.
pub const MAGIC: [u8; 8] = *b"SCE-IMG\0";

/// The id a field holds where a state, a history or a transition is absent
/// (`SCE_ENGINE_ABSENT`).
pub const ABSENT: u16 = 0x3FFF;
/// A transition's targets when it has none (`SCE_TARGET_NONE`).
pub const TARGET_NONE: u16 = 0x7FFF;
/// The bit of a target that names a history (`SCE_ENGINE_HISTORY_BIT`), and of
/// a history row's parent that says the history is deep.
pub const TOP_BIT: u16 = 0x8000;
/// The bit of a transition's targets that says they are a list of the pool
/// (`SCE_ENGINE_LIST_BIT`), and of a transition's source that says it has
/// content (`SCE_ENGINE_CONTENT_BIT`).
pub const SECOND_BIT: u16 = 0x4000;

/// Why an image cannot be made or read.
#[derive(Debug)]
pub enum ImageError {
    /// The document's tables could not be built.
    Tables(TablesError),
    /// A table is past what the image's rows number.
    TooLarge(&'static str),
    /// The documents hold what the image has no form for (docs/adr/0242, D2).
    Unsupported(String),
    /// The bytes are not an image this build reads.
    Malformed(String),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Tables(error) => write!(f, "{error}"),
            ImageError::TooLarge(what) => write!(f, "{what} is past what a suite image numbers"),
            ImageError::Unsupported(why) => write!(f, "{why}"),
            ImageError::Malformed(why) => write!(f, "not a suite image: {why}"),
        }
    }
}

impl std::error::Error for ImageError {}

impl From<TablesError> for ImageError {
    fn from(error: TablesError) -> Self {
        ImageError::Tables(error)
    }
}

/// Which generator made an image and from which documents, each as the digest
/// its producer names it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    /// The digest of the generator's source closure (docs/adr/0097, section 7).
    pub generator: String,
    /// The digest of the suite's document closure.
    pub documents: String,
}

/// A state's row, in the bits of `sce_state_row_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageState {
    pub name: String,
    pub parent: u16,
    pub last_descendant: u16,
    /// The kind in the two top bits, over the initial transition.
    pub kind_initial: u16,
}

/// A history's row, in the bits of `sce_history_row_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageHistory {
    pub name: String,
    /// The parent, with the deep flag in the top bit.
    pub deep_parent: u16,
    pub default_transition: u16,
}

/// A transition's row, in the bits of `sce_transition_row_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageTransition {
    /// The source, with the internal flag in the top bit and the content flag
    /// in the one below it.
    pub flags_source: u16,
    /// A state, a history, `TARGET_NONE`, or a position of the pool.
    pub targets: u16,
}

/// The rows of `sce_selection_rows_t`, whose events are the component's own
/// (the position in [`ImageComponent::events`] plus one, 0 the null event).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTriggers {
    pub first_written: Vec<u16>,
    /// For each transition, the position of its list in `trigger_events`, or
    /// [`ABSENT`] for one no event enables.
    pub triggers: Vec<u16>,
    /// Each distinct list once: its length, then its events, ascending.
    pub trigger_events: Vec<u16>,
}

/// One `<invoke>` of a PTC: entering the state and staying in it to the end of
/// the macrostep creates the PTC, and leaving it removes it (P9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInvocation {
    /// The state, by its row.
    pub state: u16,
    /// The PTC's name in the configuration.
    pub ptc: String,
}

/// The structure of one test component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageComponent {
    pub name: String,
    /// The events, in ascending order of their names.
    pub events: Vec<String>,
    pub states: Vec<ImageState>,
    pub histories: Vec<ImageHistory>,
    pub transitions: Vec<ImageTransition>,
    /// The lists of targets a transition names by a position: a count, then
    /// the targets.
    pub pool: Vec<u16>,
    pub initial: u16,
    pub bounds: MicrostepBounds,
    /// The microsteps a macrostep of the component is cut at: the length its
    /// document is proven to take (docs/adr/0242, D6).
    pub ceiling: u32,
    /// The PTCs the component creates, each with the state that invokes it
    /// (P9), in document order.
    pub invocations: Vec<ImageInvocation>,
    pub selection: ImageTriggers,
    /// What runs in each state and on each transition ([`program`]).
    pub program: ImageProgram,
}

/// A suite image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuiteImage {
    pub provenance: Provenance,
    /// The descriptors every other table names types by.
    pub types: Vec<TypeDescriptor>,
    pub components: Vec<ImageComponent>,
    pub configurations: Vec<ImageConfiguration>,
    pub test_cases: Vec<ImageTestCase>,
    /// The suite, where the image is of one.
    pub suite: Option<ImageSuiteTable>,
    /// The templates the components send and receive by, each by its name.
    pub templates: Vec<ImageTemplate>,
}

fn narrow(number: usize, what: &'static str) -> Result<u16, ImageError> {
    u16::try_from(number)
        .ok()
        .filter(|&n| n < ABSENT)
        .ok_or(ImageError::TooLarge(what))
}

fn kind_bits(kind: StateKind) -> u16 {
    match kind {
        StateKind::Atomic => 0,
        StateKind::Compound => 1,
        StateKind::Parallel => 2,
        StateKind::Final => 3,
    }
}

fn target_word(target: TargetRef) -> u16 {
    match target {
        TargetRef::State(state) => state,
        TargetRef::History(history) => history | TOP_BIT,
    }
}

/// A list of `u16`s in `pool`, its length first, written once for each distinct
/// list; returns its position.
fn pooled(
    list: &[u16],
    pool: &mut Vec<u16>,
    seen: &mut BTreeMap<Vec<u16>, u16>,
    what: &'static str,
) -> Result<u16, ImageError> {
    if let Some(&position) = seen.get(list) {
        return Ok(position);
    }
    let position = narrow(pool.len(), what)?;
    pool.push(narrow(list.len(), what)?);
    pool.extend_from_slice(list);
    seen.insert(list.to_vec(), position);
    Ok(position)
}

impl ImageComponent {
    /// The rows of `model`, a test component as the lowering of §12.3 leaves it
    /// (`test_component::snapshot::lower`), named `name`.
    pub fn of(name: &str, model: &SCXMLModel) -> Result<Self, ImageError> {
        let tables = DocumentTables::of(model)?;
        let events: Vec<&str> = model.events.iter().map(String::as_str).collect();
        let selection = tables.selection(model, &events)?;
        let null = narrow(events.len(), "the events")?;

        let states = tables
            .states
            .iter()
            .map(|row| ImageState {
                name: row.id.clone(),
                parent: row.parent.unwrap_or(ABSENT),
                last_descendant: row.last_descendant,
                kind_initial: (kind_bits(row.kind) << 14) | row.initial.unwrap_or(ABSENT),
            })
            .collect();
        let histories = tables
            .histories
            .iter()
            .map(|row| ImageHistory {
                name: row.id.clone(),
                deep_parent: row.parent | if row.deep { TOP_BIT } else { 0 },
                default_transition: row.default,
            })
            .collect();

        let mut pool = Vec::new();
        let mut target_lists = BTreeMap::new();
        let transitions = tables
            .transitions
            .iter()
            .map(|row| {
                let targets = &tables.targets[row.targets.range()];
                let word = match targets {
                    [] => TARGET_NONE,
                    [only] => target_word(*only),
                    several => {
                        let list: Vec<u16> = several.iter().copied().map(target_word).collect();
                        let position =
                            pooled(&list, &mut pool, &mut target_lists, "the pool of targets")?;
                        position | SECOND_BIT
                    }
                };
                let internal = if row.internal { TOP_BIT } else { 0 };
                let content = if row.has_content { SECOND_BIT } else { 0 };
                Ok(ImageTransition {
                    flags_source: row.source.unwrap_or(ABSENT) | internal | content,
                    targets: word,
                })
            })
            .collect::<Result<Vec<_>, ImageError>>()?;

        let mut trigger_events = Vec::new();
        let mut event_lists = BTreeMap::new();
        let triggers = selection
            .triggers
            .iter()
            .map(|numbers| {
                if numbers.is_empty() {
                    return Ok(ABSENT);
                }
                let mut list: Vec<u16> = numbers
                    .iter()
                    .map(|&event| if event == null { 0 } else { event + 1 })
                    .collect();
                list.sort_unstable();
                pooled(
                    &list,
                    &mut trigger_events,
                    &mut event_lists,
                    "the lists of triggering events",
                )
            })
            .collect::<Result<Vec<_>, ImageError>>()?;

        let invocations = model
            .test_component
            .iter()
            .flat_map(|profile| &profile.invocations)
            .map(|invocation| {
                let state = tables
                    .states
                    .iter()
                    .position(|row| row.id == invocation.state)
                    .ok_or_else(|| {
                        malformed(format!(
                            "an invocation of the state '{}', which has no row",
                            invocation.state
                        ))
                    })?;
                let ptc = invocation.id.clone().ok_or_else(|| {
                    ImageError::Unsupported(format!(
                        "an <invoke> in the state '{}' names no PTC by an `id`",
                        invocation.state
                    ))
                })?;
                Ok(ImageInvocation {
                    state: narrow(state, "the states")?,
                    ptc,
                })
            })
            .collect::<Result<Vec<_>, ImageError>>()?;
        let ceiling = crate::test_component::macrostep_ceiling(model)
            .map_err(|why| ImageError::Unsupported(why.to_string()))?;

        Ok(ImageComponent {
            name: name.to_string(),
            events: events.into_iter().map(str::to_string).collect(),
            states,
            histories,
            transitions,
            pool,
            initial: tables.initial,
            bounds: tables.bounds,
            ceiling,
            invocations,
            selection: ImageTriggers {
                first_written: selection.first_written,
                triggers,
                trigger_events,
            },
            program: ImageProgram {
                variables: Vec::new(),
                states: vec![StateProgram::default(); tables.states.len()],
                transitions: vec![TransitionProgram::default(); tables.transitions.len()],
            },
        })
    }
}

fn malformed(why: impl Into<String>) -> ImageError {
    ImageError::Malformed(why.into())
}

impl ImageComponent {
    /// Every number a row holds names a row that is there.
    fn check(&self) -> Result<(), ImageError> {
        let states = self.states.len();
        let histories = self.histories.len();
        let transitions = self.transitions.len();
        let state = |id: u16| usize::from(id) < states;
        let state_or_absent = |id: u16| id == ABSENT || state(id);
        let transition = |id: u16| usize::from(id) < transitions;
        if !self
            .invocations
            .iter()
            .all(|invocation| state(invocation.state))
        {
            return Err(malformed("an invocation in a state that is not there"));
        }
        let target = |word: u16| {
            if word & TOP_BIT != 0 {
                usize::from(word & !TOP_BIT) < histories
            } else {
                state(word)
            }
        };
        let list_of = |list: &[u16], at: u16, holds: &dyn Fn(u16) -> bool| {
            list.get(usize::from(at)).is_some_and(|&count| {
                let first = usize::from(at) + 1;
                list.get(first..first + usize::from(count))
                    .is_some_and(|entries| entries.iter().all(|&entry| holds(entry)))
            })
        };
        let check = |ok: bool, what: &str| {
            if ok {
                Ok(())
            } else {
                Err(malformed(format!(
                    "the component '{}' holds {what}",
                    self.name
                )))
            }
        };

        check(
            self.program.states.len() == states,
            "a program that is not one for each state",
        )?;
        check(
            self.program.transitions.len() == transitions,
            "a program that is not one for each transition",
        )?;

        for row in &self.states {
            let initial = row.kind_initial & !(TOP_BIT | SECOND_BIT);
            check(
                state_or_absent(row.parent)
                    && state(row.last_descendant)
                    && (initial == ABSENT || transition(initial)),
                "a state row that names what is not there",
            )?;
        }
        for row in &self.histories {
            check(
                state(row.deep_parent & !TOP_BIT) && transition(row.default_transition),
                "a history row that names what is not there",
            )?;
        }
        for row in &self.transitions {
            let source = row.flags_source & !(TOP_BIT | SECOND_BIT);
            let targets = if row.targets == TARGET_NONE {
                true
            } else if row.targets & SECOND_BIT != 0 && row.targets & TOP_BIT == 0 {
                list_of(&self.pool, row.targets & !SECOND_BIT, &target)
            } else {
                target(row.targets)
            };
            check(
                state_or_absent(source) && targets,
                "a transition row that names what is not there",
            )?;
        }
        check(
            transition(self.initial),
            "an initial transition that is not there",
        )?;

        let events = self.events.len();
        let selection = &self.selection;
        check(
            selection.first_written.len() == states + 1
                && selection
                    .first_written
                    .iter()
                    .all(|&first| usize::from(first) <= transitions)
                && selection.triggers.len() == transitions,
            "selection rows of another size",
        )?;
        for &at in &selection.triggers {
            check(
                at == ABSENT
                    || list_of(&selection.trigger_events, at, &|event| {
                        usize::from(event) <= events
                    }),
                "a list of events that is not there",
            )?;
        }
        Ok(())
    }
}
