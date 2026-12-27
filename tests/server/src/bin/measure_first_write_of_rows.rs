// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the first write of a session by its rows takes, and what a save beside it waits
//! (docs/adr/0249, "Accepted when", 6).
//!
//! A measurement: its numbers depend on the machine and its disk, and docs/SCE_SERVER_DEPLOY.md,
//! section 3.1, has the procedure to run it. It is a program and no test, so no run of the suite
//! pays for it; `the_measure_of_a_first_write_of_rows_runs` runs it small, for what holds on any
//! machine.
//!
//! The session is a directory as `sce:std/scim/provider.scxml` keeps one, at the bounds docs/adr/0238
//! gives its figures for (item 15): an account of 1.5 KB with its name and its subject, a group with
//! its key, and the memberships. Its rows are made beforehand, so what is measured is the store's
//! work and not the machine's. For a store in memory and on the disk, each in the clear and sealed,
//! it prints how long these take:
//!
//! * the write of the session kept whole, which a session without `tables: rows` pays for every
//!   change;
//! * the first write by rows, which gives every table whole: as a pool makes it (D10), the tables one
//!   write has no room for put in the store in pieces, in the order the store asks for, and the rest
//!   with the write that names them; the median of a piece and the longest, and that write;
//! * the longest a save of another session took meanwhile, in the same process: it waits for the
//!   piece or the write that has the store, and then for the disk to sync its own. And the longest
//!   one took afterwards with nothing beside it, for as long as the first write lasted and five
//!   seconds at most, which is what the disk alone keeps a save waiting;
//! * the write of one more membership, which puts two rows;
//! * the read of the session with its rows, which a restore begins with;
//! * letting go of every row once the session is removed, in pieces of as many rows.
//!
//! The stores on the disk are kept beside this program, where a build has its files, or where
//! `--at` says: a temporary directory may be small. The program looks at the room there first, and
//! refuses with what it needs.
//!
//! Each is measured for every size of piece it is given, so the one a pool uses
//! (`sce_rust_session_store::tables::PIECE`) can be read off for a disk.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use sce_rust_crypto::sealed::{Sealed, SealingKey, SealingKeys};
use sce_rust_session_store::tables::{IN_ONE_WRITE, PIECE};
use sce_rust_session_store::{
    Extent, SessionStore, SqliteStore, Stage, Staged, TableChange, TableRow, TableWrite, Write,
    WriteError, Written,
};
use sce_server_suite::clock::wall_ms;
use sce_server_suite::scratch::Scratch;

const USAGE: &str = "usage: measure_first_write_of_rows [--accounts COUNT] [--groups COUNT] \
                     [--memberships COUNT] [--times COUNT] [--places memory,disk] \
                     [--at DIRECTORY] [--pieces ROWS,...] [--in-one-write ROWS]
  --accounts     the accounts of the directory (16384)
  --groups       its groups (4096)
  --memberships  its memberships, each account in one group and then in the next (262144)
  --times        how often each is measured, each time over a session of its own (3)
  --places       where the stores are kept (memory,disk)
  --at           the directory of those on the disk (the one this program is in)
  --pieces       the most rows of a piece, each measured (a pool's: 1024), and of 256 bytes a row
  --in-one-write the most rows the write that names them puts (a pool's: 16384), and of 256 bytes a row";

/// The bytes a piece or a write has room for beside each row it does, as a pool's have.
const BYTES_A_ROW: usize = 256;

/// The extent of `rows` rows.
fn extent(rows: usize) -> Extent {
    Extent {
        rows,
        bytes: rows * BYTES_A_ROW,
    }
}

/// How long a lease of the measure lasts: longer than any run, so that none is lost.
const TERM_MS: u64 = 24 * 60 * 60 * 1_000;

/// What the row of an account holds, in bytes, as docs/adr/0238 counts it; and that of a group,
/// which has a display name and no more.
const ACCOUNT_BYTES: usize = 1_500;
const GROUP_BYTES: usize = 300;

/// The state beside the tables, in bytes.
const STATE_BYTES: usize = 4_096;

/// How long the saver beside the first write rests between two saves.
const BETWEEN_SAVES: Duration = Duration::from_millis(5);

/// The longest the saver goes on once the first write is made, alone.
const ALONE: Duration = Duration::from_secs(5);

/// What a row takes of the file beside its key and its value, in bytes and rounded up: its place, the
/// index it is found by, and, sealed, the header, the nonce and the tag of its record.
const BESIDE_A_ROW: usize = 256;

/// Where a store is kept.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Memory,
    Disk,
}

impl Place {
    /// A directory of its own for a store; on the disk it is under `disk`.
    fn scratch(self, disk: &Path) -> Scratch {
        match self {
            Self::Memory => Scratch::new("first-write"),
            Self::Disk => Scratch::at(disk, "first-write").expect("a directory for the store"),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Disk => "disk",
        }
    }
}

/// What the program is asked to measure.
struct Asked {
    accounts: usize,
    groups: usize,
    memberships: usize,
    times: usize,
    places: Vec<Place>,
    at: Option<PathBuf>,
    pieces: Vec<usize>,
    in_one_write: usize,
}

impl Asked {
    /// What `arguments` ask, each a name and its value; or what is wrong with them.
    fn read(arguments: &[String]) -> Result<Self, String> {
        let mut asked = Self {
            accounts: 16_384,
            groups: 4_096,
            memberships: 262_144,
            times: 3,
            places: vec![Place::Memory, Place::Disk],
            at: None,
            pieces: vec![PIECE.rows],
            in_one_write: IN_ONE_WRITE.rows,
        };
        for named in arguments.chunks(2) {
            let [name, value] = named else {
                return Err(format!("{} is given no value", named[0]));
            };
            match name.as_str() {
                "--accounts" => asked.accounts = count(value)?,
                "--groups" => asked.groups = count(value)?,
                "--memberships" => asked.memberships = count(value)?,
                "--times" => asked.times = count(value)?,
                "--at" => asked.at = Some(PathBuf::from(value)),
                "--in-one-write" => asked.in_one_write = count(value)?,
                "--pieces" => {
                    asked.pieces = value.split(',').map(count).collect::<Result<_, _>>()?;
                }
                "--places" => {
                    asked.places = value
                        .split(',')
                        .map(|place| match place {
                            "memory" => Ok(Place::Memory),
                            "disk" => Ok(Place::Disk),
                            other => Err(format!("{other} is no place a store is kept in")),
                        })
                        .collect::<Result<_, _>>()?;
                }
                other => return Err(format!("{other} is no argument of this program")),
            }
        }
        // The one membership more is of the first account and a group it is not in.
        if asked.memberships >= asked.accounts * asked.groups {
            return Err(format!(
                "{} memberships of {} accounts and {} groups leave none to add",
                asked.memberships, asked.accounts, asked.groups
            ));
        }
        Ok(asked)
    }
}

/// The directory this program is in: a build's own, on the disk it builds on.
fn beside_the_program() -> PathBuf {
    let program = std::env::current_exe().expect("the path of this program");
    program
        .parent()
        .expect("the directory of this program")
        .to_path_buf()
}

/// What a store of the measure needs at most, in bytes, for `rows` rows whose keys and values are of
/// `bytes`: what it held before beside what it is given, and a log as long as the two.
fn needed(rows: usize, bytes: usize) -> u64 {
    4 * (bytes + rows * BESIDE_A_ROW) as u64
}

/// The bytes free for this user where `directory` is, as `df` says (POSIX, `-P`), or why they are
/// not known.
fn free(directory: &Path) -> Result<u64, String> {
    let said = Command::new("df")
        .arg("-Pk")
        .arg(directory)
        .output()
        .map_err(|error| format!("df: {error}"))?;
    let said = String::from_utf8_lossy(&said.stdout).into_owned();
    // The device, the blocks, those used, those free, the share used and where it is mounted.
    let words: Vec<&str> = said.lines().last().unwrap_or("").split(' ').collect();
    let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
    words
        .iter()
        .position(|word| word.ends_with('%'))
        .and_then(|share| words[..share].last())
        .and_then(|free| free.parse::<u64>().ok())
        .map(|free| free * 1024)
        .ok_or_else(|| format!("df answered {said:?}"))
}

/// The count `text` names, which is one or more.
fn count(text: &str) -> Result<usize, String> {
    match text.trim().parse() {
        Ok(0) | Err(_) => Err(format!("{text} is no count")),
        Ok(count) => Ok(count),
    }
}

/// An id as long as one a directory draws.
fn id(kind: u8, n: usize) -> String {
    format!("{kind}0000000-0000-4000-8000-{n:012x}")
}

/// Bytes no two rows share the beginning of, and as many as asked.
fn filled(n: usize, bytes: usize) -> Vec<u8> {
    format!("{n:016x}").bytes().cycle().take(bytes).collect()
}

/// The row at `place`, whose key is `key`.
fn row(place: usize, key: String, value: Vec<u8>) -> TableRow {
    TableRow {
        key: key.into_bytes(),
        place: place as u64,
        value,
    }
}

/// The key of the membership `n` of a directory: every account in one group, each in a group of its
/// own as far as there are any, and then every account in the group after it.
fn membership(n: usize, asked: &Asked) -> String {
    let account = n % asked.accounts;
    let group = (account + n / asked.accounts) % asked.groups;
    format!("{} {}", id(2, group), id(1, account))
}

/// The tables of the directory `asked` for, by their names, each with its rows.
fn directory(asked: &Asked) -> Vec<(&'static str, Vec<TableRow>)> {
    let table = |count: usize, of: &dyn Fn(usize) -> (String, Vec<u8>)| {
        (0..count)
            .map(|n| {
                let (key, value) = of(n);
                row(n, key, value)
            })
            .collect()
    };
    vec![
        (
            "accounts",
            table(asked.accounts, &|n| (id(1, n), filled(n, ACCOUNT_BYTES))),
        ),
        (
            "groups",
            table(asked.groups, &|n| (id(2, n), filled(n, GROUP_BYTES))),
        ),
        (
            "keys",
            table(asked.groups, &|n| {
                (format!("group-{n:08}"), id(2, n).into_bytes())
            }),
        ),
        (
            "memberships",
            table(asked.memberships, &|n| (membership(n, asked), Vec::new())),
        ),
        (
            "names",
            table(asked.accounts, &|n| {
                (format!("p{n:08}@people.example"), id(1, n).into_bytes())
            }),
        ),
        (
            "subjects",
            table(asked.accounts, &|n| {
                (format!("subject-{n:08}"), id(1, n).into_bytes())
            }),
        ),
    ]
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let asked = match Asked::read(&arguments) {
        Ok(asked) => asked,
        Err(why) => {
            eprintln!("{why}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let tables = directory(&asked);
    let rows: usize = tables.iter().map(|(_, rows)| rows.len()).sum();
    let bytes: usize = tables
        .iter()
        .flat_map(|(_, rows)| rows)
        .map(|row| row.key.len() + row.value.len())
        .sum();
    println!(
        "a directory of {} accounts, {} groups and {} memberships: {rows} rows, {:.1} MB",
        asked.accounts,
        asked.groups,
        asked.memberships,
        bytes as f64 / 1e6
    );
    let disk = asked.at.clone().unwrap_or_else(beside_the_program);
    let needed = needed(rows, bytes);
    for &place in &asked.places {
        let scratch = place.scratch(&disk);
        match free(scratch.path()) {
            Ok(free) if free < needed => {
                eprintln!(
                    "{} has {:.0} MB free, and a store of this measure needs {:.0} MB: name another \
                     directory with --at, or fewer rows",
                    scratch.path().display(),
                    free as f64 / 1e6,
                    needed as f64 / 1e6
                );
                return ExitCode::FAILURE;
            }
            Ok(_) => {}
            Err(why) => eprintln!("the room for the stores is not known: {why}"),
        }
    }
    println!(
        "in ms, the median of {}; the longest piece, write that names them, save beside and save \
         alone, and the saves that failed",
        asked.times
    );
    println!(
        "{:<6}  {:<6}  {:>6}  {:>9}  {:>11}  {:>9}  {:>9}  {:>9}  {:>11}  {:>6}  {:>10}  {:>9}  \
         {:>9}  {:>9}",
        "place",
        "store",
        "rows",
        "whole",
        "first write",
        "a piece",
        "longest",
        "naming",
        "save beside",
        "failed",
        "save alone",
        "two rows",
        "read",
        "let go"
    );
    for &place in &asked.places {
        for sealed in [false, true] {
            for &piece in &asked.pieces {
                let scratch = place.scratch(&disk);
                let file = SqliteStore::open(scratch.store()).expect("the reference store");
                let store: Box<dyn SessionStore> = if sealed {
                    Box::new(Sealed::new(file, keys()))
                } else {
                    Box::new(file)
                };
                let measured = measure(store.as_ref(), &asked, extent(piece), &tables, bytes);
                println!(
                    "{:<6}  {:<6}  {:>6}  {:>9.3}  {:>11.3}  {:>9.3}  {:>9.3}  {:>9.3}  {:>11.3}  \
                     {:>6}  {:>10.3}  {:>9.3}  {:>9.3}  {:>9.3}",
                    place.name(),
                    if sealed { "sealed" } else { "clear" },
                    piece,
                    measured.whole,
                    measured.first,
                    measured.piece,
                    measured.longest_piece,
                    measured.naming,
                    measured.beside,
                    measured.failed,
                    measured.alone,
                    measured.two_rows,
                    measured.read,
                    measured.let_go
                );
            }
        }
    }
    ExitCode::SUCCESS
}

/// The keys of a store of the measure, which nothing else is sealed under.
fn keys() -> SealingKeys {
    const ID: &str = "sealing:000102030405060708090a0b0c0d0e0f";
    SealingKeys::new(
        [1; 32],
        ID,
        [(ID.to_string(), SealingKey::new([2; 32], [3; 32]))],
    )
    .expect("the active key is the key held")
}

/// What was measured of one store, in milliseconds: medians, but for the longest piece, the write
/// that names the pieces and a save beside the first write and alone, each the longest there was.
struct Measured {
    whole: f64,
    first: f64,
    piece: f64,
    longest_piece: f64,
    naming: f64,
    beside: f64,
    failed: usize,
    alone: f64,
    two_rows: f64,
    read: f64,
    let_go: f64,
}

/// A session as the process that runs it holds it: its key, the fence of its lease, the version of
/// its last write and what binds its rows.
struct Held<'a> {
    key: &'a str,
    fence: u64,
    version: u64,
    bound: &'a [u8],
}

/// A first write by rows: what it was answered, and how long each piece took and the write that
/// names them.
struct FirstWrite {
    written: Written,
    pieces: Vec<Duration>,
    naming: Duration,
}

/// The first write of `session` by its rows, as a pool makes it: `state`, and every row of
/// `tables`, those of a table `in_one_write` has no room left for in pieces of `piece`, in the order
/// the store asks for.
fn first_write(
    store: &dyn SessionStore,
    session: &Held<'_>,
    state: &[u8],
    mut tables: Vec<(&'static str, Vec<TableRow>)>,
    in_one_write: Extent,
    piece: Extent,
) -> Result<FirstWrite, WriteError> {
    let (mut room, mut took) = (in_one_write, Vec::new());
    let mut staged: Vec<Option<Staged>> = Vec::with_capacity(tables.len());
    for (table, rows) in &mut tables {
        let mut last: Option<Staged> = None;
        match room.less(Extent::of(rows)) {
            Some(less) => room = less,
            None => {
                store.arrange(session.key, table, rows);
                for rows in piece.pieces(rows) {
                    let started = Instant::now();
                    last = Some(store.stage(
                        session.key,
                        &Stage {
                            fence: session.fence,
                            table,
                            number: last.as_ref().map(|last| last.number),
                            rows,
                            bound: last.as_ref().map_or(&[], |last| &last.bound),
                        },
                    )?);
                    took.push(started.elapsed());
                }
            }
        }
        staged.push(last);
    }
    let named: Vec<TableWrite<'_>> = tables
        .iter()
        .zip(&staged)
        .map(|((table, rows), staged)| TableWrite {
            table,
            rows: rows.len() as u64,
            change: match staged {
                Some(staged) => TableChange::Staged {
                    number: staged.number,
                    bound: &staged.bound,
                },
                None => TableChange::Whole { rows },
            },
        })
        .collect();
    let started = Instant::now();
    let written = store.write(
        session.key,
        &Write {
            tables: &named,
            bound: session.bound,
            ..Write::put(state, None, session.version, session.fence)
        },
    )?;
    Ok(FirstWrite {
        written,
        pieces: took,
        naming: started.elapsed(),
    })
}

/// Measure `store`, which holds nothing, with the directory `tables` are, whose rows are of `bytes`,
/// in pieces of `piece`.
fn measure(
    store: &dyn SessionStore,
    asked: &Asked,
    piece: Extent,
    tables: &[(&'static str, Vec<TableRow>)],
    bytes: usize,
) -> Measured {
    let everything = filled(0, STATE_BYTES + bytes);
    let state = filled(0, STATE_BYTES);
    let group = [row(0, id(2, 0), filled(1, GROUP_BYTES))];
    let member = [row(
        asked.memberships,
        membership(asked.memberships, asked),
        Vec::new(),
    )];
    let two_rows = [
        TableWrite {
            table: "groups",
            rows: asked.groups as u64,
            change: TableChange::Moved {
                removed: &[],
                put: &group,
            },
        },
        TableWrite {
            table: "memberships",
            rows: asked.memberships as u64 + 1,
            change: TableChange::Moved {
                removed: &[],
                put: &member,
            },
        },
    ];

    let (mut wholes, mut firsts, mut pieces) = (Vec::new(), Vec::new(), Vec::new());
    let (mut seconds, mut reads, mut lets_go) = (Vec::new(), Vec::new(), Vec::new());
    let (mut naming, mut beside, mut alone) = (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut failed = 0;
    for time in 0..asked.times {
        // The session as it was before its deployment was given the key, and the change of its form.
        let key = format!("directory-{time}");
        let fence = store
            .acquire(&key, "measured", TERM_MS, wall_ms())
            .expect("a key nobody holds")
            .fence;
        let started = Instant::now();
        let kept = store
            .write(&key, &Write::put(&everything, None, 0, fence))
            .expect("the session kept whole");
        wholes.push(started.elapsed());

        // A pool is given the rows by its machine, and has them for itself.
        let given = tables.to_vec();
        let ended = AtomicBool::new(false);
        let (first, saves) = thread::scope(|scope| {
            let saver = scope.spawn(|| save_beside(store, &format!("beside-{time}"), &ended));
            let started = Instant::now();
            let session = Held {
                key: &key,
                fence,
                version: kept.version,
                bound: &kept.bound,
            };
            let in_one_write = extent(asked.in_one_write);
            let written = first_write(store, &session, &state, given, in_one_write, piece);
            firsts.push(started.elapsed());
            ended.store(true, Ordering::SeqCst);
            (written, saver.join().expect("the saver"))
        });
        let FirstWrite {
            written: first,
            pieces: took,
            naming: named,
        } = first.expect("the first write by rows");
        pieces.extend(took);
        naming = naming.max(named);
        beside = beside.max(saves.beside);
        alone = alone.max(saves.alone);
        failed += saves.failed;

        let started = Instant::now();
        let second = store
            .write(
                &key,
                &Write {
                    tables: &two_rows,
                    bound: &first.bound,
                    ..Write::put(&state, None, first.version, fence)
                },
            )
            .expect("the write of two rows");
        seconds.push(started.elapsed());

        let started = Instant::now();
        let loaded = store
            .load(&key)
            .expect("a read of the session")
            .expect("the session that was kept");
        reads.push(started.elapsed());
        assert_eq!(loaded.stored.version, second.version);
        let held: usize = loaded.tables.iter().map(|table| table.rows.len()).sum();
        let kept: usize = tables.iter().map(|(_, rows)| rows.len()).sum();
        assert_eq!(held, kept + 1, "every row is read back, and the one added");

        store
            .write(&key, &Write::delete(second.version, fence))
            .expect("the session removed");
        let started = Instant::now();
        while store
            .let_go(wall_ms(), piece.rows)
            .expect("a piece of its rows deleted")
        {}
        lets_go.push(started.elapsed());
        store.release(&key, fence).expect("the lease given back");
    }
    Measured {
        whole: median(&mut wholes),
        first: median(&mut firsts),
        piece: median(&mut pieces),
        longest_piece: pieces.last().map_or(0.0, |took| milliseconds(*took)),
        naming: milliseconds(naming),
        beside: milliseconds(beside),
        failed,
        alone: milliseconds(alone),
        two_rows: median(&mut seconds),
        read: median(&mut reads),
        let_go: median(&mut lets_go),
    }
}

/// The longest of the saves beside a first write and of those after it, and how many failed.
struct Saves {
    beside: Duration,
    alone: Duration,
    failed: usize,
}

/// Save the session `key` until `ended` is said, at least once, with a rest after each; and then for
/// as long again, [`ALONE`] at most and once at least, with nothing beside it.
fn save_beside(store: &dyn SessionStore, key: &str, ended: &AtomicBool) -> Saves {
    let state = filled(1, STATE_BYTES);
    let lease = store.acquire(key, "beside", TERM_MS, wall_ms());
    let mut saves = Saves {
        beside: Duration::ZERO,
        alone: Duration::ZERO,
        failed: 0,
    };
    // A lease is a write as well, and the first write may already hold the store.
    let Ok(lease) = lease else {
        saves.failed = 1;
        return saves;
    };
    let mut version = 0;
    let mut save = |failed: &mut usize| {
        let started = Instant::now();
        match store.write(key, &Write::put(&state, None, version, lease.fence)) {
            Ok(written) => version = written.version,
            Err(_) => *failed += 1,
        }
        started.elapsed()
    };
    let began = Instant::now();
    loop {
        saves.beside = saves.beside.max(save(&mut saves.failed));
        if ended.load(Ordering::SeqCst) {
            break;
        }
        thread::sleep(BETWEEN_SAVES);
    }
    let until = Instant::now() + began.elapsed().min(ALONE);
    loop {
        saves.alone = saves.alone.max(save(&mut saves.failed));
        if Instant::now() >= until {
            return saves;
        }
        thread::sleep(BETWEEN_SAVES);
    }
}

fn milliseconds(took: Duration) -> f64 {
    took.as_secs_f64() * 1_000.0
}

/// The median of `took`, which it sorts, in milliseconds; zero where nothing was made in pieces.
fn median(took: &mut [Duration]) -> f64 {
    took.sort_unstable();
    took.get(took.len().saturating_sub(1) / 2)
        .map_or(0.0, |took| milliseconds(*took))
}
