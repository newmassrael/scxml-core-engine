// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a suite runs of a Kotlin module's Gradle build: the jars that build made, taken where its
//! record says that they were built from this tree.
//!
//! Only Gradle resolves what the statechart runtime and the JVM programs the suites start are built
//! with, so a suite cannot build them itself, and a module's build directory holds the jars of
//! whatever tree the checkout held when Gradle last ran: a checkout that is used again keeps them. A
//! suite that took the jar lying there judged this tree's code by another tree's. So the build
//! writes what it made and what it made it from (`gradle/sce-product-record.gradle.kts`), and
//! [`jars`] holds that to the tree the suite stands in, as `sce-codegen verify-generator` holds the
//! generator to it.
//!
//! A build of another tree is no build of this one. The caller treats both alike: it skips and says
//! which command builds the jars, and fails where `SCE_REQUIRE_TOOLS` says that the check ran.
//!
//! The tests of this package and of `sce-build` have this file as a module of the library they
//! link. A test of another package includes it by its path (`#[path = ...] mod kotlin_product;`) and
//! has `sha2` among its dependencies: what the answer rests on is one procedure, and none of those
//! two packages' tests may include a file by a path (`workflow_trigger_coverage`), so the file is
//! here.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Where a module's build writes its record, below the module's directory.
pub const RECORD: &str = "build/sce-product-record.txt";

/// The Gradle task of a module that builds what the suites run of it and writes [`RECORD`].
pub const TASK: &str = "recordProduct";

/// What a refusal says to run that task with: Gradle on a JDK the build can run on. `./gradlew`
/// alone takes the machine's own, and on JDK 25 it ends before it reads the build, with a message
/// that names no JDK.
pub const GRADLE: &str = "scripts/gradlew-on-ci-jdk.sh";

/// The first line of a record, which names its form.
pub const FORM: &str = "sce-product-record 1";

/// The jars the Gradle build of `module`, a directory of the checkout at `checkout`, made for a
/// suite to run, in the order of their classpath: those its record names, where every source the
/// record names is in the checkout as the build read it, no other file is among them, and each jar
/// is the one the build made. The digest of the generator is given for a module that compiles code
/// the generator wrote (`sce_build::GENERATOR_SOURCE_DIGEST`), and has to be the one that wrote it.
///
/// Anything else is refused by what differs, with the command that builds the jars.
///
/// # Panics
///
/// When the settings of the build give no project the directory `module`.
pub fn jars(
    checkout: &Path,
    module: &str,
    generator: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let file = format!("{module}/{RECORD}");
    let built = match std::fs::read_to_string(checkout.join(&file)) {
        Ok(text) => Record::parse(&text)
            .map_err(|why| format!("{file} {why}"))
            .and_then(|record| record.jars_of(checkout, generator)),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(format!("{file} is not there")),
        Err(e) => Err(format!("{file} cannot be read: {e}")),
    };
    built.map_err(|why| {
        format!(
            "{module} is not built from this tree: {why} (run `{GRADLE} {}:{TASK}`)",
            project_of(checkout, module)
        )
    })
}

/// The path Gradle has the project of the directory `module` under, which the settings of the build
/// state.
///
/// # Panics
///
/// When they state none.
pub fn project_of(checkout: &Path, module: &str) -> String {
    let settings = std::fs::read_to_string(checkout.join("settings.gradle.kts"))
        .expect("the checkout has a settings.gradle.kts");
    settings
        .lines()
        .find_map(|line| {
            let (project, directory) = line
                .trim()
                .strip_prefix("project(\"")?
                .split_once("\").projectDir = file(\"")?;
            (directory.strip_suffix("\")")? == module).then(|| project.to_string())
        })
        .unwrap_or_else(|| panic!("settings.gradle.kts gives no project the directory {module}"))
}

/// A record as a module's build writes it (`gradle/sce-product-record.gradle.kts` says what each
/// line means). A path is from the root of the checkout, or absolute.
#[derive(Default)]
struct Record {
    generators: Vec<String>,
    /// Each jar: its digest and its path.
    jars: Vec<(String, String)>,
    under: Vec<String>,
    apart: BTreeSet<String>,
    /// The digest of each source, by its path.
    sources: BTreeMap<String, String>,
}

impl Record {
    fn parse(text: &str) -> Result<Record, String> {
        let mut lines = text.lines();
        if lines.next() != Some(FORM) {
            return Err(format!("is not of the form `{FORM}`"));
        }
        let mut record = Record::default();
        for line in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            match fields.as_slice() {
                ["generator", digest] => record.generators.push(digest.to_string()),
                ["jar", digest, path] => {
                    record.jars.push((digest.to_string(), path.to_string()));
                }
                ["under", directory] => record.under.push(directory.to_string()),
                ["apart", directory] => {
                    record.apart.insert(directory.to_string());
                }
                ["source", digest, path] => {
                    record.sources.insert(path.to_string(), digest.to_string());
                }
                _ => return Err(format!("has a line no record has: {line:?}")),
            }
        }
        if record.jars.is_empty() {
            return Err("names no jar".to_string());
        }
        if record.under.is_empty() || record.sources.is_empty() {
            return Err("names no source".to_string());
        }
        Ok(record)
    }

    /// The jars, where the record holds in `checkout`.
    fn jars_of(&self, checkout: &Path, generator: Option<&str>) -> Result<Vec<PathBuf>, String> {
        let moved = self.moved(checkout)?;
        if let Some((first, others)) = moved.split_first() {
            let others = match others.len() {
                0 => String::new(),
                count => format!(", one of {} files", count + 1),
            };
            return Err(format!("{first} since its build{others}"));
        }
        let given: Vec<&str> = generator.into_iter().collect();
        if self.generators != given {
            return Err(format!(
                "the generator that wrote a part of it is {:?}, and this tree's is {given:?}",
                self.generators
            ));
        }
        self.jars
            .iter()
            .map(|(digest, path)| {
                let jar = checkout.join(path);
                match digest_of(&jar)? {
                    Some(found) if found == *digest => Ok(jar),
                    Some(_) => Err(format!("{path} is not the jar its build made")),
                    None => Err(format!("{path}, which its build made, is gone")),
                }
            })
            .collect()
    }

    /// What is in `checkout` otherwise than the build read it: each source that changed or is gone,
    /// and each file that lies among the sources now and did not.
    fn moved(&self, checkout: &Path) -> Result<Vec<String>, String> {
        let mut moved = Vec::new();
        for (path, digest) in &self.sources {
            match digest_of(&checkout.join(path))? {
                Some(found) if found == *digest => {}
                Some(_) => moved.push(format!("{path} has changed")),
                None => moved.push(format!("{path} is gone")),
            }
        }
        let mut found = BTreeSet::new();
        for directory in &self.under {
            self.files_under(checkout, directory, &mut found)?;
        }
        moved.extend(
            found
                .iter()
                .filter(|path| !self.sources.contains_key(*path))
                .map(|path| format!("{path} is new")),
        );
        Ok(moved)
    }

    /// Every file of `checkout` below `directory` and in none of the directories the record sets
    /// apart, into `found`. A directory that is not there holds none.
    fn files_under(
        &self,
        checkout: &Path,
        directory: &str,
        found: &mut BTreeSet<String>,
    ) -> Result<(), String> {
        if self.apart.contains(directory) {
            return Ok(());
        }
        let unread = |e: std::io::Error| format!("{directory} cannot be read: {e}");
        let entries = match std::fs::read_dir(checkout.join(directory)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(unread(e)),
        };
        for entry in entries {
            let entry = entry.map_err(unread)?;
            let path = format!("{directory}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                self.files_under(checkout, &path, found)?;
            } else {
                found.insert(path);
            }
        }
        Ok(())
    }
}

/// The SHA-256 of the file at `path` in hexadecimal digits, or `None` where there is no file.
fn digest_of(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(sha256(&bytes))),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(format!("{} cannot be read: {e}", path.display())),
    }
}

/// The SHA-256 of `bytes` as a record writes it.
pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
