// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents of `fixtures/static_datamodel`, and a document of a test's own beside them.
//!
//! The directory holds some four hundred documents, so a test that copies it for every start of
//! the generator writes that many files to read two or three. Nothing is copied to ask about a
//! document of the directory: it is read where it lies ([`document`]), with its imports beside it.
//! That is safe because no run of the generator writes beside what it reads: `check` and a
//! `lower` that prints write no file, and `generate` and `lower --out-dir` write below the
//! directory the run names. A test names one outside the fixtures.
//!
//! A document no fixture holds is laid in a directory of the test's own with the fixtures it
//! reaches ([`laid`]) and no others.

#![allow(dead_code)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use tempfile::TempDir;

/// The directory of the fixtures. A test reads it and writes nothing into it.
pub fn directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

/// Where the fixture `file_name` lies.
pub fn document(file_name: &str) -> PathBuf {
    let path = directory().join(file_name);
    assert!(path.is_file(), "no fixture is named {file_name}");
    path
}

/// The file name of every document of the directory, in order.
pub fn file_names() -> &'static BTreeSet<String> {
    static NAMES: OnceLock<BTreeSet<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        std::fs::read_dir(directory())
            .expect("the fixture directory is read")
            .map(|entry| entry.expect("an entry of the fixture directory").path())
            .filter(|path| path.extension().is_some_and(|e| e == "scxml"))
            .map(|path| {
                path.file_name()
                    .expect("a fixture has a file name")
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    })
}

/// A directory of the test's own that holds `documents` (each a file name and its text), the
/// `fixtures` named, and every fixture any of them reaches: one whose file name stands in the text
/// of a document already there. A document given stands in for the fixture of its name.
pub fn laid(documents: &[(&str, &str)], fixtures: &[&str]) -> TempDir {
    let dir = tempfile::tempdir().expect("a directory of the test's own");
    let mut held: BTreeSet<&str> = BTreeSet::new();
    let mut open: Vec<String> = Vec::new();
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("a document is written");
        held.insert(name);
        open.push((*text).to_string());
    }
    let mut wanted: Vec<&str> = fixtures.to_vec();
    loop {
        while let Some(name) = wanted.pop() {
            if held.insert(name) {
                let text = std::fs::read_to_string(document(name)).expect("a fixture is read");
                std::fs::write(dir.path().join(name), &text).expect("a fixture is laid out");
                open.push(text);
            }
        }
        let Some(text) = open.pop() else {
            return dir;
        };
        wanted.extend(
            file_names()
                .iter()
                .map(String::as_str)
                .filter(|name| !held.contains(name) && text.contains(name)),
        );
    }
}

/// A document where a run reads it, and the directory it was laid in, if it was: that goes with
/// this value.
pub struct Placed {
    path: PathBuf,
    _directory: Option<TempDir>,
}

impl Placed {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// `file_name` where a run reads it: the fixture where it lies, or, with documents of the test's
/// own beside it, in the directory they are [`laid`] in.
pub fn placed(file_name: &str, documents: &[(&str, &str)]) -> Placed {
    if documents.is_empty() {
        return Placed {
            path: document(file_name),
            _directory: None,
        };
    }
    let given = documents.iter().any(|(name, _)| *name == file_name);
    let named: &[&str] = if given { &[] } else { &[file_name] };
    let directory = laid(documents, named);
    Placed {
        path: directory.path().join(file_name),
        _directory: Some(directory),
    }
}
