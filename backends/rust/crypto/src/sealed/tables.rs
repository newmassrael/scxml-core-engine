// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a session kept by their rows, sealed, and bound to the session they are of (ADR
//! 0249, D7).
//!
//! - A row is kept under its **entry**: the keyed digest, under the store's index key, of what the
//!   session's record is bound to, the table's name and the row's key, each after its length
//!   ([`Sealed::row_entry`]). Its value is the record of the payload `[key, value]`, a CBOR array of
//!   two byte strings, sealed for the store [`STORE_SESSION_ROWS`] and that entry, so a row moved to
//!   another key, another table or another session is not one of it. Its place is the wrapped
//!   store's, in the clear, and so is the table's name, which the deployment's document gives.
//! - A record says which row it is and not when that was true, so the session's own record holds a
//!   **digest** of each table ([`Digests`]): how many rows it has, and the sum modulo 2^256 of their
//!   **items**, each the HMAC-SHA-256 of a row's entry, its place and its record under a key the
//!   medium does not hold (the additive multiset hash of Clarke et al., 2003). A write moves it by
//!   the rows it moves: it takes away the item of each record it replaces or removes, which it reads,
//!   and adds the item of each it puts. A load adds up the rows it read and refuses the session where
//!   the sum is not the one its record holds, before any row of it is answered.
//!
//! Three rules make a sum that is right mean rows that are the session's:
//!
//! 1. An item is of the sealed record and not of the value in it. Every record is sealed under a
//!    nonce of its own, so what is added is added once and never again, a value that comes back
//!    included.
//! 2. The digests are read from the medium once, with the state they are sealed with, by the load
//!    that restores the session. From then on its process holds them ([`Written::bound`],
//!    [`Loaded::bound`]).
//! 3. The machine counts. The digest counts the rows the medium showed at each write; the count a
//!    write carries ([`TableWrite::rows`]) is the machine's, and a write whose two counts differ is
//!    refused.
//!
//! A row counts under the digest key of the sealing key its record names, so a table has one digest
//! for each sealing key that has rows of it. A re-seal pass moves them from the one to the other a
//! page at a time ([`Sealed::reseal_rows`]).
//!
//! A table staged in pieces (D10) is digested as its pieces are sealed, and the digest is what the
//! caller holds between them ([`Sealed::stage_rows`]). Its rows are in no digest of a session yet, so
//! a pass that looks for the rows of a key to be destroyed does not find them. The write that names
//! them therefore takes none that is under another key than the active one, which is what holds of
//! the rows a write seals itself.
//!
//! What is left open: every row and the record of one earlier version, put back together, open. They
//! were once the session.
//!
//! [`Loaded::bound`]: sce_rust_session_store::Loaded::bound
//! [`Written::bound`]: sce_rust_session_store::Written::bound

use std::collections::BTreeMap;

use sce_forge_runtime::cbor::{
    read_array_len, read_bytes, read_bytes_exact, read_text, read_uint, write_array_head,
    write_bytes, write_text, write_uint,
};
use sce_forge_runtime::codec::{CodecError, SceCursor, VecSink};
use sce_rust_session_store::tables;
use sce_rust_session_store::{
    Change, Failure, SessionStore, Stage, Staged, TableChange, TableRow, TableRows, TableWrite,
    TablesRefused, Write, WriteError,
};
use zeroize::Zeroizing;

use super::{decoded, encoded, expect_items, record_key_id, SealError, Sealed, DIGEST_BYTES};
use crate::cose::put;
use crate::mac::hmac_sha256;

/// The name the rows of a session's tables are sealed for.
pub const STORE_SESSION_ROWS: &str = "session_rows";

/// A number modulo 2^256, as its bytes, the most significant first: an item of a row, or the sum of
/// some.
type Sum = [u8; DIGEST_BYTES];

/// `sum` and `item` added, modulo 2^256.
fn added(sum: &Sum, item: &Sum) -> Sum {
    let mut answer = [0; DIGEST_BYTES];
    let mut carry = 0_u16;
    for at in (0..DIGEST_BYTES).rev() {
        let total = u16::from(sum[at]) + u16::from(item[at]) + carry;
        answer[at] = total.to_be_bytes()[1];
        carry = total >> 8;
    }
    answer
}

/// `item` taken away from `sum`, modulo 2^256: what adds up with it to `sum`.
fn taken(sum: &Sum, item: &Sum) -> Sum {
    let mut answer = [0; DIGEST_BYTES];
    let mut borrow = 0_u16;
    for at in (0..DIGEST_BYTES).rev() {
        let total = 0x100 + u16::from(sum[at]) - u16::from(item[at]) - borrow;
        answer[at] = total.to_be_bytes()[1];
        borrow = 1 - (total >> 8);
    }
    answer
}

/// The digest of the rows of one table that are sealed under one key: how many there are, and the
/// sum of their items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Digest {
    count: u64,
    sum: Sum,
}

/// The digests of one table, by the id of the sealing key whose rows each counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct TableDigest(BTreeMap<String, Digest>);

impl TableDigest {
    /// How many rows the table has.
    fn count(&self) -> u64 {
        self.0.values().map(|digest| digest.count).sum()
    }

    /// Count the row of `item`, sealed under the key `id`.
    fn add(&mut self, id: &str, item: &Sum) {
        let digest = self.0.entry(id.to_string()).or_insert(Digest {
            count: 0,
            sum: [0; DIGEST_BYTES],
        });
        digest.count += 1;
        digest.sum = added(&digest.sum, item);
    }

    /// Count the row of `item`, sealed under the key `id`, no more: whether the digest can have
    /// counted it. A digest that counts no row has no sum left, or a row it counted was never the one
    /// taken away; it is left out.
    fn take(&mut self, id: &str, item: &Sum) -> bool {
        let Some(digest) = self.0.get_mut(id) else {
            return false;
        };
        digest.count -= 1;
        digest.sum = taken(&digest.sum, item);
        if digest.count > 0 {
            return true;
        }
        let nothing = digest.sum == [0; DIGEST_BYTES];
        self.0.remove(id);
        nothing
    }
}

/// The digests of the tables of a session, by the tables' names: those of a table that has a row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Digests(BTreeMap<String, TableDigest>);

impl Digests {
    /// Whether no table has a row: what the record of a session kept whole says by holding none.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a row is sealed under a key other than `active`.
    pub(super) fn count_under_another(&self, active: &str) -> bool {
        self.0
            .values()
            .any(|table| table.0.keys().any(|id| id != active))
    }

    /// The digests `bound` holds, as [`Self::bytes`] wrote them; none of none.
    pub(super) fn of_bytes(bound: &[u8]) -> Result<Self, SealError> {
        if bound.is_empty() {
            return Ok(Self::default());
        }
        decoded(bound, Self::read)
    }

    /// The digests as the host that holds the session's rows keeps them, for its next write; empty
    /// for none.
    pub(super) fn bytes(&self) -> Vec<u8> {
        if self.is_empty() {
            return Vec::new();
        }
        encoded(0, |w| self.write(w)).to_vec()
    }

    /// Write them as the item of a session's payload: `[[table, [[key id, count, sum], ...]], ...]`,
    /// the tables in the order of their names' bytes, and the ids in that of theirs.
    pub(super) fn write(&self, w: &mut VecSink<'_>) {
        put(write_array_head(w, self.0.len() as u64));
        for (table, digests) in &self.0 {
            put(write_array_head(w, 2));
            put(write_text(w, table));
            put(write_array_head(w, digests.0.len() as u64));
            for (id, digest) in &digests.0 {
                put(write_array_head(w, 3));
                put(write_text(w, id));
                put(write_uint(w, digest.count));
                put(write_bytes(w, &digest.sum));
            }
        }
    }

    /// Read them, as [`Self::write`] writes them and in no other form: a table or a key that is out
    /// of its order or given twice, and one that counts nothing, are no digests of a session.
    pub(super) fn read(c: &mut SceCursor<'_>) -> Result<Self, CodecError> {
        let mut tables: BTreeMap<String, TableDigest> = BTreeMap::new();
        for _ in 0..read_array_len(c)? {
            expect_items(c, 2)?;
            let table = read_text(c, None)?.to_string();
            let mut digests: BTreeMap<String, Digest> = BTreeMap::new();
            for _ in 0..read_array_len(c)? {
                expect_items(c, 3)?;
                let id = read_text(c, None)?.to_string();
                let count = read_uint(c)?;
                let mut sum = [0; DIGEST_BYTES];
                sum.copy_from_slice(read_bytes_exact(c, DIGEST_BYTES)?);
                follows(&digests, &id, count > 0)?;
                digests.insert(id, Digest { count, sum });
            }
            follows(&tables, &table, !digests.is_empty())?;
            tables.insert(table, TableDigest(digests));
        }
        Ok(Self(tables))
    }
}

/// Refuse `next` unless it comes after every key `held` holds and `counts` something.
fn follows<T>(held: &BTreeMap<String, T>, next: &str, counts: bool) -> Result<(), CodecError> {
    let after = held
        .last_key_value()
        .is_none_or(|(last, _)| last.as_str() < next);
    if after && counts {
        Ok(())
    } else {
        Err(CodecError::CborWrongLength)
    }
}

/// The payload of the row of `key` that holds `value`.
fn row_payload(key: &[u8], value: &[u8]) -> Zeroizing<Vec<u8>> {
    encoded(key.len() + value.len() + 19, |w| {
        put(write_array_head(w, 2));
        put(write_bytes(w, key));
        put(write_bytes(w, value));
    })
}

/// The key and the value a row's payload holds.
fn row_of(plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>), SealError> {
    decoded(plaintext, |c| {
        expect_items(c, 2)?;
        let key = read_bytes(c, None)?.to_vec();
        let value = read_bytes(c, None)?.to_vec();
        Ok((key, value))
    })
}

/// What a write does to one table, as the wrapped store keeps it: each key an entry and each value
/// a record.
pub(super) struct SealedTable<'a> {
    table: &'a str,
    rows: u64,
    change: SealedChange,
}

/// [`TableChange`] of entries and records.
enum SealedChange {
    Moved {
        removed: Vec<Vec<u8>>,
        put: Vec<TableRow>,
    },
    Whole {
        rows: Vec<TableRow>,
    },
    Staged {
        number: u64,
    },
    Dropped,
}

impl SealedTable<'_> {
    /// The write the wrapped store is given for the table.
    pub(super) fn given(&self) -> TableWrite<'_> {
        TableWrite {
            table: self.table,
            rows: self.rows,
            change: match &self.change {
                SealedChange::Moved { removed, put } => TableChange::Moved { removed, put },
                SealedChange::Whole { rows } => TableChange::Whole { rows },
                SealedChange::Staged { number } => TableChange::Staged {
                    number: *number,
                    bound: &[],
                },
                SealedChange::Dropped => TableChange::Dropped,
            },
        }
    }
}

/// The session a row is of, as the wrapped store and its records name it.
pub(super) struct OfSession<'a> {
    /// The entry of the session's key.
    pub(super) entry: &'a str,
    /// What the session's record is bound to.
    pub(super) binding: &'a [u8],
}

impl<S> Sealed<S> {
    /// The entry the row of `key` in the table `table` of the session `session` is kept under: the
    /// keyed digest of what the session's record is bound to, the table's name and the key, each
    /// after its length, so no two rows are entered alike.
    fn row_entry(&self, session: &OfSession<'_>, table: &str, key: &[u8]) -> Vec<u8> {
        let parts = [session.binding, table.as_bytes(), key];
        let mut named = Vec::with_capacity(parts.iter().map(|part| 8 + part.len()).sum());
        for part in parts {
            named.extend_from_slice(&(part.len() as u64).to_be_bytes());
            named.extend_from_slice(part);
        }
        self.keyed(&named).to_vec()
    }

    /// The item of the row the wrapped store holds as `row`, and the id of the sealing key whose
    /// digest counts it.
    fn item_of(&self, row: &TableRow) -> Result<(String, Sum), SealError> {
        let id = record_key_id(&row.value)?.to_string();
        let mut named = Vec::with_capacity(row.key.len() + 8 + row.value.len());
        named.extend_from_slice(&row.key);
        named.extend_from_slice(&row.place.to_be_bytes());
        named.extend_from_slice(&row.value);
        let keys = self.keys();
        let Some(key) = keys.digest_key(&id) else {
            return Err(SealError::UnknownKey(id));
        };
        let item = hmac_sha256(&key[..], &named);
        Ok((id, item))
    }

    /// `rows` of the table `table` of the session `session`, as the wrapped store keeps them.
    fn seal_rows(
        &self,
        session: &OfSession<'_>,
        table: &str,
        rows: &[TableRow],
    ) -> Result<Vec<TableRow>, Failure> {
        rows.iter()
            .map(|row| {
                let entry = self.row_entry(session, table, &row.key);
                let value = self.seal(
                    STORE_SESSION_ROWS,
                    &entry,
                    &row_payload(&row.key, &row.value),
                )?;
                Ok(TableRow {
                    key: entry,
                    place: row.place,
                    value,
                })
            })
            .collect()
    }

    /// The row the wrapped store holds as `row` in the table `table` of the session `session`,
    /// opened: refused when it is the row of another key, table or session.
    fn open_row(
        &self,
        session: &OfSession<'_>,
        table: &str,
        row: &TableRow,
    ) -> Result<TableRow, Failure> {
        let plaintext = self.open(STORE_SESSION_ROWS, &row.key, &row.value)?;
        let (key, value) = row_of(&plaintext)?;
        if self.row_entry(session, table, &key) != row.key {
            return Err(SealError::Refused.into());
        }
        Ok(TableRow {
            key,
            place: row.place,
            value,
        })
    }

    /// The tables `held` of the session `session`, opened, whose record holds `digests`: refused
    /// before a row is opened when they are not the rows the digests were made of.
    pub(super) fn open_tables(
        &self,
        session: &OfSession<'_>,
        held: &[TableRows],
        digests: &Digests,
    ) -> Result<Vec<TableRows>, Failure> {
        let mut counted = Digests::default();
        for table in held {
            let mut digest = TableDigest::default();
            for row in &table.rows {
                let (id, item) = self.item_of(row)?;
                digest.add(&id, &item);
            }
            if digest.count() > 0 {
                counted.0.insert(table.table.clone(), digest);
            }
        }
        let mut names = digests.0.keys().chain(counted.0.keys());
        if let Some(table) = names.find(|&table| digests.0.get(table) != counted.0.get(table)) {
            return Err(SealError::Unbound {
                table: table.clone(),
            }
            .into());
        }
        held.iter()
            .map(|table| self.open_page(session, table))
            .collect()
    }

    /// The rows `held` of one table of the session `session`, opened.
    fn open_page(&self, session: &OfSession<'_>, held: &TableRows) -> Result<TableRows, Failure> {
        Ok(TableRows {
            table: held.table.clone(),
            rows: held
                .rows
                .iter()
                .map(|row| self.open_row(session, &held.table, row))
                .collect::<Result<Vec<TableRow>, Failure>>()?,
        })
    }
}

impl<S: SessionStore> Sealed<S> {
    /// The tables `write` gives the session `session`, as the wrapped store keeps them, and the
    /// digests of the session's tables once it is kept.
    ///
    /// The rows it replaces or removes are read here, before the wrapped store's transaction, and may
    /// be: any write of the session gives it another version, so the wrapped store refuses this one
    /// for its version if a row moved since.
    pub(super) fn seal_tables<'a>(
        &self,
        session: &OfSession<'_>,
        write: &Write<'a>,
    ) -> Result<(Vec<SealedTable<'a>>, Digests), Failure> {
        tables::admit(write).map_err(Failure::refused)?;
        if matches!(write.change, Change::Remove) {
            return Ok((Vec::new(), Digests::default()));
        }
        let mut digests = Digests::of_bytes(write.bound)?;
        let mut sealed = Vec::with_capacity(write.tables.len());
        for each in write.tables {
            let table = each.table;
            let mut digest = digests.0.remove(table).unwrap_or_default();
            let change = match each.change {
                TableChange::Moved { removed, put } => {
                    let put = self.seal_rows(session, table, put)?;
                    let removed: Vec<Vec<u8>> = removed
                        .iter()
                        .map(|key| self.row_entry(session, table, key))
                        .collect();
                    let ended: Vec<Vec<u8>> = removed
                        .iter()
                        .chain(put.iter().map(|row| &row.key))
                        .cloned()
                        .collect();
                    for held in self
                        .inner
                        .rows_of(session.entry, table, &ended)?
                        .iter()
                        .flatten()
                    {
                        self.count_no_more(&mut digest, table, held)?;
                    }
                    SealedChange::Moved { removed, put }
                }
                TableChange::Whole { rows } => {
                    digest = TableDigest::default();
                    SealedChange::Whole {
                        rows: self.seal_rows(session, table, rows)?,
                    }
                }
                TableChange::Staged { number, bound } => {
                    digest = self.staged_digest(table, bound)?;
                    SealedChange::Staged { number }
                }
                TableChange::Dropped => {
                    digest = TableDigest::default();
                    SealedChange::Dropped
                }
            };
            let put = match &change {
                SealedChange::Moved { put, .. } => put.as_slice(),
                SealedChange::Whole { rows } => rows.as_slice(),
                // Digested as they were staged.
                SealedChange::Staged { .. } | SealedChange::Dropped => &[],
            };
            for row in put {
                let (id, item) = self.item_of(row)?;
                digest.add(&id, &item);
            }
            let held = digest.count();
            if held != each.rows {
                return Err(Failure::refused(TablesRefused::Miscounted {
                    table: table.to_string(),
                    said: each.rows,
                    held,
                }));
            }
            if held > 0 {
                digests.0.insert(table.to_string(), digest);
            }
            sealed.push(SealedTable {
                table,
                rows: each.rows,
                change,
            });
        }
        Ok((sealed, digests))
    }

    /// The digest of the rows of `table` staged so far, which `bound` holds as [`Self::stage_rows`]
    /// answered it: refused when one is sealed under a key that is the active one no more.
    fn staged_digest(&self, table: &str, bound: &[u8]) -> Result<TableDigest, Failure> {
        let digests = Digests::of_bytes(bound)?;
        if digests.count_under_another(self.keys().active()) {
            return Err(Failure::refused(TablesRefused::Unstaged {
                table: table.to_string(),
            }));
        }
        Ok(digests.0.into_values().next().unwrap_or_default())
    }

    /// Put `rows` of the table `table` of the session `session` in the order of the entries the
    /// wrapped store finds them by, which says nothing of that of their keys.
    pub(super) fn arrange_rows(&self, session: &OfSession<'_>, table: &str, rows: &mut [TableRow]) {
        rows.sort_by_cached_key(|row| self.row_entry(session, table, &row.key));
    }

    /// Stage the piece `stage` of a table of the session `session`, sealed: the wrapped store's
    /// number, and the digest of the rows staged so far.
    pub(super) fn stage_rows(
        &self,
        session: &OfSession<'_>,
        stage: &Stage<'_>,
    ) -> Result<Staged, WriteError> {
        let mut digest = self.staged_digest(stage.table, stage.bound)?;
        let rows = self.seal_rows(session, stage.table, stage.rows)?;
        for row in &rows {
            let (id, item) = self.item_of(row).map_err(Failure::from)?;
            digest.add(&id, &item);
        }
        let staged = self.inner.stage(
            session.entry,
            &Stage {
                rows: &rows,
                bound: &[],
                ..*stage
            },
        )?;
        let mut digests = Digests::default();
        if digest.count() > 0 {
            digests.0.insert(stage.table.to_string(), digest);
        }
        Ok(Staged {
            number: staged.number,
            bound: digests.bytes(),
        })
    }

    /// Count `held`, a row of `table` the wrapped store holds, in `digest` no more.
    fn count_no_more(
        &self,
        digest: &mut TableDigest,
        table: &str,
        held: &TableRow,
    ) -> Result<(), Failure> {
        let (id, item) = self.item_of(held)?;
        if digest.take(&id, &item) {
            Ok(())
        } else {
            Err(SealError::Unbound {
                table: table.to_string(),
            }
            .into())
        }
    }

    /// The rows of `page`, a page of the rows of a session whose digests are `digests`, that are
    /// sealed under another key than the active one, each sealed again under it, at its place, and
    /// counted by the digest of its key in place of the other's.
    pub(super) fn reseal_rows<'a>(
        &self,
        digests: &mut Digests,
        page: &'a [TableRows],
    ) -> Result<Vec<SealedTable<'a>>, Failure> {
        let mut sealed = Vec::new();
        for TableRows { table, rows } in page {
            let mut digest = digests.0.remove(table).unwrap_or_default();
            let mut put = Vec::new();
            for held in rows {
                if self.is_current(&held.value) {
                    continue;
                }
                let plaintext = self.open(STORE_SESSION_ROWS, &held.key, &held.value)?;
                let row = TableRow {
                    key: held.key.clone(),
                    place: held.place,
                    value: self.seal(STORE_SESSION_ROWS, &held.key, &plaintext)?,
                };
                self.count_no_more(&mut digest, table, held)?;
                let (id, item) = self.item_of(&row)?;
                digest.add(&id, &item);
                put.push(row);
            }
            let rows = digest.count();
            if rows > 0 {
                digests.0.insert(table.clone(), digest);
            }
            if !put.is_empty() {
                sealed.push(SealedTable {
                    table,
                    rows,
                    change: SealedChange::Moved {
                        removed: Vec::new(),
                        put,
                    },
                });
            }
        }
        Ok(sealed)
    }

    /// The rows the wrapped store holds of `keys`, opened: each as the row its entry names, and not
    /// judged by the digest, which is of every row of the table ([`SessionStore::load`]).
    pub(super) fn sealed_rows_of(
        &self,
        session: &OfSession<'_>,
        table: &str,
        keys: &[Vec<u8>],
    ) -> Result<Vec<Option<TableRow>>, Failure> {
        let entries: Vec<Vec<u8>> = keys
            .iter()
            .map(|key| self.row_entry(session, table, key))
            .collect();
        self.inner
            .rows_of(session.entry, table, &entries)?
            .iter()
            .map(|held| {
                held.as_ref()
                    .map(|row| self.open_row(session, table, row))
                    .transpose()
            })
            .collect()
    }

    /// A page of the rows of `session`, opened, in the order the wrapped store keeps their entries
    /// in.
    pub(super) fn sealed_rows_after(
        &self,
        session: &OfSession<'_>,
        after: Option<(&str, &[u8])>,
        limit: usize,
    ) -> Result<Vec<TableRows>, Failure> {
        let entry = after.map(|(table, key)| (table, self.row_entry(session, table, key)));
        let from = entry
            .as_ref()
            .map(|(table, entry)| (*table, entry.as_slice()));
        self.inner
            .rows_after(session.entry, from, limit)?
            .iter()
            .map(|page| self.open_page(session, page))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number `low`, whose other bytes are `high`.
    fn number(high: u8, low: u8) -> Sum {
        let mut sum = [high; DIGEST_BYTES];
        sum[DIGEST_BYTES - 1] = low;
        sum
    }

    /// A sum is modulo 2^256, whatever carries: what is added and taken away again leaves what there
    /// was, past the largest number too, and in any order.
    #[test]
    fn a_sum_is_of_numbers_modulo_two_to_the_256() {
        let largest = number(0xff, 0xff);
        let one = number(0, 1);
        let zero = number(0, 0);
        assert_eq!(added(&largest, &one), zero);
        assert_eq!(taken(&zero, &one), largest);
        assert_eq!(added(&number(0, 0xff), &one)[DIGEST_BYTES - 2..], [1, 0]);
        let numbers = [largest, one, number(0x80, 0x7f), number(0x7f, 0x80), zero];
        for a in &numbers {
            for b in &numbers {
                assert_eq!(added(a, b), added(b, a));
                assert_eq!(taken(&added(a, b), b), *a);
                assert_eq!(added(&taken(a, b), b), *a);
            }
        }
    }

    /// The digests of `tables`, each a name and what it counts under some keys.
    fn digests(tables: &[(&str, &[(&str, u64)])]) -> Digests {
        Digests(
            tables
                .iter()
                .map(|(table, held)| {
                    let digest = held
                        .iter()
                        .map(|&(id, count)| {
                            let sum = number(0x11, 0x22);
                            (id.to_string(), Digest { count, sum })
                        })
                        .collect();
                    (table.to_string(), TableDigest(digest))
                })
                .collect(),
        )
    }

    /// What a host holds of a session's digests is read back as they are, and what is not written as
    /// they are is refused: digests in two forms would be two records for one session.
    #[test]
    fn digests_are_read_in_the_one_form_they_are_written_in() {
        let none = Digests::default();
        assert_eq!(none.bytes(), b"");
        assert_eq!(Digests::of_bytes(b""), Ok(none));
        let held = digests(&[
            ("accounts", &[("sealing:1", 3), ("sealing:2", 1)]),
            ("names", &[("sealing:1", 4)]),
        ]);
        let bytes = held.bytes();
        assert_eq!(Digests::of_bytes(&bytes), Ok(held.clone()));
        assert!(held.count_under_another("sealing:1"));
        assert!(!digests(&[("names", &[("sealing:1", 4)])]).count_under_another("sealing:1"));

        let refused = |write: &dyn Fn(&mut VecSink<'_>), said: &str| {
            let bytes = encoded(0, write);
            assert_eq!(Digests::of_bytes(&bytes), Err(SealError::Payload), "{said}");
        };
        let table = |w: &mut VecSink<'_>, name: &str, held: &[(&str, u64)]| {
            put(write_array_head(w, 2));
            put(write_text(w, name));
            put(write_array_head(w, held.len() as u64));
            for (id, count) in held {
                put(write_array_head(w, 3));
                put(write_text(w, id));
                put(write_uint(w, *count));
                put(write_bytes(w, &[0; DIGEST_BYTES]));
            }
        };
        refused(
            &|w| {
                put(write_array_head(w, 2));
                table(w, "names", &[("k", 1)]);
                table(w, "accounts", &[("k", 1)]);
            },
            "tables out of their order",
        );
        refused(
            &|w| {
                put(write_array_head(w, 1));
                table(w, "names", &[("k", 1), ("k", 1)]);
            },
            "a key twice",
        );
        refused(
            &|w| {
                put(write_array_head(w, 1));
                table(w, "names", &[("k", 0)]);
            },
            "a digest that counts nothing",
        );
        refused(
            &|w| {
                put(write_array_head(w, 1));
                table(w, "names", &[]);
            },
            "a table with no digest",
        );
        let mut longer = bytes;
        longer.push(0);
        assert_eq!(Digests::of_bytes(&longer), Err(SealError::Payload));
    }
}
