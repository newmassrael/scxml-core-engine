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
//! What a store **binds** the rows by, so that a row an earlier write kept is told from the one of
//! the last, is the store's own: bytes it answers with each load and each write, which its caller
//! gives back with the next write and does not read ([`Loaded::bound`], [`Written::bound`],
//! [`Write::bound`]). A store that binds nothing answers none.
//!
//! [`Write::tables`]: crate::Write::tables
//! [`Write::bound`]: crate::Write::bound
//! [`Written::bound`]: crate::Written::bound
//! [`SessionStore::load`]: crate::SessionStore::load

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
