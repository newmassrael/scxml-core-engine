// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A directory of its own for each store a scenario makes, on a file system in memory where the
//! machine has one.
//!
//! What this suite does to a server is end its process. What a process wrote is the kernel's from
//! then on, whether it was synced to a disk or not, so the server started after it reads the same
//! store wherever the file is. Only a loss of power asks what a sync reached, and no scenario makes
//! one. What a sync costs on a disk is what the disk's other users leave of it, though, and with
//! seconds to a commit the leases a scenario declares run out under a server that is well. In
//! memory a sync has nothing to wait for, and a scenario judges the server.
//!
//! The store is opened as a deployment opens it. It takes WAL mode and `synchronous=FULL` and
//! refuses a file system that does not give it both; the log's shared memory and the locks two
//! processes meet on are the kernel's, on a file system in memory as on a disk.
//!
//! What measures the disk asks for it ([`Scratch::on_disk`]).
//!
//! Each test program says on its standard error which place its stores took, and why when that is
//! the disk, so that a run that was slow is judged from its log.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Once;
use std::time::Duration;

/// Where Linux mounts the file system in memory every process may write to.
const SHARED_MEMORY: &str = "/dev/shm";

/// The least size, in KiB, a file system in memory is used at: a container is often given 64 MiB,
/// which the stores and logs of the scenarios that run at once are not promised to fit in.
const ROOM_KIB: u64 = 1024 * 1024;

/// What every directory of this suite is named by first.
const PREFIX: &str = "sce-server-suite-";

/// How old a directory in memory is before it is what a killed test left: older than any run.
const LEFT: Duration = Duration::from_secs(24 * 60 * 60);

/// A directory that holds one scenario's store, removed with everything in it when the scenario
/// ends. Named by the process and a count, so that scenarios running at once, in this process or
/// another, never share one.
pub struct Scratch(PathBuf);

impl Scratch {
    /// A directory in memory, or on the disk when the machine has no file system in memory that
    /// can be used.
    pub fn new(name: &str) -> Self {
        static SAID: Once = Once::new();
        let made = in_memory().and_then(|memory| {
            Self::made(&memory, name)
                .map_err(|error| format!("{SHARED_MEMORY} took no directory: {error}"))
        });
        match made {
            Ok(scratch) => {
                SAID.call_once(|| say(&format!("stores in memory, in {SHARED_MEMORY}")));
                scratch
            }
            Err(why) => Self::under_temporary(name, &why),
        }
    }

    /// A directory under the system's temporary directory (`TMPDIR`), for a scenario whose numbers
    /// are the disk's.
    pub fn on_disk(name: &str) -> Self {
        Self::under_temporary(name, "the scenario asked for it")
    }

    /// A directory under `place`, which the caller chose: for a measurement whose stores are larger
    /// than a temporary directory has room for.
    pub fn at(place: &Path, name: &str) -> io::Result<Self> {
        Self::made(place, name)
    }

    /// A directory under the system's temporary directory, taken for what `why` says.
    fn under_temporary(name: &str, why: &str) -> Self {
        static SAID: Once = Once::new();
        let temporary = std::env::temp_dir();
        SAID.call_once(|| {
            say(&format!(
                "stores on the disk, in {}: {why}",
                temporary.display()
            ))
        });
        Self::made(&temporary, name).expect("a scratch directory")
    }

    fn made(under: &Path, name: &str) -> io::Result<Self> {
        static MADE: AtomicU64 = AtomicU64::new(0);
        let dir = under.join(format!(
            "{PREFIX}{name}-{}-{}",
            process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    /// The store's database file in the directory: on a local file system, as WAL mode needs.
    pub fn store(&self) -> PathBuf {
        self.path().join("sessions.db")
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Say `line` on the standard error of the test program. Written to the stream itself: what a macro
/// prints in a test that passes is kept from the log.
fn say(line: &str) {
    let _ = writeln!(io::stderr(), "sce-server-suite: {line}");
}

/// The file system in memory this machine has for the suite, or why it has none.
fn in_memory() -> Result<PathBuf, String> {
    static SWEPT: Once = Once::new();
    // Only Linux lists its mounts here.
    let mounts = fs::read_to_string("/proc/self/mounts")
        .map_err(|error| format!("the mounts could not be read: {error}"))?;
    holds_the_suite(&mounts)?;
    let memory = PathBuf::from(SHARED_MEMORY);
    SWEPT.call_once(|| sweep(&memory));
    Ok(memory)
}

/// Whether `mounts`, the kernel's list of what is mounted where, has a file system in memory at
/// [`SHARED_MEMORY`] with room for the suite, or why not. One the list states no size of holds half
/// of the machine's memory.
fn holds_the_suite(mounts: &str) -> Result<(), String> {
    // The last one mounted at a place covers those before it.
    let Some((kind, options)) = mounts.lines().rev().find_map(|line| {
        let mut fields = line.split(' ').skip(1);
        let (at, kind, options) = (fields.next()?, fields.next()?, fields.next()?);
        (at == SHARED_MEMORY).then_some((kind, options))
    }) else {
        return Err(format!("nothing is mounted at {SHARED_MEMORY}"));
    };
    if kind != "tmpfs" {
        return Err(format!("{SHARED_MEMORY} is {kind}, not tmpfs"));
    }
    if !options.split(',').any(|option| option == "rw") {
        return Err(format!("{SHARED_MEMORY} cannot be written"));
    }
    let size = options
        .split(',')
        .find_map(|option| option.strip_prefix("size="));
    match size {
        None => Ok(()),
        Some(size) => {
            let kib = size
                .strip_suffix('k')
                .and_then(|kib| kib.parse::<u64>().ok());
            if kib.is_some_and(|kib| kib >= ROOM_KIB) {
                Ok(())
            } else {
                Err(format!(
                    "{SHARED_MEMORY} is of size {size}, under {ROOM_KIB}k"
                ))
            }
        }
    }
}

/// Remove from `memory` what tests that were themselves killed left there, which a machine that
/// stays up would hold in its memory for ever: a scenario that ends, by a panic too, removes its
/// own.
fn sweep(memory: &Path) {
    let Ok(entries) = fs::read_dir(memory) else {
        return;
    };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        let left = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > LEFT));
        if ours && left {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    /// Red if a scenario's store is put on a file system that is not in memory, is too small to
    /// hold it, or cannot be written, or if the log names another reason than the one it was not.
    #[test]
    fn a_store_is_kept_in_memory_only_where_there_is_room_for_it() {
        let disk = "/dev/sda1 / ext4 rw,relatime 0 0";
        let small = Err("/dev/shm is of size 65536k, under 1048576k".to_string());
        let nothing = Err("nothing is mounted at /dev/shm".to_string());
        for (mounted, used) in [
            ("tmpfs /dev/shm tmpfs rw,nosuid,nodev,inode64 0 0", Ok(())),
            ("shm /dev/shm tmpfs rw,nosuid,size=2097152k 0 0", Ok(())),
            (
                "shm /dev/shm tmpfs rw,nosuid,size=65536k 0 0",
                small.clone(),
            ),
            (
                "shm /dev/shm tmpfs rw,nosuid,size=half 0 0",
                Err("/dev/shm is of size half, under 1048576k".to_string()),
            ),
            (
                "tmpfs /dev/shm tmpfs ro,nosuid 0 0",
                Err("/dev/shm cannot be written".to_string()),
            ),
            (
                "/dev/sda2 /dev/shm ext4 rw,relatime 0 0",
                Err("/dev/shm is ext4, not tmpfs".to_string()),
            ),
            ("tmpfs /dev/shm/of-another tmpfs rw 0 0", nothing.clone()),
        ] {
            assert_eq!(
                holds_the_suite(&format!("{disk}\n{mounted}\n")),
                used,
                "{mounted}"
            );
        }
        assert_eq!(holds_the_suite(disk), nothing);
        // The later mount is the one seen.
        let covered = "tmpfs /dev/shm tmpfs rw 0 0\nshm /dev/shm tmpfs rw,size=65536k 0 0\n";
        assert_eq!(holds_the_suite(covered), small);
    }

    /// Red if a scenario leaves its directory behind, or the sweep takes the directory of a test
    /// that runs or of another program.
    #[test]
    fn a_directory_goes_with_its_scenario_and_one_left_by_a_killed_test_a_day_after() {
        let memory = Scratch::on_disk("swept");
        let aged = |name: &str, age: Duration| {
            let dir = memory.path().join(name);
            fs::create_dir(&dir).expect("a directory");
            fs::write(dir.join("sessions.db"), "x").expect("a file in it");
            fs::File::open(&dir)
                .and_then(|dir| dir.set_modified(SystemTime::now() - age))
                .expect("its age");
            dir
        };
        let left = aged("sce-server-suite-answered-7-0", LEFT * 2);
        let running = aged("sce-server-suite-answered-8-0", LEFT / 2);
        let foreign = aged("another-program", LEFT * 2);
        sweep(memory.path());
        assert!(!left.exists(), "left by a test that was killed");
        assert!(running.exists() && foreign.exists());

        let kept = memory.path().to_path_buf();
        drop(memory);
        assert!(!kept.exists());
    }
}
