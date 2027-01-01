// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The image of a test suite (docs/adr/0242, D3): the binary surface the
//! documents of a suite are read into, whose layout docs/SCE_SUITE_IMAGE.md
//! states.
//!
//! The image holds, for each component, the rows of [`DocumentTables::of`] in
//! the bits of docs/adr/0224 section 1 (the ones `sce/engine/tables.h` reads),
//! the selection rows over the component's events, and the bounds of a
//! microstep; and its provenance. The same component and the same provenance
//! give the same bytes.

use std::collections::BTreeMap;
use std::fmt;

use crate::document_tables::{DocumentTables, StateKind, TablesError, TargetRef};
use crate::microstep_bounds::MicrostepBounds;
use crate::model::SCXMLModel;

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

const SECTION_STRINGS: u32 = 1;
const SECTION_PROVENANCE: u32 = 2;
const SECTION_COMPONENTS: u32 = 3;
const SECTIONS: [u32; 3] = [SECTION_STRINGS, SECTION_PROVENANCE, SECTION_COMPONENTS];

/// Why an image cannot be made or read.
#[derive(Debug)]
pub enum ImageError {
    /// The document's tables could not be built.
    Tables(TablesError),
    /// A table is past what the image's rows number.
    TooLarge(&'static str),
    /// The bytes are not an image this build reads.
    Malformed(String),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Tables(error) => write!(f, "{error}"),
            ImageError::TooLarge(what) => write!(f, "{what} is past what a suite image numbers"),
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
pub struct ImageSelection {
    pub first_written: Vec<u16>,
    /// For each transition, the position of its list in `trigger_events`, or
    /// [`ABSENT`] for one no event enables.
    pub triggers: Vec<u16>,
    /// Each distinct list once: its length, then its events, ascending.
    pub trigger_events: Vec<u16>,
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
    pub selection: ImageSelection,
}

/// A suite image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuiteImage {
    pub provenance: Provenance,
    pub components: Vec<ImageComponent>,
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

        Ok(ImageComponent {
            name: name.to_string(),
            events: events.into_iter().map(str::to_string).collect(),
            states,
            histories,
            transitions,
            pool,
            initial: tables.initial,
            bounds: tables.bounds,
            selection: ImageSelection {
                first_written: selection.first_written,
                triggers,
                trigger_events,
            },
        })
    }
}

/// The strings of an image, each once, in the order they are first written.
#[derive(Default)]
struct Interner<'a> {
    strings: Vec<&'a str>,
    index: BTreeMap<&'a str, u32>,
}

impl<'a> Interner<'a> {
    fn put(&mut self, text: &'a str) -> u32 {
        let next = self.strings.len() as u32;
        let number = *self.index.entry(text).or_insert(next);
        if number == next {
            self.strings.push(text);
        }
        number
    }
}

fn put_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_count(out: &mut Vec<u8>, count: usize) -> Result<(), ImageError> {
    put_u32(
        out,
        u32::try_from(count).map_err(|_| ImageError::TooLarge("a list"))?,
    );
    Ok(())
}

fn put_words(out: &mut Vec<u8>, words: &[u16]) -> Result<(), ImageError> {
    put_count(out, words.len())?;
    for &word in words {
        put_u16(out, word);
    }
    Ok(())
}

impl SuiteImage {
    /// The image's bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ImageError> {
        let mut strings = Interner::default();
        let mut provenance = Vec::new();
        put_u32(&mut provenance, strings.put(&self.provenance.generator));
        put_u32(&mut provenance, strings.put(&self.provenance.documents));

        let mut components = Vec::new();
        put_count(&mut components, self.components.len())?;
        for component in &self.components {
            put_u32(&mut components, strings.put(&component.name));
            put_count(&mut components, component.events.len())?;
            for event in &component.events {
                put_u32(&mut components, strings.put(event));
            }
            put_count(&mut components, component.states.len())?;
            for state in &component.states {
                put_u32(&mut components, strings.put(&state.name));
                put_u16(&mut components, state.parent);
                put_u16(&mut components, state.last_descendant);
                put_u16(&mut components, state.kind_initial);
            }
            put_count(&mut components, component.histories.len())?;
            for history in &component.histories {
                put_u32(&mut components, strings.put(&history.name));
                put_u16(&mut components, history.deep_parent);
                put_u16(&mut components, history.default_transition);
            }
            put_count(&mut components, component.transitions.len())?;
            for transition in &component.transitions {
                put_u16(&mut components, transition.flags_source);
                put_u16(&mut components, transition.targets);
            }
            put_words(&mut components, &component.pool)?;
            put_u16(&mut components, component.initial);
            let bounds = &component.bounds;
            for bound in [
                bounds.configuration,
                bounds.enabled,
                bounds.history_defaults,
                bounds.depth,
                bounds.entry_walk,
            ] {
                put_count(&mut components, bound)?;
            }
            put_words(&mut components, &component.selection.first_written)?;
            put_words(&mut components, &component.selection.triggers)?;
            put_words(&mut components, &component.selection.trigger_events)?;
        }

        let mut table = Vec::new();
        put_count(&mut table, strings.strings.len())?;
        for text in &strings.strings {
            put_count(&mut table, text.len())?;
            table.extend_from_slice(text.as_bytes());
        }

        let bodies = [table, provenance, components];
        let header = MAGIC.len() + 2 + 2 + 4 + SECTIONS.len() * 12;
        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC);
        put_u16(&mut out, SUITE_IMAGE_VERSION);
        put_u16(&mut out, 0);
        put_count(&mut out, SECTIONS.len())?;
        let mut offset = header;
        for (kind, body) in SECTIONS.iter().zip(&bodies) {
            put_u32(&mut out, *kind);
            put_count(&mut out, offset)?;
            put_count(&mut out, body.len())?;
            offset += body.len();
        }
        for body in &bodies {
            out.extend_from_slice(body);
        }
        Ok(out)
    }

    /// The image `bytes` hold. Refused where they are not a whole image of the
    /// version this build writes, or where a row names what is not there.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ImageError> {
        let mut header = Cursor::new(bytes);
        if header.take(MAGIC.len())? != MAGIC {
            return Err(malformed("the magic number"));
        }
        let version = header.u16()?;
        if version != SUITE_IMAGE_VERSION {
            return Err(malformed(format!(
                "version {version}, where {SUITE_IMAGE_VERSION} is read"
            )));
        }
        if header.u16()? != 0 {
            return Err(malformed("unknown flags"));
        }
        if header.u32()? as usize != SECTIONS.len() {
            return Err(malformed("the number of sections"));
        }
        let mut bodies = Vec::with_capacity(SECTIONS.len());
        let mut expected = MAGIC.len() + 2 + 2 + 4 + SECTIONS.len() * 12;
        for kind in SECTIONS {
            if header.u32()? != kind {
                return Err(malformed("the order of the sections"));
            }
            let offset = header.u32()? as usize;
            let length = header.u32()? as usize;
            if offset != expected {
                return Err(malformed("a section is not where the one before ends"));
            }
            let end = offset
                .checked_add(length)
                .ok_or_else(|| malformed("a section's length"))?;
            let body = bytes
                .get(offset..end)
                .ok_or_else(|| malformed("a section runs past the end"))?;
            bodies.push(body);
            expected = end;
        }
        if expected != bytes.len() {
            return Err(malformed("bytes after the last section"));
        }

        let mut table = Cursor::new(bodies[0]);
        let mut strings = Vec::new();
        for _ in 0..table.u32()? {
            let length = table.u32()? as usize;
            let text = std::str::from_utf8(table.take(length)?)
                .map_err(|_| malformed("a string that is not UTF-8"))?;
            strings.push(text.to_string());
        }
        table.end()?;

        let mut section = Cursor::new(bodies[1]);
        let provenance = Provenance {
            generator: section.string(&strings)?,
            documents: section.string(&strings)?,
        };
        section.end()?;

        let mut section = Cursor::new(bodies[2]);
        let mut components = Vec::new();
        for _ in 0..section.u32()? {
            components.push(section.component(&strings)?);
        }
        section.end()?;

        Ok(SuiteImage {
            provenance,
            components,
        })
    }
}

fn malformed(why: impl Into<String>) -> ImageError {
    ImageError::Malformed(why.into())
}

/// A reader of one section.
struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn new(rest: &'a [u8]) -> Self {
        Self { rest }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8], ImageError> {
        if length > self.rest.len() {
            return Err(malformed("it ends early"));
        }
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        Ok(taken)
    }

    fn u16(&mut self) -> Result<u16, ImageError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn u32(&mut self) -> Result<u32, ImageError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn string(&mut self, strings: &[String]) -> Result<String, ImageError> {
        let number = self.u32()? as usize;
        strings
            .get(number)
            .cloned()
            .ok_or_else(|| malformed("a string the table does not hold"))
    }

    fn words(&mut self) -> Result<Vec<u16>, ImageError> {
        let mut words = Vec::new();
        for _ in 0..self.u32()? {
            words.push(self.u16()?);
        }
        Ok(words)
    }

    fn component(&mut self, strings: &[String]) -> Result<ImageComponent, ImageError> {
        let name = self.string(strings)?;
        let mut events = Vec::new();
        for _ in 0..self.u32()? {
            events.push(self.string(strings)?);
        }
        let mut states = Vec::new();
        for _ in 0..self.u32()? {
            states.push(ImageState {
                name: self.string(strings)?,
                parent: self.u16()?,
                last_descendant: self.u16()?,
                kind_initial: self.u16()?,
            });
        }
        let mut histories = Vec::new();
        for _ in 0..self.u32()? {
            histories.push(ImageHistory {
                name: self.string(strings)?,
                deep_parent: self.u16()?,
                default_transition: self.u16()?,
            });
        }
        let mut transitions = Vec::new();
        for _ in 0..self.u32()? {
            transitions.push(ImageTransition {
                flags_source: self.u16()?,
                targets: self.u16()?,
            });
        }
        let pool = self.words()?;
        let initial = self.u16()?;
        let bounds = MicrostepBounds {
            configuration: self.u32()? as usize,
            enabled: self.u32()? as usize,
            history_defaults: self.u32()? as usize,
            depth: self.u32()? as usize,
            entry_walk: self.u32()? as usize,
        };
        let selection = ImageSelection {
            first_written: self.words()?,
            triggers: self.words()?,
            trigger_events: self.words()?,
        };
        let component = ImageComponent {
            name,
            events,
            states,
            histories,
            transitions,
            pool,
            initial,
            bounds,
            selection,
        };
        component.check()?;
        Ok(component)
    }

    fn end(&self) -> Result<(), ImageError> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(malformed("a section holds bytes nothing reads"))
        }
    }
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
