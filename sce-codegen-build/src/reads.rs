// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What `sce-codegen --reads` answers: the files a run read.

use std::path::{Path, PathBuf};

use crate::Error;

/// What a run read, as `--reads` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reads {
    /// Each file the run read, absolute.
    pub files: Vec<PathBuf>,
    /// Each file the run looked for and did not find (`?<path>`): its answer
    /// holds while the file stays absent, and not once it appears.
    pub absent: Vec<PathBuf>,
    /// Each tool outside the program the run shaped its output with
    /// (`!<name>`), by name.
    pub tools: Vec<String>,
}

impl Reads {
    /// Read the list `--reads` wrote.
    pub fn parse(text: &str) -> Self {
        let mut reads = Self::default();
        for line in text.lines().filter(|line| !line.is_empty()) {
            if let Some(path) = line.strip_prefix('?') {
                reads.absent.push(PathBuf::from(path));
            } else if let Some(tool) = line.strip_prefix('!') {
                reads.tools.push(tool.to_string());
            } else {
                reads.files.push(PathBuf::from(line));
            }
        }
        reads
    }

    /// The list at `path`, or `None` when the run wrote none there: the
    /// program writes no list for a run that could not record every file it
    /// read.
    pub fn read(path: &Path) -> Result<Option<Self>, Error> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(Self::parse(&text))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(source) => Err(Error::Read {
                path: path.to_path_buf(),
                source,
            }),
        }
    }

    /// What a build watches so that it runs again when the run's answer may
    /// change: each file read, and for each file found absent the nearest
    /// directory above it that exists ([`nearest_directory`]), strictly
    /// below `within` when that is given.
    pub fn watched(&self, within: Option<&Path>) -> Vec<PathBuf> {
        let mut watched = self.files.clone();
        for path in &self.absent {
            if let Some(dir) = nearest_directory(path, within) {
                if !watched.contains(&dir) {
                    watched.push(dir);
                }
            }
        }
        watched
    }
}

/// The nearest directory above `path` that exists: the one whose listing
/// changes when the file appears. Never `path` itself, never a root of the
/// file system, and, when `within` is given, only a directory strictly below
/// it, since a build that watched those would read them whole, its own
/// output among them. A relative `path` is taken against the working
/// directory and answered relative.
pub fn nearest_directory(path: &Path, within: Option<&Path>) -> Option<PathBuf> {
    for dir in path.ancestors().skip(1) {
        if dir.as_os_str().is_empty() || dir.parent().is_none() {
            return None;
        }
        if let Some(within) = within {
            if dir == within || !dir.starts_with(within) {
                return None;
            }
        }
        if dir.is_dir() {
            return Some(dir.to_path_buf());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// A list is files, absent files and tools, told apart by their first
    /// character.
    #[test]
    fn a_list_is_read_as_files_absent_files_and_tools() {
        let reads = Reads::parse("/a/x.scxml\n?/a/deploy.yaml\n\n!clang-format\n/a/y.scxml\n");
        assert_eq!(
            reads,
            Reads {
                files: vec![PathBuf::from("/a/x.scxml"), PathBuf::from("/a/y.scxml")],
                absent: vec![PathBuf::from("/a/deploy.yaml")],
                tools: vec!["clang-format".to_string()],
            }
        );
    }

    /// No list written is no list read, not an empty one.
    #[test]
    fn a_list_not_written_is_none() {
        let scratch = Scratch::new("unwritten");
        assert_eq!(
            Reads::read(&scratch.path().join("x.reads")).ok(),
            Some(None)
        );
        let written = scratch.file("y.reads", "/a/x.scxml\n");
        assert_eq!(
            Reads::read(&written)
                .ok()
                .flatten()
                .map(|reads| reads.files),
            Some(vec![PathBuf::from("/a/x.scxml")])
        );
    }

    /// A build watches each file read and the nearest existing directory of
    /// each file absent, once, and nothing at or above the directory it is
    /// kept within.
    #[test]
    fn a_build_watches_what_was_read_and_where_an_absent_file_would_appear() {
        let scratch = Scratch::new("watched");
        let root = scratch.path();
        std::fs::create_dir_all(root.join("docs/a")).expect("a directory");
        let reads = Reads {
            files: vec![root.join("docs/a/x.scxml")],
            absent: vec![
                root.join("docs/a/deploy.yaml"),
                root.join("docs/a/other.yaml"),
                root.join("docs/b/c/deploy.yaml"),
                root.join("nowhere.yaml"),
            ],
            tools: Vec::new(),
        };
        assert_eq!(
            reads.watched(Some(root)),
            [
                root.join("docs/a/x.scxml"),
                root.join("docs/a"),
                root.join("docs")
            ]
        );
        assert_eq!(
            reads.watched(None),
            [
                root.join("docs/a/x.scxml"),
                root.join("docs/a"),
                root.join("docs"),
                root.to_path_buf(),
            ]
        );
    }

    /// The nearest directory is never a root of the file system, nor the
    /// empty path a relative one ends at.
    #[test]
    fn the_nearest_directory_is_never_a_root() {
        assert_eq!(nearest_directory(Path::new("nowhere.yaml"), None), None);
        let root = std::env::temp_dir()
            .ancestors()
            .last()
            .map(Path::to_path_buf)
            .expect("a root");
        assert_eq!(nearest_directory(&root.join("x.yaml"), None), None);
    }
}
