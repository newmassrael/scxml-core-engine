// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The pull on a server (docs/adr/0243, D2 to D4): a machine whose sessions each pull the changes
//! of a scripted source into the observed stream [`STREAM`], a page for each request the client
//! sends, and what reads the stream and the cursors back from a store.
//!
//! The source of a key holds a log of [`CHANGES`] changes of [`ITEMS`] items ([`log_of`]), each
//! made at a time of the source's and shown in an order that is not the order of those times, as a
//! source whose writers commit out of order shows them; every third change states no version. A
//! cursor is `<epoch>.<count>`, the count of the log's changes read, and a page is the next
//! [`PAGE`] changes past it. The empty cursor reads the whole state: the log from its start, while
//! the source keeps all of it. A source that compacts its log ([`Pullers::compacting`]) does so
//! once it answered [`COMPACT_AFTER`] pulls of a key: it no longer serves a cursor of the first
//! epoch, and the whole state is then the last change of each item ([`whole_state`]), its cursor
//! past the whole log in the next epoch. The source is the server process's, so a scenario that
//! kills the process runs the source that never compacts.
//!
//! Written by hand in the shape a generated machine has to the pool, as the ledger is: it pulls in
//! the run that takes the request, where a generated one pulls on a thread of its seams and takes
//! the page in with the completion; what the pool keeps of the page is the same.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_mesh::checkpoint;
use sce_rust_mesh::endpoint::{EngineCall, Environment, Transport, MESH_ORIGIN_SCHEME};
use sce_rust_mesh::peers::Machine;
use sce_rust_mesh::pool::{SessionEndpoint, SessionFactory, SessionMachine};
use sce_rust_runtime::journal::JournalEntry;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{NoPrincipal, ObservedChange, PulledChange};
use sce_rust_session_store::{JournalStore, SessionStore, Stream};

use crate::ledger::{pooled, Binding};
use crate::shape;

/// The machine's name: its sessions are kept as its in the store.
pub const PULLER: &str = "puller";

/// The observed stream every session pulls into.
pub const STREAM: &str = "tickets";

/// The request that pulls one page (`{"key"}`).
pub const PULL: &str = "service.request.pull";
/// Its reply: `{"outcome", "changes", "next"}`, the outcome as the library's `pull_outcome` names
/// it, how many changes the page held and the cursor past it.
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

impl Change {
    /// Its record, as JSON.
    pub fn record(&self) -> String {
        format!(
            r#"{{"item":{},"state":{},"at":{}}}"#,
            json::quote(&self.item),
            json::quote(&self.state),
            self.at_ms
        )
    }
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

/// The puller as deploy.yaml would declare it: a keyed pool, keyed by the `key` field of what the
/// client sends, whose `streams.tickets.pull` names it; its one peer is the client, as every
/// machine of the suite's.
pub fn machine(binding: Binding, idle_ms: u64) -> Machine {
    pooled(PULLER, &[PULLED], binding, idle_ms)
}

/// The change a pull took in, as the observed stream's entry a generated machine makes of it: the
/// record's deterministic CBOR, and the valid time the schema marks.
fn observed(change: &Change) -> ObservedChange {
    let data = sce_rust_runtime::record_cbor::encode(&change.record(), CHANGED_RECORD)
        .unwrap_or_else(|refusal| panic!("a change of the source is a record: {refusal:?}"));
    ObservedChange {
        stream: STREAM,
        change: PulledChange {
            origin: change.item.clone(),
            version: change.version.clone(),
            entry: JournalEntry {
                schema: CHANGED,
                revision: 1,
                data,
                valid_ms: Some(change.at_ms),
                principal: NoPrincipal,
            },
        },
    }
}

/// One key's puller: the pulls it made, what it took in that the pool has not taken, and the
/// cursor of [`STREAM`].
pub struct Puller<T, E> {
    key: String,
    pulls: u64,
    source: Arc<Mutex<Source>>,
    fresh: Vec<ObservedChange>,
    cursors: BTreeMap<String, Vec<u8>>,
    endpoint: SessionEndpoint<T, E>,
}

impl<T: Transport, E: Environment> Puller<T, E> {
    /// Pull the page past the cursor, take it in, move the cursor as the outcome says, and answer
    /// the [`PULL`] request `invoke_id` of `peer`.
    fn pull(&mut self, peer: &str, invoke_id: &str) {
        let cursor = self.cursors.get(STREAM).cloned().unwrap_or_default();
        let page = self
            .source
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pull(&self.key, &cursor);
        self.pulls += 1;
        let (outcome, taken, next) = match page {
            Page::Pulled { changes, next } => {
                self.fresh.extend(changes.iter().map(observed));
                ("pulled", changes.len(), next)
            }
            Page::Expired => ("cursor_expired", 0, Vec::new()),
        };
        let answer = format!(
            r#"{{"outcome":"{outcome}","changes":{taken},"next":{}}}"#,
            json::quote(&String::from_utf8_lossy(&next))
        );
        self.cursors.insert(STREAM.to_string(), next);
        shape::send(&self.endpoint, peer, PULLED, &answer, invoke_id);
    }
}

impl<T, E> SessionMachine for Puller<T, E>
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    fn run(&mut self, calls: Vec<EngineCall>, _wall_now_ms: u64) -> bool {
        let mut stepped = false;
        for call in calls {
            let EngineCall::Raise(event) = call else {
                continue;
            };
            if event.name != PULL {
                continue;
            }
            stepped = true;
            let peer = event
                .metadata
                .origin_address()
                .strip_prefix(MESH_ORIGIN_SCHEME)
                .unwrap_or_default()
                .to_string();
            self.pull(&peer, &event.metadata.invoke_id);
        }
        stepped
    }

    fn save(&self, _wall_now_ms: u64) -> Result<SavedState, String> {
        Ok(shape::saved(
            PULLER,
            "pulling",
            PULLER.to_string(),
            vec![("pulls".to_string(), Value::Number(self.pulls.to_string()))],
            Vec::new(),
        ))
    }

    fn finished(&self) -> bool {
        false
    }

    fn take_observed(&mut self) -> Vec<ObservedChange> {
        std::mem::take(&mut self.fresh)
    }

    fn cursors(&self) -> BTreeMap<String, Vec<u8>> {
        self.cursors.clone()
    }

    fn restore_cursors(&mut self, cursors: BTreeMap<String, Vec<u8>>) {
        self.cursors = cursors;
    }
}

/// How the pool builds the puller of a key, every one pulling from one source.
#[derive(Clone)]
pub struct Pullers {
    source: Arc<Mutex<Source>>,
}

impl Pullers {
    /// Pullers of a source that keeps its whole log.
    pub fn keeping() -> Self {
        Self::of(None)
    }

    /// Pullers of a source that compacts the log of a key once it answered [`COMPACT_AFTER`]
    /// pulls of it.
    pub fn compacting() -> Self {
        Self::of(Some(COMPACT_AFTER))
    }

    fn of(compact_after: Option<u64>) -> Self {
        Self {
            source: Arc::new(Mutex::new(Source {
                compact_after,
                answered: BTreeMap::new(),
            })),
        }
    }

    fn puller<T, E>(
        &self,
        key: &str,
        pulls: u64,
        endpoint: &SessionEndpoint<T, E>,
    ) -> Puller<T, E> {
        Puller {
            key: key.to_string(),
            pulls,
            source: Arc::clone(&self.source),
            fresh: Vec::new(),
            cursors: BTreeMap::new(),
            endpoint: Arc::clone(endpoint),
        }
    }
}

impl<T, E> SessionFactory<T, E> for Pullers
where
    T: Transport + 'static,
    E: Environment + 'static,
{
    type Machine = Puller<T, E>;

    fn start(
        &self,
        key: &str,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Puller<T, E>, String> {
        Ok(self.puller(key, 0, endpoint))
    }

    fn restore(
        &self,
        key: &str,
        state: &SavedState,
        endpoint: &SessionEndpoint<T, E>,
        _wall_now_ms: u64,
    ) -> Result<Puller<T, E>, String> {
        if state.shape != PULLER {
            return Err(format!(
                "a state of shape {} is not a puller's",
                state.shape
            ));
        }
        Ok(self.puller(key, shape::number(state, "pulls")?, endpoint))
    }
}

/// An entry of [`STREAM`] as a store keeps it: the change its record says, and the origin id,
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

/// Every entry of [`STREAM`] in `store`, in the order of their positions, read up to the
/// horizon; refused for an entry that is no record of [`CHANGED`].
pub fn read_stream(store: &impl JournalStore) -> Result<Vec<Kept>, String> {
    let mut kept = Vec::new();
    let mut after = 0;
    loop {
        let page = store
            .stream(Stream::Observed { name: STREAM }, after, 512)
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
