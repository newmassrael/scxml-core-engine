// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `sce-codegen` program a build runs, found and judged.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::{judge_interface, Error, Version};

/// The name of the generator's program.
pub const PROGRAM: &str = "sce-codegen";

/// The variable that names the program to run, before `PATH` is searched.
pub const PROGRAM_VARIABLE: &str = "SCE_CODEGEN";

/// A `sce-codegen` program whose interface version this crate knows.
#[derive(Clone, Debug)]
pub struct Generator {
    program: PathBuf,
    version: Version,
    interface: u32,
}

impl Generator {
    /// The program [`PROGRAM_VARIABLE`] names, else the first
    /// [`PROGRAM`] on `PATH`, judged by [`Generator::at`].
    pub fn locate() -> Result<Self, Error> {
        let named = std::env::var_os(PROGRAM_VARIABLE);
        let search = std::env::var_os("PATH");
        let program = locate_program(named.as_deref(), search.as_deref()).ok_or(Error::NotFound)?;
        Self::at(program)
    }

    /// The program at `program`: run with `--version`, and refused when it
    /// states no interface version or one this crate does not know.
    pub fn at(program: impl Into<PathBuf>) -> Result<Self, Error> {
        let program = program.into();
        let arguments = [OsString::from("--version")];
        let output = run(&program, &arguments)?;
        if !output.status.success() {
            return Err(refused(&program, &arguments, &output));
        }
        let version = Version::parse(&String::from_utf8_lossy(&output.stdout));
        let interface = judge_interface(&program, &version)?;
        Ok(Self {
            program,
            version,
            interface,
        })
    }

    /// The program run.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// What the program said of itself.
    pub fn version(&self) -> &Version {
        &self.version
    }

    /// The interface version the program states, one this crate knows.
    pub fn interface(&self) -> u32 {
        self.interface
    }

    /// Run the program on `arguments`, its answer whatever its exit status.
    pub(crate) fn output(&self, arguments: &[OsString]) -> Result<Output, Error> {
        run(&self.program, arguments)
    }

    /// The refusal of a run on `arguments` that ended with `output`.
    pub(crate) fn refused(&self, arguments: &[OsString], output: &Output) -> Error {
        refused(&self.program, arguments, output)
    }
}

/// The program a build runs: `named` (the value of [`PROGRAM_VARIABLE`])
/// when it is set and not empty, else the first [`PROGRAM`] of the
/// directories of `search` (the value of `PATH`) that is a file, else
/// none.
pub fn locate_program(named: Option<&OsStr>, search: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(named) = named.filter(|named| !named.is_empty()) {
        return Some(PathBuf::from(named));
    }
    let executable = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(search?)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(&executable))
        .find(|candidate| candidate.is_file())
}

fn run(program: &Path, arguments: &[OsString]) -> Result<Output, Error> {
    Command::new(program)
        .args(arguments)
        .output()
        .map_err(|source| Error::Spawn {
            program: program.to_path_buf(),
            source,
        })
}

fn refused(program: &Path, arguments: &[OsString], output: &Output) -> Error {
    Error::Refused {
        program: program.to_path_buf(),
        arguments: arguments
            .iter()
            .map(|argument| argument.to_string_lossy().into_owned())
            .collect(),
        status: output.status.code(),
        said: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;

    /// A program named is the one run, whatever `PATH` holds; a name that is
    /// empty names none.
    #[test]
    fn the_program_named_wins_over_the_search() {
        let scratch = Scratch::new("named");
        let on_path = scratch.file(
            &format!("bin/{PROGRAM}{}", std::env::consts::EXE_SUFFIX),
            "",
        );
        let search = std::env::join_paths([scratch.path().join("bin")]).expect("a search path");
        assert_eq!(
            locate_program(Some(OsStr::new("/opt/sce/sce-codegen")), Some(&search)),
            Some(PathBuf::from("/opt/sce/sce-codegen"))
        );
        assert_eq!(
            locate_program(Some(OsStr::new("")), Some(&search)),
            Some(on_path)
        );
    }

    /// The search takes the first directory that holds the program as a
    /// file, passing over one without it, one that holds a directory of its
    /// name, and an empty entry.
    #[test]
    fn the_search_finds_the_first_directory_that_holds_the_program() {
        let scratch = Scratch::new("search");
        let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
        std::fs::create_dir_all(scratch.path().join("empty")).expect("a directory");
        std::fs::create_dir_all(scratch.path().join("shadow").join(&name)).expect("a directory");
        let found = scratch.file(&format!("second/{name}"), "");
        scratch.file(&format!("third/{name}"), "");
        let search = std::env::join_paths([
            PathBuf::new(),
            scratch.path().join("empty"),
            scratch.path().join("shadow"),
            scratch.path().join("second"),
            scratch.path().join("third"),
        ])
        .expect("a search path");
        assert_eq!(locate_program(None, Some(&search)), Some(found));
        assert_eq!(locate_program(None, None), None);
        let nowhere = std::env::join_paths([scratch.path().join("empty")]).expect("a search path");
        assert_eq!(locate_program(None, Some(&nowhere)), None);
    }
}
