// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The folder files may be read in, where whoever runs the validator names
//! one.
//!
//! A document names files, an import and an include, so a document of someone
//! who does not own the machine is a way to ask what files it holds. The
//! export answers it by a folder, named in the environment
//! ([`FOLDER`]): a file outside it is answered as one that is not there, in
//! the same words, since a refusal for being outside would say that it is
//! there. This validator reads the same documents, so it keeps the same rule,
//! for the suite's document and every file a document names.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The environment variable that names the folder.
pub const FOLDER: &str = "SCE_FILE_ROOT";

/// Where a file may be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confinement {
    /// No folder is named: anywhere.
    Anywhere,
    /// Inside this folder, which is canonical.
    Within(PathBuf),
    /// A folder is named that cannot be used, so no file is read: a mistyped
    /// folder confines, and does not free.
    Nowhere,
}

impl Confinement {
    /// The confinement a value of [`FOLDER`] asks for; an empty value asks
    /// for one, and only none asks for none.
    pub fn named(value: Option<&OsStr>) -> Self {
        match value {
            None => Confinement::Anywhere,
            Some(folder) => match fs::canonicalize(folder) {
                Ok(real) if real.is_dir() => Confinement::Within(real),
                _ => Confinement::Nowhere,
            },
        }
    }

    /// The confinement the environment asks for.
    pub fn of_the_environment() -> Self {
        Self::named(std::env::var_os(FOLDER).as_deref())
    }

    /// Whether `path` may be read, as the file system resolves it: `..` and
    /// a link come to what they are.
    fn permits(&self, path: &Path) -> bool {
        match self {
            Confinement::Anywhere => true,
            Confinement::Nowhere => false,
            Confinement::Within(folder) => {
                fs::canonicalize(path).is_ok_and(|real| real.starts_with(folder))
            }
        }
    }

    /// Whether there is a file at `path` that may be read.
    pub(super) fn holds(&self, path: &Path) -> bool {
        self.permits(path) && path.exists()
    }

    /// The text of the file `path`. One that may not be read fails as one
    /// that is not there does: error 2 is that on Unix and on Windows, and is
    /// printed in the system's words, where `ErrorKind::NotFound` alone is
    /// printed in others.
    pub(super) fn text(&self, path: &Path) -> io::Result<String> {
        if !self.permits(path) {
            return Err(io::Error::from_raw_os_error(2));
        }
        fs::read_to_string(path)
    }
}
