// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the scenarios know of the pull on a server (docs/adr/0243, D2 to D4;
//! tests/server/deployments/pulling): the scripted source below the seam `tracker`, whose changes
//! each session of the puller (tests/server/documents/puller.scxml) pulls into the observed stream
//! [`STREAM`], a page for each request the client sends, and what reads the stream and the cursors
//! back from a store.
//!
//! The source of a key holds a log of [`CHANGES`] changes of [`ITEMS`] items ([`log_of`]), each
//! made at a time of the source's and shown in an order that is not the order of those times, as a
//! source whose writers commit out of order shows them; every third change states no version. A
//! cursor is `<epoch>.<count>`, the count of the log's changes read, and a page is the next
//! [`PAGE`] changes past it. The empty cursor reads the whole state: the log from its start, while
//! the source keeps all of it. A source that compacts its log (the `compact_after` of the server's
//! configuration) does so once it answered that many pulls of a key: it no longer serves a cursor of
//! the first epoch, and the whole state is then the last change of each item ([`whole_state`]), its
//! cursor past the whole log in the next epoch. The source is the server process's, so a scenario
//! that kills the process runs the source that never compacts.
//!
//! The deployment names [`Pages`] as the seam's body and [`World`] as the world below it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use sce_forge_runtime::portable::{Inline, SceBytes, SceString};
use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json::{self, Value};
use sce_rust_server::SeamWorld;
use sce_rust_session_store::{JournalStore, SessionStore, Stream};

use crate::servers::pulling::program::item_changed::ItemChangedPayload;
use crate::servers::pulling::program::pull_outcome::PullOutcome;
use crate::servers::pulling::program::pulled::PulledPayload;
use crate::servers::pulling::program::tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerChangesChange, TrackerChangesEntry,
    TrackerChangesPage, TrackerText32, TrackerWorld,
};

/// The machine's name: its sessions are kept as its in the store.
pub const PULLER: &str = "puller";

/// The seam its pulls are calls of, as the server's configuration names it.
pub const SEAM: &str = "tracker";

/// The observed stream every session pulls into.
pub const STREAM: &str = "tickets";

/// The request that pulls one page (`{"key"}`).
pub const PULL: &str = "service.request.pull";
/// Its reply: `{"outcome", "changes"}`, the outcome as the library's `pull_outcome` names it, and
/// how many changes the page held.
pub const PULLED: &str = "service.response.pull";

/// The schema of a change of the source: the event it declares, which an entry of [`STREAM`] is
/// a record of.
pub const CHANGED: &str = "tracker.item_changed";
/// The description of [`CHANGED`]'s record (`sce_build::forge::payload_record::describe`): the
/// item, its state after the change, and the moment the source made the change, which the schema
/// marks `sce:valid-time="from"`.
pub const CHANGED_RECORD: &str = r#"{"record":[["item",false,{"text":32},null],["state",false,{"text":16},null],["at",false,{"int":64},null]]}"#;

/// How many changes the log of a key holds.
pub const CHANGES: usize = 24;
/// How many items they change.
pub const ITEMS: usize = 5;
/// How many changes a page holds at most.
pub const PAGE: usize = 4;
/// After how many pulls of a key a compacting source compacts its log.
pub const COMPACT_AFTER: u64 = 2;

/// The moment the source made the first change of a log: 2026-01-01 at midnight, UTC.
const FIRST_MS: i64 = 1_767_225_600_000;

/// A change of the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The id the source gives the item: an entry's origin id.
    pub item: String,
    /// The item's state after the change, distinct for each change of a log.
    pub state: String,
    /// The version the source states, empty for none.
    pub version: Vec<u8>,
    /// When the source made the change, in milliseconds since the Unix epoch.
    pub at_ms: i64,
}

/// The log of the source of `key`, in the order the source shows it. A change of every odd place
/// was made before the one shown ahead of it, and each change of an item after the one of it shown
/// before.
pub fn log_of(key: &str) -> Vec<Change> {
    (0..CHANGES)
        .map(|n| {
            let earlier_ms = if n % 2 == 1 { 1_500 } else { 0 };
            Change {
                item: format!("{key}.i{}", n % ITEMS),
                state: format!("s{n}"),
                version: if n % 3 == 2 {
                    Vec::new()
                } else {
                    format!("v{n}").into_bytes()
                },
                at_ms: FIRST_MS + 1_000 * n as i64 - earlier_ms,
            }
        })
        .collect()
}

/// The whole state `log` leaves: the last change of each item, in the order of the items' first
/// changes.
pub fn whole_state(log: &[Change]) -> Vec<Change> {
    let mut last: Vec<Change> = Vec::new();
    for change in log {
        match last.iter_mut().find(|kept| kept.item == change.item) {
            Some(kept) => *kept = change.clone(),
            None => last.push(change.clone()),
        }
    }
    last
}

/// The cursor past the first `count` changes of the log in `epoch`.
pub fn cursor_at(epoch: u32, count: usize) -> Vec<u8> {
    format!("{epoch}.{count}").into_bytes()
}

/// The epoch and count `cursor` names; `None` for bytes that name none.
fn read_cursor(cursor: &[u8]) -> Option<(u32, usize)> {
    let (epoch, count) = std::str::from_utf8(cursor).ok()?.split_once('.')?;
    Some((epoch.parse().ok()?, count.parse().ok()?))
}

/// What a pull of the source answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// The changes past the cursor, and the cursor past them.
    Pulled { changes: Vec<Change>, next: Vec<u8> },
    /// The source no longer serves the cursor it was given.
    Expired,
}

/// The scripted source of every key, as one server process runs it.
#[derive(Debug, Default)]
pub struct Source {
    /// After how many pulls of a key it compacts that key's log; `None` for one that keeps it all.
    compact_after: Option<u64>,
    /// How many pulls of each key it answered.
    answered: BTreeMap<String, u64>,
}

impl Source {
    /// Answer a pull of the log of `key` past `cursor`.
    pub fn pull(&mut self, key: &str, cursor: &[u8]) -> Page {
        let answered = self.answered.entry(key.to_string()).or_default();
        let compacted = self.compact_after.is_some_and(|after| *answered >= after);
        *answered += 1;
        let log = log_of(key);
        let (epoch, count) = if cursor.is_empty() {
            if compacted {
                return Page::Pulled {
                    changes: whole_state(&log),
                    next: cursor_at(1, log.len()),
                };
            }
            (0, 0)
        } else {
            match read_cursor(cursor) {
                Some(at) => at,
                None => return Page::Expired,
            }
        };
        if epoch == 0 && compacted {
            return Page::Expired;
        }
        let start = count.min(log.len());
        let end = (start + PAGE).min(log.len());
        Page::Pulled {
            changes: log[start..end].to_vec(),
            next: cursor_at(epoch, end),
        }
    }
}

/// The configuration's `seams` for a source that compacts the log of a key once it answered
/// [`COMPACT_AFTER`] pulls of it.
pub fn compacting() -> Vec<(&'static str, String)> {
    vec![(SEAM, format!(r#"{{"compact_after": {COMPACT_AFTER}}}"#))]
}

/// The world below the seam: one source for every session of the process.
#[derive(Debug, Clone)]
pub struct World {
    source: Arc<Mutex<Source>>,
}

impl SeamWorld for World {
    /// The source the configuration states: `{"compact_after": <pulls>}`, or nothing for one that
    /// keeps its whole log.
    fn open(values: &Value) -> Result<World, String> {
        let compact_after = match values {
            Value::Null => None,
            values => match values.member("compact_after") {
                Some(Value::Number(digits)) => Some(
                    digits
                        .parse()
                        .map_err(|_| format!("`compact_after` is {digits}, not a count"))?,
                ),
                other => return Err(format!("`compact_after` is {other:?}, not a count")),
            },
        };
        Ok(World {
            source: Arc::new(Mutex::new(Source {
                compact_after,
                answered: BTreeMap::new(),
            })),
        })
    }
}

impl TrackerWorld for World {
    /// The source reads nothing of a call but its parameters, so its handle holds nothing.
    type Call = ();

    fn call(&mut self, _identity: &[u8]) {}
}

/// The seam's body: a page of the source for each call, as the record its contract holds it to.
#[derive(Debug, Default)]
pub struct Pages;

impl Tracker<World> for Pages {
    fn changes(
        &mut self,
        world: &mut World,
        _call: (),
        page: &mut TrackerChangesPage,
        cursor: &TrackerBytesJournalCursor,
        key: &TrackerText32,
        most: u16,
    ) -> PulledPayload<Inline> {
        let answer = world
            .source
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pull(key.as_str(), cursor.as_slice());
        let Page::Pulled { changes, next } = answer else {
            return PulledPayload {
                outcome: PullOutcome::CursorExpired,
                next: SceBytes::new(),
                more: false,
                changes: 0,
            };
        };
        assert!(
            changes.len() <= usize::from(most),
            "a page of the source holds {} changes, and the puller asked for {most}",
            changes.len()
        );
        for change in &changes {
            page.push(entry_of(change))
                .expect("a page of the source is within the journal's");
        }
        PulledPayload {
            outcome: PullOutcome::Pulled,
            more: read_cursor(&next).is_some_and(|(_, count)| count < CHANGES),
            next: SceBytes::from_slice(&next).expect("a cursor of the source is within its bound"),
            changes: u16::try_from(changes.len()).expect("a page is counted in 16 bits"),
        }
    }
}

/// `change` as the page of a call carries it.
fn entry_of(change: &Change) -> TrackerChangesEntry {
    TrackerChangesEntry {
        origin: SceString::from_text(&change.item).expect("an item's id is within its bound"),
        version: SceBytes::from_slice(&change.version).expect("a version is within its bound"),
        change: TrackerChangesChange::Changed(ItemChangedPayload {
            item: SceString::from_text(&change.item).expect("an item's id is within its bound"),
            state: SceString::from_text(&change.state).expect("a state is within its bound"),
            at: change.at_ms,
        }),
    }
}

/// An entry of an observed stream as a store keeps it: the change its record says, and the origin id,
/// version and valid time it was appended under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub position: u64,
    pub origin: String,
    pub version: Vec<u8>,
    pub valid_ms: Option<i64>,
    /// The change its record says, of no version: the record holds none.
    pub change: Change,
}

/// Every entry of the observed stream `name` in `store`, in the order of their positions, read up
/// to the horizon; refused for an entry that is no record of [`CHANGED`].
pub fn read_stream(store: &impl JournalStore, name: &str) -> Result<Vec<Kept>, String> {
    let mut kept = Vec::new();
    let mut after = 0;
    loop {
        let page = store
            .stream(Stream::Observed { name }, after, 512)
            .map_err(|error| error.to_string())?;
        let Some(last) = page.entries.last().map(|entry| entry.position) else {
            return Ok(kept);
        };
        for entry in page.entries {
            if entry.schema != CHANGED {
                return Err(format!(
                    "an entry of {} at {}",
                    entry.schema, entry.position
                ));
            }
            let record = sce_rust_runtime::record_cbor::decode(&entry.data, CHANGED_RECORD)
                .map_err(|refusal| format!("the entry at {}: {refusal:?}", entry.position))?;
            let record = json::parse(&record).map_err(|error| error.to_string())?;
            // A 64-bit integer is read back as the text of its digits (`record_cbor`).
            let (Some(Value::Text(item)), Some(Value::Text(state)), Some(Value::Text(at))) = (
                record.member("item"),
                record.member("state"),
                record.member("at"),
            ) else {
                return Err(format!(
                    "the entry at {} names no item, state and time",
                    entry.position
                ));
            };
            let at_ms = at
                .parse()
                .map_err(|_| format!("the entry at {} was made at {at}", entry.position))?;
            kept.push(Kept {
                position: entry.position,
                origin: entry.origin.unwrap_or_default(),
                version: entry.version,
                valid_ms: entry.valid_ms,
                change: Change {
                    item: item.clone(),
                    state: state.clone(),
                    version: Vec::new(),
                    at_ms,
                },
            });
        }
        after = last;
    }
}

/// The cursor of [`STREAM`] the last durable checkpoint of the puller of `key` keeps in `store`,
/// the puller's handle; `None` when the store holds no puller of the key or it keeps no cursor.
pub fn read_cursor_of<S: SessionStore + ?Sized>(
    store: &S,
    key: &str,
) -> Result<Option<Vec<u8>>, String> {
    let Some(loaded) = checkpoint::load(store, key).map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    Ok(loaded.checkpoint.pulled.get(STREAM).cloned())
}

/// Whether `kept` is the entry of `change`: its item, state and time, the time it holds from, and
/// the version the source stated, or, for a change of none, a version the pool named it by.
pub fn is_entry_of(kept: &Kept, change: &Change) -> bool {
    let named = if change.version.is_empty() {
        !kept.version.is_empty()
    } else {
        kept.version == change.version
    };
    kept.origin == change.item
        && kept.change.item == change.item
        && kept.change.state == change.state
        && kept.change.at_ms == change.at_ms
        && kept.valid_ms == Some(change.at_ms)
        && named
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The world is opened from what the server's configuration states of the seam, and a value it
    /// does not know refuses the server's start.
    #[test]
    fn a_source_is_opened_from_the_values_its_server_is_configured_with() {
        let opened = |text: &str| {
            World::open(&json::parse(text).expect("JSON")).map(|world| {
                let source = world.source.lock().expect("no body ran");
                source.compact_after
            })
        };
        assert_eq!(opened("null"), Ok(None));
        let (_, compacting) = &compacting()[0];
        assert_eq!(opened(compacting), Ok(Some(COMPACT_AFTER)));
        assert!(opened("{}").is_err());
        assert!(opened(r#"{"compact_after": -1}"#).is_err());
    }

    /// A source that keeps its log serves it a page at a time from the empty cursor; a compacting
    /// one, after its pulls, serves no cursor of the first epoch and reads the whole state from
    /// the empty one.
    #[test]
    fn a_source_serves_its_log_and_after_compacting_its_whole_state() {
        let log = log_of("k");
        let mut keeping = Source::default();
        assert_eq!(
            keeping.pull("k", b""),
            Page::Pulled {
                changes: log[..PAGE].to_vec(),
                next: cursor_at(0, PAGE),
            }
        );
        assert_eq!(
            keeping.pull("k", &cursor_at(0, CHANGES)),
            Page::Pulled {
                changes: Vec::new(),
                next: cursor_at(0, CHANGES),
            }
        );

        let mut compacting = Source {
            compact_after: Some(COMPACT_AFTER),
            answered: BTreeMap::new(),
        };
        assert!(matches!(compacting.pull("k", b""), Page::Pulled { .. }));
        assert!(matches!(
            compacting.pull("k", &cursor_at(0, PAGE)),
            Page::Pulled { .. }
        ));
        assert_eq!(compacting.pull("k", &cursor_at(0, 2 * PAGE)), Page::Expired);
        assert_eq!(
            compacting.pull("k", b""),
            Page::Pulled {
                changes: whole_state(&log),
                next: cursor_at(1, CHANGES),
            }
        );
        assert_eq!(compacting.pull("k", b"no cursor"), Page::Expired);
        assert!(
            matches!(compacting.pull("other", b""), Page::Pulled { next, .. } if next == cursor_at(0, PAGE)),
            "each key's log compacts after its own pulls"
        );
    }

    /// The log shows changes out of the order of their times, each item's in order, and the whole
    /// state is the last change of each item.
    #[test]
    fn a_log_is_shown_out_of_the_order_of_its_times() {
        let log = log_of("k");
        assert!(log.windows(2).any(|pair| pair[1].at_ms < pair[0].at_ms));
        for item in 0..ITEMS {
            let times: Vec<i64> = log
                .iter()
                .filter(|change| change.item == format!("k.i{item}"))
                .map(|change| change.at_ms)
                .collect();
            assert!(times.windows(2).all(|pair| pair[0] < pair[1]), "{times:?}");
        }
        let whole = whole_state(&log);
        assert_eq!(whole.len(), ITEMS);
        for change in &whole {
            let last = log.iter().rev().find(|later| later.item == change.item);
            assert_eq!(last, Some(change));
        }
        assert!(log.iter().any(|change| change.version.is_empty()));
    }
}
