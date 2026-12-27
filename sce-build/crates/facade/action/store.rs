// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The two tables of an action cache (ADR 0097, section 3): the action cache,
//! from an action key to the [`ActionResult`] it produced, and the
//! content-addressed store, from a digest to the bytes it names.
//!
//! [`ContentStore`] is the interface both the local store and the fleet's
//! REAPI cache answer, so a caller does not know which one holds an entry.
//! [`LocalStore`] is the local one: a directory of the user's cache, shared by
//! every checkout and worktree of the machine. `RemoteStore`, with the
//! `remote-cache` feature, is the fleet's: a REAPI client of a site's
//! instance, read only on a workstation.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use prost::Message;

use super::reapi::{ActionResult, Digest};

#[cfg(feature = "remote-cache")]
mod remote;
#[cfg(feature = "remote-cache")]
pub use remote::{RemoteStore, ENDPOINT_VARIABLE, INSTANCE_VARIABLE};

/// What an action cache and its content store answer, to every action of a tree
/// that runs beside the others (`super::jobs`): so each may be called from
/// several threads at once, and a caller that finds an entry finds a whole one.
pub trait ContentStore: Sync {
    /// The digests of `digests` the store does not hold.
    fn find_missing(&self, digests: &[Digest]) -> io::Result<Vec<Digest>>;
    /// The bytes `digest` names, checked against it, or `None` when the store
    /// does not hold them.
    fn read_blob(&self, digest: &Digest) -> io::Result<Option<Vec<u8>>>;
    /// Store `bytes` and return their digest.
    fn write_blob(&self, bytes: &[u8]) -> io::Result<Digest>;
    /// The result recorded for the action whose key is `action`.
    fn action_result(&self, action: &Digest) -> io::Result<Option<ActionResult>>;
    /// Record `result` for `action`. Every blob it names must be stored
    /// first: an entry whose outputs are missing is a miss to every reader.
    fn record_action_result(&self, action: &Digest, result: &ActionResult) -> io::Result<()>;
}

/// The first line of a `CACHEDIR.TAG` file, by the Cache Directory Tagging
/// Specification (<https://bford.info/cachedir/>), the file cargo writes into
/// `target/`.
pub const CACHEDIR_TAG_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// The local action cache: `<root>/cas/<hash>` for blobs and
/// `<root>/results/<hash>` for encoded results, each fanned out under the
/// hash's first two characters.
///
/// Nothing is forced to the disk, so a crash of the machine may leave a name
/// over bytes that are not the ones written, and every reader judges them. A
/// blob's name is the digest of its bytes. A result is named by its action, and
/// none of its bytes would say so (no byte at all decodes as the result of an
/// action that wrote no file), so it is stored behind the digest of them
/// ([`sealed`]). What is not whole is taken for absent, and its action runs
/// again.
///
/// Results stood in `<root>/ac` without a digest. The table has another name
/// because the checkouts of a machine share the store and not all of them hold
/// one generator: neither reads what the other wrote.
///
/// Every version of the generator and of a document adds entries and none
/// takes one away, so the store is held to a size ([`BOUND`]): the write of a
/// result, at most once in [`SWEPT_EVERY`], removes the entries used longest ago
/// until the rest is within it. An entry is used when it is written and when it
/// is found, and the date of its file says when. The files are judged one by
/// one, a blob apart from the result that names it, since a result whose blob
/// is gone is a miss to its reader, who runs the action again. One used within
/// [`IN_USE`] is kept whatever the size, so that no run loses what it is
/// between finding and reading, or between writing and naming.
///
/// The root carries a `CACHEDIR.TAG`, written with the first entry: every
/// file under it can be produced again, and a reader that walks the user's
/// home tells a cache from state by that file alone. bx is such a reader: it
/// records what a unit read and wrote outside its copy, and a run that adds
/// entries here wrote nothing the next run depends on.
pub struct LocalStore {
    root: PathBuf,
    /// The size its writes hold it to: [`BOUND`].
    bound: u64,
}

/// The most bytes of entries the local store keeps, those in use aside: some
/// versions of every generated tree of this repository. Past it the oldest is
/// what another run of the generator writes again.
pub const BOUND: u64 = 2 * 1024 * 1024 * 1024;

/// How often the store is held to its bound: a sweep reads the date and the
/// size of every entry, which no single run should pay for.
pub const SWEPT_EVERY: Duration = Duration::from_secs(60 * 60);

/// How long after its last use an entry is taken to be in a run's hands.
pub const IN_USE: Duration = Duration::from_secs(60 * 60);

/// How old the date of an entry has to be for a use to renew it: far below
/// [`IN_USE`], and long enough that a run which finds a thousand entries it
/// found a minute ago writes no date again.
const DATED_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);

/// The file whose date says when the store was last swept.
const SWEPT: &str = "swept";

/// What a sweep of the store left and took ([`LocalStore::keep_within`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    /// The bytes of the entries the store holds.
    pub kept: u64,
    /// The bytes of the entries it removed.
    pub removed: u64,
}

/// An entry as a sweep judges it.
struct Entry {
    used: SystemTime,
    bytes: u64,
    path: PathBuf,
}

impl LocalStore {
    /// A store rooted at `root`, created on first write.
    pub fn at(root: impl Into<PathBuf>) -> LocalStore {
        LocalStore {
            root: root.into(),
            bound: BOUND,
        }
    }

    /// Remove the entries used longest ago until the rest is at most `bound`
    /// bytes, keeping each one used within [`IN_USE`] of `now`.
    ///
    /// The entries are the files of every table, one that this generator does
    /// not read among them, and the staged file of a writer that died. An
    /// entry another process removes, replaces or holds open meanwhile is
    /// passed over: its next sweep judges it.
    pub fn keep_within(&self, bound: u64, now: SystemTime) -> io::Result<Swept> {
        let mut entries = Vec::new();
        for table in Self::members(&self.root)? {
            // The tag and the date of the last sweep are files of the root.
            if table.is_dir() {
                for dir in Self::members(&table)? {
                    for path in Self::members(&dir)? {
                        let Ok(meta) = fs::metadata(&path) else {
                            continue;
                        };
                        entries.push(Entry {
                            used: meta.modified()?,
                            bytes: meta.len(),
                            path,
                        });
                    }
                }
            }
        }
        entries.sort_by_key(|entry| entry.used);
        let mut swept = Swept {
            kept: entries.iter().map(|entry| entry.bytes).sum(),
            removed: 0,
        };
        for entry in entries {
            // One dated after `now` was written by a run beside this one.
            let idle = now
                .duration_since(entry.used)
                .is_ok_and(|age| age >= IN_USE);
            if swept.kept <= bound || !idle {
                break;
            }
            if fs::remove_file(&entry.path).is_ok() {
                swept.kept -= entry.bytes;
                swept.removed += entry.bytes;
            }
        }
        Ok(swept)
    }

    /// The paths directly in `dir`; none where it is no directory any more.
    fn members(dir: &Path) -> io::Result<Vec<PathBuf>> {
        match fs::read_dir(dir) {
            Ok(entries) => entries.map(|entry| Ok(entry?.path())).collect(),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                Ok(Vec::new())
            }
            Err(e) => Err(e),
        }
    }

    /// Hold the store to its bound unless a run did within [`SWEPT_EVERY`]. The
    /// date is written before the sweep, so that of the runs that write at once
    /// one sweeps.
    fn sweep_when_due(&self) -> io::Result<()> {
        let now = SystemTime::now();
        let dated = self.root.join(SWEPT);
        let recent = fs::metadata(&dated)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| !now.duration_since(at).is_ok_and(|age| age >= SWEPT_EVERY));
        if recent {
            return Ok(());
        }
        Self::write_atomically(&dated, b"")?;
        self.keep_within(self.bound, now).map(|_| ())
    }

    /// Say that the entry at `path` was used now, unless its date says so
    /// nearly. A store that cannot be written to is read all the same, so a
    /// date that cannot be set is no error: the entry is swept sooner than its
    /// use deserves, and made again.
    fn used(path: &Path) {
        let old = fs::metadata(path)
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age >= DATED_AGAIN_AFTER));
        if old {
            let _ = fs::File::options()
                .append(true)
                .open(path)
                .and_then(|file| file.set_modified(SystemTime::now()));
        }
    }

    /// The machine's store: `$SCE_ACTION_CACHE` when it is set, else
    /// `$XDG_CACHE_HOME/sce/actions`, else `$HOME/.cache/sce/actions`.
    /// `None` when none of the three is set, which is a machine with no
    /// cache directory to share.
    pub fn for_this_machine() -> Option<LocalStore> {
        let from = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        if let Some(dir) = from("SCE_ACTION_CACHE") {
            return Some(LocalStore::at(PathBuf::from(dir)));
        }
        if let Some(dir) = from("XDG_CACHE_HOME") {
            return Some(LocalStore::at(PathBuf::from(dir).join("sce/actions")));
        }
        from("HOME").map(|home| LocalStore::at(PathBuf::from(home).join(".cache/sce/actions")))
    }

    /// The directory this store keeps its tables in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, table: &str, digest: &Digest) -> io::Result<PathBuf> {
        if !digest.is_well_formed() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{digest} is not a SHA-256 digest"),
            ));
        }
        Ok(self
            .root
            .join(table)
            .join(&digest.hash[..2])
            .join(&digest.hash))
    }

    /// Write an entry of a table, tagging the root as a cache first.
    fn write_entry(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.tag_as_cache()?;
        Self::write_atomically(path, bytes)
    }

    /// Put the `CACHEDIR.TAG` at the root unless one is there that says so.
    fn tag_as_cache(&self) -> io::Result<()> {
        let tag = self.root.join("CACHEDIR.TAG");
        if Self::read(&tag)?.is_some_and(|t| t.starts_with(CACHEDIR_TAG_SIGNATURE.as_bytes())) {
            return Ok(());
        }
        Self::write_atomically(
            &tag,
            format!(
                "{CACHEDIR_TAG_SIGNATURE}\n\
                 # The action cache of sce-build (docs/adr/0097, section 3).\n\
                 # Regenerable: every entry is produced again by the action it records.\n"
            )
            .as_bytes(),
        )
    }

    /// Write `bytes` to `path` so that a reader sees either no file or the
    /// whole one: into a file beside it that no other writer names (this
    /// process's id and a counter of its writes), then renamed over it. It does
    /// not wait for the disk, so after a crash of the machine the file may hold
    /// other bytes.
    fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
        static WRITES: AtomicU64 = AtomicU64::new(0);
        let dir = path.parent().expect("a store path has a parent");
        fs::create_dir_all(dir)?;
        let staged = dir.join(format!(
            ".{}.{}.{}.partial",
            path.file_name()
                .and_then(|n| n.to_str())
                .expect("a store file is named in UTF-8"),
            std::process::id(),
            WRITES.fetch_add(1, Ordering::Relaxed)
        ));
        let written = (|| {
            let mut file = fs::File::create(&staged)?;
            file.write_all(bytes)?;
            fs::rename(&staged, path)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&staged);
        }
        written
    }

    /// Remove a file that is not what its name says. Another that met it too
    /// may have been first.
    fn forget(path: &Path) -> io::Result<()> {
        match fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            Ok(()) | Err(_) => Ok(()),
        }
    }

    fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
        match fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl ContentStore for LocalStore {
    fn find_missing(&self, digests: &[Digest]) -> io::Result<Vec<Digest>> {
        let mut missing = Vec::new();
        for digest in digests {
            let path = self.path("cas", digest)?;
            let held = match fs::metadata(&path) {
                Ok(meta) => i64::try_from(meta.len()).ok() == Some(digest.size_bytes),
                Err(e) if e.kind() == io::ErrorKind::NotFound => false,
                Err(e) => return Err(e),
            };
            if held {
                Self::used(&path);
            } else {
                missing.push(digest.clone());
            }
        }
        Ok(missing)
    }

    fn read_blob(&self, digest: &Digest) -> io::Result<Option<Vec<u8>>> {
        let path = self.path("cas", digest)?;
        let Some(bytes) = Self::read(&path)? else {
            return Ok(None);
        };
        // A blob is only ever what its name says. A file that is not (a
        // write cut short by a crash of the machine, a disk error) is
        // removed and reported as absent, so the caller produces it again
        // instead of building from wrong bytes.
        if Digest::of(&bytes) != *digest {
            Self::forget(&path)?;
            return Ok(None);
        }
        Self::used(&path);
        Ok(Some(bytes))
    }

    fn write_blob(&self, bytes: &[u8]) -> io::Result<Digest> {
        let digest = Digest::of(bytes);
        let path = self.path("cas", &digest)?;
        // A file under the blob's name that holds other bytes (see
        // `read_blob`) is written over: left there, it would be named by the
        // result of the action that stores the blob now.
        if Self::read(&path)?.as_deref() == Some(bytes) {
            Self::used(&path);
        } else {
            self.write_entry(&path, bytes)?;
        }
        Ok(digest)
    }

    fn action_result(&self, action: &Digest) -> io::Result<Option<ActionResult>> {
        let path = self.path("results", action)?;
        let Some(entry) = Self::read(&path)? else {
            return Ok(None);
        };
        match unsealed(&entry).map(ActionResult::decode) {
            Some(Ok(result)) => {
                Self::used(&path);
                Ok(Some(result))
            }
            Some(Err(_)) | None => {
                Self::forget(&path)?;
                Ok(None)
            }
        }
    }

    fn record_action_result(&self, action: &Digest, result: &ActionResult) -> io::Result<()> {
        let named: Vec<Digest> = result
            .output_files
            .iter()
            .filter_map(|f| f.digest.clone())
            .chain(result.stdout_digest.clone())
            .chain(result.stderr_digest.clone())
            .collect();
        let missing = self.find_missing(&named)?;
        if !missing.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "the result of action {action} names {} blob(s) the store does not hold, \
                     the first {}",
                    missing.len(),
                    missing[0]
                ),
            ));
        }
        self.write_entry(
            &self.path("results", action)?,
            &sealed(&result.encode_to_vec()),
        )?;
        self.sweep_when_due()
    }
}

/// `result`, the bytes of an encoded result, behind the digest of them: a
/// line of its own, which tells a reader whether it has them all.
fn sealed(result: &[u8]) -> Vec<u8> {
    let mut entry = seal_of(result).into_bytes();
    entry.extend_from_slice(result);
    entry
}

/// The result's bytes in `entry`, or `None` where they are not the ones the
/// line before them names.
fn unsealed(entry: &[u8]) -> Option<&[u8]> {
    let end = entry.iter().position(|byte| *byte == b'\n')?;
    let (seal, result) = entry.split_at(end + 1);
    (seal == seal_of(result).as_bytes()).then_some(result)
}

/// The line [`sealed`] writes before `result`.
fn seal_of(result: &[u8]) -> String {
    format!("{}\n", Digest::of(result).hash)
}

#[cfg(test)]
mod tests {
    use super::super::reapi::OutputFile;
    use super::*;

    #[test]
    fn a_blob_written_is_read_back_by_its_digest() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let digest = store.write_blob(b"generated").unwrap();
        assert_eq!(digest, Digest::of(b"generated"));
        assert_eq!(
            store.read_blob(&digest).unwrap().as_deref(),
            Some(&b"generated"[..])
        );
        assert!(store.find_missing(&[digest]).unwrap().is_empty());
    }

    /// A blob whose bytes are not what its name says is never handed out.
    #[test]
    fn a_blob_that_no_longer_matches_its_digest_is_absent() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let digest = store.write_blob(b"generated").unwrap();
        let path = store.path("cas", &digest).unwrap();
        fs::write(&path, b"generatee").unwrap();
        assert_eq!(store.read_blob(&digest).unwrap(), None);
        assert!(!path.exists(), "the wrong bytes were left in the store");
    }

    /// What a crash of the machine leaves of a blob no write waited for: no
    /// byte, some of them, or as many as there were and others.
    const TORN: [&[u8]; 3] = [b"", b"gene", b"\0\0\0\0\0\0\0\0\0"];

    /// A torn blob is a miss once and no longer: it is written again, and the
    /// next read finds it.
    #[test]
    fn a_torn_blob_is_a_miss_and_is_found_once_written_again() {
        for torn in TORN {
            let dir = tempfile::tempdir().unwrap();
            let store = LocalStore::at(dir.path());
            let digest = store.write_blob(b"generated").unwrap();
            fs::write(store.path("cas", &digest).unwrap(), torn).unwrap();
            assert_eq!(store.read_blob(&digest).unwrap(), None, "{torn:?}");
            assert_eq!(store.write_blob(b"generated").unwrap(), digest);
            assert_eq!(
                store.read_blob(&digest).unwrap().as_deref(),
                Some(&b"generated"[..]),
                "{torn:?}"
            );
        }
    }

    /// The same where no read met the torn blob first: the action that stores
    /// the blob anew writes over it, and its result names a blob the store
    /// holds.
    #[test]
    fn a_write_replaces_a_torn_blob_no_read_has_met() {
        for torn in TORN {
            let dir = tempfile::tempdir().unwrap();
            let store = LocalStore::at(dir.path());
            let digest = store.write_blob(b"generated").unwrap();
            fs::write(store.path("cas", &digest).unwrap(), torn).unwrap();
            assert_eq!(store.write_blob(b"generated").unwrap(), digest);
            assert!(
                store
                    .find_missing(std::slice::from_ref(&digest))
                    .unwrap()
                    .is_empty(),
                "{torn:?}"
            );
            assert_eq!(
                store.read_blob(&digest).unwrap().as_deref(),
                Some(&b"generated"[..]),
                "{torn:?}"
            );
        }
    }

    /// The order the trait requires: outputs first, then the entry. An entry
    /// recorded over missing blobs would be a hit no reader can use.
    #[test]
    fn a_result_naming_a_missing_blob_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let action = Digest::of(b"action");
        let result = ActionResult {
            output_files: vec![OutputFile {
                path: "out/a.rs".into(),
                digest: Some(Digest::of(b"never stored")),
                is_executable: false,
            }],
            ..ActionResult::default()
        };
        assert!(store.record_action_result(&action, &result).is_err());
        assert_eq!(store.action_result(&action).unwrap(), None);

        store.write_blob(b"never stored").unwrap();
        store.record_action_result(&action, &result).unwrap();
        assert_eq!(store.action_result(&action).unwrap(), Some(result));
    }

    /// A torn result is a miss, and one recorded again is found: cut short
    /// anywhere, or as long as it was with other bytes. The result here wrote
    /// no file and says so only by its status, so all of its bytes gone, or its
    /// seal alone, would each decode as the result of an action that did well.
    #[test]
    fn a_torn_result_is_a_miss_and_is_found_once_recorded_again() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let action = Digest::of(b"action");
        let result = ActionResult {
            exit_code: 7,
            ..ActionResult::default()
        };
        store.record_action_result(&action, &result).unwrap();
        let path = store.path("results", &action).unwrap();
        let whole = fs::read(&path).unwrap();
        let cut = (0..whole.len()).map(|kept| whole[..kept].to_vec());
        for torn in cut.chain([vec![0; whole.len()]]) {
            fs::write(&path, &torn).unwrap();
            assert_eq!(store.action_result(&action).unwrap(), None, "{torn:?}");
            assert!(!path.exists(), "a torn result was left in the store");
            store.record_action_result(&action, &result).unwrap();
            assert_eq!(
                store.action_result(&action).unwrap().as_ref(),
                Some(&result),
                "{torn:?}"
            );
        }
    }

    /// Two that read a torn entry at once both remove it, and to the second it
    /// is gone, which is what it wanted.
    #[test]
    fn a_torn_entry_another_removed_first_is_no_error() {
        let dir = tempfile::tempdir().unwrap();
        let torn = dir.path().join("torn");
        fs::write(&torn, b"gene").unwrap();
        LocalStore::forget(&torn).unwrap();
        assert!(!torn.exists());
        LocalStore::forget(&torn).unwrap();
        // What is no file is not passed over.
        assert!(LocalStore::forget(dir.path()).is_err());
    }

    /// The date of the entry at `path`, set to `age` before now.
    fn date(path: &Path, age: Duration) {
        fs::File::options()
            .append(true)
            .open(path)
            .and_then(|file| file.set_modified(SystemTime::now() - age))
            .expect("the entry takes a date");
    }

    fn age(path: &Path) -> Duration {
        let dated = fs::metadata(path).and_then(|meta| meta.modified());
        dated
            .expect("the entry has a date")
            .elapsed()
            .unwrap_or_default()
    }

    /// Of a store past its size, the entries used longest ago go, and as few of
    /// them as bring it within: the third is as old as the second is not. What
    /// a dead writer left staged and the table of an older generator are
    /// entries as the others are.
    #[test]
    fn a_store_past_its_size_loses_the_entries_used_longest_ago() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let blobs: Vec<PathBuf> = (0u8..4)
            .map(|n| {
                let digest = store.write_blob(&[n; 100]).unwrap();
                store.path("cas", &digest).unwrap()
            })
            .collect();
        let staged = blobs[0].with_file_name(".x.1.0.partial");
        fs::write(&staged, [0; 50]).unwrap();
        let older = dir.path().join("ac/00/older");
        fs::create_dir_all(older.parent().unwrap()).unwrap();
        fs::write(&older, [0; 50]).unwrap();
        for (path, hours) in [(&older, 9), (&staged, 8), (&blobs[2], 7), (&blobs[0], 6)] {
            date(path, Duration::from_secs(hours * 60 * 60));
        }

        let all = Swept {
            kept: 500,
            removed: 0,
        };
        assert_eq!(store.keep_within(500, SystemTime::now()).unwrap(), all);
        assert_eq!(
            store.keep_within(399, SystemTime::now()).unwrap(),
            Swept {
                kept: 300,
                removed: 200
            }
        );
        let left: Vec<bool> = [&older, &staged, &blobs[2], &blobs[0], &blobs[1], &blobs[3]]
            .iter()
            .map(|path| path.exists())
            .collect();
        assert_eq!(left, [false, false, false, true, true, true]);
    }

    /// An entry in a run's hands stays whatever the size: a run that found it,
    /// or wrote it, has not read it or named it yet.
    #[test]
    fn an_entry_in_use_is_kept_whatever_the_size() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let digest = store.write_blob(b"generated").unwrap();
        let path = store.path("cas", &digest).unwrap();
        date(&path, IN_USE - Duration::from_secs(60));
        store.keep_within(0, SystemTime::now()).unwrap();
        assert!(path.exists());
        date(&path, IN_USE);
        store.keep_within(0, SystemTime::now()).unwrap();
        assert!(!path.exists());
        assert_eq!(store.read_blob(&digest).unwrap(), None);
    }

    /// Each way to find an entry dates it: a store dated by its writes alone
    /// would lose first what every run reads.
    #[test]
    fn an_entry_found_is_dated_as_used() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let digest = store.write_blob(b"generated").unwrap();
        let blob = store.path("cas", &digest).unwrap();
        let action = Digest::of(b"action");
        store
            .record_action_result(&action, &ActionResult::default())
            .unwrap();
        let result = store.path("results", &action).unwrap();
        let day = Duration::from_secs(24 * 60 * 60);
        let uses: [(&PathBuf, &dyn Fn()); 4] = [
            (&blob, &|| {
                store.read_blob(&digest).unwrap().unwrap();
            }),
            (&blob, &|| {
                let missing = store.find_missing(std::slice::from_ref(&digest)).unwrap();
                assert!(missing.is_empty());
            }),
            (&blob, &|| {
                store.write_blob(b"generated").unwrap();
            }),
            (&result, &|| {
                store.action_result(&action).unwrap().unwrap();
            }),
        ];
        for (n, (path, found)) in uses.into_iter().enumerate() {
            date(path, day);
            found();
            assert!(age(path) < DATED_AGAIN_AFTER, "use {n} left the date");
        }
    }

    /// The writes of a store hold it to its size, and once in a while: the
    /// record of a result sweeps a store no run swept lately, and the next one
    /// reads no date of an entry.
    #[test]
    fn the_record_of_a_result_sweeps_a_store_when_it_is_due() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore {
            root: dir.path().to_path_buf(),
            bound: 0,
        };
        let old = |bytes: &[u8]| {
            let digest = store.write_blob(bytes).unwrap();
            let path = store.path("cas", &digest).unwrap();
            date(&path, IN_USE * 2);
            path
        };
        let record = |name: &[u8]| {
            store
                .record_action_result(&Digest::of(name), &ActionResult::default())
                .unwrap();
        };
        let first = old(b"first");
        record(b"a");
        assert!(!first.exists(), "a store never swept was not swept");
        let second = old(b"second");
        record(b"b");
        assert!(second.exists(), "a store just swept was swept again");
        date(&dir.path().join(SWEPT), SWEPT_EVERY);
        record(b"c");
        assert!(!second.exists(), "a sweep that was due was not made");
    }

    /// The root is a cache by the tagging specification once it holds an
    /// entry, so a reader of the home skips it without knowing this store.
    #[test]
    fn the_root_is_tagged_as_a_cache_with_its_first_entry() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path().join("actions"));
        let tag = store.root().join("CACHEDIR.TAG");
        assert!(!tag.exists(), "a store that holds nothing made its root");
        store.write_blob(b"generated").unwrap();
        let first = fs::read_to_string(&tag).unwrap();
        assert!(first.starts_with(CACHEDIR_TAG_SIGNATURE), "{first}");
        store.write_blob(b"generated again").unwrap();
        assert_eq!(fs::read_to_string(&tag).unwrap(), first);
        // A tag a crash of the machine left empty tags nothing.
        fs::write(&tag, b"").unwrap();
        store.write_blob(b"generated a third time").unwrap();
        assert_eq!(fs::read_to_string(&tag).unwrap(), first);
    }

    /// A digest is a file name here, so a malformed one could name a path
    /// outside the store.
    #[test]
    fn a_malformed_digest_names_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = LocalStore::at(dir.path());
        let bad = Digest {
            hash: "../../etc/passwd".into(),
            size_bytes: 0,
        };
        assert!(store.read_blob(&bad).is_err());
        assert!(store.action_result(&bad).is_err());
    }
}
