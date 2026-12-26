// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whose turn it is among the processes that write one file (docs/adr/0248, D7).
//!
//! SQLite gives nobody a turn. A connection that finds the database locked looks again after a
//! while, and a process that writes on and on lets go of it for some microseconds between two of
//! its transactions, in which nobody looks. So the processes take turns by a second lock, on an
//! empty file beside the database: a call takes the turn, waits for the database while it has it,
//! and lets it go once it has the database. Whoever has just written needs the turn before it asks
//! for the database again, and does not have it before the one that waits has the database.
//!
//! [`SharedFile::begin`] alone takes the two, the turn first, so they are taken in one order
//! everywhere. Both are locks of the operating system, which lets go of what a process held however
//! it ended.

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::{Connection, ErrorCode, Transaction, TransactionBehavior};

use crate::Failure;

/// What the name of the file the turns are taken by adds to the database's.
const TURNS: &str = "-turns";

/// How long a call that waits sleeps before it looks again.
///
/// It is one length for every call, however long it has waited. SQLite's own waiting sleeps longer
/// each time, up to 100 ms, so of three processes the one that had waited longest would look the
/// least often, and find the turn taken again each time it did.
const BETWEEN_LOOKS: Duration = Duration::from_millis(1);

/// The file of a store as its processes write it: the connection this one writes by, and the file
/// beside the database that they take turns by.
pub(super) struct SharedFile {
    pub(super) database: Connection,
    /// Nothing is written to its file: a transaction on it is a lock, and is rolled back.
    turns: Connection,
}

impl SharedFile {
    /// `database`, which was opened at `path`, with the file of turns beside it, made if it is not
    /// there.
    ///
    /// Refused, by its name, when that file cannot be made or locked. A process that went on without
    /// it would pass the others each time and be told nothing.
    pub(super) fn of(database: Connection, path: &Path) -> Result<Self, Failure> {
        // By the name SQLite has, which it gives the files of its own: one file has one, whatever
        // links lead to it.
        let named = match database.path() {
            Some("") => {
                return Err(Failure::new(
                    "the database is in memory, and a session store is in a file",
                ))
            }
            Some(named) => PathBuf::from(named),
            // It is no text, and so is not told as one.
            None => fs::canonicalize(path).map_err(Failure::new)?,
        };
        let mut beside = named.clone().into_os_string();
        beside.push(TURNS);
        let beside = PathBuf::from(beside);
        let turns = turns_by(&beside, &named).map_err(|error| {
            Failure::new(format!(
                "the processes of a session store take turns by the file {}, which could not be \
                 made or locked: {error}",
                beside.display()
            ))
        })?;
        Ok(Self { database, turns })
    }

    /// A transaction that holds the database's write lock from its start, had in the turn of this
    /// process; or SQLite's word that another connection held the database until `within` had
    /// passed.
    ///
    /// The turn is waited for half of `within` at most, and the database is then asked for without
    /// it: a process that was stopped while it had the turn, and has it still, keeps nobody from a
    /// database that is free.
    pub(super) fn begin(&mut self, within: Duration) -> rusqlite::Result<Transaction<'_>> {
        let asked = Instant::now();
        // Let go of as this returns, whether the database was had or not.
        let _turn = match locked(&self.turns, asked + within / 2) {
            Ok(turn) => Some(turn),
            Err(error) if is_held(&error) => None,
            Err(error) => return Err(error),
        };
        locked(&self.database, asked + within)
    }
}

/// The connection that locks `beside`, the file of turns of the database `named`.
fn turns_by(beside: &Path, named: &Path) -> Result<Connection, Box<dyn Error + Send + Sync>> {
    make(beside, named)?;
    let turns = Connection::open(beside)?;
    // A transaction would make a file for its journal, beside this one, and remove it again.
    turns.pragma_update_and_check(None, "journal_mode", "MEMORY", |_| Ok(()))?;
    // Locked once here, so that a file that cannot be is found now and not by a write.
    match locked(&turns, Instant::now()) {
        Ok(turn) => turn.rollback()?,
        Err(error) if is_held(&error) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(turns)
}

/// Make `beside` if it is not there, for whoever may write `named`, as SQLite makes the files of
/// its own.
fn make(beside: &Path, named: &Path) -> io::Result<()> {
    let made = match OpenOptions::new().write(true).create_new(true).open(beside) {
        Ok(made) => made,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(error) => return Err(error),
    };
    let of_the_database = fs::metadata(named)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::{fchown, MetadataExt};

        // The group first, which a member of it may give, and then the owner, which the superuser
        // alone may. An account that may not leaves the file its own, and one the permissions then
        // keep out is refused as it opens the store.
        let _ = fchown(&made, None, Some(of_the_database.gid()));
        let _ = fchown(&made, Some(of_the_database.uid()), None);
    }
    made.set_permissions(of_the_database.permissions())
}

/// A transaction that locks the file of `connection` from its start, once no other connection holds
/// it; or SQLite's word that one still did at `until`. It looks at least once.
fn locked(connection: &Connection, until: Instant) -> rusqlite::Result<Transaction<'_>> {
    connection.busy_timeout(Duration::ZERO)?;
    loop {
        match Transaction::new_unchecked(connection, TransactionBehavior::Immediate) {
            Err(error) if is_held(&error) => {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(error);
                }
                thread::sleep(left.min(BETWEEN_LOOKS));
            }
            ended => {
                // For what the transaction may itself wait for: the commit that lays out a new
                // file, which is not in WAL mode yet, waits for its readers.
                connection.busy_timeout(until.saturating_duration_since(Instant::now()))?;
                return ended;
            }
        }
    }
}

/// Whether `error` says that another connection holds the lock that was asked for.
fn is_held(error: &rusqlite::Error) -> bool {
    error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy)
}
