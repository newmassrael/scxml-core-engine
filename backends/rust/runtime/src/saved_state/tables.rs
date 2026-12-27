// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a machine a store keeps by their rows (docs/adr/0249, D3 to D5): what a save gives
//! of each, and what a restore makes of the rows the store gives back.
//!
//! A **table** is a map or a set variable of the machine, held in the storage that records what
//! moved in it ([`Rows`]). A row's **key** and **value** are the JSON text of what a saved state
//! holds the entry's key and value as ([`super::map_to_saved`]), a set's row with no value: one saved
//! form, whichever way a table is kept, so the rows a store holds, in the order of their places, are
//! put together into the variable of a saved state with no knowledge of its type
//! ([`table_of_rows`]). That is what lets a build that keeps its session whole, and the migration a
//! later version of the document declares (docs/adr/0109, D11), read the rows an earlier build kept.
//!
//! A store finds a row by the bytes of its key, which outlive the build that wrote them, so **the text
//! of one key is one text**: `key_text` alone writes it, by [`json::write`] of the one form a saved state
//! holds the key in, whose texts are of the one writer of every JSON text
//! (`sce_json_text::write_quoted`), a record's members in the order of their names and not in the one
//! its schema declares them in: a saved state is read by the names, so a schema that only orders them
//! otherwise reads what a build before it wrote, and must write the same bytes.
//! `tests/json_text/table_row_key.json` holds them. A version of the document that gives an entry
//! another key is carried there by its migration, and its first write gives each table whole
//! ([`settled_places`]), which takes away every row of the version before.

use sce_portable_bytes::{Row, Rows, RowsRefused};

use super::{
    entry_pair, map_read_into, not_a, revisions_of, set_read_into, SavedShape, SavedState,
    StateRefusal,
};
use crate::json::{self, Value};
use crate::{BoundedMap, BoundedSet, MapKey, MapOrder};

/// One row of a table, as a store is given it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRow {
    /// The entry's key: the JSON text of what a saved state holds it as.
    pub key: Vec<u8>,
    /// The entry's place, above that of every entry put before it.
    pub place: u64,
    /// The entry's value, as its key is written; empty for a set's.
    pub value: Vec<u8>,
}

/// What a store is to be given of a table's rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedRows {
    /// What moved since the machine was last told that the store holds the table as it was
    /// ([`super::PersistentPolicy::settle_tables`]).
    Moved {
        /// The keys whose rows the store holds and the table does not.
        removed: Vec<Vec<u8>>,
        /// The rows put, each in place of the one its key has.
        put: Vec<SavedRow>,
    },
    /// Every row, in place of whatever the store holds: of a table no store is known to hold, or in
    /// which more moved than the save has room for ([`MovedRoom`]).
    Whole(Vec<SavedRow>),
}

/// One table of a machine as a save gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedTable {
    /// The id of the variable it is.
    pub table: &'static str,
    /// How many rows it has.
    pub rows: u64,
    /// The rows a store is to write of it.
    pub saved: SavedRows,
}

impl SavedTable {
    /// Whether a store has something to write of it.
    pub fn has_moved(&self) -> bool {
        match &self.saved {
            SavedRows::Moved { removed, put } => !removed.is_empty() || !put.is_empty(),
            SavedRows::Whole(_) => true,
        }
    }

    fn of(table: &'static str, rows: usize, saved: SavedRows) -> Self {
        Self {
            table,
            // A map holds fewer entries than 2^32.
            rows: rows as u64,
            saved,
        }
    }
}

/// How much of what moved in the tables of a machine one save gives as what moved (docs/adr/0249,
/// D10): so many rows, removed or put, and so many bytes of their keys and values. The tables use
/// it up in their order, and one that moved more than is left is given whole, as a store takes a
/// table it can keep in pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovedRoom {
    /// The rows it still has room for.
    pub rows: usize,
    /// The bytes it still has room for.
    pub bytes: usize,
}

impl MovedRoom {
    /// Room for whatever moved.
    pub const ENDLESS: Self = Self {
        rows: usize::MAX,
        bytes: usize::MAX,
    };

    /// Use what a row of `bytes` takes: whether there was room.
    fn take(&mut self, bytes: usize) -> bool {
        let (Some(rows), Some(bytes)) = (self.rows.checked_sub(1), self.bytes.checked_sub(bytes))
        else {
            return false;
        };
        *self = Self { rows, bytes };
        true
    }

    /// The rows `removed` and `put` as what moved in a table; `None`, the room left as it was,
    /// when there are more than it has room for. No row past the first there was no room for is
    /// written.
    fn moved(
        &mut self,
        removed: impl Iterator<Item = Vec<u8>>,
        put: impl Iterator<Item = SavedRow>,
    ) -> Option<SavedRows> {
        let mut room = *self;
        let removed = removed
            .map(|key| room.take(key.len()).then_some(key))
            .collect::<Option<Vec<_>>>()?;
        let put = put
            .map(|row| room.take(row.key.len() + row.value.len()).then_some(row))
            .collect::<Option<Vec<_>>>()?;
        *self = room;
        Some(SavedRows::Moved { removed, put })
    }
}

/// What a store is to be given of the map `map`, the variable `table`, its keys and values
/// written by `key` and `value` as a saved state writes them ([`super::map_to_saved`]). It costs
/// what moved, where the map is settled and `room` has room for it, and reads no other entry.
pub fn map_rows_to_saved<K: MapKey, V, const N: usize, O>(
    table: &'static str,
    map: &BoundedMap<K, V, N, Rows, O>,
    room: &mut MovedRoom,
    key: impl Fn(&K) -> Value,
    value: impl Fn(&V) -> Value,
) -> SavedTable {
    let row = |row: Row<'_, K, V>| SavedRow {
        key: key_text(key(row.key)),
        place: row.place,
        value: text_of(&value(row.value)),
    };
    let moved = if map.is_settled() {
        room.moved(
            map.rows_removed().map(|k| key_text(key(k))),
            map.rows_put().map(row),
        )
    } else {
        None
    };
    let saved = moved.unwrap_or_else(|| SavedRows::Whole(map.rows().map(row).collect()));
    SavedTable::of(table, map.len(), saved)
}

/// [`map_rows_to_saved`] of a set, whose rows hold no value.
pub fn set_rows_to_saved<K: MapKey, const N: usize, O>(
    table: &'static str,
    set: &BoundedSet<K, N, Rows, O>,
    room: &mut MovedRoom,
    key: impl Fn(&K) -> Value,
) -> SavedTable {
    let row = |row: Row<'_, K, ()>| SavedRow {
        key: key_text(key(row.key)),
        place: row.place,
        value: Vec::new(),
    };
    let moved = if set.is_settled() {
        room.moved(
            set.rows_removed().map(|k| key_text(key(k))),
            set.rows_put().map(row),
        )
    } else {
        None
    };
    let saved = moved.unwrap_or_else(|| SavedRows::Whole(set.rows().map(row).collect()));
    SavedTable::of(table, set.len(), saved)
}

/// The bytes of a row's value.
fn text_of(value: &Value) -> Vec<u8> {
    json::write(value).into_bytes()
}

/// The bytes a store finds a row by: the text of `key`, what a saved state holds the entry's key as,
/// with every record's members in the order of their names. The one writer of a key.
fn key_text(mut key: Value) -> Vec<u8> {
    order_by_name(&mut key);
    text_of(&key)
}

/// Put the members of every object `value` holds in the order of their names' UTF-8 bytes.
fn order_by_name(value: &mut Value) {
    match value {
        Value::Object(members) => {
            members.sort_by(|(one, _), (other, _)| one.cmp(other));
            for (_, member) in members {
                order_by_name(member);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(order_by_name),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Text(_) => {}
    }
}

/// The table `table` as a saved state holds it, put together from its rows, each its key and its
/// value, in the order of their places: the array of its entries, each `[key, value]`, or the key
/// alone where the row holds no value. Refused where a row holds no text a save writes.
pub fn table_of_rows<'r>(
    table: &str,
    rows: impl IntoIterator<Item = (&'r [u8], &'r [u8])>,
) -> Result<Value, StateRefusal> {
    let part = |bytes: &[u8], i: usize, of: &str| {
        let text = core::str::from_utf8(bytes).map_err(|_| {
            StateRefusal::new(format!("the {of} of the row '{table}[{i}]' is not UTF-8"))
        })?;
        json::parse(text).map_err(|why| {
            StateRefusal::new(format!("the {of} of the row '{table}[{i}]' is {why}"))
        })
    };
    rows.into_iter()
        .enumerate()
        .map(|(i, (key, value))| {
            let key = part(key, i, "key")?;
            Ok(if value.is_empty() {
                key
            } else {
                Value::Array(vec![key, part(value, i, "value")?])
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

/// The places the rows of tables have in the store a session is restored from, by the table's
/// name, each table's in the order of its entries in the saved state its rows were put together
/// into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TablePlaces(Vec<(String, Vec<u64>)>);

/// The places of no table.
const NO_PLACES: &TablePlaces = &TablePlaces::new();

impl TablePlaces {
    /// Those of a session whose store holds no row of it.
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The rows of `table` have `places`.
    pub fn set(&mut self, table: String, places: Vec<u64>) {
        self.0.push((table, places));
    }

    /// Those of `table`, or `None` where the store holds it not by its rows.
    pub fn of(&self, table: &str) -> Option<&[u64]> {
        self.0
            .iter()
            .find(|(name, _)| name == table)
            .map(|(_, places)| places.as_slice())
    }
}

/// The places a machine bound to `shape` restores its tables at from `saved`, whose rows have
/// `places` in the store: all of them where `saved` is a state this very version of the document
/// saves, whose rows are then the ones it would write, and none otherwise. A state of another
/// version, or of an earlier revision of a schema, is carried to this one by [`super::upgrade`], and
/// its rows are not: the machine's next save gives each table whole (docs/adr/0249, D5).
pub fn settled_places<'p>(
    places: &'p TablePlaces,
    saved: &SavedState,
    shape: &SavedShape,
) -> &'p TablePlaces {
    let (named, revisions) = revisions_of(shape);
    if saved.shape == named && saved.revisions == revisions {
        places
    } else {
        NO_PLACES
    }
}

/// [`map_read_into`] of a table: `saved`, the variable `what`, read into `map`. Where its entries
/// are the rows a store holds, at `places` in their order, the map is settled at them, and is
/// otherwise one no store holds. An entry the map refuses, a place not above the one before it
/// among them, refuses the restore.
pub fn map_rows_read_into<K: MapKey, V, const N: usize, O: MapOrder<K>>(
    map: &mut BoundedMap<K, V, N, Rows, O>,
    saved: &Value,
    what: &str,
    places: Option<&[u64]>,
    mut key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
    mut value: impl FnMut(&Value, &str) -> Result<V, StateRefusal>,
) -> Result<(), StateRefusal> {
    let Some(places) = places else {
        return map_read_into(map, saved, what, key, value);
    };
    let rows = placed(saved, what, places)?.map(|(item, at, place)| {
        let (held_key, held_value) = entry_pair(item, &at)?;
        Ok::<_, Unread>((
            key(held_key, &format!("{at}[0]"))?,
            place,
            value(held_value, &format!("{at}[1]"))?,
        ))
    });
    *map = BoundedMap::from_rows(crate::map_seed(), rows).map_err(|why| why.refusal(what))?;
    Ok(())
}

/// [`map_rows_read_into`] of a set.
pub fn set_rows_read_into<K: MapKey, const N: usize, O: MapOrder<K>>(
    set: &mut BoundedSet<K, N, Rows, O>,
    saved: &Value,
    what: &str,
    places: Option<&[u64]>,
    mut key: impl FnMut(&Value, &str) -> Result<K, StateRefusal>,
) -> Result<(), StateRefusal> {
    let Some(places) = places else {
        return set_read_into(set, saved, what, key);
    };
    let rows = placed(saved, what, places)?
        .map(|(item, at, place)| Ok::<_, Unread>((key(item, &at)?, place)));
    *set = BoundedSet::from_rows(crate::map_seed(), rows).map_err(|why| why.refusal(what))?;
    Ok(())
}

/// The entries of the saved table `saved`, the variable `what`, each named by its index and at its
/// place of `places`.
fn placed<'v>(
    saved: &'v Value,
    what: &'v str,
    places: &'v [u64],
) -> Result<impl Iterator<Item = (&'v Value, String, u64)>, StateRefusal> {
    let Value::Array(items) = saved else {
        return Err(not_a(saved, what, "an array"));
    };
    if items.len() != places.len() {
        return Err(StateRefusal::new(format!(
            "'{what}' holds {} entries at {} places",
            items.len(),
            places.len()
        )));
    }
    Ok(items
        .iter()
        .zip(places)
        .enumerate()
        .map(move |(i, (item, place))| (item, format!("{what}[{i}]"), *place)))
}

/// Why the rows of a table are none of its type.
enum Unread {
    /// An entry is not read as one.
    Entry(StateRefusal),
    /// The entries are together no table.
    Table(RowsRefused),
}

impl From<StateRefusal> for Unread {
    fn from(refusal: StateRefusal) -> Self {
        Self::Entry(refusal)
    }
}

impl From<RowsRefused> for Unread {
    fn from(refused: RowsRefused) -> Self {
        Self::Table(refused)
    }
}

impl Unread {
    /// The refusal of the restore of the table `what`.
    fn refusal(self, what: &str) -> StateRefusal {
        match self {
            Self::Entry(refusal) => refusal,
            Self::Table(refused) => StateRefusal::new(format!("'{what}' is no table: {refused}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SavedInvokes, SavedRevision, SavedValue};
    use super::*;
    use crate::{PutOutcome, RemoveOutcome};

    /// The key `key` of the type `ty` of a case of tests/json_text/table_row_key.json, as a saved state
    /// holds it.
    fn saved_key(ty: &str, key: &Value) -> Value {
        fn whole<T: core::str::FromStr + SavedValue>(key: &Value) -> Value {
            let Value::Text(text) = key else {
                panic!("a whole number is given as a text: {key:?}");
            };
            let Ok(number) = text.parse::<T>() else {
                panic!("{text} is no number of its type");
            };
            number.to_saved()
        }
        match (ty, key) {
            ("int32", _) => whole::<i32>(key),
            ("uint32", _) => whole::<u32>(key),
            ("int64", _) => whole::<i64>(key),
            ("uint64", _) => whole::<u64>(key),
            ("bool", Value::Bool(truth)) => truth.to_saved(),
            ("string", Value::Text(text)) => text.to_saved(),
            ("bytes", Value::Array(bytes)) => {
                let bytes: Vec<u8> = bytes
                    .iter()
                    .map(|byte| u8::from_saved(byte, "a byte").expect("a byte"))
                    .collect();
                super::super::bytes_to_saved(&bytes)
            }
            ("record", Value::Array(members)) => Value::Object(
                members
                    .iter()
                    .map(|member| match member {
                        Value::Array(member) => match member.as_slice() {
                            [Value::Text(name), Value::Text(ty), key] => {
                                (name.clone(), saved_key(ty, key))
                            }
                            other => panic!("no member: {other:?}"),
                        },
                        other => panic!("no member: {other:?}"),
                    })
                    .collect(),
            ),
            other => panic!("no key of the table: {other:?}"),
        }
    }

    /// docs/adr/0249, D3: the bytes a row is found by are the ones of
    /// tests/json_text/table_row_key.json, and read back as the key. Red if the writer of a key, or
    /// the form a saved state holds one in, moves a byte: the store would then hold two rows for one
    /// key of a table, and no other test would say so.
    #[test]
    fn a_key_is_one_text_for_ever() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../tests/json_text/table_row_key.json"
        );
        let table = std::fs::read_to_string(path).expect("the table of row keys");
        let table = json::parse(&table).expect("the table is JSON");
        let Some(Value::Array(cases)) = table.member("cases") else {
            panic!("the table has cases");
        };
        assert!(cases.len() >= 26, "the table lost cases: {}", cases.len());
        for case in cases {
            let (
                Some(Value::Text(name)),
                Some(Value::Text(ty)),
                Some(key),
                Some(Value::Text(text)),
            ) = (
                case.member("name"),
                case.member("type"),
                case.member("key"),
                case.member("text"),
            )
            else {
                panic!("a case has a name, a type, a key and a text: {case:?}");
            };
            let mut key = saved_key(ty, key);
            assert_eq!(
                core::str::from_utf8(&key_text(key.clone())),
                Ok(text.as_str()),
                "{name}"
            );
            order_by_name(&mut key);
            assert_eq!(json::parse(text), Ok(key), "{name}, read back");
        }
    }

    type Seats = BoundedMap<u32, i32, 3, Rows>;

    /// The higher key first.
    struct Highest;

    impl MapOrder<u32> for Highest {
        fn before(a: &u32, b: &u32) -> bool {
            a > b
        }
    }

    type Ranked = BoundedMap<u32, i32, 3, Rows, Highest>;
    type Tags = BoundedSet<String, 3, Rows>;

    fn saved<O>(map: &BoundedMap<u32, i32, 3, Rows, O>) -> SavedTable {
        let mut room = MovedRoom::ENDLESS;
        saved_within(&mut room, map)
    }

    fn saved_within<O>(room: &mut MovedRoom, map: &BoundedMap<u32, i32, 3, Rows, O>) -> SavedTable {
        map_rows_to_saved("seats", map, room, u32::to_saved, i32::to_saved)
    }

    fn read<O: MapOrder<u32>>(
        value: &str,
        places: Option<&[u64]>,
    ) -> Result<BoundedMap<u32, i32, 3, Rows, O>, String> {
        let mut map = BoundedMap::with_seed(crate::map_seed());
        let value = json::parse(value).expect("a JSON text");
        map_rows_read_into(
            &mut map,
            &value,
            "seats",
            places,
            u32::from_saved,
            i32::from_saved,
        )
        .map(|()| map)
        .map_err(|refusal| refusal.reason().to_string())
    }

    fn row(key: &str, place: u64, value: &str) -> SavedRow {
        SavedRow {
            key: key.as_bytes().to_vec(),
            place,
            value: value.as_bytes().to_vec(),
        }
    }

    /// A table no store holds is given whole, and one a store holds by what moved in it, and by
    /// nothing where nothing did; its count is of the table as it is. Red if a settled table is
    /// given whole, which is the cost the rows are there to spare, or if a table that did not move
    /// says it did, which writes a session nothing changed in.
    #[test]
    fn a_table_is_given_whole_once_and_then_by_what_moved() {
        let mut seats = Seats::with_seed(crate::map_seed());
        assert_eq!(seats.put(9, -2), PutOutcome::Inserted);
        assert_eq!(seats.put(7, 5), PutOutcome::Inserted);
        let whole = saved(&seats);
        assert_eq!(
            whole,
            SavedTable {
                table: "seats",
                rows: 2,
                saved: SavedRows::Whole(vec![row("9", 0, "-2"), row("7", 1, "5")]),
            }
        );
        assert!(whole.has_moved());
        seats.settle();
        assert!(!saved(&seats).has_moved());
        assert_eq!(seats.remove(&9), RemoveOutcome::Removed);
        assert_eq!(seats.put(7, 6), PutOutcome::Replaced);
        assert_eq!(seats.put(4, 1), PutOutcome::Inserted);
        let moved = saved(&seats);
        assert!(moved.has_moved());
        assert_eq!(moved.rows, 2);
        let SavedRows::Moved { removed, mut put } = moved.saved else {
            panic!("a settled table is given by what moved");
        };
        put.sort_by_key(|row| row.place);
        assert_eq!(removed, [b"9".to_vec()]);
        assert_eq!(put, [row("7", 1, "6"), row("4", 2, "1")]);
    }

    /// A table gives what moved while the save has room for it, by the rows and by their bytes, a
    /// removed row counting as one put does, and is given whole past that, using none of the room;
    /// the tables of a save use one room up. Red if a table past the room gives what moved, which
    /// one transaction would then hold, or if each table has the room to itself.
    #[test]
    fn a_table_that_moved_more_than_there_is_room_for_is_given_whole() {
        let mut seats = Seats::with_seed(crate::map_seed());
        for key in [1, 2, 3] {
            assert_eq!(seats.put(key, 10), PutOutcome::Inserted);
        }
        seats.settle();
        assert_eq!(seats.remove(&1), RemoveOutcome::Removed);
        assert_eq!(seats.put(2, 20), PutOutcome::Replaced);
        // Two rows, of one byte and of three.
        let within = |rows, bytes| {
            let mut room = MovedRoom { rows, bytes };
            let moved = matches!(
                saved_within(&mut room, &seats).saved,
                SavedRows::Moved { .. }
            );
            (moved, room.rows, room.bytes)
        };
        assert_eq!(within(2, 4), (true, 0, 0));
        assert_eq!(within(1, 4), (false, 1, 4));
        assert_eq!(within(2, 3), (false, 2, 3));
        assert_eq!(within(0, 0), (false, 0, 0));

        let mut room = MovedRoom { rows: 3, bytes: 99 };
        assert!(matches!(
            saved_within(&mut room, &seats).saved,
            SavedRows::Moved { .. }
        ));
        assert_eq!(
            saved_within(&mut room, &seats).saved,
            SavedRows::Whole(vec![row("2", 1, "20"), row("3", 2, "10")])
        );
        seats.settle();
        let mut none = MovedRoom { rows: 0, bytes: 0 };
        assert!(!saved_within(&mut none, &seats).has_moved());
    }

    /// The rows of a set are its keys, with no value, and are put together into the array a saved
    /// state holds a set as; a map's into the array of its entries. Red if a set's row is read back
    /// as an entry of a map.
    #[test]
    fn rows_are_put_together_into_the_saved_form_of_the_table() {
        let mut tags = Tags::with_seed(crate::map_seed());
        for tag in ["blue", "a \"b\""] {
            assert_eq!(tags.put(tag.to_string()), PutOutcome::Inserted);
        }
        let mut room = MovedRoom::ENDLESS;
        let given = set_rows_to_saved("tags", &tags, &mut room, String::to_saved);
        let SavedRows::Whole(rows) = &given.saved else {
            panic!("no store holds the set");
        };
        assert!(rows.iter().all(|row| row.value.is_empty()));
        let together = table_of_rows("tags", rows.iter().map(|r| (&r.key[..], &r.value[..])));
        assert_eq!(
            together,
            Ok(super::super::set_to_saved(&tags, String::to_saved))
        );
        let places: Vec<u64> = rows.iter().map(|row| row.place).collect();
        let mut back = Tags::with_seed(crate::map_seed());
        let value = together.expect("the set's");
        set_rows_read_into(&mut back, &value, "tags", Some(&places), String::from_saved)
            .expect("restores");
        assert_eq!(back, tags);
        assert!(back.is_settled());

        let rows = [(&b"9"[..], &b"-2"[..]), (&b"7"[..], &b"5"[..])];
        assert_eq!(
            table_of_rows("seats", rows).map(|value| json::write(&value)),
            Ok("[[9,-2],[7,5]]".to_string())
        );
        let refused = |rows: &[(&[u8], &[u8])]| {
            table_of_rows("seats", rows.iter().copied())
                .expect_err("no row a save writes")
                .reason()
                .to_string()
        };
        assert!(refused(&[(b"9", b"1"), (b"\xff", b"1")]).contains("the key of the row 'seats[1]'"));
        assert!(refused(&[(b"9", b"{")]).contains("the value of the row 'seats[0]'"));
    }

    /// A table read at the places its rows have in the store is settled at them, so its next save
    /// gives nothing, a row put after it takes a place above theirs, and one replaced keeps its
    /// own; read at none, it is one no store holds. A map of a named order stands in its order, and
    /// its rows keep their places. Red if the places are lost, which writes the rows of a later run
    /// at places the store holds for others.
    #[test]
    fn a_restored_table_is_settled_at_the_places_its_rows_have() {
        let mut seats: Seats = read("[[9,-2],[7,5]]", Some(&[4, 11])).expect("restores");
        assert!(!saved(&seats).has_moved());
        assert_eq!(seats.put(7, 6), PutOutcome::Replaced);
        assert_eq!(seats.put(1, 0), PutOutcome::Inserted);
        let SavedRows::Moved { put, .. } = saved(&seats).saved else {
            panic!("a restored table is settled");
        };
        assert_eq!(put, [row("7", 11, "6"), row("1", 12, "0")]);

        let ranked: Ranked = read("[[2,20],[5,50]]", Some(&[0, 3])).expect("restores");
        assert_eq!(
            ranked
                .rows()
                .map(|row| (*row.key, row.place))
                .collect::<Vec<_>>(),
            [(5, 3), (2, 0)]
        );

        let unheld: Seats = read("[[9,-2]]", None).expect("restores");
        assert!(matches!(saved(&unheld).saved, SavedRows::Whole(rows) if rows.len() == 1));
    }

    /// What is no table of its type is refused by what is wrong with it, naming the variable. Red
    /// if a store that gives one key twice restores the later row, which is a table no run left.
    #[test]
    fn rows_that_are_no_table_refuse_the_restore() {
        let refused = |value: &str, places: &[u64]| {
            read::<crate::PutOrder>(value, Some(places)).expect_err("no table")
        };
        let cases: [(&str, &[u64], &str); 7] = [
            ("[[1,1],[1,2]]", &[0, 1], "'seats' is no table"),
            ("[[1,1],[2,2]]", &[1, 1], "'seats' is no table"),
            (
                "[[1,1],[2,2],[3,3],[4,4]]",
                &[0, 1, 2, 3],
                "'seats' is no table",
            ),
            ("[[1,1],[2,\"x\"]]", &[0, 1], "'seats[1][1]'"),
            ("[[1,1],2]", &[0, 1], "'seats[1]'"),
            ("[[1,1]]", &[0, 1], "1 entries at 2 places"),
            ("{}", &[], "'seats'"),
        ];
        for (value, places, why) in cases {
            let said = refused(value, places);
            assert!(said.contains(why), "{value}: {said}");
        }
    }

    const PLAIN: SavedShape = SavedShape {
        first: "a",
        revised: "b",
        format2_first: "c",
        format2_revised: "d",
        legacy: &["old"],
        records: &[],
        enums: &[],
        features: None,
        migrations: &[],
    };

    /// The rows of a session are the machine's own where the state is one this version saves, and
    /// no row is where it is of another shape, of an earlier spelling of this one, or of another
    /// revision of a schema: the machine then writes each table whole (docs/adr/0249, D5). Red if a
    /// state an `upgrade` carries over keeps the places of its rows, whose store would hold rows of
    /// two versions under a checkpoint that names one.
    #[test]
    fn a_state_of_another_version_settles_no_table() {
        let mut places = TablePlaces::new();
        places.set("seats".to_string(), vec![3]);
        let state = |shape: &str| SavedState {
            shape: shape.to_string(),
            configuration: vec!["a".to_string()],
            current: "a".to_string(),
            variables: Vec::new(),
            history: Vec::new(),
            pending: Vec::new(),
            invokes: SavedInvokes::Resumed(Vec::new()),
            session_id: "s".to_string(),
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
        };
        let own = state("c");
        assert_eq!(
            settled_places(&places, &own, &PLAIN).of("seats"),
            Some(&[3][..])
        );
        assert_eq!(settled_places(&places, &own, &PLAIN).of("tags"), None);
        for shape in ["b", "old", "z"] {
            let other = state(shape);
            assert_eq!(settled_places(&places, &other, &PLAIN), &TablePlaces::new());
        }
        let mut revised = own;
        revised.revisions.push((
            "e".to_string(),
            SavedRevision {
                revision: 2,
                fields: "f".to_string(),
            },
        ));
        assert_eq!(
            settled_places(&places, &revised, &PLAIN),
            &TablePlaces::new()
        );
    }
}
