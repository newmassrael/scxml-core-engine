// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The changelogs of the values a session publishes (ADR 0152, D2), sealed (ADR 0109, D8).
//!
//! - A changelog is kept under the entry of its session's key, the name of its value and the entry
//!   of its viewer ([`Sealed::digest_of`]; the empty text for a value every subscriber is given the
//!   same). The names of the machine and of the value are the deployment's, in the clear.
//! - A row is kept under the **entry of its key**: the keyed digest of the changelog's names and the
//!   key, so equal keys of two changelogs have two entries. The wrapped store orders a changelog by
//!   the entries, which is the one order a reset is read in; a client continues it by the key it
//!   ended at, whose entry the store makes again.
//! - In place of a row's bytes the wrapped store is given their **digest**: the keyed digest of the
//!   same names, the key and the bytes. Two records of one value differ, and the wrapped store
//!   compares what it is given to tell a row that did not change (its version is kept, and no
//!   subscriber is owed it), inside the transaction that writes the row, whatever the batch wrote
//!   before it. The medium shows by it that a row was given a value it held before, and nothing of
//!   the value.
//! - Beside them are two records: of the key, `[key, sealed]` (`STORE_VALUE_KEYS`), which a
//!   removal's marker keeps, since a subscriber is told which key was removed; and of the value,
//!   `[bytes, blobs, sealed]` (`STORE_VALUE_ROWS`), which ends with the row. Both are bound to the
//!   changelog's names and the row's entry, so one moved to another row does not open; and what they
//!   open to must have the entry, the digest and the grants the row is kept under.
//! - The address of a blob a row names is the SHA-256 of the blob's bytes, which whoever holds the
//!   bytes can make, so a grant is kept under the address's keyed digest and the address itself is
//!   inside the value's record.
//! - Generations, versions, floors and the moments of removals are the wrapped store's, which
//!   compares them.

use sce_forge_runtime::cbor::{
    read_array_len, read_bytes, write_array_head, write_bytes, write_text,
};
use sce_forge_runtime::codec::CodecError;
use sce_rust_session_store::{
    Address, CaughtUp, Changelog, Cursor, Edit, Failure, Generation, Markers, Owed, Owing,
    Published, Removed, Row, RowPlace, SealedRow, SessionStore, ValueRow, ValueStore, ValueWrite,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, Reseal, Resealed, SealError, Sealed};
use crate::cose::put;

/// The name the keys of the rows of a `ValueStore` are sealed for.
pub const STORE_VALUE_KEYS: &str = "value_keys";
/// The name the values of the rows of a `ValueStore` are sealed for.
pub const STORE_VALUE_ROWS: &str = "value_rows";

/// How many rows one page of a re-seal pass lists.
const PAGE: usize = 256;

/// A changelog by the names the wrapped store keeps it under.
#[derive(Clone, Copy)]
struct Log<'a> {
    machine: &'a str,
    /// The entry of the session's key.
    session: &'a str,
    value: &'a str,
    /// The entry of the viewer, empty where the value has none.
    viewer: &'a str,
}

impl Log<'_> {
    /// The changelog's names and then `rest`, as one CBOR array, so no two lists are written
    /// alike, and none is the bytes of a text, whose keyed digest is another key's entry.
    fn naming(&self, rest: &[&[u8]]) -> Zeroizing<Vec<u8>> {
        let names = [self.machine, self.session, self.value, self.viewer];
        let lengths = names.iter().map(|name| name.len()).sum::<usize>()
            + rest.iter().map(|part| part.len()).sum::<usize>();
        encoded(lengths + 9 * (1 + names.len() + rest.len()), |w| {
            put(write_array_head(w, (names.len() + rest.len()) as u64));
            for name in names {
                put(write_text(w, name));
            }
            for part in rest {
                put(write_bytes(w, part));
            }
        })
    }
}

/// The payload of a row's key and of the bytes given beside it.
fn key_payload(key: &[u8], sealed: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(key.len() + sealed.len() + 27, |w| {
        put(write_array_head(w, 2));
        put(write_bytes(w, key));
        put(write_bytes(w, sealed));
    })
}

/// What the payload of a row's key holds.
struct OpenedKey {
    key: Vec<u8>,
    sealed: Vec<u8>,
}

fn key_of(plaintext: &[u8]) -> Result<OpenedKey, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 2)?;
        let key = read_bytes(c, None)?.to_vec();
        let sealed = read_bytes(c, None)?.to_vec();
        Ok(OpenedKey { key, sealed })
    })
}

/// The payload of a row's bytes, of the addresses of the blobs they name and of the bytes given
/// beside them.
fn value_payload(bytes: &[u8], blobs: &[Address], sealed: &[u8]) -> Zeroizing<Vec<u8>> {
    let lengths = bytes.len() + sealed.len() + blobs.len() * (size_of::<Address>() + 9);
    encoded(lengths + 36, |w| {
        put(write_array_head(w, 3));
        put(write_bytes(w, bytes));
        put(write_array_head(w, blobs.len() as u64));
        for address in blobs {
            put(write_bytes(w, address));
        }
        put(write_bytes(w, sealed));
    })
}

/// What the payload of a row's value holds.
struct OpenedValue {
    bytes: Vec<u8>,
    blobs: Vec<Address>,
    sealed: Vec<u8>,
}

fn value_of(plaintext: &[u8]) -> Result<OpenedValue, SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 3)?;
        let bytes = read_bytes(c, None)?.to_vec();
        let count = read_array_len(c)?;
        let mut blobs = Vec::new();
        for _ in 0..count {
            blobs.push(
                Address::try_from(read_bytes(c, None)?).map_err(|_| CodecError::CborWrongLength)?,
            );
        }
        let sealed = read_bytes(c, None)?.to_vec();
        Ok(OpenedValue {
            bytes,
            blobs,
            sealed,
        })
    })
}

/// `addresses`, each once in the order of their bytes, as a store answers what a row names.
fn each_once(mut addresses: Vec<Address>) -> Vec<Address> {
    addresses.sort_unstable();
    addresses.dedup();
    addresses
}

/// A row as the wrapped store is given it: its key's entry, its bytes' digest, the entries of the
/// addresses it names and its two records.
struct KeptRow {
    entry: Address,
    digest: Address,
    blobs: Vec<Address>,
    key: Vec<u8>,
    value: Vec<u8>,
}

/// What a write does to one changelog, as the wrapped store is given it.
enum KeptEdit<'a> {
    Start {
        generation: &'a Generation,
        rows: Vec<KeptRow>,
    },
    Change {
        rows: Vec<KeptRow>,
        /// The entries of the keys removed.
        removed: Vec<Address>,
        markers: Markers,
    },
    Drop,
}

/// What a write does to one changelog, sealed.
pub(super) struct SealedValues<'a> {
    value: &'a str,
    viewer: String,
    edit: KeptEdit<'a>,
}

/// The rows and the removed keys of a [`SealedValues`], as the wrapped store is given them.
pub(super) struct GivenRows<'a> {
    rows: Vec<Row<'a>>,
    removed: Vec<&'a [u8]>,
}

impl SealedValues<'_> {
    /// The rows and the removed keys the wrapped store is given.
    pub(super) fn rows(&self) -> GivenRows<'_> {
        let (rows, removed): (&[KeptRow], &[Address]) = match &self.edit {
            KeptEdit::Start { rows, .. } => (rows, &[]),
            KeptEdit::Change { rows, removed, .. } => (rows, removed),
            KeptEdit::Drop => (&[], &[]),
        };
        GivenRows {
            rows: rows
                .iter()
                .map(|row| Row {
                    key: &row.entry,
                    bytes: &row.digest,
                    blobs: &row.blobs,
                    sealed_key: &row.key,
                    sealed: &row.value,
                })
                .collect(),
            removed: removed.iter().map(<[u8; 32]>::as_slice).collect(),
        }
    }

    /// The write the wrapped store is given, of `given`, what [`Self::rows`] answered.
    pub(super) fn given<'a>(&'a self, given: &'a GivenRows<'a>) -> ValueWrite<'a> {
        ValueWrite {
            of: Published {
                value: self.value,
                viewer: &self.viewer,
            },
            edit: match &self.edit {
                KeptEdit::Start { generation, .. } => Edit::Start {
                    generation,
                    rows: &given.rows,
                },
                KeptEdit::Change { markers, .. } => Edit::Change {
                    rows: &given.rows,
                    removed: &given.removed,
                    markers: *markers,
                },
                KeptEdit::Drop => Edit::Drop,
            },
        }
    }
}

impl<S> Sealed<S> {
    /// The entry a viewer is kept under: the empty text, which names none, as it is.
    pub(super) fn viewer_entry(&self, viewer: &str) -> String {
        if viewer.is_empty() {
            String::new()
        } else {
            self.digest_of(viewer)
        }
    }

    /// The entry the key `key` of the changelog `log` is kept under.
    fn key_entry(&self, log: Log<'_>, key: &[u8]) -> Address {
        self.keyed(&log.naming(&[key]))
    }

    /// What the wrapped store compares for the bytes `bytes` of the key `key` of `log`.
    fn bytes_digest(&self, log: Log<'_>, key: &[u8], bytes: &[u8]) -> Address {
        self.keyed(&log.naming(&[key, bytes]))
    }

    /// What the blob at `address`, and each grant of it, is kept under.
    pub(super) fn blob_entry(&self, address: &Address) -> Address {
        self.keyed(&encoded(address.len() + 11, |w| {
            put(write_array_head(w, 1));
            put(write_bytes(w, address));
        }))
    }

    /// What each of the blobs at `addresses` is kept under, in their order.
    pub(super) fn blob_entries(&self, addresses: &[Address]) -> Vec<Address> {
        addresses
            .iter()
            .map(|address| self.blob_entry(address))
            .collect()
    }

    /// The record of the key `key`, with the bytes given beside it, bound to `bound`.
    fn key_record(&self, bound: &[u8], key: &[u8], sealed: &[u8]) -> Result<Vec<u8>, Failure> {
        self.seal(STORE_VALUE_KEYS, bound, &key_payload(key, sealed))
    }

    /// The record of a value: its bytes, the addresses they name and the bytes given beside them,
    /// bound to `bound`.
    fn value_record(
        &self,
        bound: &[u8],
        bytes: &[u8],
        blobs: &[Address],
        sealed: &[u8],
    ) -> Result<Vec<u8>, Failure> {
        self.seal(
            STORE_VALUE_ROWS,
            bound,
            &value_payload(bytes, blobs, sealed),
        )
    }

    /// `row` of the changelog `log`, as the wrapped store is given it.
    fn seal_row(&self, log: Log<'_>, row: &Row<'_>) -> Result<KeptRow, Failure> {
        let entry = self.key_entry(log, row.key);
        let bound = log.naming(&[&entry]);
        Ok(KeptRow {
            digest: self.bytes_digest(log, row.key, row.bytes),
            blobs: self.blob_entries(row.blobs),
            key: self.key_record(&bound, row.key, row.sealed_key)?,
            value: self.value_record(&bound, row.bytes, row.blobs, row.sealed)?,
            entry,
        })
    }

    /// The key `record` holds for the row of `log` kept under `entry`, refused when it is another
    /// row's.
    fn open_value_key(
        &self,
        log: Log<'_>,
        entry: &[u8],
        record: &[u8],
    ) -> Result<OpenedKey, Failure> {
        let held = key_of(&self.open(STORE_VALUE_KEYS, &log.naming(&[entry]), record)?)?;
        if self.key_entry(log, &held.key) != entry {
            return Err(SealError::Refused.into());
        }
        Ok(held)
    }

    /// `held`, a row of `log` in the wrapped store, opened, and refused when its records are not of
    /// the key, the bytes and the blobs it is kept under.
    fn opened_value_row(&self, log: Log<'_>, held: ValueRow) -> Result<ValueRow, Failure> {
        let key = self.open_value_key(log, &held.key, &held.sealed_key)?;
        let value =
            value_of(&self.open(STORE_VALUE_ROWS, &log.naming(&[&held.key]), &held.sealed)?)?;
        let blobs = each_once(value.blobs);
        if self.bytes_digest(log, &key.key, &value.bytes) != held.bytes.as_slice()
            || each_once(self.blob_entries(&blobs)) != held.blobs
        {
            return Err(SealError::Refused.into());
        }
        Ok(ValueRow {
            key: key.key,
            version: held.version,
            bytes: value.bytes,
            blobs,
            sealed_key: key.sealed,
            sealed: value.sealed,
        })
    }

    fn opened_value_rows(
        &self,
        log: Log<'_>,
        held: Vec<ValueRow>,
    ) -> Result<Vec<ValueRow>, Failure> {
        held.into_iter()
            .map(|row| self.opened_value_row(log, row))
            .collect()
    }

    /// `held`, markers of `log` in the wrapped store, opened.
    fn opened_markers(&self, log: Log<'_>, held: Vec<Removed>) -> Result<Vec<Removed>, Failure> {
        held.into_iter()
            .map(|marker| {
                let key = self.open_value_key(log, &marker.key, &marker.sealed_key)?;
                Ok(Removed {
                    key: key.key,
                    version: marker.version,
                    sealed_key: key.sealed,
                })
            })
            .collect()
    }

    /// What the wrapped store answered as `owing` of the changelog `log` to `cursor`, opened.
    fn opened_owing(
        &self,
        log: Log<'_>,
        cursor: Cursor<'_>,
        owing: Owing,
    ) -> Result<Owing, Failure> {
        let owed = match owing.owed {
            Owed::Changes {
                generation,
                version,
                from,
                rows,
                removed,
            } => Owed::Changes {
                generation,
                version,
                from,
                rows: self.opened_value_rows(log, rows)?,
                removed: self.opened_markers(log, removed)?,
            },
            Owed::Page {
                generation,
                version,
                first,
                after,
                rows,
                last,
            } => Owed::Page {
                generation,
                version,
                first,
                // The wrapped store answers the entry it was given: the one of the cursor's key.
                after: match (after, cursor) {
                    (Some(_), Cursor::Reading { after, .. }) => Some(after.to_vec()),
                    _ => None,
                },
                rows: self.opened_value_rows(log, rows)?,
                last,
            },
        };
        let caught_up = owing
            .caught_up
            .map(|caught| {
                Ok::<_, Failure>(CaughtUp {
                    rows: self.opened_value_rows(log, caught.rows)?,
                    removed: self.opened_markers(log, caught.removed)?,
                })
            })
            .transpose()?;
        Ok(Owing { owed, caught_up })
    }
}

impl<S: SessionStore> Sealed<S> {
    /// The changelog of the session kept under `session` that the wrapped store keeps for `value`
    /// and `viewer`.
    fn log<'a>(&'a self, session: &'a str, value: &'a str, viewer: &'a str) -> Log<'a> {
        Log {
            machine: self.inner.machine(),
            session,
            value,
            viewer,
        }
    }

    /// The edits `values` of a write to the session kept under `session`, as the wrapped store is
    /// given them.
    pub(super) fn seal_values<'a>(
        &self,
        session: &str,
        values: &[ValueWrite<'a>],
    ) -> Result<Vec<SealedValues<'a>>, Failure> {
        values
            .iter()
            .map(|write| {
                let viewer = self.viewer_entry(write.of.viewer);
                let log = self.log(session, write.of.value, &viewer);
                let sealed = |rows: &[Row<'_>]| -> Result<Vec<KeptRow>, Failure> {
                    rows.iter().map(|row| self.seal_row(log, row)).collect()
                };
                let edit = match write.edit {
                    Edit::Start { generation, rows } => KeptEdit::Start {
                        generation,
                        rows: sealed(rows)?,
                    },
                    Edit::Change {
                        rows,
                        removed,
                        markers,
                    } => KeptEdit::Change {
                        rows: sealed(rows)?,
                        removed: removed.iter().map(|key| self.key_entry(log, key)).collect(),
                        markers,
                    },
                    Edit::Drop => KeptEdit::Drop,
                };
                Ok(SealedValues {
                    value: write.of.value,
                    viewer,
                    edit,
                })
            })
            .collect()
    }
}

/// A row or a marker as a re-seal pass reads it: what its records hold, no value for a marker.
struct OpenedRecords {
    key: OpenedKey,
    value: Option<OpenedValue>,
}

impl<S: ValueStore> Sealed<S> {
    /// What the records `held` at `place` of the wrapped store hold.
    fn open_records(&self, place: &RowPlace, held: &SealedRow) -> Result<OpenedRecords, Failure> {
        let log = self.log(&place.session, &place.value, &place.viewer);
        let value = if held.value.is_empty() {
            None
        } else {
            Some(value_of(&self.open(
                STORE_VALUE_ROWS,
                &log.naming(&[&place.key]),
                &held.value,
            )?)?)
        };
        Ok(OpenedRecords {
            key: self.open_value_key(log, &place.key, &held.key)?,
            value,
        })
    }

    /// Write the records of every row and marker of every changelog of the wrapped handle's machine
    /// sealed under a key other than the active one again under the active one, each by the wrapped
    /// store's replacement from the records the pass read: one another process changed or removed in
    /// between is left for a later pass. One that does not open is counted and left. A row keeps its
    /// version and its digest, so no subscriber is owed it.
    pub fn reseal_changelogs(&self) -> Result<Resealed, Failure> {
        let mut resealed = Resealed::default();
        let mut after: Option<RowPlace> = None;
        loop {
            let page = self.inner.value_rows_after(after.as_ref(), PAGE)?;
            let Some(last) = page.last().cloned() else {
                break;
            };
            for place in &page {
                let Some(held) = self.inner.sealed_value_row(place)? else {
                    continue;
                };
                let log = self.log(&place.session, &place.value, &place.viewer);
                let bound = log.naming(&[&place.key]);
                let key = self.reseal_record(STORE_VALUE_KEYS, &bound, &held.key)?;
                let value = if held.value.is_empty() {
                    Reseal::Current
                } else {
                    self.reseal_record(STORE_VALUE_ROWS, &bound, &held.value)?
                };
                let sealed = match (key, value) {
                    (Reseal::Refused, _) | (_, Reseal::Refused) => {
                        resealed.refused += 1;
                        continue;
                    }
                    (Reseal::Current, Reseal::Current) => continue,
                    (Reseal::Record(key), Reseal::Current) => SealedRow {
                        key,
                        value: held.value.clone(),
                    },
                    (Reseal::Current, Reseal::Record(value)) => SealedRow {
                        key: held.key.clone(),
                        value,
                    },
                    (Reseal::Record(key), Reseal::Record(value)) => SealedRow { key, value },
                };
                resealed.count(self.inner.reseal_value_row(place, &held, &sealed)?);
            }
            after = Some(last);
        }
        Ok(resealed)
    }
}

impl<S: ValueStore> ValueStore for Sealed<S> {
    fn changelog(&self, key: &str, of: Published<'_>) -> Result<Option<Changelog>, Failure> {
        self.inner.changelog(
            &self.digest_of(key),
            Published {
                value: of.value,
                viewer: &self.viewer_entry(of.viewer),
            },
        )
    }

    /// Each cursor that continues a reset, by the entry of the key it ended at; the answers opened.
    fn owed_together(
        &self,
        key: &str,
        asked: &[(Published<'_>, Cursor<'_>)],
        limit: usize,
    ) -> Result<Vec<Option<Owing>>, Failure> {
        let session = self.digest_of(key);
        let named: Vec<(String, Address)> = asked
            .iter()
            .map(|(of, cursor)| {
                let viewer = self.viewer_entry(of.viewer);
                let after = match cursor {
                    Cursor::Reading { after, .. } => {
                        self.key_entry(self.log(&session, of.value, &viewer), after)
                    }
                    Cursor::Nothing | Cursor::Whole { .. } => Address::default(),
                };
                (viewer, after)
            })
            .collect();
        let given: Vec<(Published<'_>, Cursor<'_>)> = asked
            .iter()
            .zip(&named)
            .map(|((of, cursor), (viewer, after))| {
                (
                    Published {
                        value: of.value,
                        viewer,
                    },
                    match *cursor {
                        Cursor::Reading {
                            generation, first, ..
                        } => Cursor::Reading {
                            generation,
                            first,
                            after,
                        },
                        Cursor::Nothing | Cursor::Whole { .. } => *cursor,
                    },
                )
            })
            .collect();
        self.inner
            .owed_together(&session, &given, limit)?
            .into_iter()
            .zip(asked.iter().zip(&named))
            .map(|(owing, ((of, cursor), (viewer, _)))| {
                let log = self.log(&session, of.value, viewer);
                owing
                    .map(|owing| self.opened_owing(log, *cursor, owing))
                    .transpose()
            })
            .collect()
    }

    /// The rows by the names the wrapped store keeps them under, their entries.
    fn value_rows_after(
        &self,
        after: Option<&RowPlace>,
        limit: usize,
    ) -> Result<Vec<RowPlace>, Failure> {
        self.inner.value_rows_after(after, limit)
    }

    /// What the row was given beside its key and its value, which its records hold.
    fn sealed_value_row(&self, place: &RowPlace) -> Result<Option<SealedRow>, Failure> {
        let Some(held) = self.inner.sealed_value_row(place)? else {
            return Ok(None);
        };
        let opened = self.open_records(place, &held)?;
        Ok(Some(SealedRow {
            key: opened.key.sealed,
            value: opened.value.map(|value| value.sealed).unwrap_or_default(),
        }))
    }

    /// The row at `place`, opened and held to `held`, sealed again with `sealed`.
    fn reseal_value_row(
        &self,
        place: &RowPlace,
        held: &SealedRow,
        sealed: &SealedRow,
    ) -> Result<bool, Failure> {
        let Some(kept) = self.inner.sealed_value_row(place)? else {
            return Ok(false);
        };
        let opened = self.open_records(place, &kept)?;
        let beside: &[u8] = opened
            .value
            .as_ref()
            .map_or(&[], |value| value.sealed.as_slice());
        if opened.key.sealed != held.key || beside != held.value {
            return Ok(false);
        }
        let bound = self
            .log(&place.session, &place.value, &place.viewer)
            .naming(&[&place.key]);
        let records = SealedRow {
            key: self.key_record(&bound, &opened.key.key, &sealed.key)?,
            value: match &opened.value {
                Some(value) => {
                    self.value_record(&bound, &value.bytes, &value.blobs, &sealed.value)?
                }
                None => Vec::new(),
            },
        };
        self.inner.reseal_value_row(place, &kept, &records)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: Log<'static> = Log {
        machine: "rooms",
        session: "s",
        value: "board",
        viewer: "",
    };

    /// Red if a name runs into the one after it, or a row's names into its bytes'.
    #[test]
    fn no_two_rows_are_named_alike() {
        let named = |log: Log<'_>, rest: &[&[u8]]| log.naming(rest).to_vec();
        let first = named(LOG, &[b"ab", b"c"]);
        assert_ne!(first, named(LOG, &[b"a", b"bc"]));
        assert_ne!(first, named(LOG, &[b"abc"]));
        assert_ne!(
            named(
                Log {
                    value: "boards",
                    ..LOG
                },
                &[b"k"]
            ),
            named(
                Log {
                    session: "sb",
                    value: "oard",
                    ..LOG
                },
                &[b"k"]
            )
        );
        assert_ne!(
            named(Log { viewer: "a", ..LOG }, &[b"k"]),
            named(LOG, &[b"k"])
        );
        assert!(
            std::str::from_utf8(&first).is_err(),
            "the names of a row are the bytes of no text, whose digest is a key's entry"
        );
    }

    #[test]
    fn a_payload_is_read_back_as_it_was_written() {
        let key = key_of(&key_payload(b"k", b"beside")).expect("a payload");
        assert_eq!((key.key, key.sealed), (b"k".to_vec(), b"beside".to_vec()));
        let blobs = [[1; 32], [2; 32]];
        let value = value_of(&value_payload(b"v", &blobs, b"")).expect("a payload");
        assert_eq!(
            (value.bytes, value.blobs, value.sealed),
            (b"v".to_vec(), blobs.to_vec(), Vec::new())
        );
        assert!(key_of(b"").is_err(), "an empty payload");
        assert!(value_of(b"").is_err(), "an empty payload");
    }
}
