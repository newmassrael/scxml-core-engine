// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one runner of CBMC (docs/adr/0170, D4 and D6, and the amendment of
//! order step 4): the pinned release's `goto-cc`, which compiles a C11 body and
//! its harness into one goto program; `goto-instrument`, which prints that
//! program for the rule of D5 to read (`super::seam_rule_c11`); and `cbmc`,
//! which checks each function of the harness. Each runs with the programs of
//! the release first on the search path, as its package's `bin/cbmc` runs, and
//! with its data, and that of every process it starts, bounded as Kani's is.
//!
//! Each function of a harness is checked twice: once for its properties, its
//! assertions and the checks CBMC adds of bounds, pointers, overflow,
//! conversion, shifts and leaks, with every loop unwound to the harness's
//! bound and asserted to end within it; once for its covers, by `--cover
//! cover`, of the program compiled with them. What CBMC printed of the two is
//! read into the one reading of a harness the judge reads Kani by
//! ([`super::kani::Harness`]): whether CBMC reported `VERIFICATION
//! SUCCESSFUL`, the description of each property that did not hold, and each
//! cover goal of the function and whether a trace satisfied it, which CBMC
//! numbers in the order the function holds them and the harness names in the
//! same order.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::kani::{Harness, OUT_OF_MEMORY};
use super::toolchain::{self, CbmcPin};
use super::tools::{Surroundings, Tools};
use super::{run_bounded, FormalError, MemoryLimit, Ran};

/// The version of this reading of CBMC's output, a part of every key a
/// discharge of CBMC is kept under: a reader that reads the same output
/// otherwise is another key.
pub const READER: &str = "1";

/// The macro a harness's covers are compiled in by
/// (`forge/c/seam_harness.c.jinja2`).
pub const COVERS_DEFINE: &str = "SCE_SEAM_PROOF_COVERS";

/// The programs of the release a judge runs.
const PROGRAMS: [&str; 3] = ["cbmc", "goto-cc", "goto-instrument"];

/// The checks every run of the properties makes beside the harness's own
/// assertions.
const CHECKS: &[&str] = &[
    "--bounds-check",
    "--pointer-check",
    "--pointer-overflow-check",
    "--signed-overflow-check",
    "--conversion-check",
    "--undefined-shift-check",
    "--memory-leak-check",
];

static PROPERTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[([^\]]+)\] (?:line \d+ )?(.*): (SUCCESS|FAILURE|UNKNOWN|ERROR)\s*$")
        .expect("a valid expression")
});
static GOAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[([^\]]+)\] (.*): (SATISFIED|FAILED)\s*$").expect("a valid expression")
});

/// Read what CBMC printed of the properties of one function into `harness`:
/// its verdict, and the description of each property that did not hold, with
/// the status of one CBMC could not decide.
pub fn read_properties(text: &str, harness: &mut Harness) {
    for line in text.lines().map(str::trim) {
        if line.contains("VERIFICATION SUCCESSFUL") {
            harness.verified = Some(true);
        } else if line.contains("VERIFICATION FAILED") {
            harness.verified = Some(false);
        } else if let Some(found) = PROPERTY.captures(line) {
            let description = match &found[3] {
                "SUCCESS" => continue,
                "FAILURE" => found[2].to_string(),
                other => format!("{}: {other}", &found[2]),
            };
            if !harness.failed.contains(&description) {
                harness.failed.push(description);
            }
        }
    }
}

/// Read what CBMC printed of the covers of `function` into `harness`: each
/// goal of the function by its number, the goals of every other function left
/// out, and each one no trace satisfied by what `messages`, the harness's
/// covers in order, says of it. A count of goals not the harness's is itself a
/// cover not satisfied, since no goal is then read by its message.
pub fn read_covers(text: &str, function: &str, messages: &[String], harness: &mut Harness) {
    let prefix = format!("{function}.coverage.");
    let mut goals: Vec<(u64, bool)> = text
        .lines()
        .map(str::trim)
        .filter_map(|line| GOAL.captures(line))
        .filter_map(|found| {
            let number = found[1].strip_prefix(prefix.as_str())?.parse().ok()?;
            Some((number, &found[3] == "SATISFIED"))
        })
        .collect();
    goals.sort_unstable();
    goals.dedup_by_key(|(number, _)| *number);
    let satisfied = goals.iter().filter(|(_, satisfied)| *satisfied).count();
    harness.covers = Some((satisfied as u64, goals.len() as u64));
    if goals.len() != messages.len() {
        harness.unsatisfied.push(format!(
            "CBMC numbered {} covers of it, and the harness holds {}",
            goals.len(),
            messages.len()
        ));
        return;
    }
    for ((_, satisfied), message) in goals.iter().zip(messages) {
        if !satisfied {
            harness.unsatisfied.push(message.clone());
        }
    }
}

/// A goto program `goto-cc` compiled, or what it said where it could not.
#[derive(Debug, Clone)]
pub struct Compiled {
    /// Whether it compiled.
    pub built: bool,
    /// What it said.
    pub messages: String,
}

/// The pinned CBMC, found, and the bound each run of it is given.
#[derive(Debug, Clone)]
pub struct Cbmc {
    bin: PathBuf,
    megabytes: u64,
}

impl Cbmc {
    /// The pinned CBMC and the programs of its package, found among `tools`, each
    /// run given `megabytes` of data for each process.
    pub fn admitted(tools: &Tools, pin: &CbmcPin, megabytes: u64) -> Result<Self, FormalError> {
        toolchain::admitted_cbmc(tools, pin)?;
        let bin = tools.cbmc(pin).join("usr").join("bin");
        for program in PROGRAMS {
            if !bin.join(program).is_file() {
                return Err(FormalError::ToolUnavailable {
                    tool: "CBMC".to_string(),
                    detail: format!(
                        "no {program} in {}: {}",
                        bin.display(),
                        tools.put_there_by("sce-codegen formal install")
                    ),
                });
            }
        }
        Ok(Self { bin, megabytes })
    }

    /// Run `program` of the package with `args` in the directory of `given`, the
    /// package's programs first on the search path.
    fn run(
        &self,
        program: &str,
        args: &[String],
        given: &Surroundings,
    ) -> Result<Ran, FormalError> {
        let path = given
            .path_led_by(&self.bin)
            .map_err(|e| FormalError::ToolUnavailable {
                tool: "CBMC".to_string(),
                detail: format!(
                    "cannot put {} first on the search path: {e}",
                    self.bin.display()
                ),
            })?;
        let ran = run_bounded(
            program,
            &self.bin.join(program),
            args,
            self.megabytes,
            |command| {
                given.give(command);
                command.current_dir(given.dir()).env("PATH", &path);
            },
        )?;
        if OUT_OF_MEMORY
            .iter()
            .any(|said| ran.stdout.contains(said) || ran.stderr.contains(said))
        {
            return Err(FormalError::OutOfMemory {
                tool: program.to_string(),
                limit: MemoryLimit::Process {
                    megabytes: self.megabytes,
                },
            });
        }
        Ok(ran)
    }

    /// Compile `sources` into the goto program `into` in `given`, each directory
    /// of `include` searched for a header and each macro of `defines` defined.
    pub fn compile(
        &self,
        given: &Surroundings,
        sources: &[PathBuf],
        include: &[PathBuf],
        defines: &[&str],
        into: &Path,
    ) -> Result<Compiled, FormalError> {
        let mut args: Vec<String> = include
            .iter()
            .map(|dir| format!("-I{}", dir.display()))
            .collect();
        args.extend(defines.iter().map(|define| format!("-D{define}")));
        args.extend(sources.iter().map(|source| source.display().to_string()));
        args.push("-o".to_string());
        args.push(into.display().to_string());
        let ran = self.run("goto-cc", &args, given)?;
        Ok(Compiled {
            built: ran.status == Some(0),
            messages: format!("{}{}", ran.stdout, ran.stderr),
        })
    }

    /// The goto program at `program` as `goto-instrument` prints it in JSON, what
    /// the rule of D5 reads; or what it said where it printed none.
    pub fn show(
        &self,
        given: &Surroundings,
        program: &Path,
    ) -> Result<Result<String, String>, FormalError> {
        let args = vec![
            "--show-goto-functions".to_string(),
            "--json-ui".to_string(),
            program.display().to_string(),
        ];
        let ran = self.run("goto-instrument", &args, given)?;
        Ok(if ran.status == Some(0) {
            Ok(ran.stdout)
        } else {
            Err(format!("{}{}", ran.stdout, ran.stderr))
        })
    }

    /// Check `function`: its properties in the program `properties`, every loop
    /// unwound to `unwind`, and its covers in the program `covers`, read by
    /// `messages`; with the whole of what CBMC printed.
    pub fn prove(
        &self,
        given: &Surroundings,
        properties: &Path,
        covers: &Path,
        function: &str,
        unwind: u64,
        messages: &[String],
    ) -> Result<(Harness, String), FormalError> {
        let bound = |program: &Path| {
            vec![
                "--function".to_string(),
                function.to_string(),
                "--unwind".to_string(),
                unwind.to_string(),
                program.display().to_string(),
            ]
        };
        let mut checked = bound(properties);
        checked.push("--unwinding-assertions".to_string());
        checked.extend(CHECKS.iter().map(|check| check.to_string()));
        let ran = self.run("cbmc", &checked, given)?;
        let first = format!("{}{}", ran.stdout, ran.stderr);
        let mut covered = bound(covers);
        covered.extend(["--cover".to_string(), "cover".to_string()]);
        let ran = self.run("cbmc", &covered, given)?;
        let second = format!("{}{}", ran.stdout, ran.stderr);
        let mut harness = Harness::default();
        read_properties(&first, &mut harness);
        read_covers(&second, function, messages, &mut harness);
        Ok((harness, format!("{first}\n{second}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if a property CBMC reported failed, or could not decide, is
    /// read as held, a held one as failed, or the verdict is misread.
    #[test]
    fn each_property_and_the_verdict_are_read() {
        let printed = "\
** Results:
harness.c function sce_seam_proof_operation_now_ms
[sce_seam_proof_operation_now_ms.assertion.1] line 80 the operation `now_ms` keeps the invariant: SUCCESS
[sce_seam_proof_operation_now_ms.assertion.2] line 81 the operation `now_ms` ensures `result === 1`: FAILURE
[sce_seam_proof_operation_now_ms.unwind.0] line 12 unwinding assertion loop 0: UNKNOWN

** 2 of 3 failed (2 iterations)
VERIFICATION FAILED
";
        let mut harness = Harness::default();
        read_properties(printed, &mut harness);
        assert_eq!(harness.verified, Some(false));
        assert_eq!(
            harness.failed,
            [
                "the operation `now_ms` ensures `result === 1`",
                "unwinding assertion loop 0: UNKNOWN"
            ]
        );
        let mut held = Harness::default();
        read_properties(
            "** 0 of 3 failed (1 iterations)\nVERIFICATION SUCCESSFUL\n",
            &mut held,
        );
        assert_eq!(held.verified, Some(true));
        assert!(held.failed.is_empty());
    }

    /// CBMC numbers the goals of every function the program holds. Turns red
    /// if a goal of another function is read as one of this function's, a
    /// goal no trace satisfied is not named by its message, or a count not the
    /// harness's is read as covered.
    #[test]
    fn each_cover_is_read_by_its_number_and_named_by_the_harness() {
        let printed = "\
** coverage results:
[sce_seam_proof_init.coverage.1] file h.c line 90 function sce_seam_proof_init: SATISFIED
[sce_seam_proof_operation_tx.coverage.2] file h.c line 120 function sce_seam_proof_operation_tx: FAILED
[sce_seam_proof_operation_tx.coverage.1] file h.c line 110 function sce_seam_proof_operation_tx: SATISFIED

** 2 of 3 covered (66.7%)
";
        let messages = ["tx reached".to_string(), "tx answers `dropped`".to_string()];
        let mut harness = Harness::default();
        read_covers(
            printed,
            "sce_seam_proof_operation_tx",
            &messages,
            &mut harness,
        );
        assert_eq!(harness.covers, Some((1, 2)));
        assert_eq!(harness.unsatisfied, ["tx answers `dropped`"]);
        assert!(!harness.covered());

        let mut init = Harness::default();
        read_covers(
            printed,
            "sce_seam_proof_init",
            &["init reached".to_string(), "init succeeds".to_string()],
            &mut init,
        );
        assert_eq!(init.covers, Some((1, 1)));
        assert_eq!(
            init.unsatisfied,
            ["CBMC numbered 1 covers of it, and the harness holds 2"]
        );
        assert!(!init.covered());
    }
}
