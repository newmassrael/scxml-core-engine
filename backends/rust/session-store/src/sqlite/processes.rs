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

use std::cell::Cell;
use std::error::Error;
use std::ffi::c_int;
use std::fs::{self, OpenOptions};
use std::io;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::hooks::Wal;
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

/// How many pages the log has when it is written back into the database, and by how many it grew when
/// that is tried again after a reader kept it from being whole: what SQLite takes for a log it writes
/// back by itself, 4 MB with the pages of a store.
pub(super) const WRITTEN_BACK_AT: u32 = 1_000;

/// The file of a store as its processes write it: the connection this one writes by, and the file
/// beside the database that they take turns by.
pub(super) struct SharedFile {
    pub(super) database: Connection,
    /// Nothing is written to its file: a transaction on it is a lock, and is rolled back.
    turns: Connection,
    /// What the log is written back by, while a transaction of `database` holds the write lock
    /// ([`Self::write_back`]). It commits nothing.
    pub(super) writes_back: Connection,
    pub(super) log: Log,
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
        // The log is written back in one place, under the write lock, and by no connection itself:
        // SQLite's own would come after the commit, when another process may already write.
        database.wal_hook(Some(note_the_log));
        // A connection of its own, since SQLite writes no log back on one that has a transaction.
        let writes_back = reading_only(&named)?;
        Ok(Self {
            database,
            turns,
            writes_back,
            log: Log::default(),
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
    ///
    /// A log that is due is written back first ([`Self::write_back`]), which `within` does not count:
    /// it is no wait for another.
    pub(super) fn begin(&mut self, within: Duration) -> rusqlite::Result<WriteTransaction<'_>> {
        self.sync_again()?;
        self.begin_as_it_is(within)
    }

    /// [`Self::begin`], its commit syncing the log or not as the connection is set.
    fn begin_as_it_is(&mut self, within: Duration) -> rusqlite::Result<WriteTransaction<'_>> {
        let asked = Instant::now();
        // Let go of as this returns, whether the database was had or not.
        let _turn = match locked(&self.turns, asked + within / 2) {
            Ok(turn) => Some(turn),
            Err(error) if is_held(&error) => None,
            Err(error) => return Err(error),
        };
        let mut transaction = locked(&self.database, asked + within)?;
        let mut copied_whole = None;
        if self.log.is_due() {
            let began = Instant::now();
            copied_whole = self.write_back(&transaction);
            if copied_whole.is_some() {
                // This transaction reads the log, as every one does that began before all of it was
                // in the database, and only one that does not starts it again from its beginning.
                transaction.rollback()?;
                transaction = locked(&self.database, asked + within + began.elapsed())?;
            }
        }
        Ok(WriteTransaction {
            transaction,
            log: &self.log,
            copied_whole,
        })
    }

    /// Write the log back into the database while `_held` has the write lock (docs/adr/0248, D8), and
    /// how many pages it had, if all of them were copied: a reader keeps those it does not see yet
    /// from being. One that failed left the log as it was, and is made again as one a reader stopped.
    ///
    /// Nobody starts the log again meanwhile, which takes the write lock. SQLite before 3.51.3 loses
    /// a commit where another connection does so at the moment a pass begins.
    fn write_back(&self, _held: &Transaction<'_>) -> Option<u32> {
        // It answers whether another connection was at it, the pages of the log, and how many of
        // them are copied: less than none where it could not ask.
        let told = self
            .writes_back
            .query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |row| {
                Ok((row.get(1)?, row.get(2)?))
            });
        let (pages, copied): (i64, i64) = told.unwrap_or((-1, -1));
        let pages = u32::try_from(pages).ok();
        let copied_whole = pages.filter(|pages| i64::from(*pages) == copied);
        self.log.written_back(pages, copied_whole.is_some());
        copied_whole
    }
}

/// The log as this process knows it, by its own commits: when it is to be written back.
/// `docs/formal/LogWriteBack.tla` is the model of it.
pub(super) struct Log {
    /// How many pages it had at the last commit, or when it was last written back; none once all of
    /// them were copied, after which it starts again.
    pub(super) pages: Cell<u32>,
    /// How many it has when it is to be written back.
    pub(super) due: Cell<u32>,
}

impl Default for Log {
    fn default() -> Self {
        Self {
            pages: Cell::new(0),
            due: Cell::new(WRITTEN_BACK_AT),
        }
    }
}

impl Log {
    fn is_due(&self) -> bool {
        self.pages.get() >= self.due.get()
    }

    /// It was written back, all of it or not, when it had `pages`, if that is known.
    fn written_back(&self, pages: Option<u32>, whole: bool) {
        if whole {
            self.pages.set(0);
            self.due.set(WRITTEN_BACK_AT);
        } else {
            let pages = pages.unwrap_or(self.pages.get());
            self.pages.set(pages);
            self.due.set(pages.saturating_add(WRITTEN_BACK_AT));
        }
    }

    /// A commit left it with `pages`; `copied_whole` is how many it had when it was written back for
    /// that commit's transaction, if it was, and all of it.
    fn committed(&self, pages: u32, copied_whole: Option<u32>) {
        if copied_whole.is_some_and(|had| pages > had) {
            // A reader is in it still, so it did not start again though all of it was copied, and
            // to write back the few pages of each commit would not let it either.
            self.due.set(pages.saturating_add(WRITTEN_BACK_AT));
        } else if pages <= self.pages.get() {
            // A commit adds a page at least, so the log started again since.
            self.due.set(WRITTEN_BACK_AT);
        }
        self.pages.set(pages);
    }
}

thread_local! {
    /// How many pages the last commit of this thread left in its log, which SQLite tells while it
    /// makes the commit; 0 for one that wrote none.
    static LOGGED: Cell<u32> = const { Cell::new(0) };
}

/// What SQLite calls with the pages of the log as a commit is made. It takes a function and no
/// closure, so what it was told is read back by the thread that commits.
fn note_the_log(_: &Wal, pages: c_int) -> rusqlite::Result<()> {
    LOGGED.set(u32::try_from(pages).unwrap_or(0));
    Ok(())
}

/// A connection to the database `named` that writes no page of its own and no log back by itself.
pub(super) fn reading_only(named: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(named)?;
    connection.pragma_update(None, "query_only", "ON")?;
    connection.pragma_update_and_check(None, "wal_autocheckpoint", 0, |_| Ok(()))?;
    Ok(connection)
}

/// A transaction that holds the database's write lock from its start ([`SharedFile::begin`]). It is
/// rolled back where it is dropped.
pub(super) struct WriteTransaction<'a> {
    transaction: Transaction<'a>,
    log: &'a Log,
    /// How many pages the log had when all of it was written back for this transaction, if it was.
    copied_whole: Option<u32>,
}

impl WriteTransaction<'_> {
    /// Keep what was written, and note what the log has become.
    pub(super) fn commit(self) -> rusqlite::Result<()> {
        LOGGED.set(0);
        self.transaction.commit()?;
        let pages = LOGGED.get();
        if pages > 0 {
            self.log.committed(pages, self.copied_whole);
        }
        Ok(())
    }
}

impl<'a> Deref for WriteTransaction<'a> {
    type Target = Transaction<'a>;

    fn deref(&self) -> &Transaction<'a> {
        &self.transaction
    }
}

impl<'a> DerefMut for WriteTransaction<'a> {
    fn deref_mut(&mut self) -> &mut Transaction<'a> {
        &mut self.transaction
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
    pub(super) fn begin(&mut self, within: Duration) -> rusqlite::Result<WriteTransaction<'_>> {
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
