// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which files a document may make the generator open.
//!
//! A document names files: an import, an include, a template, a driver header, a script, a child
//! to invoke. The generator opens what it names and says what it found, and so a document handed
//! over by someone who does not own the machine is a way to ask the machine about its files: that
//! one is there, that it is a template whose root is `<state>`, a line of it quoted in the words a
//! refusal is written in.
//!
//! [`ROOT_ENV`] names the one folder a caller lets the generator open files in, and then every
//! file a document names has to be inside it. A file that is not is answered as one that is not
//! there, in the words a missing file is answered in, so that it cannot be told from one: a
//! refusal for being outside would itself say the file exists.
//!
//! It is the places that open a file that hold the rule, and not a reading of the document's
//! attributes before it is read: a list of the attributes that name a file is a list of the
//! places somebody thought of. Every place that opens a file a document names calls [`exists`] or
//! [`read_to_string`] (`tests/document_files_pass_through_confine.rs` holds the modules that read
//! documents to it), and a place that is added without them fails that test.
//!
//! No folder named is the generator as it always was: a person who runs it on their own
//! documents has no reason to be held to a folder.

//! A caller that has no file system to name — the codegen WASM in a browser — hands the
//! documents over instead ([`with_documents`]). They are answered before the disk is asked, for
//! the paths they were given under and nothing else, so a held document widens nothing: a path
//! that is not one of them is still the disk's, and still confined.

//! Every file a document names is an input of the generation (docs/adr/0189, D1), so the readers
//! here record each read in the recordings open on the thread ([`crate::query`]): [`read_to_string`]
//! and [`read`] by the digest of the bytes they found (none when there were none), and [`exists`] by
//! what it answered. A fact computed from a file is given again only while the file, read again as
//! these read it (a held document before the disk), answers the same (`digest_now`,
//! `exists_now`). [`canonicalize`] reads no file: it spells a path, and the reads made under that
//! spelling are recorded by the others.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::{fs, io};

/// The environment variable that names the folder files may be opened in.
pub const ROOT_ENV: &str = "SCE_FILE_ROOT";

/// Where a file a document names may be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Root {
    /// No folder is named: any file, as before.
    Anywhere,
    /// Only a file inside this folder (which is canonical).
    Within(PathBuf),
    /// A folder was asked for and cannot be used, so no file may be opened: a confinement that
    /// is lost when its folder is mistyped is no confinement.
    Nowhere,
}

impl Root {
    /// The root a value of [`ROOT_ENV`] names. Any value is a request to confine, an empty one
    /// too: leaving the variable out is the way to ask for none.
    pub fn named(value: Option<&OsStr>) -> Root {
        match value {
            None => Root::Anywhere,
            Some(folder) => match fs::canonicalize(folder) {
                Ok(real) if real.is_dir() => Root::Within(real),
                _ => Root::Nowhere,
            },
        }
    }

    /// Whether `path` may be opened. The path is read as the file system reads it, so that
    /// `..`, a link inside the folder that points out of it, and a path spelled another way all
    /// come to what they are; a path that is not there is not inside anything.
    pub fn permits(&self, path: &Path) -> bool {
        match self {
            Root::Anywhere => true,
            Root::Nowhere => false,
            Root::Within(root) => fs::canonicalize(path).is_ok_and(|real| real.starts_with(root)),
        }
    }
}

fn from_environment() -> &'static Root {
    static ROOT: OnceLock<Root> = OnceLock::new();
    ROOT.get_or_init(|| Root::named(std::env::var_os(ROOT_ENV).as_deref()))
}

#[cfg(test)]
thread_local! {
    static FOR_TEST: std::cell::RefCell<Option<Root>> = const { std::cell::RefCell::new(None) };
}

/// Run `body` with `root` in force on this thread, for a test of a place that opens a file:
/// the environment is read once for the process, and a test cannot change it.
#[cfg(test)]
pub(crate) fn within_for_test<T>(root: Root, body: impl FnOnce() -> T) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FOR_TEST.with(|slot| *slot.borrow_mut() = None);
        }
    }
    FOR_TEST.with(|slot| *slot.borrow_mut() = Some(root));
    let _restore = Restore;
    body()
}

thread_local! {
    static HELD: RefCell<BTreeMap<PathBuf, String>> = const { RefCell::new(BTreeMap::new()) };
}

/// `path` with `.` and `..` read as they are written, so a document a caller held under one
/// spelling is found under another: no file system is asked, as none may be there. A `..` with
/// no component before it to take back is kept.
pub(crate) fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The document held under `path`, if one is.
fn held(path: &Path) -> Option<String> {
    HELD.with(|held| held.borrow().get(&lexical(path)).cloned())
}

/// Run `body` with `documents` answered from memory: each is found under the path it is given
/// here, by [`exists`], [`read_to_string`] and [`read`], and a path that is not one of them is
/// asked of the disk as before. What a caller held earlier is back when `body` ends.
pub fn with_documents<T>(
    documents: impl IntoIterator<Item = (PathBuf, String)>,
    body: impl FnOnce() -> T,
) -> T {
    struct Restore(BTreeMap<PathBuf, String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            HELD.with(|held| *held.borrow_mut() = std::mem::take(&mut self.0));
        }
    }
    let now = documents
        .into_iter()
        .map(|(path, text)| (lexical(&path), text))
        .collect();
    let _restore = Restore(HELD.with(|held| held.replace(now)));
    body()
}

/// Hold `text` under `path` until the innermost [`with_documents`] this thread is in ends (until
/// the thread ends, outside one): a document a run produced in memory instead of writing it,
/// which the same run reads back where a run that writes reads the disk. It is the run's own
/// output, made from what the run was let read, so holding it widens nothing either.
pub fn hold(path: &Path, text: String) {
    HELD.with(|held| {
        held.borrow_mut().insert(lexical(path), text);
    });
}

/// Hold `text`, the input a command read once, under `path` for as long as the returned guard
/// lives: every later read of `path` in the run ([`exists`], [`read_to_string`], [`read`],
/// [`canonicalize`]) is answered from it, as a held document is, so a pass that comes back to the
/// input by its path reads the text the command read and not the disk. A pipe (`/dev/stdin`) can be
/// read once: opened again it holds nothing, and resolved it names no file at all. The path still
/// names the input in what is said of it and still bases what it imports. Held beside what the
/// innermost [`with_documents`] holds; what was held under the path before is back when the guard
/// is dropped.
#[must_use = "the input is held only while the guard lives"]
pub fn hold_input(path: &Path, text: String) -> HeldInput {
    let key = lexical(path);
    let before = HELD.with(|held| held.borrow_mut().insert(key.clone(), text));
    HeldInput { key, before }
}

/// The input [`hold_input`] holds, until it is dropped.
#[derive(Debug)]
pub struct HeldInput {
    key: PathBuf,
    before: Option<String>,
}

impl Drop for HeldInput {
    fn drop(&mut self) {
        let before = self.before.take();
        HELD.with(|held| {
            let mut held = held.borrow_mut();
            match before {
                Some(text) => {
                    held.insert(self.key.clone(), text);
                }
                None => {
                    held.remove(&self.key);
                }
            }
        });
    }
}

/// Whether a document is held under `path` ([`with_documents`], [`hold`], [`hold_input`]): one
/// the run reads from memory, which nothing writes while the run reads it.
pub(crate) fn is_held(path: &Path) -> bool {
    HELD.with(|held| held.borrow().contains_key(&lexical(path)))
}

/// Whether a file a document names may be opened here.
pub fn permits(path: &Path) -> bool {
    #[cfg(test)]
    if let Some(root) = FOR_TEST.with(|slot| slot.borrow().clone()) {
        return root.permits(path);
    }
    from_environment().permits(path)
}

/// Whether the file a document names is there, for a place that looks before it opens. A file
/// that may not be opened is not. Recorded as a read ([`crate::query::Read::Exists`]).
pub fn exists(path: &Path) -> bool {
    let there = exists_now(path);
    crate::query::record_with(|| crate::query::Read::Exists {
        path: path.to_path_buf(),
        there,
    });
    there
}

/// What [`exists`] answers for `path` now, recording nothing: how a kept fact's read of it is
/// verified.
pub(crate) fn exists_now(path: &Path) -> bool {
    held(path).is_some() || (permits(path) && path.exists())
}

/// The one spelling of the document (or folder of documents) `path` names, which two spellings of
/// it compare equal in: what `fs::canonicalize` answers once the file is on disk. A document held
/// here ([`with_documents`], [`hold`]) that is on no disk, or a folder one is held in, is answered
/// as a writing run would have it once it wrote the document: its nearest folder that is on disk
/// as the file system resolves it, and the rest as written, `.` and `..` folded. So a run that
/// holds its output in memory compares documents as the run that writes it does. A path that is
/// neither on disk nor held gets the file system's error, as before.
///
/// Like `fs::canonicalize`, which the places that call it called before, it is not held to the
/// folder a caller confined the generator to: it is a key (a cycle, a set of files already read,
/// two spellings of one source), and a file is opened or looked for by the others.
///
/// What it answers is read from the disk (whether the file is there, the links on the way to it)
/// and from the working directory a relative path is resolved in, so it is recorded as a read
/// ([`crate::query::Read::Canonical`]): a fact that keys or keeps a file by its spelling is
/// computed again when the spelling would change.
pub fn canonicalize(path: &Path) -> io::Result<PathBuf> {
    let canonical = canonical_now(path);
    crate::query::record_with(|| crate::query::Read::Canonical {
        path: path.to_path_buf(),
        canonical: canonical.as_ref().ok().cloned(),
    });
    canonical
}

/// What [`canonicalize`] answers for `path` now, recording nothing: how a kept fact's read of it
/// is verified.
pub(crate) fn canonical_now(path: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Ok(real) => Ok(real),
        Err(error) if !holds_at_or_under(path) => Err(error),
        Err(_) => Ok(as_written(path)),
    }
}

/// `path` made absolute against the working directory, the way the file system resolves a
/// relative path, and folded lexically; as written when there is no working directory.
fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return lexical(path);
    }
    match std::env::current_dir() {
        Ok(dir) => lexical(&dir.join(path)),
        Err(_) => lexical(path),
    }
}

/// Whether a document is held under `path` itself, or inside it as a folder.
fn holds_at_or_under(path: &Path) -> bool {
    if held(path).is_some() {
        return true;
    }
    let wanted = absolute(path);
    HELD.with(|held| {
        held.borrow()
            .keys()
            .any(|key| absolute(key).starts_with(&wanted))
    })
}

/// The path the file system would give back for `path` once the folders and the file it names
/// that are on no disk were written: its nearest ancestor that is on disk, canonical, and the rest
/// joined to it, `.` and `..` folded (a canonical folder has no link in it for `..` to climb out
/// through, so folding it as written is what the file system does).
fn as_written(path: &Path) -> PathBuf {
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|dir| dir.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    for folder in whole.ancestors().skip(1) {
        if let (Ok(real), Ok(rest)) = (fs::canonicalize(folder), whole.strip_prefix(folder)) {
            return lexical(&real.join(rest));
        }
    }
    lexical(&whole)
}

/// What a file that may not be opened is answered with: the error the file system gives for one
/// that is not there, in the same words. Error number 2 is that on Unix (`ENOENT`) and on Windows
/// (`ERROR_FILE_NOT_FOUND`), and a place that prints the error it got (`{e}`) then says the same
/// of a file it was refused as of one that is not there; `ErrorKind::NotFound` alone prints
/// another sentence.
fn not_there() -> io::Error {
    io::Error::from_raw_os_error(2)
}

/// The text of the file a document names. A file that may not be opened is answered as one that
/// is not there. Recorded as a read ([`crate::query::Read::File`]): the digest of the text, or,
/// when it is not text, of the bytes there are.
pub fn read_to_string(path: &Path) -> io::Result<String> {
    let text = if let Some(text) = held(path) {
        Ok(text)
    } else if permits(path) {
        fs::read_to_string(path)
    } else {
        Err(not_there())
    };
    crate::query::record_with(|| crate::query::Read::File {
        path: path.to_path_buf(),
        digest: match &text {
            Ok(text) => Some(crate::query::digest(text.as_bytes())),
            Err(_) => digest_now(path),
        },
    });
    text
}

/// The bytes of the file a document names, for a place that copies it and does not read it as
/// text. A file that may not be opened is answered as one that is not there. Recorded as a read
/// ([`crate::query::Read::File`]).
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    let bytes = bytes_now(path);
    crate::query::record_with(|| crate::query::Read::File {
        path: path.to_path_buf(),
        digest: bytes.as_deref().ok().map(crate::query::digest),
    });
    bytes
}

/// The bytes [`read`] answers for `path`, recording nothing.
fn bytes_now(path: &Path) -> io::Result<Vec<u8>> {
    if let Some(text) = held(path) {
        Ok(text.into_bytes())
    } else if permits(path) {
        fs::read(path)
    } else {
        Err(not_there())
    }
}

/// The digest of the bytes [`read`] answers for `path` now, or `None` when it answers none,
/// recording nothing: how a kept fact's read of the file is verified.
pub(crate) fn digest_now(path: &Path) -> Option<crate::query::Digest> {
    bytes_now(path)
        .ok()
        .map(|bytes| crate::query::digest(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// A folder with a file in it, and a folder beside it with another.
    fn two_folders() -> (TempDir, TempDir) {
        let inside = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        fs::write(inside.path().join("here.xml"), "inside").unwrap();
        fs::write(outside.path().join("there.xml"), "outside").unwrap();
        (inside, outside)
    }

    fn within(folder: &Path) -> Root {
        Root::named(Some(folder.as_os_str()))
    }

    #[test]
    fn no_folder_named_is_any_file_as_it_always_was() {
        let (_, outside) = two_folders();

        assert_eq!(Root::named(None), Root::Anywhere);
        assert!(Root::Anywhere.permits(&outside.path().join("there.xml")));
    }

    #[test]
    fn a_folder_that_cannot_be_used_lets_nothing_through_and_is_not_no_folder() {
        let (inside, _) = two_folders();
        let a_file = inside.path().join("here.xml");

        for value in ["", "/no/such/folder"] {
            assert_eq!(
                Root::named(Some(OsStr::new(value))),
                Root::Nowhere,
                "{value:?}"
            );
        }
        // A file is not a folder to open files in.
        assert_eq!(Root::named(Some(a_file.as_os_str())), Root::Nowhere);
        assert!(!Root::Nowhere.permits(&a_file));
    }

    #[test]
    fn a_file_inside_the_folder_is_let_through_and_one_beside_it_is_not() {
        let (inside, outside) = two_folders();
        let root = within(inside.path());

        assert!(root.permits(&inside.path().join("here.xml")));
        assert!(!root.permits(&outside.path().join("there.xml")));
    }

    #[test]
    fn a_path_that_climbs_out_of_the_folder_is_the_file_it_comes_to() {
        let (inside, outside) = two_folders();
        let root = within(inside.path());
        let climbing = inside
            .path()
            .join("..")
            .join(outside.path().file_name().unwrap())
            .join("there.xml");

        assert!(climbing.exists(), "the test's own path is a real one");
        assert!(!root.permits(&climbing));
    }

    #[test]
    #[cfg(unix)]
    fn a_link_inside_the_folder_that_points_out_of_it_is_the_file_it_points_to() {
        let (inside, outside) = two_folders();
        let link = inside.path().join("link.xml");
        std::os::unix::fs::symlink(outside.path().join("there.xml"), &link).unwrap();

        assert!(link.exists());
        assert!(!within(inside.path()).permits(&link));
    }

    #[test]
    fn a_file_that_is_not_there_is_not_inside_anything() {
        let (inside, _) = two_folders();

        assert!(!within(inside.path()).permits(&inside.path().join("absent.xml")));
    }

    #[test]
    fn a_file_outside_is_answered_as_a_file_that_is_not_there() {
        let (inside, outside) = two_folders();
        let there = outside.path().join("there.xml");
        let absent = outside.path().join("absent.xml");

        within_for_test(within(inside.path()), || {
            assert!(!exists(&there));
            let refused = read_to_string(&there).unwrap_err().kind();
            let missing = read_to_string(&absent).unwrap_err().kind();
            // Neither says that the file is there.
            assert_eq!(refused, io::ErrorKind::NotFound);
            assert_eq!(refused, missing);
            // And one inside is read as it is.
            assert_eq!(
                read_to_string(&inside.path().join("here.xml")).unwrap(),
                "inside"
            );
        });
    }

    #[test]
    fn a_refusal_reads_in_words_as_the_file_system_says_a_file_is_not_there() {
        // A place that prints the error it got (`{e}`) would otherwise say "entity not found" for
        // a file it was refused and "No such file or directory" for one that is not there.
        let (inside, outside) = two_folders();

        within_for_test(within(inside.path()), || {
            let really_absent = inside.path().join("absent.xml");
            let missing_text = fs::read_to_string(&really_absent).unwrap_err().to_string();

            let refused_text = read_to_string(&outside.path().join("there.xml"))
                .unwrap_err()
                .to_string();
            let refused_bytes = read(&outside.path().join("there.xml"))
                .unwrap_err()
                .to_string();

            assert_eq!(refused_text, missing_text);
            assert_eq!(refused_bytes, missing_text);
        });
    }

    #[test]
    fn the_bytes_of_a_file_outside_are_answered_as_a_file_that_is_not_there() {
        let (inside, outside) = two_folders();
        let there = outside.path().join("there.xml");
        let absent = outside.path().join("absent.xml");

        within_for_test(within(inside.path()), || {
            let refused = read(&there).unwrap_err().kind();
            let missing = read(&absent).unwrap_err().kind();
            assert_eq!(refused, io::ErrorKind::NotFound);
            assert_eq!(refused, missing);
            assert_eq!(read(&inside.path().join("here.xml")).unwrap(), b"inside");
        });
    }

    #[test]
    fn a_held_document_is_found_under_any_spelling_of_its_path() {
        with_documents(
            [(PathBuf::from("/held/a.scxml"), "held".to_string())],
            || {
                for spelling in ["/held/a.scxml", "/held/./a.scxml", "/held/sub/../a.scxml"] {
                    let path = Path::new(spelling);
                    assert!(exists(path), "{spelling}");
                    assert_eq!(read_to_string(path).unwrap(), "held", "{spelling}");
                    assert_eq!(read(path).unwrap(), b"held", "{spelling}");
                }
                assert!(!exists(Path::new("/held/b.scxml")));
            },
        );
    }

    #[test]
    fn a_held_document_widens_nothing_the_folder_confines() {
        let (inside, outside) = two_folders();
        let there = outside.path().join("there.xml");

        within_for_test(within(inside.path()), || {
            with_documents(
                [(PathBuf::from("/held/a.scxml"), "held".to_string())],
                || {
                    assert_eq!(read_to_string(Path::new("/held/a.scxml")).unwrap(), "held");
                    // A path that was not held is the disk's, and the disk is confined.
                    assert!(!exists(&there));
                    assert_eq!(
                        read_to_string(&there).unwrap_err().kind(),
                        io::ErrorKind::NotFound
                    );
                },
            );
        });
    }

    #[test]
    fn what_was_held_before_is_back_when_the_body_ends() {
        let outer = || [(PathBuf::from("/held/outer.scxml"), "outer".to_string())];
        let inner = || [(PathBuf::from("/held/inner.scxml"), "inner".to_string())];

        with_documents(outer(), || {
            with_documents(inner(), || {
                assert!(exists(Path::new("/held/inner.scxml")));
                assert!(!exists(Path::new("/held/outer.scxml")));
            });
            assert!(exists(Path::new("/held/outer.scxml")));
            assert!(!exists(Path::new("/held/inner.scxml")));
        });
        assert!(!exists(Path::new("/held/outer.scxml")));
    }

    #[test]
    fn a_document_a_run_holds_is_read_back_until_its_scope_ends() {
        let outer = || [(PathBuf::from("/held/outer.scxml"), "outer".to_string())];
        let written = Path::new("/held/./written.scxml");

        with_documents(outer(), || {
            hold(written, "written".to_string());
            assert_eq!(
                read_to_string(Path::new("/held/written.scxml")).unwrap(),
                "written"
            );
            // Held beside what the scope was given, not in place of it.
            assert!(exists(Path::new("/held/outer.scxml")));
        });
        assert!(!exists(written));
    }

    #[test]
    fn a_held_document_has_the_canonical_path_it_has_once_written() {
        let folder = TempDir::new().unwrap();
        let document = folder.path().join("child.scxml");
        let another_spelling = folder.path().join(".").join("child.scxml");

        let held = with_documents([(document.clone(), "child".to_string())], || {
            assert!(!document.exists(), "the held document is on no disk");
            (
                canonicalize(&document).unwrap(),
                canonicalize(&another_spelling).unwrap(),
            )
        });
        fs::write(&document, "child").unwrap();
        let written = fs::canonicalize(&document).unwrap();

        assert_eq!(held.0, written);
        assert_eq!(held.1, written);
    }

    #[test]
    fn a_folder_a_document_is_held_in_is_where_a_writing_run_would_make_it() {
        let folder = TempDir::new().unwrap();
        let out = folder.path().join("out");
        let document = out.join("child.scxml");
        let real_folder = fs::canonicalize(folder.path()).unwrap();

        with_documents([(document.clone(), "child".to_string())], || {
            assert!(!out.exists(), "the folder is on no disk");
            assert_eq!(canonicalize(&out).unwrap(), real_folder.join("out"));
            assert_eq!(
                canonicalize(&out.join("..").join("out").join("child.scxml")).unwrap(),
                real_folder.join("out").join("child.scxml")
            );
            // A sibling that is neither held nor on disk is answered as before.
            let absent = canonicalize(&out.join("absent.scxml")).unwrap_err();
            assert_eq!(absent.kind(), io::ErrorKind::NotFound);
        });
        // Outside the scope the document is held in, it is not there at all.
        assert_eq!(
            canonicalize(&document).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }

    #[test]
    fn an_input_held_once_is_what_every_later_read_of_its_path_finds() {
        let folder = TempDir::new().unwrap();
        let input = folder.path().join("input.scxml");
        fs::write(&input, "on disk").unwrap();
        let piped = Path::new("/held/stdin");

        {
            let _input = hold_input(&input, "read once".to_string());
            let _piped = hold_input(piped, "from a pipe".to_string());
            assert!(is_held(&input));
            assert_eq!(read_to_string(&input).unwrap(), "read once");
            assert_eq!(read(&input).unwrap(), b"read once");
            assert!(exists(piped));
            assert_eq!(read_to_string(piped).unwrap(), "from a pipe");
            // A path that resolves to no file is answered as written.
            assert!(canonicalize(piped).is_ok());
        }
        // Dropped, the disk answers again, and a path held nowhere is not there.
        assert!(!is_held(&input));
        assert_eq!(read_to_string(&input).unwrap(), "on disk");
        assert!(!exists(piped));
    }

    #[test]
    fn an_input_held_inside_a_scope_leaves_what_the_scope_held() {
        let path = Path::new("/held/a.scxml");
        with_documents([(path.to_path_buf(), "given".to_string())], || {
            {
                let _input = hold_input(path, "read once".to_string());
                assert_eq!(read_to_string(path).unwrap(), "read once");
                // Beside what the scope holds, not in place of it.
                hold(Path::new("/held/b.scxml"), "written".to_string());
            }
            assert_eq!(read_to_string(path).unwrap(), "given");
            assert!(exists(Path::new("/held/b.scxml")));
        });
    }

    #[test]
    fn the_root_a_test_names_is_gone_when_the_test_ends() {
        let (inside, outside) = two_folders();
        let there = outside.path().join("there.xml");

        within_for_test(within(inside.path()), || assert!(!permits(&there)));

        // Back to the environment's, which no test sets.
        assert!(permits(&there));
    }
}
