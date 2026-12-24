// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The packages of a registry a judgement gives cargo, where the run declares
//! what it reads (docs/adr/0238, order step 3).
//!
//! A person's judge leaves a package of crates.io to cargo, which finds it in the
//! account's cargo home or fetches it. A build's judge is given the archive of
//! each instead (`formal seams --crates <DIR>`): `<name>-<version>.crate`, the one
//! file the registry serves of a package and cargo keeps of it. The name says where
//! an archive is, and the checksum the workspace's lock holds is what admits it, as
//! the digest a pin holds admits a tool.
//!
//! An implementation's judgement lays out the packages its unit names and no other
//! ([`Archives::lay_out`]): each unpacked beside the copy of the tree as a source of
//! cargo's kind `directory`, which cargo is told stands for crates.io, by the one
//! configuration of a cargo home of the judgement's own, and told to ask no
//! registry. A package the account lacks is therefore not there for cargo to find,
//! and the body does not build, as with a file.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::formal::discharge::sha256_hex;
use crate::formal::tools::Surroundings;
use crate::formal::units::Package;
use crate::formal::FormalError;

/// How a lock names crates.io.
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The file that makes a directory a package of a source of the kind `directory`,
/// by which cargo holds it to the lock.
const CHECKSUM: &str = ".cargo-checksum.json";

/// The name a package's archive is given, less its extension, and the name of the
/// one directory in it.
fn stem(package: &Package) -> String {
    format!("{}-{}", package.name, package.version)
}

/// The archives a run declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archives {
    /// The directory they are in; None where the run names none.
    dir: Option<PathBuf>,
}

impl Archives {
    /// The ones in `dir`.
    pub fn declared(dir: Option<&Path>) -> Self {
        Self {
            dir: dir.map(Path::to_path_buf),
        }
    }

    /// The bytes of the archive of `package`, held to the lock's checksum; or why
    /// there is none to give.
    fn admitted(&self, package: &Package) -> Result<Vec<u8>, String> {
        let stem = stem(package);
        let locked = match &package.sha256 {
            Some(sha256) if package.source == CRATES_IO => sha256,
            _ => {
                return Err(format!(
                    "{stem} is taken from {}, and what a run declares of a registry is an archive of crates.io",
                    package.source
                ))
            }
        };
        let Some(dir) = &self.dir else {
            return Err(format!("{stem}.crate is declared by no --crates"));
        };
        // A name of the lock is one of a file here, never of a path.
        let named = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
        if !stem.chars().all(named) {
            return Err(format!("{stem:?} is the name of no package"));
        }
        let archive = dir.join(format!("{stem}.crate"));
        let bytes = std::fs::read(&archive).map_err(|e| format!("{}: {e}", archive.display()))?;
        let actual = sha256_hex(&bytes);
        if actual != *locked {
            return Err(format!(
                "{} is not the archive the lock holds (sha256 {actual}, locked {locked})",
                archive.display()
            ));
        }
        Ok(bytes)
    }

    /// Hold every one of `packages` to an archive the run declares, before any body
    /// is judged; every one that has none is said at once, and nothing is judged.
    pub fn hold<'a>(
        &self,
        packages: impl IntoIterator<Item = &'a Package>,
    ) -> Result<(), FormalError> {
        let packages: BTreeSet<&Package> = packages.into_iter().collect();
        let missing: Vec<String> = packages
            .into_iter()
            .filter_map(|package| self.admitted(package).err())
            .collect();
        if missing.is_empty() {
            Ok(())
        } else {
            Err(unavailable(missing.join("; ")))
        }
    }

    /// Lay `packages`, the ones a unit names, out in the directory of `given`, the
    /// closed surroundings of its judgement, and write the configuration of its
    /// cargo home that puts them in the place of crates.io.
    pub fn lay_out(&self, packages: &[Package], given: &Surroundings) -> Result<(), FormalError> {
        let source = given.dir().join("crates");
        let unmade =
            |what: &Path, e: std::io::Error| unavailable(format!("{}: {e}", what.display()));
        std::fs::create_dir_all(&source).map_err(|e| unmade(&source, e))?;
        for package in packages {
            let archive = self.admitted(package).map_err(unavailable)?;
            let place = source.join(stem(package));
            unpack(&archive, &source).map_err(|e| unmade(&place, e))?;
            // The archive was admitted whole, so no file of it is held again.
            let held = serde_json::json!({"files": {}, "package": package.sha256});
            let checksum = place.join(CHECKSUM);
            std::fs::write(&checksum, held.to_string()).map_err(|e| unmade(&checksum, e))?;
        }
        let configuration = given.cargo_home().join("config.toml");
        std::fs::write(&configuration, configured(&source)).map_err(|e| unmade(&configuration, e))
    }
}

/// The configuration of a cargo that takes a package of crates.io from the directory
/// `source` and asks no registry.
fn configured(source: &Path) -> String {
    let source = toml::Value::from(source.to_string_lossy().into_owned());
    format!(
        "[net]\noffline = true\n\n[source.crates-io]\nreplace-with = \"declared\"\n\n\
         [source.declared]\ndirectory = {source}\n"
    )
}

/// The refusal of a run whose packages are not there: no verdict about a body.
fn unavailable(detail: String) -> FormalError {
    FormalError::ToolUnavailable {
        tool: "a package of a registry".to_string(),
        detail,
    }
}

/// Unpack the archive of a package, a gzipped tar, into `into`, as cargo unpacks it.
#[cfg(feature = "cli")]
fn unpack(archive: &[u8], into: &Path) -> std::io::Result<()> {
    tar::Archive::new(flate2::read::GzDecoder::new(archive)).unpack(into)
}

/// The library is built without what unpacks an archive, which the command alone
/// needs.
#[cfg(not(feature = "cli"))]
fn unpack(_archive: &[u8], _into: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "sce-build was built without its feature `cli`, which unpacks a package",
    ))
}

#[cfg(all(test, feature = "cli"))]
mod tests {
    use super::*;
    use crate::formal::tools::Tools;
    use crate::formal::WorkDir;

    /// The archive of a package of one source, as the registry serves one.
    fn archive(name: &str, version: &str, source: &str) -> Vec<u8> {
        let mut packed = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        let manifest =
            format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2021\"\n");
        for (path, text) in [("Cargo.toml", manifest.as_str()), ("src/lib.rs", source)] {
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            header.set_mode(0o644);
            packed
                .append_data(
                    &mut header,
                    format!("{name}-{version}/{path}"),
                    text.as_bytes(),
                )
                .expect("packed");
        }
        packed
            .into_inner()
            .and_then(flate2::write::GzEncoder::finish)
            .expect("compressed")
    }

    fn package(name: &str, version: &str, sha256: &str) -> Package {
        Package {
            name: name.to_string(),
            version: version.to_string(),
            source: CRATES_IO.to_string(),
            sha256: Some(sha256.to_string()),
        }
    }

    /// What a refusal of packages says.
    fn refused(ended: Result<(), FormalError>) -> String {
        match ended {
            Err(FormalError::ToolUnavailable { detail, .. }) => detail,
            other => panic!("nothing is judged, not {other:?}"),
        }
    }

    /// Turns red if a package with no archive, one whose archive is not the one the
    /// lock holds, or one of no registry an archive is kept of is let through, or if
    /// one of them hides another.
    #[test]
    fn a_package_is_admitted_by_the_checksum_of_the_lock() {
        let dir = WorkDir::new("test-crates").expect("a directory");
        let bytes = archive("one", "1.0.0", "");
        std::fs::write(dir.path().join("one-1.0.0.crate"), &bytes).expect("written");
        std::fs::write(dir.path().join("two-1.0.0+x.crate"), &bytes).expect("written");
        let archives = Archives::declared(Some(dir.path()));
        let one = package("one", "1.0.0", &sha256_hex(&bytes));
        archives.hold([&one]).expect("the control");

        let other = package("two", "1.0.0+x", &"0".repeat(64));
        let absent = package("three", "1.0.0", &"0".repeat(64));
        let of_git = Package {
            source: "git+https://example.invalid/four#0".to_string(),
            sha256: None,
            ..package("four", "1.0.0", "")
        };
        let said = refused(archives.hold([&one, &other, &absent, &of_git]));
        for expected in [
            "two-1.0.0+x.crate is not the archive the lock holds",
            "three-1.0.0.crate: ",
            "four-1.0.0 is taken from git+https://example.invalid/four#0",
        ] {
            assert!(said.contains(expected), "{said}");
        }
        assert!(!said.contains("one-1.0.0"), "{said}");
        assert!(
            refused(Archives::declared(None).hold([&one])).contains("declared by no --crates"),
            "a run that names no directory declares no package"
        );
        let outside = package("../one", "1.0.0", &sha256_hex(&bytes));
        assert!(refused(archives.hold([&outside])).contains("the name of no package"));
    }

    /// Turns red if a package is laid out where cargo does not find it, if one the
    /// unit does not name is laid out with it, or if the configuration lets cargo
    /// ask a registry.
    #[test]
    #[cfg(target_os = "linux")]
    fn the_packages_of_a_unit_stand_in_the_place_of_the_registry() {
        let dir = WorkDir::new("test-crates").expect("a directory");
        for name in ["one", "two"] {
            let bytes = archive(name, "1.0.0", "pub const HELD: u8 = 1;\n");
            std::fs::write(dir.path().join(format!("{name}-1.0.0.crate")), bytes).expect("written");
        }
        let tools = WorkDir::new("test-tools").expect("a directory");
        let own = WorkDir::new("test-surroundings").expect("a directory");
        let given = Tools::declared(tools.path())
            .expect("the tools")
            .surroundings(own.path())
            .expect("laid out");
        let bytes = std::fs::read(dir.path().join("one-1.0.0.crate")).expect("read");
        let one = package("one", "1.0.0", &sha256_hex(&bytes));
        Archives::declared(Some(dir.path()))
            .lay_out(std::slice::from_ref(&one), &given)
            .expect("laid out");
        let source = own.path().join("crates");
        let held: Vec<String> = std::fs::read_dir(&source)
            .expect("a directory")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(held, ["one-1.0.0"]);
        assert_eq!(
            std::fs::read_to_string(source.join("one-1.0.0/src/lib.rs")).expect("read"),
            "pub const HELD: u8 = 1;\n"
        );
        let checksum: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(source.join("one-1.0.0").join(CHECKSUM)).expect("read"),
        )
        .expect("JSON");
        assert_eq!(
            checksum["package"].as_str(),
            one.sha256.as_deref(),
            "cargo holds a package of a directory to the lock by this"
        );
        let configuration: toml::Table =
            std::fs::read_to_string(given.cargo_home().join("config.toml"))
                .expect("read")
                .parse()
                .expect("TOML");
        assert_eq!(configuration["net"]["offline"].as_bool(), Some(true));
        let replaced = configuration["source"]["crates-io"]["replace-with"]
            .as_str()
            .expect("a name");
        assert_eq!(
            configuration["source"][replaced]["directory"].as_str(),
            source.to_str()
        );
    }
}
