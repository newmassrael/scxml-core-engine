// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The runtime's own records, deferred (docs/adr/0244).
//!
//! Each place the runtime reports on itself is an event declared once below
//! ([`events`]): a fixed number, a level, and the kinds of the values it
//! carries. A place hands a sink the number and the typed values
//! ([`Record`]), never text; the text a reader shows is the event's template,
//! which lives in the catalog SCE writes outside the image
//! (`sce-runtime.log-catalog.json` beside this crate's manifest,
//! [`catalog_json`]). A state or an event a record names travels as its
//! `StateId` or `EventId`, and the machine's name table (`<stem>.names.json`,
//! which `sce-codegen generate` writes beside each Rust machine) turns it back
//! into its name.
//!
//! An event is identified by the pair of its provider and its number. Every
//! record a [`LogSink`] is handed is of this crate's one provider,
//! [`PROVIDER`], so a record carries no provider of its own: the trait it
//! arrives through says whose it is.
//!
//! A number, once given, is never given to another event, and a number
//! retired with its event is listed in [`RETIRED`] and never given again: a
//! reader that decodes a record against a newer catalog reads the record the
//! older image wrote. A test holds every number given.
//!
//! # Which build carries what
//!
//! - Without the `log-sink` feature no place records anything: each call site
//!   compiles to a branch that is never taken, the image holds none of the
//!   templates, and nothing on the path formats.
//! - With `log-sink`, each place builds its typed values and hands them to
//!   the sink [`set_sink`] installed; with none installed it does nothing. No
//!   template and no name is in the image.
//! - With `log` (which asks for `log-sink`), a build with no sink installed
//!   writes each record to the `log` facade under the target `sce`, in the
//!   text it always had: the template of its event, with a state or an event
//!   written as the name the machine's policy gives it. That build holds the
//!   templates and the names, as it held the text before.

use crate::policy::StatePolicy;

/// The provider of every event this module declares: with an event's number,
/// what identifies the event.
pub const PROVIDER: &str = "sce-runtime";

/// The version of the catalog's format, its member `v`. It moves when the
/// format moves; a new event moves nothing.
pub const CATALOG_FORMAT_VERSION: u32 = 1;

/// How stable the catalog's and the name table's format is: their row of
/// `SCE_WIRE_CONTRACTS.md`, and the `x-sce-schema-status` of
/// `schemas/sce-log-decoding.v1.schema.json`.
pub const CATALOG_SCHEMA_STATUS: &str = "pre-release";

/// How severe a record is, by the number a record carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Level {
    /// The run departs from what the document says, or a host misuses it.
    Error = 1,
    /// Something a host may want to know before it is an error.
    Warn = 2,
    /// A fact of the run a host reads in normal operation.
    Info = 3,
    /// A step of the run, for following it.
    Debug = 4,
}

impl Level {
    /// Every level, in the order of its number.
    pub const ALL: [Level; 4] = [Level::Error, Level::Warn, Level::Info, Level::Debug];

    /// The name the catalog writes the level by.
    pub const fn name(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
        }
    }
}

/// The kind of one value a record carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum ArgKind {
    /// An unsigned integer of one byte.
    U8,
    /// An unsigned integer of two bytes.
    U16,
    /// An unsigned integer of four bytes.
    U32,
    /// An unsigned integer of eight bytes.
    U64,
    /// A signed integer of one byte.
    I8,
    /// A signed integer of two bytes.
    I16,
    /// A signed integer of four bytes.
    I32,
    /// A signed integer of eight bytes.
    I64,
    /// A text, UTF-8, of any length.
    Str,
    /// A state of the machine, by its `StateId`: a row of the name table's
    /// `states`.
    State,
    /// An event of the machine, by its `EventId`: a row of the name table's
    /// `events`.
    Event,
}

impl ArgKind {
    /// Every kind, in the order the catalog lists them.
    pub const ALL: [ArgKind; 11] = [
        ArgKind::U8,
        ArgKind::U16,
        ArgKind::U32,
        ArgKind::U64,
        ArgKind::I8,
        ArgKind::I16,
        ArgKind::I32,
        ArgKind::I64,
        ArgKind::Str,
        ArgKind::State,
        ArgKind::Event,
    ];

    /// The name the catalog writes the kind by.
    pub const fn name(self) -> &'static str {
        match self {
            ArgKind::U8 => "u8",
            ArgKind::U16 => "u16",
            ArgKind::U32 => "u32",
            ArgKind::U64 => "u64",
            ArgKind::I8 => "i8",
            ArgKind::I16 => "i16",
            ArgKind::I32 => "i32",
            ArgKind::I64 => "i64",
            ArgKind::Str => "str",
            ArgKind::State => "state",
            ArgKind::Event => "event",
        }
    }

    /// The width of a value of the kind in bytes; `None` for a text, whose
    /// length is its own.
    pub const fn width(self) -> Option<u8> {
        match self {
            ArgKind::U8 | ArgKind::I8 => Some(1),
            ArgKind::U16 | ArgKind::I16 | ArgKind::State | ArgKind::Event => Some(2),
            ArgKind::U32 | ArgKind::I32 => Some(4),
            ArgKind::U64 | ArgKind::I64 => Some(8),
            ArgKind::Str => None,
        }
    }

    /// Whether a value of the kind is a signed integer.
    pub const fn signed(self) -> bool {
        matches!(
            self,
            ArgKind::I8 | ArgKind::I16 | ArgKind::I32 | ArgKind::I64
        )
    }

    /// The member of a machine's name table a value of the kind is a row of;
    /// `None` for a kind that names nothing of the machine.
    pub const fn table(self) -> Option<&'static str> {
        match self {
            ArgKind::State => Some("states"),
            ArgKind::Event => Some("events"),
            _ => None,
        }
    }
}

/// A state or an event of a machine, by its number in the machine's tables.
///
/// In a build with the `log` feature it also holds the way to the name the
/// machine's policy gives it, which the facade writes; no other build holds
/// any name.
#[derive(Clone, Copy, Debug)]
pub struct Named {
    /// The `StateId` or `EventId`: the row of the name table.
    pub id: u16,
    #[cfg(feature = "log")]
    name: fn(u16) -> Option<&'static str>,
}

impl Named {
    /// `state` of the machine of policy `P`.
    pub fn state<P: StatePolicy>(state: P::State) -> Self {
        Named {
            id: P::state_id(state).0,
            #[cfg(feature = "log")]
            name: state_name::<P>,
        }
    }

    /// `event` of the machine of policy `P`.
    pub fn event<P: StatePolicy>(event: P::Event) -> Self {
        Named {
            id: P::event_id(event).0,
            #[cfg(feature = "log")]
            name: event_name::<P>,
        }
    }

    /// The name the machine's policy gives the state or the event.
    #[cfg(feature = "log")]
    pub fn name(&self) -> Option<&'static str> {
        (self.name)(self.id)
    }
}

/// The name policy `P` gives its state numbered `id`.
#[cfg(feature = "log")]
fn state_name<P: StatePolicy>(id: u16) -> Option<&'static str> {
    P::STATES
        .get(usize::from(id))
        .map(|state| P::get_state_name(*state))
}

/// The name policy `P` gives its event numbered `id`.
#[cfg(feature = "log")]
fn event_name<P: StatePolicy>(id: u16) -> Option<&'static str> {
    P::EVENTS
        .get(usize::from(id))
        .map(|event| P::get_event_name(*event))
}

/// One value a record carries, of the kind of the same name.
#[derive(Clone, Copy, Debug)]
pub enum LogArg<'a> {
    /// An [`ArgKind::U8`].
    U8(u8),
    /// An [`ArgKind::U16`].
    U16(u16),
    /// An [`ArgKind::U32`].
    U32(u32),
    /// An [`ArgKind::U64`].
    U64(u64),
    /// An [`ArgKind::I8`].
    I8(i8),
    /// An [`ArgKind::I16`].
    I16(i16),
    /// An [`ArgKind::I32`].
    I32(i32),
    /// An [`ArgKind::I64`].
    I64(i64),
    /// An [`ArgKind::Str`].
    Str(&'a str),
    /// An [`ArgKind::State`].
    State(Named),
    /// An [`ArgKind::Event`].
    Event(Named),
}

impl LogArg<'_> {
    /// The kind of the value.
    pub const fn kind(&self) -> ArgKind {
        match self {
            LogArg::U8(_) => ArgKind::U8,
            LogArg::U16(_) => ArgKind::U16,
            LogArg::U32(_) => ArgKind::U32,
            LogArg::U64(_) => ArgKind::U64,
            LogArg::I8(_) => ArgKind::I8,
            LogArg::I16(_) => ArgKind::I16,
            LogArg::I32(_) => ArgKind::I32,
            LogArg::I64(_) => ArgKind::I64,
            LogArg::Str(_) => ArgKind::Str,
            LogArg::State(_) => ArgKind::State,
            LogArg::Event(_) => ArgKind::Event,
        }
    }
}

/// An event as a record names it: its number, its level and the kinds of the
/// values it carries, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    /// The number, of [`PROVIDER`]; never 0, and never one of [`RETIRED`].
    pub number: u16,
    /// The level of each record of the event.
    pub level: Level,
    /// The kinds of the values each record of the event carries.
    pub kinds: &'static [ArgKind],
}

/// One row of the catalog: an event, the name it is declared by, and the
/// template a reader writes its records with. A template writes each value
/// of the record at a `{}`, in order; `{{` and `}}` write one brace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Declaration {
    /// The name the event is declared by in [`events`].
    pub name: &'static str,
    /// The event.
    pub event: Event,
    /// The template of its records.
    pub template: &'static str,
}

/// One record, as a sink is handed it: of [`PROVIDER`], by the number of
/// its event, with its level and its values.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct Record<'a> {
    /// The number of the event.
    pub event: u16,
    /// The level of the event.
    pub level: Level,
    /// The values, of the kinds the event declares, in order.
    pub args: &'a [LogArg<'a>],
}

/// Where the runtime's records go: a sink a program installs once
/// ([`set_sink`]), shared by every engine of the program, as a `log` logger
/// is. It is handed each record as the place makes it, on the thread that
/// runs the place, and keeps or writes what it needs before it returns: the
/// values a record lends live no longer than the call.
pub trait LogSink: Sync {
    /// Take one record.
    fn record(&self, record: &Record<'_>);
}

/// The answer of [`set_sink`] when a sink is installed already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SinkAlreadySet;

impl core::fmt::Display for SinkAlreadySet {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("a log sink is installed already")
    }
}

/// Install the sink every record of the program goes to. The first call
/// installs its sink; every later one is answered [`SinkAlreadySet`] and
/// changes nothing. With a sink installed, the `log` facade is handed none of
/// the records this module declares.
#[cfg(feature = "log-sink")]
pub fn set_sink(sink: &'static dyn LogSink) -> Result<(), SinkAlreadySet> {
    slot::set(sink)
}

/// The one place the installed sink is held.
#[cfg(feature = "log-sink")]
mod slot {
    use core::cell::UnsafeCell;

    use portable_atomic::{AtomicU8, Ordering};

    use super::{LogSink, SinkAlreadySet};

    /// No sink, and no call installing one.
    const EMPTY: u8 = 0;
    /// One call is writing its sink.
    const SETTING: u8 = 1;
    /// The sink is written and is never written again.
    const SET: u8 = 2;

    /// The installed sink, written once.
    struct Slot(UnsafeCell<Option<&'static dyn LogSink>>);

    // SAFETY: the cell is written by exactly one call, the one whose
    // compare-exchange moved `STATE` from `EMPTY` to `SETTING`, and that call
    // publishes the write with a release store of `SET`. A read happens only
    // after an acquire load has seen `SET`, so it sees the write complete, and
    // no write follows it. What the cell holds is a shared reference to a
    // `Sync` sink, which any thread may use.
    unsafe impl Sync for Slot {}

    static SLOT: Slot = Slot(UnsafeCell::new(None));
    static STATE: AtomicU8 = AtomicU8::new(EMPTY);

    pub(super) fn set(sink: &'static dyn LogSink) -> Result<(), SinkAlreadySet> {
        match STATE.compare_exchange(EMPTY, SETTING, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => {
                // SAFETY: this call won the move from `EMPTY`, so it is the one
                // writer, and no reader reads before the store of `SET` below.
                unsafe { *SLOT.0.get() = Some(sink) };
                STATE.store(SET, Ordering::Release);
                Ok(())
            }
            Err(_) => Err(SinkAlreadySet),
        }
    }

    pub(super) fn installed() -> Option<&'static dyn LogSink> {
        if STATE.load(Ordering::Acquire) == SET {
            // SAFETY: `SET` is stored after the one write, with release, and
            // this load acquired it, so the write is complete and none follows.
            unsafe { *SLOT.0.get() }
        } else {
            None
        }
    }
}

/// Hand one record of `event`, with `args`, to the installed sink; with none
/// installed, to the `log` facade in a build with the `log` feature, and to
/// nothing in one without.
#[cfg(feature = "log-sink")]
pub(crate) fn record(event: &Event, args: &[LogArg<'_>]) {
    let record = Record {
        event: event.number,
        level: event.level,
        args,
    };
    match slot::installed() {
        Some(sink) => sink.record(&record),
        #[cfg(feature = "log")]
        None => facade::record(&record),
        #[cfg(not(feature = "log"))]
        None => {}
    }
}

/// A count as a record carries it: past `u32::MAX` it is written as
/// `u32::MAX`.
pub(crate) fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Whether the kinds a call site hands are the kinds its event declares;
/// asked at compile time by each call site.
pub(crate) const fn kinds_match(declared: &[ArgKind], given: &[ArgKind]) -> bool {
    if declared.len() != given.len() {
        return false;
    }
    let mut at = 0;
    while at < declared.len() {
        if declared[at] as u8 != given[at] as u8 {
            return false;
        }
        at += 1;
    }
    true
}

/// The compile-time check of a call site of [`log_event!`]: the kinds it
/// hands are the kinds its event declares, or it does not compile.
macro_rules! check_kinds {
    ($event:ident $(, $kind:ident)*) => {
        const _: () = assert!($crate::log_seam::kinds_match(
            $crate::log_seam::events::$event.kinds,
            &[$($crate::log_seam::ArgKind::$kind),*],
        ));
    };
}
pub(crate) use check_kinds;

/// One record of the event `$event` of [`events`], with its values, each
/// written as its kind: `log_event!(INVOKE_DEFERRED, Str(&id))`. It hands
/// them to [`record`].
#[cfg(feature = "log-sink")]
macro_rules! log_event {
    ($event:ident $(, $kind:ident($value:expr))* $(,)?) => {{
        $crate::log_seam::check_kinds!($event $(, $kind)*);
        $crate::log_seam::record(
            &$crate::log_seam::events::$event,
            &[$($crate::log_seam::LogArg::$kind($value)),*],
        );
    }};
}

/// One record of the event `$event` of [`events`] in a build without the
/// `log-sink` feature: its values are type-checked in a branch never taken,
/// so nothing is evaluated and nothing is in the image.
#[cfg(not(feature = "log-sink"))]
macro_rules! log_event {
    ($event:ident $(, $kind:ident($value:expr))* $(,)?) => {{
        $crate::log_seam::check_kinds!($event $(, $kind)*);
        if false {
            let _: &[$crate::log_seam::LogArg<'_>] =
                &[$($crate::log_seam::LogArg::$kind($value)),*];
        }
    }};
}
pub(crate) use log_event;

/// The declarations of every event, in one list: the events as constants in
/// [`events`], and the catalog's rows in [`CATALOG`]. A `const`, so an image
/// holds a row's template only where something reads it: the `log` facade
/// does, and nothing else in the runtime.
macro_rules! declare_events {
    ($($(#[doc = $doc:literal])* $name:ident = $number:literal, $level:ident, [$($kind:ident),*], $template:literal;)*) => {
        /// Every event the runtime records, by the name it is declared by.
        pub mod events {
            use super::{ArgKind, Event, Level};
            $(
                $(#[doc = $doc])*
                pub const $name: Event = Event {
                    number: $number,
                    level: Level::$level,
                    kinds: &[$(ArgKind::$kind),*],
                };
            )*
        }

        /// The catalog: every event, with its name and its template, in the
        /// order of its number.
        pub const CATALOG: &[Declaration] = &[$(
            Declaration {
                name: stringify!($name),
                event: events::$name,
                template: $template,
            },
        )*];
    };
}

declare_events! {
    /// An invoke deferred to the end of its macrostep, by its id.
    INVOKE_DEFERRED = 1, Debug, [Str], "InvokeHelper: Deferred invoke {}";
    /// A deferred invoke cancelled by the exit of its state, by its id.
    INVOKE_CANCELLED = 2, Debug, [Str], "InvokeHelper: Cancelled pending invoke {}";
    /// How many deferred invokes the exit of one state cancelled.
    INVOKES_CANCELLED_FOR_STATE = 3, Debug, [U32], "InvokeHelper: Cancelled {} pending invokes for state";
    /// How many deferred invokes the end of a macrostep starts.
    INVOKES_EXECUTING = 4, Debug, [U32], "InvokeHelper: Executing {} pending invokes";
    /// One deferred invoke started, by its id.
    INVOKE_STARTING = 5, Debug, [Str], "InvokeHelper: Starting invoke {}";
    /// An engine enters its initial configuration.
    ENGINE_INITIALIZE_ENTERING = 6, Debug, [], "Engine::initialize: entering the initial configuration";
    /// The first turn of an engine's main event loop has settled.
    ENGINE_INITIALIZE_SETTLED = 7, Debug, [], "Engine::initialize: main event loop settled";
    /// An engine reached a final state in its first turn and calls its completion callback.
    ENGINE_INITIALIZE_REACHED_FINAL = 8, Debug, [], "Engine::initialize: reached final state during init, invoking completion callback";
    /// A step left an engine in a final state, and it calls its completion callback.
    ENGINE_STEP_COMPLETION = 9, Debug, [], "Engine::step: invoking completion callback";
    /// A tick found an engine in a final state, and it calls its completion callback.
    ENGINE_TICK_FINAL = 10, Debug, [], "Engine::tick: final state already reached, invoking completion callback";
    /// An engine stopped a chain of errors its error handlers raise, with the depth it stops at.
    ENGINE_ERROR_CASCADE = 11, Error, [U32], "Engine::raise: an error handler has raised an error {} times over; refusing to feed the chain — the document's error handling is failing";
    /// A host raised an event by a name the document does not declare, with that name.
    ENGINE_UNKNOWN_EXTERNAL_NAME = 12, Debug, [Str], "Engine::raise_external_by_name: event '{}' matches no event of the document, ignoring";
    /// A host raised an event with its metadata by a name the document does not declare, with that name.
    ENGINE_UNKNOWN_EXTERNAL_NAME_WITH_META = 13, Debug, [Str], "Engine::raise_external_by_name_with_meta: event '{}' matches no event of the document, ignoring";
    /// A host raised an external event with its metadata.
    ENGINE_EXTERNAL_WITH_META = 14, Debug, [], "Engine::raise_external_with_meta: enqueuing external event with metadata";
    /// A BasicHTTP send in a build without the `http-send` feature, with the processor type it names.
    ENGINE_HTTP_SEND_UNSUPPORTED = 15, Error, [Str], "Engine::perform_http_send: <send type='{}'> names a processor this platform does not support (this build has no `http-send` feature)";
    /// A machine with delayed sends is stepped and never ticked.
    ENGINE_UNATTENDED_STEP = 16, Error, [], "Engine::step: this machine has delayed sends and no tick() has run; delayed events will never fire — drive it with Engine::tick()";
    /// An engine stopped a macrostep at its budget of microsteps, with that budget.
    ENGINE_MACROSTEP_TRUNCATED = 17, Error, [U32], "Engine::complete_macrostep: macrostep still going after {} microsteps; stopped";
    /// An error event matched no transition.
    ENGINE_ERROR_UNHANDLED = 18, Debug, [], "Engine: an error event matched no transition; unhandled";
    /// An external delivery was refused at its door.
    ENGINE_EXTERNAL_REFUSED = 19, Debug, [], "Engine: an external delivery was refused at its door; discarded";
    /// An external event matched no transition.
    ENGINE_EXTERNAL_DISCARDED = 20, Debug, [], "Engine: no transition matched an external event; discarded";
    /// A posted ending of a host invocation was refused, with its start token, its processor type and its invoke id.
    HOST_POSTED_ENDING_REFUSED = 21, Debug, [U64, Str, Str], "Engine: a posted ending of start {} of the '{}' invocation '{}' was refused: it was cancelled, has ended, or was started again since";
    /// A lift read its text, with what it read it as and the schema.
    LIFT_ACCEPTED = 22, Info, [Str, Str], "<sce:lift>: the text is a {} of {}";
    /// A lift refused its text past a bound, with what it read it as, the schema, the code, the pointer, the bound and the reason.
    LIFT_REFUSED_PAST_BOUND = 23, Info, [Str, Str, Str, Str, U32, Str], "<sce:lift>: the text is no {} of {}: {} at '{}', bound Some({}) ({})";
    /// A lift refused its text, with what it read it as, the schema, the code, the pointer and the reason.
    LIFT_REFUSED = 24, Info, [Str, Str, Str, Str, Str], "<sce:lift>: the text is no {} of {}: {} at '{}', bound None ({})";
    /// A compiled machine with delayed sends is stepped and never ticked.
    COMPILED_UNATTENDED_STEP = 25, Error, [], "process_event: this machine has delayed sends and no tick() has run; delayed events will never fire: drive it with tick()";
    /// A compiled machine stopped a macrostep at its budget of microsteps, with that budget.
    COMPILED_MACROSTEP_TRUNCATED = 26, Error, [U32], "CompiledRun: macrostep still going after {} microsteps; stopped";
    /// A compiled machine stopped a chain of errors its error handlers raise, with the depth it stops at.
    COMPILED_ERROR_CASCADE = 27, Error, [U32], "CompiledRun::raise: an error handler has raised an error {} times over; refusing to feed the chain: the document's error handling is failing";
    /// The onentry blocks of a state run, with their count and the state.
    ENTRY_BLOCKS_FOR_STATE = 28, Debug, [U32, State], "W3C SCXML 3.8: Executing {} onentry blocks for state: {}";
    /// Onentry blocks of no named state run, with their count.
    ENTRY_BLOCKS = 29, Debug, [U32], "W3C SCXML 3.8: Executing {} onentry blocks";
    /// One onentry block runs, with its place from one and the count.
    ENTRY_BLOCK = 30, Debug, [U32, U32], "W3C SCXML 3.8: Executing onentry block {}/{}";
    /// The onentry blocks of a state have run, with the state.
    ENTRY_BLOCKS_COMPLETED = 31, Debug, [State], "W3C SCXML 3.8: Completed onentry blocks for state: {}";
    /// The onexit blocks of a state run, with their count and the state.
    EXIT_BLOCKS_FOR_STATE = 32, Debug, [U32, State], "W3C SCXML 3.9: Executing {} onexit blocks for state: {}";
    /// Onexit blocks of no named state run, with their count.
    EXIT_BLOCKS = 33, Debug, [U32], "W3C SCXML 3.9: Executing {} onexit blocks";
    /// One onexit block runs, with its place from one and the count.
    EXIT_BLOCK = 34, Debug, [U32, U32], "W3C SCXML 3.9: Executing onexit block {}/{}";
    /// The onexit blocks of a state have run, with the state.
    EXIT_BLOCKS_COMPLETED = 35, Debug, [State], "W3C SCXML 3.9: Completed onexit blocks for state: {}";
    /// The onentry closures of a state run, with their count and the state.
    ENTRY_CLOSURES_FOR_STATE = 36, Debug, [U32, State], "W3C SCXML 3.8: Executing {} onentry closures for state: {}";
    /// One onentry closure runs, with its place from one and the count.
    ENTRY_CLOSURE = 37, Debug, [U32, U32], "W3C SCXML 3.8: Executing onentry closure {}/{}";
    /// The onexit closures of a state run, with their count and the state.
    EXIT_CLOSURES_FOR_STATE = 38, Debug, [U32, State], "W3C SCXML 3.9: Executing {} onexit closures for state: {}";
    /// One onexit closure runs, with its place from one and the count.
    EXIT_CLOSURE = 39, Debug, [U32, U32], "W3C SCXML 3.9: Executing onexit closure {}/{}";
}

/// The numbers once given to an event that is gone. None is given again.
pub const RETIRED: &[u16] = &[];

/// The declaration of the event numbered `number`.
pub fn declaration(number: u16) -> Option<&'static Declaration> {
    CATALOG
        .iter()
        .find(|declaration| declaration.event.number == number)
}

/// The template of the event numbered `number`.
pub fn template(number: u16) -> Option<&'static str> {
    declaration(number).map(|declaration| declaration.template)
}

/// The catalog as SCE writes it outside the image: the text of
/// `sce-runtime.log-catalog.json` beside this crate's manifest, in the format
/// `schemas/sce-log-decoding.v1.schema.json` describes. One row a line, so a
/// new event is one added line.
#[cfg(feature = "std")]
pub fn catalog_json() -> String {
    use crate::json::quote;

    let kinds: Vec<String> = ArgKind::ALL
        .iter()
        .map(|kind| {
            let width = match kind.width() {
                Some(width) => width.to_string(),
                None => String::from("null"),
            };
            let mut line = format!(
                "    {{\"name\": {}, \"width\": {width}, \"signed\": {}",
                quote(kind.name()),
                kind.signed()
            );
            if let Some(table) = kind.table() {
                line.push_str(&format!(", \"table\": {}", quote(table)));
            }
            line.push('}');
            line
        })
        .collect();
    let levels: Vec<String> = Level::ALL
        .iter()
        .map(|level| {
            format!(
                "    {{\"name\": {}, \"number\": {}}}",
                quote(level.name()),
                *level as u8
            )
        })
        .collect();
    let retired: Vec<String> = RETIRED.iter().map(u16::to_string).collect();
    let events: Vec<String> = CATALOG
        .iter()
        .map(|declaration| {
            let args: Vec<String> = declaration
                .event
                .kinds
                .iter()
                .map(|kind| quote(kind.name()))
                .collect();
            format!(
                "    {{\"number\": {}, \"name\": {}, \"level\": {}, \"args\": [{}], \"template\": {}}}",
                declaration.event.number,
                quote(declaration.name),
                quote(declaration.event.level.name()),
                args.join(", "),
                quote(declaration.template)
            )
        })
        .collect();

    let mut out = String::from("{\n");
    out.push_str("  \"format\": \"sce-log-catalog\",\n");
    out.push_str(&format!("  \"v\": {CATALOG_FORMAT_VERSION},\n"));
    out.push_str(&format!(
        "  \"status\": {},\n",
        quote(CATALOG_SCHEMA_STATUS)
    ));
    out.push_str(&format!("  \"provider\": {},\n", quote(PROVIDER)));
    out.push_str("  \"kinds\": [\n");
    out.push_str(&kinds.join(",\n"));
    out.push_str("\n  ],\n");
    out.push_str("  \"levels\": [\n");
    out.push_str(&levels.join(",\n"));
    out.push_str("\n  ],\n");
    out.push_str(&format!("  \"retired\": [{}],\n", retired.join(", ")));
    out.push_str("  \"events\": [\n");
    out.push_str(&events.join(",\n"));
    out.push_str("\n  ]\n}\n");
    out
}

/// The `log` facade as a sink: each record written under the target `sce`,
/// at its level, in the text of its event's template.
#[cfg(feature = "log")]
mod facade {
    use super::{template, Level, Record, Rendered};

    pub(super) fn record(record: &Record<'_>) {
        let level = match record.level {
            Level::Error => log::Level::Error,
            Level::Warn => log::Level::Warn,
            Level::Info => log::Level::Info,
            Level::Debug => log::Level::Debug,
        };
        if let Some(template) = template(record.event) {
            log::log!(
                target: "sce",
                level,
                "{}",
                Rendered {
                    template,
                    args: record.args
                }
            );
        }
    }
}

/// A record written in the text of its template: each `{}` the next value,
/// a state or an event by its name.
#[cfg(feature = "log")]
struct Rendered<'a> {
    template: &'static str,
    args: &'a [LogArg<'a>],
}

#[cfg(feature = "log")]
impl core::fmt::Display for Rendered<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut args = self.args.iter();
        let mut rest = self.template;
        while let Some(at) = rest.find(['{', '}']) {
            f.write_str(&rest[..at])?;
            let tail = &rest[at..];
            if let Some(after) = tail.strip_prefix("{{") {
                f.write_str("{")?;
                rest = after;
            } else if let Some(after) = tail.strip_prefix("}}") {
                f.write_str("}")?;
                rest = after;
            } else if let Some(after) = tail.strip_prefix("{}") {
                if let Some(arg) = args.next() {
                    write_arg(arg, f)?;
                }
                rest = after;
            } else {
                f.write_str(&tail[..1])?;
                rest = &tail[1..];
            }
        }
        f.write_str(rest)
    }
}

/// One value as the facade writes it.
#[cfg(feature = "log")]
fn write_arg(arg: &LogArg<'_>, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    use core::fmt::Display;
    match arg {
        LogArg::U8(value) => value.fmt(f),
        LogArg::U16(value) => value.fmt(f),
        LogArg::U32(value) => value.fmt(f),
        LogArg::U64(value) => value.fmt(f),
        LogArg::I8(value) => value.fmt(f),
        LogArg::I16(value) => value.fmt(f),
        LogArg::I32(value) => value.fmt(f),
        LogArg::I64(value) => value.fmt(f),
        LogArg::Str(text) => f.write_str(text),
        LogArg::State(named) | LogArg::Event(named) => match named.name() {
            Some(name) => f.write_str(name),
            None => write!(f, "#{}", named.id),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every number given, by the name it was given to. A new event is a new
    /// line at the end; a line is never changed, and a removed event moves its
    /// number to `RETIRED`.
    const GIVEN: &[(&str, u16)] = &[
        ("INVOKE_DEFERRED", 1),
        ("INVOKE_CANCELLED", 2),
        ("INVOKES_CANCELLED_FOR_STATE", 3),
        ("INVOKES_EXECUTING", 4),
        ("INVOKE_STARTING", 5),
        ("ENGINE_INITIALIZE_ENTERING", 6),
        ("ENGINE_INITIALIZE_SETTLED", 7),
        ("ENGINE_INITIALIZE_REACHED_FINAL", 8),
        ("ENGINE_STEP_COMPLETION", 9),
        ("ENGINE_TICK_FINAL", 10),
        ("ENGINE_ERROR_CASCADE", 11),
        ("ENGINE_UNKNOWN_EXTERNAL_NAME", 12),
        ("ENGINE_UNKNOWN_EXTERNAL_NAME_WITH_META", 13),
        ("ENGINE_EXTERNAL_WITH_META", 14),
        ("ENGINE_HTTP_SEND_UNSUPPORTED", 15),
        ("ENGINE_UNATTENDED_STEP", 16),
        ("ENGINE_MACROSTEP_TRUNCATED", 17),
        ("ENGINE_ERROR_UNHANDLED", 18),
        ("ENGINE_EXTERNAL_REFUSED", 19),
        ("ENGINE_EXTERNAL_DISCARDED", 20),
        ("HOST_POSTED_ENDING_REFUSED", 21),
        ("LIFT_ACCEPTED", 22),
        ("LIFT_REFUSED_PAST_BOUND", 23),
        ("LIFT_REFUSED", 24),
        ("COMPILED_UNATTENDED_STEP", 25),
        ("COMPILED_MACROSTEP_TRUNCATED", 26),
        ("COMPILED_ERROR_CASCADE", 27),
        ("ENTRY_BLOCKS_FOR_STATE", 28),
        ("ENTRY_BLOCKS", 29),
        ("ENTRY_BLOCK", 30),
        ("ENTRY_BLOCKS_COMPLETED", 31),
        ("EXIT_BLOCKS_FOR_STATE", 32),
        ("EXIT_BLOCKS", 33),
        ("EXIT_BLOCK", 34),
        ("EXIT_BLOCKS_COMPLETED", 35),
        ("ENTRY_CLOSURES_FOR_STATE", 36),
        ("ENTRY_CLOSURE", 37),
        ("EXIT_CLOSURES_FOR_STATE", 38),
        ("EXIT_CLOSURE", 39),
    ];

    #[test]
    fn every_number_given_stays_with_its_event() {
        let declared: Vec<(&str, u16)> = CATALOG
            .iter()
            .map(|declaration| (declaration.name, declaration.event.number))
            .collect();
        assert_eq!(declared, GIVEN);
    }

    #[test]
    fn no_number_is_zero_given_twice_or_retired() {
        let mut numbers: Vec<u16> = CATALOG.iter().map(|d| d.event.number).collect();
        numbers.sort_unstable();
        let before = numbers.len();
        numbers.dedup();
        assert_eq!(numbers.len(), before, "a number is given twice");
        assert!(!numbers.contains(&0), "0 is given to no event");
        for retired in RETIRED {
            assert!(!numbers.contains(retired), "{retired} is retired and given");
        }
    }

    #[test]
    fn each_template_writes_each_value_once() {
        for declaration in CATALOG {
            let holes = declaration.template.matches("{}").count();
            assert_eq!(
                holes,
                declaration.event.kinds.len(),
                "{}: one `{{}}` per value",
                declaration.name
            );
            let left = declaration
                .template
                .replace("{}", "")
                .replace("{{", "")
                .replace("}}", "");
            assert!(
                !left.contains('{') && !left.contains('}'),
                "{}: a brace that is no hole and no escape",
                declaration.name
            );
        }
    }

    #[test]
    fn each_event_is_found_by_its_number() {
        for row in CATALOG {
            assert_eq!(declaration(row.event.number), Some(row));
        }
        assert_eq!(template(0), None);
    }

    #[test]
    fn a_call_site_kind_list_is_held_to_its_event() {
        assert!(kinds_match(
            &[ArgKind::U32, ArgKind::State],
            &[ArgKind::U32, ArgKind::State]
        ));
        assert!(!kinds_match(
            &[ArgKind::U32, ArgKind::State],
            &[ArgKind::U32, ArgKind::Event]
        ));
        assert!(!kinds_match(&[ArgKind::U32], &[ArgKind::U32, ArgKind::U32]));
        assert!(kinds_match(&[], &[]));
    }

    #[test]
    fn a_count_past_the_widest_record_is_written_as_the_widest() {
        assert_eq!(count(3), 3);
        assert_eq!(count(usize::MAX), u32::MAX);
    }

    #[cfg(feature = "log")]
    mod rendered {
        use super::super::*;

        /// The names of the states of a machine of two states.
        fn state_name_for_test(id: u16) -> Option<&'static str> {
            ["stopped", "running"].get(usize::from(id)).copied()
        }

        const RUNNING: Named = Named {
            id: 1,
            name: state_name_for_test,
        };

        fn rendered(event: &Event, args: &[LogArg<'_>]) -> String {
            let template = template(event.number).expect("a declared event has a template");
            Rendered { template, args }.to_string()
        }

        /// The facade writes every event in the text its call site wrote
        /// before it was an event: the old format string, with its values.
        #[test]
        fn the_facade_writes_each_event_as_its_call_site_did() {
            let cases: Vec<(Event, Vec<LogArg<'static>>, String)> = vec![
        (
            events::INVOKE_DEFERRED,
            vec![LogArg::Str("a0")],
            format!("InvokeHelper: Deferred invoke {}", "a0"),
        ),
        (
            events::INVOKE_CANCELLED,
            vec![LogArg::Str("a0")],
            format!("InvokeHelper: Cancelled pending invoke {}", "a0"),
        ),
        (
            events::INVOKES_CANCELLED_FOR_STATE,
            vec![LogArg::U32(7)],
            format!("InvokeHelper: Cancelled {} pending invokes for state", 7u32),
        ),
        (
            events::INVOKES_EXECUTING,
            vec![LogArg::U32(7)],
            format!("InvokeHelper: Executing {} pending invokes", 7u32),
        ),
        (
            events::INVOKE_STARTING,
            vec![LogArg::Str("a0")],
            format!("InvokeHelper: Starting invoke {}", "a0"),
        ),
        (
            events::ENGINE_INITIALIZE_ENTERING,
            vec![],
            String::from("Engine::initialize: entering the initial configuration"),
        ),
        (
            events::ENGINE_INITIALIZE_SETTLED,
            vec![],
            String::from("Engine::initialize: main event loop settled"),
        ),
        (
            events::ENGINE_INITIALIZE_REACHED_FINAL,
            vec![],
            String::from("Engine::initialize: reached final state during init, invoking completion callback"),
        ),
        (
            events::ENGINE_STEP_COMPLETION,
            vec![],
            String::from("Engine::step: invoking completion callback"),
        ),
        (
            events::ENGINE_TICK_FINAL,
            vec![],
            String::from("Engine::tick: final state already reached, invoking completion callback"),
        ),
        (
            events::ENGINE_ERROR_CASCADE,
            vec![LogArg::U32(7)],
            format!("Engine::raise: an error handler has raised an error {} times over; refusing to feed the chain — the document's error handling is failing", 7u32),
        ),
        (
            events::ENGINE_UNKNOWN_EXTERNAL_NAME,
            vec![LogArg::Str("a0")],
            format!("Engine::raise_external_by_name: event '{}' matches no event of the document, ignoring", "a0"),
        ),
        (
            events::ENGINE_UNKNOWN_EXTERNAL_NAME_WITH_META,
            vec![LogArg::Str("a0")],
            format!("Engine::raise_external_by_name_with_meta: event '{}' matches no event of the document, ignoring", "a0"),
        ),
        (
            events::ENGINE_EXTERNAL_WITH_META,
            vec![],
            String::from("Engine::raise_external_with_meta: enqueuing external event with metadata"),
        ),
        (
            events::ENGINE_HTTP_SEND_UNSUPPORTED,
            vec![LogArg::Str("a0")],
            {
                let processor = "a0";
                let message = format!("<send type='{processor}'> names a processor this platform does not support");
                format!("Engine::perform_http_send: {message} (this build has no `http-send` feature)")
            },
        ),
        (
            events::ENGINE_UNATTENDED_STEP,
            vec![],
            String::from("Engine::step: this machine has delayed sends and no tick() has run; delayed events will never fire — drive it with Engine::tick()"),
        ),
        (
            events::ENGINE_MACROSTEP_TRUNCATED,
            vec![LogArg::U32(7)],
            format!("Engine::complete_macrostep: macrostep still going after {} microsteps; stopped", 7u32),
        ),
        (
            events::ENGINE_ERROR_UNHANDLED,
            vec![],
            String::from("Engine: an error event matched no transition; unhandled"),
        ),
        (
            events::ENGINE_EXTERNAL_REFUSED,
            vec![],
            String::from("Engine: an external delivery was refused at its door; discarded"),
        ),
        (
            events::ENGINE_EXTERNAL_DISCARDED,
            vec![],
            String::from("Engine: no transition matched an external event; discarded"),
        ),
        (
            events::HOST_POSTED_ENDING_REFUSED,
            vec![LogArg::U64(42), LogArg::Str("a0"), LogArg::Str("a1")],
            format!("Engine: a posted ending of start {} of the '{}' invocation '{}' was refused: it was cancelled, has ended, or was started again since", 42u64, "a0", "a1"),
        ),
        (
            events::LIFT_ACCEPTED,
            vec![LogArg::Str("a0"), LogArg::Str("a1")],
            {
                let (what, schema) = ("a0", "a1");
                format!("<sce:lift>: the text is a {what} of {schema}")
            },
        ),
        (
            events::LIFT_REFUSED_PAST_BOUND,
            vec![LogArg::Str("a0"), LogArg::Str("a1"), LogArg::Str("a2"), LogArg::Str("a3"), LogArg::U32(7), LogArg::Str("a4")],
            {
                let (what, schema, refusal) = ("a0", "a1", "a4");
                format!("<sce:lift>: the text is no {what} of {schema}: {} at '{}', bound {:?} ({refusal})", "a2", "a3", Some(7u32))
            },
        ),
        (
            events::LIFT_REFUSED,
            vec![LogArg::Str("a0"), LogArg::Str("a1"), LogArg::Str("a2"), LogArg::Str("a3"), LogArg::Str("a4")],
            {
                let (what, schema, refusal) = ("a0", "a1", "a4");
                format!("<sce:lift>: the text is no {what} of {schema}: {} at '{}', bound {:?} ({refusal})", "a2", "a3", None::<u32>)
            },
        ),
        (
            events::COMPILED_UNATTENDED_STEP,
            vec![],
            String::from("process_event: this machine has delayed sends and no tick() has run; delayed events will never fire: drive it with tick()"),
        ),
        (
            events::COMPILED_MACROSTEP_TRUNCATED,
            vec![LogArg::U32(7)],
            format!("CompiledRun: macrostep still going after {} microsteps; stopped", 7u32),
        ),
        (
            events::COMPILED_ERROR_CASCADE,
            vec![LogArg::U32(7)],
            format!("CompiledRun::raise: an error handler has raised an error {} times over; refusing to feed the chain: the document's error handling is failing", 7u32),
        ),
        (
            events::ENTRY_BLOCKS_FOR_STATE,
            vec![LogArg::U32(7), LogArg::State(RUNNING)],
            format!("W3C SCXML 3.8: Executing {} onentry blocks for state: {}", 7u32, "running"),
        ),
        (
            events::ENTRY_BLOCKS,
            vec![LogArg::U32(7)],
            format!("W3C SCXML 3.8: Executing {} onentry blocks", 7u32),
        ),
        (
            events::ENTRY_BLOCK,
            vec![LogArg::U32(7), LogArg::U32(8)],
            format!("W3C SCXML 3.8: Executing onentry block {}/{}", 7u32, 8u32),
        ),
        (
            events::ENTRY_BLOCKS_COMPLETED,
            vec![LogArg::State(RUNNING)],
            format!("W3C SCXML 3.8: Completed onentry blocks for state: {}", "running"),
        ),
        (
            events::EXIT_BLOCKS_FOR_STATE,
            vec![LogArg::U32(7), LogArg::State(RUNNING)],
            format!("W3C SCXML 3.9: Executing {} onexit blocks for state: {}", 7u32, "running"),
        ),
        (
            events::EXIT_BLOCKS,
            vec![LogArg::U32(7)],
            format!("W3C SCXML 3.9: Executing {} onexit blocks", 7u32),
        ),
        (
            events::EXIT_BLOCK,
            vec![LogArg::U32(7), LogArg::U32(8)],
            format!("W3C SCXML 3.9: Executing onexit block {}/{}", 7u32, 8u32),
        ),
        (
            events::EXIT_BLOCKS_COMPLETED,
            vec![LogArg::State(RUNNING)],
            format!("W3C SCXML 3.9: Completed onexit blocks for state: {}", "running"),
        ),
        (
            events::ENTRY_CLOSURES_FOR_STATE,
            vec![LogArg::U32(7), LogArg::State(RUNNING)],
            format!("W3C SCXML 3.8: Executing {} onentry closures for state: {}", 7u32, "running"),
        ),
        (
            events::ENTRY_CLOSURE,
            vec![LogArg::U32(7), LogArg::U32(8)],
            format!("W3C SCXML 3.8: Executing onentry closure {}/{}", 7u32, 8u32),
        ),
        (
            events::EXIT_CLOSURES_FOR_STATE,
            vec![LogArg::U32(7), LogArg::State(RUNNING)],
            format!("W3C SCXML 3.9: Executing {} onexit closures for state: {}", 7u32, "running"),
        ),
        (
            events::EXIT_CLOSURE,
            vec![LogArg::U32(7), LogArg::U32(8)],
            format!("W3C SCXML 3.9: Executing onexit closure {}/{}", 7u32, 8u32),
        ),
            ];
            assert_eq!(cases.len(), CATALOG.len(), "every event has its case");
            for (event, args, before) in &cases {
                assert_eq!(&rendered(event, args), before, "event {}", event.number);
            }
        }

        #[test]
        fn a_state_or_an_event_no_name_is_found_for_is_written_by_its_number() {
            let unnamed = Named {
                id: 9,
                name: state_name_for_test,
            };
            assert_eq!(
                rendered(&events::ENTRY_BLOCKS_COMPLETED, &[LogArg::State(unnamed)]),
                "W3C SCXML 3.8: Completed onentry blocks for state: #9"
            );
            assert_eq!(
                rendered(&events::ENTRY_BLOCKS_COMPLETED, &[LogArg::Event(RUNNING)]),
                "W3C SCXML 3.8: Completed onentry blocks for state: running"
            );
        }

        #[test]
        fn a_doubled_brace_is_one_brace_and_a_missing_value_is_nothing() {
            let text = Rendered {
                template: "{{a}} {} {}",
                args: &[LogArg::I64(-3)],
            }
            .to_string();
            assert_eq!(text, "{a} -3 ");
        }
    }
}
