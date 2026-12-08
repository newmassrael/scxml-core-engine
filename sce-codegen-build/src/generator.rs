// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `sce-codegen` program a build runs, found and judged.
//!
//! A program is judged twice before it is run: by the interface version it
//! states ([`judge_interface`]), and, when this crate was built from a
//! checkout of the generator's sources ([`source_checkout`]), by whether the
//! program was built from those sources. The code a generator writes is
//! written for the crates of the checkout it was built from, so a program
//! built from other sources writes code the crates beside this one were not
//! written for, and a build that ran it would compile the two together with
//! no word of the difference. The program answers that question itself
//! (`sce-codegen verify-generator --root <checkout>`): it recomputes the
//! digest of the checkout's sources with the function its own build stamped
//! it with, so the two halves of the comparison are one function's, and this
//! crate, which depends on nothing, holds no second copy of it. A program
//! that cannot answer, or answers no, is refused, and nothing lets a build
//! run it anyway.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::{judge_interface, Error, Version};

/// The name of the generator's program.
pub const PROGRAM: &str = "sce-codegen";

/// The variable that names the program to run, before `PATH` is searched.
pub const PROGRAM_VARIABLE: &str = "SCE_CODEGEN";

/// The command of the program that answers whether it was built from the
/// sources in the tree its `--root` names.
pub const VERIFY_COMMAND: &str = "verify-generator";

/// The flag of [`VERIFY_COMMAND`] that has a program built from the tree list
/// the files of the set its digest was taken over, one path a line.
pub const LIST_SOURCES_FLAG: &str = "--list-sources";

/// The manifest of the generator's own package, relative to the root of a
/// checkout: one of the files `sce-codegen verify-generator` reads a
/// checkout of the generator's sources by.
pub const GENERATOR_MANIFEST: &str = "sce-build/Cargo.toml";

/// The lock file of the workspace, at the root of a checkout.
const LOCK_FILE: &str = "Cargo.lock";

/// This file, as the compiler was given it: relative to the root of the
/// workspace being built when this crate is one of its members, absolute
/// when the crate is built from outside it, as a path or a git dependency of
/// another workspace is. Never a path this crate fixes itself: a path taken
/// at compile time is the build machine's.
const THIS_FILE: &str = file!();

/// A `sce-codegen` program whose interface version this crate knows, and,
/// when this crate was built from a checkout of the generator's sources,
/// that was built from them.
#[derive(Clone, Debug)]
pub struct Generator {
    program: PathBuf,
    version: Version,
    interface: u32,
    checkout: Option<PathBuf>,
    sources: Vec<PathBuf>,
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
    /// states no interface version or one this crate does not know; then,
    /// when this crate was built from a checkout of the generator's sources
    /// ([`source_checkout`]), refused unless it answers that it was built
    /// from them.
    pub fn at(program: impl Into<PathBuf>) -> Result<Self, Error> {
        Self::judged(program.into(), source_checkout())
    }

    /// [`Generator::at`], the program held to the sources in `checkout`
    /// when one is named.
    fn judged(program: PathBuf, checkout: Option<PathBuf>) -> Result<Self, Error> {
        let arguments = [OsString::from("--version")];
        let output = run(&program, &arguments)?;
        if !output.status.success() {
            return Err(refused(&program, &arguments, &output));
        }
        let version = Version::parse(&String::from_utf8_lossy(&output.stdout));
        let interface = judge_interface(&program, &version)?;
        let sources = match &checkout {
            Some(checkout) => judge_sources(&program, &version, checkout)?,
            None => Vec::new(),
        };
        Ok(Self {
            program,
            version,
            interface,
            checkout,
            sources,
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

    /// The checkout whose sources the program was built from, as it
    /// answered; none when this crate was built from no checkout of the
    /// generator's sources, and the program was judged by its interface
    /// alone.
    pub fn checkout(&self) -> Option<&Path> {
        self.checkout.as_deref()
    }

    /// The files of [`Generator::checkout`] the program was built from, as it
    /// listed them: the set the digest it was judged by is taken over. None
    /// when it was judged by its interface alone.
    pub fn sources(&self) -> &[PathBuf] {
        &self.sources
    }

    /// What a build that runs the program watches of it: the program itself
    /// when it is a file, and each of [`Generator::sources`], so that the
    /// build runs again, and judges again, when the program is rebuilt or a
    /// source of the generator changes under it.
    pub fn watched(&self) -> Vec<PathBuf> {
        let mut watched = Vec::with_capacity(self.sources.len() + 1);
        if self.program.is_file() {
            watched.push(self.program.clone());
        }
        watched.extend(self.sources.iter().cloned());
        watched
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

/// The checkout of the generator's sources this crate was built from, or
/// none.
///
/// It is the directory above this crate's own when that directory holds the
/// workspace's lock file and the generator's package
/// ([`GENERATOR_MANIFEST`]): this repository, or a checkout of it a path or a
/// git dependency names. A copy of the crate unpacked from a registry or by
/// `cargo vendor` sits beside no lock file, and was built from no checkout:
/// a program it runs is judged by its interface alone, as an installed SCE's
/// CMake module judges one (`cmake/SCEFindCodegen.cmake`).
///
/// Where this crate is comes from the name the compiler was given its file
/// by (`file!()`). An absolute name is the file. A relative one is taken
/// under the workspace being built, found above the package Cargo runs this
/// process for (`CARGO_MANIFEST_DIR`, which Cargo gives a build script and a
/// test) or above the working directory.
pub fn source_checkout() -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Some(package) = std::env::var_os("CARGO_MANIFEST_DIR") {
        starts.push(PathBuf::from(package));
    }
    if let Ok(dir) = std::env::current_dir() {
        starts.push(dir);
    }
    checkout_of(Path::new(THIS_FILE), &starts)
}

/// The checkout that holds `source`, a file of this crate's `src` as the
/// compiler named it: the directory above the crate's own, when it holds
/// [`LOCK_FILE`] and [`GENERATOR_MANIFEST`]. An absolute `source` is looked
/// for where it names; a relative one in the first directory at or above
/// one of `starts`, in their order, that holds it. A name that is found
/// nowhere names no checkout.
fn checkout_of(source: &Path, starts: &[PathBuf]) -> Option<PathBuf> {
    let file = if source.is_absolute() {
        Some(source.to_path_buf()).filter(|file| file.is_file())
    } else {
        starts
            .iter()
            .flat_map(|start| start.ancestors())
            .map(|dir| dir.join(source))
            .find(|file| file.is_file())
    }?;
    let checkout = file.parent()?.parent()?.parent()?;
    (checkout.join(LOCK_FILE).is_file() && checkout.join(GENERATOR_MANIFEST).is_file())
        .then(|| checkout.to_path_buf())
}

/// Refuse `program`, which said `version` of itself, unless it answers that
/// it was built from the sources in `checkout`, and return the files of the
/// set its digest is taken over, as it lists them. Any answer but yes is a
/// refusal: one that the sources differ, one that it cannot tell (a program
/// built where its sources could not be read carries no digest of them), and
/// one from a program that does not know the question.
fn judge_sources(
    program: &Path,
    version: &Version,
    checkout: &Path,
) -> Result<Vec<PathBuf>, Error> {
    let arguments = [
        OsString::from(VERIFY_COMMAND),
        OsString::from("--root"),
        checkout.into(),
        OsString::from(LIST_SOURCES_FLAG),
    ];
    let output = run(program, &arguments)?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect());
    }
    Err(Error::NotFromCheckout {
        program: program.to_path_buf(),
        revision: version.revision.clone(),
        checkout: checkout.to_path_buf(),
        said: String::from_utf8_lossy(&output.stderr)
            .trim_end()
            .to_string(),
    })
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

    /// The checkout is the directory above the crate's own when it holds the
    /// workspace's lock and the generator's package, and only then: a copy
    /// beside neither (a registry's) or beside a lock alone (a workspace that
    /// took the crate in) is built from none. A name that is no file, as a
    /// remapped one is, names none.
    #[test]
    fn a_checkout_is_the_workspace_above_the_crate_that_holds_the_generators_package() {
        let scratch = Scratch::new("checkout");
        let repo = scratch.path().join("repo");
        let source = scratch.file("repo/sce-codegen-build/src/generator.rs", "");
        assert_eq!(checkout_of(&source, &[]), None);
        scratch.file(&format!("repo/{LOCK_FILE}"), "");
        assert_eq!(checkout_of(&source, &[]), None);
        scratch.file(&format!("repo/{GENERATOR_MANIFEST}"), "");
        assert_eq!(checkout_of(&source, &[]), Some(repo));
        assert_eq!(
            checkout_of(
                &scratch
                    .path()
                    .join("gone/sce-codegen-build/src/generator.rs"),
                &[]
            ),
            None
        );
    }

    /// A relative name is found above the first start that leads to it, the
    /// package Cargo runs the process for or the working directory, whether
    /// the crate sits at the workspace's root or below it; one found above
    /// no start names no checkout.
    #[test]
    fn a_relative_name_is_found_above_where_the_process_runs() {
        let scratch = Scratch::new("relative");
        let repo = scratch.path().join("repo");
        scratch.file("repo/sce-codegen-build/src/generator.rs", "");
        scratch.file(&format!("repo/{LOCK_FILE}"), "");
        scratch.file(&format!("repo/{GENERATOR_MANIFEST}"), "");
        let vendored = scratch.path().join("outer/vendor/sce");
        scratch.file("outer/vendor/sce/sce-codegen-build/src/generator.rs", "");
        scratch.file(&format!("outer/vendor/sce/{LOCK_FILE}"), "");
        scratch.file(&format!("outer/vendor/sce/{GENERATOR_MANIFEST}"), "");
        let elsewhere = scratch.path().join("elsewhere");

        let at_root = Path::new("sce-codegen-build/src/generator.rs");
        assert_eq!(
            checkout_of(at_root, &[elsewhere.clone(), repo.join("tests/consumer")]),
            Some(repo)
        );
        assert_eq!(checkout_of(at_root, &[elsewhere]), None);
        assert_eq!(checkout_of(at_root, &[]), None);

        let below = Path::new("vendor/sce/sce-codegen-build/src/generator.rs");
        assert_eq!(
            checkout_of(below, &[scratch.path().join("outer/app")]),
            Some(vendored)
        );
    }

    /// This crate's own tests are built from the checkout the crate is a
    /// member of, so a program they run is held to its sources.
    #[test]
    fn this_crate_is_built_from_the_checkout_it_is_a_member_of() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(source_checkout(), manifest.parent().map(Path::to_path_buf));
    }
}
