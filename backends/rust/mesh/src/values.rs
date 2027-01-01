// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The values the sessions of a keyed pool publish to subscribers (docs/adr/0152, D1, D2 and D5):
//! what a checkpoint writes of each, and what the pool tells the server that answers their
//! subscribers once a write kept it.
//!
//! A value the deployment lists ([`Sessions::subscribable`]) is a published variable, kept in each
//! session's changelog ([`ValueStore`]) as one row of the empty key, [`ONE_ROW`]: the
//! deterministic CBOR of the array of no column. Its bytes are the deterministic CBOR of the
//! variable's value in the session's saved state, written by the record codec under the
//! description the build wrote ([`Subscribable::record`]); a variable that holds nothing (`null`)
//! holds no row.
//!
//! The changelog is written by the write that keeps the checkpoint (D2), so it is durable exactly
//! when the state that made it is:
//!
//! * the first checkpoint of a session this process holds asks the store whether it holds the
//!   changelog: one it holds none of is started ([`Edit::Start`]) under a fresh generation, and
//!   one it holds is given the row ([`Edit::Change`]), which writes nothing for bytes it holds,
//!   so a session loaded again moves no subscriber off the version it holds;
//! * every later checkpoint gives the row only when its bytes moved since the last write kept,
//!   and removes it when the variable no longer holds a value.
//!
//! A row names each blob its value does in transit (docs/adr/0153, D3), and holds it by a grant of its
//! own ([`Row::blobs`]) which the same write gives. Whoever the row is sent to is told of each by a
//! handle of its own, and leased it, as the row leaves the store ([`RowBlobs`]).
//!
//! Once such a write answered, the pool tells the server through [`PublishedValues::watch`],
//! which wakes the exchanges held for the value (D5).
//!
//! [`Sessions::subscribable`]: crate::peers::Sessions::subscribable
//! [`ValueStore`]: sce_rust_session_store::ValueStore

use std::sync::{Arc, Mutex, PoisonError};

use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_session_store::{
    Address, Edit, Failure, Generation, Markers, Published, PublishingStore, Row, ValueRow,
    ValueWrite,
};

use crate::peers::Subscribable;

pub mod holding;
mod taking;
pub mod wire;

/// The key of the one row of a value that is one row: the deterministic CBOR of the empty array,
/// a key of no column (docs/adr/0152, D4).
pub const ONE_ROW: &[u8] = &[0x80];

/// What the pool tells once a write kept a change of a value: the key of the session, the value,
/// and the session's version the write made.
pub type ValueWake = Arc<dyn Fn(&str, &str, u64) + Send + Sync>;

/// What tells a subscriber of the blobs a row names (docs/adr/0153, D3 and D4): a row is kept with
/// its references in transit, which name a blob to nobody, so a server that hands a subscriber rows
/// it read from the store hands it what this answers of each.
pub trait RowBlobs: Send + Sync {
    /// Whether a row of `value` may name a blob.
    fn named_by(&self, value: &str) -> bool;

    /// The bytes of `row`, one of `value`, as `subscriber` is to have them at `now`: each blob it
    /// names by a handle of the subscriber's own, whose lease the store has begun before this answers.
    /// `None` when the store keeps one of them no more: the row it is named by was replaced since.
    fn told(
        &self,
        subscriber: &str,
        value: &Subscribable,
        row: &ValueRow,
        now: u64,
    ) -> Result<Option<Vec<u8>>, Failure>;
}

/// The changelogs of the values a pool's sessions publish: the store they are kept in, the one the
/// pool keeps its sessions and their members' subscriptions in, and the server told of what
/// moved. Shared by the pool, which writes them, and the server, which reads what a subscriber is
/// owed of them.
pub struct PublishedValues {
    store: Arc<dyn PublishingStore>,
    wake: Mutex<Option<ValueWake>>,
    /// What tells a subscriber of the blobs a row names, where the sessions hold any.
    blobs: Option<Arc<dyn RowBlobs>>,
}

impl PublishedValues {
    /// The changelogs kept in `store`, with no server told yet.
    pub fn new(store: Arc<dyn PublishingStore>) -> Self {
        Self {
            store,
            wake: Mutex::new(None),
            blobs: None,
        }
    }

    /// The same, each blob a row names told to a subscriber by `blobs`.
    pub(crate) fn telling_blobs_by(self, blobs: Option<Arc<dyn RowBlobs>>) -> Self {
        Self { blobs, ..self }
    }

    /// What tells a subscriber of the blobs the rows of `value` name; `None` where they name none.
    pub fn blobs_of(&self, value: &str) -> Option<&dyn RowBlobs> {
        self.blobs.as_deref().filter(|blobs| blobs.named_by(value))
    }

    /// The store the changelogs and the subscriptions are kept in.
    pub fn store(&self) -> &Arc<dyn PublishingStore> {
        &self.store
    }

    /// Tell `wake` of every change a write keeps from now on, in place of what was told before.
    pub fn watch(&self, wake: ValueWake) {
        *self.wake.lock().unwrap_or_else(PoisonError::into_inner) = Some(wake);
    }

    /// A write that made the session `key`'s version `version` kept a change of `value`.
    pub(crate) fn changed(&self, key: &str, value: &str, version: u64) {
        let wake = self
            .wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = wake {
            wake(key, value, version);
        }
    }
}

/// The row of a value: its bytes, and the addresses of the blobs they name.
pub(crate) type ValueOf = (Vec<u8>, Vec<Address>);

/// What writes the references of the JSON text of a variable in transit: the text, and the addresses
/// of the blobs it names then; `None` for one that holds no reference.
pub(crate) type InTransit<'a> = dyn Fn(&str) -> Option<(String, Vec<Address>)> + 'a;

/// The row the saved state `state` holds of `value`: the deterministic CBOR of the variable's
/// value, each reference of it as `in_transit` writes it, or `None` when the variable holds nothing;
/// the reason, when the state holds no such variable or its value is none of the record's.
pub(crate) fn row_of(
    state: &SavedState,
    value: &Subscribable,
    in_transit: &InTransit<'_>,
) -> Result<Option<ValueOf>, String> {
    let held = state
        .variables
        .iter()
        .find(|(id, _)| id == value.value)
        .map(|(_, held)| held)
        .ok_or_else(|| alloc::format!("its state holds no variable '{}'", value.value))?;
    if matches!(held, Value::Null) {
        return Ok(None);
    }
    let held = json::write(held);
    let (held, blobs) = in_transit(&held).unwrap_or((held, Vec::new()));
    sce_rust_runtime::record_cbor::encode(&held, value.record)
        .map(|bytes| Some((bytes, blobs)))
        .map_err(|why| {
            alloc::format!(
                "the variable '{}' it publishes holds no value of its record: {why}",
                value.value
            )
        })
}

/// What a checkpoint writes of one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Writing {
    /// Start its changelog under a fresh generation, its whole value the row.
    Start,
    /// Give the row, or remove it when the variable holds nothing.
    Change,
    /// Nothing: the row is the one the last write kept.
    Nothing,
}

/// What a checkpoint writes of a value whose row is now `row`: `kept` the row the last write of
/// the session this process made kept, `None` before its first; and, asked only then, `held`,
/// whether the store holds the value's changelog.
pub(crate) fn writing(
    kept: Option<&Option<Vec<u8>>>,
    held: impl FnOnce() -> Result<bool, Failure>,
    row: &Option<Vec<u8>>,
) -> Result<Writing, Failure> {
    Ok(match kept {
        Some(kept) if kept == row => Writing::Nothing,
        Some(_) => Writing::Change,
        None if held()? => Writing::Change,
        None => Writing::Start,
    })
}

/// What a checkpoint writes of one value, decided before the write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Planned {
    pub(crate) value: &'static str,
    /// The row the saved state holds of it.
    pub(crate) row: Option<Vec<u8>>,
    /// The addresses of the blobs the row names.
    pub(crate) blobs: Vec<Address>,
    pub(crate) writing: Writing,
    /// The generation a start is written under.
    pub(crate) generation: Generation,
    pub(crate) markers: Markers,
}

/// The rows of `planned`, one list for each, as a write names them.
pub(crate) fn rows_of(planned: &[Planned]) -> Vec<Vec<Row<'_>>> {
    planned
        .iter()
        .map(|plan| {
            plan.row
                .iter()
                .map(|bytes| Row::new(ONE_ROW, bytes, &plan.blobs))
                .collect()
        })
        .collect()
}

/// What a write does to the changelogs of `planned`, each given its rows in `rows`
/// ([`rows_of`]): nothing for a value whose row did not move.
pub(crate) fn writes_of<'a>(
    planned: &'a [Planned],
    rows: &'a [Vec<Row<'a>>],
) -> Vec<ValueWrite<'a>> {
    const REMOVED: &[&[u8]] = &[ONE_ROW];
    planned
        .iter()
        .zip(rows)
        .filter_map(|(plan, rows)| {
            let edit = match plan.writing {
                Writing::Nothing => return None,
                Writing::Start => Edit::Start {
                    generation: &plan.generation,
                    rows,
                },
                Writing::Change => Edit::Change {
                    rows,
                    removed: if plan.row.is_none() { REMOVED } else { &[] },
                    markers: plan.markers,
                },
            };
            Some(ValueWrite {
                of: Published {
                    value: plan.value,
                    viewer: "",
                },
                edit,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_runtime::saved_state::SavedInvokes;

    const MEMBERS: Subscribable = Subscribable {
        value: "members",
        audience: &["phone"],
        tombstones: 4,
        tombstone_retention_ms: 1_000,
        record: r#"{"uint":32}"#,
    };

    /// Nothing of a variable is a reference.
    fn no_blob(_: &str) -> Option<(String, Vec<Address>)> {
        None
    }

    /// A saved state whose variable `members` holds `held`.
    fn state(held: Value) -> SavedState {
        SavedState {
            shape: "room".to_string(),
            configuration: vec!["open".to_string()],
            current: "open".to_string(),
            variables: vec![("members".to_string(), held)],
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "room".to_string(),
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

    /// docs/adr/0152, D2: the row of a value is the deterministic CBOR of the variable's value
    /// under its description, no row for a variable that holds nothing, and a refusal for a value
    /// none of its type's or a variable the state does not hold. Red if the bytes are written by
    /// another codec, or `null` is written as a row.
    #[test]
    fn a_row_is_the_deterministic_cbor_of_the_variable() {
        assert_eq!(
            row_of(&state(Value::Number("24".to_string())), &MEMBERS, &no_blob),
            Ok(Some((vec![0x18, 24], Vec::new())))
        );
        // And as it is written in transit, where it holds a reference.
        let written = |held: &str| Some((format!("{held}5"), vec![[0xA1; 32]]));
        assert_eq!(
            row_of(&state(Value::Number("2".to_string())), &MEMBERS, &written),
            Ok(Some((vec![0x18, 25], vec![[0xA1; 32]])))
        );
        assert_eq!(row_of(&state(Value::Null), &MEMBERS, &no_blob), Ok(None));
        let refused = row_of(&state(Value::Text("many".to_string())), &MEMBERS, &no_blob);
        assert!(
            matches!(&refused, Err(why) if why.contains("no value of its record")),
            "{refused:?}"
        );
        let other = Subscribable {
            value: "board",
            ..MEMBERS
        };
        let missing = row_of(&state(Value::Null), &other, &no_blob);
        assert!(
            matches!(&missing, Err(why) if why.contains("no variable 'board'")),
            "{missing:?}"
        );
    }

    /// docs/adr/0152, D2: the first checkpoint of a session this process holds starts the
    /// changelog the store holds none of and gives the row to one it holds; a later one gives the
    /// row only when it moved. Red if the store is asked after the first write, a changelog the
    /// store holds is started again, or an unmoved row is written.
    #[test]
    fn a_checkpoint_writes_a_value_only_when_it_moved() {
        let row = Some(vec![1]);
        let unasked =
            || -> Result<bool, Failure> { panic!("the store is asked after the first write") };
        assert_eq!(writing(None, || Ok(false), &row).ok(), Some(Writing::Start));
        assert_eq!(writing(None, || Ok(true), &row).ok(), Some(Writing::Change));
        assert_eq!(
            writing(Some(&row), unasked, &row).ok(),
            Some(Writing::Nothing)
        );
        assert_eq!(
            writing(Some(&None), unasked, &row).ok(),
            Some(Writing::Change)
        );
        assert_eq!(
            writing(Some(&row), unasked, &None).ok(),
            Some(Writing::Change)
        );
    }

    /// docs/adr/0152, D2: a start names the fresh generation and the whole value, a change gives
    /// the row or removes the empty key, each row with the blobs it names (docs/adr/0153, D3), and an
    /// unmoved value writes nothing. Red if a removal names another key, if a value that did not move
    /// is written, or if a row holds no grant of what it names.
    #[test]
    fn the_writes_of_a_checkpoint_name_the_one_row() {
        let plan = |value: &'static str, row: Option<Vec<u8>>, writing: Writing| Planned {
            value,
            row,
            blobs: vec![[0xB2; 32]],
            writing,
            generation: [7; 16],
            markers: MEMBERS.markers(),
        };
        let planned = vec![
            plan("started", Some(vec![1]), Writing::Start),
            plan("changed", Some(vec![2]), Writing::Change),
            plan("emptied", None, Writing::Change),
            plan("kept", Some(vec![3]), Writing::Nothing),
        ];
        let rows = rows_of(&planned);
        let writes = writes_of(&planned, &rows);
        let named: Vec<&str> = writes.iter().map(|write| write.of.value).collect();
        assert_eq!(named, ["started", "changed", "emptied"]);
        assert_eq!(
            writes[0].edit,
            Edit::Start {
                generation: &[7; 16],
                rows: &[Row::new(ONE_ROW, &[1], &[[0xB2; 32]])],
            }
        );
        assert_eq!(
            writes[1].edit,
            Edit::Change {
                rows: &[Row::new(ONE_ROW, &[2], &[[0xB2; 32]])],
                removed: &[],
                markers: MEMBERS.markers(),
            }
        );
        assert_eq!(
            writes[2].edit,
            Edit::Change {
                rows: &[],
                removed: &[ONE_ROW],
                markers: MEMBERS.markers(),
            }
        );
    }
}
