// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables of a session kept by their rows, so that a write carries the rows its runs moved and
//! not the tables they are of (ADR 0249, D3 and D4; docs/formal/SessionTables.tla).
//!
//! A **table** is a variable of the session that is a map, by its name; its **row** is an entry of
//! it: the key and the value as bytes the store does not read, and its **place**, a number above
//! that of every row put before it, so that the rows in the order of their places are the map in
//! its order. Rows are kept beside the session's state, by the write that keeps the state
//! ([`Write::tables`]), under the same fence and version: they are of the session's version or they
//! are not there. A removal of the session removes them.
//!
//! A restore reads the state and every row in one transaction ([`SessionStore::load`]), and so at
//! one version.
//!
//! A table too large for one transaction is written in pieces (ADR 0249, D10; `StagedRows.tla`
//! beside the model): its rows are **staged**, a piece to a call ([`SessionStore::stage`]), under a
//! number no session names, and one write of the session then names the number
//! ([`TableChange::Staged`]). Until then a load answers the session as it was. The rows no session
//! names, those of a staging given up and those a table had before, are deleted a piece at a time
//! too ([`SessionStore::let_go`]).
//!
//! What a store **binds** the rows by, so that a row an earlier write kept is told from the one of
//! the last, is the store's own: bytes it answers with each load and each write, which its caller
//! gives back with the next write and does not read ([`Loaded::bound`], [`Written::bound`],
//! [`Write::bound`]). A store that binds nothing answers none.
//!
//! [`Write::tables`]: crate::Write::tables
//! [`Write::bound`]: crate::Write::bound
//! [`Written::bound`]: crate::Written::bound
//! [`SessionStore::load`]: crate::SessionStore::load
//! [`SessionStore::stage`]: crate::SessionStore::stage
//! [`SessionStore::let_go`]: crate::SessionStore::let_go

use std::collections::HashSet;
use std::error::Error;
use std::fmt;

use crate::outbox::{Change, Write};
use crate::Stored;

/// A row of a table: an entry of the map, and its place in the map's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    /// The entry's key, as bytes no other key of the table has.
    pub key: Vec<u8>,
    /// The entry's place: the rows of a table in the order of their places are the map in its
    /// order.
    pub place: u64,
    /// The entry's value, as its bytes.
    pub value: Vec<u8>,
}

/// Rows of the table named `table`, as a read answers them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRows {
    pub table: String,
    pub rows: Vec<TableRow>,
}

/// What a write does to the rows of one table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableChange<'a> {
    /// Remove the rows of the keys `removed`, and then put `put`, each in place of the row its key
    /// has, if it has one. A key names one row of the write: one removed and put again is a row
    /// put, at its new place. A key removed that has no row removes nothing.
    Moved {
        removed: &'a [Vec<u8>],
        put: &'a [TableRow],
    },
    /// `rows` are the table, in place of whatever the store holds of it: the first write of a
    /// session by rows, and that of a table its machine cannot say the changes of.
    Whole { rows: &'a [TableRow] },
    /// The rows staged under `number` are the table, in place of whatever the store holds of it:
    /// `Whole` of a table too large for one transaction. `number` and `bound` are what the last
    /// piece was answered ([`Staged`]).
    Staged { number: u64, bound: &'a [u8] },
    /// No row of the table is held any more.
    Dropped,
}

/// What a write does to one table ([`Write::tables`]).
///
/// [`Write::tables`]: crate::Write::tables
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableWrite<'a> {
    pub table: &'a str,
    /// How many rows the table has once the write is kept, as the machine that holds it counts
    /// them.
    pub rows: u64,
    pub change: TableChange<'a>,
}

/// A piece of a table that is staged: rows put under a number no session names
/// ([`SessionStore::stage`]).
///
/// [`SessionStore::stage`]: crate::SessionStore::stage
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage<'a> {
    /// The fence of the lease held on the session's key.
    pub fence: u64,
    pub table: &'a str,
    /// The number the piece before this one was answered; `None` for the first piece, which takes a
    /// new one and gives up any the session was staging the table under.
    pub number: Option<u64>,
    /// The rows of the piece, none of whose keys an earlier piece gave.
    pub rows: &'a [TableRow],
    /// What the piece before this one was answered as bound, given back as it was; empty for the
    /// first.
    pub bound: &'a [u8],
}

/// What a store answers of a piece it staged: what the next piece and the write that names the
/// number give it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    /// The number the rows are under. No other staging ever has it.
    pub number: u64,
    /// What binds the rows staged so far; empty from a store that binds nothing.
    pub bound: Vec<u8>,
}

/// How much is written of tables: so many rows, and so many bytes of keys and values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    pub rows: usize,
    pub bytes: usize,
}

/// What one transaction writes of tables at most, for the saves of other sessions, which wait for
/// it: a table of more is staged, and its write names it (ADR 0249, D10). Less than a second of the
/// five a save waits for its turn, sealed and on a disk: by the measure of docs/SCE_SERVER_DEPLOY.md,
/// section 3.1, 319,488 rows in one transaction took 17 of them.
pub const IN_ONE_WRITE: Extent = Extent {
    rows: 16_384,
    bytes: 4 * 1024 * 1024,
};

/// What a piece of a table holds at most. The saves of the others wait for one, so it is short beside
/// the five seconds they wait and beside the period a lease is renewed in, which is looked at between
/// two pieces: some 0.15 s on a busy disk, by the same measure. A shorter one spared a save nothing
/// there and had the table take as long or longer.
pub const PIECE: Extent = Extent {
    rows: 4_096,
    bytes: 1024 * 1024,
};

impl Extent {
    /// That of no row.
    pub const NONE: Self = Self { rows: 0, bytes: 0 };

    /// That of a row of `key` and `value`.
    fn of_row(row: &TableRow) -> Self {
        Self {
            rows: 1,
            bytes: row.key.len() + row.value.len(),
        }
    }

    /// That of `rows`.
    pub fn of(rows: &[TableRow]) -> Self {
        rows.iter().map(Self::of_row).fold(Self::NONE, Self::with)
    }

    /// It and `other` together.
    pub fn with(self, other: Self) -> Self {
        Self {
            rows: self.rows + other.rows,
            bytes: self.bytes + other.bytes,
        }
    }

    /// What is left of it once `part` is taken from it; `None` when it does not hold as much.
    pub fn less(self, part: Self) -> Option<Self> {
        Some(Self {
            rows: self.rows.checked_sub(part.rows)?,
            bytes: self.bytes.checked_sub(part.bytes)?,
        })
    }

    /// `rows` in pieces, in their order, each as long as it stays within this extent, and of one row
    /// where that alone does not.
    pub fn pieces(self, rows: &[TableRow]) -> impl Iterator<Item = &[TableRow]> {
        let mut left = rows;
        std::iter::from_fn(move || {
            let mut room = self;
            let within = left
                .iter()
                .take_while(|row| match room.less(Self::of_row(row)) {
                    Some(less) => {
                        room = less;
                        true
                    }
                    None => false,
                })
                .count();
            let (piece, rest) = left.split_at(within.max(1).min(left.len()));
            left = rest;
            (!piece.is_empty()).then_some(piece)
        })
    }
}

/// A session with the rows of its tables, read at one version ([`SessionStore::load`]).
///
/// [`SessionStore::load`]: crate::SessionStore::load
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub stored: Stored,
    /// Every table the store holds a row of, in the order of their names' UTF-8 bytes, each with
    /// its rows in the order of their places. A table that has no row is not among them: which
    /// tables a session has is its state's to say.
    pub tables: Vec<TableRows>,
    /// What binds the rows, for the next write of the session ([`Write::bound`]).
    ///
    /// [`Write::bound`]: crate::Write::bound
    pub bound: Vec<u8>,
}

impl From<Stored> for Loaded {
    /// A session none of whose tables is kept by rows.
    fn from(stored: Stored) -> Self {
        Self {
            stored,
            tables: Vec::new(),
            bound: Vec::new(),
        }
    }
}

/// Why a store refused the tables of a write, writing nothing of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablesRefused {
    /// A write that removes its session gives tables: a removal removes every row of the session.
    Removal,
    /// The first write of a session gives what moved in `table`: there is nothing it moved from,
    /// so its rows are given whole.
    Unstarted { table: String },
    /// The write gives `table` twice.
    TableTwice { table: String },
    /// The write names one key of `table` twice.
    KeyTwice { table: String },
    /// The write says that `table` has `said` rows after it, and it has `held`: by the rows the
    /// write gives, where it gives them all, or by those a store that binds them has counted.
    Miscounted { table: String, said: u64, held: u64 },
    /// No rows of `table` may be named by the number given, for this session and under this lease:
    /// they were let go of, or were sealed under a key that is no longer the one that seals. The
    /// table is staged again from its first piece.
    Unstaged { table: String },
}

impl fmt::Display for TablesRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Removal => f.write_str(
                "the write removes its session and gives tables: a removal removes every row of \
                 the session",
            ),
            Self::Unstarted { table } => write!(
                f,
                "the first write of the session gives what moved in the table '{table}', and not \
                 its rows"
            ),
            Self::TableTwice { table } => {
                write!(f, "the write gives the table '{table}' twice")
            }
            Self::KeyTwice { table } => {
                write!(f, "the write names a key of the table '{table}' twice")
            }
            Self::Miscounted { table, said, held } => write!(
                f,
                "the write says that the table '{table}' has {said} rows after it, and it has \
                 {held}"
            ),
            Self::Unstaged { table } => write!(
                f,
                "the rows staged of the table '{table}' may not be named: they were let go of, or \
                 are sealed under a key that seals no more, and the table is staged again from its \
                 beginning"
            ),
        }
    }
}

impl Error for TablesRefused {}

/// The refusal of a store that keeps no rows of a table, given a write that gives a table: it
/// keeps each session whole. Every store of this crate keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoTables;

impl fmt::Display for NoTables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "the store keeps no rows of a session's tables, so it keeps no write that gives any \
             (docs/adr/0249, D3)",
        )
    }
}

impl Error for NoTables {}

/// Whether the tables of `write` may be written, by what the write says alone: what every store
/// that keeps them refuses in the same words, before it writes anything. A store that wraps another
/// asks it before it reads what the write moves.
pub fn admit(write: &Write<'_>) -> Result<(), TablesRefused> {
    if write.tables.is_empty() {
        return Ok(());
    }
    if matches!(write.change, Change::Remove) {
        return Err(TablesRefused::Removal);
    }
    let mut named = HashSet::with_capacity(write.tables.len());
    for each in write.tables {
        let table = || each.table.to_string();
        if !named.insert(each.table) {
            return Err(TablesRefused::TableTwice { table: table() });
        }
        // What the write says of the count, where it says every row the table has after it.
        let whole = match each.change {
            TableChange::Moved { .. } if write.expected_version == 0 => {
                return Err(TablesRefused::Unstarted { table: table() });
            }
            TableChange::Moved { removed, put } => {
                let keys = removed.iter().chain(put.iter().map(|row| &row.key));
                if !are_distinct(keys, removed.len() + put.len()) {
                    return Err(TablesRefused::KeyTwice { table: table() });
                }
                None
            }
            TableChange::Whole { rows } => {
                if !are_distinct(rows.iter().map(|row| &row.key), rows.len()) {
                    return Err(TablesRefused::KeyTwice { table: table() });
                }
                Some(rows.len() as u64)
            }
            // The rows are the store's by now, and no more of them are read than it needs to name
            // them: a store that binds them counts them, and a load counts them all.
            TableChange::Staged { .. } => None,
            TableChange::Dropped => Some(0),
        };
        if let Some(held) = whole.filter(|&held| held != each.rows) {
            return Err(TablesRefused::Miscounted {
                table: table(),
                said: each.rows,
                held,
            });
        }
    }
    Ok(())
}

/// Whether no two of `keys`, of which there are `count`, are one key.
fn are_distinct<'k>(keys: impl Iterator<Item = &'k Vec<u8>>, count: usize) -> bool {
    let mut seen = HashSet::with_capacity(count);
    let mut keys = keys;
    keys.all(|key| seen.insert(key.as_slice()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of a table are in pieces that stay within the extent, in their order and none left
    /// out: by the count, by the bytes of keys and values, and a row larger than any piece alone in
    /// one. Red if the bytes are not counted, or if a row that is too large is never given.
    #[test]
    fn a_table_is_in_pieces_within_an_extent() {
        let rows: Vec<TableRow> = [1, 1, 1, 9, 2, 3]
            .into_iter()
            .zip(0..)
            .map(|(bytes, place)| TableRow {
                key: Vec::new(),
                place,
                value: vec![0; bytes],
            })
            .collect();
        let places = |extent: Extent, rows: &[TableRow]| -> Vec<Vec<u64>> {
            extent
                .pieces(rows)
                .map(|piece| piece.iter().map(|row| row.place).collect())
                .collect()
        };
        let of = |rows, bytes| Extent { rows, bytes };
        assert_eq!(places(of(4, 100), &rows), [vec![0, 1, 2, 3], vec![4, 5]]);
        assert_eq!(
            places(of(2, 5), &rows),
            [vec![0, 1], vec![2], vec![3], vec![4, 5]]
        );
        assert_eq!(places(of(2, 5), &[]), Vec::<Vec<u64>>::new());

        assert_eq!(Extent::of(&rows), of(6, 17));
        assert_eq!(of(6, 17).with(of(1, 2)), of(7, 19));
        assert_eq!(of(6, 17).less(Extent::of(&rows)), Some(of(0, 0)));
        assert_eq!(of(5, 17).less(Extent::of(&rows)), None);
        assert_eq!(of(6, 16).less(Extent::of(&rows)), None);
    }
}
