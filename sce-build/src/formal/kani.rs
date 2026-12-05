// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of Kani (docs/adr/0170, D4 and D6, and the amendment of
//! order step 3, item 9): the pinned release's `cargo kani` on a crate, and the
//! expansion of the crate by the Rust release that release runs on, which the
//! rule of D5 reads ([`super::seam_rule`]). Each runs with its data, and that
//! of every process it starts, bounded as tlapm's is.
//!
//! What Kani printed is read one harness at a time: whether it reported the
//! harness `VERIFICATION:- SUCCESSFUL`, the covers it counted satisfied, the
//! description of each cover it did not satisfy, and the description of each
//! check that failed. Kani reports a harness whose cover no execution reaches
//! as successful (the fixture `tests/formal/seam_tools`, its row
//! `a_cover_nothing_reaches`), so a cover is read by its status, never from the
//! verdict.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::toolchain::{self, KaniPin};
use super::{run_bounded, FormalError, MemoryLimit, Ran};

/// The version of this reading of Kani's output, a part of every key a
/// discharge of Kani is kept under: a reader that reads the same output
/// otherwise is another key.
pub const READER: &str = "1";

/// What a refusal names the Rust release Kani runs on by.
const RUST: &str = "the Rust release Kani runs on";

/// The variables of the caller's environment a run is given without. Each
/// would have cargo build with another compiler, wrapper, flags, target or
/// target directory than the run names, as a judge run under `cargo test` or
/// a build script inherits them.
const UNSET: &[&str] = &[
    "RUSTC",
    "RUSTC_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
    "RUSTDOC",
    "RUSTUP_TOOLCHAIN",
    "RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "CARGO_BUILD_RUSTFLAGS",
    "CARGO_BUILD_RUSTC",
    "CARGO_BUILD_RUSTC_WRAPPER",
    "CARGO_BUILD_TARGET",
    "CARGO_TARGET_DIR",
    "CARGO_MAKEFLAGS",
    "MAKEFLAGS",
    "MFLAGS",
];

/// What a run of Kani, or of the compiler it starts, prints when it ran out of
/// the memory it was given: CBMC's and the C++ runtime's, the C library's and
/// the Rust runtime's. CBMC run alone prints the same (`super::cbmc`).
pub(super) const OUT_OF_MEMORY: [&str; 4] = [
    "Out of memory",
    "std::bad_alloc",
    "Cannot allocate memory",
    "memory allocation of",
];

static CHECKING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Checking harness (.+?)\.\.\.\s*$").expect("a valid expression"));
static COVERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\*\* (\d+) of (\d+) cover properties satisfied").expect("a valid expression")
});
static CHECK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Check \d+: (.*?)\s*$").expect("a valid expression"));
static STATUS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*- Status: (\S+)").expect("a valid expression"));
static DESCRIPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\s*- Description: "(.*)"\s*$"#).expect("a valid expression"));
static FAILED_CHECK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Failed Checks: (.*?)\s*$").expect("a valid expression"));

/// What Kani printed of one harness.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Harness {
    /// Whether it reported the harness `VERIFICATION:- SUCCESSFUL`; None
    /// where it printed no verdict of it.
    pub verified: Option<bool>,
    /// The covers satisfied and the covers the harness holds, as its summary
    /// counts them.
    pub covers: Option<(u64, u64)>,
    /// The description of each cover not satisfied: unsatisfiable, or never
    /// reached.
    pub unsatisfied: Vec<String>,
    /// The description of each check that failed.
    pub failed: Vec<String>,
}

impl Harness {
    /// Whether every cover the harness holds was satisfied.
    pub fn covered(&self) -> bool {
        self.unsatisfied.is_empty()
            && self
                .covers
                .is_some_and(|(satisfied, held)| satisfied == held)
    }
}

/// What one run of Kani printed, by harness.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// Each harness Kani checked, by the name it printed.
    pub harnesses: BTreeMap<String, Harness>,
    /// Whether it ran out of the memory it was given.
    pub out_of_memory: bool,
}

impl Reading {
    /// The harness of `name`, a path whose last segments are the ones Kani
    /// printed; None where Kani checked no harness of it.
    pub fn harness(&self, name: &str) -> Option<&Harness> {
        let suffix = format!("::{name}");
        self.harnesses
            .iter()
            .find(|(printed, _)| printed.as_str() == name || printed.ends_with(&suffix))
            .map(|(_, harness)| harness)
    }

    /// Whether the crate built: Kani checks no harness of a crate that does
    /// not.
    pub fn built(&self) -> bool {
        !self.harnesses.is_empty()
    }
}

/// Read what a run of Kani printed.
pub fn read_output(text: &str) -> Reading {
    let mut reading = Reading {
        out_of_memory: OUT_OF_MEMORY.iter().any(|said| text.contains(said)),
        ..Reading::default()
    };
    let mut current: Option<String> = None;
    // The check being read: its name, and its status once read.
    let mut check: Option<(String, Option<String>)> = None;
    for line in text.lines() {
        if let Some(found) = CHECKING.captures(line) {
            let name = found[1].to_string();
            reading.harnesses.entry(name.clone()).or_default();
            current = Some(name);
            check = None;
            continue;
        }
        let Some(harness) = current
            .as_ref()
            .and_then(|name| reading.harnesses.get_mut(name))
        else {
            continue;
        };
        if line.contains("VERIFICATION:- SUCCESSFUL") {
            harness.verified = Some(true);
        } else if line.contains("VERIFICATION:- FAILED") {
            harness.verified = Some(false);
        } else if let Some(found) = COVERS.captures(line) {
            harness.covers = found[1].parse().ok().zip(found[2].parse().ok());
        } else if let Some(found) = CHECK.captures(line) {
            check = Some((found[1].to_string(), None));
        } else if let Some(found) = STATUS.captures(line) {
            if let Some((_, status)) = check.as_mut() {
                *status = Some(found[1].to_string());
            }
        } else if let Some(found) = DESCRIPTION.captures(line) {
            if let Some((name, Some(status))) = check.take() {
                let description = found[1].to_string();
                let cover = name.contains(".cover") || status.starts_with("SATISFI");
                if cover && status != "SATISFIED" {
                    harness.unsatisfied.push(description);
                } else if !cover && status == "FAILURE" && !harness.failed.contains(&description) {
                    harness.failed.push(description);
                }
            }
        } else if let Some(found) = FAILED_CHECK.captures(line) {
            let description = found[1].to_string();
            if !harness.failed.contains(&description) {
                harness.failed.push(description);
            }
        }
    }
    reading
}

/// The crate as the toolchain expanded it, or why it could not.
#[derive(Debug, Clone)]
pub struct Expansion {
    /// The expanded crate; None where the expansion failed.
    pub expanded: Option<String>,
    /// What cargo and the compiler said.
    pub messages: String,
}

/// The pinned Kani, found, and the bound each run of it is given.
#[derive(Debug, Clone)]
pub struct Kani {
    cargo_kani: PathBuf,
    rust: PathBuf,
    megabytes: u64,
}

impl Kani {
    /// The pinned Kani and the Rust release it runs on, found, each run given
    /// `megabytes` of data for each process.
    pub fn admitted(pin: &KaniPin, megabytes: u64) -> Result<Self, FormalError> {
        let kani = toolchain::admitted_kani(pin)?;
        let cargo_kani = kani.with_file_name("cargo-kani");
        if !cargo_kani.is_file() {
            return Err(FormalError::ToolUnavailable {
                tool: "Kani".to_string(),
                detail: format!(
                    "no cargo-kani at {}: sce-codegen formal install",
                    cargo_kani.display()
                ),
            });
        }
        Ok(Self {
            cargo_kani,
            rust: toolchain::kani_rust_place(pin)?,
            megabytes,
        })
    }

    /// The program `cargo` of the Rust release Kani runs on.
    pub fn cargo(&self) -> PathBuf {
        self.rust.join("bin").join("cargo")
    }

    /// The refusal of a run of `tool` that ran out of the memory it was
    /// given.
    fn out_of_memory(&self, tool: &str) -> FormalError {
        FormalError::OutOfMemory {
            tool: tool.to_string(),
            limit: MemoryLimit::Process {
                megabytes: self.megabytes,
            },
        }
    }

    /// The environment of every run: in `dir`, building into `target`, with
    /// nothing of the caller's that chooses another compiler.
    fn environment(command: &mut Command, dir: &Path, target: &Path) {
        command.current_dir(dir);
        for name in UNSET {
            command.env_remove(name);
        }
        command.env("CARGO_TARGET_DIR", target);
    }

    /// Run the `cargo` of the Rust release Kani runs on with `args` in `dir`,
    /// building into `target`, that release's programs first on the search
    /// path and its `rustc` the compiler.
    fn cargo_run(&self, dir: &Path, target: &Path, args: &[&str]) -> Result<Ran, FormalError> {
        let bin = self.rust.join("bin");
        let inherited = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(bin.clone()).chain(std::env::split_paths(&inherited)),
        )
        .map_err(|e| FormalError::ToolUnavailable {
            tool: RUST.to_string(),
            detail: format!("cannot put {} first on the search path: {e}", bin.display()),
        })?;
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let ran = run_bounded(RUST, &self.cargo(), &args, self.megabytes, |command| {
            Self::environment(command, dir, target);
            command.env("PATH", &path).env("RUSTC", bin.join("rustc"));
        })?;
        if OUT_OF_MEMORY.iter().any(|said| ran.stderr.contains(said)) {
            return Err(self.out_of_memory("rustc"));
        }
        Ok(ran)
    }

    /// The library of the crate at `dir` as the Rust release Kani runs on
    /// expands it (`-Zunpretty=expanded`), built into `target`: what the rule
    /// of D5 reads.
    pub fn expand(&self, dir: &Path, target: &Path) -> Result<Expansion, FormalError> {
        let ran = self.cargo_run(
            dir,
            target,
            &[
                "rustc",
                "--lib",
                "--profile=check",
                "--",
                "-Zunpretty=expanded",
            ],
        )?;
        Ok(Expansion {
            expanded: (ran.status == Some(0)).then_some(ran.stdout),
            messages: ran.stderr,
        })
    }

    /// What cargo reads of the crate at `dir` and of every package it is built
    /// from (`cargo metadata`), resolved into `target`.
    pub fn metadata(&self, dir: &Path, target: &Path) -> Result<Value, FormalError> {
        let ran = self.cargo_run(dir, target, &["metadata", "--format-version", "1"])?;
        if ran.status != Some(0) {
            return Err(FormalError::ToolUnavailable {
                tool: "cargo metadata".to_string(),
                detail: format!("in {}: {}", dir.display(), ran.stderr.trim()),
            });
        }
        serde_json::from_str(&ran.stdout).map_err(|e| FormalError::ToolUnavailable {
            tool: "cargo metadata".to_string(),
            detail: format!("printed no metadata of {}: {e}", dir.display()),
        })
    }

    /// Run every harness of the crate at `dir` whose name holds `harnesses`,
    /// built into `target`, and read what Kani printed; with the whole of it,
    /// which a record digests and the judge keeps.
    pub fn prove(
        &self,
        dir: &Path,
        target: &Path,
        harnesses: &str,
    ) -> Result<(Reading, String), FormalError> {
        let args = vec!["--harness".to_string(), harnesses.to_string()];
        let ran = run_bounded("Kani", &self.cargo_kani, &args, self.megabytes, |command| {
            Self::environment(command, dir, target);
        })?;
        let output = format!("{}\n{}", ran.stdout, ran.stderr);
        let reading = read_output(&output);
        if reading.out_of_memory {
            return Err(self.out_of_memory("Kani"));
        }
        Ok((reading, output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two harnesses as Kani 0.68 prints them: the init, which holds with
    /// both covers satisfied, and an operation, whose postcondition fails
    /// and one of whose covers no execution reaches.
    const PRINTED: &str = "\
Kani Rust Verifier 0.68.0 (cargo plugin)
Checking harness link_tx_bodies::sce_seam_proof::init...
CBMC 6.7.1 (cbmc-6.7.1)

RESULTS:
Check 1: link_tx_bodies::sce_seam_proof::init.assertion.1
\t - Status: SUCCESS
\t - Description: \"the init establishes the invariant\"
\t - Location: src/sce_seam_proof.rs:210:9 in function link_tx_bodies::sce_seam_proof::init

Check 2: link_tx_bodies::sce_seam_proof::init.cover.1
\t - Status: SATISFIED
\t - Description: \"init reached\"
\t - Location: src/sce_seam_proof.rs:195:5 in function link_tx_bodies::sce_seam_proof::init

Check 3: link_tx_bodies::sce_seam_proof::init.cover.2
\t - Status: SATISFIED
\t - Description: \"init succeeds\"
\t - Location: src/sce_seam_proof.rs:210:9 in function link_tx_bodies::sce_seam_proof::init


SUMMARY:
 ** 0 of 1 failed

 ** 2 of 2 cover properties satisfied


VERIFICATION:- SUCCESSFUL
Verification Time: 0.41s

Checking harness link_tx_bodies::sce_seam_proof::operation_tx...
CBMC 6.7.1 (cbmc-6.7.1)

RESULTS:
Check 1: link_tx_bodies::sce_seam_proof::operation_tx.assertion.1
\t - Status: FAILURE
\t - Description: \"the operation `tx` ensures `result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)`\"
\t - Location: src/sce_seam_proof.rs:255:5 in function link_tx_bodies::sce_seam_proof::operation_tx

Check 2: link_tx_bodies::sce_seam_proof::operation_tx.cover.1
\t - Status: SATISFIED
\t - Description: \"tx reached\"
\t - Location: src/sce_seam_proof.rs:244:5 in function link_tx_bodies::sce_seam_proof::operation_tx

Check 3: link_tx_bodies::sce_seam_proof::operation_tx.cover.2
\t - Status: UNSATISFIABLE
\t - Description: \"tx answers `dropped`\"
\t - Location: src/sce_seam_proof.rs:261:5 in function link_tx_bodies::sce_seam_proof::operation_tx


SUMMARY:
 ** 1 of 1 failed
Failed Checks: the operation `tx` ensures `result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)`
 File: \"src/sce_seam_proof.rs\", line 255, in link_tx_bodies::sce_seam_proof::operation_tx

 ** 1 of 2 cover properties satisfied


VERIFICATION:- FAILED
Verification Time: 0.52s

Summary:
Verification failed for - link_tx_bodies::sce_seam_proof::operation_tx
Complete - 1 successfully verified harnesses, 1 failures, 2 total.
";

    /// Turns red if a harness is read under another name, its verdict or
    /// its count of covers misread, a cover Kani did not satisfy read as
    /// satisfied, or a failed check named twice or not at all.
    #[test]
    fn each_harness_is_read_with_its_verdict_and_its_covers() {
        let reading = read_output(PRINTED);
        assert!(reading.built());
        assert!(!reading.out_of_memory);
        let init = reading
            .harness("sce_seam_proof::init")
            .expect("the init's harness");
        assert_eq!(init.verified, Some(true));
        assert_eq!(init.covers, Some((2, 2)));
        assert!(init.covered());
        assert!(init.failed.is_empty());
        let tx = reading
            .harness("sce_seam_proof::operation_tx")
            .expect("the operation's harness");
        assert_eq!(tx.verified, Some(false));
        assert_eq!(tx.covers, Some((1, 2)));
        assert_eq!(tx.unsatisfied, ["tx answers `dropped`"]);
        assert!(!tx.covered());
        assert_eq!(
            tx.failed,
            [
                "the operation `tx` ensures `result === tx_result.sent ? world.sent === frame : \
              world.sent === old(world.sent)`"
            ]
        );
        assert_eq!(reading.harness("sce_seam_proof::operation_rx"), None);
        assert_eq!(
            reading.harness("init").map(|h| h.verified),
            Some(Some(true))
        );
    }

    /// Kani reports a harness whose cover no execution reaches as
    /// successful. Turns red if the judge reads such a harness as covered.
    #[test]
    fn a_cover_nothing_reaches_is_not_covered_though_the_harness_holds() {
        let printed = "\
Checking harness sce_seam_proof::operation_tx...
Check 1: sce_seam_proof::operation_tx.cover.1
\t - Status: UNSATISFIABLE
\t - Description: \"tx reached\"
 ** 0 of 1 cover properties satisfied
VERIFICATION:- SUCCESSFUL
";
        let reading = read_output(printed);
        let tx = reading
            .harness("sce_seam_proof::operation_tx")
            .expect("read");
        assert_eq!(tx.verified, Some(true));
        assert!(!tx.covered());
        assert_eq!(tx.unsatisfied, ["tx reached"]);
    }

    /// Turns red if a crate that did not build is read as one whose
    /// harnesses ran, or a run out of memory is read as a verdict.
    #[test]
    fn a_crate_that_does_not_build_checks_no_harness_and_memory_is_told() {
        let reading = read_output("error[E0308]: mismatched types\nerror: could not compile\n");
        assert!(!reading.built());
        let reading = read_output("Checking harness sce_seam_proof::init...\nOut of memory\n");
        assert!(reading.out_of_memory);
    }
}
