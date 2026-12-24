// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A push must not depend on a service being reachable.
//!
//! Suites here compile a generated probe crate by writing a throwaway Cargo
//! project and running cargo inside it. Resolved from scratch, such a project
//! reaches for the registry index, even when every version it needs is already
//! in the local cache.
//!
//! That is not a hypothetical cost. On 2026-08-19 a push carrying two commits
//! was refused after ten minutes of gates because `index.crates.io` was
//! briefly unreachable inside `regen-reproduces`; the same test passed in 26
//! seconds under `CARGO_NET_OFFLINE=true`, from the cache it already had. Two
//! further gates never ran, so nothing was claimed about them either.
//!
//! `common::run_cargo_offline_first` is the repair, and these tests are what
//! hold it: the offline attempt comes FIRST, a real compile error is NOT
//! retried online (which would double every failure's wall-clock and hide
//! which attempt produced the diagnostic), every call site goes through
//! the shared helper rather than spelling `Command::new("cargo")` again, and
//! the project resolves to the versions this workspace locks, which its own
//! build has fetched.

mod common;

use std::collections::BTreeSet;
use std::path::Path;

/// A cargo invocation that succeeds offline must never reach the network.
///
/// The probe is `cargo --version`: it needs no registry at all, so a run that
/// records an online attempt could only have made one because the helper asks
/// for it unconditionally.
#[test]
fn a_run_the_cache_can_answer_stays_offline() {
    let project = tempfile::tempdir().expect("tempdir");
    let run = common::run_cargo_offline_first(project.path(), || {
        let mut cmd = std::process::Command::new("cargo");
        cmd.arg("--version");
        cmd
    });

    assert!(
        run.output.status.success(),
        "`cargo --version` must succeed; the harness cannot measure anything otherwise"
    );
    assert_eq!(
        run.attempts,
        vec!["offline"],
        "a command that succeeded offline was retried online anyway. Every probe \
         crate build in this suite would then depend on a registry being \
         reachable, which is how a push was refused on 2026-08-19"
    );
    // The label and the command it describes are two facts. Asserting only on
    // the label would let a helper name an attempt "offline" while running it
    // against the network, which is the state this repair exists to end.
    assert!(
        run.first_attempt_args.iter().any(|a| a == "--offline"),
        "the first attempt was labelled offline but did not carry `--offline`; \
         it ran: {:?}",
        run.first_attempt_args
    );
}

/// A genuine failure is reported from the offline attempt, not retried.
///
/// Retrying a real compile error online would double its wall-clock and leave
/// the reader unsure which attempt produced the diagnostic they are reading.
#[test]
fn a_real_failure_is_not_retried_online() {
    let project = tempfile::tempdir().expect("tempdir");
    let run = common::run_cargo_offline_first(project.path(), || {
        let mut cmd = std::process::Command::new("cargo");
        // A subcommand that does not exist: cargo fails, and not for want of
        // the network.
        cmd.arg("this-subcommand-does-not-exist");
        cmd
    });

    assert!(
        !run.output.status.success(),
        "the probe is supposed to fail; nothing below tests what it claims otherwise"
    );
    assert_eq!(
        run.attempts,
        vec!["offline"],
        "a failure that had nothing to do with the network was retried online. \
         The retry is for a cache that cannot answer, not for every failure"
    );
}

/// The fallback arm exists and is labelled for what it is.
///
/// No command a test can cheaply run both fails offline AND succeeds online,
/// so the retry arm is unreachable from the two probes above — which is why
/// the decision is a pure function rather than a branch buried in the run.
/// Without this, a helper that quietly dropped the retry, or recorded it as
/// having stayed offline, would pass everything.
#[test]
fn a_cache_that_cannot_answer_is_retried_online_and_says_so() {
    assert_eq!(
        common::attempts_for(true),
        vec!["offline", "online"],
        "an offline attempt that failed for want of the network must be retried \
         online, and the retry must be recorded — a run that reaches the network \
         while reporting it stayed offline makes every other assertion here vacuous"
    );
    assert_eq!(
        common::attempts_for(false),
        vec!["offline"],
        "an offline attempt that answered must not be followed by an online one"
    );
}

/// The registry packages a lock file names, each by its name, its version and
/// the checksum of its bytes.
fn locked_packages(lock: &Path) -> BTreeSet<(String, String, String)> {
    let text = std::fs::read_to_string(lock).expect("read a lock file");
    let value_of = |package: &str, key: &str| {
        package.lines().find_map(|line| {
            let value = line.strip_prefix(key)?.strip_prefix(" = \"")?;
            value.strip_suffix('"').map(str::to_string)
        })
    };
    text.split("[[package]]")
        .filter_map(|package| {
            Some((
                value_of(package, "name")?,
                value_of(package, "version")?,
                value_of(package, "checksum")?,
            ))
        })
        .collect()
}

/// A probe crate is resolved to the versions this workspace locks, and offline.
///
/// The packages of the lock file are the ones the workspace's build has fetched
/// before any test runs, so a project resolved to them needs no registry. One
/// resolved from scratch takes the newest versions the machine's cache holds:
/// on 2026-12-25 those were 22 packages of 39 the workspace does not use on one
/// machine, and no answer at all from a cache of the locked packages alone, since
/// the locked `pin-project-lite` 0.2.17 had been yanked.
#[test]
fn a_probe_crate_resolves_to_the_versions_the_workspace_locks() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent");
    let project = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir_all(project.path().join("src")).expect("create src/");
    std::fs::write(project.path().join("src/lib.rs"), "").expect("write lib.rs");
    let manifest = project.path().join("Cargo.toml");
    std::fs::write(
        &manifest,
        format!(
            "[package]\nname = \"probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nsce-forge-runtime = {{ path = {:?} }}\n\n[workspace]\n",
            workspace.join("backends/rust/forge-runtime")
        ),
    )
    .expect("write Cargo.toml");

    // Resolves the project and writes its lock file, and fetches no package.
    let run = common::run_cargo_offline_first(project.path(), || {
        let mut cmd = std::process::Command::new("cargo");
        cmd.args(["update", "--workspace", "--manifest-path"])
            .arg(&manifest);
        cmd
    });
    assert!(
        run.output.status.success(),
        "a probe crate over the forge runtime does not resolve:\n{}",
        String::from_utf8_lossy(&run.output.stderr)
    );
    assert_eq!(
        run.attempts,
        vec!["offline"],
        "the versions the workspace locks did not answer for the probe crate, so it asked \
         the registry"
    );

    let locked = locked_packages(&workspace.join("Cargo.lock"));
    let probe = locked_packages(&project.path().join("Cargo.lock"));
    assert!(
        probe.iter().any(|(name, ..)| name == "heapless"),
        "the probe crate's lock file names no package the forge runtime depends on: {probe:?}"
    );
    let others: Vec<_> = probe.difference(&locked).collect();
    assert!(
        others.is_empty(),
        "the probe crate is built with packages this workspace is not: {others:?}"
    );
}

/// Every suite that invokes cargo routes it through the shared helper.
///
/// The four call sites were identical and independent, and the one that
/// refused the push was indistinguishable from the other three. A fifth
/// spelled by hand would be the same defect again — and it would not announce
/// itself, because a probe crate that reaches the network still passes on
/// every day the network is up.
///
/// The check is per FILE rather than per line: after the repair the command
/// is still built with `Command::new("cargo")` (or from a path located with
/// `toolchain::locate("cargo")`), only inside the closure the helper drives. What distinguishes a routed call from a bare one is whether
/// the file names the helper at all.
///
/// The lower bound is the half that keeps this from passing vacuously — a
/// walk that found no files, or a rename that left the marker matching
/// nothing, would otherwise read as "all clear".
#[test]
fn every_suite_that_invokes_cargo_routes_it_through_the_helper() {
    let tests_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut routed: Vec<String> = Vec::new();
    let mut offenders: Vec<String> = Vec::new();

    for entry in std::fs::read_dir(&tests_dir).expect("read tests/") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if name == "probe_crates_build_without_the_network.rs" {
            // This file drives the helper directly to measure its route; its
            // own invocations are the subject, not a call site.
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("read test source");
        // Two spellings reach cargo: the bare name, and a path found with
        // `toolchain::locate`. The second was missed when this walk looked
        // for the first alone, and the suite that used it was the one that
        // went to the registry on a day the network was down.
        if !source.contains(r#"Command::new("cargo")"#) && !source.contains(r#"locate("cargo")"#) {
            continue;
        }
        if source.contains("run_cargo_offline_first") {
            routed.push(name);
        } else {
            offenders.push(name);
        }
    }

    assert!(
        offenders.is_empty(),
        "these suites invoke cargo without going through \
         `common::run_cargo_offline_first`, so each one makes a push depend on \
         a registry being reachable:\n  {}",
        offenders.join("\n  ")
    );
    assert!(
        routed.len() >= 4,
        "only {} suite(s) were found invoking cargo, and there were four when \
         this was written. A walk that finds nothing reports the same clean \
         result as a repository with no defect, so the count is asserted rather \
         than assumed. Found: {:?}",
        routed.len(),
        routed
    );
}
