// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blobs of the reference store (module [`crate::blob`]), in the file of the sessions, so that a
//! chunk, the row that names it and the grants that keep it are of one medium and one backup.
//!
//! A chunk is a row and a transaction of its own, whose commit does not sync the log: the finish's
//! does, and with it every chunk before it, since the log is one file ([`super::processes`]). A
//! stop of the machine before that takes the chunks, the last first, and never a chunk from under a
//! blob.

use rusqlite::{Connection, OptionalExtension};

use super::{address_of, begin, next_number, SqliteStore};
use crate::blob::{
    named_by, rules, BlobForm, BlobRow, BlobStore, BlobUsage, Chunk, ChunkDigest, ChunkPlace,
    CollectedBlob, Finishing, Grant, GrantChange, GrantPlace, GrantRow, HeldBlob, Holder,
    HolderKind,
};
use crate::journal::ActorName;
use crate::membership::Person;
use crate::values::Address;
use crate::{moment, Failure};

/// What layout 30 adds to layout 29: blobs (ADR 0153, D2 to D4). A blob is found by its address
/// while it is kept, and by its number once it is collected (`collecting`), of which there may be
/// any number of one address; `chunks` is the number of the upload its chunks are of, `grants` how
/// many grants name it, and `chunk_bytes` with `root`, or `sealed` in their place, what its chunks
/// are checked by. An upload (`blob_uploads`) is a row until it is a blob, and after a finish over
/// another blob until the sweep has its chunks. A grant is found by who holds it and its handle.
/// None of them is in a file of an earlier layout. The rows of `value_blobs`, which layout 15 kept the
/// blobs of a changelog's rows in, are grants like any other now, and the table ends: no file of an
/// earlier layout has a row in it, since none kept a blob.
pub(super) const LAYOUT_30: &str = "
    DROP TABLE value_blobs;
    CREATE TABLE blobs (
        blob INTEGER PRIMARY KEY NOT NULL,
        address BLOB NOT NULL,
        size INTEGER NOT NULL,
        chunks INTEGER NOT NULL,
        grants INTEGER NOT NULL,
        collecting INTEGER NOT NULL,
        corrupt INTEGER NOT NULL,
        chunk_bytes INTEGER,
        root BLOB,
        sealed BLOB
    );
    CREATE UNIQUE INDEX blobs_kept ON blobs (address) WHERE collecting = 0;
    CREATE INDEX blobs_collecting ON blobs (blob) WHERE collecting = 1;
    CREATE INDEX blobs_unheld ON blobs (blob) WHERE grants = 0 AND collecting = 0;
    CREATE UNIQUE INDEX blobs_by_chunks ON blobs (chunks);
    CREATE TABLE blob_uploads (
        upload INTEGER PRIMARY KEY NOT NULL,
        kind INTEGER NOT NULL,
        holder TEXT NOT NULL,
        bound INTEGER NOT NULL,
        until_ms INTEGER NOT NULL,
        chunks INTEGER NOT NULL
    );
    CREATE INDEX blob_uploads_by_end ON blob_uploads (until_ms);
    CREATE INDEX blob_uploads_by_holder ON blob_uploads (kind, holder);
    CREATE TABLE blob_chunks (
        chunks INTEGER NOT NULL,
        n INTEGER NOT NULL,
        last INTEGER NOT NULL,
        digest BLOB NOT NULL,
        bytes BLOB NOT NULL,
        PRIMARY KEY (chunks, n)
    );
    CREATE TABLE blob_grants (
        kind INTEGER NOT NULL,
        holder TEXT NOT NULL,
        handle TEXT NOT NULL,
        blob INTEGER NOT NULL,
        until_ms INTEGER,
        actor_instance TEXT,
        actor_issuer TEXT,
        actor_subject TEXT,
        actor_proved_ms INTEGER,
        actor_method TEXT,
        sealed BLOB NOT NULL,
        PRIMARY KEY (kind, holder, handle)
    ) WITHOUT ROWID;
    CREATE INDEX blob_grants_by_end ON blob_grants (until_ms) WHERE until_ms IS NOT NULL;
";

/// What a blob's row says of its chunks, as its three columns hold it.
type FormColumns = (Option<u32>, Option<Vec<u8>>, Option<Vec<u8>>);

/// A blob's row as SQLite gives it: its number, its address, its size, the number of its chunks and
/// its form.
type BlobColumns = (u64, Vec<u8>, u64, u64, FormColumns);

fn columns_of(form: &BlobForm) -> (Option<u32>, Option<&[u8]>, Option<&[u8]>) {
    match form {
        BlobForm::Clear { chunk_bytes, root } => (Some(*chunk_bytes), Some(&root[..]), None),
        BlobForm::Sealed(record) => (None, None, Some(record)),
    }
}

fn form_of(columns: FormColumns) -> Result<BlobForm, Failure> {
    match columns {
        (Some(chunk_bytes), Some(root), None) => Ok(BlobForm::Clear {
            chunk_bytes,
            root: address_of(root)?,
        }),
        (None, None, Some(record)) => Ok(BlobForm::Sealed(record)),
        _ => Err(Failure::refused(
            "the row of a blob says neither in the clear nor sealed what its chunks are checked by",
        )),
    }
}

/// A grant's row as SQLite gives it: what names it, the address of its blob, its end, for whom it was
/// given and what a sealing store gave beside it.
type GrantColumns = (
    (u64, String, String),
    Vec<u8>,
    Option<u64>,
    Option<ActorName>,
    Vec<u8>,
);

/// The grants, in the columns [`GrantColumns`] names.
const GRANT_ROWS: &str = "SELECT kind, holder, handle, address, until_ms, actor_instance, \
     actor_issuer, actor_subject, actor_proved_ms, actor_method, blob_grants.sealed \
     FROM blob_grants JOIN blobs ON blobs.blob = blob_grants.blob";

/// What names a grant, as its three columns hold it.
fn place_columns(place: &GrantPlace) -> (u64, &str, &str) {
    (place.kind.number(), &place.holder, &place.handle)
}

fn grant_columns(row: &rusqlite::Row<'_>) -> rusqlite::Result<GrantColumns> {
    let instance: Option<String> = row.get(5)?;
    let by = instance
        .map(|instance| {
            Ok::<_, rusqlite::Error>(ActorName {
                instance,
                person: Person {
                    issuer: row.get(6)?,
                    subject: row.get(7)?,
                    proved_ms: row.get(8)?,
                    method: row.get(9)?,
                },
            })
        })
        .transpose()?;
    Ok((
        (row.get(0)?, row.get(1)?, row.get(2)?),
        row.get(3)?,
        row.get(4)?,
        by,
        row.get(10)?,
    ))
}

fn grant_row(columns: GrantColumns) -> Result<GrantRow, Failure> {
    let ((kind, holder, handle), address, until_ms, by, sealed) = columns;
    Ok(GrantRow {
        place: GrantPlace {
            kind: kind_of(kind)?,
            holder,
            handle,
        },
        address: address_of(address)?,
        until_ms,
        by,
        sealed,
    })
}

/// The columns [`BlobColumns`] names, read in the order `blob, address, size, chunks, chunk_bytes,
/// root, sealed`.
fn blob_columns(row: &rusqlite::Row<'_>) -> rusqlite::Result<BlobColumns> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        (row.get(4)?, row.get(5)?, row.get(6)?),
    ))
}

fn kind_of(number: u64) -> Result<HolderKind, Failure> {
    HolderKind::from_number(number).ok_or_else(|| {
        Failure::refused(format!(
            "a grant of a blob is held by a kind {number}, which is none"
        ))
    })
}

/// A number of rows as `LIMIT` takes it.
fn at_most(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}

/// The blob kept at `address`, if there is one: its number and whether it is corrupt.
fn kept_at(connection: &Connection, address: &Address) -> rusqlite::Result<Option<(u64, bool)>> {
    connection
        .prepare_cached("SELECT blob, corrupt FROM blobs WHERE address = ?1 AND collecting = 0")?
        .query_row((address.as_slice(),), |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()
}

/// Move the count of the grants of `blob` by `by`.
fn count(connection: &Connection, blob: u64, by: i64) -> rusqlite::Result<()> {
    connection
        .prepare_cached("UPDATE blobs SET grants = grants + ?2 WHERE blob = ?1")?
        .execute((blob, by))?;
    Ok(())
}

/// The statement that marks every blob left with no grant as collected, found by its index: every
/// transaction that may have ended one asks it ([`settle`]).
pub(super) const SETTLE: &str =
    "UPDATE blobs SET collecting = 1 WHERE grants = 0 AND collecting = 0";

/// Mark each blob no grant names as collected, once everything the transaction does to the grants is
/// done: one that another grant named since is kept.
pub(super) fn settle(connection: &Connection) -> rusqlite::Result<()> {
    connection.prepare_cached(SETTLE)?.execute(())?;
    Ok(())
}

/// Whether the store keeps each of `addresses`.
pub(super) fn keeps_each<'a>(
    connection: &Connection,
    addresses: impl IntoIterator<Item = &'a Address>,
) -> rusqlite::Result<bool> {
    for address in addresses {
        if kept_at(connection, address)?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Give `holder`, an entry the store keeps, a grant of the blob at each of `blobs`. Refused when it
/// keeps none at one, which whoever asks has looked at before ([`keeps_each`]).
pub(super) fn carry(
    connection: &Connection,
    kind: HolderKind,
    holder: &str,
    blobs: &[Address],
) -> Result<(), Failure> {
    for address in blobs {
        let Some((blob, _)) = kept_at(connection, address)? else {
            return Err(Failure::refused(CollectedBlob));
        };
        let given = connection
            .prepare_cached(
                "INSERT OR IGNORE INTO blob_grants (kind, holder, handle, blob, sealed) \
                 VALUES (?1, ?2, ?3, ?4, x'')",
            )?
            .execute((kind.number(), holder, named_by(address), blob))?;
        if given == 1 {
            count(connection, blob, 1)?;
        }
    }
    Ok(())
}

/// End every grant of the holders of `kind` whose ids are `from` to `to`, entries the store deletes.
pub(super) fn put_down(
    connection: &Connection,
    kind: HolderKind,
    from: &str,
    to: &str,
) -> rusqlite::Result<()> {
    let named = connection
        .prepare_cached(
            "UPDATE blobs SET grants = grants - (SELECT count(*) FROM blob_grants \
             WHERE kind = ?1 AND holder BETWEEN ?2 AND ?3 AND blob_grants.blob = blobs.blob) \
             WHERE blob IN (SELECT blob FROM blob_grants \
             WHERE kind = ?1 AND holder BETWEEN ?2 AND ?3)",
        )?
        .execute((kind.number(), from, to))?;
    if named > 0 {
        connection
            .prepare_cached("DELETE FROM blob_grants WHERE kind = ?1 AND holder BETWEEN ?2 AND ?3")?
            .execute((kind.number(), from, to))?;
    }
    Ok(())
}

/// The addresses of the blobs `holder`, an entry the store keeps, has a grant of, in the order of
/// their bytes.
pub(super) fn carried_by(
    connection: &Connection,
    kind: HolderKind,
    holder: &str,
) -> Result<Vec<Address>, Failure> {
    let addresses = connection
        .prepare_cached(
            "SELECT address FROM blob_grants JOIN blobs ON blobs.blob = blob_grants.blob \
             WHERE kind = ?1 AND holder = ?2 ORDER BY handle",
        )?
        .query_map((kind.number(), holder), |row| row.get::<_, Vec<u8>>(0))?
        .collect::<rusqlite::Result<Vec<Vec<u8>>>>()?;
    addresses.into_iter().map(address_of).collect()
}

/// Give `grant` of `blob`, in place of the one its handle names, and count it.
fn give(connection: &Connection, blob: u64, grant: &Grant<'_>) -> rusqlite::Result<()> {
    let (kind, holder) = (grant.holder.kind.number(), grant.holder.id);
    let held: Option<(u64, Option<u64>)> = connection
        .prepare_cached(
            "SELECT blob, until_ms FROM blob_grants \
             WHERE kind = ?1 AND holder = ?2 AND handle = ?3",
        )?
        .query_row((kind, holder, grant.handle), |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let given = grant.until_ms.map(moment);
    let (until_ms, before) = match held {
        Some((named, held)) if named == blob => (rules::renewed(held, given), None),
        Some((named, _)) => (given, Some(named)),
        None => (given, None),
    };
    connection
        .prepare_cached(
            "INSERT OR REPLACE INTO blob_grants \
             (kind, holder, handle, blob, until_ms, actor_instance, actor_issuer, actor_subject, \
              actor_proved_ms, actor_method, sealed) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?
        .execute((
            kind,
            holder,
            grant.handle,
            blob,
            until_ms,
            grant.by.map(|by| by.instance),
            grant.by.map(|by| by.issuer),
            grant.by.map(|by| by.subject),
            grant.by.map(|by| by.proved_ms),
            grant.by.map(|by| by.method),
            grant.sealed,
        ))?;
    if held.is_none_or(|(named, _)| named != blob) {
        count(connection, blob, 1)?;
    }
    if let Some(before) = before {
        count(connection, before, -1)?;
    }
    Ok(())
}

/// Have the grant of `blob` its holder has under the handle stand until the end `grant` has, when that
/// is later than its own: `false`, and nothing written, when it has none of it there.
fn lease(connection: &Connection, blob: u64, grant: &Grant<'_>) -> rusqlite::Result<bool> {
    let (kind, holder) = (grant.holder.kind.number(), grant.holder.id);
    let held: Option<Option<u64>> = connection
        .prepare_cached(
            "SELECT until_ms FROM blob_grants \
             WHERE kind = ?1 AND holder = ?2 AND handle = ?3 AND blob = ?4",
        )?
        .query_row((kind, holder, grant.handle, blob), |row| row.get(0))
        .optional()?;
    let Some(held) = held else {
        return Ok(false);
    };
    let until_ms = rules::renewed(held, grant.until_ms.map(moment));
    if until_ms != held {
        connection
            .prepare_cached(
                "UPDATE blob_grants SET until_ms = ?4 \
                 WHERE kind = ?1 AND holder = ?2 AND handle = ?3",
            )?
            .execute((kind, holder, grant.handle, until_ms))?;
    }
    Ok(true)
}

/// End the grant the holder has under `handle`, if there is one.
fn end(connection: &Connection, kind: u64, holder: &str, handle: &str) -> rusqlite::Result<()> {
    let named: Option<u64> = connection
        .prepare_cached(
            "SELECT blob FROM blob_grants WHERE kind = ?1 AND holder = ?2 AND handle = ?3",
        )?
        .query_row((kind, holder, handle), |row| row.get(0))
        .optional()?;
    if let Some(blob) = named {
        connection
            .prepare_cached(
                "DELETE FROM blob_grants WHERE kind = ?1 AND holder = ?2 AND handle = ?3",
            )?
            .execute((kind, holder, handle))?;
        count(connection, blob, -1)?;
    }
    Ok(())
}

/// What [`BlobStore::finish_blob`] does, in the transaction `connection` holds.
fn finish_in(connection: &Connection, finishing: &Finishing<'_>) -> rusqlite::Result<bool> {
    let chunks: Option<u64> = connection
        .prepare_cached("SELECT chunks FROM blob_uploads WHERE upload = ?1 AND until_ms > ?2")?
        .query_row((finishing.upload, moment(finishing.now_ms)), |row| {
            row.get(0)
        })
        .optional()?;
    let Some(chunks) = chunks else {
        return Ok(false);
    };
    let (chunk_bytes, root, sealed) = columns_of(finishing.form);
    let blob = match kept_at(connection, finishing.address)? {
        Some((blob, corrupt)) => {
            let damaged = if corrupt {
                let damaged: u64 = connection
                    .prepare_cached("SELECT chunks FROM blobs WHERE blob = ?1")?
                    .query_row((blob,), |row| row.get(0))?;
                connection
                    .prepare_cached(
                        "UPDATE blobs SET chunks = ?2, chunk_bytes = ?3, root = ?4, sealed = ?5, \
                         corrupt = 0 WHERE blob = ?1",
                    )?
                    .execute((blob, chunks, chunk_bytes, root, sealed))?;
                damaged
            } else {
                chunks
            };
            // What is left of the upload is the sweep's.
            connection
                .prepare_cached(
                    "UPDATE blob_uploads SET until_ms = 0, chunks = ?2 WHERE upload = ?1",
                )?
                .execute((finishing.upload, damaged))?;
            blob
        }
        None => {
            connection
                .prepare_cached("DELETE FROM blob_uploads WHERE upload = ?1")?
                .execute((finishing.upload,))?;
            connection
                .prepare_cached(
                    "INSERT INTO blobs (blob, address, size, chunks, grants, collecting, corrupt, \
                     chunk_bytes, root, sealed) VALUES (?1, ?2, ?3, ?4, 0, 0, 0, ?5, ?6, ?7)",
                )?
                .execute((
                    finishing.upload,
                    finishing.address.as_slice(),
                    finishing.size,
                    chunks,
                    chunk_bytes,
                    root,
                    sealed,
                ))?;
            finishing.upload
        }
    };
    give(connection, blob, &finishing.grant)?;
    settle(connection)?;
    Ok(true)
}

/// Make `changes` in the transaction `connection` holds, which is not to be kept when this answers
/// `false`; what they leave with no grant is the caller's to [`settle`].
pub(super) fn change_in(
    connection: &Connection,
    changes: &[GrantChange<'_>],
) -> rusqlite::Result<bool> {
    for change in changes {
        match change {
            GrantChange::Give { address, grant } => {
                let Some((blob, _)) = kept_at(connection, address)? else {
                    return Ok(false);
                };
                give(connection, blob, grant)?;
            }
            GrantChange::Lease {
                address,
                holder,
                handle,
                until_ms,
                sealed,
            } => {
                let Some((blob, _)) = kept_at(connection, address)? else {
                    return Ok(false);
                };
                let grant = Grant {
                    holder: *holder,
                    handle,
                    until_ms: Some(*until_ms),
                    by: None,
                    sealed,
                };
                if !lease(connection, blob, &grant)? {
                    give(connection, blob, &grant)?;
                }
            }
            GrantChange::End { holder, handle } => {
                end(connection, holder.kind.number(), holder.id, handle)?;
            }
            GrantChange::EndAll { holder } => {
                put_down(connection, holder.kind, holder.id, holder.id)?;
            }
        }
    }
    Ok(true)
}

/// The statement that tells whether there is anything to sweep at `?1`, each part in the words of the
/// index it is found by, since every host asks it again and again.
pub(super) const UNHELD: &str =
    "SELECT EXISTS (SELECT 1 FROM blob_grants WHERE until_ms IS NOT NULL \
     AND until_ms <= ?1) OR EXISTS (SELECT 1 FROM blob_uploads WHERE until_ms <= ?1) \
     OR EXISTS (SELECT 1 FROM blobs WHERE collecting = 1)";

fn unheld(connection: &Connection, now_ms: u64) -> rusqlite::Result<bool> {
    connection
        .prepare_cached(UNHELD)?
        .query_row((moment(now_ms),), |row| row.get(0))
}

/// Delete at most `left` chunks kept under `chunks`, and answer how many rows that leaves the call
/// once the row of what they were of is deleted too, and `None` when there may be more chunks.
fn delete_chunks(
    connection: &Connection,
    chunks: u64,
    left: usize,
) -> rusqlite::Result<Option<usize>> {
    let deleted = connection
        .prepare_cached(
            "DELETE FROM blob_chunks WHERE rowid IN \
             (SELECT rowid FROM blob_chunks WHERE chunks = ?1 ORDER BY n LIMIT ?2)",
        )?
        .execute((chunks, at_most(left)))?;
    Ok(left.checked_sub(deleted + 1))
}

/// What [`BlobStore::sweep_blobs`] does, in the transaction `connection` holds.
fn sweep_in(connection: &Connection, now_ms: u64, limit: usize) -> rusqlite::Result<()> {
    let now_ms = moment(now_ms);
    let mut left = limit;
    let ended: Vec<(u64, String, String)> = connection
        .prepare_cached(
            "SELECT kind, holder, handle FROM blob_grants \
             WHERE until_ms IS NOT NULL AND until_ms <= ?1 LIMIT ?2",
        )?
        .query_map((now_ms, at_most(left)), |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (kind, holder, handle) in &ended {
        end(connection, *kind, holder, handle)?;
    }
    settle(connection)?;
    left -= ended.len();
    for (of, delete) in [
        (
            "SELECT upload, chunks FROM blob_uploads WHERE until_ms <= ?1 ORDER BY until_ms LIMIT 1",
            "DELETE FROM blob_uploads WHERE upload = ?1",
        ),
        (
            "SELECT blob, chunks FROM blobs WHERE collecting = 1 AND ?1 >= 0 ORDER BY blob LIMIT 1",
            "DELETE FROM blobs WHERE blob = ?1",
        ),
    ] {
        loop {
            let next: Option<(u64, u64)> = connection
                .prepare_cached(of)?
                .query_row((now_ms,), |row| Ok((row.get(0)?, row.get(1)?)))
                .optional()?;
            let Some((number, chunks)) = next else {
                break;
            };
            let Some(after) = delete_chunks(connection, chunks, left)? else {
                return Ok(());
            };
            connection.prepare_cached(delete)?.execute((number,))?;
            left = after;
        }
    }
    Ok(())
}

impl SqliteStore {
    /// Do `write` in a transaction of its own whose commit does not sync the log, and keep it when it
    /// answers `true`: what a stop of the machine may take back without anybody having been told
    /// that it stands.
    fn unsynced_blobs(
        &self,
        write: impl FnOnce(&Connection) -> rusqlite::Result<bool>,
    ) -> Result<bool, Failure> {
        let mut writing = self.writing()?;
        let left = writing.turn.left();
        let mut unsynced = writing.file.unsynced()?;
        let transaction = unsynced.begin(left)?;
        let done = write(&transaction)?;
        if done {
            transaction.commit()?;
        }
        Ok(done)
    }

    /// Do `write` in a transaction of its own, and keep it when it answers `true`.
    fn write_blobs(
        &self,
        write: impl FnOnce(&Connection) -> rusqlite::Result<bool>,
    ) -> Result<bool, Failure> {
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let done = write(&transaction)?;
        if done {
            transaction.commit()?;
        }
        Ok(done)
    }
}

impl BlobStore for SqliteStore {
    fn stage_blob(&self, holder: Holder<'_>, bound: u64, until_ms: u64) -> Result<u64, Failure> {
        rules::admit_holder(holder.kind)?;
        let mut connection = self.writing()?;
        let transaction = begin(&mut connection)?;
        let upload = next_number(&transaction)?;
        transaction
            .prepare_cached(
                "INSERT INTO blob_uploads (upload, kind, holder, bound, until_ms, chunks) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?1)",
            )?
            .execute((
                upload,
                holder.kind.number(),
                holder.id,
                bound,
                moment(until_ms),
            ))?;
        transaction.commit()?;
        Ok(upload)
    }

    fn keep_chunk(
        &self,
        place: ChunkPlace,
        chunk: &Chunk,
        now_ms: u64,
        until_ms: u64,
    ) -> Result<bool, Failure> {
        self.unsynced_blobs(|connection| {
            let stands = connection
                .prepare_cached(
                    "UPDATE blob_uploads SET until_ms = max(until_ms, ?3) \
                     WHERE upload = ?1 AND until_ms > ?2",
                )?
                .execute((place.chunks, moment(now_ms), moment(until_ms)))?;
            if stands == 0 {
                return Ok(false);
            }
            connection
                .prepare_cached(
                    "INSERT OR REPLACE INTO blob_chunks (chunks, n, last, digest, bytes) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )?
                .execute((
                    place.chunks,
                    place.index,
                    chunk.last,
                    chunk.digest.as_slice(),
                    chunk.bytes.as_slice(),
                ))?;
            Ok(true)
        })
    }

    fn finish_blob(&self, finishing: &Finishing<'_>) -> Result<bool, Failure> {
        rules::admit_holder(finishing.grant.holder.kind)?;
        self.write_blobs(|connection| finish_in(connection, finishing))
    }

    fn change_grants(&self, changes: &[GrantChange<'_>]) -> Result<bool, Failure> {
        rules::admit_changes(changes)?;
        self.write_blobs(|connection| {
            let made = change_in(connection, changes)?;
            if made {
                settle(connection)?;
            }
            Ok(made)
        })
    }

    fn held_blob(
        &self,
        holder: Holder<'_>,
        handle: &str,
        now_ms: u64,
    ) -> Result<Option<HeldBlob>, Failure> {
        let connection = self.reading()?;
        let held = connection
            .prepare_cached(
                "SELECT blobs.blob, address, size, chunks, chunk_bytes, root, blobs.sealed, corrupt \
                 FROM blob_grants JOIN blobs ON blobs.blob = blob_grants.blob \
                 WHERE kind = ?1 AND holder = ?2 AND handle = ?3 \
                 AND (until_ms IS NULL OR until_ms > ?4)",
            )?
            .query_row(
                (holder.kind.number(), holder.id, handle, moment(now_ms)),
                |row| Ok((blob_columns(row)?, row.get::<_, bool>(7)?)),
            )
            .optional()?;
        held.map(|((_, address, size, chunks, form), corrupt)| {
            Ok(HeldBlob {
                address: address_of(address)?,
                size,
                chunks,
                form: form_of(form)?,
                corrupt,
            })
        })
        .transpose()
    }

    fn blob_usage(&self, holder: Holder<'_>, now_ms: u64) -> Result<BlobUsage, Failure> {
        let connection = self.reading()?;
        let of = (holder.kind.number(), holder.id, moment(now_ms));
        let (blobs, bytes) = connection
            .prepare_cached(
                "SELECT count(*), coalesce(sum(size), 0) \
                 FROM blob_grants JOIN blobs ON blobs.blob = blob_grants.blob \
                 WHERE kind = ?1 AND holder = ?2 AND (until_ms IS NULL OR until_ms > ?3)",
            )?
            .query_row(of, |row| Ok((row.get(0)?, row.get(1)?)))?;
        let (uploads, staged) = connection
            .prepare_cached(
                "SELECT count(*), coalesce(sum(bound), 0) FROM blob_uploads \
                 WHERE kind = ?1 AND holder = ?2 AND until_ms > ?3",
            )?
            .query_row(of, |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(BlobUsage {
            blobs,
            bytes,
            uploads,
            staged,
        })
    }

    fn chunk_digests(&self, chunks: u64) -> Result<Vec<ChunkDigest>, Failure> {
        let connection = self.reading()?;
        let digests = connection
            .prepare_cached("SELECT n, last, digest FROM blob_chunks WHERE chunks = ?1 ORDER BY n")?
            .query_map((chunks,), |row| {
                Ok(ChunkDigest {
                    index: row.get(0)?,
                    last: row.get(1)?,
                    digest: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(digests)
    }

    fn chunk(&self, place: ChunkPlace) -> Result<Option<Chunk>, Failure> {
        let connection = self.reading()?;
        let chunk = connection
            .prepare_cached(
                "SELECT last, digest, bytes FROM blob_chunks WHERE chunks = ?1 AND n = ?2",
            )?
            .query_row((place.chunks, place.index), |row| {
                Ok(Chunk {
                    last: row.get(0)?,
                    digest: row.get(1)?,
                    bytes: row.get(2)?,
                })
            })
            .optional()?;
        Ok(chunk)
    }

    fn mark_corrupt(&self, chunks: u64) -> Result<bool, Failure> {
        self.write_blobs(|connection| {
            let marked = connection
                .prepare_cached(
                    "UPDATE blobs SET corrupt = 1 WHERE chunks = ?1 AND collecting = 0",
                )?
                .execute((chunks,))?;
            Ok(marked == 1)
        })
    }

    /// It asks for no turn when there is nothing to delete, and its commit does not sync the log: rows
    /// that a loss of power brings back are nobody's still.
    fn sweep_blobs(&self, now_ms: u64, limit: usize) -> Result<bool, Failure> {
        if !unheld(&*self.reading()?, now_ms)? {
            return Ok(false);
        }
        let mut more = false;
        self.unsynced_blobs(|connection| {
            sweep_in(connection, now_ms, limit)?;
            more = unheld(connection, now_ms)?;
            Ok(true)
        })?;
        Ok(more)
    }

    fn blobs_after(&self, after: Option<u64>, limit: usize) -> Result<Vec<BlobRow>, Failure> {
        let connection = self.reading()?;
        // Every number is above zero.
        let rows = connection
            .prepare_cached(
                "SELECT blob, address, size, chunks, chunk_bytes, root, sealed FROM blobs \
                 WHERE blob > ?1 ORDER BY blob LIMIT ?2",
            )?
            .query_map((after.unwrap_or(0), at_most(limit)), blob_columns)?
            .collect::<rusqlite::Result<Vec<BlobColumns>>>()?;
        rows.into_iter()
            .map(|(blob, address, size, chunks, form)| {
                Ok(BlobRow {
                    blob,
                    address: address_of(address)?,
                    size,
                    chunks,
                    form: form_of(form)?,
                })
            })
            .collect()
    }

    fn reseal_blob(&self, blob: u64, held: &BlobForm, sealed: &BlobForm) -> Result<bool, Failure> {
        let (held_bytes, held_root, held_record) = columns_of(held);
        let (chunk_bytes, root, record) = columns_of(sealed);
        self.write_blobs(|connection| {
            let changed = connection
                .prepare_cached(
                    "UPDATE blobs SET chunk_bytes = ?5, root = ?6, sealed = ?7 WHERE blob = ?1 \
                     AND chunk_bytes IS ?2 AND root IS ?3 AND sealed IS ?4",
                )?
                .execute((
                    blob,
                    held_bytes,
                    held_root,
                    held_record,
                    chunk_bytes,
                    root,
                    record,
                ))?;
            Ok(changed == 1)
        })
    }

    fn chunks_after(
        &self,
        after: Option<ChunkPlace>,
        limit: usize,
    ) -> Result<Vec<ChunkPlace>, Failure> {
        let connection = self.reading()?;
        // Every number is above zero, so nothing is kept at the first of these places. The order is
        // written out, as in `super::invocations_after`.
        let after = after.unwrap_or(ChunkPlace {
            chunks: 0,
            index: 0,
        });
        let places = connection
            .prepare_cached(
                "SELECT chunks, n FROM blob_chunks \
                 WHERE chunks >= ?1 AND (chunks > ?1 OR n > ?2) ORDER BY chunks, n LIMIT ?3",
            )?
            .query_map((after.chunks, after.index, at_most(limit)), |row| {
                Ok(ChunkPlace {
                    chunks: row.get(0)?,
                    index: row.get(1)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(places)
    }

    fn reseal_chunk(
        &self,
        place: ChunkPlace,
        held: &Chunk,
        sealed: &Chunk,
    ) -> Result<bool, Failure> {
        self.write_blobs(|connection| {
            let changed = connection
                .prepare_cached(
                    "UPDATE blob_chunks SET last = ?3, digest = ?4, bytes = ?5 \
                     WHERE chunks = ?1 AND n = ?2 AND last = ?6 AND digest = ?7 AND bytes = ?8",
                )?
                .execute((
                    place.chunks,
                    place.index,
                    sealed.last,
                    sealed.digest.as_slice(),
                    sealed.bytes.as_slice(),
                    held.last,
                    held.digest.as_slice(),
                    held.bytes.as_slice(),
                ))?;
            Ok(changed == 1)
        })
    }

    fn blob_grants_after(
        &self,
        after: Option<&GrantPlace>,
        limit: usize,
    ) -> Result<Vec<GrantRow>, Failure> {
        let connection = self.reading()?;
        // No holder is before the empty name of the first kind, and no handle is empty.
        let (kind, holder, handle) = after.map_or((0, "", ""), place_columns);
        let rows = connection
            .prepare_cached(&format!(
                "{GRANT_ROWS} WHERE kind >= ?1 AND (kind > ?1 OR holder > ?2 \
                     OR (holder = ?2 AND handle > ?3)) \
                 ORDER BY kind, holder, handle LIMIT ?4"
            ))?
            .query_map((kind, holder, handle, at_most(limit)), grant_columns)?
            .collect::<rusqlite::Result<Vec<GrantColumns>>>()?;
        rows.into_iter().map(grant_row).collect()
    }

    fn blob_grants_of(&self, holder: Holder<'_>) -> Result<Vec<GrantRow>, Failure> {
        let connection = self.reading()?;
        let rows = connection
            .prepare_cached(&format!(
                "{GRANT_ROWS} WHERE kind = ?1 AND holder = ?2 ORDER BY handle"
            ))?
            .query_map((holder.kind.number(), holder.id), grant_columns)?
            .collect::<rusqlite::Result<Vec<GrantColumns>>>()?;
        rows.into_iter().map(grant_row).collect()
    }

    fn blob_grant(&self, place: &GrantPlace) -> Result<Option<GrantRow>, Failure> {
        let connection = self.reading()?;
        let row = connection
            .prepare_cached(&format!(
                "{GRANT_ROWS} WHERE kind = ?1 AND holder = ?2 AND handle = ?3"
            ))?
            .query_row(place_columns(place), grant_columns)
            .optional()?;
        row.map(grant_row).transpose()
    }

    fn reseal_blob_grant(
        &self,
        place: &GrantPlace,
        held: &[u8],
        sealed: &[u8],
    ) -> Result<bool, Failure> {
        self.write_blobs(|connection| {
            let changed = connection
                .prepare_cached(
                    "UPDATE blob_grants SET sealed = ?5 \
                     WHERE kind = ?1 AND holder = ?2 AND handle = ?3 AND sealed = ?4",
                )?
                .execute((
                    place.kind.number(),
                    place.holder.as_str(),
                    place.handle.as_str(),
                    held,
                    sealed,
                ))?;
            Ok(changed == 1)
        })
    }
}
