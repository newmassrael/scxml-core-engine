// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A `datamodel="sce-static"` machine's whole state, saved at a macrostep
//! boundary and restored into a new process (SCE Accepted Subset §2.15, E17).
//!
//! A host whose process can be killed — a phone app, an ECU that reboots —
//! saves the machine and gives it back later. What it saves is everything a
//! macrostep boundary holds that the document cannot recompute: where the
//! machine is (its configuration and current leaf), every variable, the
//! machine's own included — not only the ones a snapshot publishes — what each
//! `<history>` recorded, the delayed `<send>`s still waiting, and the external
//! queue, in order. Only the internal queue is empty at a macrostep
//! boundary; an event a host raised and has not yet driven the machine
//! through is part of the state.
//!
//! A delayed send is saved as the moment it comes due on the host's WALL clock
//! (`due`, milliseconds since the Unix epoch), not as a wait. A wait would
//! start again when the process came back, and a timer that ran out while it
//! was dead would be late by exactly as long as it was dead. The engine's own
//! clock is monotonic and has no epoch, so the host says what time it is on
//! the wall when it saves and when it restores
//! ([`crate::saved_state::save`], [`crate::saved_state::enter`]); an entry
//! already due when the machine comes back is armed as due now, in the order
//! it would have fired.
//!
//! The format is one JSON document (`sce-saved-state`, version [`crate::saved_state::FORMAT`]),
//! the same on every backend, so what one backend saved another can read. A
//! variable is keyed by its document id and written as its `sce:type` says:
//! a number, except a 64-bit integer, written as a text so no reader that
//! holds numbers as doubles loses its low bits; a record as an object of its
//! fields; a list as an array.
//!
//! A saved state is bound to the SHAPE of the document it was saved from — a
//! digest the generator computes of every state with its kind and parent and
//! every variable with its type — not to the document's text. A later build
//! of the same document whose guards, actions or comments changed restores
//! it; one that renamed, re-typed or moved something a saved state names
//! refuses it, since the same id need not mean the same thing there. An app
//! update that touched only a guard does not lose its users' state.
//!
//! Nor does one that added a field to a record schema (docs/adr/0044): the
//! shape names a record schema's first-revision fields, and a state names the
//! revision each schema past its first was saved at (`revisions`), so a later
//! build reads a state of an earlier revision with each added field at its
//! default ([`crate::saved_state::upgrade`]). Such a state carries a second
//! shape, which a reader that predates revisions does not know and refuses.
//!
//! The steps every machine takes alike live here
//! ([`crate::saved_state::save`], [`crate::saved_state::check_shape`],
//! [`crate::saved_state::enter`]); a generated machine adds only its own
//! variables between them.
//!
//! ⚠ `std` only: a `no_std` machine has no JSON and nothing to save it to.

#![cfg(feature = "std")]

mod blobs;
mod json_object;
mod tables;

pub use blobs::{
    blobs_of_event, blobs_reached, BlobHolder, BlobPlace, BlobPlaces, ChildBlobPlaces,
};
pub use tables::{
    map_rows_read_into, map_rows_to_saved, set_rows_read_into, set_rows_to_saved, settled_places,
    table_of_rows, MovedRoom, SavedRow, SavedRows, SavedTable, TablePlaces,
};

use core::fmt;

use crate::helpers::configuration::ConfigurationRejection;
use crate::helpers::io_processors::{
    read_stored_origin, read_stored_sender, scxml_origin, scxml_origin_of, stored_origin_text,
};
use crate::json::{self, Value};
use crate::scheduler_storage::sealed::SchedulerOps;
use crate::{
    Engine, EventId, EventOrigin, EventQueueStorage, EventType, EventWithMetadata, SceClock,
    StatePolicy,
};

/// Who asks a machine for a page of a view (docs/adr/0194, D7), as the host that
/// took the request in was told: what a view with a viewer reads whose page it is
/// from, and never from what the request says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reader<'a> {
    /// The subject of the person the asking instance acts for (docs/adr/0116,
    /// D2), its issuer's name for it; `None` for one that acts for nobody.
    pub person: Option<&'a str>,
    /// That person where the view's viewers are of several kinds, of the kind its
    /// issuer vouches for (docs/adr/0194, A2); `None` where they are of one, and
    /// for one no issuer of theirs vouches for.
    pub principal: Option<ReadPrincipal<'a>>,
    /// The id of the asking instance (docs/adr/0113, D1); `None` for one that is
    /// none.
    pub instance: Option<&'a str>,
}

/// Who asks for a page of a view whose viewers are of several kinds: the pair a
/// relation tuple's subject is (docs/adr/0194, A2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadPrincipal<'a> {
    /// The kind, as the view names it.
    pub kind: &'a str,
    /// The subject, its issuer's name for it.
    pub subject: &'a str,
}

/// Why a machine answers a request for a page with none (docs/adr/0194, D7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadRefused {
    /// The request's data is no value of its schema.
    Payload(crate::event_payload::PayloadRefusal),
    /// Who asks is no viewer of the view: nobody the host was told of, one whose
    /// subject is no identity of a viewer, or one that is not held.
    NoViewer,
    /// The view keeps `max_viewers` viewers, and who asks is none of them.
    ViewersFull {
        /// How many it keeps.
        max_viewers: usize,
    },
}

impl From<crate::event_payload::PayloadRefusal> for ReadRefused {
    fn from(refusal: crate::event_payload::PayloadRefusal) -> Self {
        Self::Payload(refusal)
    }
}

impl fmt::Display for ReadRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Payload(refusal) => refusal.fmt(f),
            Self::NoViewer => f.write_str("who asks is no viewer of the view"),
            Self::ViewersFull { max_viewers } => write!(
                f,
                "the view keeps max_viewers = {max_viewers} viewers, and none is let go of to \
                 make room"
            ),
        }
    }
}

/// A generated machine's save and restore, reached by a host that is generic
/// over the document (docs/adr/0112): the generator implements it for each
/// policy whose machine can be saved, by the same functions as the machine's
/// own `<Machine>Persist`, so a host that serves any document (a keyed
/// session pool's adapter, `sce_rust_mesh::served`) saves, judges and restores
/// one without naming it.
pub trait PersistentPolicy: StatePolicy {
    /// What `<Machine>Persist::SHAPE` is: the shape and the revisions every
    /// state of this machine is written and judged against.
    const SHAPE: SavedShape;

    /// Where a state of this machine holds a reference to a blob
    /// (docs/adr/0153, D4), which [`blobs_reached`] walks: none for a machine
    /// whose types, and whose children's, reach no such reference.
    const BLOBS: &'static BlobPlaces = &BlobPlaces::NONE;

    /// `<Machine>Persist::save_at`: `engine`'s whole state, each delayed send
    /// written as the moment it comes due on the wall clock whose reading now
    /// is `wall_now_ms`.
    fn save_at(engine: &Engine<Self>, wall_now_ms: u64) -> Result<SavedState, StateRefusal>;

    /// `<Machine>Persist::judge`: refuse `saved` unless a machine of this
    /// document could restore it, building nothing.
    fn judge(saved: &SavedState) -> Result<(), StateRefusal>;

    /// [`save_at`](Self::save_at) of a machine whose tables a store keeps by
    /// their rows (docs/adr/0249, D3): the state without those variables, and
    /// of each what moved in it since the store was last known to hold it, as
    /// far as `room` goes for all of them, and every row past it. A machine
    /// built to be kept whole gives its whole state and no table.
    fn save_rows_at(
        engine: &Engine<Self>,
        wall_now_ms: u64,
        room: MovedRoom,
    ) -> Result<(SavedState, Vec<SavedTable>), StateRefusal> {
        let _ = room;
        Self::save_at(engine, wall_now_ms).map(|state| (state, Vec::new()))
    }

    /// The store holds every row of `engine`'s tables as they stand: what the
    /// next [`save_rows_at`](Self::save_rows_at) gives is counted from here on.
    fn settle_tables(engine: &mut Engine<Self>) {
        let _ = engine;
    }

    /// Hold for `reader`, which asks by the request `event` at `now_ms`, the
    /// viewer it is of the view the deployment lists under it (docs/adr/0194,
    /// D7): before [`answer_read`](Self::answer_read), which reads the page of a
    /// viewer held and of no other. It is kept for the `read_hold_ms` the
    /// deployment writes past this read; a viewer past `max_viewers` is refused,
    /// and none is let go of to make room. The viewers held are derived and never
    /// saved, and no input of the machine reads them. Nothing is held for a view
    /// without a viewer, nor for an `event` that asks for no page.
    fn hold_reader(
        engine: &mut Engine<Self>,
        event: &str,
        reader: &Reader<'_>,
        now_ms: u64,
    ) -> Result<(), ReadRefused> {
        let _ = (engine, event, reader, now_ms);
        Ok(())
    }

    /// Let go of each viewer held for reads that has not read for the
    /// `read_hold_ms` of its view at `now_ms`
    /// ([`hold_reader`](Self::hold_reader)), and the moment the next one is let
    /// go of; `None` where none is held.
    fn let_readers_go(engine: &mut Engine<Self>, now_ms: u64) -> Option<u64> {
        let _ = (engine, now_ms);
        None
    }

    /// The page of a view `engine` holds that `reader` asks for by the request
    /// `event` with `data` (docs/adr/0194, D7), as the JSON of its record: what a
    /// host answers the request with, whose deployment lists the view
    /// `readable:`. It reads the machine as it stands between two macrosteps and
    /// changes nothing in it, which the borrow it is given says. `Some(Err(_))`
    /// where `data` is no value of the request's schema, or `reader` is a viewer
    /// that is not held; and `None` where the deployment the machine was built for
    /// lists no view under `event`.
    fn answer_read(
        engine: &Engine<Self>,
        event: &str,
        reader: &Reader<'_>,
        data: &str,
    ) -> Option<Result<String, ReadRefused>> {
        let _ = (engine, event, reader, data);
        None
    }

    /// The variables the document publishes (`sce:direction="out"`), each by
    /// its id with its value in the saved form, in document order: what a
    /// host that is generic over the document tells of the machine beside its
    /// configuration, as the snapshot of a page's surface (docs/adr/0117,
    /// D11). Read at any boundary of a macrostep, one stopped at the
    /// microstep ceiling among them, where [`save_at`](Self::save_at)
    /// refuses; a document that publishes nothing answers none.
    fn published(engine: &Engine<Self>) -> Vec<(String, Value)>;

    /// `<Machine>Persist::restore_in_place`: a machine built in `slot` around
    /// the policy `init` writes (or refuses), standing where `saved` left one,
    /// carried by the migration the document declares when an earlier version
    /// saved it (docs/adr/0109, D11), measuring time by `clock` and told by
    /// `wall_now_ms` what time it is (docs/adr/0175, D4). A refusal leaves the
    /// slot holding nothing.
    fn restore_in_place<'s>(
        slot: &'s mut core::mem::MaybeUninit<Engine<Self>>,
        init: impl FnOnce(&mut core::mem::MaybeUninit<Self>) -> Result<&mut Self, StateRefusal>,
        saved: &SavedState,
        clock: SceClock,
        wall_now_ms: u64,
    ) -> Result<&'s mut Engine<Self>, StateRefusal>;

    /// [`restore_in_place`](Self::restore_in_place) of a state whose tables were
    /// put together from the rows a store holds, which have `places` there
    /// (docs/adr/0249, D4): each table the machine keeps by its rows is settled
    /// at them where the state is one this version of the document saves
    /// ([`settled_places`]). A machine built to be kept whole reads the state
    /// and no place.
    fn restore_rows_in_place<'s>(
        slot: &'s mut core::mem::MaybeUninit<Engine<Self>>,
        init: impl FnOnce(&mut core::mem::MaybeUninit<Self>) -> Result<&mut Self, StateRefusal>,
        saved: &SavedState,
        places: &TablePlaces,
        clock: SceClock,
        wall_now_ms: u64,
    ) -> Result<&'s mut Engine<Self>, StateRefusal> {
        let _ = places;
        Self::restore_in_place(slot, init, saved, clock, wall_now_ms)
    }

    /// [`restore_in_place`](Self::restore_in_place) into a heap slot: the
    /// machine a host keeps in a box, of which no copy is made on any stack.
    fn restore_boxed(
        init: impl FnOnce(&mut core::mem::MaybeUninit<Self>) -> Result<&mut Self, StateRefusal>,
        saved: &SavedState,
        clock: SceClock,
        wall_now_ms: u64,
    ) -> Result<Box<Engine<Self>>, StateRefusal> {
        crate::place::try_boxed(|slot| {
            Self::restore_in_place(slot, init, saved, clock, wall_now_ms)
        })
    }

    /// [`restore_rows_in_place`](Self::restore_rows_in_place) into a heap
    /// slot, as [`restore_boxed`](Self::restore_boxed) restores into one.
    fn restore_rows_boxed(
        init: impl FnOnce(&mut core::mem::MaybeUninit<Self>) -> Result<&mut Self, StateRefusal>,
        saved: &SavedState,
        places: &TablePlaces,
        clock: SceClock,
        wall_now_ms: u64,
    ) -> Result<Box<Engine<Self>>, StateRefusal> {
        crate::place::try_boxed(|slot| {
            Self::restore_rows_in_place(slot, init, saved, places, clock, wall_now_ms)
        })
    }

    /// `<Machine>Persist::restore_with`: [`restore_in_place`](Self::restore_in_place)
    /// around `policy`, handed back by value.
    fn restore_with(
        policy: Self,
        saved: &SavedState,
        clock: SceClock,
        wall_now_ms: u64,
    ) -> Result<Engine<Self>, StateRefusal> {
        crate::place::try_by_value(|slot| {
            Self::restore_in_place(
                slot,
                |place| Ok(place.write(policy)),
                saved,
                clock,
                wall_now_ms,
            )
        })
    }
}

/// The format of a saved state that names each running child by its id alone
/// (`schemas/sce-saved-state.v1.schema.json`): a restore starts each again from
/// its beginning.
pub const FORMAT_1: u32 = 1;

/// The format of a saved state that is a tree of sessions
/// (`schemas/sce-saved-state.v2.schema.json`; docs/adr/0045): each running child
/// is saved inside its parent with its whole state, and a restore resumes it.
/// An event's origin is stored as an `origin` text and an `origintype`, which a
/// restore reads as a pair ([`crate::helpers::io_processors::read_stored_origin`]).
pub const FORMAT_2: u32 = 2;

/// The format of a tree of sessions whose events hold their origin as the one
/// pair the processor that delivered them wrote, beside the session that sent
/// them (`schemas/sce-saved-state.v3.schema.json`; docs/adr/0090, section 7).
/// Its tree is format 2's, and so is its shape.
pub const FORMAT_3: u32 = 3;

/// The format of a tree of sessions whose host-run invocations each hold which
/// start of their `<invoke>` they are, beside each session's count of those
/// starts (`schemas/sce-saved-state.v4.schema.json`; docs/adr/0107, D4): a
/// restore starts a running invocation again under the start number it had.
/// Its events, its tree and its shape are format 3's.
pub const FORMAT_4: u32 = 4;

/// The format of a tree of sessions whose root holds its incarnation
/// (`schemas/sce-saved-state.v5.schema.json`; docs/adr/0150, D6): the 16
/// bytes drawn with the root's id when it was created, which a restore keeps,
/// so every identity the restored tree hands a host is the one it had. A root
/// restored from an earlier format holds none, and is written without it: its
/// identity is the one it had then. Its events, its tree and its shape are
/// format 4's.
pub const FORMAT_5: u32 = 5;

/// The format version this runtime writes. It reads [`FORMAT_1`],
/// [`FORMAT_2`], [`FORMAT_3`], [`FORMAT_4`] and [`FORMAT_5`].
pub const FORMAT: u32 = FORMAT_5;

/// The stability status of the saved-state wire surface, held in lockstep
/// with `x-sce-schema-status` in `schemas/sce-saved-state.v1.schema.json`,
/// `schemas/sce-saved-state.v2.schema.json`,
/// `schemas/sce-saved-state.v3.schema.json`,
/// `schemas/sce-saved-state.v4.schema.json` and
/// `schemas/sce-saved-state.v5.schema.json`, the surface's five formats
/// (`SCE_WIRE_CONTRACTS.md`). A flip to `"stable"` changes all six in one
/// commit.
pub const SCHEMA_STATUS: &str = "pre-release";

/// Why a saved state cannot be restored, or a machine cannot be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateRefusal {
    reason: String,
    past_open: bool,
}

/// What a refusal inside a child session of a tree begins with, before the
/// session's path ([`StateRefusal::within`]).
const SESSION_AT: &str = "the session at ";

impl StateRefusal {
    /// Refuse, saying why.
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
            past_open: false,
        }
    }

    /// The refusal of a restore whose saved value `what` holds `held` where
    /// the machine was opened to hold `open` (docs/adr/0206, D5 item 7): a
    /// count past its open value, or a length past its own. The saved state is
    /// one of the machine's type, saved by a machine opened with larger
    /// values, and the restore leaves the machine as it was opened.
    pub fn past_open(what: &str, held: usize, open: usize, of: &str) -> Self {
        Self {
            reason: format!(
                "'{what}' holds {held} {of}, past the {open} the machine was opened with"
            ),
            past_open: true,
        }
    }

    /// Whether this refuses a saved value past what the machine was opened
    /// with ([`Self::past_open`]), and not a state no machine of the type
    /// could hold.
    pub fn is_past_open(&self) -> bool {
        self.past_open
    }

    /// Why.
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// This refusal, of the child session at `path` of the session that reads
    /// it (`invokes[0].session`): a tree is refused as a whole, and the reason
    /// names the session it is about by its path from the root
    /// (docs/adr/0045, section 2), `invokes[0].session.invokes[1].session`
    /// for a grandchild.
    pub fn within(self, path: &str) -> Self {
        let reason = match self.reason.strip_prefix(SESSION_AT) {
            Some(deeper) => format!("{SESSION_AT}{path}.{deeper}"),
            None => format!("{SESSION_AT}{path}: {}", self.reason),
        };
        Self {
            reason,
            past_open: self.past_open,
        }
    }
}

impl fmt::Display for StateRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

/// An open refused where a restore builds its machine (docs/adr/0206, D3): the
/// policy a host writes for a restore is opened as it was for its first start,
/// and a restore that cannot open it restores nothing.
impl From<crate::open::OpenRefused> for StateRefusal {
    fn from(refused: crate::open::OpenRefused) -> Self {
        Self::new(refused.to_string())
    }
}

/// A machine's saved state.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedState {
    /// The shape of the document the machine was generated from (module
    /// docs).
    pub shape: String,
    /// The active configuration, as state ids.
    pub configuration: Vec<String>,
    /// The current leaf, as a state id — which of a `<parallel>`'s regions
    /// the machine last stood in, which the configuration alone cannot say.
    pub current: String,
    /// Every variable, by document id, in declaration order.
    pub variables: Vec<(String, Value)>,
    /// What each `<history>` recorded when its parent was last exited
    /// (§scxml-3.10), as state ids in document order, keyed by the history's id
    /// and ordered by it. A history that has recorded nothing is absent: a
    /// resumed machine takes its default transition, as the saved one would
    /// have.
    pub history: Vec<(String, Vec<String>)>,
    /// The delayed `<send>`s still waiting (§scxml-6.2), in the order they
    /// would be delivered: earliest first, entries due at the same moment in
    /// the order they were sent.
    pub pending: Vec<SavedSend>,
    /// The `<invoke>`s whose child session is running (§scxml-6.4), in
    /// document order: in a tree of sessions (formats 2 and 3) each with the
    /// child's whole state, which a
    /// restore resumes; in format 1 by the id alone, which a restore starts
    /// again from its beginning ([`SavedInvokes`]). One whose child has ended is
    /// absent — its `done.invoke` is in the external queue, or already taken —
    /// so it is not started twice.
    pub invokes: SavedInvokes,
    /// The session's own id (`_sessionid`), which events held in the tree name
    /// sessions by and a restore binds again (docs/adr/0045). An XML Nmtoken in
    /// a tree of sessions; empty in a format-1 state, which holds none.
    pub session_id: String,
    /// The incarnation of the tree's root (docs/adr/0150, D6), which a restore
    /// binds again, so every identity the restored tree hands a host is the one
    /// it had. Every session of a tree holds its root's, and the text holds it
    /// once, at the root. `None` for a tree read from a format before
    /// [`FORMAT_5`], and one restored from such a text and saved again: its
    /// identity is the one it had, which held none.
    pub incarnation: Option<crate::helpers::session_id::Incarnation>,
    /// How many times each `<invoke>` of the document has started in this
    /// session, by its id, for each started at least once, in document order:
    /// a start after a restore is numbered on from it. Empty in a format-1
    /// state, which holds none.
    pub invoke_starts: Vec<(String, u64)>,
    /// The `<invoke>`s a declared host invoker is running (§scxml-6.4.1), by
    /// `(type, id)`. A restored machine starts each again from the request it
    /// was started with, with the deadline it had left; the host is told it is a
    /// restart ([`crate::HostInvokeRequest::restarted`]) under the start number
    /// it had ([`SavedHostInvoke::start`]).
    pub host_invokes: Vec<SavedHostInvoke>,
    /// How many times each host-run `<invoke>` of the document has started in
    /// this session, by its id, for each started at least once, ordered by the
    /// id's bytes: a start after a restore is numbered on from it
    /// (docs/adr/0107, D4). Read from a state of format 1, 2 or 3, which counted
    /// none, as 1 for each invocation [`Self::host_invokes`] lists and nothing
    /// for any other ([`SavedHostInvoke::start`]).
    pub host_invoke_starts: Vec<(String, u64)>,
    /// The token the next host-run start receives. Carried on, so that a start
    /// a restored machine makes is never given a token an earlier run already
    /// handed to a host that may still answer with it.
    pub host_invoke_token: u64,
    /// How many ids the machine has generated for a `<send idlocation>`: the
    /// number the last one carried. Carried on, so that an id a restored machine
    /// generates is never one an earlier run already handed to the document,
    /// which may still hold it in a variable.
    pub auto_send_seq: u64,
    /// The external queue, front first: events a host raised and has not yet
    /// driven the machine through. Only the internal queue is empty at a
    /// macrostep boundary, so a state that left these out would lose them.
    /// An event the coupling of a link raised is left out: its record names an
    /// instance no restore reopens (docs/adr/0086, section 8, item 8).
    pub external: Vec<SavedEvent>,
    /// The table of each link the machine imports (docs/adr/0111, D1), by the
    /// alias it imports it as, in the order it imports them: each entry's
    /// generation and whether an instance held it, never the instance. A
    /// restore closes each entry that was open, at the next generation, so a
    /// handle the saved machine held is stale, and queues the link's `closed`
    /// (`restored`) behind [`Self::external`]. Empty for a machine that
    /// imports no link, whose text leaves the member out.
    pub links: Vec<(String, Vec<crate::link_table::LinkEntry>)>,
    /// The revision each record schema past its first was saved at, by the
    /// event the schema declares, ordered by it (docs/adr/0044). Empty when
    /// every record schema the machine holds is in its first revision, which
    /// is every state saved before schemas had revisions; [`upgrade`] reads a
    /// state saved at an earlier revision as the machine's own.
    pub revisions: Vec<(String, SavedRevision)>,
    /// The configuration of a product line the machine was built for (docs/adr/0057
    /// §7): the features it turns on, sorted, each once. `None` for a machine of
    /// no product line, which is every machine of a document that imports no
    /// feature model. A restore judges it before the shape ([`check_features`]).
    pub features: Option<Vec<String>>,
}

/// The running child sessions of a saved session, as the format it was written
/// in holds them.
#[derive(Clone, Debug, PartialEq)]
pub enum SavedInvokes {
    /// Format 1: the id of each `<invoke>` whose child is running. The text
    /// holds nothing of a child, so a restore starts each again from its
    /// beginning, under the same id: all that state promised.
    Restarted(Vec<String>),
    /// Formats 2 and 3, a tree of sessions: each running child with its whole
    /// state, resumed by a restore where it stood (docs/adr/0045).
    Resumed(Vec<SavedChild>),
}

impl SavedInvokes {
    /// The id the document gives each running `<invoke>`, in order.
    pub fn ids(&self) -> Vec<&str> {
        match self {
            Self::Restarted(ids) => ids.iter().map(String::as_str).collect(),
            Self::Resumed(children) => children.iter().map(|c| c.id.as_str()).collect(),
        }
    }
}

/// A running child session, saved inside the session that started it
/// (docs/adr/0045, section 1).
#[derive(Clone, Debug, PartialEq)]
pub struct SavedChild {
    /// The id the document gives the `<invoke>` that started it.
    pub id: String,
    /// Which start of that `<invoke>` this is in its parent, counted from 1:
    /// the count the parent's `invoke_starts` holds for it.
    pub start: u64,
    /// The id the child was started under, as `_event.invokeid` and an
    /// `idlocation` variable hold it: carried, not computed again.
    pub invoke_id: String,
    /// The document the child runs: the child's name for a static `<invoke>`,
    /// the candidate's for a hybrid one.
    pub document: String,
    /// The child's own state, its running children included.
    pub session: SavedState,
}

/// The revision of one record schema a state was saved at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedRevision {
    /// The schema's `sce:revision` where the state was saved, 2 or later.
    pub revision: u32,
    /// The SHA-256, as lowercase hex, of what that revision declares: each
    /// field it has, with its type and its enum's variant names. A restoring
    /// machine holds the same digest of each of its own schema's revisions, so
    /// two builds that disagree about what one revision declares are told apart.
    pub fields: String,
}

impl SavedRevision {
    /// The revision `value` holds; `what` names it in a refusal.
    fn from_value(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        let member = |name: &str| {
            value
                .member(name)
                .ok_or_else(|| StateRefusal::new(format!("'{what}' has no '{name}'")))
        };
        let revision = match member("revision")? {
            Value::Number(n) => n.parse::<u32>().ok().filter(|r| *r >= 2).ok_or_else(|| {
                StateRefusal::new(format!(
                    "'{what}.revision' ({n}) is not a revision past the first; a schema in its \
                     first revision is left out"
                ))
            })?,
            _ => {
                return Err(StateRefusal::new(format!(
                    "'{what}.revision' is not a number"
                )))
            }
        };
        let fields = match member("fields")? {
            Value::Text(digest)
                if digest.len() == 64
                    && digest
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) =>
            {
                digest.clone()
            }
            _ => {
                return Err(StateRefusal::new(format!(
                    "'{what}.fields' is not a SHA-256 written as lowercase hex"
                )))
            }
        };
        Ok(Self { revision, fields })
    }
}

/// What a machine's saved state is bound to: the document's shape, and the
/// revisions of each schema a record variable of it is of (docs/adr/0044). The
/// generator computes it, and every saved state is written and judged against it.
#[derive(Clone, Copy, Debug)]
pub struct SavedShape {
    /// The shape a state names when every record schema it holds is in its
    /// first revision: the states, histories, invocations and variables, each
    /// record variable with the fields of its schema's first revision.
    pub first: &'static str,
    /// The shape a state names when it names a later revision of any record
    /// schema. A reader that predates revisions knows only the first shape, so it
    /// refuses such a state rather than read it without the fields it does not
    /// know.
    pub revised: &'static str,
    /// [`Self::first`] as a format-2 state names it (docs/adr/0045, section 2):
    /// each enum-typed variable and record field spelled by its enum's
    /// document ([`EnumLineage::key`]) rather than by the alias it is imported
    /// under, so renaming an alias leaves it as it was. The same as
    /// [`Self::first`] for a document that holds no enum. A format-3 state
    /// names this shape too: format 3 changes no document (docs/adr/0090,
    /// section 7).
    pub format2_first: &'static str,
    /// [`Self::revised`] as a format-2 state names it, and a format-3 one.
    pub format2_revised: &'static str,
    /// The shapes a build before docs/adr/0112 named a state of this document
    /// by, where it spelled the document otherwise: a record that holds a
    /// composition, a union's case. A state it saved holds the same values and
    /// is restored as one of this shape, each record that build did not name in
    /// `revisions` ([`RecordLineage::tracked_before`]) at this machine's
    /// revision of it.
    pub legacy: &'static [&'static str],
    /// Each record schema a variable is of, by the event it declares, ordered by
    /// it.
    pub records: &'static [RecordLineage],
    /// Each enum a value of the state is of, by its key, ordered by it.
    pub enums: &'static [EnumLineage],
    /// The configuration of a product line the machine was built for, sorted
    /// ([`SavedState::features`]); `None` for a machine of no product line. A
    /// machine generated for every build of one states it per build, under the
    /// build's own condition.
    pub features: Option<&'static [&'static str]>,
    /// The steps of each migration the document declares (docs/adr/0109, D11),
    /// in the order of the chain the build judged: what [`upgrade`] applies to a
    /// state saved by an earlier version of the document before it judges the
    /// shape. Empty for a document that declares none.
    pub migrations: &'static [MigrationStep],
}

/// One step of a migration a document declares (docs/adr/0109, D11): the shape
/// a state saved by an earlier version names, the shape the step carries it to,
/// and what it carries by name. The generator writes it from the step the build
/// held to its two shape files, so every name here is one of them.
#[derive(Clone, Copy, Debug)]
pub struct MigrationStep {
    /// The shape a state the step applies to names when it names no revision of
    /// a record schema or an enum.
    pub from: &'static str,
    /// The shape such a state names when it names one (docs/adr/0044).
    pub from_revised: &'static str,
    /// The shape the step leaves a state of [`Self::from`] at.
    pub to: &'static str,
    /// The shape the step leaves a state of [`Self::from_revised`] at.
    pub to_revised: &'static str,
    /// Each state renamed, and each removed state mapped to one of the new
    /// document: in the configuration, the current leaf and what each history
    /// recorded.
    pub states: &'static [Renamed],
    /// Each `<history>` renamed.
    pub histories: &'static [Renamed],
    /// Each `<history>` whose state was removed: what it recorded is let go.
    pub dropped_histories: &'static [&'static str],
    /// Each `<invoke>` renamed: a running child, a host-run invocation and the
    /// count of their starts.
    pub invokes: &'static [Renamed],
    /// Each `<invoke>` the new document no longer runs: it ends without a start,
    /// and a waiting send to its child with it.
    pub dropped_invokes: &'static [&'static str],
    /// Each event a waiting send names that was renamed.
    pub events: &'static [Renamed],
    /// Each variable renamed.
    pub data: &'static [Renamed],
    /// Each variable the new document does not carry.
    pub dropped_data: &'static [&'static str],
    /// Each variable, by its new name, whose integer widened from 32 bits or
    /// fewer to 64: written as a number before and as a text now.
    pub widened_to_text: &'static [&'static str],
    /// Each variable the step adds, with its value.
    pub added_data: &'static [AddedData],
    /// Each variable the step converts by a pure algorithm.
    pub converted: &'static [ConvertedData],
}

/// A name a migration step carries to another.
#[derive(Clone, Copy, Debug)]
pub struct Renamed {
    /// The name the earlier version gave it.
    pub from: &'static str,
    /// The name this version gives it.
    pub to: &'static str,
}

/// A variable a migration step adds.
#[derive(Clone, Copy, Debug)]
pub struct AddedData {
    /// The variable's document id.
    pub id: &'static str,
    /// Its value, as saved-state JSON.
    pub value: &'static str,
}

/// How a migration step converts one saved value: the old value and what names
/// it in a refusal, to the new value or the refusal that the old one is not of
/// the algorithm's parameter.
pub type Conversion = fn(&Value, &str) -> Result<Value, StateRefusal>;

/// A variable a migration step converts by a pure algorithm the document names.
#[derive(Clone, Copy)]
pub struct ConvertedData {
    /// The variable, as this version names it.
    pub data: &'static str,
    /// The conversion the generator wrote around the algorithm's call.
    pub convert: Conversion,
}

impl fmt::Debug for ConvertedData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConvertedData")
            .field("data", &self.data)
            .finish_non_exhaustive()
    }
}

/// An enum a value of a machine's state is of, as a saved state names it
/// (docs/adr/0044).
#[derive(Clone, Copy, Debug)]
pub struct EnumLineage {
    /// `enum:` and the enum's document, which names it in `revisions`: a
    /// standard document by its `sce:std/...` name, any other by its path
    /// relative to the machine's own document, `/`-separated. The document,
    /// not an alias it is imported under, so renaming an alias leaves it as it
    /// was.
    pub key: &'static str,
    /// The enum's revision in this machine.
    pub revision: u32,
    /// The digest of what each revision from the second to [`Self::revision`]
    /// declares, in order ([`SavedRevision::fields`]).
    pub revisions: &'static [&'static str],
    /// Each variant a revision past the first added.
    pub added: &'static [AddedVariant],
    /// Where a value of it is held.
    pub holders: &'static [EnumHolder],
}

/// A variant a revision past the first added to an enum.
#[derive(Clone, Copy, Debug)]
pub struct AddedVariant {
    /// The variant's declared name, which a saved state holds it by.
    pub name: &'static str,
    /// The revision that added it.
    pub since: u32,
}

/// Where a value of an [`EnumLineage`] is held.
#[derive(Clone, Copy, Debug)]
pub struct EnumHolder {
    /// The variable's document id.
    pub variable: &'static str,
    /// The field of the record the variable holds, for a value held in a
    /// record; `None` for a variable of the enum.
    pub field: Option<&'static str>,
    /// Whether the variable holds a list of such records rather than one.
    pub list: bool,
    /// For a map variable, the part of each saved entry `[key, value]` the
    /// record is ([`RecordHolder::part`]); `None` for any other.
    pub part: Option<usize>,
}

/// A record schema a machine's variables are of, as a saved state names it.
#[derive(Clone, Copy, Debug)]
pub struct RecordLineage {
    /// The event the schema declares, which names it in `revisions`.
    pub event: &'static str,
    /// The schema's revision in this machine.
    pub revision: u32,
    /// The digest of what each revision from the second to [`Self::revision`]
    /// declares, in order ([`SavedRevision::fields`]).
    pub revisions: &'static [&'static str],
    /// Each field a revision past the first added, in the schema's order.
    pub added: &'static [AddedField],
    /// Each field a revision widened from `T` to `optional<T>`, in the schema's
    /// order (docs/adr/0055, section 6).
    pub widened: &'static [WidenedField],
    /// Whether a build before docs/adr/0112 named this record in a state's
    /// `revisions`: a record of entries a variable or its elements hold. A state
    /// of a [`SavedShape::legacy`] shape that names none of a record it did not
    /// name holds it at this machine's revision.
    pub tracked_before: bool,
    /// Where a record of it is held: by a variable, an element of it, or below
    /// either ([`RecordHolder::path`]).
    pub holders: &'static [RecordHolder],
}

/// A field a revision widened from `T` to `optional<T>` (`sce:optional-since`).
/// A record saved before that revision holds it as a value of `T`, so a `null`
/// there is no absence: [`upgrade`] refuses it.
#[derive(Clone, Copy, Debug)]
pub struct WidenedField {
    /// The field's id, the member a saved record holds it under.
    pub id: &'static str,
    /// The revision that added the field (1 for a field of the first revision):
    /// a record saved before it holds no member for it.
    pub since: u32,
    /// The revision that widened it.
    pub optional_since: u32,
}

/// A field a revision past the first added to a record schema.
#[derive(Clone, Copy, Debug)]
pub struct AddedField {
    /// The field's id, the member a saved record holds it under.
    pub id: &'static str,
    /// The revision that added it.
    pub since: u32,
    /// Its `sce:default`, as saved-state JSON (the JSON a delivery carries,
    /// which a saved state writes the same way for every type a field can have).
    pub default: &'static str,
}

/// A variable that holds a record of a [`RecordLineage`].
#[derive(Clone, Copy, Debug)]
pub struct RecordHolder {
    /// The variable's document id.
    pub variable: &'static str,
    /// Whether it holds a list of records rather than one: a list's elements,
    /// a set's keys and a map's entries alike, each an item of an array.
    pub list: bool,
    /// For a map variable, the part of each saved entry `[key, value]` the
    /// record is (docs/adr/0108, D8): 0 its key and 1 its value. `None` for any
    /// other variable, whose item, or which, is the record itself.
    pub part: Option<usize>,
    /// The steps from that value to the record, for a record held below it
    /// (docs/adr/0112, D5): a field of a record, the elements of a list, a part
    /// of a map's entry, the case of a union. Empty for the value itself.
    pub path: &'static [HeldStep],
}

/// One step of a [`RecordHolder::path`], from a saved value to a value it holds
/// (docs/adr/0112, D5). An absent optional value (`null`) holds nothing, and a
/// present one is the value it holds, so it takes no step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldStep {
    /// The member of this id of a saved record.
    Field(&'static str),
    /// Each element of a saved list, or each key of a saved set.
    Items,
    /// This part of a saved map entry `[key, value]`.
    Part(usize),
    /// A saved union in the case `variant`, the text under its tag's key `tag`:
    /// the case's record is the same object, beside the tag.
    Case {
        /// The key the union's tag is written under.
        tag: &'static str,
        /// The declared name of the case's variant.
        variant: &'static str,
    },
}

/// Call `visit` on every record `holder` holds in `value`, the saved value of its
/// variable, with the path that names it in a refusal: the variable, an element
/// of it, the part of a map's entry, and each step of [`RecordHolder::path`]. A
/// value of another kind where a step expects one is left for the variable's own
/// read to refuse, and an absent optional value holds nothing.
fn each_held_mut(
    value: &mut Value,
    holder: &RecordHolder,
    visit: &mut dyn FnMut(&mut Value, &str) -> Result<(), StateRefusal>,
) -> Result<(), StateRefusal> {
    let mut steps: Vec<HeldStep> = Vec::with_capacity(holder.path.len() + 2);
    if holder.list {
        steps.push(HeldStep::Items);
        if let Some(part) = holder.part {
            steps.push(HeldStep::Part(part));
        }
    }
    steps.extend_from_slice(holder.path);
    walk_held_mut(value, &steps, holder.variable, visit)
}

fn walk_held_mut(
    value: &mut Value,
    steps: &[HeldStep],
    what: &str,
    visit: &mut dyn FnMut(&mut Value, &str) -> Result<(), StateRefusal>,
) -> Result<(), StateRefusal> {
    if matches!(value, Value::Null) {
        return Ok(());
    }
    let Some((step, rest)) = steps.split_first() else {
        return visit(value, what);
    };
    match *step {
        HeldStep::Field(id) => match value {
            Value::Object(members) => match members.iter_mut().find(|(name, _)| name == id) {
                Some((_, member)) => walk_held_mut(member, rest, &format!("{what}.{id}"), visit),
                None => Ok(()),
            },
            _ => Ok(()),
        },
        HeldStep::Items => match value {
            Value::Array(items) => {
                for (i, item) in items.iter_mut().enumerate() {
                    walk_held_mut(item, rest, &format!("{what}[{i}]"), visit)?;
                }
                Ok(())
            }
            _ => Ok(()),
        },
        HeldStep::Part(part) => match value {
            Value::Array(entry) => match entry.get_mut(part) {
                Some(held) => walk_held_mut(held, rest, &format!("{what}[{part}]"), visit),
                None => Ok(()),
            },
            _ => Ok(()),
        },
        HeldStep::Case { tag, variant } => {
            let in_case = matches!(value.member(tag), Some(Value::Text(name)) if name == variant);
            if in_case {
                walk_held_mut(value, rest, what, visit)
            } else {
                Ok(())
            }
        }
    }
}

/// The record `holder` holds in `item`, an item of the array its variable is
/// saved as: the item itself, or the part of the map entry `[key, value]` it
/// is. `None` for an item that is no such entry, which the variable's own read
/// refuses.
fn held_record(item: &Value, part: Option<usize>) -> Option<&Value> {
    match (part, item) {
        (None, item) => Some(item),
        (Some(part), Value::Array(entry)) => entry.get(part),
        (Some(_), _) => None,
    }
}

/// The path a refusal names the record of `holder` at item `i` by.
fn held_path(variable: &str, i: usize, part: Option<usize>) -> String {
    match part {
        Some(part) => format!("{variable}[{i}][{part}]"),
        None => format!("{variable}[{i}]"),
    }
}

/// One delayed `<send>` that has not been delivered yet.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSend {
    /// When it comes due, in milliseconds since the Unix epoch on the wall
    /// clock of the host that saved it (module docs).
    pub due: u64,
    /// What it does when it comes due.
    pub act: SavedAct,
}

/// What a waiting `<send>` does when it comes due: its own event on this
/// session's external queue or on its internal queue (`#_internal`), an act a
/// host-served processor performs (§scxml-6.2.5), or, in a tree of sessions
/// (format 2 and 3), an event for the parent or for a running child of this
/// session, sessions the saved tree holds (docs/adr/0045).
///
/// A delayed send to any other session is none of them, and a document that
/// makes one is generated without the save API (§2.15): such a send is
/// delivered through a session this state does not carry.
///
/// An act that delivers an event of this session's send holds the session that
/// sent it, its `sender`. The SCXML processor delivers that event, so its origin
/// is the sender's SCXML pair. A format-3 text writes the pair beside the id, and
/// a reader refuses one that is not that pair, so the act holds the id alone
/// (docs/adr/0090, section 7).
#[derive(Clone, Debug, PartialEq)]
pub enum SavedAct {
    /// An event for the session that started this one (`#_parent`).
    Parent {
        /// The event's name, as the parent resolves it.
        event: String,
        /// `_event.data`, as the wire carries it.
        data: String,
        /// The `<send>`'s id, which a `<cancel>` names.
        send_id: String,
        /// The id of this session, which sent it.
        sender: String,
    },
    /// An event for a running child of this session (`#_<invokeid>`).
    Child {
        /// The id the target names the child's `<invoke>` by.
        invoke_id: String,
        /// The event's name, as the child resolves it.
        event: String,
        /// `_event.data`, as the wire carries it.
        data: String,
        /// The `<send>`'s id, which a `<cancel>` names.
        send_id: String,
        /// The id of this session, which sent it.
        sender: String,
    },
    /// An event for this session's external queue.
    Raise {
        /// The event's name, as the document spells it.
        event: String,
        /// `_event.data`, as the wire carries it.
        data: String,
        /// The `<send>`'s id, which `_event.sendid` carries and a `<cancel>`
        /// names.
        send_id: String,
        /// The id of this session, which sent it. Empty only in a state read
        /// from a format-1 text that stored none: such a send is armed as this
        /// session's own.
        sender: String,
    },
    /// An event for this session's internal queue. It carries no origin and no
    /// sender: the event it delivers is an internal event, whose origin the
    /// processor leaves blank (docs/adr/0090, section 2).
    Internal {
        /// The event's name, as the document spells it.
        event: String,
        /// `_event.data`, as the wire carries it.
        data: String,
        /// The `<send>`'s id, which a `<cancel>` names.
        send_id: String,
    },
    /// A `<send>` a host-served processor performs.
    Host(SavedHostSend),
}

/// A delayed `<send>` addressed to a host-served processor, as it is performed
/// when it comes due (§scxml-6.2.5): every field is what the document wrote,
/// so a handler sees the request it would have seen had there been no delay.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedHostSend {
    /// The `type` the send named.
    pub processor_type: String,
    /// `<send event>`.
    pub event: String,
    /// `<send target>`, empty when the document named none.
    pub target: String,
    /// Inline `<content>`, empty when the document carried none.
    pub content: String,
    /// `<param>` values by name, ordered by name; a repeated name keeps every
    /// value in document order.
    pub params: Vec<(String, Vec<String>)>,
    /// The send's id.
    pub send_id: String,
    /// The event's `_event.data` as a local delivery would carry it.
    pub data: String,
    /// `_event.invokeid` of the event being processed when the `<send>`
    /// executed.
    pub invoke_id: String,
}

/// An `<invoke>` a declared host invoker is running, as it is started again
/// (§scxml-6.4.1): every field is what the request the host was handed carried,
/// so the restarted invocation reads as the one the document began.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedHostInvoke {
    /// The `type` the `<invoke>` named.
    pub processor_type: String,
    /// The invoke's id, which `done.invoke.<id>` names.
    pub invoke_id: String,
    /// Which start of that `<invoke>` in this session it is, counted from 1:
    /// the count [`SavedState::host_invoke_starts`] holds for it, since a state
    /// re-entered cancels the earlier start before it makes the next. A restore
    /// starts the invocation again under this number
    /// ([`crate::HostInvokeRequest::start`]; docs/adr/0107, D4). A state of
    /// format 1, 2 or 3 holds none, and its invocation is read as start 1: no
    /// host keyed a start by its number before format 4.
    pub start: u64,
    /// `<invoke src>`, empty when the document named none.
    pub src: String,
    /// `<param>` values by name, ordered by name; a repeated name keeps every
    /// value in document order. Without the engine's own deadline parameter,
    /// which `due` holds.
    pub params: Vec<(String, Vec<String>)>,
    /// The namelist and `<param>` pairs as JSON, as the request carried them.
    pub data: String,
    /// Inline `<content>`, empty when the document carried none.
    pub content: String,
    /// When its deadline comes due, in milliseconds since the Unix epoch on the
    /// wall clock of the host that saved it; `None` for an invocation that has
    /// none. Already past for one that came due while the machine waited to be
    /// restarted.
    pub due: Option<u64>,
}

/// `params` as a saved state writes them: an object of arrays of texts, in the
/// order given.
fn params_to_value(params: &[(String, Vec<String>)]) -> Value {
    Value::Object(
        params
            .iter()
            .map(|(name, values)| {
                (
                    name.clone(),
                    Value::Array(values.iter().cloned().map(Value::Text).collect()),
                )
            })
            .collect(),
    )
}

/// The member `params` of `value`, read as an object of arrays of texts; `what`
/// names `value` in a refusal.
fn read_params(value: &Value, what: &str) -> Result<Vec<(String, Vec<String>)>, StateRefusal> {
    match value.member("params") {
        Some(Value::Object(members)) => members
            .iter()
            .map(|(name, values)| match values {
                Value::Array(items) => items
                    .iter()
                    .map(|v| match v {
                        Value::Text(s) => Ok(s.clone()),
                        _ => Err(StateRefusal::new(format!(
                            "'{what}.params.{name}' holds a value that is not a text"
                        ))),
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(|values| (name.clone(), values)),
                _ => Err(StateRefusal::new(format!(
                    "'{what}.params.{name}' is not an array"
                ))),
            })
            .collect(),
        Some(_) => Err(StateRefusal::new(format!(
            "'{what}.params' is not an object"
        ))),
        None => Err(StateRefusal::new(format!("'{what}' has no 'params'"))),
    }
}

/// A moment, as the text a saved state writes it as — milliseconds since the
/// Unix epoch — which `what` (the member, named in a refusal) holds.
///
/// A text of digits, as every 64-bit integer is, and one a signed 64-bit reader
/// holds too: the format is the same on every backend.
fn read_moment(written: &str, what: &str) -> Result<u64, StateRefusal> {
    written
        .parse::<u64>()
        .ok()
        .filter(|d| {
            // `parse` also reads a leading `+`, which the other backends refuse,
            // and which no backend writes.
            *d <= i64::MAX as u64 && written.bytes().all(|b| b.is_ascii_digit())
        })
        .ok_or_else(|| {
            StateRefusal::new(format!(
                "'{what}' ({written}) is not a whole number of milliseconds"
            ))
        })
}

/// A host-run start's token, as the text a saved state writes it as: digits,
/// within a signed 64-bit count, as every backend reads one.
fn read_token(written: &str, what: &str) -> Result<u64, StateRefusal> {
    written
        .parse::<u64>()
        .ok()
        .filter(|t| *t <= i64::MAX as u64 && written.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| {
            StateRefusal::new(format!(
                "'{what}' ({written}) is not a whole number a token can be"
            ))
        })
}

/// The generation of an entry of a link's table, as the text a saved state
/// writes it as: digits with no leading zero, over the whole unsigned 64-bit
/// range a handle's generation spans, whose last value marks an entry retired.
fn read_generation(written: &str, what: &str) -> Result<u64, StateRefusal> {
    written
        .parse::<u64>()
        .ok()
        .filter(|generation| generation.to_string() == written)
        .ok_or_else(|| {
            StateRefusal::new(format!(
                "'{what}' ({written}) is not a whole number a generation can be"
            ))
        })
}

/// A count of starts, as the text a tree of sessions writes it as: a
/// positive whole number in digits, with no leading zero, within a signed
/// 64-bit count, as every backend reads one.
fn read_count(written: &str, what: &str) -> Result<u64, StateRefusal> {
    written
        .parse::<u64>()
        .ok()
        .filter(|count| {
            *count >= 1
                && *count <= i64::MAX as u64
                && !written.starts_with('0')
                && written.bytes().all(|b| b.is_ascii_digit())
        })
        .ok_or_else(|| {
            StateRefusal::new(format!(
                "'{what}' ({written}) is not a count of starts, a whole number from 1"
            ))
        })
}

/// An event's origin as format 3 writes it (docs/adr/0090, section 7): the
/// pair, `processor` first and `address` second, or `null` for none.
fn origin_to_value(origin: Option<&EventOrigin>) -> Value {
    origin.map_or(Value::Null, |origin| {
        Value::Object(vec![
            (
                "processor".to_string(),
                Value::Text(origin.processor.clone()),
            ),
            ("address".to_string(), Value::Text(origin.address.clone())),
        ])
    })
}

/// An event's sender as format 3 writes it: the id of the session that sent
/// it, or `null` for an event no session sent.
fn sender_to_value(sender: &str) -> Value {
    if sender.is_empty() {
        Value::Null
    } else {
        Value::Text(sender.to_string())
    }
}

/// The `origin` of `record`, a record of a format-3 text that `what` names:
/// the pair as it is written, or `None` for `null` (docs/adr/0090, section 7).
/// Never half a pair: one with a member missing, empty or added is refused, as
/// is a value that is neither `null` nor a pair.
fn read_origin(record: &Value, what: &str) -> Result<Option<EventOrigin>, StateRefusal> {
    let members = match record.member("origin") {
        Some(Value::Null) => return Ok(None),
        Some(Value::Object(members)) => members,
        Some(_) => {
            return Err(StateRefusal::new(format!(
                "'{what}.origin' is neither null nor a pair"
            )))
        }
        None => return Err(StateRefusal::new(format!("'{what}' has no 'origin'"))),
    };
    if let Some((added, _)) = members
        .iter()
        .find(|(name, _)| name != "processor" && name != "address")
    {
        return Err(StateRefusal::new(format!(
            "'{what}.origin' holds '{added}', and a pair holds its processor and its \
             address alone"
        )));
    }
    let member = |name: &str| match members.iter().find(|(k, _)| k == name) {
        Some((_, Value::Text(s))) if !s.is_empty() => Ok(s.clone()),
        Some((_, Value::Text(_))) => Err(StateRefusal::new(format!(
            "'{what}.origin.{name}' is empty, and a pair is never half a pair"
        ))),
        Some(_) => Err(StateRefusal::new(format!(
            "'{what}.origin.{name}' is not a text"
        ))),
        None => Err(StateRefusal::new(format!(
            "'{what}.origin' has no '{name}'"
        ))),
    };
    Ok(Some(EventOrigin::new(
        member("processor")?,
        member("address")?,
    )))
}

/// The `sender` of `record`, a record of a format-3 text that `what` names: the
/// id of the session that sent its event, or empty for `null`. A text that is
/// not a session id, an XML Nmtoken, is refused.
fn read_sender(record: &Value, what: &str) -> Result<String, StateRefusal> {
    match record.member("sender") {
        Some(Value::Null) => Ok(String::new()),
        Some(Value::Text(id)) if crate::helpers::session_id::is_nmtoken(id) => Ok(id.clone()),
        Some(Value::Text(id)) => Err(StateRefusal::new(format!(
            "'{what}.sender' ({id}) is not a session id, which is an XML Nmtoken"
        ))),
        Some(_) => Err(StateRefusal::new(format!(
            "'{what}.sender' is neither null nor a session id"
        ))),
        None => Err(StateRefusal::new(format!("'{what}' has no 'sender'"))),
    }
}

/// Refuse a waiting send of this session whose `origin` is not the SCXML pair
/// of its `sender`: the act is this session's own send, and the SCXML processor
/// delivers it with the session's own location as its origin (docs/adr/0090,
/// section 7).
fn check_own_pair(
    origin: Option<&EventOrigin>,
    sender: &str,
    what: &str,
) -> Result<(), StateRefusal> {
    if origin == Some(&scxml_origin(sender)) {
        Ok(())
    } else {
        Err(StateRefusal::new(format!(
            "'{what}.sender' is '{sender}', and '{what}.origin' is not the SCXML pair of \
             that session"
        )))
    }
}

/// Refuse a queued event whose `sender` stands beside a `null` origin: a
/// session that sent an event always has a reply address. The two are
/// otherwise independent, each taken as it is written: the address is the reply
/// address the processor that delivered the event wrote, which for a remote
/// child over the Mesh transport is its session endpoint and not the SCXML
/// location of its id (docs/adr/0090, section 7).
fn check_event_sender(
    origin: Option<&EventOrigin>,
    sender: &str,
    what: &str,
) -> Result<(), StateRefusal> {
    if sender.is_empty() || origin.is_some() {
        Ok(())
    } else {
        Err(StateRefusal::new(format!(
            "'{what}.sender' is '{sender}', and '{what}.origin' is null: a session that \
             sent an event has a reply address"
        )))
    }
}

impl SavedHostInvoke {
    /// The invocation as a text of `format` writes it: format 4 writes its
    /// `start` after its `id`; format 1 holds none.
    fn to_value(&self, format: u32) -> Value {
        let text = |s: &str| Value::Text(s.to_string());
        let mut members = vec![
            ("type".to_string(), text(&self.processor_type)),
            ("id".to_string(), text(&self.invoke_id)),
        ];
        if format >= FORMAT_4 {
            members.push(("start".to_string(), Value::Text(self.start.to_string())));
        }
        members.extend([
            ("src".to_string(), text(&self.src)),
            ("params".to_string(), params_to_value(&self.params)),
            ("data".to_string(), text(&self.data)),
            ("content".to_string(), text(&self.content)),
            (
                "due".to_string(),
                self.due
                    .map_or(Value::Null, |due| Value::Text(due.to_string())),
            ),
        ]);
        Value::Object(members)
    }

    /// The invocation `value` of a state of `format`; `what` names it in a
    /// refusal. One of format 1, 2 or 3 is read as start 1 ([`Self::start`]).
    fn from_value(value: &Value, what: &str, format: u32) -> Result<Self, StateRefusal> {
        let text = |key: &str| match value.member(key) {
            Some(Value::Text(s)) => Ok(s.clone()),
            Some(_) => Err(StateRefusal::new(format!("'{what}.{key}' is not a text"))),
            None => Err(StateRefusal::new(format!("'{what}' has no '{key}'"))),
        };
        let start = if format >= FORMAT_4 {
            read_count(&text("start")?, &format!("{what}.start"))?
        } else {
            1
        };
        let due = match value.member("due") {
            Some(Value::Null) => None,
            Some(Value::Text(written)) => Some(read_moment(written, &format!("{what}.due"))?),
            Some(_) => {
                return Err(StateRefusal::new(format!(
                    "'{what}.due' is neither a text nor null"
                )))
            }
            None => return Err(StateRefusal::new(format!("'{what}' has no 'due'"))),
        };
        Ok(Self {
            processor_type: text("type")?,
            invoke_id: text("id")?,
            start,
            src: text("src")?,
            params: read_params(value, what)?,
            data: text("data")?,
            content: text("content")?,
            due,
        })
    }
}

impl SavedSend {
    /// The waiting send as a text of `format` writes it.
    fn to_value(&self, format: u32) -> Value {
        let text = |s: &str| Value::Text(s.to_string());
        // The members that hold the origin of the event `sender` sent, or of an
        // event with none for the empty `sender` (docs/adr/0090, section 7):
        // format 1 stores the sending session's id as `origin`, and format 3 the
        // session's SCXML pair, then its id.
        let origin_members = |sender: &str| {
            if format == FORMAT_1 {
                vec![("origin".to_string(), text(sender))]
            } else {
                vec![
                    (
                        "origin".to_string(),
                        origin_to_value(scxml_origin_of(sender).as_ref()),
                    ),
                    ("sender".to_string(), sender_to_value(sender)),
                ]
            }
        };
        let mut members = vec![
            ("due".to_string(), Value::Text(self.due.to_string())),
            (
                "act".to_string(),
                text(match self.act {
                    SavedAct::Raise { .. } => "raise",
                    SavedAct::Internal { .. } => "internal",
                    SavedAct::Host(_) => "host",
                    SavedAct::Parent { .. } => "parent",
                    SavedAct::Child { .. } => "child",
                }),
            ),
        ];
        match &self.act {
            SavedAct::Parent {
                event,
                data,
                send_id,
                sender,
            } => {
                members.extend([
                    ("event".to_string(), text(event)),
                    ("data".to_string(), text(data)),
                    ("sendid".to_string(), text(send_id)),
                ]);
                members.extend(origin_members(sender));
            }
            SavedAct::Child {
                invoke_id,
                event,
                data,
                send_id,
                sender,
            } => {
                members.extend([
                    ("invokeid".to_string(), text(invoke_id)),
                    ("event".to_string(), text(event)),
                    ("data".to_string(), text(data)),
                    ("sendid".to_string(), text(send_id)),
                ]);
                members.extend(origin_members(sender));
            }
            SavedAct::Raise {
                event,
                data,
                send_id,
                sender,
            } => {
                members.extend([
                    ("event".to_string(), text(event)),
                    ("data".to_string(), text(data)),
                    ("sendid".to_string(), text(send_id)),
                ]);
                members.extend(origin_members(sender));
            }
            SavedAct::Internal {
                event,
                data,
                send_id,
            } => {
                members.extend([
                    ("event".to_string(), text(event)),
                    ("data".to_string(), text(data)),
                    ("sendid".to_string(), text(send_id)),
                ]);
                // An internal event has no origin and no sender (docs/adr/0090,
                // section 2): `"origin":null,"sender":null` in format 3.
                members.extend(origin_members(""));
            }
            SavedAct::Host(host) => members.extend([
                ("type".to_string(), text(&host.processor_type)),
                ("event".to_string(), text(&host.event)),
                ("target".to_string(), text(&host.target)),
                ("content".to_string(), text(&host.content)),
                ("params".to_string(), params_to_value(&host.params)),
                ("sendid".to_string(), text(&host.send_id)),
                ("data".to_string(), text(&host.data)),
                ("invokeid".to_string(), text(&host.invoke_id)),
            ]),
        }
        Value::Object(members)
    }

    /// The waiting send `value`, of a state of `format` whose session is
    /// `session_id` (empty in format 1, which holds none); `what` names it in a
    /// refusal. A send to the parent or to a child is an act of a tree of
    /// sessions (format 2 and 3) only.
    fn from_value(
        value: &Value,
        what: &str,
        format: u32,
        session_id: &str,
    ) -> Result<Self, StateRefusal> {
        let text = |key: &str| match value.member(key) {
            Some(Value::Text(s)) => Ok(s.clone()),
            Some(_) => Err(StateRefusal::new(format!("'{what}.{key}' is not a text"))),
            None => Err(StateRefusal::new(format!("'{what}' has no '{key}'"))),
        };
        // docs/adr/0090, section 7: the sender of an act that delivers an event
        // this session sent. Format 3 writes it, with the SCXML pair of it as the
        // origin. Formats 1 and 2 store the id alone as `origin`, or the
        // session's location as one backend stored it; a format-2 act that
        // stored none is read as sent by the session that holds it. A format-1
        // text holds no session id, and its machine arms such an act as its own
        // ([`arm_pending`]).
        // A format-3 act names this session as its sender, and no other: the
        // act is this session's own send, in the root and in every child.
        let sender = |act: &str| -> Result<String, StateRefusal> {
            if format >= FORMAT_3 {
                let origin = read_origin(value, what)?;
                let sender = read_sender(value, what)?;
                if sender.is_empty() {
                    return Err(StateRefusal::new(format!(
                        "'{what}' is a send of this session, and it names no sender"
                    )));
                }
                check_own_pair(origin.as_ref(), &sender, what)?;
                if sender != session_id {
                    return Err(StateRefusal::new(format!(
                        "'{what}.sender' is '{sender}', and this session is '{session_id}': a \
                         {act} act is this session's own send"
                    )));
                }
                Ok(sender)
            } else {
                let origin = text("origin")?;
                if origin.is_empty() {
                    return Ok(session_id.to_string());
                }
                // A stored origin names the act's session by its id or by its
                // SCXML location, and the sender read from it is that id, an
                // XML Nmtoken. Any other text, the location prefix alone among
                // them, names no session; a queued event that stored such a
                // text is read as the pair as saved instead (docs/adr/0090,
                // section 7).
                let stored = read_stored_sender(&origin);
                if !crate::helpers::session_id::is_nmtoken(&stored) {
                    return Err(StateRefusal::new(format!(
                        "'{what}.origin' is '{origin}', which names no session: a {act} act \
                         is a session's own send, and its stored origin is that session's id \
                         or its SCXML location"
                    )));
                }
                Ok(stored)
            }
        };
        let due = read_moment(&text("due")?, &format!("{what}.due"))?;
        let act = match text("act")?.as_str() {
            "parent" if format != FORMAT_1 => SavedAct::Parent {
                event: text("event")?,
                data: text("data")?,
                send_id: text("sendid")?,
                sender: sender("parent")?,
            },
            "child" if format != FORMAT_1 => SavedAct::Child {
                invoke_id: text("invokeid")?,
                event: text("event")?,
                data: text("data")?,
                send_id: text("sendid")?,
                sender: sender("child")?,
            },
            "raise" => SavedAct::Raise {
                event: text("event")?,
                data: text("data")?,
                send_id: text("sendid")?,
                sender: sender("raise")?,
            },
            "internal" => {
                // The event it delivers is an internal event, which has no
                // origin (docs/adr/0090, section 2): format 3 writes none, and
                // the `origin` formats 1 and 2 stored is not read.
                if format >= FORMAT_3 {
                    if read_origin(value, what)?.is_some() || !read_sender(value, what)?.is_empty()
                    {
                        return Err(StateRefusal::new(format!(
                            "'{what}' is a send to the internal queue, whose event has no \
                             origin, and it holds an origin or a sender"
                        )));
                    }
                } else {
                    // Present as the grammar of formats 1 and 2 has it, and not read.
                    let _stored_sender = text("origin")?;
                }
                SavedAct::Internal {
                    event: text("event")?,
                    data: text("data")?,
                    send_id: text("sendid")?,
                }
            }
            "host" => SavedAct::Host(SavedHostSend {
                processor_type: text("type")?,
                event: text("event")?,
                target: text("target")?,
                content: text("content")?,
                params: read_params(value, what)?,
                send_id: text("sendid")?,
                data: text("data")?,
                invoke_id: text("invokeid")?,
            }),
            other if format == FORMAT_1 => {
                return Err(StateRefusal::new(format!(
                    "'{what}.act' is '{other}', which is not raise, internal or host, the acts \
                     of format 1"
                )))
            }
            other => {
                return Err(StateRefusal::new(format!(
                    "'{what}.act' is '{other}', which is not raise, internal, host, parent or \
                     child"
                )))
            }
        };
        Ok(Self { due, act })
    }
}

/// One event of a saved external queue: its name and the `_event` fields a
/// document can read (§scxml-5.10.1). A typed payload is not saved — it is
/// lifted again from `data` when the event is delivered, the one path every
/// other delivery takes. An event the coupling of a link raised, which its
/// queue holds as its record, is not saved at all (docs/adr/0086, section 8,
/// item 8).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedEvent {
    /// The event's name, as the document spells it.
    pub name: String,
    /// `_event.data`, as the wire carries it.
    pub data: String,
    /// `_event.type`: `internal`, `external` or `platform`.
    pub event_type: String,
    /// `_event.sendid`.
    pub send_id: String,
    /// `_event.origin` and `_event.origintype`: the pair the processor that
    /// delivered the event wrote, `None` for an event no processor stamped
    /// (docs/adr/0090).
    pub origin: Option<EventOrigin>,
    /// The id of the session that sent the event, written by the processor
    /// that delivered it from that session: the SCXML Event I/O Processor for a
    /// local session, the Mesh transport for a remote child or parent. Empty for
    /// any other sender, and independent of the reply address in `origin`,
    /// which is never `None` beside a sender (docs/adr/0090, section 7).
    pub sender: String,
    /// `_event.invokeid`.
    pub invoke_id: String,
    /// The token a host-run invocation's completion or failure was stamped
    /// with when `EngineState::complete_host_invoke` accepted it, `None` for any
    /// other event.
    ///
    /// The engine refuses a host `done.invoke` that carries none when it is
    /// dequeued, because it may be a cancelled run's late reply. A completion
    /// that was accepted and is still queued has to keep the stamp across a
    /// save, or the restored machine would refuse the one answer it was
    /// waiting for. Written as it was, not as a guess from the event's name:
    /// an event a host raised through the ordinary door and the engine had yet
    /// to refuse is one the restored machine must still refuse.
    pub host_invoke_token: Option<u64>,
}

impl SavedEvent {
    /// The event as a text of `format` writes it. Format 3 writes the pair and
    /// the sender (docs/adr/0090, section 7). Format 1 writes the `origin` text
    /// format 2 stored, the sender's id for an event a session sent and the
    /// address otherwise, and the pair's processor as `origintype`; both are
    /// empty for none.
    fn to_value(&self, format: u32) -> Value {
        let text = |s: &str| Value::Text(s.to_string());
        let mut members = vec![
            ("name".to_string(), text(&self.name)),
            ("data".to_string(), text(&self.data)),
            ("type".to_string(), text(&self.event_type)),
            ("sendid".to_string(), text(&self.send_id)),
        ];
        if format == FORMAT_1 {
            members.extend([
                (
                    "origin".to_string(),
                    text(&stored_origin_text(self.origin.as_ref(), &self.sender)),
                ),
                (
                    "origintype".to_string(),
                    text(
                        self.origin
                            .as_ref()
                            .map_or("", |origin| origin.processor.as_str()),
                    ),
                ),
            ]);
        } else {
            members.extend([
                ("origin".to_string(), origin_to_value(self.origin.as_ref())),
                ("sender".to_string(), sender_to_value(&self.sender)),
            ]);
        }
        members.extend([
            ("invokeid".to_string(), text(&self.invoke_id)),
            (
                "hostinvoketoken".to_string(),
                self.host_invoke_token
                    .map_or(Value::Null, |token| Value::Text(token.to_string())),
            ),
        ]);
        Value::Object(members)
    }

    /// The queued event `value`, of a state of `format`; `what` names it in a
    /// refusal.
    fn from_value(value: &Value, what: &str, format: u32) -> Result<Self, StateRefusal> {
        let text = |key: &str| match value.member(key) {
            Some(Value::Text(s)) => Ok(s.clone()),
            Some(_) => Err(StateRefusal::new(format!("'{what}.{key}' is not a text"))),
            None => Err(StateRefusal::new(format!("'{what}' has no '{key}'"))),
        };
        // docs/adr/0090, section 7: format 3 holds the pair and the sender as
        // they are written; a format-1 or format-2 `origin` and `origintype` are
        // read by the table of that section.
        let (origin, sender) = if format >= FORMAT_3 {
            let origin = read_origin(value, what)?;
            let sender = read_sender(value, what)?;
            check_event_sender(origin.as_ref(), &sender, what)?;
            (origin, sender)
        } else {
            let stored = read_stored_origin(&text("origin")?, &text("origintype")?);
            (stored.origin, stored.sender)
        };
        let host_invoke_token = match value.member("hostinvoketoken") {
            Some(Value::Null) => None,
            Some(Value::Text(written)) => {
                Some(read_token(written, &format!("{what}.hostinvoketoken"))?)
            }
            Some(_) => {
                return Err(StateRefusal::new(format!(
                    "'{what}.hostinvoketoken' is neither a text nor null"
                )))
            }
            None => {
                return Err(StateRefusal::new(format!(
                    "'{what}' has no 'hostinvoketoken'"
                )))
            }
        };
        Ok(Self {
            name: text("name")?,
            data: text("data")?,
            event_type: text("type")?,
            send_id: text("sendid")?,
            origin,
            sender,
            invoke_id: text("invokeid")?,
            host_invoke_token,
        })
    }
}

/// The containers a child's session stands in below its parent's session: the
/// parent's `invokes`, the child, and the session's own object counted there.
const CHILD_LEVELS: usize = 3;

/// The most containers a session nests besides its variables and its children:
/// the values of one parameter of a waiting `<send>`, an array in `params`, in
/// the send, in `pending`, in the session.
const OWN_LEVELS: usize = 5;

impl SavedState {
    /// The variable `id`, or a refusal naming it.
    pub fn variable(&self, id: &str) -> Result<&Value, StateRefusal> {
        self.variables
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, v)| v)
            .ok_or_else(|| StateRefusal::new(format!("the saved state has no variable '{id}'")))
    }

    /// The format this state is written in: [`FORMAT_5`] for a tree of
    /// sessions, [`FORMAT_1`] for a state that names its running children by id
    /// alone. A tree read from a format-2 text holds the pairs its origins are
    /// read as (docs/adr/0090, section 7), one read from a format-2 or format-3
    /// text the start numbers its host-run invocations are read as
    /// ([`SavedHostInvoke::start`]), and one read from a format before 5 no
    /// incarnation ([`Self::incarnation`]), and each is written as format 5.
    pub fn format(&self) -> u32 {
        match self.invokes {
            SavedInvokes::Restarted(_) => FORMAT_1,
            SavedInvokes::Resumed(_) => FORMAT_5,
        }
    }

    /// How many times the host-run `<invoke>` `id` had started in this session
    /// when it was saved: 0 for one that had not.
    pub fn host_invoke_start(&self, id: &str) -> u64 {
        self.host_invoke_starts
            .iter()
            .find(|(invoke, _)| invoke == id)
            .map_or(0, |(_, count)| *count)
    }

    /// The id a restore binds the session to: the saved one, for a tree of
    /// sessions, since the session carries on and every child's id and a
    /// peer's address name it (docs/adr/0045); `None` for a format-1 state,
    /// which holds none, so the restored machine keeps the id it was created
    /// with.
    pub fn bound_session_id(&self) -> Option<&str> {
        (self.format() != FORMAT_1).then_some(self.session_id.as_str())
    }

    /// How many times the `<invoke>` `id` had started in this session when it
    /// was saved: 0 for one that had not, and for every one of a format-1
    /// state, which holds no count.
    pub fn invoke_start(&self, id: &str) -> u64 {
        self.invoke_starts
            .iter()
            .find(|(invoke, _)| invoke == id)
            .map_or(0, |(_, count)| *count)
    }

    /// The earliest moment something this state holds comes due, in
    /// milliseconds since the Unix epoch: a delayed `<send>` still waiting, the
    /// deadline of a host-run `<invoke>`, or either of them in a running child
    /// at any depth. `None` when nothing waits for a moment.
    ///
    /// What a host that keeps many saved sessions out of memory indexes each
    /// one by, written beside the state, so that it loads a session again when
    /// its first wait ends and the restore arms what came due (docs/adr/0107,
    /// decision D5). A format-1 state holds nothing of its children, so only
    /// its own waits count.
    pub fn earliest_due(&self) -> Option<u64> {
        let children = match &self.invokes {
            SavedInvokes::Resumed(children) => children
                .iter()
                .filter_map(|child| child.session.earliest_due())
                .min(),
            SavedInvokes::Restarted(_) => None,
        };
        self.pending
            .iter()
            .map(|send| send.due)
            .chain(self.host_invokes.iter().filter_map(|invoke| invoke.due))
            .chain(children)
            .min()
    }

    /// Whether a call of a seam that waits (docs/adr/0243, D1) that this session
    /// or a running child at any depth started was running when the state was
    /// saved. The call ended with the process that ran it, and the restore
    /// makes it again under the identity it had; nothing outside the machine
    /// brings its answer. A format-1 state holds nothing of its children, and no
    /// call of its own.
    pub fn runs_seam_calls(&self) -> bool {
        let of_a_child = match &self.invokes {
            SavedInvokes::Resumed(children) => {
                children.iter().any(|child| child.session.runs_seam_calls())
            }
            SavedInvokes::Restarted(_) => false,
        };
        of_a_child
            || self
                .host_invokes
                .iter()
                .any(|invoke| invoke.processor_type == crate::host_processor::SEAM_INVOKE_TYPE)
    }

    /// Whether a restore from this state may start again start `start` of the
    /// host-run `<invoke>` `invoke` of the session `session`, this one or a child
    /// at any depth: the state holds it running, or holds nothing of the
    /// children it lists, as a format-1 state does, so nothing says that one of
    /// theirs ended. A start this denies that was made before the state was saved
    /// is never made again: the count of an `<invoke>`'s starts only rises
    /// ([`Self::host_invoke_starts`]), and a child's id holds the number of its
    /// own start.
    pub fn runs_host_invoke(&self, session: &str, invoke: &str, start: u64) -> bool {
        if self.session_id == session {
            return self
                .host_invokes
                .iter()
                .any(|running| running.invoke_id == invoke && running.start == start);
        }
        match &self.invokes {
            SavedInvokes::Resumed(children) => children
                .iter()
                .any(|child| child.session.runs_host_invoke(session, invoke, start)),
            SavedInvokes::Restarted(ids) => !ids.is_empty(),
        }
    }

    /// The most containers the text of the state nests, one inside another: a
    /// variable stands in the session's object and `variables`, and a child's
    /// session in the `invokes` of its parent's, whose own other members nest
    /// at most [`OWN_LEVELS`].
    fn levels_at_most(&self) -> usize {
        let variables = self.variables.iter().map(|(_, value)| 2 + value.depth());
        let children = match &self.invokes {
            SavedInvokes::Resumed(children) => children.as_slice(),
            SavedInvokes::Restarted(_) => &[],
        };
        children
            .iter()
            .map(|child| CHILD_LEVELS + child.session.levels_at_most())
            .chain(variables)
            .fold(OWN_LEVELS, usize::max)
    }

    /// Whether a restore reads the text of the state, or why not: one that
    /// nests past [`json::MAX_DEPTH`] is refused by every reader of every
    /// backend. The text itself is read back only where it could.
    fn would_be_read(&self) -> Result<(), StateRefusal> {
        if self.levels_at_most() <= json::MAX_DEPTH {
            return Ok(());
        }
        json::parse(&self.to_json()).map(|_| ()).map_err(|why| {
            StateRefusal::new(format!(
                "the saved state would be {why}, so no restore would read it: each session \
                 running inside another nests its state {CHILD_LEVELS} levels deeper"
            ))
        })
    }

    /// The state as `sce-saved-state` JSON, in the format it is of
    /// ([`Self::format`]): the root of the text, with its `format`.
    pub fn to_json(&self) -> String {
        let mut members = vec![(
            "format".to_string(),
            Value::Number(self.format().to_string()),
        )];
        members.extend(self.members(true));
        json::write(&Value::Object(members))
    }

    /// The members of this session, in the order every backend writes them:
    /// format 1's, and in a tree `sessionid` after `shape`, the root's
    /// `incarnation` after `sessionid` when it holds one, `invokestarts` after
    /// `invokes` and `hostinvokestarts` after `hostinvokes`, each running
    /// child's session written by the same rule and in the format of the root.
    /// `root` says whether this session is the root of the text: a child
    /// holds its root's incarnation, which the text holds once.
    fn members(&self, root: bool) -> Vec<(String, Value)> {
        let format = self.format();
        let mut members = vec![("shape".to_string(), Value::Text(self.shape.clone()))];
        if format != FORMAT_1 {
            members.push((
                "sessionid".to_string(),
                Value::Text(self.session_id.clone()),
            ));
            if let Some(incarnation) = self.incarnation.filter(|_| root) {
                members.push((
                    "incarnation".to_string(),
                    Value::Text(crate::helpers::session_id::incarnation_text(&incarnation)),
                ));
            }
        }
        members.extend([
            (
                "configuration".to_string(),
                Value::Array(
                    self.configuration
                        .iter()
                        .cloned()
                        .map(Value::Text)
                        .collect(),
                ),
            ),
            ("current".to_string(), Value::Text(self.current.clone())),
            (
                "variables".to_string(),
                Value::Object(self.variables.clone()),
            ),
            (
                "history".to_string(),
                Value::Object(
                    self.history
                        .iter()
                        .map(|(id, states)| {
                            (
                                id.clone(),
                                Value::Array(states.iter().cloned().map(Value::Text).collect()),
                            )
                        })
                        .collect(),
                ),
            ),
            (
                "pending".to_string(),
                Value::Array(
                    self.pending
                        .iter()
                        .map(|send| send.to_value(format))
                        .collect(),
                ),
            ),
        ]);
        match &self.invokes {
            SavedInvokes::Restarted(ids) => members.push((
                "invokes".to_string(),
                Value::Array(ids.iter().cloned().map(Value::Text).collect()),
            )),
            SavedInvokes::Resumed(children) => {
                members.push((
                    "invokes".to_string(),
                    Value::Array(children.iter().map(SavedChild::to_value).collect()),
                ));
                members.push((
                    "invokestarts".to_string(),
                    Value::Object(
                        self.invoke_starts
                            .iter()
                            .map(|(id, count)| (id.clone(), Value::Text(count.to_string())))
                            .collect(),
                    ),
                ));
            }
        }
        members.push((
            "hostinvokes".to_string(),
            Value::Array(
                self.host_invokes
                    .iter()
                    .map(|host| host.to_value(format))
                    .collect(),
            ),
        ));
        if format >= FORMAT_4 {
            members.push((
                "hostinvokestarts".to_string(),
                Value::Object(
                    self.host_invoke_starts
                        .iter()
                        .map(|(id, count)| (id.clone(), Value::Text(count.to_string())))
                        .collect(),
                ),
            ));
        }
        members.extend([
            (
                "hostinvoketoken".to_string(),
                Value::Text(self.host_invoke_token.to_string()),
            ),
            (
                "sendseq".to_string(),
                Value::Text(self.auto_send_seq.to_string()),
            ),
            (
                "external".to_string(),
                Value::Array(
                    self.external
                        .iter()
                        .map(|event| event.to_value(format))
                        .collect(),
                ),
            ),
        ]);
        // Absent for a machine that imports no link, so the text of every other
        // machine is the text it was before links had tables.
        if !self.links.is_empty() {
            members.push((
                "links".to_string(),
                Value::Object(
                    self.links
                        .iter()
                        .map(|(alias, entries)| {
                            (
                                alias.clone(),
                                Value::Array(entries.iter().map(link_entry_value).collect()),
                            )
                        })
                        .collect(),
                ),
            ));
        }
        // Absent, not empty, when no record schema is past its first revision:
        // the text of such a state is the text it was before revisions existed.
        if !self.revisions.is_empty() {
            members.push((
                "revisions".to_string(),
                Value::Object(
                    self.revisions
                        .iter()
                        .map(|(event, saved)| {
                            (
                                event.clone(),
                                Value::Object(vec![
                                    (
                                        "revision".to_string(),
                                        Value::Number(saved.revision.to_string()),
                                    ),
                                    ("fields".to_string(), Value::Text(saved.fields.clone())),
                                ]),
                            )
                        })
                        .collect(),
                ),
            ));
        }
        // Absent for a machine of no product line, so the text of every other
        // machine is the text it was before configurations were recorded.
        if let Some(features) = &self.features {
            members.push((
                "features".to_string(),
                Value::Array(features.iter().cloned().map(Value::Text).collect()),
            ));
        }
        members
    }

    /// Read `sce-saved-state` JSON, of format 1, 2, 3, 4 or 5, judged by its
    /// `format` before anything else is read. The shape is not judged here — the
    /// machine that restores it knows its own ([`upgrade`]).
    pub fn from_json(text: &str) -> Result<Self, StateRefusal> {
        let value =
            json::parse(text).map_err(|e| StateRefusal::new(format!("the saved state is {e}")))?;
        let format = match value.member("format") {
            Some(Value::Number(n)) if n == &FORMAT_1.to_string() => FORMAT_1,
            Some(Value::Number(n)) if n == &FORMAT_2.to_string() => FORMAT_2,
            Some(Value::Number(n)) if n == &FORMAT_3.to_string() => FORMAT_3,
            Some(Value::Number(n)) if n == &FORMAT_4.to_string() => FORMAT_4,
            Some(Value::Number(n)) if n == &FORMAT_5.to_string() => FORMAT_5,
            Some(other) => {
                return Err(StateRefusal::new(format!(
                    "the saved state is format {}, and this runtime reads formats {FORMAT_1}, \
                     {FORMAT_2}, {FORMAT_3}, {FORMAT_4} and {FORMAT_5}",
                    json::write(other)
                )))
            }
            None => return Err(StateRefusal::new("the saved state has no 'format'")),
        };
        let mut state = Self::from_session(&value, format)?;
        state.hold_incarnation(read_incarnation(&value, format)?);
        Ok(state)
    }

    /// Hold `incarnation`, the root's, in this session and in every session of
    /// its tree: each child holds its root's (docs/adr/0150, D6).
    fn hold_incarnation(&mut self, incarnation: Option<crate::helpers::session_id::Incarnation>) {
        self.incarnation = incarnation;
        if let SavedInvokes::Resumed(children) = &mut self.invokes {
            for child in children {
                child.session.hold_incarnation(incarnation);
            }
        }
    }

    /// The session `value` of a text of `format`: the root, or a child's
    /// `session`, which states no `format` of its own.
    fn from_session(value: &Value, format: u32) -> Result<Self, StateRefusal> {
        let field = |name: &str| {
            value
                .member(name)
                .ok_or_else(|| StateRefusal::new(format!("the saved state has no '{name}'")))
        };
        let text_of = |v: &Value, what: &str| match v {
            Value::Text(s) => Ok(s.clone()),
            _ => Err(StateRefusal::new(format!("'{what}' is not a text"))),
        };
        let configuration = match field("configuration")? {
            Value::Array(items) => items
                .iter()
                .map(|v| text_of(v, "configuration"))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(StateRefusal::new("'configuration' is not an array")),
        };
        let variables = match field("variables")? {
            Value::Object(members) => members.clone(),
            _ => return Err(StateRefusal::new("'variables' is not an object")),
        };
        let history = match field("history")? {
            Value::Object(members) => members
                .iter()
                .map(|(id, states)| match states {
                    Value::Array(items) => items
                        .iter()
                        .map(|v| text_of(v, &format!("history.{id}")))
                        .collect::<Result<Vec<_>, _>>()
                        .map(|states| (id.clone(), states)),
                    _ => Err(StateRefusal::new(format!("'history.{id}' is not an array"))),
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(StateRefusal::new("'history' is not an object")),
        };
        // A tree's own id, read before its waiting sends: a format-2 send that
        // stored no sender is the send of the session that holds it
        // (docs/adr/0090, section 7). A format-1 state holds none.
        let session_id = if format == FORMAT_1 {
            String::new()
        } else {
            let session_id = text_of(field("sessionid")?, "sessionid")?;
            if !crate::helpers::session_id::is_nmtoken(&session_id) {
                return Err(StateRefusal::new(format!(
                    "'sessionid' ({session_id}) is not an XML Nmtoken, which a session id is"
                )));
            }
            session_id
        };
        let pending = match field("pending")? {
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    SavedSend::from_value(v, &format!("pending[{i}]"), format, &session_id)
                })
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(StateRefusal::new("'pending' is not an array")),
        };
        let invokes = match (field("invokes")?, format) {
            (Value::Array(items), FORMAT_1) => SavedInvokes::Restarted(
                items
                    .iter()
                    .map(|v| text_of(v, "invokes"))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            (Value::Array(items), _) => SavedInvokes::Resumed(
                items
                    .iter()
                    .enumerate()
                    .map(|(i, v)| SavedChild::from_value(v, i, format))
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            _ => return Err(StateRefusal::new("'invokes' is not an array")),
        };
        // A tree's other member of its own: its count of starts.
        let invoke_starts = if format == FORMAT_1 {
            Vec::new()
        } else {
            match field("invokestarts")? {
                Value::Object(members) => members
                    .iter()
                    .map(|(id, count)| match count {
                        Value::Text(written) => read_count(written, &format!("invokestarts.{id}"))
                            .map(|count| (id.clone(), count)),
                        _ => Err(StateRefusal::new(format!(
                            "'invokestarts.{id}' is not a text"
                        ))),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return Err(StateRefusal::new("'invokestarts' is not an object")),
            }
        };
        let host_invokes = match field("hostinvokes")? {
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| SavedHostInvoke::from_value(v, &format!("hostinvokes[{i}]"), format))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(StateRefusal::new("'hostinvokes' is not an array")),
        };
        // Format 4's count of host-run starts (docs/adr/0107, D4). A state of an
        // earlier format counted none: each invocation it lists is its
        // `<invoke>`'s first start, as `SavedHostInvoke::from_value` read it.
        let host_invoke_starts = if format >= FORMAT_4 {
            match field("hostinvokestarts")? {
                Value::Object(members) => members
                    .iter()
                    .map(|(id, count)| match count {
                        Value::Text(written) => {
                            read_count(written, &format!("hostinvokestarts.{id}"))
                                .map(|count| (id.clone(), count))
                        }
                        _ => Err(StateRefusal::new(format!(
                            "'hostinvokestarts.{id}' is not a text"
                        ))),
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return Err(StateRefusal::new("'hostinvokestarts' is not an object")),
            }
        } else {
            let mut counted: Vec<(String, u64)> = host_invokes
                .iter()
                .map(|host| (host.invoke_id.clone(), host.start))
                .collect();
            counted.sort();
            counted.dedup();
            counted
        };
        let host_invoke_token = match field("hostinvoketoken")? {
            Value::Text(written) => read_token(written, "hostinvoketoken")?,
            _ => return Err(StateRefusal::new("'hostinvoketoken' is not a text")),
        };
        let auto_send_seq = match field("sendseq")? {
            Value::Text(written) => read_token(written, "sendseq")?,
            _ => return Err(StateRefusal::new("'sendseq' is not a text")),
        };
        let external = match field("external")? {
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| SavedEvent::from_value(v, &format!("external[{i}]"), format))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(StateRefusal::new("'external' is not an array")),
        };
        // Optional: a machine that imports no link leaves it out, and one that
        // imports links names each.
        let links = match value.member("links") {
            None => Vec::new(),
            Some(Value::Object(members)) if members.is_empty() => {
                return Err(StateRefusal::new(
                    "'links' names no link; a machine that imports none leaves it out",
                ))
            }
            Some(Value::Object(members)) => members
                .iter()
                .map(|(alias, entries)| {
                    read_link_entries(entries, alias).map(|entries| (alias.clone(), entries))
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(StateRefusal::new("'links' is not an object")),
        };
        // Optional, unlike every member above but `links`: a state whose record
        // schemas are all in their first revision leaves it out, as every state
        // saved before schemas had revisions does.
        let revisions = match value.member("revisions") {
            None => Vec::new(),
            Some(Value::Object(members)) if members.is_empty() => {
                return Err(StateRefusal::new(
                    "'revisions' names no schema; a state whose record schemas are all in \
                     their first revision leaves it out",
                ))
            }
            Some(Value::Object(members)) => members
                .iter()
                .map(|(event, v)| {
                    SavedRevision::from_value(v, &format!("revisions.{event}"))
                        .map(|saved| (event.clone(), saved))
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err(StateRefusal::new("'revisions' is not an object")),
        };
        // Optional too: only a machine of a product line records the features
        // it was built with, as a set, so each is named once and in order.
        let features = match value.member("features") {
            None => None,
            Some(Value::Array(items)) => {
                let features = items
                    .iter()
                    .map(|v| text_of(v, "features"))
                    .collect::<Result<Vec<_>, _>>()?;
                if features.windows(2).any(|pair| pair[0] >= pair[1]) {
                    return Err(StateRefusal::new(
                        "'features' is not in order or names a feature twice; it is a set, \
                         sorted",
                    ));
                }
                Some(features)
            }
            Some(_) => return Err(StateRefusal::new("'features' is not an array")),
        };
        Ok(Self {
            shape: text_of(field("shape")?, "shape")?,
            revisions,
            features,
            configuration,
            current: text_of(field("current")?, "current")?,
            variables,
            history,
            pending,
            invokes,
            session_id,
            invoke_starts,
            host_invokes,
            host_invoke_starts,
            host_invoke_token,
            auto_send_seq,
            external,
            links,
            // The root's, which the text holds once: read by `from_json` and
            // held by every session of the tree.
            incarnation: None,
        })
    }
}

/// The incarnation the root of a saved text of `format` holds (docs/adr/0150,
/// D6): its `incarnation`, 32 lowercase hexadecimal digits, in a text of
/// [`FORMAT_5`]; none in one that leaves it out, which a root restored from an
/// earlier format does, and none in a text of an earlier format, whose identity
/// held none. An earlier format that names one is refused: no writer of it
/// wrote one, so the text is not what its `format` says.
fn read_incarnation(
    root: &Value,
    format: u32,
) -> Result<Option<crate::helpers::session_id::Incarnation>, StateRefusal> {
    match root.member("incarnation") {
        None => Ok(None),
        Some(_) if format < FORMAT_5 => Err(StateRefusal::new(format!(
            "the saved state is format {format} and holds an 'incarnation', which a text of \
             format {FORMAT_5} or later holds"
        ))),
        Some(Value::Text(text)) => crate::helpers::session_id::incarnation_of_text(text)
            .map(Some)
            .ok_or_else(|| {
                StateRefusal::new(format!(
                    "'incarnation' ({text}) is not 16 bytes written as 32 lowercase hexadecimal \
                     digits"
                ))
            }),
        Some(_) => Err(StateRefusal::new("'incarnation' is not a text")),
    }
}

/// An entry of a link's table as a saved state writes it: its generation as
/// the text of its digits, as every 64-bit count of the state is, and whether
/// an instance held it.
fn link_entry_value(entry: &crate::link_table::LinkEntry) -> Value {
    Value::Object(vec![
        (
            "generation".to_string(),
            Value::Text(entry.generation.to_string()),
        ),
        ("open".to_string(), Value::Bool(entry.open)),
    ])
}

/// The entries of the table of the link `alias` names, as
/// [`link_entry_value`] wrote them.
fn read_link_entries(
    value: &Value,
    alias: &str,
) -> Result<Vec<crate::link_table::LinkEntry>, StateRefusal> {
    let Value::Array(items) = value else {
        return Err(StateRefusal::new(format!(
            "'links.{alias}' is not an array"
        )));
    };
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let at = format!("links.{alias}[{i}]");
            let generation = match item.member("generation") {
                Some(Value::Text(written)) => {
                    read_generation(written, &format!("{at}.generation"))?
                }
                _ => {
                    return Err(StateRefusal::new(format!(
                        "'{at}' has no 'generation' text"
                    )))
                }
            };
            let open = match item.member("open") {
                Some(Value::Bool(open)) => *open,
                _ => return Err(StateRefusal::new(format!("'{at}' has no 'open' boolean"))),
            };
            Ok(crate::link_table::LinkEntry { generation, open })
        })
        .collect()
}

impl SavedChild {
    fn to_value(&self) -> Value {
        let text = |s: &str| Value::Text(s.to_string());
        Value::Object(vec![
            ("id".to_string(), text(&self.id)),
            ("start".to_string(), Value::Text(self.start.to_string())),
            ("invokeid".to_string(), text(&self.invoke_id)),
            ("document".to_string(), text(&self.document)),
            (
                "session".to_string(),
                Value::Object(self.session.members(false)),
            ),
        ])
    }

    /// The `index`th running child of a session of a tree whose root is of
    /// `format`, the format the child's own session is written in: a child
    /// states none of its own. A refusal inside the child's own session names
    /// it by its path ([`StateRefusal::within`]).
    fn from_value(value: &Value, index: usize, format: u32) -> Result<Self, StateRefusal> {
        let what = format!("invokes[{index}]");
        let text = |key: &str| match value.member(key) {
            Some(Value::Text(s)) if !s.is_empty() => Ok(s.clone()),
            Some(Value::Text(_)) => Err(StateRefusal::new(format!("'{what}.{key}' is empty"))),
            Some(_) => Err(StateRefusal::new(format!("'{what}.{key}' is not a text"))),
            None => Err(StateRefusal::new(format!("'{what}' has no '{key}'"))),
        };
        let start = read_count(&text("start")?, &format!("{what}.start"))?;
        let session = match value.member("session") {
            Some(session @ Value::Object(_)) => {
                if session.member("format").is_some() {
                    return Err(StateRefusal::new(format!(
                        "'{what}.session' states a format, which only the root of a tree does"
                    )));
                }
                // docs/adr/0150, D6: a child holds its root's incarnation, which
                // the text holds once, at the root.
                if session.member("incarnation").is_some() {
                    return Err(StateRefusal::new(format!(
                        "'{what}.session' holds an incarnation, which only the root of a tree does"
                    )));
                }
                SavedState::from_session(session, format)
                    .map_err(|refusal| refusal.within(&format!("{what}.session")))?
            }
            Some(_) => {
                return Err(StateRefusal::new(format!(
                    "'{what}.session' is not an object"
                )))
            }
            None => return Err(StateRefusal::new(format!("'{what}' has no 'session'"))),
        };
        Ok(Self {
            id: text("id")?,
            start,
            invoke_id: text("invokeid")?,
            document: text("document")?,
            session,
        })
    }
}

/// A value a saved state holds: written as its `sce:type` says, and read back
/// only if it is one — a value of another kind, or one its width cannot hold,
/// is refused rather than converted.
pub trait SavedValue: Sized {
    /// The value as saved-state JSON.
    fn to_saved(&self) -> Value;
    /// The value read back from saved-state JSON; `what` names it in a
    /// refusal.
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal>;

    /// [`from_saved`](Self::from_saved) read into `self`, a value of this type
    /// that stands where it lives: what a restore writes each saved variable
    /// with (docs/adr/0175, D4). It reads what `from_saved` reads and refuses
    /// what it refuses. A value read whole is written over `self`; a list, a
    /// map and a set are emptied and given each element as it is read, and a
    /// record each field, so no value of a collection is built beside the one
    /// that stands. A refusal leaves `self` a value of its type, which the
    /// restore that asked drops.
    fn read_into(&mut self, value: &Value, what: &str) -> Result<(), StateRefusal> {
        *self = Self::from_saved(value, what)?;
        Ok(())
    }

    /// Refuse `value` unless [`from_saved`](Self::from_saved) reads it, keeping
    /// nothing of what it reads: what a judge of a saved state asks of each
    /// variable before anything is built (docs/adr/0045, section 3, step 1). A
    /// list judges its count and then each element in turn, so no value of it is
    /// built (docs/adr/0175, D4).
    fn judge_saved(value: &Value, what: &str) -> Result<(), StateRefusal> {
        Self::from_saved(value, what).map(drop)
    }
}

/// Refuse what `read` reads, keeping nothing of it, in a call of its own: what a
/// judge of a saved state asks of a variable read by a function of its own (a
/// map, a byte string held to its bound), so that the value it builds is held
/// in this call's frame alone and not beside every other variable in the
/// judge's (docs/adr/0175, D2).
#[cfg_attr(debug_assertions, inline(never))]
pub fn judged<T>(read: impl FnOnce() -> Result<T, StateRefusal>) -> Result<(), StateRefusal> {
    read().map(drop)
}

/// The refusal of `value`, saved for `what`, which is not `kind` (`a number`,
/// `a text`, …). A `null` is named apart: it is an absent value
/// (docs/adr/0055), which only a place the restoring build declares optional
/// reads, so a state saved after a widening is refused at its first `null` by a
/// build from before it.
fn not_a(value: &Value, what: &str, kind: &str) -> StateRefusal {
    match value {
        Value::Null => StateRefusal::new(format!(
            "'{what}' is absent (null), and its type is not optional"
        )),
        _ => StateRefusal::new(format!("'{what}' is not {kind}")),
    }
}

fn number<'v>(value: &'v Value, what: &str) -> Result<&'v str, StateRefusal> {
    match value {
        Value::Number(n) => Ok(n),
        _ => Err(not_a(value, what, "a number")),
    }
}

macro_rules! saved_narrow_int {
    ($($t:ty),*) => {$(
        impl SavedValue for $t {
            fn to_saved(&self) -> Value {
                Value::Number(self.to_string())
            }
            fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
                let n = number(value, what)?;
                n.parse().map_err(|_| {
                    StateRefusal::new(format!(
                        "'{what}' ({n}) is not a whole number its type can hold"
                    ))
                })
            }
        }
    )*};
}
saved_narrow_int!(u8, u16, u32, i8, i16, i32);

// A 64-bit integer is written as a text: a reader that holds JSON numbers as
// doubles would lose its low bits, and a saved state outlives the backend
// that wrote it.
macro_rules! saved_wide_int {
    ($($t:ty),*) => {$(
        impl SavedValue for $t {
            fn to_saved(&self) -> Value {
                Value::Text(self.to_string())
            }
            fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
                match value {
                    Value::Text(n) => n.parse().map_err(|_| {
                        StateRefusal::new(format!(
                            "'{what}' ({n}) is not a whole number its type can hold"
                        ))
                    }),
                    _ => Err(not_a(value, what, "a 64-bit whole number written as a text")),
                }
            }
        }
    )*};
}
saved_wide_int!(u64, i64);

// JSON has no spelling for a value that is not finite, so it is written as
// the text every backend reads it back from.
//
// A 32-bit real is written as the 64-bit real it widens to, which is exact: the
// number a reader that holds JSON numbers as doubles finds is the number the
// machine holds, `0.30000001192092896` and not the shorter `0.3` a single would
// print for it, which is another number to that reader. Every engine writes it
// so, because the widening is the one spelling they can all make.
macro_rules! saved_real {
    ($($t:ty => $wide:ty),*) => {$(
        impl SavedValue for $t {
            fn to_saved(&self) -> Value {
                if self.is_nan() {
                    Value::Text("NaN".to_string())
                } else if self.is_infinite() {
                    Value::Text(if *self > 0.0 { "Infinity" } else { "-Infinity" }.to_string())
                } else {
                    Value::Number(format!("{:?}", <$wide>::from(*self)))
                }
            }
            fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
                match value {
                    Value::Text(t) if t == "NaN" => Ok(<$t>::NAN),
                    Value::Text(t) if t == "Infinity" => Ok(<$t>::INFINITY),
                    Value::Text(t) if t == "-Infinity" => Ok(<$t>::NEG_INFINITY),
                    _ => {
                        let n = number(value, what)?;
                        n.parse().map_err(|_| {
                            StateRefusal::new(format!("'{what}' ({n}) is not a number"))
                        })
                    }
                }
            }
        }
    )*};
}
saved_real!(f32 => f64, f64 => f64);

// A decimal is written as its canonical text (docs/adr/0162, D9), which is the
// one text its value has: a reader that holds JSON numbers as doubles would read
// a tenth as another number. Any other text is refused, a value of another scale
// among them, and so is a JSON number.
macro_rules! saved_decimal {
    ($($name:ident),*) => {$(
        impl<const P: u8, const S: u8> SavedValue for sce_portable_bytes::decimal::$name<P, S> {
            fn to_saved(&self) -> Value {
                Value::Text(self.to_string())
            }
            fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
                match value {
                    Value::Text(text) => text.parse().map_err(|_| {
                        StateRefusal::new(format!(
                            "'{what}' ({text}) is not the canonical text of a decimal of \
                             {P} digits, {S} of them after the point"
                        ))
                    }),
                    _ => Err(not_a(value, what, "a decimal written as its canonical text")),
                }
            }
        }
    )*};
}
saved_decimal!(Decimal32, Decimal64, Decimal128);

impl SavedValue for bool {
    fn to_saved(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        match value {
            Value::Bool(b) => Ok(*b),
            _ => Err(not_a(value, what, "a truth value")),
        }
    }
}

impl SavedValue for String {
    fn to_saved(&self) -> Value {
        Value::Text(self.clone())
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        match value {
            Value::Text(s) => Ok(s.clone()),
            _ => Err(not_a(value, what, "a text")),
        }
    }
}

impl<T: SavedValue> SavedValue for Vec<T> {
    fn to_saved(&self) -> Value {
        Value::Array(self.iter().map(SavedValue::to_saved).collect())
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        match value {
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, item)| T::from_saved(item, &format!("{what}[{i}]")))
                .collect(),
            _ => Err(not_a(value, what, "an array")),
        }
    }
}

/// A value that may be absent (docs/adr/0055, section 4): written as `null`
/// where it is absent and as its present value writes itself otherwise, and
/// read back absent from `null` and otherwise as a present value is, held to its
/// type. The one place a saved `null` is read: a value of every other type
/// refuses it, naming what holds it.
impl<T: SavedValue> SavedValue for Option<T> {
    fn to_saved(&self) -> Value {
        self.as_ref().map_or(Value::Null, SavedValue::to_saved)
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        optional(value, |present| T::from_saved(present, what))
    }
    /// A present value is read into the one that stands, where there is one; an
    /// absent one before it is read whole.
    fn read_into(&mut self, value: &Value, what: &str) -> Result<(), StateRefusal> {
        match (value, self.as_mut()) {
            (Value::Null, _) => {
                *self = None;
                Ok(())
            }
            (present, Some(held)) => held.read_into(present, what),
            (present, None) => {
                *self = Some(T::from_saved(present, what)?);
                Ok(())
            }
        }
    }
    fn judge_saved(value: &Value, what: &str) -> Result<(), StateRefusal> {
        match value {
            Value::Null => Ok(()),
            present => T::judge_saved(present, what),
        }
    }
}

/// A saved value that may be absent, read back: absent from `null`, and
/// otherwise the value `present` reads — what a value held to a bound, which
/// [`SavedValue`] cannot carry, is read with when it is optional
/// (`optional(value, |v| bounded_bytes::<16, S>(v, what))`).
pub fn optional<T>(
    value: &Value,
    present: impl FnOnce(&Value) -> Result<T, StateRefusal>,
) -> Result<Option<T>, StateRefusal> {
    match value {
        Value::Null => Ok(None),
        value => present(value).map(Some),
    }
}

/// A value that may be absent, written: `null` where it is absent, and the value
/// `present` writes otherwise — what a value written by a function of its own
/// (a byte string, [`bytes_to_saved`]) is written with when it is optional.
pub fn optional_to_saved<T: ?Sized>(value: Option<&T>, present: impl FnOnce(&T) -> Value) -> Value {
    value.map_or(Value::Null, present)
}

/// The field `name` of a saved record `value`, read as `T` — what a
/// generated record's [`SavedValue`] reads each field with.
pub fn record_field<T: SavedValue>(
    value: &Value,
    record: &str,
    name: &str,
) -> Result<T, StateRefusal> {
    T::from_saved(
        record_member(value, record, name)?,
        &format!("{record}.{name}"),
    )
}

/// Refuse the field `name` of the saved record `value` unless `T` reads it,
/// building nothing of it ([`SavedValue::judge_saved`]): what a generated
/// record's judge asks of each field, so a judge holds no record, and no list
/// a record holds at its bound, on any stack (docs/adr/0175, D2). The closure
/// names the field's type by the place a record holds it in
/// (`|record: &R| &record.field`), and is never called.
pub fn record_field_judged<R, T: SavedValue>(
    _member: impl FnOnce(&R) -> &T,
    value: &Value,
    record: &str,
    name: &str,
) -> Result<(), StateRefusal> {
    T::judge_saved(
        record_member(value, record, name)?,
        &format!("{record}.{name}"),
    )
}

/// [`judged`] of the field of a saved record that `read` reads by a function of
/// its own (a byte string held to its bound, a list held to a lower count its
/// type does not hold), whose type the read alone does not name: the closure
/// names it by the place a record holds the field in
/// (`|record: &R| &record.field`), and is never called. What a generated
/// record's judge asks of such a field.
pub fn record_field_read_judged<R, T>(
    _member: impl FnOnce(&R) -> &T,
    read: impl FnOnce() -> Result<T, StateRefusal>,
) -> Result<(), StateRefusal> {
    judged(read)
}

/// The byte-string field `name` of a saved record `value`, read back only if it is
/// Latin-1 text of no more than the `N` bytes its type bounds it by
/// ([`bounded_bytes`]) — a record never holds more, and a restored one must not be
/// the first to.
pub fn record_bounded_bytes<const N: usize, S: crate::ListStorage>(
    value: &Value,
    record: &str,
    name: &str,
) -> Result<crate::SceBytes<N, S>, StateRefusal> {
    bounded_bytes(
        record_member(value, record, name)?,
        &format!("{record}.{name}"),
    )
}

/// The field `name` of the saved record `value`, which a record that lacks it is
/// refused for naming — what a generated record reads a field held to a bound
/// with when the field is optional ([`optional`]). A `null` where a record is
/// held is no record that lacks a field but a value absent where the restoring
/// build's type is not optional, and is refused as every `null` is
/// (as a value that is not a record): a state saved after a record was widened to `optional<record:X>`
/// is refused by a build from before it, naming the variable.
pub fn record_member<'v>(
    value: &'v Value,
    record: &str,
    name: &str,
) -> Result<&'v Value, StateRefusal> {
    value.member(name).ok_or_else(|| match value {
        Value::Null => not_a(value, record, "a record"),
        _ => StateRefusal::new(format!("'{record}' has no field '{name}'")),
    })
}

/// A value of a union, written (docs/adr/0092, section 6.1 item 7): one
/// object, the tag under the key `tag` as the declared name `variant`, before
/// the members of `case`, the record of the case as it writes itself, or
/// nothing for an empty case (`None`). What a generated union's
/// [`SavedValue`] writes each case with.
pub fn union_to_saved(tag: &str, variant: &str, case: Option<Value>) -> Value {
    let mut members = vec![(tag.to_string(), Value::Text(variant.to_string()))];
    if let Some(Value::Object(fields)) = case {
        members.extend(fields);
    }
    Value::Object(members)
}

/// The declared name of the case a saved union `value` is in: the text under
/// its tag's key `tag`, read before any field of the case, since the tag says
/// which fields follow (docs/adr/0092, section 4). A value that is no object,
/// that has no tag, or whose tag is not a text is refused naming `what`; a
/// name the union has no case for is the generated reader's to refuse.
pub fn union_tag<'v>(value: &'v Value, what: &str, tag: &str) -> Result<&'v str, StateRefusal> {
    match record_member(value, what, tag)? {
        Value::Text(variant) => Ok(variant),
        other => Err(not_a(other, &format!("{what}.{tag}"), "a text")),
    }
}

/// A saved list `value`, read back only if it holds no more than the `N`
/// elements its type bounds it by (docs/adr/0086, section 7.4) — a machine
/// never holds more, and a restored one must not be the first to. The count is
/// judged before any element is read.
pub fn bounded<T: SavedValue, const N: usize, S: crate::ListStorage>(
    value: &Value,
    what: &str,
) -> Result<crate::BoundedList<T, N, S>, StateRefusal> {
    bounded_within(value, what, 0, T::from_saved)
}

/// A saved list `value` of a type that states a lower count (docs/adr/0086,
/// section 15), read back only if it holds at least `least` and no more than
/// the `N` elements its type bounds it by, each element read by `element` at
/// the name of its index — a machine never holds fewer or more, and a restored
/// one must not be the first to. Both counts are judged before any element is
/// read, the lower one in the words a delivery's reader and a send's check use
/// ([`crate::event_payload::check_count`]), since `BoundedList<T, N, S>` holds the
/// bound alone (section 15.6). `least` is 0 for a list that states none
/// ([`bounded`]).
pub fn bounded_within<T, const N: usize, S: crate::ListStorage>(
    value: &Value,
    what: &str,
    least: usize,
    element: impl FnMut(&Value, &str) -> Result<T, StateRefusal>,
) -> Result<crate::BoundedList<T, N, S>, StateRefusal> {
    let mut list = crate::BoundedList::new();
    bounded_within_into(&mut list, value, what, least, element)?;
    Ok(list)
}

/// [`bounded_within`] read into `list`, which stands where it lives: emptied, and
/// given each element as it is read, so no other list is built (docs/adr/0175,
/// D4). It refuses what `bounded_within` refuses, and a refusal leaves `list`
/// holding the elements read before it.
pub fn bounded_within_into<T, const N: usize, S: crate::ListStorage>(
    list: &mut crate::BoundedList<T, N, S>,
    value: &Value,
    what: &str,
    least: usize,
    mut element: impl FnMut(&Value, &str) -> Result<T, StateRefusal>,
) -> Result<(), StateRefusal> {
    list.clear();
    each_within(value, what, least, N, |item, at| {
        list.push(element(item, at)?)
            .map_err(|_| StateRefusal::new(format!("'{what}' is past the {N} it is bounded by")))
    })
}

/// Each element of the saved list `value`, handed to `each` at the name of its
/// index, once its count is judged: refused unless `value` is an array of at
/// least `least` and no more than `bound` elements. The one walk of a saved
/// list, which [`bounded_within_into`] reads and a list's judge judges.
fn each_within(
    value: &Value,
    what: &str,
    least: usize,
    bound: usize,
    mut each: impl FnMut(&Value, &str) -> Result<(), StateRefusal>,
) -> Result<(), StateRefusal> {
    let Value::Array(items) = value else {
        return Err(not_a(value, what, "an array"));
    };
    if items.len() > bound {
        return Err(StateRefusal::new(format!(
            "'{what}' holds {} elements, past the {bound} it is bounded by",
            items.len()
        )));
    }
    if let Err(short) = crate::event_payload::check_count(what, items.len(), least) {
        return Err(StateRefusal::new(short));
    }
    for (i, item) in items.iter().enumerate() {
        each(item, &format!("{what}[{i}]"))?;
    }
    Ok(())
}

/// A list a machine holds (docs/adr/0086, section 7.4), written as the array
/// of its elements and read back held to its bound ([`bounded`]).
impl<T: SavedValue, const N: usize, S: crate::ListStorage> SavedValue
    for crate::BoundedList<T, N, S>
{
    fn to_saved(&self) -> Value {
        Value::Array(self.iter().map(SavedValue::to_saved).collect())
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        bounded(value, what)
    }
    fn read_into(&mut self, value: &Value, what: &str) -> Result<(), StateRefusal> {
        bounded_within_into(self, value, what, 0, T::from_saved)
    }
    fn judge_saved(value: &Value, what: &str) -> Result<(), StateRefusal> {
        each_within(value, what, 0, N, T::judge_saved)
    }
}

/// The entries of a saved map or set `value`, each read by `entry` at the name
/// of its index, read back only if there are no more than the `N` its type
/// bounds it by and no key is held twice (docs/adr/0108, D8) — a machine never
/// holds more, nor one key twice, and a restored one must not be the first to.
/// The count is judged before any entry is read, and each entry is put in the
/// order it was saved, which is the map's order; a map whose type names its
/// order places each as it is put, so it is restored in its order whatever
/// order the saved form lists (docs/adr/0207, D4). A restored map hashes its
/// keys under a seed of its own ([`crate::map_seed`]), which nothing it holds
/// depends on.
fn keyed_entries<T>(
    value: &Value,
    what: &str,
    bound: usize,
    mut entry: impl FnMut(&Value, &str) -> Result<T, StateRefusal>,
    mut put: impl FnMut(T) -> crate::PutOutcome,
) -> Result<(), StateRefusal> {
    let Value::Array(items) = value else {
        return Err(not_a(value, what, "an array"));
    };
    if items.len() > bound {
        return Err(StateRefusal::new(format!(
            "'{what}' holds {} entries, past the {bound} it is bounded by",
            items.len()
        )));
    }
    for (i, item) in items.iter().enumerate() {
        let at = format!("{what}[{i}]");
        match put(entry(item, &at)?) {
            crate::PutOutcome::Inserted => {}
            crate::PutOutcome::Replaced => {
                return Err(StateRefusal::new(format!(
                    "'{at}' holds a key an entry before it holds"
                )))
            }
            crate::PutOutcome::Full => {
                return Err(StateRefusal::new(format!(
                    "'{what}' is past the {bound} it is bounded by"
                )))
            }
        }
    }
    Ok(())
}

/// A map a machine holds (docs/adr/0108, D8), written as the array of its
/// entries in its order, each the array of its key and its value, each written
/// by `key` and `value` in the form its type has in a saved state: a byte
/// string as its Latin-1 text ([`bytes_to_saved`]), every other value by its
/// own [`SavedValue`]. What a generated machine writes a map variable with,
/// and a host a map of any storage.
pub fn map_to_saved<K, V, const N: usize, S: crate::MapStorage, O>(
    map: &crate::BoundedMap<K, V, N, S, O>,
    key: impl Fn(&K) -> Value,
    value: impl Fn(&V) -> Value,
) -> Value {
    Value::Array(
        map.iter()
            .map(|(k, v)| Value::Array(vec![key(k), value(v)]))
            .collect(),
    )
}

/// A saved map `saved`, named `what` in a refusal, its keys read by `key` and
/// its values by `value` as [`map_to_saved`] wrote them (a byte string by
/// [`bounded_bytes`]), held to its bound with no key twice
/// (`keyed_entries`). What a generated machine reads a map variable back with,
/// in the storage of the place it is read into. A value that is itself a map
/// (docs/adr/0108, D12) is read by a `value` that reads it as a map is read
/// here, so each inner map is held to its own bound with no key twice, its
/// refusal naming its place (`what[i][1]`), and hashes under a seed of its own.
/// The map is built in storage that holds its own slots: a map whose host lends
/// its slots (`Lent`, `LentIndexed`, docs/adr/0154) is lent them where it is
/// built, so its host restores it by clearing it and putting the entries this
/// reads into a map of the same type.
pub fn map_from_saved<
    K: crate::MapKey,
    V,
    const N: usize,
    S: crate::MapStorage<Owned = S>,
    O: crate::MapOrder<K>,
>(
    saved: &Value,
    what: &str,
    key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    value: impl FnMut(&Value, &str) -> Result<V, StateRefusal>,
) -> Result<crate::BoundedMap<K, V, N, S, O>, StateRefusal> {
    let mut map = crate::BoundedMap::with_seed(crate::map_seed());
    map_read_into(&mut map, saved, what, key, value)?;
    Ok(map)
}

/// [`map_from_saved`] read into `map`, which stands where it lives, in any
/// storage: emptied, and given each entry as it is read, so no other map is built
/// (docs/adr/0175, D4). The map keeps the seed it was built with, which nothing
/// it holds depends on. It refuses what `map_from_saved` refuses, and a refusal
/// leaves `map` holding the entries read before it.
pub fn map_read_into<
    K: crate::MapKey,
    V,
    const N: usize,
    S: crate::MapStorage,
    O: crate::MapOrder<K>,
>(
    map: &mut crate::BoundedMap<K, V, N, S, O>,
    saved: &Value,
    what: &str,
    mut key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    mut value: impl FnMut(&Value, &str) -> Result<V, StateRefusal>,
) -> Result<(), StateRefusal> {
    map.clear();
    keyed_entries(
        saved,
        what,
        N,
        |item, at| {
            let (held_key, held_value) = entry_pair(item, at)?;
            Ok((
                key(held_key, &format!("{at}[0]"))?,
                value(held_value, &format!("{at}[1]"))?,
            ))
        },
        |(k, v)| map.put(k, v),
    )
}

/// The key and the value of the saved entry `item`, named `at` in a refusal:
/// an entry of a saved map is the array of its key and its value.
fn entry_pair<'v>(item: &'v Value, at: &str) -> Result<(&'v Value, &'v Value), StateRefusal> {
    let Value::Array(pair) = item else {
        return Err(not_a(item, at, "an entry [key, value]"));
    };
    let [held_key, held_value] = pair.as_slice() else {
        return Err(StateRefusal::new(format!(
            "'{at}' is not an entry [key, value]: it holds {} items",
            pair.len()
        )));
    };
    Ok((held_key, held_value))
}

/// A map whose values lie in stripes (docs/adr/0206, D4), written as a map of
/// byte strings or of texts is: the array of its entries in its order, each
/// the array of its key, by `key`, and its value, by `value` ([`bytes_to_saved`],
/// [`text_bytes_to_saved`]). The saved form is the one of the map's type at its
/// build bounds, whatever the machine was opened with (D6).
pub fn striped_map_to_saved<K, T, const N: usize, S: crate::MapStorage, O>(
    map: &crate::StripedMap<'_, K, T, N, S, O>,
    key: impl Fn(&K) -> Value,
    value: impl Fn(&[T]) -> Value,
) -> Value {
    Value::Array(
        map.iter()
            .map(|(k, v)| Value::Array(vec![key(k), value(v)]))
            .collect(),
    )
}

/// [`map_read_into`] of a map whose values lie in stripes (docs/adr/0206, D4),
/// `bound` the most bytes a value of its type holds, its open value's build
/// maximum (D2): read into the map where it stands, emptied, each entry put in
/// the order it was saved. A count past the map's bound `N`, a value past
/// `bound`, a key held twice and an entry that is no pair are refused as any
/// map's are; a count past the limit the machine was opened with, and a value
/// past the width of its stripes, are refused as past the open
/// ([`StateRefusal::past_open`], D5 item 7). A refusal leaves the map holding
/// the entries read before it, and the restore that reads it drops the machine.
pub fn striped_map_read_into<
    K: crate::MapKey,
    const N: usize,
    S: crate::MapStorage,
    O: crate::MapOrder<K>,
>(
    map: &mut crate::StripedMap<'_, K, u8, N, S, O>,
    saved: &Value,
    what: &str,
    bound: usize,
    mut key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    mut value: impl FnMut(&Value, &str) -> Result<Vec<u8>, StateRefusal>,
) -> Result<(), StateRefusal> {
    map.clear();
    let Value::Array(items) = saved else {
        return Err(not_a(saved, what, "an array"));
    };
    if items.len() > N {
        return Err(StateRefusal::new(format!(
            "'{what}' holds {} entries, past the {N} it is bounded by",
            items.len()
        )));
    }
    let limit = map.limit();
    if items.len() > limit {
        return Err(StateRefusal::past_open(what, items.len(), limit, "entries"));
    }
    for (i, item) in items.iter().enumerate() {
        let at = format!("{what}[{i}]");
        let (held_key, held_value) = entry_pair(item, &at)?;
        let held_key = key(held_key, &format!("{at}[0]"))?;
        let value_at = format!("{at}[1]");
        let held_value = value(held_value, &value_at)?;
        if held_value.len() > bound {
            return Err(StateRefusal::new(format!(
                "'{value_at}' holds {} bytes, past the {bound} it is bounded by",
                held_value.len()
            )));
        }
        let width = map.width();
        if held_value.len() > width {
            return Err(StateRefusal::past_open(
                &value_at,
                held_value.len(),
                width,
                "bytes",
            ));
        }
        match map.put(held_key, &held_value) {
            Ok(crate::PutOutcome::Inserted) => {}
            Ok(crate::PutOutcome::Replaced) => {
                return Err(StateRefusal::new(format!(
                    "'{at}' holds a key an entry before it holds"
                )))
            }
            // The count and the width were held to the open above, so neither
            // stands; a map that answers so is past its open all the same.
            Ok(crate::PutOutcome::Full) | Err(_) => {
                return Err(StateRefusal::past_open(what, items.len(), limit, "entries"))
            }
        }
    }
    Ok(())
}

/// Refuse the saved map `saved` unless a map whose values lie in stripes, of
/// the bound `N` and values of at most `bound` bytes, could hold it, at the
/// build maxima of its open values (docs/adr/0206, D2), keeping nothing of it:
/// what a judge of a saved state asks of such a variable, which has no machine
/// opened to read it into. Its keys are told apart in a set of them held on the
/// heap, as [`map_judge`] tells them apart.
pub fn striped_map_judge<K: crate::MapKey, const N: usize>(
    saved: &Value,
    what: &str,
    bound: usize,
    mut key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    mut value: impl FnMut(&Value, &str) -> Result<Vec<u8>, StateRefusal>,
) -> Result<(), StateRefusal> {
    let mut seen = crate::BoundedSet::<K, N, sce_portable_bytes::Heap, crate::PutOrder>::with_seed(
        crate::map_seed(),
    );
    keyed_entries(
        saved,
        what,
        N,
        |item, at| {
            let (held_key, held_value) = entry_pair(item, at)?;
            let held_key = key(held_key, &format!("{at}[0]"))?;
            let value_at = format!("{at}[1]");
            let held_value = value(held_value, &value_at)?;
            if held_value.len() > bound {
                return Err(StateRefusal::new(format!(
                    "'{value_at}' holds {} bytes, past the {bound} it is bounded by",
                    held_value.len()
                )));
            }
            Ok(held_key)
        },
        |held_key| seen.put(held_key),
    )
}

/// Refuse the saved map `saved` unless [`map_read_into`] reads it into a map
/// of the type `held` names, keeping nothing of it: what a judge of a saved
/// state asks of a map variable (docs/adr/0045, section 3, step 1). The entries
/// are read into a map of the same keys, values and bound held on the heap
/// ([`sce_portable_bytes::Heap`]), which grows as it is read and holds only
/// what the saved state holds, and tells its keys apart as the map read into
/// would: a judge holds no map at its bound on any stack, which one in
/// `Inline` storage built by value would be (docs/adr/0175, D2). The marker
/// names the map's type, which the judge holds no value of. The map judged
/// into is of the order of the puts whatever order the type names: which
/// entries a map holds never depends on its order (docs/adr/0207, D5), so the
/// judge calls no comparison.
pub fn map_judge<K: crate::MapKey, V, const N: usize, S: crate::MapStorage, O>(
    _held: core::marker::PhantomData<crate::BoundedMap<K, V, N, S, O>>,
    saved: &Value,
    what: &str,
    key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    value: impl FnMut(&Value, &str) -> Result<V, StateRefusal>,
) -> Result<(), StateRefusal> {
    map_from_saved::<K, V, N, sce_portable_bytes::Heap, crate::PutOrder>(saved, what, key, value)
        .map(drop)
}

/// [`map_judge`] of a saved set, read into a set of the same keys and bound
/// held on the heap.
pub fn set_judge<K: crate::MapKey, const N: usize, S: crate::MapStorage, O>(
    _held: core::marker::PhantomData<crate::BoundedSet<K, N, S, O>>,
    saved: &Value,
    what: &str,
    key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
) -> Result<(), StateRefusal> {
    set_from_saved::<K, N, sce_portable_bytes::Heap, crate::PutOrder>(saved, what, key).map(drop)
}

/// A set a machine holds, written as the array of its keys in its order, each
/// by `key` as [`map_to_saved`] writes a map's.
pub fn set_to_saved<K, const N: usize, S: crate::MapStorage, O>(
    set: &crate::BoundedSet<K, N, S, O>,
    key: impl Fn(&K) -> Value,
) -> Value {
    Value::Array(set.iter().map(key).collect())
}

/// A saved set `saved`, its keys read by `key`, held to its bound with no key
/// twice, as [`map_from_saved`] reads a map, in storage that holds its own slots.
pub fn set_from_saved<
    K: crate::MapKey,
    const N: usize,
    S: crate::MapStorage<Owned = S>,
    O: crate::MapOrder<K>,
>(
    saved: &Value,
    what: &str,
    key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
) -> Result<crate::BoundedSet<K, N, S, O>, StateRefusal> {
    let mut set = crate::BoundedSet::with_seed(crate::map_seed());
    set_read_into(&mut set, saved, what, key)?;
    Ok(set)
}

/// [`set_from_saved`] read into `set`, which stands where it lives, as
/// [`map_read_into`] reads a map.
pub fn set_read_into<
    K: crate::MapKey,
    const N: usize,
    S: crate::MapStorage,
    O: crate::MapOrder<K>,
>(
    set: &mut crate::BoundedSet<K, N, S, O>,
    saved: &Value,
    what: &str,
    key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
) -> Result<(), StateRefusal> {
    set.clear();
    keyed_entries(saved, what, N, key, |k| set.put(k))
}

/// A map whose keys and values each write themselves ([`map_to_saved`] by
/// their own [`SavedValue`]), in storage that holds its own slots, which a
/// read of a saved map builds ([`map_from_saved`]); a map whose host lends its
/// slots is written by [`map_to_saved`] itself.
impl<
        K: SavedValue + crate::MapKey,
        V: SavedValue,
        const N: usize,
        S: crate::MapStorage<Owned = S>,
        O: crate::MapOrder<K>,
    > SavedValue for crate::BoundedMap<K, V, N, S, O>
{
    fn to_saved(&self) -> Value {
        map_to_saved(self, K::to_saved, V::to_saved)
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        map_from_saved(value, what, K::from_saved, V::from_saved)
    }
    fn read_into(&mut self, value: &Value, what: &str) -> Result<(), StateRefusal> {
        map_read_into(self, value, what, K::from_saved, V::from_saved)
    }
    fn judge_saved(value: &Value, what: &str) -> Result<(), StateRefusal> {
        map_judge(
            core::marker::PhantomData::<Self>,
            value,
            what,
            K::from_saved,
            V::from_saved,
        )
    }
}

/// A set whose keys each write themselves ([`set_to_saved`]), in storage that
/// holds its own slots, as a map is.
impl<
        K: SavedValue + crate::MapKey,
        const N: usize,
        S: crate::MapStorage<Owned = S>,
        O: crate::MapOrder<K>,
    > SavedValue for crate::BoundedSet<K, N, S, O>
{
    fn to_saved(&self) -> Value {
        set_to_saved(self, K::to_saved)
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        set_from_saved(value, what, K::from_saved)
    }
    fn read_into(&mut self, value: &Value, what: &str) -> Result<(), StateRefusal> {
        set_read_into(self, value, what, K::from_saved)
    }
    fn judge_saved(value: &Value, what: &str) -> Result<(), StateRefusal> {
        set_judge(
            core::marker::PhantomData::<Self>,
            value,
            what,
            K::from_saved,
        )
    }
}

/// A saved string `value`, read back only if it holds no more than the `N`
/// UTF-8 bytes its type bounds it by (docs/adr/0086, section 7.4) — a machine
/// never holds more, and a restored one must not be the first to.
pub fn bounded_string<const N: usize, S: crate::ListStorage>(
    value: &Value,
    what: &str,
) -> Result<sce_portable_bytes::SceString<N, S>, StateRefusal> {
    let Value::Text(text) = value else {
        return Err(not_a(value, what, "a text"));
    };
    sce_portable_bytes::SceString::<N, S>::from_text(text).map_err(|_| {
        StateRefusal::new(format!(
            "'{what}' holds {} UTF-8 bytes, past the {N} it is bounded by",
            text.len()
        ))
    })
}

/// A saved regular expression `value` (docs/adr/0149, D3), read back only if
/// it is a text of at most `N` UTF-8 bytes, as [`bounded_string`] reads one,
/// that is an I-Regexp whose automaton has at most `states` states — a machine
/// never holds another, and a restored one must not be the first to. The check
/// is the one a decode holds it to ([`crate::event_payload::regexp_why`]).
#[cfg(feature = "regexp")]
pub fn regexp<const N: usize, S: crate::ListStorage>(
    value: &Value,
    what: &str,
    states: usize,
) -> Result<sce_portable_bytes::SceString<N, S>, StateRefusal> {
    let held = bounded_string::<N, S>(value, what)?;
    match crate::event_payload::regexp_why::<N>(held.as_str(), states) {
        Some(why) => Err(StateRefusal::new(format!("'{what}' {}", why.sentence))),
        None => Ok(held),
    }
}

/// A text a machine holds (docs/adr/0086, section 7.4), written as the text
/// and read back held to its bound ([`bounded_string`]).
impl<const N: usize, S: crate::ListStorage> SavedValue for sce_portable_bytes::SceString<N, S> {
    fn to_saved(&self) -> Value {
        Value::Text(self.as_str().to_string())
    }
    fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
        bounded_string(value, what)
    }
}

/// A byte string as a saved state writes it: its byte-exact Latin-1 text, each
/// byte the character of that code point (docs/adr/0005, decision 2) — the
/// spelling a `bytes` value takes on the wire, so one value is one text on every
/// backend, and a JSON reader that has no byte string reads it as a string.
pub fn bytes_to_saved(bytes: &[u8]) -> Value {
    Value::Text(bytes.iter().map(|&byte| char::from(byte)).collect())
}

/// The bytes of a saved byte string `value`, its Latin-1 text read back
/// ([`bytes_to_saved`]): a character past U+00FF is no byte, and is refused
/// rather than truncated. No bound is held here: each reader holds the bytes to
/// the bound of the place it reads them into.
pub fn latin1_bytes(value: &Value, what: &str) -> Result<Vec<u8>, StateRefusal> {
    let text = String::from_saved(value, what)?;
    text.chars()
        .map(|c| {
            u8::try_from(u32::from(c)).map_err(|_| {
                StateRefusal::new(format!(
                    "'{what}' holds U+{:04X}, which is past U+00FF and so no byte",
                    u32::from(c)
                ))
            })
        })
        .collect()
}

/// The UTF-8 of a saved text `value`, as a map whose values lie in stripes
/// holds a text (docs/adr/0206, D4); each reader holds it to its place's bound.
pub fn text_bytes(value: &Value, what: &str) -> Result<Vec<u8>, StateRefusal> {
    String::from_saved(value, what).map(String::into_bytes)
}

/// A text a map whose values lie in stripes holds (docs/adr/0206, D4), written
/// as a text variable's is. Its stripe holds the UTF-8 of a text written whole,
/// so no character is lost.
pub fn text_bytes_to_saved(bytes: &[u8]) -> Value {
    Value::Text(String::from_utf8_lossy(bytes).into_owned())
}

/// A saved byte string `value`, read back only if it is Latin-1 text of no more
/// than the `N` bytes its type bounds it by ([`bytes_to_saved`], docs/adr/0086,
/// section 7.4) — a machine never holds more, and a restored one must not be
/// the first to. A character past U+00FF is no byte, and is refused rather than
/// truncated.
pub fn bounded_bytes<const N: usize, S: crate::ListStorage>(
    value: &Value,
    what: &str,
) -> Result<crate::SceBytes<N, S>, StateRefusal> {
    let bytes = latin1_bytes(value, what)?;
    crate::SceBytes::<N, S>::from_slice(&bytes).map_err(|_| {
        StateRefusal::new(format!(
            "'{what}' holds {} bytes, past the {N} it is bounded by",
            bytes.len()
        ))
    })
}

/// The wall clock now, in milliseconds since the Unix epoch: what a host that
/// has no clock of its own to give [`save`] and [`enter`] gives them.
///
/// Absent on `wasm32-unknown-unknown`, which provides no wall clock to read. A
/// host there says what time it is — `save_at` and `restore_with` take it as an
/// argument — and the generated `save` / `restore` that would have read it here
/// are absent with it, so a call that could only have stopped the module is a
/// compile error instead.
// Reads the OS wall clock, and is absent where there is none (clippy.toml).
#[allow(clippy::disallowed_methods)]
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn wall_clock_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// A moment as a saved state writes it, which a signed 64-bit reader holds.
fn clamp_to_i64(ms: u64) -> u64 {
    ms.min(i64::MAX as u64)
}

/// The wall-clock moment, in milliseconds since the Unix epoch, a saved state
/// writes for an entry due at `ready_at` on the engine's clock, which reads
/// `now` while the wall reads `wall_now_ms`.
///
/// The engine holds a deadline to its microsecond; a saved state holds a
/// moment of the wall clock, which two hosts agree on to no finer than a
/// millisecond, so the wait left is written in whole milliseconds rounded up:
/// a restored machine delivers the entry no earlier than its delay
/// (§scxml-6.2), at most a millisecond after the moment the saving machine
/// would have.
fn wall_due(ready_at: u64, now: u64, wall_now_ms: u64) -> u64 {
    let wait_ms = ready_at.saturating_sub(now).div_ceil(1_000);
    clamp_to_i64(wall_now_ms.saturating_add(wait_ms))
}

/// The moment of the engine's clock, in microseconds, at which an entry a
/// saved state holds as due at the wall-clock `due` comes due, when the engine
/// reads `now` while the wall reads `wall_now_ms`: the milliseconds left,
/// a thousand microseconds each, after now, and now for one already due.
fn engine_due(due: u64, now: u64, wall_now_ms: u64) -> u64 {
    now.saturating_add(due.saturating_sub(wall_now_ms).saturating_mul(1_000))
}

/// Save `engine`, a machine of the document whose saved state is bound to
/// `shape`, with the `variables` its generated code read from its fields. The
/// configuration is written in document order, and every waiting delayed
/// `<send>` is written as the moment it comes due on the wall clock whose
/// reading now is `wall_now_ms` (module docs).
///
/// A machine any of whose record schemas is past its first revision names each
/// such revision in `revisions` and writes the revised shape; any other writes
/// the first shape and no `revisions`.
///
/// The state is a tree of sessions (docs/adr/0045), written as format 3: the
/// machine's own id, how many times each `<invoke>` has started, and
/// `children`, each running child with its whole state, which the generated
/// machine saved through the child's own document, in document order. Each
/// event it holds carries its origin as one pair and the session that sent it
/// (docs/adr/0090, section 7). The shape is the format-2 one, which names an
/// enum by its document, and which format 3 keeps.
///
/// Refused for a machine that is not running — never started, or ended at a
/// top-level `<final>`, where there is nothing left to resume — for one whose
/// last macrostep stopped at the microstep ceiling: its configuration is not a
/// settled one, and a restore would resume it as if it were — for one with no
/// id (a machine on a target with no source of randomness whose host gave it
/// none), when `children` are not the children the machine is running,
/// while an event said for a person waits in its queue (docs/adr/0116, D6), and
/// when its text would nest deeper than a reader reads one
/// ([`json::MAX_DEPTH`]): a state no restore could read is refused here, where
/// the machine still runs, and not where its process is gone. A machine alone
/// never meets that, since the generator holds the type of every variable to
/// it; a tree of running children does, each a session three containers inside
/// its parent's, and how many run one inside another is known only as they do.
pub fn save<P: StatePolicy>(
    engine: &Engine<P>,
    shape: &SavedShape,
    variables: Vec<(String, Value)>,
    history: Vec<(String, Vec<String>)>,
    children: Vec<SavedChild>,
    wall_now_ms: u64,
) -> Result<SavedState, StateRefusal> {
    if !engine.is_running() {
        return Err(StateRefusal::new(
            "the machine is not running: it was never started, or it has ended",
        ));
    }
    if engine.last_macrostep_truncated() {
        return Err(StateRefusal::new(
            "the machine's last macrostep stopped at the microstep ceiling, so it does \
             not stand at a settled configuration",
        ));
    }
    let session_id = engine.policy().own_session_id().to_string();
    if session_id.is_empty() {
        return Err(StateRefusal::new(
            "the machine has no session id: on a target with no source of randomness its \
             host gives one when it creates the machine",
        ));
    }
    // docs/adr/0116, D6: what is not yet done is not done, and an event said for
    // a person is never run as nobody's. A saved state holds no person (its format
    // is written the same on every backend, and none of them holds one), so an
    // event of a person still queued refuses the save: a host saves after the run
    // that takes it in, as the write that keeps a run is made after the run
    // (docs/adr/0113, D5).
    // A machine whose document reads no person holds a slot of no size on its
    // queue, which is nobody's, and asks nothing here. Each event of a machine
    // that reads one carries its slot, so the two lists are in step.
    let unrun_for_a_person = (core::mem::size_of::<P::Principal>() != 0)
        .then(|| {
            engine
                .external_queue
                .queued()
                .zip(engine.external_queue.persons())
                .find(|(_, person)| crate::event::PrincipalSlot::person(*person).is_some())
                .map(|(queued, _)| queued)
        })
        .flatten();
    if let Some(queued) = unrun_for_a_person {
        return Err(StateRefusal::new(format!(
            "the event '{}' the machine has not run was said for a person, and a saved \
             state holds no person: save after the run that takes it in",
            P::get_event_name(P::event_of(queued.event))
        )));
    }
    // docs/adr/0116, D7: a host-run invocation started for a person records
    // its work as done for them (the audit log), and a restore starts a running
    // one again from the saved request, which holds no person: started again
    // for nobody, it would record its work as nobody's. So a running one
    // started for a person refuses the save, as a queued event of a person
    // does: a host saves once it ends.
    if let Some(running) = engine
        .running_host_invokes()
        .into_iter()
        .find(|running| running.for_a_person)
    {
        return Err(StateRefusal::new(format!(
            "the host-run invocation '{}' of type '{}' was started for a person and runs on, \
             and a saved state holds no person: save once it ends",
            running.request.invoke_id, running.request.processor_type
        )));
    }
    // What the generated machine saved is every child it runs, and nothing
    // else: one left out would restore a parent whose child is gone.
    let running = engine.policy().running_invokes();
    let saved_ids: Vec<&str> = children.iter().map(|child| child.id.as_str()).collect();
    if saved_ids != running {
        return Err(StateRefusal::new(format!(
            "the machine runs the children {running:?} and the save holds {saved_ids:?}, a \
             defect of its generated save"
        )));
    }
    // Read before anything is built, so a delayed send this state cannot carry
    // refuses the save instead of leaving it out.
    let pending = save_pending(engine, &session_id, wall_now_ms)?;
    // Document order, so the same machine saves the same text on every
    // backend.
    let mut active = engine.get_active_states();
    active.sort_by_key(|s| P::get_document_order(*s));
    let (named, revisions) = revisions_of(shape);
    // docs/adr/0086, section 8, item 8: an event the coupling of a link raised
    // is held as its record, which names the instance it came from by a
    // handle. A restore closes every instance the save held open
    // (docs/adr/0111, D1), and an event of an instance its link's table no
    // longer holds is discarded where it is taken (D2), so a restored machine
    // could only discard it: the save leaves it out. A queue whose events carry
    // nothing of any size stores no payload, and holds no such record; any
    // other holds one payload for each event, so the two lists are in step.
    let mut payloads = engine.external_queue.payloads();
    let state = SavedState {
        shape: named.to_string(),
        revisions,
        features: shape
            .features
            .map(|features| features.iter().map(|f| f.to_string()).collect()),
        configuration: active
            .iter()
            .map(|s| P::get_state_name(*s).to_string())
            .collect(),
        current: P::get_state_name(engine.get_current_state()).to_string(),
        variables,
        history,
        pending,
        // §scxml-6.4: the children that are running, each with its whole
        // state, which a restore resumes.
        invokes: SavedInvokes::Resumed(children),
        session_id,
        // docs/adr/0150, D6: the root's, which every session of the tree holds.
        incarnation: engine.policy().own_incarnation(),
        invoke_starts: engine
            .policy()
            .invoke_starts()
            .into_iter()
            .map(|(id, count)| (id.to_string(), count))
            .collect(),
        host_invokes: save_host_invokes(engine, wall_now_ms),
        host_invoke_starts: engine.host_invoke_starts(),
        host_invoke_token: engine.next_host_invoke_token(),
        auto_send_seq: engine.auto_send_seq(),
        external: engine
            .external_queue
            .queued()
            .filter(|_| match payloads.next() {
                Some(payload) => P::queued_link_row(payload).is_none() && !P::queued_lent(payload),
                None => true,
            })
            .map(|queued| SavedEvent {
                // §scxml-5.10: a queued event is saved under the name it ARRIVED
                // under, so a restore gives the machine the same `_event.name`.
                name: if queued.metadata.name.is_empty() {
                    P::get_event_name(P::event_of(queued.event)).to_string()
                } else {
                    queued.metadata.name.to_string()
                },
                data: queued.metadata.data.clone(),
                event_type: queued.metadata.event_type.as_str().to_string(),
                send_id: queued.metadata.send_id.clone(),
                // docs/adr/0090, section 7: the pair the processor that
                // delivered the event wrote, and the session that sent it.
                origin: queued.metadata.origin.clone(),
                sender: queued.metadata.sender.clone(),
                invoke_id: queued.metadata.invoke_id.clone(),
                host_invoke_token: queued.metadata.host_invoke_token,
            })
            .collect(),
        links: engine.saved_links(),
    };
    state.would_be_read()?;
    Ok(state)
}

/// The shape a machine bound to `shape` names in the state it saves, and the
/// revision of each record schema and enum past its first, whose digest list is
/// empty exactly when it is in its first revision: the record schemas first,
/// then the enums, each in the order the generator gave them, so the same
/// machine writes the same text on every backend.
fn revisions_of(shape: &SavedShape) -> (&'static str, Vec<(String, SavedRevision)>) {
    let records = shape
        .records
        .iter()
        .map(|record| (record.event, record.revision, record.revisions));
    let enums = shape
        .enums
        .iter()
        .map(|lineage| (lineage.key, lineage.revision, lineage.revisions));
    let revisions: Vec<(String, SavedRevision)> = records
        .chain(enums)
        .filter_map(|(key, revision, digests)| {
            let fields = digests.last()?;
            Some((
                key.to_string(),
                SavedRevision {
                    revision,
                    fields: (*fields).to_string(),
                },
            ))
        })
        .collect();
    let named = if revisions.is_empty() {
        shape.format2_first
    } else {
        shape.format2_revised
    };
    (named, revisions)
}

/// Every host-run invocation of `engine` that is running, or was re-armed by a
/// restore and has yet to start, as a saved state holds it: the request it was
/// started with and the wall-clock moment its deadline comes due. Ordered by
/// `(type, id)`.
fn save_host_invokes<P: StatePolicy>(engine: &Engine<P>, wall_now_ms: u64) -> Vec<SavedHostInvoke> {
    let now = engine.now_us();
    engine
        .running_host_invokes()
        .into_iter()
        .map(|running| {
            let request = running.request;
            let mut params: Vec<_> = request.params.into_iter().collect();
            params.sort_by(|a, b| a.0.cmp(&b.0));
            SavedHostInvoke {
                processor_type: request.processor_type,
                invoke_id: request.invoke_id,
                start: request.start,
                src: request.src,
                params,
                data: request.event_data,
                content: request.content,
                due: running
                    .due_at
                    .map(|ready_at| wall_due(ready_at, now, wall_now_ms)),
            }
        })
        .collect()
}

/// Every delayed send of `engine` still waiting, as a saved state holds it:
/// written as the wall-clock moment it comes due, in the order the machine
/// would deliver them.
///
/// A send to the parent or to a child of this session is held as the act that
/// delivers it to the session the restored tree holds there (docs/adr/0045). A
/// send the format cannot carry — one routed to a session by its id — refuses
/// the save. A document that makes one is generated without the save API, so
/// no generated machine reaches this; the refusal is for a machine built by
/// hand, where leaving the entry out would restore a machine that never
/// delivers it and say nothing.
///
/// The deadline of a running host-run invocation is not a send: it is saved with
/// the invocation, as its `due` ([`save_host_invokes`]), and left out here. One
/// that belongs to no running invocation is refused like a send the format
/// cannot carry.
///
/// A send that delivers an event to a session is this session's own send, and
/// the SCXML processor delivers it, so it is saved with `session_id`, this
/// session's id, as its sender (docs/adr/0090, section 7). A send to the
/// internal queue is saved with none: the event it delivers is an internal
/// event, which has no origin, whatever sender the scheduled entry keeps.
fn save_pending<P: StatePolicy>(
    engine: &Engine<P>,
    session_id: &str,
    wall_now_ms: u64,
) -> Result<Vec<SavedSend>, StateRefusal> {
    use crate::engine::ScheduledAct;
    use crate::ScheduledRoute;

    let now = engine.now_us();
    let name = |event: &EventId| P::get_event_name(P::event_of(*event)).to_string();
    let sends = engine
        .scheduler
        .pending()
        .into_iter()
        .map(|(ready_at, act)| {
            let due = wall_due(ready_at, now, wall_now_ms);
            let act = match act {
                // §scxml-5.10: a send is saved under its member's name. A name the
                // document computed (`<send eventexpr>`, `name`) needs a script
                // engine, which no saved machine has, so none is waiting here.
                ScheduledAct::Raise {
                    event,
                    event_data,
                    send_id,
                    ..
                } => SavedAct::Raise {
                    event: name(event),
                    data: event_data.clone(),
                    send_id: send_id.clone(),
                    sender: session_id.to_string(),
                },
                ScheduledAct::Routed {
                    event: Some(event),
                    event_data,
                    send_id,
                    route: ScheduledRoute::InternalQueue,
                    ..
                } => SavedAct::Internal {
                    event: name(event),
                    data: event_data.clone(),
                    send_id: send_id.clone(),
                },
                // docs/adr/0045: the parent and a child of this session are
                // sessions the saved tree holds.
                ScheduledAct::Routed {
                    event_data,
                    send_id,
                    route: ScheduledRoute::Parent { event_name },
                    ..
                } => SavedAct::Parent {
                    event: event_name.clone(),
                    data: event_data.clone(),
                    send_id: send_id.clone(),
                    sender: session_id.to_string(),
                },
                ScheduledAct::Routed {
                    event_data,
                    send_id,
                    route:
                        ScheduledRoute::Invocation {
                            invoke_id,
                            event_name,
                        },
                    ..
                } => SavedAct::Child {
                    invoke_id: invoke_id.clone(),
                    event: event_name.clone(),
                    data: event_data.clone(),
                    send_id: send_id.clone(),
                    sender: session_id.to_string(),
                },
                ScheduledAct::Routed { send_id, route, .. } => {
                    return Err(StateRefusal::new(format!(
                        "the delayed send '{send_id}' is routed to {route:?}, a session a \
                         saved state does not carry"
                    )))
                }
                ScheduledAct::HostSend(request) => {
                    let mut params: Vec<_> = request
                        .params
                        .iter()
                        .map(|(name, values)| (name.clone(), values.clone()))
                        .collect();
                    params.sort_by(|a, b| a.0.cmp(&b.0));
                    SavedAct::Host(SavedHostSend {
                        processor_type: request.processor_type.clone(),
                        event: request.event_name.clone(),
                        target: request.target.clone(),
                        content: request.content.clone(),
                        params,
                        send_id: request.send_id.clone(),
                        data: request.event_data.clone(),
                        invoke_id: request.invoke_id.clone(),
                    })
                }
                ScheduledAct::HostInvokeDeadline {
                    processor_type,
                    invoke_id,
                    token,
                } => {
                    return if engine.host_invoke_is_running(processor_type, invoke_id, *token) {
                        Ok(None)
                    } else {
                        Err(StateRefusal::new(format!(
                            "the deadline of the invocation '{invoke_id}' belongs to no \
                             invocation this machine is running"
                        )))
                    };
                }
            };
            Ok(Some(SavedSend { due, act }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sends.into_iter().flatten().collect())
}

/// A `<history>` of the document, as a generated machine declares it: the id
/// a saved state keys it by, the history itself, and whether it is deep.
#[derive(Clone, Copy, Debug)]
pub struct HistoryDecl<H> {
    /// The `<history>`'s id in the document.
    pub id: &'static str,
    /// The history, as the policy names it.
    pub history: H,
    /// Whether it records the atomic states below its parent (§scxml-3.10)
    /// and not only the parent's children.
    pub deep: bool,
}

/// What each of `declared` has recorded in `engine`, as a saved state holds it:
/// state ids in document order — the order one machine writes is every
/// backend's — keyed by the history's id and ordered by it. A history that has
/// recorded nothing is left out.
pub fn save_history<P: StatePolicy>(
    engine: &Engine<P>,
    declared: &[HistoryDecl<P::History>],
) -> Vec<(String, Vec<String>)> {
    let mut saved: Vec<(String, Vec<String>)> = declared
        .iter()
        .filter_map(|decl| {
            let mut states = engine.history_value(decl.history)?;
            states.sort_by_key(|s| P::get_document_order(*s));
            Some((
                decl.id.to_string(),
                states
                    .iter()
                    .map(|s| P::get_state_name(*s).to_string())
                    .collect(),
            ))
        })
        .collect();
    saved.sort_by(|a, b| a.0.cmp(&b.0));
    saved
}

/// What a saved state records for each `<history>` it names, read as the
/// document's own: the history, and the states it recorded.
pub type RestoredHistory<P> = Vec<(<P as StatePolicy>::History, Vec<<P as StatePolicy>::State>)>;

/// What `saved` records for each of `declared`, read as the states of this
/// document, or the refusal that says which value is not one.
///
/// Every value is judged before any is applied, so a state with one bad
/// history restores none of them. A history the document does not declare, one
/// named twice, and a value its history could not have recorded — a state
/// outside its parent, a compound state with two active children
/// ([`validate_history`](crate::helpers::configuration::validate_history)) —
/// are refused: a resumed machine entered through a history must land in a
/// configuration its document could have been in.
pub fn restore_history<P: StatePolicy>(
    saved: &SavedState,
    declared: &[HistoryDecl<P::History>],
) -> Result<RestoredHistory<P>, StateRefusal> {
    use crate::helpers::configuration::validate_history;

    let mut restored: RestoredHistory<P> = Vec::new();
    for (i, (id, names)) in saved.history.iter().enumerate() {
        if saved.history[..i].iter().any(|(earlier, _)| earlier == id) {
            return Err(StateRefusal::new(format!(
                "the saved state records the history '{id}' twice"
            )));
        }
        let decl = declared.iter().find(|d| d.id == id).ok_or_else(|| {
            StateRefusal::new(format!(
                "the saved state records the history '{id}', which the document does not declare"
            ))
        })?;
        let states = names
            .iter()
            .map(|name| {
                P::get_state_from_name(name).ok_or_else(|| {
                    StateRefusal::new(format!(
                        "the history '{id}' records '{name}', which the document does not name"
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        validate_history::<P>(P::get_history_parent(decl.history), decl.deep, &states).map_err(
            |rejection| {
                StateRefusal::new(format!(
                    "the history '{id}' records {}",
                    describe_history::<P>(&rejection)
                ))
            },
        )?;
        restored.push((decl.history, states));
    }
    Ok(restored)
}

/// A history refusal in the document's own vocabulary.
fn describe_history<P: StatePolicy>(
    rejection: &crate::helpers::configuration::HistoryRejection<P::State>,
) -> String {
    use crate::helpers::configuration::HistoryRejection;
    let name = |s: P::State| P::get_state_name(s);
    match *rejection {
        HistoryRejection::Empty => "no state, and a history records at least one".to_string(),
        HistoryRejection::Duplicate { state } => format!("'{}' twice", name(state)),
        HistoryRejection::NotBelow { state, parent } => format!(
            "'{}', which is not below its parent '{}'",
            name(state),
            name(parent)
        ),
        HistoryRejection::NotAChild { state, parent } => format!(
            "'{}', which is not a child of '{}' (a shallow history records the children)",
            name(state),
            name(parent)
        ),
        HistoryRejection::NotAtomic { state } => format!(
            "'{}', which has children (a deep history records atomic states)",
            name(state)
        ),
        HistoryRejection::Arity(ref configuration) => {
            format!(
                "states of no configuration: {}",
                describe::<P>(configuration)
            )
        }
    }
}

/// Refuse `saved` unless it was taken in the configuration `features` of a
/// product line, or both are of none (docs/adr/0057 §7) — judged before the
/// shape, which differs too between builds that differ in states or
/// variables, so a state of another build is refused by the features that
/// differ and not by a digest. A build with fewer features lacks states or data
/// the state may hold, and one with more has data and invocations the saved run
/// never initialised or started: either is refused. Carrying a state across
/// configurations is a migration, which a restore does not do.
pub fn check_features(saved: &SavedState, features: Option<&[&str]>) -> Result<(), StateRefusal> {
    let list = |features: &[&str]| format!("[{}]", features.join(", "));
    match (saved.features.as_deref(), features) {
        (None, None) => Ok(()),
        (Some(saved), Some(built)) => {
            let saved: Vec<&str> = saved.iter().map(String::as_str).collect();
            if saved == built {
                return Ok(());
            }
            let only_saved: Vec<&str> = saved
                .iter()
                .copied()
                .filter(|f| !built.contains(f))
                .collect();
            let only_built: Vec<&str> = built
                .iter()
                .copied()
                .filter(|f| !saved.contains(f))
                .collect();
            let mut differ = Vec::new();
            if !only_saved.is_empty() {
                differ.push(format!("{} on only where it was saved", list(&only_saved)));
            }
            if !only_built.is_empty() {
                differ.push(format!("{} on only in this build", list(&only_built)));
            }
            Err(StateRefusal::new(format!(
                "the saved state was taken with the features {} on, and this machine is \
                 built with {}: {}",
                list(&saved),
                list(built),
                differ.join(", ")
            )))
        }
        (None, Some(built)) => Err(StateRefusal::new(format!(
            "the saved state records no features, and this machine is built with the \
             features {} on",
            list(built)
        ))),
        (Some(saved), None) => {
            let saved: Vec<&str> = saved.iter().map(String::as_str).collect();
            Err(StateRefusal::new(format!(
                "the saved state was taken with the features {} on, and this machine is \
                 built from a document of no feature model",
                list(&saved)
            )))
        }
    }
}

/// Refuse `saved` unless it was saved from a document of this `shape` —
/// judged before any variable is read, so a state saved from another document
/// is refused for that and not for whichever variable it happens to lack.
pub fn check_shape(saved: &SavedState, shape: &str) -> Result<(), StateRefusal> {
    if saved.shape == shape {
        Ok(())
    } else {
        Err(StateRefusal::new(format!(
            "the saved state is of a document of shape {}, and this machine's is {shape}",
            saved.shape
        )))
    }
}

/// `saved` carried by `steps`, the migration a document declares
/// (docs/adr/0109, D11), or `None` when no step applies to it.
///
/// The steps are applied in order, each to a state whose shape is its `from`
/// (its `from_revised` for one that names revisions), which leaves the state at
/// its `to` (`to_revised`), so a state of the first version runs through every
/// step to this one. A state whose shape no step starts from is left as it is,
/// for the shape's own judgement to take or refuse. A state of format 1 is left
/// as it is too: it names an enum by the alias it was imported under, which no
/// shape file spells, and a shape file is what a step starts from.
fn migrate(
    saved: &SavedState,
    steps: &[MigrationStep],
) -> Result<Option<SavedState>, StateRefusal> {
    if saved.format() == FORMAT_1 {
        return Ok(None);
    }
    let mut migrated: Option<SavedState> = None;
    for step in steps {
        let current = migrated.as_ref().unwrap_or(saved);
        let to = if current.shape == step.from {
            step.to
        } else if current.shape == step.from_revised {
            step.to_revised
        } else {
            continue;
        };
        let mut next = current.clone();
        apply_step(&mut next, step)?;
        next.shape = to.to_string();
        migrated = Some(next);
    }
    Ok(migrated)
}

/// The name `step`'s `table` carries `id` to, if it carries it.
fn renamed(table: &[Renamed], id: &str) -> Option<&'static str> {
    table.iter().find(|r| r.from == id).map(|r| r.to)
}

/// Carry each id of `ids` by `table`, keeping the first of any two it makes one.
fn carry_ids(ids: &mut Vec<String>, table: &[Renamed]) {
    for id in ids.iter_mut() {
        if let Some(to) = renamed(table, id) {
            *id = to.to_string();
        }
    }
    let mut seen: Vec<String> = Vec::with_capacity(ids.len());
    ids.retain(|id| {
        if seen.contains(id) {
            false
        } else {
            seen.push(id.clone());
            true
        }
    });
}

/// Whether `names`, a list a migration step names, holds `id`. One lifetime for
/// both, so a `'static` list of the plan is read against an id of the state.
fn listed<'a>(names: &[&'a str], id: &'a str) -> bool {
    names.contains(&id)
}

/// Carry the key of each entry of `entries` by `table`.
fn carry_keys<V>(entries: &mut [(String, V)], table: &[Renamed]) {
    for (id, _) in entries.iter_mut() {
        if let Some(to) = renamed(table, id) {
            *id = to.to_string();
        }
    }
}

/// Apply one migration step to `state`, a session saved under `step.from`
/// (docs/adr/0109, D11): its states, histories, invocations, the events its
/// waiting sends name, and its variables, each carried by name. The shape is the
/// caller's to set. A running child's own session is its document's to migrate,
/// when the child's machine judges it, and is not touched here.
fn apply_step(state: &mut SavedState, step: &MigrationStep) -> Result<(), StateRefusal> {
    // States: renamed, or removed and mapped to one of the new document.
    carry_ids(&mut state.configuration, step.states);
    if let Some(to) = renamed(step.states, &state.current) {
        state.current = to.to_string();
    }
    for (_, recorded) in state.history.iter_mut() {
        carry_ids(recorded, step.states);
    }
    // Histories: a removed state's is let go, and the rest keyed by their new ids,
    // in the order of those ids, as a saved state orders them.
    state
        .history
        .retain(|(id, _)| !listed(step.dropped_histories, id.as_str()));
    carry_keys(&mut state.history, step.histories);
    state.history.sort_by(|a, b| a.0.cmp(&b.0));
    // Invocations: one the new document no longer runs ends without a start, and
    // the rest carry their new ids, the id a child was started under included
    // where the document gave it.
    let dropped = |id: &str| listed(step.dropped_invokes, id);
    match &mut state.invokes {
        SavedInvokes::Restarted(ids) => {
            ids.retain(|id| !dropped(id.as_str()));
            carry_ids(ids, step.invokes);
        }
        SavedInvokes::Resumed(children) => {
            children.retain(|child| !dropped(child.id.as_str()));
            for child in children.iter_mut() {
                if let Some(to) = renamed(step.invokes, &child.id) {
                    if child.invoke_id == child.id {
                        child.invoke_id = to.to_string();
                    }
                    child.id = to.to_string();
                }
            }
        }
    }
    state.invoke_starts.retain(|(id, _)| !dropped(id.as_str()));
    carry_keys(&mut state.invoke_starts, step.invokes);
    state
        .host_invokes
        .retain(|invoke| !dropped(invoke.invoke_id.as_str()));
    for invoke in state.host_invokes.iter_mut() {
        if let Some(to) = renamed(step.invokes, &invoke.invoke_id) {
            invoke.invoke_id = to.to_string();
        }
    }
    state.host_invokes.sort_by(|a, b| {
        (a.processor_type.as_str(), a.invoke_id.as_bytes())
            .cmp(&(b.processor_type.as_str(), b.invoke_id.as_bytes()))
    });
    state
        .host_invoke_starts
        .retain(|(id, _)| !dropped(id.as_str()));
    carry_keys(&mut state.host_invoke_starts, step.invokes);
    state
        .host_invoke_starts
        .sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    // Waiting sends: a send to the child of an invocation that ends goes with it,
    // and each event renamed is delivered under its new name.
    state.pending.retain(|send| match &send.act {
        SavedAct::Child { invoke_id, .. } => !dropped(invoke_id.as_str()),
        _ => true,
    });
    for send in state.pending.iter_mut() {
        let event = match &mut send.act {
            SavedAct::Parent { event, .. }
            | SavedAct::Raise { event, .. }
            | SavedAct::Internal { event, .. } => event,
            SavedAct::Child {
                invoke_id, event, ..
            } => {
                if let Some(to) = renamed(step.invokes, invoke_id) {
                    *invoke_id = to.to_string();
                }
                event
            }
            SavedAct::Host(host) => &mut host.event,
        };
        if let Some(to) = renamed(step.events, event) {
            *event = to.to_string();
        }
    }
    // Variables: dropped, renamed, widened, converted and added, in that order,
    // so each later act names a variable by its new name.
    state
        .variables
        .retain(|(id, _)| !listed(step.dropped_data, id.as_str()));
    carry_keys(&mut state.variables, step.data);
    for widened in step.widened_to_text {
        if let Some((_, value)) = state
            .variables
            .iter_mut()
            .find(|(id, _)| id.as_str() == *widened)
        {
            // A number of the narrower type is the text of the wider one; any
            // other value is left for the variable's own read to refuse.
            *value = match core::mem::replace(value, Value::Null) {
                Value::Number(n) => Value::Text(n),
                other => other,
            };
        }
    }
    for conversion in step.converted {
        if let Some((_, value)) = state
            .variables
            .iter_mut()
            .find(|(id, _)| id.as_str() == conversion.data)
        {
            let converted = (conversion.convert)(value, conversion.data)?;
            *value = converted;
        }
    }
    for added in step.added_data {
        if state
            .variables
            .iter()
            .any(|(id, _)| id.as_str() == added.id)
        {
            return Err(StateRefusal::new(format!(
                "the saved state holds '{}', which the migration to this version adds",
                added.id
            )));
        }
        let value = json::parse(added.value).map_err(|e| {
            StateRefusal::new(format!(
                "the value the migration adds '{}' with is {e}",
                added.id
            ))
        })?;
        state.variables.push((added.id.to_string(), value));
    }
    Ok(())
}

/// `saved` as a state of the machine whose saved state is bound to `shape`, or
/// the refusal that says why it is not one (docs/adr/0044) — judged before any
/// variable is read, as [`check_shape`] is.
///
/// A state an earlier version of the document saved is first carried to this
/// one by the migration the document declares, if a step of it starts from the
/// state's shape (docs/adr/0109, D11; [`MigrationStep`]).
///
/// A state that names no revision is of the first shape; one that does is of
/// the revised shape, and each revision it names is of a schema a record
/// variable of this machine is of, no later than this machine's revision of it,
/// and declares what this machine's revision of that number declares (the
/// digests agree). Such a state is then read as one of this machine: each record
/// of a schema saved at an earlier revision — a record variable, or each element
/// of a list of records — takes the default of every field a later revision
/// added. A record that already holds such a field is refused, since the
/// revision it was saved at does not declare it, and so is one that holds
/// `null` in a field a later revision widened to optional, since at the
/// revision it was saved at the field was a value of its present type and no
/// build wrote it absent (docs/adr/0055, section 6). What is not a record where
/// a record is held is left for the variable's own read to refuse.
///
/// The events of the external queue and of the waiting sends hold their data as
/// the wire carried it, and the lift reads it with the defaults when each is
/// delivered, so nothing of them is grown here.
///
/// A tree of sessions (format 2 or 3) is judged against the format-2 shapes,
/// which name an enum by its document rather than by its alias (docs/adr/0045,
/// section 2), and a format-1 state against the format-1 ones, exactly as
/// before.
pub fn upgrade(saved: &SavedState, shape: &SavedShape) -> Result<SavedState, StateRefusal> {
    check_features(saved, shape.features)?;
    // A state an earlier version of the document saved, carried to this one by
    // the steps the document declares (docs/adr/0109, D11), and then judged as
    // one this machine saved.
    let migrated = migrate(saved, shape.migrations)?;
    let saved = migrated.as_ref().unwrap_or(saved);
    let (first, revised) = match saved.format() {
        FORMAT_1 => (shape.first, shape.revised),
        _ => (shape.format2_first, shape.format2_revised),
    };
    // docs/adr/0112, D5: a state a build before it saved, under the spelling it
    // gave the document, holds the same values as one of this shape.
    let legacy = shape.legacy.contains(&saved.shape.as_str());
    if legacy {
    } else if saved.revisions.is_empty() {
        check_shape(saved, first)?;
    } else if saved.shape == first {
        return Err(StateRefusal::new(
            "the saved state names revisions of its record schemas and has the shape of a \
             state that names none",
        ));
    } else {
        check_shape(saved, revised)?;
    }
    for (key, named) in &saved.revisions {
        // A record schema by the event it declares, an enum by its key.
        let (revision, digests) = shape
            .records
            .iter()
            .find(|record| record.event == key.as_str())
            .map(|record| (record.revision, record.revisions))
            .or_else(|| {
                shape
                    .enums
                    .iter()
                    .find(|lineage| lineage.key == key.as_str())
                    .map(|lineage| (lineage.revision, lineage.revisions))
            })
            .ok_or_else(|| {
                StateRefusal::new(format!(
                    "'revisions' names '{key}', which no record or enum of this machine is"
                ))
            })?;
        if named.revision > revision {
            return Err(StateRefusal::new(format!(
                "the saved state was saved at revision {} of '{key}', later than this \
                 machine's {revision}: a machine does not restore what it does not know",
                named.revision
            )));
        }
        // The digest of revision r is the (r - 2)th: the first has none.
        let digest = named
            .revision
            .checked_sub(2)
            .and_then(|index| digests.get(index as usize))
            .copied();
        if digest != Some(named.fields.as_str()) {
            return Err(StateRefusal::new(format!(
                "revision {} of '{key}' declared other members where the state was saved than \
                 it does in this machine",
                named.revision
            )));
        }
    }
    // An enum value saved at an earlier revision of its enum is one of that
    // revision's variants. Judged on the values as saved, before a record is
    // grown by defaults, which are this machine's.
    for lineage in shape.enums {
        let at = saved
            .revisions
            .iter()
            .find(|(key, _)| key.as_str() == lineage.key)
            .map_or(1, |(_, named)| named.revision);
        let later: Vec<&AddedVariant> = lineage.added.iter().filter(|v| v.since > at).collect();
        if later.is_empty() {
            continue;
        }
        for holder in lineage.holders {
            check_enum_holder(saved, lineage, holder, at, &later)?;
        }
    }
    // A record's field saved before the revision that widened it holds a value
    // of `T`, so a `null` there is no absence and the state is not one any build
    // wrote. Judged on the values as saved, before a record is grown by defaults,
    // which are this machine's and may be `null` for a field added absent.
    for record in shape.records {
        let at = saved_at(saved, record, legacy);
        let held: Vec<&WidenedField> = record
            .widened
            .iter()
            .filter(|f| f.since <= at && at < f.optional_since)
            .collect();
        if held.is_empty() {
            continue;
        }
        let mut values = saved.clone();
        for holder in record.holders {
            let Some((_, value)) = values
                .variables
                .iter_mut()
                .find(|(id, _)| id.as_str() == holder.variable)
            else {
                continue;
            };
            each_held_mut(value, holder, &mut |held_value, what| {
                check_widened_record(held_value, what, record, at, &held)
            })?;
        }
    }
    let mut grown = saved.clone();
    for record in shape.records {
        let at = saved_at(saved, record, legacy);
        let added: Vec<&AddedField> = record.added.iter().filter(|f| f.since > at).collect();
        if added.is_empty() {
            continue;
        }
        // Every record of the schema the state holds, at any depth
        // (docs/adr/0112, D5), grown at the defaults of the revisions after `at`.
        for holder in record.holders {
            let Some((_, value)) = grown
                .variables
                .iter_mut()
                .find(|(id, _)| id.as_str() == holder.variable)
            else {
                continue;
            };
            each_held_mut(value, holder, &mut |held, what| {
                grow_record(held, what, record, at, &added)
            })?;
        }
    }
    Ok(grown)
}

/// The revision of `record`'s schema `saved` was saved at: the one its
/// `revisions` names, the first where it names none, or, for a state of a
/// [`SavedShape::legacy`] shape that names none of a record its build did not
/// name ([`RecordLineage::tracked_before`]), this machine's (docs/adr/0112, D5).
fn saved_at(saved: &SavedState, record: &RecordLineage, legacy: bool) -> u32 {
    match saved
        .revisions
        .iter()
        .find(|(event, _)| event.as_str() == record.event)
    {
        Some((_, named)) => named.revision,
        None if legacy && !record.tracked_before => record.revision,
        None => 1,
    }
}

/// Refuse a value `holder` holds, in `saved`, that names one of `later`, the
/// variants of `lineage` added after `at`, the revision it was saved at. What is
/// not a text where one is held is left for the variable's own read to refuse.
fn check_enum_holder(
    saved: &SavedState,
    lineage: &EnumLineage,
    holder: &EnumHolder,
    at: u32,
    later: &[&AddedVariant],
) -> Result<(), StateRefusal> {
    let Ok(value) = saved.variable(holder.variable) else {
        return Ok(());
    };
    // Each value the holder holds, with what names it in a refusal.
    let held: Vec<(String, &Value)> = match (holder.field, holder.list, value) {
        (None, _, value) => vec![(holder.variable.to_string(), value)],
        (Some(field), false, record) => record
            .member(field)
            .map(|v| (format!("{}.{field}", holder.variable), v))
            .into_iter()
            .collect(),
        (Some(field), true, Value::Array(items)) => items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                held_record(item, holder.part)?.member(field).map(|v| {
                    (
                        format!("{}.{field}", held_path(holder.variable, i, holder.part)),
                        v,
                    )
                })
            })
            .collect(),
        (Some(_), true, _) => Vec::new(),
    };
    for (what, value) in held {
        let Value::Text(name) = value else {
            continue;
        };
        if let Some(variant) = later.iter().find(|v| v.name == name.as_str()) {
            return Err(StateRefusal::new(format!(
                "'{what}' holds '{name}', which revision {at} of '{}' does not declare: \
                 revision {} added it",
                lineage.key, variant.since
            )));
        }
    }
    Ok(())
}

/// Refuse the saved record `value`, of `record` saved at revision `at`, if it
/// holds `null` in a field of `widened`; `what` names it in the refusal.
fn check_widened_record(
    value: &Value,
    what: &str,
    record: &RecordLineage,
    at: u32,
    widened: &[&WidenedField],
) -> Result<(), StateRefusal> {
    for field in widened {
        if matches!(value.member(field.id), Some(Value::Null)) {
            return Err(StateRefusal::new(format!(
                "'{what}.{}' is null, which revision {at} of '{}' holds as a value: revision {} \
                 widened it",
                field.id, record.event, field.optional_since
            )));
        }
    }
    Ok(())
}

/// Give the saved record `value`, of `record` saved at revision `at`, the
/// default of each of `added`, the fields later revisions added; `what` names it
/// in a refusal. A value that is not an object is left for the record's own read
/// to refuse.
fn grow_record(
    value: &mut Value,
    what: &str,
    record: &RecordLineage,
    at: u32,
    added: &[&AddedField],
) -> Result<(), StateRefusal> {
    let Value::Object(members) = value else {
        return Ok(());
    };
    for field in added {
        if members.iter().any(|(name, _)| name.as_str() == field.id) {
            return Err(StateRefusal::new(format!(
                "'{what}' holds '{}', which revision {at} of '{}' does not declare: revision {} \
                 added it",
                field.id, record.event, field.since
            )));
        }
        let default = json::parse(field.default).map_err(|e| {
            StateRefusal::new(format!(
                "the default of '{}' of '{}' is {e}",
                field.id, record.event
            ))
        })?;
        members.push((field.id.to_string(), default));
    }
    Ok(())
}

/// A machine of `policy`, whose variables already hold what `saved` holds,
/// standing at the configuration `saved` names: [`enter_in_place`] into a
/// slot of its own, handed back by value.
pub fn enter<P: StatePolicy>(
    policy: P,
    saved: &SavedState,
    clock: SceClock,
    wall_now_ms: u64,
) -> Result<Engine<P>, StateRefusal> {
    crate::place::try_by_value(|slot| {
        enter_in_place(
            slot,
            |place| Ok(place.write(policy)),
            saved,
            clock,
            wall_now_ms,
        )
    })
}

/// A machine built in `slot` around the policy `init` writes, whose variables
/// already hold what `saved` holds, standing at the configuration `saved` names
/// — the machine a host drives in place of one it would
/// [`initialize`](Engine::initialize) (docs/adr/0175, D4).
///
/// No `<onentry>` runs and no `<data>` is evaluated ([`Engine::enter_at`]): the
/// run being resumed already did both, and the host calls it caused cannot be
/// made twice. A configuration that is not one of this document is refused,
/// and nothing is entered.
///
/// The machine measures time by `clock`, which is installed before anything is
/// armed — a delayed send armed against one clock and judged against another
/// would never come due when it should. `wall_now_ms` is what time it is on
/// the wall clock the saved `due`s were written against: a waiting send is
/// armed to come due `due - wall_now_ms` after now, and one already due is
/// armed to come due now, behind the ones due before it.
///
/// A format-1 state's running children are started again from their
/// beginning, last, so what a child sends as it starts stands behind what was
/// already waiting. A tree's are judged with the rest before anything
/// is built ([`judge`]), and resumed, each where it stood, once this session
/// stands where it did ([`StatePolicy::resume_child`]).
///
/// `init` writes the policy into the engine's own policy field
/// ([`Engine::new_in_place_with`]) after `saved` is judged, and may refuse (a
/// generated restore refuses a variable it cannot read); a refusal, of `init`
/// or of any step after it, leaves the slot holding nothing.
pub fn enter_in_place<'s, P: StatePolicy>(
    slot: &'s mut core::mem::MaybeUninit<Engine<P>>,
    init: impl FnOnce(&mut core::mem::MaybeUninit<P>) -> Result<&mut P, StateRefusal>,
    saved: &SavedState,
    clock: SceClock,
    wall_now_ms: u64,
) -> Result<&'s mut Engine<P>, StateRefusal> {
    let judged = judge_session::<P>(saved)?;
    let engine = Engine::new_in_place_with::<StateRefusal>(slot, |policy| {
        let policy = init(policy)?;
        // The session carries on under the id it was saved with, and its root's
        // incarnation, none for a tree saved before format 5 (docs/adr/0150,
        // D6); a format-1 state holds neither, and the machine keeps the
        // identity it was created with.
        if let Some(id) = saved.bound_session_id() {
            policy.bind_session_id(id);
            policy.bind_incarnation(saved.incarnation);
        }
        Ok(policy)
    })?;
    match stand(engine, judged, saved, clock, wall_now_ms) {
        Ok(()) => Ok(engine),
        Err(refusal) => {
            // SAFETY: `engine` is the slot's value, which `new_in_place_with`
            // wrote and which nothing else refers to; dropped here, the slot
            // holds nothing, which is what a refusal hands back.
            unsafe { core::ptr::drop_in_place(engine) };
            Err(refusal)
        }
    }
}

/// What [`enter_in_place`] does to the engine it built: the clock, the
/// configuration, the queue, the waiting sends, the host-run invocations, the
/// counts and the children, in that order.
fn stand<P: StatePolicy>(
    engine: &mut Engine<P>,
    judged: Judged<'_, P>,
    saved: &SavedState,
    clock: SceClock,
    wall_now_ms: u64,
) -> Result<(), StateRefusal> {
    engine.set_clock(clock);
    engine
        .enter_at(&judged.configuration, judged.current)
        .map_err(|rejection| StateRefusal::new(describe::<P>(&rejection)))?;
    for queued in judged.external {
        engine.raise_external_with_meta(queued);
    }
    // docs/adr/0111, D1: no instance outlives the process that saved it, so
    // each one open at the save is closed, behind what the queue holds.
    engine.restore_links(&saved.links);
    arm_pending(engine, judged.pending, wall_now_ms);
    rearm_host_invokes(engine, &saved.host_invokes, wall_now_ms);
    engine.set_host_invoke_starts(&saved.host_invoke_starts);
    engine.set_next_host_invoke_token(saved.host_invoke_token);
    engine.set_auto_send_seq(saved.auto_send_seq);
    match &saved.invokes {
        // Last, so what a child sends as it starts stands behind what was
        // already waiting: the saved machine's queue was ahead of it.
        SavedInvokes::Restarted(_) => engine.restart_invokes(&judged.restarts),
        SavedInvokes::Resumed(children) => engine.resume_children(children, wall_now_ms)?,
    }
    Ok(())
}

/// A saved session read against the document of `P`, before anything is built.
struct Judged<'s, P: StatePolicy> {
    configuration: Vec<P::State>,
    current: P::State,
    external: Vec<EventWithMetadata<P::Event, P::Payload>>,
    pending: Vec<ReadSend<'s, P::Event>>,
    /// The `<invoke>`s a format-1 state lists, each to be started again.
    restarts: Vec<&'s str>,
}

/// Refuse `saved` unless it can be a state of the document of `P`, building
/// nothing (docs/adr/0045, section 3, step 1): its configuration, its queue,
/// its waiting sends, its running and host-run invocations, its count of
/// starts, and each running child's session against the document that child
/// runs ([`StatePolicy::judge_child`]), to any depth.
///
/// The shape, the revisions, the history and the variables are the generated
/// machine's to judge, before this ([`upgrade`], [`restore_history`]); a
/// generated `<Machine>Persist::judge` does both, and is what a parent's judge
/// of a tree calls for each child it holds.
pub fn judge<P: StatePolicy>(saved: &SavedState) -> Result<(), StateRefusal> {
    judge_session::<P>(saved).map(|_| ())
}

/// [`judge`], keeping what it read for [`enter`] to build from.
fn judge_session<P: StatePolicy>(saved: &SavedState) -> Result<Judged<'_, P>, StateRefusal> {
    let state = |id: &str| {
        P::get_state_from_name(id)
            .ok_or_else(|| StateRefusal::new(format!("the document has no state '{id}'")))
    };
    let configuration = saved
        .configuration
        .iter()
        .map(|id| state(id))
        .collect::<Result<Vec<P::State>, _>>()?;
    let current = state(&saved.current)?;
    crate::helpers::configuration::validate::<P>(&configuration, current)
        .map_err(|rejection| StateRefusal::new(describe::<P>(&rejection)))?;
    // Every queued event is read before anything is entered, so one this
    // document cannot name refuses the restore rather than half of the queue.
    let external = saved
        .external
        .iter()
        .enumerate()
        .map(|(i, e)| {
            // The name a queued event arrived under (§scxml-5.10): the document's
            // own event for it, or the one it extends (§scxml-3.12.1).
            let event = P::resolve_event_by_name(&e.name).ok_or_else(|| {
                StateRefusal::new(format!(
                    "external[{i}] is '{}', which the document does not name",
                    e.name
                ))
            })?;
            let event_type = EventType::from_name(&e.event_type).ok_or_else(|| {
                StateRefusal::new(format!(
                    "external[{i}] has the type '{}', which is not an event type",
                    e.event_type
                ))
            })?;
            let mut queued = EventWithMetadata::<P::Event, P::Payload>::new(event);
            if P::get_event_name(event) != e.name {
                queued.metadata.name = e.name.clone();
            }
            queued.metadata.data = e.data.clone();
            queued.metadata.event_type = event_type;
            queued.metadata.send_id = e.send_id.clone();
            // docs/adr/0090, section 7: the pair and the sender as the text held
            // them, a format-2 origin already read as its pair.
            queued.metadata.origin = e.origin.clone();
            queued.metadata.sender = e.sender.clone();
            queued.metadata.invoke_id = e.invoke_id.clone();
            queued.metadata.host_invoke_token = e.host_invoke_token;
            Ok(queued)
        })
        .collect::<Result<Vec<_>, StateRefusal>>()?;
    // A link's table is one the document imports, with as many entries.
    crate::link_table::judge_saved_links(P::LINK_KINDS, &saved.links).map_err(StateRefusal::new)?;
    // A machine whose document has no delayed send keeps no queue for one
    // (`StatePolicy::Scheduler`), so a waiting send is not a state it could
    // have been in, and arming it would have nowhere to go.
    if !saved.pending.is_empty() && !<P::Scheduler as SchedulerOps>::KEEPS_DELAYED_SENDS {
        return Err(StateRefusal::new(
            "pending[0] is a delayed send, and this machine keeps no delayed-send queue: its \
             document has no delayed send",
        ));
    }
    // The same for a waiting send: an event this document does not name refuses
    // the restore, not the sends before it.
    let pending = saved
        .pending
        .iter()
        .enumerate()
        .map(|(i, send)| ReadSend::<P::Event>::read::<P>(send, i))
        .collect::<Result<Vec<_>, StateRefusal>>()?;
    // The same for a running invocation: one the document does not have, one
    // whose state the saved configuration does not stand in, or one named
    // twice would be a child the saved machine could not have had.
    let ids = saved.invokes.ids();
    for (i, id) in ids.iter().enumerate() {
        let owner = P::invoke_owner(id).ok_or_else(|| {
            StateRefusal::new(format!(
                "invokes[{i}] is '{id}', which the document does not invoke"
            ))
        })?;
        if !configuration.contains(&owner) {
            return Err(StateRefusal::new(format!(
                "invokes[{i}] is '{id}', whose state the saved configuration does not stand in"
            )));
        }
        if ids[..i].contains(id) {
            return Err(StateRefusal::new(format!(
                "invokes[{i}] is '{id}', which an earlier entry already names"
            )));
        }
    }
    // A count of starts names an `<invoke>` of the document.
    for (id, _) in &saved.invoke_starts {
        if P::invoke_owner(id).is_none() {
            return Err(StateRefusal::new(format!(
                "invokestarts counts '{id}', which the document does not invoke"
            )));
        }
    }
    let restarts: Vec<&str> = match &saved.invokes {
        SavedInvokes::Restarted(ids) => ids.iter().map(String::as_str).collect(),
        SavedInvokes::Resumed(children) => {
            for (i, child) in children.iter().enumerate() {
                judge_child_entry::<P>(saved, child, i)?;
            }
            Vec::new()
        }
    };
    // And for a host-run one, by the `(type, id)` the document declares: one it
    // does not have, one whose state the saved configuration does not stand in,
    // or one named twice is a run the saved machine could not have had.
    for (i, host) in saved.host_invokes.iter().enumerate() {
        // A deadline waits in the delayed-send queue, which a machine whose
        // document names no deadline does not keep.
        if host.due.is_some() && !<P::Scheduler as SchedulerOps>::KEEPS_DELAYED_SENDS {
            return Err(StateRefusal::new(format!(
                "hostinvokes[{i}] has a deadline, and this machine keeps no delayed-send \
                 queue: its document names no deadline"
            )));
        }
        let (processor_type, id) = (host.processor_type.as_str(), host.invoke_id.as_str());
        let owner = P::host_invoke_owner(processor_type, id).ok_or_else(|| {
            StateRefusal::new(format!(
                "hostinvokes[{i}] is '{id}' of type '{processor_type}', which the document \
                 does not have a host invoker run"
            ))
        })?;
        if !configuration.contains(&owner) {
            return Err(StateRefusal::new(format!(
                "hostinvokes[{i}] is '{id}', whose state the saved configuration does not \
                 stand in"
            )));
        }
        if saved.host_invokes[..i]
            .iter()
            .any(|earlier| earlier.processor_type == processor_type && earlier.invoke_id == id)
        {
            return Err(StateRefusal::new(format!(
                "hostinvokes[{i}] is '{id}', which an earlier entry already names"
            )));
        }
        // docs/adr/0107, D4: a running invocation is the latest start of its
        // `<invoke>`, since a state re-entered cancels the earlier one first.
        let count = saved.host_invoke_start(id);
        if host.start != count {
            return Err(StateRefusal::new(format!(
                "hostinvokes[{i}] is start {} of '{id}', and the session counts {count} \
                 starts of it: a state re-entered cancels the earlier start before it makes \
                 the next one",
                host.start
            )));
        }
    }
    // docs/adr/0132, after every entry is judged on its own, so a refusal names
    // the entry at fault before it is counted: the delayed sends and the host-run deadlines a saved state
    // lists wait in one queue, and the generator proved how many of them the
    // document can leave waiting at once. A state that lists more is not one the
    // saved machine could have been in.
    if let Some(bound) = P::SCHEDULER_BOUND {
        let waiting = saved.pending.len()
            + saved
                .host_invokes
                .iter()
                .filter(|host| host.due.is_some())
                .count();
        if waiting > bound {
            return Err(StateRefusal::new(format!(
                "pending and hostinvokes list {waiting} delayed event(s) waiting, and this \
                 machine's document leaves at most {bound} waiting at once"
            )));
        }
    }
    // A count of host-run starts names an `<invoke>` the document hands a host.
    for (id, _) in &saved.host_invoke_starts {
        if !P::HOST_INVOKE_IDS.contains(&id.as_str()) {
            return Err(StateRefusal::new(format!(
                "hostinvokestarts counts '{id}', which the document does not have a host \
                 invoker run"
            )));
        }
    }
    Ok(Judged {
        configuration,
        current,
        external,
        pending,
        restarts,
    })
}

/// Refuse `child`, the `index`th running child of the session of a tree
/// `parent`, unless it is the child that session could be running
/// (docs/adr/0045, section 3, step 1): its start is the count the session holds
/// for its `<invoke>`, its session id is the session's and the id it was
/// started under, and its own session is a state of the document it names
/// ([`StatePolicy::judge_child`]).
fn judge_child_entry<P: StatePolicy>(
    parent: &SavedState,
    child: &SavedChild,
    index: usize,
) -> Result<(), StateRefusal> {
    let what = format!("invokes[{index}]");
    let count = parent.invoke_start(&child.id);
    if child.start != count {
        return Err(StateRefusal::new(format!(
            "{what} is start {} of '{}', and the session counts {count} starts of it: a state \
             re-entered cancels the earlier child before it starts the next one",
            child.start, child.id
        )));
    }
    let derived = format!("{}.{}", parent.session_id, child.invoke_id);
    if child.session.session_id != derived {
        return Err(StateRefusal::new(format!(
            "{what}.session's id is '{}', and a child of '{}' started under '{}' is '{derived}'",
            child.session.session_id, parent.session_id, child.invoke_id
        )));
    }
    // docs/adr/0150, D6: a child is of its root's incarnation, and the text
    // holds it once, so a tree whose child holds another could not be written.
    if child.session.incarnation != parent.incarnation {
        return Err(StateRefusal::new(format!(
            "{what}.session holds another incarnation than the session that started it, and \
             every session of a tree holds its root's"
        )));
    }
    P::judge_child(child).map_err(|refusal| refusal.within(&format!("{what}.session")))
}

/// Re-arm each of `host_invokes` on `engine`, in the order a saved state lists
/// them. None starts here: the host registers its invokers on the engine this
/// restore returns, so each starts at the top of the first macrostep it drives
/// (`EngineState::start_restored_host_invokes`). A deadline comes due
/// `due - wall_now_ms` after now on the engine's own clock; one already due
/// ends the invocation without a start.
fn rearm_host_invokes<P: StatePolicy>(
    engine: &mut Engine<P>,
    host_invokes: &[SavedHostInvoke],
    wall_now_ms: u64,
) {
    use crate::engine::RestoredDeadline;

    let now = engine.now_us();
    for host in host_invokes {
        let deadline = match host.due {
            None => RestoredDeadline::None,
            Some(due) if due <= wall_now_ms => RestoredDeadline::Passed,
            Some(due) => RestoredDeadline::At(engine_due(due, now, wall_now_ms)),
        };
        engine.rearm_host_invoke(
            crate::HostInvokeRequest {
                processor_type: host.processor_type.clone(),
                invoke_id: host.invoke_id.clone(),
                src: host.src.clone(),
                params: host.params.iter().cloned().collect(),
                event_data: host.data.clone(),
                content: host.content.clone(),
                token: 0,
                // docs/adr/0107, D4: the start it repeats, not a new one.
                start: host.start,
                restarted: true,
                // The engine names the session, and its root's incarnation, as
                // the invocation starts again.
                // docs/adr/0116, D7: a saved state holds no person, and a save
                // refuses while an invocation started for one runs.
                session_id: String::new(),
                incarnation: None,
                // What was left of the deadline the invocation had, which the
                // host may wait within (docs/adr/0150, D6); one that came due
                // while the machine was away starts nothing.
                deadline_ms: host.due.map(|due| due.saturating_sub(wall_now_ms)),
                // docs/adr/0243, D6: named again by the entry the session took
                // last, which the host keeps beside the saved state.
                carried: None,
            },
            deadline,
        );
    }
}

/// A waiting send read against the document: the event it names, resolved, so a
/// restore that cannot resolve one refuses before it arms any.
enum ReadSend<'s, E> {
    Raise {
        due: u64,
        event: E,
        data: &'s str,
        send_id: &'s str,
        sender: &'s str,
    },
    Internal {
        due: u64,
        event: E,
        data: &'s str,
        send_id: &'s str,
    },
    Host {
        due: u64,
        host: &'s SavedHostSend,
    },
    /// An event for the parent or a child, which resolves its name itself.
    Routed {
        due: u64,
        route: crate::ScheduledRoute,
        data: &'s str,
        send_id: &'s str,
        sender: &'s str,
    },
}

impl<'s, E> ReadSend<'s, E> {
    /// `send`, the `index`th of a saved state's `pending`, with its event
    /// looked up in the document of `P`.
    fn read<P: StatePolicy<Event = E>>(
        send: &'s SavedSend,
        index: usize,
    ) -> Result<Self, StateRefusal> {
        let event_of = |name: &str| {
            P::get_event_from_name(name).ok_or_else(|| {
                StateRefusal::new(format!(
                    "pending[{index}] is '{name}', which the document does not name"
                ))
            })
        };
        let due = send.due;
        Ok(match &send.act {
            SavedAct::Raise {
                event,
                data,
                send_id,
                sender,
            } => Self::Raise {
                due,
                event: event_of(event)?,
                data,
                send_id,
                sender,
            },
            SavedAct::Internal {
                event,
                data,
                send_id,
            } => Self::Internal {
                due,
                event: event_of(event)?,
                data,
                send_id,
            },
            SavedAct::Host(host) => Self::Host { due, host },
            SavedAct::Parent {
                event,
                data,
                send_id,
                sender,
            } => Self::Routed {
                due,
                route: crate::ScheduledRoute::Parent {
                    event_name: event.clone(),
                },
                data,
                send_id,
                sender,
            },
            // The child is named by the `<invoke>` the target names, which must
            // be one of the document's: a send to any other is one the save
            // would have been refused for.
            SavedAct::Child {
                invoke_id,
                event,
                data,
                send_id,
                sender,
            } => {
                if P::invoke_owner(invoke_id).is_none() {
                    return Err(StateRefusal::new(format!(
                        "pending[{index}] is a send to the child '{invoke_id}', which the \
                         document does not invoke"
                    )));
                }
                Self::Routed {
                    due,
                    route: crate::ScheduledRoute::Invocation {
                        invoke_id: invoke_id.clone(),
                        event_name: event.clone(),
                    },
                    data,
                    send_id,
                    sender,
                }
            }
        })
    }
}

/// Arm each of `pending`, already read, in the order a saved state lists them:
/// each comes due `due - wall_now_ms` after the engine's now, and one that came
/// due while the machine was away comes due now. Entries due at the same
/// moment are armed in order and the scheduler delivers those in the order they
/// were armed, which is how the saved machine would have.
///
/// A send that delivers an event to a session is armed with the sender it was
/// saved with (docs/adr/0090, section 7). A format-1 text stored none, since
/// it held no session id, and such a send is this session's own: it is armed
/// with this session's id, the sender a send it makes now carries. A send to
/// the internal queue is armed with none, since its event is an internal event.
fn arm_pending<P: StatePolicy>(
    engine: &mut Engine<P>,
    pending: Vec<ReadSend<'_, P::Event>>,
    wall_now_ms: u64,
) {
    use crate::ScheduledRoute;

    let own = engine.policy().own_session_id().to_string();
    let sender_of = |sender: &str| {
        if sender.is_empty() {
            own.clone()
        } else {
            sender.to_string()
        }
    };
    let now = engine.now_us();
    let ready_at = |due: u64| engine_due(due, now, wall_now_ms);
    for read in pending {
        match read {
            ReadSend::Raise {
                due,
                event,
                data,
                send_id,
                sender,
            } => {
                engine.scheduler.schedule_event_at(
                    P::event_id(event),
                    ready_at(due),
                    send_id,
                    data,
                    &sender_of(sender),
                );
            }
            ReadSend::Internal {
                due,
                event,
                data,
                send_id,
            } => {
                engine.scheduler.schedule_routed_at(
                    Some(P::event_id(event)),
                    ready_at(due),
                    send_id,
                    data,
                    "",
                    ScheduledRoute::InternalQueue,
                );
            }
            ReadSend::Host { due, host } => {
                let request = crate::HostSendRequest {
                    processor_type: host.processor_type.clone(),
                    event_name: host.event.clone(),
                    target: host.target.clone(),
                    content: host.content.clone(),
                    params: host.params.iter().cloned().collect(),
                    send_id: host.send_id.clone(),
                    event_data: host.data.clone(),
                    invoke_id: host.invoke_id.clone(),
                    // A send that carries a value has no delay, so none is saved.
                    value: None,
                };
                engine
                    .scheduler
                    .schedule_host_send_at(request, ready_at(due), &host.send_id);
            }
            ReadSend::Routed {
                due,
                route,
                data,
                send_id,
                sender,
            } => {
                engine.scheduler.schedule_routed_at(
                    None,
                    ready_at(due),
                    send_id,
                    data,
                    &sender_of(sender),
                    route,
                );
            }
        }
    }
}

/// A configuration refusal in the document's own vocabulary, which is the
/// one the saved state names its states in.
fn describe<P: StatePolicy>(rejection: &ConfigurationRejection<P::State>) -> String {
    let name = |s: P::State| P::get_state_name(s);
    match *rejection {
        ConfigurationRejection::Empty => "the saved configuration is empty".to_string(),
        ConfigurationRejection::Duplicate { state } => {
            format!("the saved configuration names '{}' twice", name(state))
        }
        ConfigurationRejection::AncestorMissing { state, parent } => format!(
            "the saved configuration holds '{}' without its parent '{}'",
            name(state),
            name(parent)
        ),
        ConfigurationRejection::RootCount { found } => {
            format!("the saved configuration has {found} roots, and one is a configuration")
        }
        ConfigurationRejection::CompoundChildCount { parent, found } => format!(
            "the saved configuration holds {found} children of '{}', and a compound state \
             has one active",
            name(parent)
        ),
        ConfigurationRejection::ParallelRegionMissing { parallel, region } => format!(
            "the saved configuration holds '{}' without its region '{}'",
            name(parallel),
            name(region)
        ),
        ConfigurationRejection::ParallelChildCount {
            parallel,
            found,
            regions,
        } => format!(
            "the saved configuration holds {found} children of '{}', which has {regions} \
             regions",
            name(parallel)
        ),
        ConfigurationRejection::AtomicHasChildren { state } => format!(
            "the saved configuration gives the atomic state '{}' children",
            name(state)
        ),
        ConfigurationRejection::CurrentNotActive { current } => format!(
            "the saved current state '{}' is not in the saved configuration",
            name(current)
        ),
        ConfigurationRejection::CurrentNotAtomic { current } => {
            format!("the saved current state '{}' is not atomic", name(current))
        }
        ConfigurationRejection::ScriptSessionUnavailable(ref failure) => failure.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deadline the engine holds to its microsecond is saved as the wall's
    /// millisecond at or after it, never before, and read back as that many
    /// whole milliseconds after the restoring engine's now.
    #[test]
    fn a_wait_below_a_millisecond_is_saved_as_the_next_whole_one() {
        // 2_300us left, the wall at 1_000ms: due at 1_003ms, not 1_002ms.
        assert_eq!(wall_due(5_300, 3_000, 1_000), 1_003);
        // A whole number of milliseconds is written as it is.
        assert_eq!(wall_due(5_000, 3_000, 1_000), 1_002);
        // An entry already due is due at the wall's now.
        assert_eq!(wall_due(2_000, 3_000, 1_000), 1_000);
        // Read back on an engine at 40us whose wall reads 1_001ms: 2ms on.
        assert_eq!(engine_due(1_003, 40, 1_001), 2_040);
        // One that came due while the machine was away is due now.
        assert_eq!(engine_due(999, 40, 1_001), 40);
    }

    /// The saved list of the numbers `items`.
    fn numbers(items: &[u8]) -> Value {
        Value::Array(items.iter().map(SavedValue::to_saved).collect())
    }

    /// docs/adr/0175, D4: a saved list read into the list that stands is emptied
    /// and given each element, reads what `from_saved` reads and refuses what it
    /// refuses; a list's judge refuses the same and keeps nothing.
    #[test]
    fn a_saved_list_is_read_into_the_list_that_stands_and_judged_as_it_is_read() {
        type List = crate::BoundedList<u8, 2, crate::portable::Inline>;
        let mut held = List::from_slice(&[9]).expect("one element fits");
        assert_eq!(held.read_into(&numbers(&[1, 2]), "items"), Ok(()));
        assert_eq!(held.as_slice(), &[1, 2]);
        for refused in [numbers(&[1, 2, 3]), Value::Bool(true)] {
            let by_value = List::from_saved(&refused, "items").err();
            assert!(by_value.is_some());
            assert_eq!(held.read_into(&refused, "items").err(), by_value);
            assert_eq!(List::judge_saved(&refused, "items").err(), by_value);
        }
        assert_eq!(List::judge_saved(&numbers(&[4]), "items"), Ok(()));
        // An element that is no number is refused by the judge as by the read.
        let bad = Value::Array(vec![Value::Text("x".to_string())]);
        assert_eq!(
            List::judge_saved(&bad, "items").err(),
            List::from_saved(&bad, "items").err()
        );
    }

    /// An optional value is read into the present one that stands, and an absent
    /// one is written absent.
    #[test]
    fn an_optional_value_is_read_into_the_one_that_stands() {
        let mut held: Option<crate::BoundedList<u8, 2, crate::portable::Inline>> = None;
        assert_eq!(held.read_into(&numbers(&[3]), "maybe"), Ok(()));
        assert_eq!(
            held.as_ref().map(|list| list.as_slice().to_vec()),
            Some(vec![3])
        );
        assert_eq!(held.read_into(&numbers(&[5, 6]), "maybe"), Ok(()));
        assert_eq!(
            held.as_ref().map(|list| list.as_slice().to_vec()),
            Some(vec![5, 6])
        );
        assert_eq!(held.read_into(&Value::Null, "maybe"), Ok(()));
        assert!(held.is_none());
        assert_eq!(Option::<u8>::judge_saved(&Value::Null, "maybe"), Ok(()));
    }

    /// A list of a type that states a lower count (docs/adr/0086, section 15)
    /// is read back held to both its counts before an element is read, so a
    /// restore refuses a list a machine never holds, in the words a delivery's
    /// reader uses; an element is read by the reader it is handed, so a list
    /// inside a list is held to its own lower count, named by its index.
    #[test]
    fn a_saved_list_is_held_to_its_lower_count_and_its_bound() {
        let read = |value: &Value| {
            bounded_within::<u8, 2, crate::portable::Heap>(value, "items", 1, u8::from_saved)
        };
        assert_eq!(
            read(&numbers(&[1, 2])).map(|list| list.as_slice().to_vec()),
            Ok(vec![1, 2])
        );
        assert_eq!(
            read(&numbers(&[])).err(),
            Some(StateRefusal::new(
                "'items' holds 0 elements, fewer than the 1 its type declares"
            ))
        );
        assert_eq!(
            read(&numbers(&[1, 2, 3])).err(),
            Some(StateRefusal::new(
                "'items' holds 3 elements, past the 2 it is bounded by"
            ))
        );
        // The count is judged before the element that is no number is read.
        assert_eq!(
            bounded_within::<u8, 3, crate::portable::Heap>(
                &Value::Array(vec![Value::Text("x".to_string())]),
                "items",
                2,
                u8::from_saved
            )
            .err(),
            Some(StateRefusal::new(
                "'items' holds 1 elements, fewer than the 2 its type declares"
            ))
        );
        let grid = Value::Array(vec![numbers(&[1]), numbers(&[])]);
        assert_eq!(
            bounded_within::<
                crate::BoundedList<u8, 2, crate::portable::Heap>,
                3,
                crate::portable::Heap,
            >(&grid, "grid", 0, |item, what| {
                bounded_within::<u8, 2, crate::portable::Heap>(item, what, 1, u8::from_saved)
            })
            .err(),
            Some(StateRefusal::new(
                "'grid[1]' holds 0 elements, fewer than the 1 its type declares"
            ))
        );
        // A list that states no lower count reads the empty list, as it did.
        assert_eq!(
            bounded::<u8, 2, crate::portable::Heap>(&numbers(&[]), "items")
                .map(|list| list.as_slice().len()),
            Ok(0)
        );
    }

    /// A union is saved as one object, its tag first and the case's fields
    /// after it (docs/adr/0092, section 6.1 item 7), an empty case as its tag
    /// alone; the tag is read back by its key, and a value with no tag, a tag
    /// that is no text, and `null` are each refused naming the variable.
    #[test]
    fn a_union_is_saved_as_its_tag_beside_its_case() {
        let circle = union_to_saved(
            "kind",
            "circle",
            Some(Value::Object(vec![("radius".to_string(), 3u16.to_saved())])),
        );
        assert_eq!(
            circle,
            Value::Object(vec![
                ("kind".to_string(), Value::Text("circle".to_string())),
                ("radius".to_string(), Value::Number("3".to_string())),
            ])
        );
        assert_eq!(
            union_to_saved("kind", "dot", None),
            Value::Object(vec![("kind".to_string(), Value::Text("dot".to_string()))])
        );
        assert_eq!(union_tag(&circle, "shape", "kind").unwrap(), "circle");
        let untagged = Value::Object(vec![("radius".to_string(), 3u16.to_saved())]);
        assert_eq!(
            union_tag(&untagged, "shape", "kind").unwrap_err().reason(),
            "'shape' has no field 'kind'"
        );
        let numbered = Value::Object(vec![("kind".to_string(), 1u8.to_saved())]);
        assert_eq!(
            union_tag(&numbered, "shape", "kind").unwrap_err().reason(),
            "'shape.kind' is not a text"
        );
        assert_eq!(
            union_tag(&Value::Null, "shape", "kind")
                .unwrap_err()
                .reason(),
            "'shape' is absent (null), and its type is not optional"
        );
    }

    #[test]
    fn a_saved_state_is_read_back_as_it_was_written() {
        let state = SavedState {
            shape: "abc".to_string(),
            configuration: vec!["counting".to_string()],
            current: "counting".to_string(),
            variables: vec![
                ("count".to_string(), 5u32.to_saved()),
                ("big".to_string(), u64::MAX.to_saved()),
                ("picked".to_string(), vec![3u8, 1].to_saved()),
            ],
            history: vec![
                ("mode".to_string(), vec!["slow".to_string()]),
                ("zone".to_string(), vec!["a".to_string(), "b".to_string()]),
            ],
            pending: vec![
                SavedSend {
                    due: 1_700_000_005_000,
                    act: SavedAct::Raise {
                        event: "timeout".to_string(),
                        data: String::new(),
                        send_id: "timer".to_string(),
                        sender: "s1".to_string(),
                    },
                },
                SavedSend {
                    due: 1_700_000_006_000,
                    act: SavedAct::Internal {
                        event: "inner".to_string(),
                        data: "{\"n\":2}".to_string(),
                        send_id: "__send_1".to_string(),
                    },
                },
                SavedSend {
                    due: i64::MAX as u64,
                    act: SavedAct::Host(SavedHostSend {
                        processor_type: "BasicHTTP".to_string(),
                        event: "notify".to_string(),
                        target: "http://host/x".to_string(),
                        content: String::new(),
                        params: vec![
                            ("a".to_string(), vec!["1".to_string(), "2".to_string()]),
                            ("b".to_string(), vec![]),
                        ],
                        send_id: "__send_2".to_string(),
                        data: "{\"a\":[\"1\",\"2\"]}".to_string(),
                        invoke_id: String::new(),
                    }),
                },
            ],
            invokes: SavedInvokes::Restarted(vec!["worker".to_string(), "spare".to_string()]),
            session_id: String::new(),
            incarnation: None,
            invoke_starts: Vec::new(),
            // Format 1 holds no start number: each invocation is read as the
            // first start of its `<invoke>`, and counted so.
            host_invokes: vec![
                SavedHostInvoke {
                    processor_type: "x-host".to_string(),
                    invoke_id: "h".to_string(),
                    start: 1,
                    src: "job://1".to_string(),
                    params: vec![
                        ("a".to_string(), vec!["1".to_string(), "2".to_string()]),
                        ("b".to_string(), vec![]),
                    ],
                    data: "{\"a\":[1,2]}".to_string(),
                    content: "body".to_string(),
                    due: Some(i64::MAX as u64),
                },
                SavedHostInvoke {
                    processor_type: "x-host".to_string(),
                    invoke_id: "no_deadline".to_string(),
                    start: 1,
                    due: None,
                    ..SavedHostInvoke::default()
                },
            ],
            host_invoke_starts: vec![("h".to_string(), 1), ("no_deadline".to_string(), 1)],
            host_invoke_token: i64::MAX as u64,
            auto_send_seq: 41,
            external: vec![
                SavedEvent {
                    name: "tick".to_string(),
                    data: "{\"n\":1}".to_string(),
                    event_type: "external".to_string(),
                    ..SavedEvent::default()
                },
                SavedEvent {
                    name: "done.invoke.h".to_string(),
                    event_type: "external".to_string(),
                    invoke_id: "h".to_string(),
                    host_invoke_token: Some(7),
                    ..SavedEvent::default()
                },
                // Format 1 stores a session's send as the sender's id, and a
                // host's pair as its address and processor (docs/adr/0090,
                // section 7): each is read back as the pair it was.
                SavedEvent {
                    name: "answer".to_string(),
                    event_type: "external".to_string(),
                    origin: Some(scxml_origin("s1")),
                    sender: "s1".to_string(),
                    ..SavedEvent::default()
                },
                SavedEvent {
                    name: "rest".to_string(),
                    event_type: "external".to_string(),
                    origin: Some(EventOrigin::new("x-sce-host", "motor")),
                    ..SavedEvent::default()
                },
            ],
            links: vec![
                (
                    "dialed".to_string(),
                    vec![
                        crate::link_table::LinkEntry {
                            generation: u64::MAX - 1,
                            open: true,
                        },
                        crate::link_table::LinkEntry::EMPTY,
                    ],
                ),
                ("datagram".to_string(), Vec::new()),
            ],
            revisions: vec![(
                "reading.taken".to_string(),
                SavedRevision {
                    revision: 3,
                    fields: "0".repeat(64),
                },
            )],
            features: Some(vec!["session-unicast".to_string(), "tls".to_string()]),
        };
        let text = state.to_json();
        assert!(text.starts_with(r#"{"format":1,"#), "{text}");
        assert!(
            !text.contains(r#""start""#) && !text.contains("hostinvokestarts"),
            "format 1 holds no start number: {text}"
        );
        assert!(
            text.contains(r#""sendid":"timer","origin":"s1"}"#),
            "a format-1 waiting send stores its sender's id: {text}"
        );
        assert!(
            text.contains(r#""sendid":"__send_1","origin":""}"#),
            "an internal send stores none: {text}"
        );
        assert!(
            text.contains(
                r#""origin":"s1","origintype":"http://www.w3.org/TR/scxml/#SCXMLEventProcessor""#
            ),
            "{text}"
        );
        assert!(
            text.contains(r#""origin":"motor","origintype":"x-sce-host""#),
            "{text}"
        );
        assert!(
            text.contains(
                r#""links":{"dialed":[{"generation":"18446744073709551614","open":true},{"generation":"0","open":false}],"datagram":[]}"#
            ),
            "a link's table is written by alias, each generation as its digits: {text}"
        );
        let back = SavedState::from_json(&text).expect("reads");
        assert_eq!(back, state);
        // A machine that imports no link writes no table, and its text is the
        // one it was before links had tables.
        let unlinked = SavedState {
            links: Vec::new(),
            ..state.clone()
        };
        assert!(
            !unlinked.to_json().contains("links"),
            "{}",
            unlinked.to_json()
        );
        assert_eq!(SavedState::from_json(&unlinked.to_json()), Ok(unlinked));
        // A machine of no product line records no configuration, and its text
        // is the one it was before configurations were recorded.
        let plain = SavedState {
            features: None,
            ..state.clone()
        };
        assert!(!plain.to_json().contains("features"), "{}", plain.to_json());
        assert_eq!(SavedState::from_json(&plain.to_json()), Ok(plain));
        // With no revision past the first, the member is left out, and the text
        // is the one every state saved before schemas had revisions is.
        let first = SavedState {
            revisions: Vec::new(),
            ..state.clone()
        };
        assert!(
            !first.to_json().contains("revisions"),
            "{}",
            first.to_json()
        );
        assert_eq!(SavedState::from_json(&first.to_json()), Ok(first));
        assert_eq!(
            u64::from_saved(back.variable("big").unwrap(), "big"),
            Ok(u64::MAX)
        );
    }

    // ── a tree of sessions (format 2, docs/adr/0045) ──

    /// A session of shape `shape` and id `session_id` standing in `working`,
    /// running `children`, with nothing waiting.
    fn session(shape: char, session_id: &str, children: Vec<SavedChild>) -> SavedState {
        SavedState {
            shape: shape.to_string().repeat(64),
            configuration: vec!["working".to_string()],
            current: "working".to_string(),
            variables: vec![("completed".to_string(), 0u32.to_saved())],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(children),
            session_id: session_id.to_string(),
            incarnation: None,
            invoke_starts: Vec::new(),
            host_invokes: Vec::new(),
            host_invoke_starts: Vec::new(),
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        }
    }

    /// A restore judges the configuration a state was taken in before its
    /// shape, and names the features that differ (docs/adr/0057 §7).
    #[test]
    fn a_state_of_another_configuration_is_refused_by_the_features_that_differ() {
        let taken = |features: Option<&[&str]>| SavedState {
            features: features.map(|f| f.iter().map(|f| f.to_string()).collect()),
            ..session('a', "s", Vec::new())
        };
        let refused = |saved: SavedState, built: Option<&[&str]>| {
            check_features(&saved, built)
                .expect_err("refused")
                .reason()
                .to_string()
        };
        assert_eq!(check_features(&taken(None), None), Ok(()));
        assert_eq!(check_features(&taken(Some(&[])), Some(&[])), Ok(()));
        assert_eq!(
            check_features(&taken(Some(&["a", "b"])), Some(&["a", "b"])),
            Ok(())
        );
        assert_eq!(
            refused(taken(Some(&["a", "b"])), Some(&["a", "c"])),
            "the saved state was taken with the features [a, b] on, and this machine is built \
             with [a, c]: [b] on only where it was saved, [c] on only in this build"
        );
        assert_eq!(
            refused(taken(Some(&["a"])), Some(&[])),
            "the saved state was taken with the features [a] on, and this machine is built \
             with []: [a] on only where it was saved"
        );
        assert_eq!(
            refused(taken(None), Some(&["a"])),
            "the saved state records no features, and this machine is built with the \
             features [a] on"
        );
        assert_eq!(
            refused(taken(Some(&[])), None),
            "the saved state was taken with the features [] on, and this machine is built \
             from a document of no feature model"
        );
        // Judged before the shape: a state of another build is refused for its
        // features even where its shape differs too.
        let shape = SavedShape {
            features: Some(&["a"]),
            ..LAYOUT_SHAPE
        };
        assert!(upgrade(&taken(Some(&["b"])), &shape)
            .expect_err("refused")
            .reason()
            .starts_with("the saved state was taken with the features [b] on"));
    }

    /// `features` is a set, written sorted: a text that repeats a feature or
    /// names them out of order is refused as it is read.
    #[test]
    fn the_features_of_a_saved_state_are_a_sorted_set() {
        let text = |features: &str| {
            format!(
                r#"{{"format":1,"shape":"s","configuration":["s"],"current":"s","variables":{{}},"history":{{}},"pending":[],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[],"features":{features}}}"#
            )
        };
        assert_eq!(
            SavedState::from_json(&text(r#"["a","b"]"#))
                .expect("reads")
                .features,
            Some(vec!["a".to_string(), "b".to_string()])
        );
        for unordered in [r#"["b","a"]"#, r#"["a","a"]"#] {
            assert!(
                SavedState::from_json(&text(unordered)).is_err(),
                "{unordered}"
            );
        }
        assert!(SavedState::from_json(&text(r#""a""#)).is_err());
    }

    /// The incarnation of [`tree`]'s root, and the text a saved state writes it as.
    const TREE_INCARNATION: [u8; 16] = [0x5a; 16];
    const TREE_INCARNATION_TEXT: &str = "5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a";

    /// A root of incarnation [`TREE_INCARNATION`] running a child that runs a
    /// grandchild, with a send waiting each way across the first link.
    fn tree() -> SavedState {
        let grandchild = session('c', "planner-1.worker.busy.1.helper", Vec::new());
        let mut child = session(
            'b',
            "planner-1.worker",
            vec![SavedChild {
                id: "helper".to_string(),
                start: 1,
                invoke_id: "busy.1.helper".to_string(),
                document: "static_hybrid_holder".to_string(),
                session: grandchild,
            }],
        );
        child.invoke_starts = vec![("helper".to_string(), 1)];
        child.pending = vec![SavedSend {
            due: 1_700_000_005_000,
            act: SavedAct::Parent {
                event: "progress".to_string(),
                data: "{\"n\":1}".to_string(),
                send_id: "report".to_string(),
                sender: "planner-1.worker".to_string(),
            },
        }];
        // The parent's event, which no processor stamped.
        child.external = vec![SavedEvent {
            name: "swap".to_string(),
            event_type: "external".to_string(),
            ..SavedEvent::default()
        }];
        let mut root = session(
            'a',
            "planner-1",
            vec![SavedChild {
                id: "worker".to_string(),
                start: 2,
                invoke_id: "worker".to_string(),
                document: "static_invoke_child".to_string(),
                session: child,
            }],
        );
        root.hold_incarnation(Some(TREE_INCARNATION));
        root.invoke_starts = vec![("worker".to_string(), 2)];
        root.pending = vec![SavedSend {
            due: 1_700_000_006_000,
            act: SavedAct::Child {
                invoke_id: "worker".to_string(),
                event: "nudge".to_string(),
                data: String::new(),
                send_id: "poke".to_string(),
                sender: "planner-1".to_string(),
            },
        }];
        // The child's answer, which the SCXML processor delivered, and a host's
        // event, whose pair names no session.
        root.external = vec![
            SavedEvent {
                name: "answer".to_string(),
                event_type: "external".to_string(),
                origin: Some(scxml_origin("planner-1.worker")),
                sender: "planner-1.worker".to_string(),
                invoke_id: "worker".to_string(),
                ..SavedEvent::default()
            },
            SavedEvent {
                name: "rest".to_string(),
                event_type: "external".to_string(),
                origin: Some(EventOrigin::new("x-sce-host", "motor")),
                ..SavedEvent::default()
            },
        ];
        root
    }

    /// The earliest wait of a tree is the least of its own sends, its host-run
    /// invocations' deadlines and every child's, at any depth; a session that
    /// waits for nothing has none.
    #[test]
    fn the_earliest_due_of_a_tree_is_the_least_of_the_waits_of_its_sessions() {
        assert_eq!(session('a', "s", Vec::new()).earliest_due(), None);
        // The child's send comes due a second before the root's.
        let mut tree = tree();
        assert_eq!(tree.earliest_due(), Some(1_700_000_005_000));
        // A host-run invocation's deadline counts; one without a deadline does
        // not.
        tree.host_invokes = vec![
            SavedHostInvoke {
                due: None,
                ..SavedHostInvoke::default()
            },
            SavedHostInvoke {
                due: Some(1_700_000_004_000),
                ..SavedHostInvoke::default()
            },
        ];
        assert_eq!(tree.earliest_due(), Some(1_700_000_004_000));
        // A format-1 state holds nothing of its children.
        let restarted = SavedState {
            invokes: SavedInvokes::Restarted(vec!["worker".to_string()]),
            ..session('a', "", Vec::new())
        };
        assert_eq!(restarted.earliest_due(), None);
    }

    /// docs/adr/0243, D1: a call of a seam that runs is found in any session of
    /// the tree, and an invocation a host runs under a type of its own is none.
    /// Red if the children are left out: a parent whose child makes the call is
    /// then loaded only by an input.
    #[test]
    fn a_running_call_of_a_seam_is_found_at_any_depth_of_a_tree() {
        let running = |processor_type: &str| {
            vec![SavedHostInvoke {
                processor_type: processor_type.to_string(),
                ..SavedHostInvoke::default()
            }]
        };
        let mut tree = tree();
        assert!(!tree.runs_seam_calls());
        tree.host_invokes = running("x-sce-host");
        assert!(!tree.runs_seam_calls());
        let mut own = tree.clone();
        own.host_invokes = running(crate::SEAM_INVOKE_TYPE);
        assert!(own.runs_seam_calls());

        let SavedInvokes::Resumed(children) = &mut tree.invokes else {
            panic!("the tree runs a child");
        };
        let SavedInvokes::Resumed(grandchildren) = &mut children[0].session.invokes else {
            panic!("the child runs one");
        };
        grandchildren[0].session.host_invokes = running(crate::SEAM_INVOKE_TYPE);
        assert!(tree.runs_seam_calls());
    }

    /// docs/adr/0150, the amendment of 2026-12-27: a start of a host-run
    /// `<invoke>` is run again by a restore while the state holds that start
    /// running in the session that made it, at any depth, and by none once the
    /// state holds another start of it, or no child of that id. A format-1 state
    /// says nothing of its children's. Red if a start is matched by its
    /// `<invoke>` alone, whose ended starts' requests then stay while it runs
    /// again, or if a child's is not looked for, whose request is deleted while
    /// a restore still starts it.
    #[test]
    fn a_start_is_run_again_only_while_the_state_holds_it_running() {
        let running = |invoke: &str, start| {
            vec![SavedHostInvoke {
                invoke_id: invoke.to_string(),
                start,
                ..SavedHostInvoke::default()
            }]
        };
        let mut tree = tree();
        tree.host_invokes = running("post", 2);
        let root = tree.session_id.clone();
        assert!(tree.runs_host_invoke(&root, "post", 2));
        assert!(!tree.runs_host_invoke(&root, "post", 1), "an earlier start");
        assert!(!tree.runs_host_invoke(&root, "fetch", 2), "another invoke");

        let SavedInvokes::Resumed(children) = &mut tree.invokes else {
            panic!("the tree runs a child");
        };
        let SavedInvokes::Resumed(grandchildren) = &mut children[0].session.invokes else {
            panic!("the child runs one");
        };
        grandchildren[0].session.host_invokes = running("post", 1);
        let deepest = grandchildren[0].session.session_id.clone();
        assert!(tree.runs_host_invoke(&deepest, "post", 1));
        assert!(!tree.runs_host_invoke(&deepest, "post", 2));
        assert!(!tree.runs_host_invoke("a-child-that-ended", "post", 1));

        let restarted = SavedState {
            invokes: SavedInvokes::Restarted(vec!["worker".to_string()]),
            ..session('a', "s", Vec::new())
        };
        assert!(!restarted.runs_host_invoke("s", "post", 1));
        assert!(
            restarted.runs_host_invoke("s.worker", "post", 1),
            "not said"
        );
        let childless = session('a', "s", Vec::new());
        assert!(!childless.runs_host_invoke("s.worker", "post", 1));
    }

    /// `http://www.w3.org/TR/scxml/#SCXMLEventProcessor`, as a format-3 pair
    /// spells it.
    const SCXML: &str = "http://www.w3.org/TR/scxml/#SCXMLEventProcessor";

    #[test]
    fn a_tree_of_sessions_is_read_back_as_it_was_written() {
        let tree = tree();
        assert_eq!(tree.format(), FORMAT_5);
        let text = tree.to_json();
        // The format is stated once, at the root, and each session's id follows
        // its shape: the order every backend writes. The root's incarnation
        // follows its id, once: each child holds the root's (docs/adr/0150, D6).
        let prefix = format!(
            r#"{{"format":5,"shape":"{}","sessionid":"planner-1","incarnation":"{TREE_INCARNATION_TEXT}","#,
            "a".repeat(64)
        );
        assert!(text.starts_with(&prefix), "{text}");
        assert_eq!(text.matches(r#""format""#).count(), 1, "{text}");
        assert_eq!(text.matches(r#""incarnation""#).count(), 1, "{text}");
        assert!(text.contains(r#""invokestarts":{"worker":"2"}"#), "{text}");
        // docs/adr/0090, section 7, "Text form": the pair, processor first,
        // then the sender, in the place format 2's origin held; `null` for none.
        for record in [
            format!(
                r#"{{"due":"1700000006000","act":"child","invokeid":"worker","event":"nudge","data":"","sendid":"poke","origin":{{"processor":"{SCXML}","address":"sce://scxml/planner-1"}},"sender":"planner-1"}}"#
            ),
            format!(
                r#"{{"due":"1700000005000","act":"parent","event":"progress","data":"{{\"n\":1}}","sendid":"report","origin":{{"processor":"{SCXML}","address":"sce://scxml/planner-1.worker"}},"sender":"planner-1.worker"}}"#
            ),
            format!(
                r#"{{"name":"answer","data":"","type":"external","sendid":"","origin":{{"processor":"{SCXML}","address":"sce://scxml/planner-1.worker"}},"sender":"planner-1.worker","invokeid":"worker","hostinvoketoken":null}}"#
            ),
            r#"{"name":"rest","data":"","type":"external","sendid":"","origin":{"processor":"x-sce-host","address":"motor"},"sender":null,"invokeid":"","hostinvoketoken":null}"#.to_string(),
            r#"{"name":"swap","data":"","type":"external","sendid":"","origin":null,"sender":null,"invokeid":"","hostinvoketoken":null}"#.to_string(),
        ] {
            assert!(text.contains(&record), "{record} in {text}");
        }
        assert_eq!(SavedState::from_json(&text), Ok(tree.clone()));
        assert_eq!(tree.invokes.ids(), ["worker"]);
        assert_eq!(tree.invoke_start("worker"), 2);
        assert_eq!(
            tree.invoke_start("helper"),
            0,
            "counted in the child, not here"
        );
    }

    /// A state whose text a restore reads is saved, and one container more is
    /// refused at the save: a tree of running children nests three levels each,
    /// and a variable two and its own. Red if `would_be_read` lets one more
    /// stand, if it refuses one the reader takes, or if `levels_at_most` counts
    /// a session's parts short, which lets a state through that is not read
    /// back.
    #[test]
    fn a_state_that_nests_past_the_reader_is_refused_before_it_is_saved() {
        let nested =
            |depth: usize| (0..depth).fold(Value::Bool(true), |inner, _| Value::Array(vec![inner]));
        // `innermost` inside `running` sessions, each inside the one before.
        let within = |running: usize, innermost: SavedState| {
            (0..running).fold(innermost, |child, _| {
                session(
                    'a',
                    "parent",
                    vec![SavedChild {
                        id: "worker".to_string(),
                        start: 1,
                        invoke_id: "worker".to_string(),
                        document: "worker".to_string(),
                        session: child,
                    }],
                )
            })
        };
        // The innermost holds a value `depth` containers deep.
        let tree = |running: usize, depth: usize| {
            let mut innermost = session('z', "innermost", Vec::new());
            innermost.variables = vec![("held".to_string(), nested(depth))];
            within(running, innermost)
        };
        for (running, depth) in [(0, 62), (1, 59), (10, 32), (20, 2)] {
            let state = tree(running, depth);
            assert_eq!(
                state.would_be_read(),
                Ok(()),
                "{running} running, {depth} deep"
            );
            assert_eq!(
                SavedState::from_json(&state.to_json()),
                Ok(state),
                "{running} running, {depth} deep"
            );
            let past = tree(running, depth + 1);
            let refusal = past.would_be_read().expect_err("one container more");
            assert!(
                refusal.reason().contains("deeper than the 64 levels"),
                "{}",
                refusal.reason()
            );
            assert!(SavedState::from_json(&past.to_json()).is_err());
        }
        // What a session holds besides its variables counts as well: the
        // parameter of a waiting send stands five deep, and twenty sessions in,
        // past the reader.
        let mut waiting = session('z', "innermost", Vec::new());
        waiting.pending = vec![SavedSend {
            due: 1,
            act: SavedAct::Host(SavedHostSend {
                params: vec![("n".to_string(), vec!["1".to_string()])],
                ..SavedHostSend::default()
            }),
        }];
        assert_eq!(
            Value::Object(waiting.members(true)).depth(),
            OWN_LEVELS,
            "the deepest of a session's own members"
        );
        assert_eq!(within(19, waiting.clone()).would_be_read(), Ok(()));
        let past = within(20, waiting);
        assert!(past.would_be_read().is_err());
        assert!(SavedState::from_json(&past.to_json()).is_err());
    }

    /// A state of nothing but opening brackets, and one whose variable holds
    /// them, is refused as the text it is, on an eighth of the stack a Rust
    /// thread has unless it is told another. Red, by the end of the process, if
    /// `from_json` reads its text by a reader with no bound.
    #[test]
    fn a_state_of_brackets_is_refused_and_spends_no_stack() {
        const SMALL_STACK: usize = 256 * 1024;
        std::thread::Builder::new()
            .stack_size(SMALL_STACK)
            .spawn(|| {
                let held = session('a', "s", Vec::new()).to_json().replacen(
                    r#""completed":0"#,
                    &format!(r#""completed":{}"#, "[".repeat(200_000)),
                    1,
                );
                for text in ["[".repeat(200_000), held] {
                    let refusal = SavedState::from_json(&text).expect_err("no saved state");
                    assert_eq!(
                        refusal.reason(),
                        "the saved state is nested deeper than the 64 levels a JSON text is read to"
                    );
                }
            })
            .expect("a thread of a small stack")
            .join()
            .expect("the states were answered");
    }

    /// docs/adr/0150, D6: a tree of a format before 5 held no incarnation, and
    /// is read with none in any of its sessions and written back as format 5
    /// without one: its identity is the one it had, which held none.
    #[test]
    fn a_format_4_tree_is_read_with_no_incarnation_and_written_without_one() {
        let mut tree = tree();
        tree.hold_incarnation(None);
        let written = tree.to_json();
        assert!(!written.contains("incarnation"), "{written}");
        let format4 = written.replacen(r#"{"format":5,"#, r#"{"format":4,"#, 1);
        assert_ne!(format4, written, "the format did not change");
        let read = SavedState::from_json(&format4).expect("a format-4 tree reads");
        assert_eq!(read, tree);
        assert_eq!(read.to_json(), written);
    }

    #[test]
    fn a_tree_that_is_not_one_is_refused_where_it_is_read() {
        let text = tree().to_json();
        for (what, from, to, wanted) in [
            (
                "a root with the empty id",
                r#""sessionid":"planner-1","#,
                r#""sessionid":"","#,
                "'sessionid' () is not an XML Nmtoken",
            ),
            (
                "a grandchild whose id holds a space",
                r#""sessionid":"planner-1.worker.busy.1.helper""#,
                r#""sessionid":"planner 1""#,
                "the session at invokes[0].session.invokes[0].session: 'sessionid'",
            ),
            (
                "a start counted from 0",
                r#""start":"2""#,
                r#""start":"0""#,
                "'invokes[0].start' (0) is not a count of starts",
            ),
            (
                "a child that names no document",
                r#""document":"static_invoke_child""#,
                r#""document":"""#,
                "'invokes[0].document' is empty",
            ),
            (
                "a count of starts written as a number",
                r#""invokestarts":{"worker":"2"}"#,
                r#""invokestarts":{"worker":2}"#,
                "'invokestarts.worker' is not a text",
            ),
            (
                "a waiting send of an act no session makes",
                r#""act":"child""#,
                r#""act":"sideways""#,
                "not raise, internal, host, parent or child",
            ),
            (
                "an incarnation of 15 bytes",
                r#""incarnation":"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a""#,
                r#""incarnation":"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a""#,
                "'incarnation' (5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a) is not 16 bytes",
            ),
            (
                "an incarnation in uppercase digits",
                r#""incarnation":"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a""#,
                r#""incarnation":"5A5A5A5A5A5A5A5A5A5A5A5A5A5A5A5A""#,
                "is not 16 bytes written as 32 lowercase hexadecimal digits",
            ),
            (
                "an incarnation written as an array",
                r#""incarnation":"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a""#,
                r#""incarnation":[90]"#,
                "'incarnation' is not a text",
            ),
            (
                "a child that holds an incarnation",
                r#""session":{"shape":"bbbb"#,
                r#""session":{"incarnation":"5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a","shape":"bbbb"#,
                "'invokes[0].session' holds an incarnation, which only the root of a tree does",
            ),
            (
                "a format-4 text that holds an incarnation",
                r#"{"format":5,"#,
                r#"{"format":4,"#,
                "is format 4 and holds an 'incarnation'",
            ),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text, "{what}: the change did not apply");
            let refusal = SavedState::from_json(&changed).expect_err(what);
            assert!(refusal.reason().contains(wanted), "{what}: {refusal}");
        }
        // A child's session states no format of its own.
        let nested = text.replacen(
            r#""session":{"shape""#,
            r#""session":{"format":5,"shape""#,
            1,
        );
        let refusal = SavedState::from_json(&nested).expect_err("a nested format");
        assert!(refusal.reason().contains("states a format"), "{refusal}");
    }

    // ── an event's origin in format 3 (docs/adr/0090, section 7) ──

    /// A session of the format this runtime writes, whose events and waiting
    /// sends hold their origin as format 3 does, holding `pending` and
    /// `external`, and nothing else.
    fn with_origins(pending: &str, external: &str) -> String {
        format!(
            r#"{{"format":5,"shape":"d","sessionid":"s1","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[{pending}],"invokes":[],"invokestarts":{{}},"hostinvokes":[],"hostinvokestarts":{{}},"hostinvoketoken":"0","sendseq":"0","external":[{external}]}}"#
        )
    }

    /// A queued event of a format-3 text whose `origin` and `sender` are the
    /// JSON `origin` and `sender`.
    fn event_with(origin: &str, sender: &str) -> String {
        format!(
            r#"{{"name":"e","data":"","type":"external","sendid":"","origin":{origin},"sender":{sender},"invokeid":"","hostinvoketoken":null}}"#
        )
    }

    /// A waiting send of `act` of a format-3 text whose `origin` and `sender`
    /// are the JSON `origin` and `sender`.
    fn send_with(act: &str, origin: &str, sender: &str) -> String {
        let invoke_id = if act == "child" {
            r#""invokeid":"w","#
        } else {
            ""
        };
        format!(
            r#"{{"due":"1","act":"{act}",{invoke_id}"event":"e","data":"","sendid":"","origin":{origin},"sender":{sender}}}"#
        )
    }

    /// The SCXML pair of the session `id`, as format 3 writes it for an id that
    /// needs no escape.
    fn scxml_pair(id: &str) -> String {
        format!(r#"{{"processor":"{SCXML}","address":"sce://scxml/{id}"}}"#)
    }

    #[test]
    fn a_format_3_origin_and_sender_are_read_as_they_are_written() {
        let host = r#"{"processor":"x-sce-host","address":"motor"}"#;
        let mesh = format!(r#"{{"processor":"{SCXML}","address":"mesh://ecu"}}"#);
        let external = [
            event_with("null", "null"),
            event_with(&scxml_pair("s2"), r#""s2""#),
            event_with(host, "null"),
            // An SCXML pair at an address that names no session has no sender.
            event_with(&mesh, "null"),
            // The address is the id percent-encoded, as the session publishes it.
            event_with(
                &format!(r#"{{"processor":"{SCXML}","address":"sce://scxml/peer%3A1"}}"#),
                r#""peer:1""#,
            ),
            // A sender is the session that sent the event, independent of the
            // reply address beside it: a remote child over the Mesh transport
            // answers at its session endpoint, and the reader derives neither
            // member from the other.
            event_with(
                &format!(r#"{{"processor":"{SCXML}","address":"mesh://dev/machine/w"}}"#),
                r#""s1.w""#,
            ),
            event_with(host, r#""s2""#),
        ]
        .join(",");
        let pending = [
            send_with("raise", &scxml_pair("s1"), r#""s1""#),
            send_with("internal", "null", "null"),
            send_with("parent", &scxml_pair("s1"), r#""s1""#),
            send_with("child", &scxml_pair("s1"), r#""s1""#),
        ]
        .join(",");
        let text = with_origins(&pending, &external);
        let state = SavedState::from_json(&text).expect("reads");
        let read: Vec<(Option<EventOrigin>, &str)> = state
            .external
            .iter()
            .map(|e| (e.origin.clone(), e.sender.as_str()))
            .collect();
        assert_eq!(
            read,
            vec![
                (None, ""),
                (Some(scxml_origin("s2")), "s2"),
                (Some(EventOrigin::new("x-sce-host", "motor")), ""),
                (Some(EventOrigin::new(SCXML, "mesh://ecu")), ""),
                (Some(scxml_origin("peer:1")), "peer:1"),
                (
                    Some(EventOrigin::new(SCXML, "mesh://dev/machine/w")),
                    "s1.w"
                ),
                (Some(EventOrigin::new("x-sce-host", "motor")), "s2"),
            ]
        );
        assert!(
            matches!(&state.pending[0].act, SavedAct::Raise { sender, .. } if sender == "s1"),
            "{:?}",
            state.pending[0]
        );
        assert!(
            matches!(&state.pending[1].act, SavedAct::Internal { .. }),
            "{:?}",
            state.pending[1]
        );
        assert!(
            matches!(&state.pending[2].act, SavedAct::Parent { sender, .. } if sender == "s1"),
            "{:?}",
            state.pending[2]
        );
        assert!(
            matches!(&state.pending[3].act, SavedAct::Child { sender, .. } if sender == "s1"),
            "{:?}",
            state.pending[3]
        );
        // And written again byte for byte.
        assert_eq!(state.to_json(), text);
    }

    #[test]
    fn a_format_3_origin_or_sender_that_is_not_one_is_refused_naming_its_record() {
        let pair = scxml_pair("s1");
        for (what, pending, external, wanted) in [
            (
                "an origin that is a text",
                String::new(),
                event_with(r#""s1""#, r#""s1""#),
                "'external[0].origin' is neither null nor a pair",
            ),
            (
                "a pair with no address",
                String::new(),
                event_with(r#"{"processor":"x-sce-host"}"#, "null"),
                "'external[0].origin' has no 'address'",
            ),
            (
                "a pair with no processor",
                String::new(),
                event_with(r#"{"address":"motor"}"#, "null"),
                "'external[0].origin' has no 'processor'",
            ),
            (
                "a pair with an empty processor",
                String::new(),
                event_with(r#"{"processor":"","address":"motor"}"#, "null"),
                "'external[0].origin.processor' is empty",
            ),
            (
                "a pair with an empty address",
                String::new(),
                event_with(r#"{"processor":"x-sce-host","address":""}"#, "null"),
                "'external[0].origin.address' is empty",
            ),
            (
                "a pair with a member added",
                String::new(),
                event_with(
                    r#"{"processor":"x-sce-host","address":"motor","origintype":"x"}"#,
                    "null",
                ),
                "'external[0].origin' holds 'origintype'",
            ),
            (
                "a pair whose member is not a text",
                String::new(),
                event_with(r#"{"processor":1,"address":"motor"}"#, "null"),
                "'external[0].origin.processor' is not a text",
            ),
            (
                "a sender that is not a session id",
                String::new(),
                event_with(&scxml_pair("a%20b"), r#""a b""#),
                "'external[0].sender' (a b) is not a session id",
            ),
            (
                "a sender that is not a text",
                String::new(),
                event_with("null", "5"),
                "'external[0].sender' is neither null nor a session id",
            ),
            (
                "a sender beside no origin",
                String::new(),
                event_with("null", r#""s1""#),
                "'external[0].sender' is 's1', and 'external[0].origin' is null",
            ),
            (
                "an event with no sender",
                String::new(),
                r#"{"name":"e","data":"","type":"external","sendid":"","origin":null,"invokeid":"","hostinvoketoken":null}"#.to_string(),
                "'external[0]' has no 'sender'",
            ),
            (
                "an event written as format 2 writes it",
                String::new(),
                r#"{"name":"e","data":"","type":"external","sendid":"","origin":"","origintype":"","invokeid":"","hostinvoketoken":null}"#.to_string(),
                "'external[0].origin' is neither null nor a pair",
            ),
            (
                "a raise act with no sender",
                send_with("raise", &pair, "null"),
                String::new(),
                "'pending[0]' is a send of this session, and it names no sender",
            ),
            (
                "a parent act with no origin and no sender",
                send_with("parent", "null", "null"),
                String::new(),
                "'pending[0]' is a send of this session, and it names no sender",
            ),
            (
                "a child act whose origin is not its sender's pair",
                send_with("child", "null", r#""s1""#),
                String::new(),
                "'pending[0].sender' is 's1'",
            ),
            (
                "a raise act with an origin that is a text",
                send_with("raise", r#""s1""#, r#""s1""#),
                String::new(),
                "'pending[0].origin' is neither null nor a pair",
            ),
            (
                "an internal act that holds an origin",
                send_with("internal", &pair, "null"),
                String::new(),
                "'pending[0]' is a send to the internal queue",
            ),
            (
                "an internal act that holds a sender",
                send_with("internal", "null", r#""s1""#),
                String::new(),
                "'pending[0]' is a send to the internal queue",
            ),
            (
                "an internal act with no sender",
                r#"{"due":"1","act":"internal","event":"e","data":"","sendid":"","origin":null}"#
                    .to_string(),
                String::new(),
                "'pending[0]' has no 'sender'",
            ),
        ] {
            let text = with_origins(&pending, &external);
            let refusal = SavedState::from_json(&text).expect_err(what);
            assert!(refusal.reason().contains(wanted), "{what}: {refusal}");
        }
    }

    /// docs/adr/0090, section 7: a queued event's sender is independent of its
    /// reply address. A remote child's event over the Mesh transport carries
    /// the child's id beside its session endpoint, and a tree that holds one is
    /// written and read back with both as they were: the writer refuses no
    /// pairing of the two.
    #[test]
    fn a_remote_childs_event_is_saved_with_its_sender_beside_its_endpoint() {
        let mut root = tree();
        root.external.push(SavedEvent {
            name: "progress".to_string(),
            event_type: "external".to_string(),
            origin: Some(EventOrigin::new(SCXML, "mesh://dev/machine/remote")),
            sender: "planner-1.remote".to_string(),
            invoke_id: "remote".to_string(),
            ..SavedEvent::default()
        });
        let text = root.to_json();
        assert!(
            text.contains(&format!(
                r#""origin":{{"processor":"{SCXML}","address":"mesh://dev/machine/remote"}},"sender":"planner-1.remote""#
            )),
            "{text}"
        );
        assert_eq!(SavedState::from_json(&text), Ok(root));
    }

    /// docs/adr/0090, section 7: a format-3 `raise`, `parent` or `child` act is
    /// this session's own send, so one that names another session as its
    /// sender is refused, even with that session's own pair beside it, in the
    /// root and in a child session.
    #[test]
    fn a_format_3_act_that_names_another_session_as_its_sender_is_refused() {
        for act in ["raise", "parent", "child"] {
            let text = with_origins(&send_with(act, &scxml_pair("s2"), r#""s2""#), "");
            let refusal = SavedState::from_json(&text).expect_err(act);
            assert_eq!(
                refusal.reason(),
                format!(
                    "'pending[0].sender' is 's2', and this session is 's1': a {act} act is \
                     this session's own send"
                ),
                "{act}"
            );
        }
        // The child's send to its parent, written as the parent's own.
        let text = tree().to_json();
        let changed = text.replacen(
            r#""address":"sce://scxml/planner-1.worker"},"sender":"planner-1.worker"}"#,
            r#""address":"sce://scxml/planner-1"},"sender":"planner-1"}"#,
            1,
        );
        assert_ne!(changed, text, "the change did not apply");
        let refusal = SavedState::from_json(&changed).expect_err("the parent's id in the child");
        assert_eq!(
            refusal.reason(),
            "the session at invokes[0].session: 'pending[0].sender' is 'planner-1', and this \
             session is 'planner-1.worker': a parent act is this session's own send"
        );
    }

    /// docs/adr/0090, section 7: a format-1 state written back without a
    /// machine stays format 1, its origins written by the rule format 2 uses:
    /// the sender's id for a session's send, the address otherwise, then the
    /// pair's processor. An internal send's stored origin is not read, and a
    /// send that stored none keeps none: a format-1 text holds no session id
    /// to read it as (`z`).
    #[test]
    fn a_format_1_state_is_written_back_as_format_1() {
        let text = |pending: &str, external: &str| {
            format!(
                r#"{{"format":1,"shape":"d","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[{pending}],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[{external}]}}"#
            )
        };
        let event = |origin: &str, origin_type: &str| {
            format!(
                r#"{{"name":"e","data":"","type":"external","sendid":"","origin":"{origin}","origintype":"{origin_type}","invokeid":"","hostinvoketoken":null}}"#
            )
        };
        let stored = text(
            r#"{"due":"1","act":"internal","event":"i","data":"","sendid":"","origin":"s1"},{"due":"2","act":"raise","event":"r","data":"","sendid":"","origin":"sce://scxml/peer%3A1"},{"due":"3","act":"raise","event":"z","data":"","sendid":"","origin":""}"#,
            &[
                event("s1", ""),
                event("sce://scxml/a%20b", "x-sce-host"),
                event("", SCXML),
            ]
            .join(","),
        );
        let written = text(
            r#"{"due":"1","act":"internal","event":"i","data":"","sendid":"","origin":""},{"due":"2","act":"raise","event":"r","data":"","sendid":"","origin":"peer:1"},{"due":"3","act":"raise","event":"z","data":"","sendid":"","origin":""}"#,
            &[event("s1", SCXML), event("a b", SCXML), event("", "")].join(","),
        );
        let state = SavedState::from_json(&stored).expect("a format-1 state reads");
        assert_eq!(state.format(), FORMAT_1);
        assert_eq!(state.to_json(), written);
    }

    /// docs/adr/0090, section 7: a format-2 tree is read by the table of that
    /// section and written back as the format this runtime writes, its
    /// internal send with no origin, and a send that stored no origin as the
    /// send of the session that holds it (`q`).
    #[test]
    fn a_format_2_tree_is_read_by_the_table_and_written_as_format_5() {
        let format2 = format!(
            r#"{{"format":2,"shape":"d","sessionid":"s1","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[{{"due":"1","act":"internal","event":"i","data":"","sendid":"","origin":"s1"}},{{"due":"2","act":"raise","event":"r","data":"","sendid":"","origin":"s1"}},{{"due":"3","act":"parent","event":"p","data":"","sendid":"","origin":"sce://scxml/s1"}},{{"due":"4","act":"raise","event":"q","data":"","sendid":"","origin":""}}],"invokes":[],"invokestarts":{{}},"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[{{"name":"a","data":"","type":"external","sendid":"","origin":"w","origintype":"{SCXML}","invokeid":"w","hostinvoketoken":null}},{{"name":"b","data":"","type":"external","sendid":"","origin":"","origintype":"{SCXML}","invokeid":"","hostinvoketoken":null}},{{"name":"c","data":"","type":"external","sendid":"","origin":"motor","origintype":"x-sce-host","invokeid":"","hostinvoketoken":null}}]}}"#
        );
        let s1 = scxml_pair("s1");
        let w = scxml_pair("w");
        let format3 = with_origins(
            &format!(
                r#"{{"due":"1","act":"internal","event":"i","data":"","sendid":"","origin":null,"sender":null}},{{"due":"2","act":"raise","event":"r","data":"","sendid":"","origin":{s1},"sender":"s1"}},{{"due":"3","act":"parent","event":"p","data":"","sendid":"","origin":{s1},"sender":"s1"}},{{"due":"4","act":"raise","event":"q","data":"","sendid":"","origin":{s1},"sender":"s1"}}"#
            ),
            &format!(
                r#"{{"name":"a","data":"","type":"external","sendid":"","origin":{w},"sender":"w","invokeid":"w","hostinvoketoken":null}},{{"name":"b","data":"","type":"external","sendid":"","origin":null,"sender":null,"invokeid":"","hostinvoketoken":null}},{{"name":"c","data":"","type":"external","sendid":"","origin":{{"processor":"x-sce-host","address":"motor"}},"sender":null,"invokeid":"","hostinvoketoken":null}}"#
            ),
        );
        let state = SavedState::from_json(&format2).expect("a format-2 tree reads");
        assert_eq!(state.format(), FORMAT_5);
        assert_eq!(state.incarnation, None, "format 2 held no incarnation");
        assert_eq!(state.to_json(), format3);
    }

    /// docs/adr/0107, D4: a format-3 tree counted no host-run start, so each
    /// running host-run invocation is read as the first start of its
    /// `<invoke>` and counted so, and the tree is written back as format 5
    /// with the number after the invocation's id and the count after
    /// `hostinvokes`, and no incarnation, which format 3 held none of.
    #[test]
    fn a_format_3_host_invocation_is_read_as_the_first_start_of_its_invoke() {
        let host =
            r#"{"type":"x-host","id":"h","src":"","params":{},"data":"","content":"","due":null}"#;
        let format3 = format!(
            r#"{{"format":3,"shape":"d","sessionid":"s1","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[],"invokes":[],"invokestarts":{{}},"hostinvokes":[{host}],"hostinvoketoken":"5","sendseq":"0","external":[]}}"#
        );
        let state = SavedState::from_json(&format3).expect("a format-3 tree reads");
        assert_eq!(state.host_invokes[0].start, 1);
        assert_eq!(state.host_invoke_starts, vec![("h".to_string(), 1)]);
        assert_eq!(
            state.to_json(),
            r#"{"format":5,"shape":"d","sessionid":"s1","configuration":[],"current":"s","variables":{},"history":{},"pending":[],"invokes":[],"invokestarts":{},"hostinvokes":[{"type":"x-host","id":"h","start":"1","src":"","params":{},"data":"","content":"","due":null}],"hostinvokestarts":{"h":"1"},"hostinvoketoken":"5","sendseq":"0","external":[]}"#
        );
    }

    /// docs/adr/0107, D4: a format-4 tree keeps each host-run invocation's
    /// start number and each `<invoke>`'s count of starts as they were written,
    /// a count kept for an `<invoke>` that is not running among them, and
    /// refuses a number that is no count of starts.
    #[test]
    fn a_host_invocations_start_number_is_read_back_as_it_was_written() {
        let mut state = session('a', "s1", Vec::new());
        state.host_invokes = vec![SavedHostInvoke {
            processor_type: "x-host".to_string(),
            invoke_id: "h".to_string(),
            start: 3,
            ..SavedHostInvoke::default()
        }];
        state.host_invoke_starts = vec![("done".to_string(), 2), ("h".to_string(), 3)];
        let text = state.to_json();
        assert!(
            text.contains(r#""id":"h","start":"3","src":"""#),
            "the number follows the invocation's id: {text}"
        );
        assert!(
            text.contains(r#""hostinvokestarts":{"done":"2","h":"3"},"hostinvoketoken""#),
            "the count follows the invocations: {text}"
        );
        assert_eq!(SavedState::from_json(&text), Ok(state));
        for (what, from, to, wanted) in [
            (
                "a start counted from 0",
                r#""start":"3""#,
                r#""start":"0""#,
                "'hostinvokes[0].start' (0) is not a count of starts",
            ),
            (
                "an invocation with no start",
                r#""start":"3","#,
                "",
                "'hostinvokes[0]' has no 'start'",
            ),
            (
                "a count written as a number",
                r#""done":"2""#,
                r#""done":2"#,
                "'hostinvokestarts.done' is not a text",
            ),
            (
                "a session with no count",
                r#""hostinvokestarts":{"done":"2","h":"3"},"#,
                "",
                "the saved state has no 'hostinvokestarts'",
            ),
        ] {
            let changed = text.replacen(from, to, 1);
            assert_ne!(changed, text, "{what}: the change did not apply");
            let refusal = SavedState::from_json(&changed).expect_err(what);
            assert!(refusal.reason().contains(wanted), "{what}: {refusal}");
        }
    }

    /// docs/adr/0090, section 7: a format-1 or format-2 act's stored origin
    /// names its session by an id or by a location with an id, and the sender
    /// read from it is an XML Nmtoken. Any other text names no session, and
    /// the act is refused: the SCXML location prefix alone, an address with
    /// no SCXML location, and a location whose id decodes to no Nmtoken. A
    /// queued event that stored the prefix alone is read as the pair as
    /// saved, with no sender.
    #[test]
    fn a_format_2_act_origin_that_names_no_session_is_refused() {
        let format2 = |pending: &str, external: &str| {
            format!(
                r#"{{"format":2,"shape":"d","sessionid":"s1","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[{pending}],"invokes":[],"invokestarts":{{}},"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[{external}]}}"#
            )
        };
        let act_text = |act: &str, origin: &str| {
            let invoke_id = if act == "child" {
                r#""invokeid":"w","#
            } else {
                ""
            };
            format!(
                r#"{{"due":"1","act":"{act}",{invoke_id}"event":"e","data":"","sendid":"","origin":"{origin}"}}"#
            )
        };
        let reason = |origin: &str, act: &str| {
            format!(
                "'pending[0].origin' is '{origin}', which names no session: a {act} act is a \
                 session's own send, and its stored origin is that session's id or its SCXML \
                 location"
            )
        };
        for origin in ["sce://scxml/", "mesh://elsewhere", "sce://scxml/a%20b"] {
            for act in ["raise", "parent", "child"] {
                let refusal = SavedState::from_json(&format2(&act_text(act, origin), ""))
                    .expect_err("a format-2 act origin that names no session");
                assert_eq!(refusal.reason(), reason(origin, act), "{act} of {origin}");
            }
            // The same in format 1, whose one session's act is `raise`.
            let refusal = SavedState::from_json(&with_pending(&act_text("raise", origin)))
                .expect_err("a format-1 act origin that names no session");
            assert_eq!(
                refusal.reason(),
                reason(origin, "raise"),
                "format 1, {origin}"
            );
        }
        // A neighbour that names a session: its id, read from the location.
        for origin in ["peer:1", "sce://scxml/peer%3A1"] {
            let state = SavedState::from_json(&format2(&act_text("raise", origin), ""))
                .expect("an act origin that names a session reads");
            assert!(
                matches!(&state.pending[0].act, SavedAct::Raise { sender, .. } if sender == "peer:1"),
                "{origin}: {:?}",
                state.pending[0]
            );
        }
        let state = SavedState::from_json(&format2(
            "",
            r#"{"name":"go","data":"","type":"external","sendid":"","origin":"sce://scxml/","origintype":"","invokeid":"","hostinvoketoken":null}"#,
        ))
        .expect("a queued event of the prefix alone reads");
        assert_eq!(
            state.external[0].origin,
            Some(EventOrigin::new(SCXML, "sce://scxml/"))
        );
        assert_eq!(state.external[0].sender, "");
    }

    #[test]
    fn a_format_1_state_holds_no_send_to_a_parent_or_a_child() {
        let text = with_pending(
            r#"{"due":"1","act":"parent","event":"e","data":"","sendid":"","origin":""}"#,
        );
        let refusal = SavedState::from_json(&text).expect_err("not a format-1 act");
        assert!(
            refusal.reason().contains("the acts of format 1"),
            "{refusal}"
        );
    }

    #[test]
    fn a_refusal_inside_a_tree_names_the_session_by_its_path() {
        let refusal = StateRefusal::new("the saved state has no 'pending'")
            .within("invokes[1].session")
            .within("invokes[0].session");
        assert_eq!(
            refusal.reason(),
            "the session at invokes[0].session.invokes[1].session: the saved state has no \
             'pending'"
        );
    }

    // ── a state saved at an earlier revision of a record schema (docs/adr/0044) ──

    const FIRST_SHAPE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const REVISED_SHAPE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const FORMAT2_FIRST_SHAPE: &str =
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const FORMAT2_REVISED_SHAPE: &str =
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
    const SECOND: &str = "2222222222222222222222222222222222222222222222222222222222222222";
    const THIRD: &str = "3333333333333333333333333333333333333333333333333333333333333333";

    /// A machine holding a record `last` and a list `seen` of the schema of
    /// `reading.taken` at its third revision: `urgent` came with the second and
    /// `note` with the third.
    const READING_SHAPE: SavedShape = SavedShape {
        migrations: &[],
        first: FIRST_SHAPE,
        revised: REVISED_SHAPE,
        // It holds no enum, so format 2 names its shape as format 1 does.
        format2_first: FIRST_SHAPE,
        format2_revised: REVISED_SHAPE,
        legacy: &[],
        records: &[RecordLineage {
            event: "reading.taken",
            revision: 3,
            revisions: &[SECOND, THIRD],
            added: &[
                AddedField {
                    id: "urgent",
                    since: 2,
                    default: "true",
                },
                AddedField {
                    id: "note",
                    since: 3,
                    default: "7",
                },
            ],
            widened: &[],
            tracked_before: true,
            holders: &[
                RecordHolder {
                    variable: "last",
                    list: false,
                    part: None,
                    path: &[],
                },
                RecordHolder {
                    variable: "seen",
                    list: true,
                    part: None,
                    path: &[],
                },
            ],
        }],
        enums: &[],
        features: None,
    };

    /// The same machine whose third revision widened two fields to optional:
    /// `level`, a field of the first revision, and `urgent`, which the second
    /// revision added as a value of its present type.
    const WIDENED_SHAPE: SavedShape = SavedShape {
        migrations: &[],
        first: FIRST_SHAPE,
        revised: REVISED_SHAPE,
        format2_first: FIRST_SHAPE,
        format2_revised: REVISED_SHAPE,
        legacy: &[],
        records: &[RecordLineage {
            event: "reading.taken",
            revision: 3,
            revisions: &[SECOND, THIRD],
            added: &[AddedField {
                id: "urgent",
                since: 2,
                default: "true",
            }],
            widened: &[
                WidenedField {
                    id: "level",
                    since: 1,
                    optional_since: 3,
                },
                WidenedField {
                    id: "urgent",
                    since: 2,
                    optional_since: 3,
                },
            ],
            tracked_before: true,
            holders: &[
                RecordHolder {
                    variable: "last",
                    list: false,
                    part: None,
                    path: &[],
                },
                RecordHolder {
                    variable: "seen",
                    list: true,
                    part: None,
                    path: &[],
                },
            ],
        }],
        enums: &[],
        features: None,
    };

    /// A machine holding a variable `layout` of the enum `ViewMode` and a list
    /// `seen` of records whose field `layout` is of it, at the enum's second
    /// revision, which added `agenda`.
    const LAYOUT_SHAPE: SavedShape = SavedShape {
        migrations: &[],
        first: FIRST_SHAPE,
        revised: REVISED_SHAPE,
        format2_first: FORMAT2_FIRST_SHAPE,
        format2_revised: FORMAT2_REVISED_SHAPE,
        legacy: &[],
        records: &[],
        enums: &[EnumLineage {
            key: "enum:enum_view_mode.scxml",
            revision: 2,
            revisions: &[SECOND],
            added: &[AddedVariant {
                name: "agenda",
                since: 2,
            }],
            holders: &[
                EnumHolder {
                    variable: "layout",
                    field: None,
                    list: false,
                    part: None,
                },
                EnumHolder {
                    variable: "seen",
                    field: Some("layout"),
                    list: true,
                    part: None,
                },
            ],
        }],
        features: None,
    };

    /// A saved state of shape `shape` holding `layout` and `seen`, with the
    /// `revisions` member `revisions` (empty for none).
    fn layout_state(shape: &str, layout: &str, seen: &str, revisions: &str) -> SavedState {
        let text = format!(
            r#"{{"format":1,"shape":"{shape}","configuration":["s"],"current":"s","variables":{{"layout":"{layout}","seen":{seen}}},"history":{{}},"pending":[],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[]{revisions}}}"#
        );
        SavedState::from_json(&text).expect("reads")
    }

    #[test]
    fn a_state_saved_at_an_earlier_revision_of_an_enum_restores_as_it_was() {
        let saved = layout_state(FIRST_SHAPE, "week", r#"[{"layout":"day"}]"#, "");
        assert_eq!(upgrade(&saved, &LAYOUT_SHAPE), Ok(saved));
        // At the enum's own revision, the variant it added is a value like any.
        let saved = layout_state(
            REVISED_SHAPE,
            "agenda",
            r#"[{"layout":"agenda"}]"#,
            &format!(
                r#","revisions":{{"enum:enum_view_mode.scxml":{{"revision":2,"fields":"{SECOND}"}}}}"#
            ),
        );
        assert_eq!(upgrade(&saved, &LAYOUT_SHAPE), Ok(saved));
    }

    #[test]
    fn a_value_an_enum_had_not_yet_declared_when_saved_is_refused() {
        let reason = |saved: SavedState| {
            upgrade(&saved, &LAYOUT_SHAPE)
                .expect_err("refused")
                .reason()
                .to_string()
        };
        let variable = reason(layout_state(FIRST_SHAPE, "agenda", "[]", ""));
        assert!(variable.contains("'layout' holds 'agenda'"), "{variable}");
        let element = reason(layout_state(
            FIRST_SHAPE,
            "week",
            r#"[{"layout":"day"},{"layout":"agenda"}]"#,
            "",
        ));
        assert!(
            element.contains("'seen[1].layout' holds 'agenda'"),
            "{element}"
        );
        // Saved by a build whose enum is past this one's.
        let later = reason(layout_state(
            REVISED_SHAPE,
            "week",
            "[]",
            &format!(
                r#","revisions":{{"enum:enum_view_mode.scxml":{{"revision":3,"fields":"{THIRD}"}}}}"#
            ),
        ));
        assert!(later.contains("later than"), "{later}");
    }

    /// A saved state of shape `shape` holding `last` and `seen`, with the
    /// `revisions` member `revisions` written after the others (empty for none).
    fn reading_state(shape: &str, last: &str, seen: &str, revisions: &str) -> SavedState {
        let text = format!(
            r#"{{"format":1,"shape":"{shape}","configuration":["s"],"current":"s","variables":{{"last":{last},"seen":{seen}}},"history":{{}},"pending":[],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[]{revisions}}}"#
        );
        SavedState::from_json(&text).expect("reads")
    }

    /// The `revisions` member naming `revision` of `reading.taken` with `fields`.
    fn named(revision: u32, fields: &str) -> String {
        format!(r#","revisions":{{"reading.taken":{{"revision":{revision},"fields":"{fields}"}}}}"#)
    }

    fn json_of(text: &str) -> Value {
        json::parse(text).expect("JSON")
    }

    #[test]
    fn a_state_saved_at_the_first_revision_takes_every_later_default() {
        let saved = reading_state(
            FIRST_SHAPE,
            r#"{"level":4}"#,
            r#"[{"level":1},{"level":2}]"#,
            "",
        );
        let grown = upgrade(&saved, &READING_SHAPE).expect("an earlier revision restores");
        assert_eq!(
            grown.variable("last"),
            Ok(&json_of(r#"{"level":4,"urgent":true,"note":7}"#))
        );
        assert_eq!(
            grown.variable("seen"),
            Ok(&json_of(
                r#"[{"level":1,"urgent":true,"note":7},{"level":2,"urgent":true,"note":7}]"#
            ))
        );
    }

    /// docs/adr/0108, D8 and docs/adr/0044: a map of the records of
    /// `reading.taken` is a holder of its value's part of each entry `[key,
    /// value]`, which a state saved at the first revision grows by the later
    /// defaults, its keys left as they were, and a field a later revision added
    /// that the saved revision did not declare is refused at its entry's value.
    #[test]
    fn a_map_of_records_saved_at_the_first_revision_takes_every_later_default() {
        const MAP_SHAPE: SavedShape = SavedShape {
            records: &[RecordLineage {
                event: "reading.taken",
                revision: 3,
                revisions: &[SECOND, THIRD],
                added: &[
                    AddedField {
                        id: "urgent",
                        since: 2,
                        default: "true",
                    },
                    AddedField {
                        id: "note",
                        since: 3,
                        default: "7",
                    },
                ],
                widened: &[],
                tracked_before: true,
                holders: &[RecordHolder {
                    variable: "seen",
                    list: true,
                    part: Some(1),
                    path: &[],
                }],
            }],
            ..READING_SHAPE
        };
        let saved = reading_state(
            FIRST_SHAPE,
            r#"{"level":4}"#,
            r#"[[{"level":9},{"level":1}],[2,{"level":2}]]"#,
            "",
        );
        let grown = upgrade(&saved, &MAP_SHAPE).expect("an earlier revision restores");
        assert_eq!(
            grown.variable("seen"),
            Ok(&json_of(
                r#"[[{"level":9},{"level":1,"urgent":true,"note":7}],[2,{"level":2,"urgent":true,"note":7}]]"#
            ))
        );
        // `last` is no holder of this shape, and is left as it was.
        assert_eq!(grown.variable("last"), Ok(&json_of(r#"{"level":4}"#)));
        let early = reading_state(
            FIRST_SHAPE,
            r#"{"level":4}"#,
            r#"[[1,{"level":1,"note":3}]]"#,
            "",
        );
        let refusal = upgrade(&early, &MAP_SHAPE)
            .expect_err("refused")
            .reason()
            .to_string();
        assert!(refusal.contains("'seen[0][1]' holds 'note'"), "{refusal}");
    }

    #[test]
    fn a_state_saved_at_a_later_revision_keeps_what_it_holds_and_takes_the_rest() {
        let saved = reading_state(
            REVISED_SHAPE,
            r#"{"level":4,"urgent":false}"#,
            "[]",
            &named(2, SECOND),
        );
        let grown = upgrade(&saved, &READING_SHAPE).expect("the second revision restores");
        assert_eq!(
            grown.variable("last"),
            Ok(&json_of(r#"{"level":4,"urgent":false,"note":7}"#))
        );

        // At the machine's own revision nothing is added.
        let saved = reading_state(
            REVISED_SHAPE,
            r#"{"level":4,"urgent":false,"note":2}"#,
            "[]",
            &named(3, THIRD),
        );
        assert_eq!(upgrade(&saved, &READING_SHAPE), Ok(saved));
    }

    #[test]
    fn a_state_of_another_revision_or_another_shape_is_refused() {
        let reason = |saved: SavedState| {
            upgrade(&saved, &READING_SHAPE)
                .expect_err("refused")
                .reason()
                .to_string()
        };
        // Saved by a later build than this one.
        let later = reading_state(REVISED_SHAPE, r#"{"level":4}"#, "[]", &named(4, THIRD));
        assert!(reason(later).contains("later than"));
        // The two builds disagree about what the second revision declares.
        let other = reading_state(REVISED_SHAPE, r#"{"level":4}"#, "[]", &named(2, THIRD));
        assert!(reason(other).contains("declared other members"));
        // A record that holds a field its revision does not declare.
        let early = reading_state(FIRST_SHAPE, r#"{"level":4,"urgent":true}"#, "[]", "");
        let refusal = reason(early);
        assert!(refusal.contains("'last' holds 'urgent'"), "{refusal}");
        let early_element = reading_state(
            FIRST_SHAPE,
            r#"{"level":4}"#,
            r#"[{"level":1,"note":3}]"#,
            "",
        );
        assert!(reason(early_element).contains("'seen[0]' holds 'note'"));
        // Revisions named under the first shape, and none under the revised one.
        let mixed = reading_state(FIRST_SHAPE, r#"{"level":4}"#, "[]", &named(2, SECOND));
        assert!(reason(mixed).contains("names revisions"));
        let unnamed = reading_state(REVISED_SHAPE, r#"{"level":4}"#, "[]", "");
        assert!(reason(unnamed).contains("of shape"));
        // A schema no record of the machine is of.
        let stranger = reading_state(
            REVISED_SHAPE,
            r#"{"level":4}"#,
            "[]",
            &format!(r#","revisions":{{"other.event":{{"revision":2,"fields":"{SECOND}"}}}}"#),
        );
        assert!(reason(stranger).contains("no record"));
    }

    /// docs/adr/0055, section 6: a record saved before the revision that widened
    /// a field holds it as a value of its present type, so a `null` there is a
    /// state no build wrote and is refused, naming the field and the revision.
    #[test]
    fn a_null_saved_before_the_field_was_widened_is_refused() {
        let reason = |saved: SavedState| {
            upgrade(&saved, &WIDENED_SHAPE)
                .expect_err("refused")
                .reason()
                .to_string()
        };
        // A record variable, a field of the first revision, saved at the first.
        let variable = reason(reading_state(FIRST_SHAPE, r#"{"level":null}"#, "[]", ""));
        assert_eq!(
            variable,
            "'last.level' is null, which revision 1 of 'reading.taken' holds as a value: \
             revision 3 widened it"
        );
        // An element of a list of records.
        let element = reason(reading_state(
            FIRST_SHAPE,
            r#"{"level":4}"#,
            r#"[{"level":1},{"level":null}]"#,
            "",
        ));
        assert!(element.contains("'seen[1].level' is null"), "{element}");
        // A field the second revision added, saved at the second.
        let added = reason(reading_state(
            REVISED_SHAPE,
            r#"{"level":4,"urgent":null}"#,
            "[]",
            &named(2, SECOND),
        ));
        assert_eq!(
            added,
            "'last.urgent' is null, which revision 2 of 'reading.taken' holds as a value: \
             revision 3 widened it"
        );
        // The same field in a record saved at the first revision is refused for
        // being a field that revision does not declare, which is the truer reason.
        let undeclared = reason(reading_state(
            FIRST_SHAPE,
            r#"{"level":4,"urgent":null}"#,
            "[]",
            "",
        ));
        assert!(undeclared.contains("'last' holds 'urgent'"), "{undeclared}");
    }

    #[test]
    fn a_null_is_read_as_absent_from_the_revision_that_widened_the_field() {
        // Saved at the revision that widened both fields: absent is a value.
        let saved = reading_state(
            REVISED_SHAPE,
            r#"{"level":null,"urgent":null}"#,
            r#"[{"level":null,"urgent":false}]"#,
            &named(3, THIRD),
        );
        assert_eq!(upgrade(&saved, &WIDENED_SHAPE), Ok(saved));
        // A record saved before it, each field present, restores as it was, the
        // field the second revision added at its default.
        let saved = reading_state(FIRST_SHAPE, r#"{"level":4}"#, r#"[{"level":1}]"#, "");
        let grown = upgrade(&saved, &WIDENED_SHAPE).expect("an earlier revision restores");
        assert_eq!(
            grown.variable("last"),
            Ok(&json_of(r#"{"level":4,"urgent":true}"#))
        );
        // What is no record where one is held, and a record that lacks the
        // field, are left to the variable's own read.
        let saved = reading_state(FIRST_SHAPE, "null", r#"[{}]"#, "");
        let grown = upgrade(&saved, &WIDENED_SHAPE).expect("left for the read");
        assert_eq!(grown.variable("last"), Ok(&Value::Null));
        // A schema that widened nothing judges no `null`.
        let saved = reading_state(FIRST_SHAPE, r#"{"level":null}"#, "[]", "");
        assert!(upgrade(&saved, &READING_SHAPE).is_ok());
    }

    #[test]
    fn a_revisions_member_that_is_not_one_is_refused_where_it_is_read() {
        for (revisions, wanted) in [
            (r#","revisions":{}"#.to_string(), "names no schema"),
            (named(1, SECOND), "past the first"),
            (named(2, "abc"), "SHA-256"),
            (r#","revisions":[]"#.to_string(), "not an object"),
        ] {
            let text = format!(
                r#"{{"format":1,"shape":"{FIRST_SHAPE}","configuration":["s"],"current":"s","variables":{{}},"history":{{}},"pending":[],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[]{revisions}}}"#
            );
            let refusal = SavedState::from_json(&text).expect_err("not a revisions member");
            assert!(refusal.reason().contains(wanted), "{revisions}: {refusal}");
        }
    }

    #[test]
    fn a_value_its_type_cannot_hold_is_refused() {
        assert!(u8::from_saved(&Value::Number("256".to_string()), "level").is_err());
        assert!(u32::from_saved(&Value::Text("5".to_string()), "count").is_err());
        assert!(u64::from_saved(&Value::Number("5".to_string()), "big").is_err());
    }

    /// docs/adr/0055, section 4: a value that may be absent is written as `null`
    /// or as its present value writes itself, and read back as it was written.
    #[test]
    fn a_value_that_may_be_absent_is_saved_as_null_or_its_present_value() {
        assert_eq!(None::<i64>.to_saved(), Value::Null);
        assert_eq!(Some(-5i64).to_saved(), Value::Text("-5".to_string()));
        assert_eq!(Some(7u32).to_saved(), Value::Number("7".to_string()));
        assert_eq!(
            Some("due".to_string()).to_saved(),
            Value::Text("due".to_string())
        );
        for value in [None, Some(i64::MIN), Some(0), Some(i64::MAX)] {
            assert_eq!(
                Option::<i64>::from_saved(&value.to_saved(), "due").expect("reads back"),
                value
            );
        }
        assert_eq!(
            Option::<bool>::from_saved(&Value::Null, "late").expect("reads back"),
            None
        );
        // A present value is held to its type as any value is.
        assert!(Option::<u8>::from_saved(&Value::Number("256".to_string()), "level").is_err());
        assert!(Option::<i64>::from_saved(&Value::Number("5".to_string()), "due").is_err());
        // A value read by a function of its own: a text held to its bound.
        let read = |value: &Value| {
            optional(value, |v| {
                bounded_string::<4, crate::portable::Heap>(v, "title")
            })
        };
        assert_eq!(read(&Value::Null).expect("absent"), None);
        assert_eq!(
            read(&Value::Text("abcd".to_string()))
                .expect("fits")
                .as_deref(),
            Some("abcd")
        );
        let past = read(&Value::Text("abcde".to_string())).expect_err("past the bound");
        assert!(past.reason().contains("past the 4"), "{past}");
        // ... and a byte string written by its own function.
        assert_eq!(
            optional_to_saved(None::<&[u8]>, bytes_to_saved),
            Value::Null
        );
        assert_eq!(
            optional_to_saved(Some(&b"\xffa"[..]), bytes_to_saved),
            bytes_to_saved(b"\xffa")
        );
    }

    /// docs/adr/0149, D3: a regular expression is read back only if it is one
    /// within its bounds: its bytes first, then RFC 9485's grammar and the
    /// states of its automaton, in the sentences a decode refuses it with.
    #[cfg(feature = "regexp")]
    #[test]
    fn a_regexp_is_read_back_only_if_it_is_one_within_its_bounds() {
        let read = |text: &str, states: usize| {
            regexp::<8, crate::portable::Heap>(&Value::Text(text.to_string()), "r", states)
                .map(|held| held.as_str().to_string())
                .map_err(|refused| refused.reason().to_string())
        };
        assert_eq!(read("a+(b|c)", 1024), Ok("a+(b|c)".to_string()));
        assert_eq!(
            read("(a", 1024),
            Err("'r' is no I-Regexp (RFC 9485): its grammar stops at byte 2".to_string())
        );
        assert_eq!(
            read("abcd", 4),
            Err("'r' is a regular expression of 5 states, past the 4 its type holds".to_string())
        );
        assert_eq!(
            read("abcdefghi", 1024),
            Err("'r' holds 9 UTF-8 bytes, past the 8 it is bounded by".to_string())
        );
    }

    /// docs/adr/0055, section 6: `null` is read only where the restoring build's
    /// type is optional. A value of every other type refuses it, naming what
    /// holds it, so a state saved after a widening is refused by a build from
    /// before it at its first absent value.
    #[test]
    fn a_saved_null_is_refused_where_the_type_is_not_optional() {
        let refusals = [
            i64::from_saved(&Value::Null, "due").expect_err("int64"),
            u32::from_saved(&Value::Null, "count").expect_err("uint32"),
            f64::from_saved(&Value::Null, "ratio").expect_err("float64"),
            bool::from_saved(&Value::Null, "late").expect_err("bool"),
            String::from_saved(&Value::Null, "title").expect_err("string"),
            bounded_string::<8, crate::portable::Heap>(&Value::Null, "label")
                .expect_err("a bounded string"),
            bounded_bytes::<8, crate::portable::Heap>(&Value::Null, "frame")
                .expect_err("a byte string"),
            Vec::<u8>::from_saved(&Value::Null, "levels").expect_err("a list"),
            record_field::<i64>(
                &json::parse(r#"{"due":null}"#).expect("JSON"),
                "item",
                "due",
            )
            .expect_err("a record's field"),
        ];
        for (refusal, what) in refusals.iter().zip([
            "'due'",
            "'count'",
            "'ratio'",
            "'late'",
            "'title'",
            "'label'",
            "'frame'",
            "'levels'",
            "'item.due'",
        ]) {
            assert!(
                refusal
                    .reason()
                    .contains(&format!("{what} is absent (null)")),
                "{refusal}"
            );
        }
        // A value of another kind keeps its own refusal.
        let text = i64::from_saved(&Value::Bool(true), "due").expect_err("a bool");
        assert!(text.reason().contains("is not a 64-bit"), "{text}");
    }

    /// A record as a machine holds one, which writes and reads itself as the
    /// generated `SavedValue` of a record does: an object of its fields, each read
    /// by the reader of its type, a text held to its bound.
    #[derive(Debug, Clone, PartialEq)]
    struct Item {
        id: u32,
        title: sce_portable_bytes::SceString<8, crate::portable::Heap>,
    }

    impl SavedValue for Item {
        fn to_saved(&self) -> Value {
            Value::Object(vec![
                ("id".to_string(), self.id.to_saved()),
                ("title".to_string(), self.title.to_saved()),
            ])
        }
        fn from_saved(value: &Value, what: &str) -> Result<Self, StateRefusal> {
            Ok(Self {
                id: record_field(value, what, "id")?,
                title: record_field(value, what, "title")?,
            })
        }
    }

    /// docs/adr/0055, step 9: an `optional<record:X>` is saved as `null` or as the
    /// record, an object of its fields, and read back absent from `null` and
    /// otherwise as the record is, held to the bounds of its fields.
    #[test]
    fn an_optional_record_is_saved_as_null_or_as_the_record_it_holds() {
        let item = Item {
            id: 2,
            title: sce_portable_bytes::SceString::<8, crate::portable::Heap>::from_text("beta")
                .expect("fits"),
        };
        assert_eq!(None::<Item>.to_saved(), Value::Null);
        assert_eq!(Some(item.clone()).to_saved(), item.to_saved());
        assert_eq!(Option::<Item>::from_saved(&Value::Null, "pick"), Ok(None));
        assert_eq!(
            Option::<Item>::from_saved(&item.to_saved(), "pick"),
            Ok(Some(item))
        );
        // A present record is held to its fields' bounds as a record is.
        let past = Option::<Item>::from_saved(&json_of(r#"{"id":3,"title":"too long!"}"#), "pick")
            .expect_err("past the bound");
        assert!(past.reason().contains("'pick.title'"), "{past}");
        assert!(past.reason().contains("past the 8"), "{past}");
    }

    /// docs/adr/0108, D8: a map is saved as the array of its entries in its
    /// order, each `[key, value]` as the key's and the value's own types write
    /// them, a record value as an object of its fields, and read back in that
    /// order under a seed of its own; a set as the array of its keys.
    #[test]
    fn a_map_is_saved_as_its_entries_in_order_and_read_back_in_it() {
        let mut amounts =
            crate::BoundedMap::<u32, i32, 3, crate::portable::Heap>::with_seed(crate::map_seed());
        assert_eq!(amounts.put(9, -2), crate::PutOutcome::Inserted);
        assert_eq!(amounts.put(7, 5), crate::PutOutcome::Inserted);
        assert_eq!(amounts.put(9, 3), crate::PutOutcome::Replaced);
        let saved = amounts.to_saved();
        assert_eq!(saved, json_of("[[9,3],[7,5]]"));
        let restored =
            crate::BoundedMap::<u32, i32, 3, crate::portable::Heap>::from_saved(&saved, "amounts")
                .expect("restores");
        assert_eq!(restored, amounts);
        assert_eq!(restored.get(&7), Some(&5));
        // A map a host keeps inline is saved and read back alike, into the
        // storage of the place it is read into.
        let inline = crate::BoundedMap::<u32, i32, 3, crate::Inline>::from_saved(&saved, "amounts")
            .expect("restores");
        assert_eq!(inline, amounts);
        assert_eq!(inline.to_saved(), saved);

        let mut items =
            crate::BoundedMap::<u32, Item, 2, crate::portable::Heap>::with_seed(crate::map_seed());
        let item = Item {
            id: 4,
            title: sce_portable_bytes::SceString::<8, crate::portable::Heap>::from_text("gate")
                .expect("fits"),
        };
        assert_eq!(items.put(4, item.clone()), crate::PutOutcome::Inserted);
        let saved = items.to_saved();
        assert_eq!(saved, json_of(r#"[[4,{"id":4,"title":"gate"}]]"#));
        let restored =
            crate::BoundedMap::<u32, Item, 2, crate::portable::Heap>::from_saved(&saved, "items")
                .expect("restores");
        assert_eq!(restored.get(&4), Some(&item));

        type Tag = sce_portable_bytes::SceString<8, crate::portable::Heap>;
        let mut tags =
            crate::BoundedSet::<Tag, 3, crate::portable::Heap>::with_seed(crate::map_seed());
        assert_eq!(
            tags.put(Tag::from_text("blue").expect("fits")),
            crate::PutOutcome::Inserted
        );
        assert_eq!(
            tags.put(Tag::from_text("red").expect("fits")),
            crate::PutOutcome::Inserted
        );
        let saved = tags.to_saved();
        assert_eq!(saved, json_of(r#"["blue","red"]"#));
        let restored =
            crate::BoundedSet::<Tag, 3, crate::portable::Heap>::from_saved(&saved, "tags")
                .expect("restores");
        assert_eq!(restored, tags);
    }

    /// docs/adr/0207, D4: a map whose type names its order is saved as its
    /// entries in that order, and a saved form that lists them in another is
    /// restored in the map's order, each entry placed as it is put, by a read
    /// into a new map and by one into a map that stands. The judge of a saved
    /// state holds it to its bound and to no key twice, as it holds any map.
    /// A set likewise.
    #[test]
    fn a_map_of_a_named_order_is_saved_and_restored_in_it() {
        struct Highest;
        impl crate::MapOrder<u32> for Highest {
            fn before(a: &u32, b: &u32) -> bool {
                a > b
            }
        }
        type Ranked = crate::BoundedMap<u32, i32, 3, crate::Inline, Highest>;
        let mut ranked = Ranked::with_seed(crate::map_seed());
        assert_eq!(ranked.put(2, 20), crate::PutOutcome::Inserted);
        assert_eq!(ranked.put(5, 50), crate::PutOutcome::Inserted);
        assert_eq!(ranked.put(3, 30), crate::PutOutcome::Inserted);
        let saved = ranked.to_saved();
        assert_eq!(saved, json_of("[[5,50],[3,30],[2,20]]"));
        let listed_otherwise = json_of("[[2,20],[5,50],[3,30]]");
        let restored = Ranked::from_saved(&listed_otherwise, "ranked").expect("restores");
        assert_eq!(restored, ranked);
        assert_eq!(restored.to_saved(), saved);
        let mut standing = Ranked::with_seed(crate::map_seed());
        assert_eq!(standing.put(9, 90), crate::PutOutcome::Inserted);
        standing
            .read_into(&listed_otherwise, "ranked")
            .expect("restores");
        assert_eq!(standing.to_saved(), saved);
        assert!(Ranked::judge_saved(&listed_otherwise, "ranked").is_ok());
        assert!(Ranked::judge_saved(&json_of("[[2,20],[2,21]]"), "ranked").is_err());
        assert!(Ranked::judge_saved(&json_of("[[1,1],[2,2],[3,3],[4,4]]"), "ranked").is_err());

        type Offered = crate::BoundedSet<u32, 3, crate::Inline, Highest>;
        let offered = Offered::from_saved(&json_of("[2,7,5]"), "offered").expect("restores");
        assert_eq!(offered.to_saved(), json_of("[7,5,2]"));
        assert!(Offered::judge_saved(&json_of("[2,7,5]"), "offered").is_ok());
        assert!(Offered::judge_saved(&json_of("[2,2]"), "offered").is_err());
    }

    /// docs/adr/0108, D8 and §2.15 "A byte string": a byte string a map holds as
    /// a key or a value is saved as its Latin-1 text, as a byte-string variable
    /// is, a zero byte and a byte above 0x7f among them, and read back whole; a
    /// set of byte strings likewise, and a key past its bound is refused.
    #[test]
    fn a_byte_string_in_a_map_is_saved_as_its_latin1_text() {
        type Key = crate::SceBytes<16, crate::portable::Heap>;
        type Blob = crate::SceBytes<4, crate::portable::Heap>;
        let key = Key::from_slice(&[0x00, 0x41, 0xff]).expect("fits");
        let blob = Blob::from_slice(&[0x80, 0x00]).expect("fits");
        let mut blobs =
            crate::BoundedMap::<Key, Blob, 2, crate::portable::Heap>::with_seed(crate::map_seed());
        assert_eq!(
            blobs.put(key.clone(), blob.clone()),
            crate::PutOutcome::Inserted
        );
        let saved = map_to_saved(&blobs, |k| bytes_to_saved(k), |v| bytes_to_saved(v));
        assert_eq!(
            saved,
            Value::Array(vec![Value::Array(vec![
                Value::Text("\u{0}A\u{ff}".to_string()),
                Value::Text("\u{80}\u{0}".to_string()),
            ])])
        );
        let restored: crate::BoundedMap<Key, Blob, 2, crate::portable::Heap> =
            map_from_saved(&saved, "blobs", bounded_bytes, bounded_bytes).expect("restores");
        assert_eq!(restored, blobs);
        assert_eq!(restored.get(&[0x00u8, 0x41, 0xff][..]), Some(&blob));

        let mut ids =
            crate::BoundedSet::<Key, 2, crate::portable::Heap>::with_seed(crate::map_seed());
        assert_eq!(ids.put(key), crate::PutOutcome::Inserted);
        let saved = set_to_saved(&ids, |k| bytes_to_saved(k));
        assert_eq!(
            saved,
            Value::Array(vec![Value::Text("\u{0}A\u{ff}".to_string())])
        );
        let restored: crate::BoundedSet<Key, 2, crate::portable::Heap> =
            set_from_saved(&saved, "ids", bounded_bytes).expect("restores");
        assert_eq!(restored, ids);
        let long = Value::Array(vec![Value::Text("x".repeat(17))]);
        assert!(set_from_saved::<Key, 2, crate::Inline, crate::PutOrder>(
            &long,
            "ids",
            bounded_bytes
        )
        .is_err());
    }

    /// docs/adr/0206, D4, D6 and D5 item 7: a map whose values lie in stripes is
    /// saved as a map of byte strings is, and read back into a machine opened
    /// with values that hold it; a count past the open limit and a value past
    /// the open width are refused as past the open, and a value past the build
    /// maximum, a key twice and a count past the type's bound as any map's are.
    /// The judge, which no open reaches, refuses only what no open could hold.
    #[test]
    fn a_map_in_stripes_is_restored_within_its_open_and_refused_past_it() {
        type Striped<'a> =
            crate::StripedMap<'a, u32, u8, 4, crate::LentIndexed<'a>, crate::PutOrder>;
        fn opened(
            runs: crate::open::StripedRuns<'_, u32, u8>,
            count: u32,
            width: u32,
        ) -> Striped<'_> {
            crate::open::striped_map::<u32, u8, 4, crate::PutOrder>(
                crate::map_seed(),
                ["slots", "cells", "values"],
                runs,
                count,
                width,
            )
            .expect("the runs hold the open")
        }
        let mut slots: [crate::LentIndexedSlot<u32, u32>; 3] =
            core::array::from_fn(|_| crate::LentIndexedSlot::empty());
        let mut cells = [crate::LentCell::EMPTY; 6];
        let mut values = [0u8; 12];
        let mut held = opened((&mut slots, &mut cells, &mut values), 3, 4);
        assert_eq!(held.put(5, &[0x00, 0xff]), Ok(crate::PutOutcome::Inserted));
        assert_eq!(held.put(6, b"abcd"), Ok(crate::PutOutcome::Inserted));
        let saved = striped_map_to_saved(&held, SavedValue::to_saved, bytes_to_saved);
        assert_eq!(saved, json_of("[[5,\"\\u0000\\u00ff\"],[6,\"abcd\"]]"));
        assert_eq!(
            striped_map_read_into(
                &mut held,
                &saved,
                "last",
                8,
                SavedValue::from_saved,
                latin1_bytes
            ),
            Ok(())
        );
        assert_eq!(held.get(&5u32), Some(&[0x00, 0xff][..]));
        assert_eq!(held.get(&6u32), Some(&b"abcd"[..]));
        assert_eq!(
            striped_map_judge::<u32, 4>(&saved, "last", 8, SavedValue::from_saved, latin1_bytes),
            Ok(())
        );

        // Opened for two entries of three bytes: both are past it.
        let mut slots: [crate::LentIndexedSlot<u32, u32>; 2] =
            core::array::from_fn(|_| crate::LentIndexedSlot::empty());
        let mut cells = [crate::LentCell::EMPTY; 4];
        let mut values = [0u8; 6];
        let mut small = opened((&mut slots, &mut cells, &mut values), 2, 3);
        let wide = striped_map_read_into(
            &mut small,
            &saved,
            "last",
            8,
            SavedValue::from_saved,
            latin1_bytes,
        )
        .expect_err("four bytes past a width of three");
        assert!(wide.is_past_open(), "{wide}");
        assert_eq!(
            wide.reason(),
            "'last[1][1]' holds 4 bytes, past the 3 the machine was opened with"
        );
        let many = json_of("[[1,\"a\"],[2,\"b\"],[3,\"c\"]]");
        let counted = striped_map_read_into(
            &mut small,
            &many,
            "last",
            8,
            SavedValue::from_saved,
            latin1_bytes,
        )
        .expect_err("three entries past a count of two");
        assert!(counted.is_past_open(), "{counted}");
        assert_eq!(
            counted.reason(),
            "'last' holds 3 entries, past the 2 the machine was opened with"
        );
        assert_eq!(
            striped_map_judge::<u32, 4>(&many, "last", 8, SavedValue::from_saved, latin1_bytes),
            Ok(()),
            "no open reaches the judge, and the type holds three"
        );

        // What no open could hold is refused as any map's is, not as past it.
        for (refused, said) in [
            (
                "[[1,\"a\"],[1,\"b\"]]",
                "'last[1]' holds a key an entry before it holds",
            ),
            (
                "[[1,\"aaaaaaaaa\"]]",
                "'last[0][1]' holds 9 bytes, past the 8 it is bounded by",
            ),
            (
                "[[1,\"a\"],[2,\"b\"],[3,\"c\"],[4,\"d\"],[5,\"e\"]]",
                "'last' holds 5 entries, past the 4 it is bounded by",
            ),
        ] {
            let refused = json_of(refused);
            let read = striped_map_read_into(
                &mut held,
                &refused,
                "last",
                8,
                SavedValue::from_saved,
                latin1_bytes,
            )
            .expect_err("no map of the type holds it");
            assert!(!read.is_past_open(), "{read}");
            assert!(read.reason().contains(said), "{read}");
            let judged = striped_map_judge::<u32, 4>(
                &refused,
                "last",
                8,
                SavedValue::from_saved,
                latin1_bytes,
            )
            .expect_err("the judge refuses it too");
            assert!(judged.reason().contains(said), "{judged}");
        }
        assert!(!StateRefusal::new("any").is_past_open());
        assert!(StateRefusal::past_open("x", 2, 1, "entries")
            .within("invokes[0].session")
            .is_past_open());
    }

    /// docs/adr/0108, D8: a saved map with more entries than its bound, or with
    /// a key twice, is refused as a saved list with too many elements is, and so
    /// is an entry that is no `[key, value]`; a saved set likewise.
    #[test]
    fn a_saved_map_past_its_bound_or_with_a_key_twice_is_refused() {
        type Slots = crate::BoundedMap<u8, u8, 2, crate::portable::Heap>;
        let past = Slots::from_saved(&json_of("[[1,1],[2,2],[3,3]]"), "slots")
            .expect_err("past its bound");
        assert!(
            past.reason()
                .contains("'slots' holds 3 entries, past the 2 it is bounded by"),
            "{past}"
        );
        let twice = Slots::from_saved(&json_of("[[1,1],[1,2]]"), "slots").expect_err("a key twice");
        assert!(
            twice
                .reason()
                .contains("'slots[1]' holds a key an entry before it holds"),
            "{twice}"
        );
        let lone = Slots::from_saved(&json_of("[[1]]"), "slots").expect_err("no value");
        assert!(lone.reason().contains("'slots[0]'"), "{lone}");
        assert!(Slots::from_saved(&json_of("[[1,300]]"), "slots").is_err());
        assert!(Slots::from_saved(&json_of("{}"), "slots").is_err());

        type Tags = crate::BoundedSet<
            sce_portable_bytes::SceString<8, crate::portable::Heap>,
            2,
            crate::portable::Heap,
        >;
        assert!(Tags::from_saved(&json_of(r#"["red","red"]"#), "tags").is_err());
        assert!(Tags::from_saved(&json_of(r#"["red","blue","green"]"#), "tags").is_err());
        assert!(Tags::from_saved(&json_of(r#"["red","blue"]"#), "tags").is_ok());
    }

    /// docs/adr/0175, D2: a saved map, a set and a field of a saved record are
    /// judged by what reads them and refused as their readers refuse them,
    /// though what a judge reads is held on the heap and not in the storage
    /// the variable's type names: a map past its bound or with a key twice, a
    /// set with a key twice, a field past its bound or missing.
    #[test]
    fn a_judged_map_set_or_record_field_is_refused_as_its_reader_refuses_it() {
        type Slots = crate::BoundedMap<u8, u8, 2, crate::Inline>;
        let slots = core::marker::PhantomData::<Slots>;
        let judge = |text: &str| {
            map_judge(
                slots,
                &json_of(text),
                "slots",
                u8::from_saved,
                u8::from_saved,
            )
        };
        assert_eq!(judge("[[1,1],[2,2]]"), Ok(()));
        let past = judge("[[1,1],[2,2],[3,3]]").expect_err("past its bound");
        assert!(
            past.reason()
                .contains("'slots' holds 3 entries, past the 2 it is bounded by"),
            "{past}"
        );
        let twice = judge("[[1,1],[1,2]]").expect_err("a key twice");
        assert!(
            twice
                .reason()
                .contains("'slots[1]' holds a key an entry before it holds"),
            "{twice}"
        );
        assert!(judge("[[1,300]]").is_err());
        assert_eq!(
            Slots::judge_saved(&json_of("[[1,1],[2,2]]"), "slots"),
            Ok(())
        );
        assert!(Slots::judge_saved(&json_of("[[1,1],[1,2]]"), "slots").is_err());

        type Tag = sce_portable_bytes::SceString<8, crate::Inline>;
        type Tags = crate::BoundedSet<Tag, 2, crate::Inline>;
        let tags = core::marker::PhantomData::<Tags>;
        assert_eq!(
            set_judge(tags, &json_of(r#"["red","blue"]"#), "tags", Tag::from_saved),
            Ok(())
        );
        assert!(set_judge(tags, &json_of(r#"["red","red"]"#), "tags", Tag::from_saved).is_err());
        assert!(Tags::judge_saved(&json_of(r#"["red","blue","green"]"#), "tags").is_err());

        fn title(item: &Item) -> &sce_portable_bytes::SceString<8, crate::portable::Heap> {
            &item.title
        }
        assert_eq!(
            record_field_judged(
                title,
                &json_of(r#"{"id":3,"title":"beta"}"#),
                "pick",
                "title"
            ),
            Ok(())
        );
        let long = record_field_judged(
            title,
            &json_of(r#"{"id":3,"title":"too long!"}"#),
            "pick",
            "title",
        )
        .expect_err("past the bound");
        assert!(long.reason().contains("'pick.title'"), "{long}");
        assert!(long.reason().contains("past the 8"), "{long}");
        let missing = record_field_judged(title, &json_of(r#"{"id":3}"#), "pick", "title")
            .expect_err("no title");
        assert!(
            missing.reason().contains("'pick' has no field 'title'"),
            "{missing}"
        );
    }

    /// docs/adr/0108, D12: a map whose value is a map is saved as its entries
    /// in order, each inner map as its own entries in its order, and read back
    /// whole, by the values' own readers or by readers handed to
    /// `map_from_saved` and `map_to_saved`, in any storage. An inner map
    /// with a key twice, or past its bound, is refused naming its place, as an
    /// outer one is; one key under two outer keys is two entries. A map whose
    /// value is a list is saved and read back alike, each list held to its
    /// bound.
    #[test]
    fn a_map_of_maps_is_saved_nested_and_an_inner_key_twice_is_refused() {
        type Faces = crate::BoundedMap<u32, u8, 2, crate::portable::Heap>;
        type Regions = crate::BoundedMap<u32, Faces, 2, crate::portable::Heap>;
        let mut regions = Regions::with_seed(crate::map_seed());
        let inner_seed = regions.derived_seed(1);
        let mut north = Faces::with_seed(inner_seed);
        assert_eq!(north.put(9, 1), crate::PutOutcome::Inserted);
        assert_eq!(north.put(3, 2), crate::PutOutcome::Inserted);
        assert_eq!(regions.put(5, north), crate::PutOutcome::Inserted);
        assert_eq!(
            regions.put(4, Faces::with_seed(inner_seed)),
            crate::PutOutcome::Inserted
        );
        let saved = regions.to_saved();
        assert_eq!(saved, json_of("[[5,[[9,1],[3,2]]],[4,[]]]"));
        let restored = Regions::from_saved(&saved, "regions").expect("restores");
        assert_eq!(restored, regions);
        assert!(restored
            .get(&5u32)
            .expect("held")
            .iter()
            .map(|(face, weight)| (*face, *weight))
            .eq([(9, 1), (3, 2)]));
        assert_eq!(restored.get(&4u32).map(|faces| faces.len()), Some(0));

        let read: Regions = map_from_saved(&saved, "regions", u32::from_saved, |inner, what| {
            map_from_saved(inner, what, u32::from_saved, u8::from_saved)
        })
        .expect("restores through the readers");
        assert_eq!(read, regions);
        let written = map_to_saved(&regions, SavedValue::to_saved, |faces| {
            map_to_saved(faces, SavedValue::to_saved, SavedValue::to_saved)
        });
        assert_eq!(written, saved);
        type InlineRegions =
            crate::BoundedMap<u32, crate::BoundedMap<u32, u8, 2, crate::Inline>, 2, crate::Inline>;
        let inline = InlineRegions::from_saved(&saved, "regions").expect("restores inline");
        assert_eq!(inline.to_saved(), saved);
        type LinearRegions =
            crate::BoundedMap<u32, crate::BoundedMap<u32, u8, 2, crate::Linear>, 2, crate::Linear>;
        let linear = LinearRegions::from_saved(&saved, "regions").expect("restores with no index");
        assert_eq!(linear.to_saved(), saved);
        assert!(linear
            .get(&5u32)
            .expect("held")
            .iter()
            .map(|(face, weight)| (*face, *weight))
            .eq([(9, 1), (3, 2)]));

        // docs/adr/0154, D1: a map whose host lends its slots writes the saved
        // form an inline map of the same entries writes, in their order, and
        // a host restores it by putting the entries a map read back holds.
        type Weights = crate::BoundedMap<u32, u8, 4, crate::Inline>;
        let faces_saved = json_of("[[7,1],[3,2],[9,3]]");
        let faces = Weights::from_saved(&faces_saved, "faces").expect("restores");
        let mut slots: [crate::LentIndexedSlot<u32, u8>; 3] =
            core::array::from_fn(|_| crate::LentIndexedSlot::empty());
        let mut cells = [crate::LentCell::EMPTY; 6];
        let mut lent = crate::BoundedMap::<u32, u8, 4, crate::LentIndexed<'_>>::over(
            crate::MapSeed::from_halves(1, 2),
            &mut slots,
            &mut cells,
        )
        .expect("three slots within the bound");
        for (face, weight) in faces.iter() {
            assert_eq!(lent.put(*face, *weight), crate::PutOutcome::Inserted);
        }
        assert_eq!(
            map_to_saved(&lent, SavedValue::to_saved, SavedValue::to_saved),
            faces_saved
        );
        let mut few: [crate::LentSlot<u32, u8>; 3] =
            core::array::from_fn(|_| crate::LentSlot::empty());
        let mut scanned = crate::BoundedMap::<u32, u8, 4, crate::Lent<'_>>::over(
            crate::MapSeed::from_halves(1, 2),
            &mut few,
        )
        .expect("three slots within the bound");
        for (face, weight) in faces.iter() {
            assert_eq!(scanned.put(*face, *weight), crate::PutOutcome::Inserted);
        }
        assert_eq!(
            map_to_saved(&scanned, SavedValue::to_saved, SavedValue::to_saved),
            faces_saved
        );

        let twice = Regions::from_saved(&json_of("[[5,[[9,1],[9,2]]]]"), "regions")
            .expect_err("an inner key twice");
        assert!(
            twice
                .reason()
                .contains("'regions[0][1][1]' holds a key an entry before it holds"),
            "{twice}"
        );
        let past = Regions::from_saved(&json_of("[[5,[[1,1],[2,2],[3,3]]]]"), "regions")
            .expect_err("an inner map past its bound");
        assert!(
            past.reason()
                .contains("'regions[0][1]' holds 3 entries, past the 2 it is bounded by"),
            "{past}"
        );
        let apart = Regions::from_saved(&json_of("[[5,[[9,1]]],[4,[[9,1]]]]"), "regions")
            .expect("one inner key under two outer keys");
        assert_eq!(apart.len(), 2);

        type Rings = crate::BoundedMap<
            u32,
            crate::BoundedList<u16, 3, crate::portable::Heap>,
            2,
            crate::portable::Heap,
        >;
        let saved = json_of("[[1,[4,5]],[2,[]]]");
        let rings = Rings::from_saved(&saved, "rings").expect("restores");
        assert_eq!(
            rings.get(&1u32).map(|ring| ring.as_slice()),
            Some(&[4u16, 5][..])
        );
        assert_eq!(rings.to_saved(), saved);
        assert!(Rings::from_saved(&json_of("[[1,[1,2,3,4]]]"), "rings").is_err());
    }

    /// A `null` where the restoring build holds a record that is never absent is
    /// refused naming the variable, as every `null` is; a record that lacks a field
    /// keeps its own refusal.
    #[test]
    fn a_saved_null_is_refused_where_a_record_is_not_optional() {
        let absent = Item::from_saved(&Value::Null, "draft").expect_err("a record");
        assert!(
            absent
                .reason()
                .contains("'draft' is absent (null), and its type is not optional"),
            "{absent}"
        );
        let lacking = Item::from_saved(&json_of(r#"{"id":2}"#), "draft").expect_err("no title");
        assert!(
            lacking.reason().contains("'draft' has no field 'title'"),
            "{lacking}"
        );
    }

    /// A variable that holds a record of a schema that grew may hold none: a
    /// `null` is left for the variable's own read, which is optional, to take, and
    /// the list beside it grows as it does.
    #[test]
    fn a_holder_that_holds_no_record_is_left_as_it_is_by_a_later_revision() {
        let saved = reading_state(FIRST_SHAPE, "null", r#"[{"level":1}]"#, "");
        let grown = upgrade(&saved, &READING_SHAPE).expect("an absent record restores");
        assert_eq!(grown.variable("last"), Ok(&Value::Null));
        assert_eq!(
            grown.variable("seen"),
            Ok(&json_of(r#"[{"level":1,"urgent":true,"note":7}]"#))
        );
    }

    #[test]
    fn a_value_that_is_not_finite_is_written_as_a_text_json_can_hold() {
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let saved = x.to_saved();
            assert!(matches!(saved, Value::Text(_)), "{saved:?}");
            let back = f64::from_saved(&saved, "x").expect("reads back");
            assert!(back == x || (back.is_nan() && x.is_nan()), "{back}");
        }
        assert_eq!(1.5f32.to_saved(), Value::Number("1.5".to_string()));
    }

    #[test]
    fn a_decimal_is_saved_as_its_canonical_text_and_read_back_from_no_other() {
        use sce_portable_bytes::decimal::{Decimal, Decimal128, Decimal32, Decimal64};
        type Amount = Decimal32<9, 2>;
        let amount = Amount::from_coefficient(-250).expect("a value of nine digits");
        let saved = amount.to_saved();
        assert_eq!(saved, Value::Text("-2.50".to_string()));
        assert_eq!(Amount::from_saved(&saved, "x").expect("reads back"), amount);
        // Another scale, a sign zero has not, a number and an absent value are
        // each refused, naming the variable.
        for refused in [
            Value::Text("-2.5".to_string()),
            Value::Text("-0.00".to_string()),
            Value::Text("12345678.00".to_string()),
            Value::Number("2.50".to_string()),
            Value::Null,
        ] {
            let why = Amount::from_saved(&refused, "x").expect_err("no canonical text");
            assert!(why.to_string().contains("'x'"), "{why}");
        }
        // The other two carriers write theirs so too, to the last digit.
        let whole = Decimal64::<18, 0>::from_coefficient(10i128.pow(18) - 1).expect("18 digits");
        assert_eq!(whole.to_saved(), Value::Text("9".repeat(18)));
        let most = Decimal128::<38, 38>::from_coefficient(1).expect("38 digits");
        let saved = most.to_saved();
        assert_eq!(saved, Value::Text(format!("0.{}1", "0".repeat(37))));
        assert_eq!(
            Decimal128::from_saved(&saved, "x").expect("reads back"),
            most
        );
    }

    #[test]
    fn a_32_bit_real_is_written_as_the_64_bit_real_it_widens_to() {
        // The binary32 nearest 0.3 is not 0.3: a reader that holds a JSON number
        // as a double must find the value the machine holds.
        let single = 0.3f32;
        assert_eq!(
            single.to_saved(),
            Value::Number("0.30000001192092896".to_string())
        );
        assert_eq!(
            f32::from_saved(&single.to_saved(), "x").expect("reads back"),
            single
        );
    }

    #[test]
    fn schema_file_declares_status() {
        for text in [
            include_str!("../../../../schemas/sce-saved-state.v1.schema.json"),
            include_str!("../../../../schemas/sce-saved-state.v2.schema.json"),
            include_str!("../../../../schemas/sce-saved-state.v3.schema.json"),
            include_str!("../../../../schemas/sce-saved-state.v4.schema.json"),
            include_str!("../../../../schemas/sce-saved-state.v5.schema.json"),
        ] {
            let schema = json::parse(text).expect("the schema is JSON");
            assert_eq!(
                schema.member("x-sce-schema-status"),
                Some(&Value::Text(SCHEMA_STATUS.to_string())),
                "SCHEMA_STATUS and every format's schema header move together \
                 (SCE_WIRE_CONTRACTS.md)"
            );
        }
    }

    /// A link's table is read as written, and nothing else is: an empty
    /// `links`, an entry without its two members, and a generation with a
    /// leading zero or past 64 bits are refused, each named by its place.
    /// Turns red if the reader takes a generation as a token, which stops at
    /// the signed range and would refuse a retired entry's.
    #[test]
    fn a_link_table_is_read_as_written_and_nothing_else_is() {
        let with_links = |links: &str| {
            format!(
                r#"{{"format":1,"shape":"d","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[],"invokes":[],"hostinvokes":[],"hostinvoketoken":"0","sendseq":"0","external":[],"links":{links}}}"#
            )
        };
        let read = SavedState::from_json(&with_links(
            r#"{"dialed":[{"generation":"18446744073709551615","open":false}]}"#,
        ))
        .expect("a retired entry is a table's");
        assert_eq!(
            read.links,
            vec![(
                "dialed".to_string(),
                vec![crate::link_table::LinkEntry {
                    generation: u64::MAX,
                    open: false,
                }]
            )]
        );
        for (links, named) in [
            ("{}", "'links' names no link"),
            ("[]", "'links' is not an object"),
            (r#"{"dialed":{}}"#, "'links.dialed' is not an array"),
            (
                r#"{"dialed":[{"open":true}]}"#,
                "'links.dialed[0]' has no 'generation' text",
            ),
            (
                r#"{"dialed":[{"generation":"1"}]}"#,
                "'links.dialed[0]' has no 'open' boolean",
            ),
            (
                r#"{"dialed":[{"generation":"01","open":true}]}"#,
                "'links.dialed[0].generation' (01)",
            ),
            (
                r#"{"dialed":[{"generation":"18446744073709551616","open":true}]}"#,
                "'links.dialed[0].generation' (18446744073709551616)",
            ),
        ] {
            let refusal = SavedState::from_json(&with_links(links)).expect_err(links);
            assert!(refusal.reason().contains(named), "{links}: {refusal}");
        }
    }

    #[test]
    fn another_format_is_refused() {
        // A format of the future is refused by its `format`, before anything
        // else is read: this text holds nothing else a reader could take.
        let text = r#"{"format":6,"shape":"d","configuration":[],"current":"s","variables":{},"history":{},"external":[]}"#;
        let refusal = SavedState::from_json(text).expect_err("format 6");
        assert_eq!(
            refusal.reason(),
            "the saved state is format 6, and this runtime reads formats 1, 2, 3, 4 and 5"
        );
        // The member as it is written, a text included.
        let refusal = SavedState::from_json(&text.replacen("6", "\"5\"", 1)).expect_err("a text");
        assert_eq!(
            refusal.reason(),
            "the saved state is format \"5\", and this runtime reads formats 1, 2, 3, 4 and 5"
        );
    }

    /// Every field is always present: a state saved with no history says so
    /// with `{}`, and one that does not say is not this format.
    #[test]
    fn a_saved_state_with_no_history_field_is_refused() {
        let text = r#"{"format":1,"shape":"d","configuration":[],"current":"s","variables":{},"external":[]}"#;
        let refusal = SavedState::from_json(text).expect_err("no history");
        assert!(refusal.reason().contains("'history'"), "{refusal}");
    }

    #[test]
    fn a_history_that_is_not_a_list_of_state_ids_is_refused() {
        let wrong = r#"{"format":1,"shape":"d","configuration":[],"current":"s","variables":{},"history":{"h":"a"},"pending":[],"external":[]}"#;
        let refusal = SavedState::from_json(wrong).expect_err("not an array");
        assert!(refusal.reason().contains("history.h"), "{refusal}");
    }

    /// Every field is always present: a state with nothing waiting says so with
    /// `[]`, and one that does not say is not this format.
    #[test]
    fn a_saved_state_with_no_pending_field_is_refused() {
        let text = r#"{"format":1,"shape":"d","configuration":[],"current":"s","variables":{},"history":{},"external":[]}"#;
        let refusal = SavedState::from_json(text).expect_err("no pending");
        assert!(refusal.reason().contains("'pending'"), "{refusal}");
    }

    fn with_pending(pending: &str) -> String {
        format!(
            r#"{{"format":1,"shape":"d","configuration":[],"current":"s","variables":{{}},"history":{{}},"pending":[{pending}],"external":[]}}"#
        )
    }

    #[test]
    fn a_due_that_is_not_a_whole_number_of_milliseconds_is_refused() {
        for due in [
            "\"soon\"",
            "\"-1\"",
            "\"+5\"",
            "\"1.5\"",
            // One past the largest value a signed 64-bit reader holds.
            "\"9223372036854775808\"",
            // A number where a text belongs: the format writes a moment as a text.
            "5000",
        ] {
            let text = with_pending(&format!(
                r#"{{"due":{due},"act":"raise","event":"e","data":"","sendid":"","origin":""}}"#
            ));
            let refusal = SavedState::from_json(&text).expect_err(due);
            assert!(
                refusal.reason().contains("pending[0].due"),
                "{due}: {refusal}"
            );
        }
    }

    #[test]
    fn a_send_that_is_none_of_the_three_acts_is_refused() {
        let text = with_pending(r#"{"due":"1","act":"parent","event":"e"}"#);
        let refusal = SavedState::from_json(&text).expect_err("not an act");
        assert!(refusal.reason().contains("pending[0].act"), "{refusal}");
    }

    #[test]
    fn a_host_send_whose_params_are_not_lists_of_texts_is_refused() {
        let send = |params: &str| {
            with_pending(&format!(
                r#"{{"due":"1","act":"host","type":"t","event":"e","target":"","content":"","params":{params},"sendid":"","data":"","invokeid":""}}"#
            ))
        };
        for params in [r#"{"p":"v"}"#, r#"{"p":[1]}"#, r#"["p"]"#] {
            let refusal = SavedState::from_json(&send(params)).expect_err(params);
            assert!(
                refusal.reason().contains("pending[0].params"),
                "{params}: {refusal}"
            );
        }
    }

    // ── a declared migration (docs/adr/0109, D11) ──

    const FROM: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const FROM_REVISED: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
    const TO: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const TO_REVISED: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
    const LATER: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

    /// What a generated conversion of a flag held as a number to a bool does.
    fn flag_of(old: &Value, what: &str) -> Result<Value, StateRefusal> {
        Ok(Value::Bool(u8::from_saved(old, what)? > 0))
    }

    /// A step that carries every part of a session it can.
    const EVERY_PART: MigrationStep = MigrationStep {
        from: FROM,
        from_revised: FROM_REVISED,
        to: TO,
        to_revised: TO_REVISED,
        states: &[
            Renamed {
                from: "waiting",
                to: "pending",
            },
            Renamed {
                from: "legacy",
                to: "idle",
            },
        ],
        histories: &[Renamed {
            from: "h",
            to: "remembered",
        }],
        dropped_histories: &["gone"],
        invokes: &[Renamed {
            from: "worker",
            to: "helper",
        }],
        dropped_invokes: &["poller"],
        events: &[Renamed {
            from: "tock",
            to: "tick",
        }],
        data: &[Renamed {
            from: "count",
            to: "attempts",
        }],
        dropped_data: &["scratch"],
        widened_to_text: &["total"],
        added_data: &[AddedData {
            id: "ceiling",
            value: "16",
        }],
        converted: &[ConvertedData {
            data: "flag",
            convert: flag_of,
        }],
    };

    /// A running child of `id`, started under the id the document gives it.
    fn child(id: &str) -> SavedChild {
        SavedChild {
            id: id.to_string(),
            start: 1,
            invoke_id: id.to_string(),
            document: id.to_string(),
            session: session('f', &format!("root.{id}"), Vec::new()),
        }
    }

    /// A session an earlier version saved under [`FROM`], holding something of
    /// every part [`EVERY_PART`] carries.
    fn earlier() -> SavedState {
        SavedState {
            shape: FROM.to_string(),
            configuration: vec!["outer".to_string(), "waiting".to_string()],
            current: "waiting".to_string(),
            variables: vec![
                ("count".to_string(), 3u32.to_saved()),
                ("scratch".to_string(), 1u8.to_saved()),
                ("total".to_string(), (-6i32).to_saved()),
                ("flag".to_string(), 1u8.to_saved()),
            ],
            history: vec![
                ("gone".to_string(), vec!["legacy".to_string()]),
                ("h".to_string(), vec!["waiting".to_string()]),
            ],
            pending: vec![
                SavedSend {
                    due: 5,
                    act: SavedAct::Raise {
                        event: "tock".to_string(),
                        data: String::new(),
                        send_id: String::new(),
                        sender: "root".to_string(),
                    },
                },
                SavedSend {
                    due: 6,
                    act: SavedAct::Child {
                        invoke_id: "poller".to_string(),
                        event: "poll".to_string(),
                        data: String::new(),
                        send_id: String::new(),
                        sender: "root".to_string(),
                    },
                },
            ],
            invokes: SavedInvokes::Resumed(vec![child("poller"), child("worker")]),
            session_id: "root".to_string(),
            incarnation: None,
            invoke_starts: vec![("poller".to_string(), 1), ("worker".to_string(), 2)],
            host_invokes: vec![SavedHostInvoke {
                processor_type: "x-fetch".to_string(),
                invoke_id: "poller".to_string(),
                start: 1,
                ..SavedHostInvoke::default()
            }],
            host_invoke_starts: vec![("poller".to_string(), 1)],
            host_invoke_token: 0,
            auto_send_seq: 0,
            external: Vec::new(),
            links: Vec::new(),
            revisions: Vec::new(),
            features: None,
        }
    }

    #[test]
    fn a_step_carries_every_part_of_a_session_by_name() {
        let migrated = migrate(&earlier(), &[EVERY_PART])
            .expect("the step applies")
            .expect("a state of its `from`");
        assert_eq!(migrated.shape, TO, "the state is left at the step's `to`");
        assert_eq!(migrated.configuration, vec!["outer", "pending"]);
        assert_eq!(migrated.current, "pending");
        assert_eq!(
            migrated.history,
            vec![("remembered".to_string(), vec!["pending".to_string()])],
            "a history renamed records the renamed state, and one of a removed state is let go"
        );
        assert_eq!(migrated.invokes.ids(), vec!["helper"]);
        let SavedInvokes::Resumed(children) = &migrated.invokes else {
            panic!("a tree stays a tree");
        };
        assert_eq!(children[0].invoke_id, "helper", "an id the document gave");
        assert_eq!(migrated.invoke_starts, vec![("helper".to_string(), 2)]);
        assert!(
            migrated.host_invokes.is_empty() && migrated.host_invoke_starts.is_empty(),
            "a dropped invocation ends without a start: {:?}",
            migrated.host_invokes
        );
        assert_eq!(
            migrated.pending.len(),
            1,
            "a send to a dropped child goes with it"
        );
        assert!(
            matches!(&migrated.pending[0].act, SavedAct::Raise { event, .. } if event == "tick"),
            "{:?}",
            migrated.pending
        );
        assert_eq!(
            migrated.variables,
            vec![
                ("attempts".to_string(), Value::Number("3".to_string())),
                ("total".to_string(), Value::Text("-6".to_string())),
                ("flag".to_string(), Value::Bool(true)),
                ("ceiling".to_string(), Value::Number("16".to_string())),
            ]
        );
    }

    #[test]
    fn a_step_applies_to_the_shape_it_starts_from_and_no_other() {
        let revised = SavedState {
            shape: FROM_REVISED.to_string(),
            ..earlier()
        };
        let migrated = migrate(&revised, &[EVERY_PART])
            .expect("applies")
            .expect("a state that names revisions is of the revised `from`");
        assert_eq!(migrated.shape, TO_REVISED);

        let other = SavedState {
            shape: LATER.to_string(),
            ..earlier()
        };
        assert_eq!(
            migrate(&other, &[EVERY_PART]),
            Ok(None),
            "no step starts from it"
        );

        let format_1 = SavedState {
            invokes: SavedInvokes::Restarted(vec!["worker".to_string()]),
            session_id: String::new(),
            ..earlier()
        };
        assert_eq!(
            migrate(&format_1, &[EVERY_PART]),
            Ok(None),
            "a format-1 state names its shape in a spelling no shape file holds"
        );
    }

    #[test]
    fn the_steps_of_a_chain_are_applied_in_order() {
        const NEXT: MigrationStep = MigrationStep {
            from: TO,
            from_revised: TO_REVISED,
            to: LATER,
            to_revised: LATER,
            states: &[Renamed {
                from: "pending",
                to: "queued",
            }],
            histories: &[],
            dropped_histories: &[],
            invokes: &[],
            dropped_invokes: &[],
            events: &[],
            data: &[],
            dropped_data: &[],
            widened_to_text: &[],
            added_data: &[],
            converted: &[],
        };
        let migrated = migrate(&earlier(), &[EVERY_PART, NEXT])
            .expect("applies")
            .expect("both steps apply");
        assert_eq!(migrated.shape, LATER);
        assert_eq!(
            migrated.current, "queued",
            "the second step reads what the first left"
        );
    }

    #[test]
    fn a_state_that_already_holds_a_variable_the_step_adds_is_refused() {
        let mut held = earlier();
        held.variables
            .push(("ceiling".to_string(), 3u32.to_saved()));
        let refusal = migrate(&held, &[EVERY_PART]).expect_err("no earlier version held it");
        assert!(refusal.reason().contains("'ceiling'"), "{refusal}");
    }

    #[test]
    fn upgrade_migrates_before_it_judges_the_shape() {
        let shape = SavedShape {
            first: "",
            revised: "",
            format2_first: TO,
            format2_revised: TO_REVISED,
            legacy: &[],
            records: &[],
            enums: &[],
            features: None,
            migrations: &[EVERY_PART],
        };
        let upgraded = upgrade(&earlier(), &shape).expect("carried to this machine's shape");
        assert_eq!(upgraded.shape, TO);
        let unmigrated = SavedShape {
            migrations: &[],
            ..shape
        };
        let refusal = upgrade(&earlier(), &unmigrated).expect_err("of another shape");
        assert!(
            refusal.reason().contains("of a document of shape"),
            "{refusal}"
        );
    }
}
