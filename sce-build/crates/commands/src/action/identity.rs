// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which generator an action names (ADR 0097, answer 1): the digest of its
//! source closure, the compiler that builds it and how it is built, never the
//! digest of its binary; and, for a generator that serves a checkout other
//! than its own source tree, the digest of the run-time files it carries
//! (ADR 0097, amendment of 2026-11-29).
//!
//! A binary's bytes are not reproducible across hosts, so a key over them
//! would give every machine a cache of its own; the sources, the toolchain and
//! the build settings are what decide what the binary does, and two machines
//! that agree on them run the same generator. A key computed from them needs
//! no generator built, so a machine with a warm cache takes every output
//! without building one.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::reapi::Property;
use crate::generator_witness::{self, Scope};

/// The features this generator is built with. The defaults themselves are in
/// `sce-build/Cargo.toml`, a witness member, so a change to them moves the
/// source digest.
pub use crate::GENERATOR_FEATURES;

/// The profile this generator is built in, by the one thing of a profile that
/// can change what a run does, whether it asserts: `debug` for the build every
/// path of this repository makes and the locators look for first
/// (`scripts/lib/sce_codegen.sh`), `release` for one without debug assertions.
pub const GENERATOR_PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// The value of the `sce.generator.run-time` property for a generator whose
/// runs read its run-time files from the checkout ([`RunTime::InInputRoot`]).
pub const RUN_TIME_IN_INPUT_ROOT: &str = "input-root";

/// Where the runs of a generator read its run-time files, the template tree
/// and the schemas (`generator_witness::RUN_TIME_TREE`, `RUN_TIME_SCHEMAS`),
/// and so how an action names them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunTime {
    /// From the checkout, which holds the generator's sources: each file a
    /// generation reads of them is in that generation's input root, so the
    /// generator's name holds none of them.
    InInputRoot,
    /// The copies compiled into the generator, by the digest `build.rs` took
    /// of them ([`crate::GENERATOR_RUN_TIME_DIGEST`]): the checkout holds no
    /// such files, and a run reads none from it (`crate::run_time_files`).
    CompiledIn(String),
}

impl RunTime {
    /// The value an action's `sce.generator.run-time` property holds.
    pub fn property_value(&self) -> &str {
        match self {
            RunTime::InInputRoot => RUN_TIME_IN_INPUT_ROOT,
            RunTime::CompiledIn(digest) => digest.as_str(),
        }
    }
}

/// The generator an action is run by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratorIdentity {
    /// [`generator_witness::digest_hex`] of the checkout when it holds the
    /// generator's sources, else the digest the generator carries
    /// ([`crate::GENERATOR_SOURCE_DIGEST`]). It is of the sources that generate
    /// ([`Scope::Generation`]) and of no judge's, the figures' or the TTCN-3
    /// export's: every action is run with `--reads`, which the commands of those
    /// refuse (`cli::Program::reads_refusal`), so no action is of one.
    pub source_digest: String,
    /// Where its runs read its run-time files.
    pub run_time: RunTime,
    /// The compiler's `release`, `commit-hash` and `host`, from `rustc -vV`.
    pub rustc: String,
    /// The operating system the generator runs on (REAPI's `OSFamily`).
    pub os_family: String,
}

/// Why the generator of a checkout cannot be named.
#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("the generator's source closure could not be read: {0}")]
    Witness(#[from] generator_witness::WitnessError),
    #[error(
        "`{rustc} -vV` could not be run ({detail}); the compiler that builds the generator \
         is part of every action key, and a machine without one cannot compute a key"
    )]
    NoCompiler { rustc: String, detail: String },
    #[error("`{rustc} -vV` printed no `{field}:` line, so the compiler cannot be named")]
    CompilerUnnamed { rustc: String, field: &'static str },
    #[error(
        "the checkout at {root} does not hold the generator's sources, so the generator that \
         serves it is named by the source digest it carries, and this one carries none: its \
         build could not read its source closure. A key from it would name every such build \
         alike; build it from a whole checkout of its sources (a git dependency is one)"
    )]
    Unwitnessed { root: PathBuf },
}

impl GeneratorIdentity {
    /// The generator that runs on the checkout at `root`, which is this
    /// program or one built from its sources, with the compiler `cargo` would
    /// use: `$RUSTC` when it is set, else `rustc`.
    ///
    /// What names it depends on the checkout ([`named_generator`]): a
    /// checkout that holds the generator's sources names the generator they
    /// build, and any other checkout is served by this one, named by what it
    /// carries.
    pub fn of_checkout(root: &Path) -> Result<GeneratorIdentity, IdentityError> {
        let (source_digest, run_time) = named_generator(
            root,
            crate::GENERATOR_SOURCE_DIGEST,
            crate::GENERATOR_RUN_TIME_DIGEST,
        )?;
        let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
        let output =
            Command::new(&rustc)
                .arg("-vV")
                .output()
                .map_err(|e| IdentityError::NoCompiler {
                    rustc: rustc.clone(),
                    detail: e.to_string(),
                })?;
        if !output.status.success() {
            return Err(IdentityError::NoCompiler {
                rustc,
                detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(GeneratorIdentity {
            source_digest,
            run_time,
            rustc: compiler_name(&text).map_err(|field| IdentityError::CompilerUnnamed {
                rustc: rustc.clone(),
                field,
            })?,
            os_family: std::env::consts::OS.to_string(),
        })
    }

    /// The identity as REAPI platform properties, the part of an action that
    /// says what runs it.
    pub fn properties(&self) -> Vec<Property> {
        let property = |name: &str, value: &str| Property {
            name: name.to_string(),
            value: value.to_string(),
        };
        vec![
            property("OSFamily", &self.os_family),
            property("sce.generator.features", GENERATOR_FEATURES),
            property("sce.generator.profile", GENERATOR_PROFILE),
            property("sce.generator.run-time", self.run_time.property_value()),
            property("sce.generator.rustc", &self.rustc),
            property("sce.generator.source", &self.source_digest),
        ]
    }
}

/// The source digest and the run-time files of the generator that runs on the
/// checkout at `root`, for a program that carries `carried_source` and
/// `carried_run_time` (its [`crate::GENERATOR_SOURCE_DIGEST`] and
/// [`crate::GENERATOR_RUN_TIME_DIGEST`]).
///
/// A tool is named by the tool that runs and the files it runs with, never by
/// the tree it is asked about. A checkout that holds the generator's sources
/// ([`generator_witness::holds_generator_sources`]) is that tree, and its
/// generator is the one its sources build: the digest of the checkout, which a
/// program built from other sources is refused for, its run-time files read
/// from the checkout as inputs of each generation. A checkout that does not is
/// served by this program: named by the source digest it carries, and its
/// run-time files by the digest of the copies it carries. A program that
/// carries no source digest ([`generator_witness::DIGEST_UNAVAILABLE`]) cannot
/// serve one, since every such program would share the key.
fn named_generator(
    root: &Path,
    carried_source: &str,
    carried_run_time: &str,
) -> Result<(String, RunTime), IdentityError> {
    if generator_witness::holds_generator_sources(root) {
        return Ok((
            generator_witness::digest_hex(root, Scope::Generation)?,
            RunTime::InInputRoot,
        ));
    }
    if carried_source == generator_witness::DIGEST_UNAVAILABLE {
        return Err(IdentityError::Unwitnessed {
            root: root.to_path_buf(),
        });
    }
    Ok((
        carried_source.to_string(),
        RunTime::CompiledIn(carried_run_time.to_string()),
    ))
}

/// The compiler named by the `release`, `commit-hash` and `host` lines of
/// `rustc -vV`, or the first of them that is missing.
fn compiler_name(verbose_version: &str) -> Result<String, &'static str> {
    let field = |name: &'static str| {
        verbose_version
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .map(str::trim)
            .ok_or(name)
    };
    Ok(format!(
        "{} {} {}",
        field("release")?,
        field("commit-hash")?,
        field("host")?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUSTC_VV: &str = "rustc 1.91.0 (f8297e351 2025-10-28)\n\
        binary: rustc\n\
        commit-hash: f8297e351a40c1439a467bbbb6879088047f50b3\n\
        commit-date: 2025-10-28\n\
        host: x86_64-unknown-linux-gnu\n\
        release: 1.91.0\n\
        LLVM version: 21.1.2\n";

    #[test]
    fn the_compiler_is_named_by_release_commit_and_host() {
        assert_eq!(
            compiler_name(RUSTC_VV).unwrap(),
            "1.91.0 f8297e351a40c1439a467bbbb6879088047f50b3 x86_64-unknown-linux-gnu"
        );
    }

    /// A toolchain built from source prints `commit-hash: unknown`; that is
    /// still a name. A line that is absent is not, and is refused rather than
    /// folded into a key as an empty string two compilers would share.
    #[test]
    fn a_missing_line_is_named() {
        let without_host: String = RUSTC_VV
            .lines()
            .filter(|l| !l.starts_with("host"))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(compiler_name(&without_host), Err("host"));
    }

    #[test]
    fn the_identity_names_every_part_as_a_property() {
        let identity = GeneratorIdentity {
            source_digest: "s".into(),
            run_time: RunTime::InInputRoot,
            rustc: "r".into(),
            os_family: "linux".into(),
        };
        let names: Vec<String> = identity.properties().into_iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "OSFamily",
                "sce.generator.features",
                "sce.generator.profile",
                "sce.generator.run-time",
                "sce.generator.rustc",
                "sce.generator.source"
            ]
        );
    }

    /// The run-time property says whether the runs read the checkout's files
    /// or the copies compiled in, and names the copies by their digest.
    #[test]
    fn the_run_time_property_names_where_the_runs_read_their_files() {
        let value = |run_time: RunTime| {
            GeneratorIdentity {
                source_digest: "s".into(),
                run_time,
                rustc: "r".into(),
                os_family: "linux".into(),
            }
            .properties()
            .into_iter()
            .find(|p| p.name == "sce.generator.run-time")
            .map(|p| p.value)
        };
        assert_eq!(
            value(RunTime::InInputRoot).as_deref(),
            Some(RUN_TIME_IN_INPUT_ROOT)
        );
        assert_eq!(value(RunTime::CompiledIn("d".into())).as_deref(), Some("d"));
    }

    /// A checkout without the generator's sources is served by the program,
    /// named by what it carries, wherever the program's own sources are.
    #[test]
    fn a_checkout_without_the_generators_sources_names_the_program_that_serves_it() {
        let consumer = tempfile::tempdir().expect("a checkout");
        assert_eq!(
            named_generator(consumer.path(), "carried", "copies").expect("served"),
            (
                "carried".to_string(),
                RunTime::CompiledIn("copies".to_string())
            )
        );
    }

    /// A program that carries no source digest serves no checkout: every such
    /// program would share the key.
    #[test]
    fn a_program_without_a_source_digest_serves_no_checkout() {
        let consumer = tempfile::tempdir().expect("a checkout");
        let refused = named_generator(
            consumer.path(),
            generator_witness::DIGEST_UNAVAILABLE,
            "copies",
        )
        .expect_err("no digest to name it by");
        assert!(
            matches!(refused, IdentityError::Unwitnessed { .. }),
            "{refused}"
        );
    }

    /// A checkout that holds part of the generator's sources is the
    /// generator's own tree, and the part it lacks is refused rather than
    /// answered by what the program carries.
    #[test]
    fn a_checkout_holding_part_of_the_sources_is_refused_for_the_rest() {
        let partial = tempfile::tempdir().expect("a checkout");
        let manifest = partial.path().join("sce-build/Cargo.toml");
        std::fs::create_dir_all(manifest.parent().expect("a directory")).expect("a directory");
        std::fs::write(&manifest, b"[package]\n").expect("a manifest");
        let refused = named_generator(partial.path(), "carried", "copies")
            .expect_err("the witness is unreadable");
        assert!(matches!(refused, IdentityError::Witness(_)), "{refused}");
    }
}
