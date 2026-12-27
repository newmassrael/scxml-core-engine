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
    /// Whether the commits of `database` sync the log (`synchronous=FULL`). They do but while an
    /// [`Unsynced`] stands.
    synced: bool,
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
        Ok(Self {
            database,
            turns,
            synced: true,
        })
    }

    /// The file for transactions whose commits need not be durable when they return: a commit of
    /// [`Self::begin`] after them makes them so, and a loss of power before it takes them, the last
    /// first.
    ///
    /// That holds of the log alone. Every commit appends to one file, a commit that syncs it syncs
    /// what stands before it, and a page is written to the database only after the log that holds it
    /// was synced (`synchronous=NORMAL` in WAL mode). So a database found in another journal mode
    /// keeps its syncs.
    pub(super) fn unsynced(&mut self) -> rusqlite::Result<Unsynced<'_>> {
        let journal: String = self
            .database
            .pragma_query_value(None, "journal_mode", |row| row.get(0))?;
        if journal.eq_ignore_ascii_case("wal") {
            // Before the setting is changed, so that no way out of here leaves it changed and
            // not known to be.
            self.synced = false;
            self.database.pragma_update(None, "synchronous", "NORMAL")?;
        }
        Ok(Unsynced { file: self })
    }

    /// Have every commit sync the log again.
    fn sync_again(&mut self) -> rusqlite::Result<()> {
        if !self.synced {
            // SQLite refuses it inside a transaction, so a connection left in one writes nothing.
            self.database.pragma_update(None, "synchronous", "FULL")?;
            self.synced = true;
        }
        Ok(())
    }

    /// A transaction that holds the database's write lock from its start, had in the turn of this
    /// process; or SQLite's word that another connection held the database until `within` had
    /// passed. Its commit syncs the log.
    ///
    /// The turn is waited for half of `within` at most, and the database is then asked for without
    /// it: a process that was stopped while it had the turn, and has it still, keeps nobody from a
    /// database that is free.
    pub(super) fn begin(&mut self, within: Duration) -> rusqlite::Result<Transaction<'_>> {
        self.sync_again()?;
        self.begin_as_it_is(within)
    }

    /// [`Self::begin`], its commit syncing the log or not as the connection is set.
    fn begin_as_it_is(&mut self, within: Duration) -> rusqlite::Result<Transaction<'_>> {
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

/// A [`SharedFile`] whose commits do not sync the log ([`SharedFile::unsynced`]), for as long as this
/// stands. However it ends, by a refusal, an error or a panic, the next transaction syncs again:
/// as this is dropped, or, should that fail, before [`SharedFile::begin`] begins one.
pub(super) struct Unsynced<'a> {
    file: &'a mut SharedFile,
}

impl Unsynced<'_> {
    /// [`SharedFile::begin`], its commit not synced.
    pub(super) fn begin(&mut self, within: Duration) -> rusqlite::Result<Transaction<'_>> {
        self.file.begin_as_it_is(within)
    }
}

impl Drop for Unsynced<'_> {
    fn drop(&mut self) {
        // One that fails is asked for again, and told, by the next transaction.
        let _ = self.file.sync_again();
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
