// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How many parallel jobs a build may ask this machine for is decided in one
//! file.
//!
//! `scripts/lib/sce_build_jobs.sh` owns the rule and carries the measurement
//! behind it. The rule is four lines of arithmetic over `nproc` and
//! `/proc/loadavg`, which is exactly the size at which a second spelling looks
//! harmless — and the repository has already had one. `scripts/mutate` carried
//! its own copy under a comment that said, in so many words, "duplicated on
//! purpose, because the only library that has this drags a `cd` and a gate
//! slug with it". That reason expired when the rule was given a side-effect-
//! free home of its own, and nothing noticed: the copy sat there through the
//! commit that created the owner and every commit after it.
//!
//! So this is the check that would have noticed. A script that computes a job
//! count from the load average has to be reading it from the owner, or it is a
//! second answer to a question with one.
//!
//! What it does NOT forbid is a bare `nproc`. Plenty of tooling legitimately
//! wants the core count for something other than a build cap, and a check that
//! banned the syscall would be a check people route around. The signal is the
//! ARITHMETIC — `/proc/loadavg` subtracted from `nproc` — which is the rule
//! itself and nothing else.
//!
//! The owner also says where that arithmetic does not apply. On a GitHub-hosted
//! runner the job owns the machine, and the load the rule would subtract is the
//! job's own previous step; there every processor is the answer, below the two
//! channels that are asked first.

use sce_repository_tests as common;

use std::path::{Path, PathBuf};

/// The file that owns the rule. Exempt from its own check.
const OWNER: &str = "scripts/lib/sce_build_jobs.sh";

/// What the rule looks like when it has been written out by hand.
const RULE_MARKER: &str = "/proc/loadavg";

/// Scripts that source the owner directly, COUNTED rather than guessed: the
/// first draft of this file put 5 here from memory and the check failed on a
/// tree that was correct. Four is what the tree holds — the gate library and
/// three standalone scripts. Gates reach the rule through `gates/lib.sh` and
/// name it only in prose, which is why this counts sourcers and not mentions.
///
/// The floor exists because a scanner that stops finding files reads zero
/// re-spellings and passes: without it, a broken walk is indistinguishable
/// from a clean tree.
const READER_FLOOR: usize = 4;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent")
        .to_path_buf()
}

/// Tracked files under `scripts/`, as git sees them.
fn scripts() -> Vec<String> {
    common::repository::paths_git_tracks(&["scripts"])
}

/// Source with whole-line comments removed.
///
/// The owner's header explains the rule in prose and names `/proc/loadavg`
/// while doing it, and so does the paragraph `scripts/mutate` now carries in
/// place of its copy. A scanner that read comments would report both as
/// re-spellings — describing a rule is not restating it.
fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn nothing_spells_the_parallel_jobs_rule_a_second_time() {
    let root = repo_root();
    let mut respellers: Vec<String> = Vec::new();
    let mut readers = 0usize;
    let mut scanned = 0usize;

    for rel in scripts() {
        if rel == OWNER {
            continue;
        }
        let path = root.join(&rel);
        let Ok(raw) = std::fs::read_to_string(&path) else {
            continue; // not text; nothing to spell a shell rule in
        };
        scanned += 1;
        let code = without_comments(&raw);
        if code.contains("sce_build_jobs.sh") {
            readers += 1;
        }
        if code.contains(RULE_MARKER) {
            respellers.push(rel);
        }
    }

    assert!(
        scanned > 20,
        "read only {scanned} tracked file(s) under scripts/ — the walk is \
         broken, not the tree"
    );
    assert!(
        readers >= READER_FLOOR,
        "only {readers} script(s) source {OWNER}, expected at least \
         {READER_FLOOR}. Either the readers stopped sourcing it — which is the \
         defect this file exists for — or the marker this counts by moved"
    );
    assert!(
        respellers.is_empty(),
        "{respellers:?} compute a job count from /proc/loadavg instead of \
         sourcing {OWNER}. That rule has one home and a measurement behind it; \
         a second spelling is a second answer, and the one that was there \
         before survived the commit that created the owner because nothing \
         looked. Source the owner — it has no side effects, which is why it is \
         a file of its own."
    );
}

/// What the owner's rule prints with `env` set.
#[cfg(target_os = "linux")]
fn rule_answer(env: &[(&str, &str)]) -> String {
    owner_answer("sce_build_jobs_value", env)
}

/// What `call`, a function of the owner with its arguments, prints with `env`
/// set, the channels that decide it cleared first so the machine running the
/// test chooses nothing.
#[cfg(target_os = "linux")]
fn owner_answer(call: &str, env: &[(&str, &str)]) -> String {
    let mut command = std::process::Command::new("bash");
    command
        .arg("-c")
        .arg(format!("source \"$1\" && {call}"))
        .arg("bash")
        .arg(repo_root().join(OWNER))
        .env_remove("SCE_BUILD_JOBS")
        .env_remove("BX_GRANT_CORES")
        .env_remove("BX_GRANT_MEM_MB")
        .env_remove("BX_ACTION")
        .env_remove("RUNNER_ENVIRONMENT");
    for (name, value) in env {
        command.env(name, value);
    }
    let out = command.output().expect("run bash over the owner");
    assert!(
        out.status.success(),
        "sourcing {OWNER} and asking it failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A gate in an image is handed every variable the rule reads. The image starts
/// from an environment of its own, so one that is not named by the runner is
/// unset there, and the rule then answers for another machine than the one it
/// runs on: from the day the hosted lanes ran their gates in images
/// (2026-11-27) until 2026-12-27 that was `RUNNER_ENVIRONMENT`, and their builds
/// had the processors the load of their own last step left over.
#[test]
fn a_gate_in_an_image_is_handed_what_the_rule_reads() {
    let root = repo_root();
    let owner = std::fs::read_to_string(root.join(OWNER)).expect("read the rule");
    let rule = without_comments(&owner);
    let body = rule
        .split_once("sce_build_jobs_value() {")
        .and_then(|(_, after)| after.split_once("\n}"))
        .map(|(body, _)| body)
        .expect("the owner defines sce_build_jobs_value");
    let read: std::collections::BTreeSet<&str> = body
        .split("${")
        .skip(1)
        .filter_map(|rest| rest.split_once(":-").map(|(name, _)| name))
        .collect();
    assert!(
        read.contains("RUNNER_ENVIRONMENT") && read.contains("BX_GRANT_CORES"),
        "the variables the rule reads were not found in it: {read:?}"
    );

    let runner = std::fs::read_to_string(root.join("scripts/gate")).expect("read the runner");
    let handed: Vec<&str> = runner
        .split_once("\nRUNNER_ENV=(")
        .and_then(|(_, after)| after.split_once(')'))
        .map(|(names, _)| names.split_whitespace().collect())
        .expect("scripts/gate says what every image is handed");
    let kept: Vec<&&str> = read.iter().filter(|name| !handed.contains(name)).collect();
    assert!(
        kept.is_empty(),
        "sce_build_jobs_value reads {kept:?}, which RUNNER_ENV in scripts/gate does not \
         hand into an image, so a gate there sizes its builds without it"
    );
}

/// A GitHub-hosted runner is a machine of one job's alone, so the build asks
/// for every processor it has and not for what the job's own configure left of
/// them; an override and a bx grant are still asked first.
#[cfg(target_os = "linux")]
#[test]
fn a_hosted_runner_is_given_every_processor_it_has() {
    let nproc = std::process::Command::new("nproc")
        .output()
        .expect("run nproc");
    let processors = String::from_utf8_lossy(&nproc.stdout).trim().to_string();
    assert!(
        !processors.is_empty(),
        "nproc printed nothing to compare with"
    );

    assert_eq!(
        rule_answer(&[("RUNNER_ENVIRONMENT", "github-hosted")]),
        processors,
        "a hosted runner was not given every processor it has"
    );
    assert_eq!(
        rule_answer(&[
            ("RUNNER_ENVIRONMENT", "github-hosted"),
            ("SCE_BUILD_JOBS", "3")
        ]),
        "3",
        "SCE_BUILD_JOBS no longer overrides on a hosted runner"
    );
    assert_eq!(
        rule_answer(&[
            ("RUNNER_ENVIRONMENT", "github-hosted"),
            ("BX_GRANT_CORES", "5")
        ]),
        "5",
        "a bx grant is no longer asked before the hosted runner"
    );
}

/// A declared action of bx.toml stays inside the memory it is given, so the step
/// that takes memory by the job runs no more jobs than it holds. A gate promised
/// nothing and is bounded by its cores alone, whatever memory its run was given.
#[cfg(target_os = "linux")]
#[test]
fn an_action_runs_no_more_jobs_at_once_than_its_memory_holds() {
    let given = |env: &[(&str, &str)]| owner_answer("sce_build_jobs_in_memory 512 512", env);
    let cores = ("BX_GRANT_CORES", "24");
    let action = ("BX_ACTION", "regen-embed-manifest");

    assert_eq!(
        given(&[cores, action, ("BX_GRANT_MEM_MB", "4096")]),
        "7",
        "4096 MB hold 512 beside the jobs and seven jobs of 512"
    );
    assert_eq!(
        given(&[
            ("BX_GRANT_CORES", "4"),
            action,
            ("BX_GRANT_MEM_MB", "14336")
        ]),
        "4",
        "memory for more jobs than the run has cores gave it more jobs"
    );
    assert_eq!(
        given(&[cores, action, ("BX_GRANT_MEM_MB", "600")]),
        "1",
        "an action given less than one job takes still runs one"
    );
    assert_eq!(
        given(&[cores, action]),
        "24",
        "an action told of no memory was bounded by some"
    );
    assert_eq!(
        given(&[cores, ("BX_GRANT_MEM_MB", "4096")]),
        "24",
        "a run that is no action was bounded by the memory it was given"
    );

    let step = without_comments(
        &std::fs::read_to_string(repo_root().join("scripts/regen_all_committed_trees.sh"))
            .expect("read the script that regenerates the trees"),
    );
    assert!(
        step.contains("sce_build_jobs_in_memory "),
        "no step of the regeneration sizes its jobs by the memory of its action, \
         and regen-trees and regen-embed-manifest declare one in bx.toml"
    );
}
