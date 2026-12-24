// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The event journal on a server (docs/adr/0114, D1 and D4): what the scenarios know of the ledger
//! that says each tag it takes (tests/server/documents/ledger.scxml) and of the view that follows it
//! (tests/server/documents/view.scxml), and what reads both back from a store.
//!
//! The view answers [`COUNT`], how many tags of its key it holds; a request may carry the position
//! of the ledger's journal it asks the view to have read (docs/adr/0116, D5; deploy.yaml's
//! `sessions.position_from`, here [`POSITION_FIELD`]), and the pool holds it until its reader has
//! passed that position.
//!
//! Both keep their sessions in one store, each machine its own ([`VIEW`] and
//! [`MACHINE_NAME`]), and the view reads the ledger's journal from that store. A view of a key
//! holds the tags the ledger of that key took, in the order the journal holds them; what makes it
//! hold each once is the position it keeps in its checkpoint, which a restore reads back.

use std::collections::BTreeMap;

use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json::{self, Value};
use sce_rust_session_store::{JournalStore, SessionStore, StreamName};

use crate::ledger::{MACHINE_NAME, TAKEN_FACT, TAKEN_RECORD};
use crate::shape;

/// The view's name: the machine whose sessions follow the ledger's journal, and the name its
/// reader's mark is kept under.
pub const VIEW: &str = "view";

/// The request a view answers: how many tags of its key it holds (`{"key", "after"?}`).
pub const COUNT: &str = "service.request.count";
/// Its reply: `{"taken"}`.
pub const COUNTED: &str = "service.response.count";

/// The field of a [`COUNT`] request that carries the position of the ledger's journal the view is
/// asked to have read (deploy.yaml's `sessions.position_from`, docs/adr/0116, D5).
pub const POSITION_FIELD: &str = "after";

/// The data of a [`COUNT`] request for `key`, asking the view to have read the ledger's journal
/// through `after` when it is given: a `uint64`, which a machine writes as the text of its digits.
pub fn count_data(key: &str, after: Option<u64>) -> String {
    match after {
        Some(after) => format!(
            r#"{{"key":{},"{POSITION_FIELD}":"{after}"}}"#,
            json::quote(key)
        ),
        None => format!(r#"{{"key":{}}}"#, json::quote(key)),
    }
}

/// What the view of `key` holds in `store`, the view's handle, as its last durable checkpoint
/// keeps it: the tags it took in, and the position of the ledger's journal it took in; `None`
/// when the store holds no view of the key.
pub fn read_view<S: SessionStore + ?Sized>(
    store: &S,
    key: &str,
) -> Result<Option<(Vec<String>, u64)>, String> {
    let Some(loaded) = checkpoint::load(store, key).map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    let taken = shape::texts(&loaded.checkpoint.state, "taken")?;
    let position = loaded
        .checkpoint
        .followed
        .get(MACHINE_NAME)
        .copied()
        .unwrap_or(0);
    Ok(Some((taken, position)))
}

/// The position of the last tag the ledger's journal in `store` holds of each key, read up to the
/// horizon: how far a view must have read the journal to hold every tag of the key.
pub fn last_position_by_key(store: &impl JournalStore) -> Result<BTreeMap<String, u64>, String> {
    let mut last = BTreeMap::new();
    let mut after = 0;
    loop {
        let page = store.after(after, 512).map_err(|error| error.to_string())?;
        let Some(end) = page.entries.last().map(|entry| entry.position) else {
            return Ok(last);
        };
        for entry in page.entries {
            if let StreamName::Session { machine, key } = entry.stream {
                if machine == MACHINE_NAME {
                    last.insert(key, entry.position);
                }
            }
        }
        after = end;
    }
}

/// The tags the ledger's journal in `store` holds of each key, in the order of their positions,
/// and the position of the last entry, read up to the horizon.
pub fn journal_by_key(
    store: &impl JournalStore,
) -> Result<(BTreeMap<String, Vec<String>>, u64), String> {
    let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut after = 0;
    loop {
        let page = store.after(after, 512).map_err(|error| error.to_string())?;
        let Some(last) = page.entries.last().map(|entry| entry.position) else {
            return Ok((by_key, after));
        };
        for entry in page.entries {
            let StreamName::Session { machine, key } = &entry.stream else {
                return Err(format!("an observed entry at {}", entry.position));
            };
            if machine != MACHINE_NAME || entry.schema != TAKEN_FACT {
                return Err(format!(
                    "an entry of {machine} of {} at {}",
                    entry.schema, entry.position
                ));
            }
            let record = sce_rust_runtime::record_cbor::decode(&entry.data, TAKEN_RECORD)
                .map_err(|refusal| format!("the entry at {}: {refusal:?}", entry.position))?;
            let record = json::parse(&record).map_err(|error| error.to_string())?;
            let (Some(Value::Text(said_key)), Some(Value::Text(tag))) =
                (record.member("key"), record.member("tag"))
            else {
                return Err(format!(
                    "the entry at {} names no key and tag",
                    entry.position
                ));
            };
            if said_key != key {
                return Err(format!(
                    "the entry at {} of the stream of {key} says the key {said_key}",
                    entry.position
                ));
            }
            by_key.entry(key.clone()).or_default().push(tag.clone());
        }
        after = last;
    }
}
