// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The wire of a subscription to a published value (docs/adr/0152, D3 and D4): the four patterns
//! the envelope gives it, 10 to 13, whose data are the records of `sce:std/mesh`
//! (`value_subscribe`, `value_reset`, `value_change` and `value_end`), and the CBOR arrays those
//! records carry as byte strings.
//!
//! * **A key** is the deterministic CBOR array of its columns; the one row of a value that is one
//!   row has the empty array, [`super::ONE_ROW`].
//! * **A row** is the CBOR array of two byte strings, its key and its value's deterministic CBOR,
//!   and **rows** are the array of them, in the order the publisher's store keeps the keys in.
//! * **A move** is the CBOR array of four items: the number of the subscription, the version it
//!   moves the value from, the rows changed since, as an array of rows, and the keys removed since,
//!   as an array of byte strings. **Moves** are the array of them.
//!
//! The envelope of a value pattern is read by no window and no engine: each states what a client
//! holds or what it is owed, and a repeat changes nothing (D4). Its id is therefore made of what
//! it states, the pattern and the number of its subscription (the version, for a unit), so a
//! repeat carries the id of the first; its event names its pattern, and its data is in the CBOR
//! codec.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::{CodecError, SceCursor, VecSink};
use sce_rust_session_store::Generation;

use crate::generated::envelope::Envelope;
use crate::generated::pattern_kind::PatternKind;
use crate::generated::payload_codec::PayloadCodec;
use crate::generated::value_change::ValueChange;
use crate::generated::value_end::ValueEnd;
pub use crate::generated::value_end_reason::ValueEndReason;
use crate::generated::value_page::ValuePage;
use crate::generated::value_reset::ValueReset;
use crate::generated::value_subscribe::ValueSubscribe;

/// One row of a value: its key and its bytes, each as the wire carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The deterministic CBOR array of the key's columns.
    pub key: Vec<u8>,
    /// The value's deterministic CBOR.
    pub bytes: Vec<u8>,
}

/// What a client holds of a value, as its `valueSubscribe` names it (D3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cursor {
    /// Nothing: a new subscription, or a client whose store was lost.
    Nothing,
    /// The value whole, at `version` of `generation`.
    Whole {
        generation: Generation,
        version: u64,
    },
    /// A reset of `generation` whose first page was read at `first`, its next page after the key
    /// `after`.
    Reading {
        generation: Generation,
        first: u64,
        after: Vec<u8>,
    },
}

impl Cursor {
    /// The cursor as the session store reads it.
    pub fn as_store(&self) -> sce_rust_session_store::Cursor<'_> {
        match self {
            Cursor::Nothing => sce_rust_session_store::Cursor::Nothing,
            Cursor::Whole {
                generation,
                version,
            } => sce_rust_session_store::Cursor::Whole {
                generation,
                version: *version,
            },
            Cursor::Reading {
                generation,
                first,
                after,
            } => sce_rust_session_store::Cursor::Reading {
                generation,
                first: *first,
                after,
            },
        }
    }
}

/// A subscription a client asks for: the value, the key of its session, and the cursor it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// The id of the publishing document's variable.
    pub value: String,
    /// The key of the session the value is of, as the publisher spells it; `None` where the
    /// publisher reads no key from the subscriber (one session, or the subscriber's own name).
    pub session_key: Option<String>,
    pub cursor: Cursor,
}

/// Pattern 10, `valueSubscribe`: client to server, a subscription's number and what it asks,
/// or, with nothing asked, the number of one to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subscribe {
    pub number: u64,
    pub asked: Option<Asked>,
}

/// Pattern 11, `valueReset`: server to client, one page of one value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reset {
    pub number: u64,
    pub generation: Generation,
    /// The session's version the page was read at.
    pub version: u64,
    /// The version the reset's first page was read at.
    pub first: u64,
    /// The key the page starts after; `None` for the first page.
    pub after: Option<Vec<u8>>,
    /// The last key the page covers; `None` for a page of no row.
    pub through: Option<Vec<u8>>,
    /// Its rows, in the order the publisher's store keeps their keys in.
    pub rows: Vec<Row>,
    /// Whether it is the reset's last page.
    pub last: bool,
}

/// One value a unit moves: the subscription, the version it moves the value from, and what
/// changed since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub number: u64,
    pub from: u64,
    pub rows: Vec<Row>,
    /// The keys removed since.
    pub removed: Vec<Vec<u8>>,
}

/// Pattern 12, `valueChange`: server to client, one unit of one session, all or none: the
/// session's version it brings the client to, and each value it moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub version: u64,
    pub moves: Vec<Move>,
}

/// Pattern 13, `valueEnd`: server to client, that a subscription ended, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    pub number: u64,
    pub reason: ValueEndReason,
}

/// What the data of a value pattern states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Subscribe(Subscribe),
    Reset(Reset),
    Change(Change),
    End(End),
}

/// Why bytes are no value pattern's data, or a value has no envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// The record, or an array it carries, does not decode, or a value is past its bound.
    Codec(CodecError),
    /// Bytes follow an array that a byte string carries whole.
    Trailing,
    /// A `valueSubscribe` names a cursor of no form of D3: a key to continue after with no
    /// generation or version, or a generation without its version.
    Cursor,
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::Codec(error) => write!(f, "it does not decode: {error:?}"),
            WireError::Trailing => f.write_str("bytes follow the array it carries"),
            WireError::Cursor => f.write_str("its cursor is of no form a client holds"),
        }
    }
}

impl From<CodecError> for WireError {
    fn from(error: CodecError) -> Self {
        WireError::Codec(error)
    }
}

impl Value {
    /// The pattern the envelope that carries it is of.
    pub fn pattern(&self) -> PatternKind {
        match self {
            Value::Subscribe(_) => PatternKind::ValueSubscribe,
            Value::Reset(_) => PatternKind::ValueReset,
            Value::Change(_) => PatternKind::ValueChange,
            Value::End(_) => PatternKind::ValueEnd,
        }
    }

    /// The number its id is made of: the subscription's, or the version of a unit.
    fn named(&self) -> u64 {
        match self {
            Value::Subscribe(subscribe) => subscribe.number,
            Value::Reset(reset) => reset.number,
            Value::Change(change) => change.version,
            Value::End(end) => end.number,
        }
    }

    /// The deterministic CBOR of its record.
    pub fn data(&self) -> Result<Vec<u8>, WireError> {
        Ok(match self {
            Value::Subscribe(subscribe) => subscribe_data(subscribe)?,
            Value::Reset(reset) => {
                let rows = rows_bytes(&reset.rows);
                ValueReset {
                    number: reset.number,
                    generation: (&reset.generation).into(),
                    version: reset.version,
                    first: reset.first,
                    after: reset.after.as_deref().map(TryFrom::try_from).transpose()?,
                    through: reset
                        .through
                        .as_deref()
                        .map(TryFrom::try_from)
                        .transpose()?,
                    rows: rows.as_slice().try_into()?,
                    page: if reset.last {
                        ValuePage::Last
                    } else {
                        ValuePage::More
                    },
                }
                .encode_to_vec()
            }
            Value::Change(change) => {
                let moves = moves_bytes(&change.moves);
                ValueChange {
                    version: change.version,
                    moves: moves.as_slice().try_into()?,
                }
                .encode_to_vec()
            }
            Value::End(end) => ValueEnd {
                number: end.number,
                reason: end.reason,
            }
            .encode_to_vec(),
        })
    }

    /// The envelope that carries it from `source`, an instance `instance` of it when that names
    /// one (docs/adr/0113, D2).
    pub fn envelope(&self, source: &str, instance: Option<&str>) -> Result<Vec<u8>, WireError> {
        let data = self.data()?;
        let pattern = self.pattern();
        let id = value_id(pattern, self.named());
        Ok(Envelope {
            id: (&id).into(),
            source: source.try_into()?,
            instance: instance.map(TryFrom::try_from).transpose()?,
            event_type: pattern.declared_name().try_into()?,
            pattern,
            datacontenttype: PayloadCodec::Cbor,
            data: data.as_slice().try_into()?,
            ..Envelope::new()
        }
        .encode_to_vec())
    }

    /// The value the data `data` of an envelope of `pattern` states; `None` for a pattern that
    /// is none of a subscription's.
    pub fn read(pattern: PatternKind, data: &[u8]) -> Option<Result<Value, WireError>> {
        Some(match pattern {
            PatternKind::ValueSubscribe => read_subscribe(data).map(Value::Subscribe),
            PatternKind::ValueReset => read_reset(data).map(Value::Reset),
            PatternKind::ValueChange => read_change(data).map(Value::Change),
            PatternKind::ValueEnd => read_end(data).map(Value::End),
            _ => return None,
        })
    }
}

/// The value an envelope's bytes carry: `None` for bytes that are no envelope, or an envelope of
/// a pattern that is none of a subscription's; the sender's name with what it states otherwise.
pub fn read_envelope(bytes: &[u8]) -> Option<(String, Result<Value, WireError>)> {
    let envelope = Envelope::decode(&mut SceCursor::new(bytes)).ok()?;
    let value = Value::read(envelope.pattern, envelope.data.as_slice())?;
    Some((envelope.source.as_str().to_string(), value))
}

/// The id of a value envelope of `pattern` that names `named`: the pattern's number in its first
/// two bytes and `named` in the last eight, big-endian, so a repeat has the id of the first.
pub fn value_id(pattern: PatternKind, named: u64) -> [u8; 16] {
    let mut id = [0u8; 16];
    id[..2].copy_from_slice(&pattern.to_underlying().to_be_bytes());
    id[8..].copy_from_slice(&named.to_be_bytes());
    id
}

fn subscribe_data(subscribe: &Subscribe) -> Result<Vec<u8>, WireError> {
    let mut record = ValueSubscribe {
        number: subscribe.number,
        ..ValueSubscribe::new()
    };
    let Some(asked) = &subscribe.asked else {
        return Ok(record.encode_to_vec());
    };
    record.value = Some(asked.value.as_str().try_into()?);
    record.session_key = asked
        .session_key
        .as_deref()
        .map(|key| key.as_bytes().try_into())
        .transpose()?;
    match &asked.cursor {
        Cursor::Nothing => {}
        Cursor::Whole {
            generation,
            version,
        } => {
            record.generation = Some(generation.into());
            record.version = Some(*version);
        }
        Cursor::Reading {
            generation,
            first,
            after,
        } => {
            record.generation = Some(generation.into());
            record.version = Some(*first);
            record.after = Some(after.as_slice().try_into()?);
        }
    }
    Ok(record.encode_to_vec())
}

fn read_subscribe(data: &[u8]) -> Result<Subscribe, WireError> {
    let mut cursor = SceCursor::new(data);
    let record = ValueSubscribe::decode(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    let Some(value) = record.value else {
        return Ok(Subscribe {
            number: record.number,
            asked: None,
        });
    };
    let generation = record.generation.map(<Generation>::from);
    let after = record.after.map(|after| after.as_slice().to_vec());
    let cursor = match (generation, record.version, after) {
        (None, None, None) => Cursor::Nothing,
        (Some(generation), Some(version), None) => Cursor::Whole {
            generation,
            version,
        },
        (Some(generation), Some(first), Some(after)) => Cursor::Reading {
            generation,
            first,
            after,
        },
        _ => return Err(WireError::Cursor),
    };
    let session_key = record
        .session_key
        .map(|key| {
            core::str::from_utf8(key.as_slice())
                .map(str::to_string)
                .map_err(|_| WireError::Codec(CodecError::InvalidUtf8))
        })
        .transpose()?;
    Ok(Subscribe {
        number: record.number,
        asked: Some(Asked {
            value: value.as_str().to_string(),
            session_key,
            cursor,
        }),
    })
}

fn read_reset(data: &[u8]) -> Result<Reset, WireError> {
    let mut cursor = SceCursor::new(data);
    let record = ValueReset::decode(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    Ok(Reset {
        number: record.number,
        generation: record.generation.into(),
        version: record.version,
        first: record.first,
        after: record.after.map(|after| after.as_slice().to_vec()),
        through: record.through.map(|through| through.as_slice().to_vec()),
        rows: read_rows(record.rows.as_slice())?,
        last: record.page == ValuePage::Last,
    })
}

fn read_change(data: &[u8]) -> Result<Change, WireError> {
    let mut cursor = SceCursor::new(data);
    let record = ValueChange::decode(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    Ok(Change {
        version: record.version,
        moves: read_moves(record.moves.as_slice())?,
    })
}

fn read_end(data: &[u8]) -> Result<End, WireError> {
    let mut cursor = SceCursor::new(data);
    let record = ValueEnd::decode(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    Ok(End {
        number: record.number,
        reason: record.reason,
    })
}

/// Write the array of `rows`.
fn write_rows(out: &mut Vec<u8>, rows: &[Row]) {
    let sink = &mut VecSink::new(out);
    let Ok(()) = cbor::write_array_head(sink, rows.len() as u64);
    for row in rows {
        let Ok(()) = cbor::write_array_head(sink, 2);
        let Ok(()) = cbor::write_bytes(sink, &row.key);
        let Ok(()) = cbor::write_bytes(sink, &row.bytes);
    }
}

/// Write the array of `keys`, each a byte string.
fn write_keys(out: &mut Vec<u8>, keys: &[Vec<u8>]) {
    let sink = &mut VecSink::new(out);
    let Ok(()) = cbor::write_array_head(sink, keys.len() as u64);
    for key in keys {
        let Ok(()) = cbor::write_bytes(sink, key);
    }
}

/// The deterministic CBOR array of `rows`, as a page carries it.
pub fn rows_bytes(rows: &[Row]) -> Vec<u8> {
    let mut out = Vec::new();
    write_rows(&mut out, rows);
    out
}

/// The deterministic CBOR array of `moves`, as a unit carries it.
pub fn moves_bytes(moves: &[Move]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let sink = &mut VecSink::new(&mut out);
        let Ok(()) = cbor::write_array_head(sink, moves.len() as u64);
    }
    for moved in moves {
        {
            let sink = &mut VecSink::new(&mut out);
            let Ok(()) = cbor::write_array_head(sink, 4);
            let Ok(()) = cbor::write_uint(sink, moved.number);
            let Ok(()) = cbor::write_uint(sink, moved.from);
        }
        write_rows(&mut out, &moved.rows);
        write_keys(&mut out, &moved.removed);
    }
    out
}

/// The head of an array of exactly `items` items.
fn expect_items(cursor: &mut SceCursor<'_>, items: u64) -> Result<(), WireError> {
    if cbor::read_array_len(cursor)? != items {
        return Err(WireError::Codec(CodecError::CborWrongLength));
    }
    Ok(())
}

/// How many items an array whose head says `count` may hold before its bytes are read: no more
/// than bytes remain, so a head that lies allocates nothing it cannot fill.
fn room(cursor: &SceCursor<'_>, count: u64) -> usize {
    usize::try_from(count)
        .unwrap_or(usize::MAX)
        .min(cursor.remaining())
}

fn take_rows(cursor: &mut SceCursor<'_>) -> Result<Vec<Row>, WireError> {
    let count = cbor::read_array_len(cursor)?;
    let mut rows = Vec::with_capacity(room(cursor, count));
    for _ in 0..count {
        expect_items(cursor, 2)?;
        let key = cbor::read_bytes(cursor, None)?.to_vec();
        let bytes = cbor::read_bytes(cursor, None)?.to_vec();
        rows.push(Row { key, bytes });
    }
    Ok(rows)
}

fn take_keys(cursor: &mut SceCursor<'_>) -> Result<Vec<Vec<u8>>, WireError> {
    let count = cbor::read_array_len(cursor)?;
    let mut keys = Vec::with_capacity(room(cursor, count));
    for _ in 0..count {
        keys.push(cbor::read_bytes(cursor, None)?.to_vec());
    }
    Ok(keys)
}

/// The rows the array `bytes` holds, which nothing follows.
pub fn read_rows(bytes: &[u8]) -> Result<Vec<Row>, WireError> {
    let mut cursor = SceCursor::new(bytes);
    let rows = take_rows(&mut cursor)?;
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    Ok(rows)
}

/// The moves the array `bytes` holds, which nothing follows.
pub fn read_moves(bytes: &[u8]) -> Result<Vec<Move>, WireError> {
    let mut cursor = SceCursor::new(bytes);
    let count = cbor::read_array_len(&mut cursor)?;
    let mut moves = Vec::with_capacity(room(&cursor, count));
    for _ in 0..count {
        expect_items(&mut cursor, 4)?;
        let number = cbor::read_uint(&mut cursor)?;
        let from = cbor::read_uint(&mut cursor)?;
        let rows = take_rows(&mut cursor)?;
        let removed = take_keys(&mut cursor)?;
        moves.push(Move {
            number,
            from,
            rows,
            removed,
        });
    }
    if cursor.remaining() != 0 {
        return Err(WireError::Trailing);
    }
    Ok(moves)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn row(key: &[u8], bytes: &[u8]) -> Row {
        Row {
            key: key.to_vec(),
            bytes: bytes.to_vec(),
        }
    }

    /// D4: a page's rows are the array of `[key, value]` byte strings, written in the shortest
    /// heads, and read back as they were written; bytes after the array are refused. Red if a row
    /// is written as a map, or a trailing byte is read past.
    #[test]
    fn rows_are_an_array_of_key_and_value_byte_strings() {
        let rows = vec![row(&[0x80], &[0x18, 24]), row(&[0x81, 0x01], &[0x02])];
        let bytes = rows_bytes(&rows);
        assert_eq!(
            bytes,
            [0x82, 0x82, 0x41, 0x80, 0x42, 0x18, 24, 0x82, 0x42, 0x81, 0x01, 0x41, 0x02]
        );
        assert_eq!(read_rows(&bytes), Ok(rows));
        let mut followed = bytes;
        followed.push(0x00);
        assert_eq!(read_rows(&followed), Err(WireError::Trailing));
    }

    /// D4 and `value_change.scxml`: a move is `[number, from, rows, removed]`, its rows inline as
    /// a page holds them and its removals an array of keys. Red if a move's fields are written in
    /// another order, or a move of three items is read.
    #[test]
    fn a_move_is_its_number_its_version_its_rows_and_its_removals() {
        let moves = vec![
            Move {
                number: 3,
                from: 7,
                rows: vec![row(&[0x80], &[0x01])],
                removed: Vec::new(),
            },
            Move {
                number: 4,
                from: 7,
                rows: Vec::new(),
                removed: vec![vec![0x80]],
            },
        ];
        let bytes = moves_bytes(&moves);
        assert_eq!(
            bytes,
            [
                0x82, 0x84, 0x03, 0x07, 0x81, 0x82, 0x41, 0x80, 0x41, 0x01, 0x80, 0x84, 0x04, 0x07,
                0x80, 0x81, 0x41, 0x80
            ]
        );
        assert_eq!(read_moves(&bytes), Ok(moves));
        assert_eq!(
            read_moves(&[0x81, 0x83, 0x01, 0x02, 0x80]),
            Err(WireError::Codec(CodecError::CborWrongLength))
        );
    }

    /// D3: each form of cursor is carried by the fields of `value_subscribe.scxml` that name it,
    /// an end by the number alone, and a key to continue after with no generation is refused.
    /// Red if a reset's cursor is read as a whole one, or an end is read as a subscribe.
    #[test]
    fn a_subscribe_carries_each_form_of_cursor_and_an_end_its_number_alone() {
        let generation = [9u8; 16];
        for cursor in [
            Cursor::Nothing,
            Cursor::Whole {
                generation,
                version: 12,
            },
            Cursor::Reading {
                generation,
                first: 10,
                after: vec![0x81, 0x05],
            },
        ] {
            let subscribe = Value::Subscribe(Subscribe {
                number: 2,
                asked: Some(Asked {
                    value: "members".to_string(),
                    session_key: Some("r1".to_string()),
                    cursor,
                }),
            });
            let data = subscribe.data().expect("within its bounds");
            assert_eq!(
                Value::read(PatternKind::ValueSubscribe, &data),
                Some(Ok(subscribe))
            );
        }
        let end = Value::Subscribe(Subscribe {
            number: 5,
            asked: None,
        });
        let data = end.data().expect("within its bounds");
        assert_eq!(
            Value::read(PatternKind::ValueSubscribe, &data),
            Some(Ok(end))
        );
        let unnamed = ValueSubscribe {
            number: 1,
            value: Some("members".try_into().unwrap()),
            after: Some((&[0x80u8][..]).try_into().unwrap()),
            ..ValueSubscribe::new()
        }
        .encode_to_vec();
        assert_eq!(
            Value::read(PatternKind::ValueSubscribe, &unnamed),
            Some(Err(WireError::Cursor))
        );
    }

    /// D4: an envelope of each value pattern carries its record in the CBOR codec under its
    /// pattern, its id made of what it states, so a repeat has the id of the first; an envelope
    /// of another pattern is none of a subscription's. Red if a page is carried under another
    /// pattern, or two repeats carry two ids.
    #[test]
    fn a_value_envelope_carries_its_record_under_its_pattern() {
        let reset = Value::Reset(Reset {
            number: 2,
            generation: [1; 16],
            version: 20,
            first: 18,
            after: Some(vec![0x81, 0x01]),
            through: Some(vec![0x81, 0x03]),
            rows: vec![row(&[0x81, 0x02], &[0x05]), row(&[0x81, 0x03], &[0x06])],
            last: true,
        });
        let change = Value::Change(Change {
            version: 21,
            moves: vec![Move {
                number: 2,
                from: 18,
                rows: Vec::new(),
                removed: vec![vec![0x81, 0x02]],
            }],
        });
        let end = Value::End(End {
            number: 2,
            reason: ValueEndReason::BoundReached,
        });
        for value in [reset, change, end] {
            let envelope = value.envelope("rooms", None).expect("within its bounds");
            assert_eq!(
                read_envelope(&envelope),
                Some(("rooms".to_string(), Ok(value.clone())))
            );
            assert_eq!(envelope, value.envelope("rooms", None).unwrap());
            let decoded = Envelope::decode(&mut SceCursor::new(&envelope)).unwrap();
            assert_eq!(decoded.pattern, value.pattern());
            assert_eq!(decoded.datacontenttype, PayloadCodec::Cbor);
        }
        let other = Envelope {
            id: (&[0u8; 16]).into(),
            source: "rooms".try_into().unwrap(),
            event_type: "go".try_into().unwrap(),
            pattern: PatternKind::FireForget,
            ..Envelope::new()
        }
        .encode_to_vec();
        assert_eq!(read_envelope(&other), None);
        assert_ne!(
            value_id(PatternKind::ValueReset, 2),
            value_id(PatternKind::ValueEnd, 2)
        );
    }
}
