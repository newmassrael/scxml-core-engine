// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The changelogs of the values a session publishes, as a server keeps them for their subscribers
//! (ADR 0152, D2 and D3; docs/formal/Subscriptions.tla).
//!
//! A subscriber to a value is owed its latest state, not its history: the value has one writer,
//! so its states are ordered by a version, and a reader that holds an earlier version converges by
//! being given what changed since (delta-state replication, Almeida, Shoker and Baquero 2018), or
//! the whole value when that is no longer known. For each value of a session that has a
//! subscriber, and for a view each viewer that has one, the store keeps its **changelog**:
//!
//! * **Rows by key**, each its bytes and the **version** at which it last changed: the session's
//!   version, which the write that changed it gave ([`Write::values`]), so a version is never
//!   given twice. A row given with the bytes it holds keeps its version: nothing is written for
//!   bytes that did not change, and nothing is owed for them.
//! * **Removal markers**: a key removed is kept as a marker with the version and the moment of the
//!   write that removed it, until it lapses ([`Markers::retention_ms`]) or, the oldest first, the
//!   changelog holds more than [`Markers::tombstones`] of them. The **floor** is the version of
//!   the newest marker dropped: below it the changelog cannot say what was removed (Kafka's
//!   compacted topics and their `delete.retention.ms`).
//! * **A generation**, 16 bytes its writer drew from the operating system's random source when it
//!   started the changelog ([`Edit::Start`]). A changelog started again has a new one, and a
//!   version of another generation means nothing in it.
//! * **The grants of the blobs its rows name** (ADR 0153, D3 and D4): each row keeps the addresses
//!   its value names, given by the write that keeps the row and ended by the write that changes or
//!   removes it, starts its changelog again or drops it ([`ValueStore::held`]).
//!
//! The changelog is written by the write that keeps the session's checkpoint, so it is durable
//! exactly when the state that made it is, and a restart keeps every version; a removal of the
//! session drops each of its changelogs. What a subscriber is owed for the cursor its client holds
//! is read in one transaction ([`ValueStore::owed`]): the rows and markers above a version it
//! holds whole, or a page of a reset, which the client continues by the key it ended at
//! (Kubernetes' list read in chunks, continued by a token its client holds).
//!
//! **The keys of a changelog have one order, which the store fixes**: every read of the store
//! answers by it, whatever keys are kept or removed between two reads, and it says nothing of what
//! the keys mean (a store that keeps them in the clear orders them by their bytes, one that seals
//! them by their entries). So a row the changelog holds from a reset's first page to its last is
//! read by exactly one of its pages, whatever rows are added, changed or removed before the place
//! the reset is read to, or after it.
//!
//! A store that wraps another and seals what it keeps (ADR 0109, D8) gives it a row under the
//! entry of its key, with a digest of its bytes to compare and the records of both beside them
//! ([`Row::sealed_key`], [`Row::sealed`]). A re-seal pass writes the records again
//! ([`ValueStore::reseal_value_row`]).
//!
//! [`Write::values`]: crate::Write::values

use std::error::Error;
use std::fmt;

use crate::{Failure, SessionStore};

/// A changelog's generation: 16 bytes its writer drew from the operating system's random source
/// when it started it, as a mailbox's incarnation is drawn (`SCE_MESH.md` section 22.3).
pub type Generation = [u8; 16];

/// A blob's address: the SHA-256 of its bytes (ADR 0153, D1).
pub type Address = [u8; 32];

/// Which changelog of a session: the value it publishes and the viewer whose value it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Published<'a> {
    /// The name of the published variable or of the view's variable (ADR 0152, D1).
    pub value: &'a str,
    /// The viewer whose value it is, for a view with a viewer (ADR 0151, D9); the empty text for a
    /// value every subscriber is given the same.
    pub viewer: &'a str,
}

/// One row a write keeps: its key, its bytes, and the addresses of the blobs its value names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    /// The row's key: a view's result key, a map's entry key, or the empty key of a value that is
    /// one row. In a store that wraps another, the entry of the key.
    pub key: &'a [u8],
    /// The row's value, as its deterministic bytes (ADR 0101). The store does not read them, but
    /// compares them with the bytes it holds. In a store that wraps another, a digest of them that
    /// is the same for the same bytes, since two records of one value are not.
    pub bytes: &'a [u8],
    /// The address of each blob the value names, in the order of the fields that name them: the
    /// row holds a grant of each.
    pub blobs: &'a [Address],
    /// What a store that wraps another and seals what it keeps (ADR 0109, D8) keeps the row's key
    /// in, sealed; empty for a row given in the clear. It is kept with the key, for its marker too,
    /// and no store compares it.
    pub sealed_key: &'a [u8],
    /// What such a store keeps the row's value in, sealed; empty for a row given in the clear. It
    /// is written with the bytes, kept while they are, and ends with them.
    pub sealed: &'a [u8],
}

impl<'a> Row<'a> {
    /// The row of `key` holding `bytes`, which name the blobs at `blobs`, in the clear.
    pub const fn new(key: &'a [u8], bytes: &'a [u8], blobs: &'a [Address]) -> Self {
        Self {
            key,
            bytes,
            blobs,
            sealed_key: &[],
            sealed: &[],
        }
    }
}

/// How long a changelog keeps its removal markers (ADR 0152, D8). Neither has a default: both are
/// the deployment's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Markers {
    /// `tombstones`: the most markers the changelog keeps; past it the oldest are dropped first.
    pub tombstones: u64,
    /// `tombstone_retention_ms`: how long a marker is kept after the write that removed its key,
    /// unless the count drops it first. A marker removed at `t` lapses at `t + retention_ms`.
    pub retention_ms: u64,
}

/// What a write does to one changelog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit<'a> {
    /// Start the changelog, or start it again in place of the one held: `generation` is its new
    /// generation, `rows` its whole value, each stamped with the write's version, which is its
    /// floor. Whatever the changelog held before, its rows, its markers and its grants, ends.
    Start {
        generation: &'a Generation,
        rows: &'a [Row<'a>],
    },
    /// Keep `rows` and then remove the keys `removed`, in the order given, each that changes
    /// stamped with the write's version; then drop the markers past `markers`, against the
    /// write's moment. A row given with the bytes it holds, and a key removed that holds no row,
    /// write nothing. Refused, writing nothing, when the store holds no such changelog
    /// ([`ValuesRefused::Unstarted`]): a changelog begins with its whole value.
    Change {
        rows: &'a [Row<'a>],
        removed: &'a [&'a [u8]],
        markers: Markers,
    },
    /// Drop the changelog with everything it holds: its value is gone, or its viewer was dropped.
    /// A changelog the store holds none of drops nothing.
    Drop,
}

/// What a write does to the changelog of one value ([`Write::values`]).
///
/// [`Write::values`]: crate::Write::values
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueWrite<'a> {
    pub of: Published<'a>,
    pub edit: Edit<'a>,
}

/// A changelog's head, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changelog {
    pub generation: Generation,
    /// The version of the newest marker dropped, or the version the changelog started at when none
    /// was: below it, the changelog cannot say what was removed.
    pub floor: u64,
    /// The version of the last write that changed a row or a marker of it, or started it.
    pub changed: u64,
    /// How many removal markers it holds.
    pub markers: u64,
    /// How many markers the count dropped before their time (ADR 0152, D8): a deployment whose
    /// `tombstones` is smaller than the removals of its `tombstone_retention_ms`.
    pub dropped_early: u64,
}

/// A row of a changelog, as a read answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueRow {
    pub key: Vec<u8>,
    /// The version at which it last changed.
    pub version: u64,
    pub bytes: Vec<u8>,
    /// The addresses of the blobs it names, in the order its write gave them.
    pub blobs: Vec<Address>,
    /// The bytes its write gave with its key ([`Row::sealed_key`]).
    pub sealed_key: Vec<u8>,
    /// The bytes its write gave with its value ([`Row::sealed`]).
    pub sealed: Vec<u8>,
}

impl ValueRow {
    /// The row of `key` holding `bytes` since `version`, naming the blobs at `blobs`, in the
    /// clear.
    pub fn new(key: Vec<u8>, version: u64, bytes: Vec<u8>, blobs: Vec<Address>) -> Self {
        Self {
            key,
            version,
            bytes,
            blobs,
            sealed_key: Vec::new(),
            sealed: Vec::new(),
        }
    }
}

/// A removal's marker, as a read answers it: the key removed and the version of its removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removed {
    pub key: Vec<u8>,
    pub version: u64,
    /// The bytes the write that kept the key gave with it ([`Row::sealed_key`]).
    pub sealed_key: Vec<u8>,
}

impl Removed {
    /// The marker of `key`, removed at `version`, in the clear.
    pub fn new(key: Vec<u8>, version: u64) -> Self {
        Self {
            key,
            version,
            sealed_key: Vec::new(),
        }
    }
}

/// Where a key of a changelog is kept, as a re-seal pass finds it
/// ([`ValueStore::value_rows_after`]): each name as the store keeps it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowPlace {
    /// The key of the session, of this handle's machine.
    pub session: String,
    pub value: String,
    pub viewer: String,
    /// The key of the row or of the marker.
    pub key: Vec<u8>,
}

impl RowPlace {
    /// Which changelog of its session it is in.
    pub fn of(&self) -> Published<'_> {
        Published {
            value: &self.value,
            viewer: &self.viewer,
        }
    }
}

/// What a store that wraps another keeps beside a key of a changelog ([`Row::sealed_key`],
/// [`Row::sealed`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SealedRow {
    pub key: Vec<u8>,
    /// Empty for a marker, which keeps nothing of the value removed.
    pub value: Vec<u8>,
}

/// What a client says it holds of a value (ADR 0152, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor<'a> {
    /// It holds nothing: a new subscription, or a client whose store was lost.
    Nothing,
    /// It holds the value whole, at `version` of `generation`.
    Whole {
        generation: &'a Generation,
        version: u64,
    },
    /// It is reading a reset of `generation` whose first page was read at `first`, and its next
    /// page starts after the key `after`.
    Reading {
        generation: &'a Generation,
        first: u64,
        after: &'a [u8],
    },
}

/// What a client is owed of a value for the cursor it holds ([`ValueStore::owed`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owed {
    /// What changed since the version `from` the client holds whole, up to `version`, the session's
    /// version the read was made at: every row whose version is above `from`, and every marker,
    /// each in the order of their versions and in the store's order of their keys within one.
    Changes {
        generation: Generation,
        version: u64,
        from: u64,
        rows: Vec<ValueRow>,
        removed: Vec<Removed>,
    },
    /// A page of a reset, read at `version`, the session's version, of the reset whose first page
    /// was read at `first`: its rows in the store's order of their keys after `after` (from the
    /// first key when it is `None`), and whether it is the last. A page never carries a marker.
    Page {
        generation: Generation,
        version: u64,
        first: u64,
        after: Option<Vec<u8>>,
        rows: Vec<ValueRow>,
        last: bool,
    },
}

/// What changed in a changelog since the version a reset's first page was read at, up to the
/// version its last page was read at: with the reset's pages, the value at that version (ADR 0152,
/// D4; DBLog's catching up from the first chunk's position). Every row whose version is above the
/// first page's, and every marker, in the order of their versions and in the store's order of their
/// keys within one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaughtUp {
    pub rows: Vec<ValueRow>,
    pub removed: Vec<Removed>,
}

/// What one changelog of a session is owed, read with the others of the same read at one version
/// of the session ([`ValueStore::owed_together`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owing {
    pub owed: Owed,
    /// For the last page of a reset, what changed since its first page was read
    /// ([`CaughtUp`]); `None` for anything else.
    pub caught_up: Option<CaughtUp>,
}

/// The changelogs of the values the sessions of a store publish (ADR 0152, D2 and D3), kept beside
/// the sessions whose writes keep them ([`Write::values`]). Every method is one transaction, and
/// names a changelog by the session of this handle's machine that `key` names, and `of`.
///
/// [`Write::values`]: crate::Write::values
pub trait ValueStore: SessionStore {
    /// The head of the changelog `of` of the session `key` names, or `None` if it holds none.
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure>;

    /// What a client that holds `cursor` of the changelog `of` of the session `key` names is
    /// owed, read at the session's version (ADR 0152, D3), or `None` if the store holds no such
    /// changelog:
    ///
    /// * to [`Cursor::Whole`], when its generation is the changelog's and its version is at or
    ///   above the floor and at or below the session's version: what changed since
    ///   ([`Owed::Changes`]);
    /// * to [`Cursor::Reading`], when its generation is the changelog's and its first page's
    ///   version is so too: the next page of its reset, after its key;
    /// * otherwise, and to [`Cursor::Nothing`]: the first page of a reset, its first page's
    ///   version the session's.
    ///
    /// A page holds at most `limit` rows, and at least one when one remains. It is
    /// [`Self::owed_together`] of the one changelog.
    fn owed(
        &self,
        key: &str,
        of: Published<'_>,
        cursor: Cursor<'_>,
        limit: usize,
    ) -> Result<Option<Owed>, Failure> {
        Ok(self
            .owed_together(key, &[(of, cursor)], limit)?
            .pop()
            .flatten()
            .map(|owing| owing.owed))
    }

    /// What a client that holds each cursor of `asked` of the changelog it names, all of the
    /// session `key` names, is owed, as [`Self::owed`] reads each, in one transaction and so at
    /// one version of the session (ADR 0152, D4: a response reads each session at one version),
    /// in the order asked; `None` for a changelog the store does not hold. The last page of a
    /// reset comes with what changed since its first page was read ([`Owing::caught_up`]), read
    /// in the same transaction.
    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure>;

    /// How many rows of the changelogs the store holds name the blob at `address`: the grants
    /// the changelogs hold of it, each a root that keeps its bytes (ADR 0153, D4).
    fn held(&self, address: &Address) -> Result<u64, Failure>;

    /// Up to `limit` keys of the changelogs of every session of this handle's machine, rows and
    /// markers, after `after` (from the first when it is `None`), in an order the store fixes, each
    /// by the names the store keeps it under. A re-seal pass goes through them.
    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure>;

    /// What the row or the marker at `place` was given beside its key and its value, or `None` if
    /// the store holds neither there.
    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure>;

    /// Replace what the row or the marker at `place` was given beside its key and its value with
    /// `sealed` when it is `held`, and answer whether it did: `false`, writing nothing, when the
    /// place holds nothing or another, as after a write that changed or removed the row. The key,
    /// its version, its bytes and its grants are kept, so no subscriber is owed anything for it.
    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure>;
}

/// Why a store refused the values of a write, writing nothing of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValuesRefused {
    /// An [`Edit::Change`] of a changelog the store holds none of, and that no edit before it in
    /// the write started: a changelog begins with its whole value.
    Unstarted { value: String, viewer: String },
    /// A write that removes its session gives values: a removal drops every changelog of the
    /// session, and keeps no row at no version.
    Removal,
}

impl fmt::Display for ValuesRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unstarted { value, viewer } if viewer.is_empty() => write!(
                f,
                "the write changes the value '{value}', whose changelog was never started"
            ),
            Self::Unstarted { value, viewer } => write!(
                f,
                "the write changes the value '{value}' of the viewer '{viewer}', whose changelog \
                 was never started"
            ),
            Self::Removal => f.write_str(
                "the write removes its session and gives values: a removal drops the session's \
                 changelogs",
            ),
        }
    }
}

impl Error for ValuesRefused {}

/// The refusal of a store that keeps no changelog, given a write that gives values: it serves no
/// subscription to a value (ADR 0152). Every store of this crate keeps them ([`ValueStore`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoValues;

impl fmt::Display for NoValues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the store keeps no changelog of a published value, so it keeps no write that gives \
             values (docs/adr/0152, D2)",
        )
    }
}

impl Error for NoValues {}

/// The decisions of the changelogs, written once for every store, as the crate's rules of the
/// leases are.
pub(crate) mod rules {
    use super::{Cursor, Edit, Generation, Markers, ValueWrite, ValuesRefused};

    /// Whether `values` may be written by a write that removes its session (`removes`), each held
    /// as `held` says of the changelog it names when the write begins: refused when a removal
    /// gives any, or when a change names a changelog that is neither held nor started by an edit
    /// before it in the write.
    pub(crate) fn admit(
        removes: bool,
        values: &[ValueWrite<'_>],
        held: &[bool],
    ) -> Result<(), ValuesRefused> {
        if removes && !values.is_empty() {
            return Err(ValuesRefused::Removal);
        }
        for (at, value) in values.iter().enumerate() {
            if !matches!(value.edit, Edit::Change { .. }) {
                continue;
            }
            // The last edit before it that names the same changelog decides whether it is held.
            let standing = values[..at]
                .iter()
                .rev()
                .find(|before| before.of == value.of)
                .map_or_else(
                    || held.get(at).copied().unwrap_or(false),
                    |before| !matches!(before.edit, Edit::Drop),
                );
            if !standing {
                return Err(ValuesRefused::Unstarted {
                    value: value.of.value.to_string(),
                    viewer: value.of.viewer.to_string(),
                });
            }
        }
        Ok(())
    }

    /// What a read for a cursor reads, of a changelog of `generation` whose floor is `floor`, at
    /// the session's version `version`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Reading<'a> {
        /// The rows and markers above `from`.
        Changes { from: u64 },
        /// A page of the reset whose first page was read at `first`, after `after`, or from the
        /// first key.
        Page { first: u64, after: Option<&'a [u8]> },
    }

    /// What `cursor` is owed of a changelog of `generation` whose floor is `floor`, at the
    /// session's version `version`. A version of the cursor's is known only from the floor up to
    /// the session's version: below, the changelog cannot say what was removed since; above, it
    /// names no state the store holds. Anything else is answered as a reset from the first key.
    pub(crate) fn reading<'a>(
        generation: &Generation,
        floor: u64,
        version: u64,
        cursor: Cursor<'a>,
    ) -> Reading<'a> {
        let known = |held: &Generation, at: u64| held == generation && floor <= at && at <= version;
        match cursor {
            Cursor::Whole {
                generation: held,
                version: at,
            } if known(held, at) => Reading::Changes { from: at },
            Cursor::Reading {
                generation: held,
                first,
                after,
            } if known(held, first) => Reading::Page {
                first,
                after: Some(after),
            },
            _ => Reading::Page {
                first: version,
                after: None,
            },
        }
    }

    /// The most rows a page of `limit` holds: at least one, so a reset always moves on.
    pub(crate) fn page_rows(limit: usize) -> usize {
        limit.max(1)
    }

    /// A removal's marker as a store holds it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Marker {
        pub(crate) key: Vec<u8>,
        pub(crate) version: u64,
        pub(crate) removed_ms: u64,
    }

    /// The markers a write drops, the changelog's floor after it, and how many the count dropped
    /// before their time.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Lapse {
        pub(crate) dropped: Vec<Vec<u8>>,
        pub(crate) floor: u64,
        pub(crate) early: u64,
    }

    /// Whether a marker of a key removed at `removed_ms` has lapsed at `now_ms`, kept
    /// `retention_ms`: it lapses at the moment its time ends, as a lease runs out.
    pub(crate) fn lapsed(removed_ms: u64, retention_ms: u64, now_ms: u64) -> bool {
        now_ms >= removed_ms.saturating_add(retention_ms)
    }

    /// What a write at `now_ms` drops of `held`, a changelog's markers in the order of their
    /// versions, whose floor is `floor`, under `markers`: every one that lapsed, and then, of the
    /// others, the oldest past the count, each of which the count dropped before its time. The
    /// floor rises to the newest version dropped.
    pub(crate) fn lapse(held: Vec<Marker>, floor: u64, markers: Markers, now_ms: u64) -> Lapse {
        let (gone, standing): (Vec<Marker>, Vec<Marker>) = held
            .into_iter()
            .partition(|marker| lapsed(marker.removed_ms, markers.retention_ms, now_ms));
        let kept = usize::try_from(markers.tombstones).unwrap_or(usize::MAX);
        let over = standing.len().saturating_sub(kept);
        let dropped: Vec<Marker> = gone
            .into_iter()
            .chain(standing.into_iter().take(over))
            .collect();
        Lapse {
            floor: dropped
                .iter()
                .map(|marker| marker.version)
                .fold(floor, u64::max),
            dropped: dropped.into_iter().map(|marker| marker.key).collect(),
            early: over as u64,
        }
    }
}
