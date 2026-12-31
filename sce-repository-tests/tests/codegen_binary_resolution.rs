// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Every harness must reach the sce-codegen binary without naming a
//! cargo build profile.
//!
//! The profile used to be spelled out independently at ~100 sites
//! across five languages. Moving the generator's build from release to
//! debug moved the workflow's build and upload steps, the 46 regen
//! scripts and the CMake search path — and left the conformance
//! harnesses (Python, Go, Kotlin, C, C++) looking for a release binary
//! nothing produced any more, plus a download step that put the
//! artifact somewhere other than where the next step chmod'd it. Every
//! `SCE Forge Numerical Conformance` job died before running a single
//! assertion.
//!
//! Resolution now lives in four ecosystem locators —
//! `scripts/lib/sce_codegen.sh`, `cmake/SCEFindCodegen.cmake`,
//! `gradle/sce-codegen.gradle.kts` and
//! `backends/python/forge-runtime/tests/_sce_codegen.py` — which are
//! the only files allowed to know that `target/release` can hold a
//! binary at all. These tests pin that, the workflow's artifact path
//! agreement, and the fact that the fallback actually works.

use sce_repository_tests as common;

use std::path::{Path, PathBuf};

/// The four files allowed to name the release profile: they are what
/// keeps an existing release build usable now that nothing produces one.
const LOCATORS: &[&str] = &[
    "scripts/lib/sce_codegen.sh",
    "cmake/SCEFindCodegen.cmake",
    "gradle/sce-codegen.gradle.kts",
    "backends/python/forge-runtime/tests/_sce_codegen.py",
    // This gate names the path it forbids, in prose and in the needle.
    "sce-repository-tests/tests/codegen_binary_resolution.rs",
];

/// Enough files must reach the scan for a clean result to mean
/// anything; a filter that accidentally matched nothing would
/// otherwise pass as loudly as a clean tree. The tree tracked ~2600
/// files when this bound was measured.
const MIN_SCANNED_FILES: usize = 1500;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent directory")
        .to_path_buf()
}

/// Tracked files only — `git ls-files` is the enumeration source so
/// gitignored artifacts (build trees, generated probe sources) never
/// enter the gate and an untracked scratch file cannot red CI.
fn tracked_files() -> Vec<String> {
    common::repository::paths_git_tracks(&[])
}

/// `(line number, text)` for the lines of `text` that are not wholly a
/// comment, in `#` and `//` dialects — which is every file type that
/// mentions the generator here (YAML, CMake, shell, Rust, Kotlin, Python).
///
/// Both scans below are about where the binary is *resolved*, and a
/// sentence describing a resolution does not perform one. Without this the
/// gates fire on the comments explaining why a site was consolidated,
/// which pushes the next author to describe the fix vaguely or not at all
/// — a scanner that punishes documentation gets less documentation.
///
/// A trailing comment after code stays in, deliberately: that line still
/// carries the code.
fn code_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().filter_map(|(i, line)| {
        let trimmed = line.trim_start();
        (!trimmed.starts_with('#') && !trimmed.starts_with("//")).then_some((i + 1, line))
    })
}

/// Nothing outside the locators may name the release profile.
///
/// Stated as a ban on `target/release/sce-codegen` rather than on
/// "naming any profile" because the two profiles are not symmetric:
/// debug is what every build path in this repository produces, so a
/// file naming it is at worst redundant, while a file naming release
/// is naming a binary that will not exist on a tree built today. That
/// asymmetry is exactly what broke the conformance jobs.
#[test]
fn nothing_outside_the_locators_names_the_release_profile() {
    let root = repo_root();
    let needle = "target/release/sce-codegen";
    let mut scanned = 0usize;
    let mut violations: Vec<String> = Vec::new();

    for rel in tracked_files() {
        if LOCATORS.contains(&rel.as_str()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            continue; // binary or non-UTF-8 file
        };
        scanned += 1;
        for (lineno, line) in code_lines(&text) {
            if line.contains(needle) {
                violations.push(format!("{rel}:{lineno}: {}", line.trim()));
            }
        }
    }

    assert!(
        scanned >= MIN_SCANNED_FILES,
        "only {scanned} tracked text files reached the scan (expected at \
         least {MIN_SCANNED_FILES}); the enumeration broke, so a clean \
         result would prove nothing",
    );
    assert!(
        violations.is_empty(),
        "{} site(s) name the release profile of the generator, which no \
         build path in this repository produces. Resolve it through the \
         ecosystem locator instead ({}):\n{}",
        violations.len(),
        LOCATORS[..4].join(", "),
        violations.join("\n"),
    );
}

/// Whether `line` reaches into the build profile `profile_dir` for a
/// generator: it names the profile, and every place it names a file in it
/// is the generator, or it names none (a directory handed to a search, as
/// CMake's `find_program` takes it). A line that names another program in
/// the profile, as an image that builds a dependency from source copies
/// `target/release/zenohd` out, resolves no generator.
fn reaches_into_the_profile_for_a_generator(
    line: &str,
    profile_dir: &str,
    generator: &str,
) -> bool {
    let prefix = format!("{profile_dir}/");
    let mut named = line
        .match_indices(&prefix)
        .map(|(at, _)| {
            line[at + prefix.len()..]
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .next()
                .unwrap_or("")
        })
        .peekable();
    if named.peek().is_none() {
        return line.contains(profile_dir);
    }
    named.any(|name| name.is_empty() || name == generator)
}

#[test]
fn a_line_that_names_another_program_in_the_profile_resolves_no_generator() {
    let reaches =
        |line| reaches_into_the_profile_for_a_generator(line, "target/release", "sce-codegen");
    assert!(reaches("  PATHS ${ROOT}/target/release"));
    assert!(reaches("cp target/release/sce-codegen /usr/local/bin"));
    assert!(reaches("ls target/release/ ; cp target/release/zenohd ."));
    assert!(!reaches(
        "&& cp /tmp/zenohd/src/target/release/zenohd /opt/zenohd/bin/zenohd \\"
    ));
    assert!(!reaches("cargo build -p sce-build --bin sce-codegen"));
}

/// The same ban, in the spelling the check above cannot see.
///
/// `nothing_outside_the_locators_names_the_release_profile` looks for
/// `target/release/sce-codegen` — the directory and the binary adjacent on
/// one line. That is how a shell script writes it and how a workflow
/// writes it, and it is *not* how CMake writes it: `find_program` takes
/// the name in one argument and the directories in another, so the two
/// halves land on different lines and the needle never matches.
///
/// The gap was not theoretical. Four sites lived inside it, and two of
/// them were the ones that mattered most — the W3C static-test module and
/// the root list's install rule — each carrying its own `find_program`
/// with the profiles in the opposite order to the locator's, so a stale
/// release binary outranked a fresh debug one on exactly the lane where a
/// months-old generator was found generating in the first place.
///
/// So this scans for the directory alone, in any file that also mentions
/// the generator. Restricting it to those files is what keeps it from
/// firing on the many unrelated uses of a release profile in a Rust
/// workspace; a file that never names `sce-codegen` is not resolving one.
#[test]
fn nothing_outside_the_locators_reaches_into_a_profile_directory() {
    let root = repo_root();
    let profile_dir = "target/release";
    let generator = "sce-codegen";
    let mut scanned = 0usize;
    let mut violations: Vec<String> = Vec::new();

    for rel in tracked_files() {
        if LOCATORS.contains(&rel.as_str()) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&rel)) else {
            continue; // binary or non-UTF-8 file
        };
        scanned += 1;
        if !text.contains(generator) {
            continue;
        }
        for (lineno, line) in code_lines(&text) {
            if reaches_into_the_profile_for_a_generator(line, profile_dir, generator) {
                violations.push(format!("{rel}:{lineno}: {}", line.trim()));
            }
        }
    }

    assert!(
        scanned >= MIN_SCANNED_FILES,
        "only {scanned} tracked text files reached the scan (expected at \
         least {MIN_SCANNED_FILES}); the enumeration broke, so a clean \
         result would prove nothing",
    );
    assert!(
        violations.is_empty(),
        "{} site(s) reach into a build-profile directory to find the \
         generator. The profile is a build-layout detail, and a second \
         copy of the search is also a second copy of the profile ORDER — \
         which is what decides whether a stale binary outranks a fresh \
         one. Resolve through the ecosystem locator instead ({}):\n{}",
        violations.len(),
        LOCATORS[..4].join(", "),
        violations.join("\n"),
    );
}

// `the_conformance_workflow_downloads_the_generator_where_it_chmods_it` used to
// sit here: forge-conformance.yml built the generator in one job and handed it
// to five arms as an artifact, and the upload, the download and the chmod named
// one path three ways, which drifted once. Since ADR 0145 every arm runs its
// gate in the host image and builds the generator there through the gate's
// `codegen-build` dependency, since a binary linked on the runner is not one to
// run against the image's libc; with no hand-over there is no path to keep
// three spellings of.

// The conformance lanes' `| tee` steps used to be pinned here by a test
// scoped to `forge-conformance.yml` alone, which recorded in its own doc
// that `w3c-tests.yml` carried the same shape at sites it did not read.
// Counting the shape over every workflow subsumes it:
// `test_result_gating::every_pipeline_in_a_run_script_reports_its_own_failure`.

/// A cached generator path that no longer exists must not survive.
///
/// `find_program` writes `SCE_CODEGEN` into `CMakeCache.txt`; CI restores
/// that cache between runs; and the build step that precedes configure
/// deletes the release binary a debug-only build will not produce. The
/// three together left the cache naming a file that was gone, and because
/// `if(NOT SCE_CODEGEN)` was false nothing re-resolved — every generator
/// call then failed with an EMPTY message, surfacing as
/// `sce-codegen list-fixtures --harness simple failed for <path>:` and
/// taking the C++ W3C lane red on 2026-08-11.
///
/// Driven through real `cmake` runs rather than by reading the module: the
/// property is what the cache does on the second configure, which no amount
/// of reading the first one shows. A tiny project including only the
/// locator keeps it to about a second.
#[test]
fn the_cmake_locator_drops_a_cached_path_that_no_longer_exists() {
    let Some(cmake) = common::cmake::cmake_or_skip("resolve the generator by the CMake locator")
    else {
        return;
    };
    let root = repo_root();
    let sandbox = std::env::temp_dir().join(format!("sce-codegen-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    std::fs::create_dir_all(&sandbox).expect("create sandbox");

    // `project(... NONE)`: no compiler probe, so this stays fast and does
    // not depend on a toolchain being installed.
    std::fs::write(
        sandbox.join("CMakeLists.txt"),
        format!(
            "cmake_minimum_required(VERSION 3.16)\n\
             project(sce_codegen_cache_probe NONE)\n\
             include({}/cmake/SCEFindCodegen.cmake)\n\
             message(STATUS \"RESOLVED=${{SCE_CODEGEN}}\")\n",
            root.display()
        ),
    )
    .expect("write probe CMakeLists");

    let stub = sandbox.join("stub-codegen");
    common::executable::install_executable(&stub, "#!/bin/sh\nexit 0\n").expect("install stub");

    let build = sandbox.join("build");
    let configure = |extra: Option<&str>| -> String {
        let mut cmd = std::process::Command::new(&cmake);
        cmd.arg("-S").arg(&sandbox).arg("-B").arg(&build);
        if let Some(arg) = extra {
            cmd.arg(arg);
        }
        let out = cmd.output().expect("cmake runs");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    };

    let first = configure(Some(&format!("-DSCE_CODEGEN={}", stub.display())));
    assert!(
        first.contains(&format!("RESOLVED={}", stub.display())),
        "the probe did not take the pinned path, so the second configure \
         would prove nothing:\n{first}"
    );

    std::fs::remove_file(&stub).expect("remove the binary the cache names");
    let second = configure(None);
    let _ = std::fs::remove_dir_all(&sandbox);

    assert!(
        !second.contains(&format!("RESOLVED={}", stub.display())),
        "the cache kept a generator path that no longer exists; every call \
         through it fails with an empty error:\n{second}"
    );
}

/// A checkout holding the CMake locator and nothing it could ask: a copy of
/// the module under `cmake/`, and a probe project under `probe/` whose
/// subdirectory reports what `SCE_CODEGEN` names there, where a
/// subdirectory's generation rules read it. With no `sce-build/src` beside
/// the copy the module asks the binary nothing, so a stub stands in for the
/// generator. Returns the checkout's root, with its links resolved: that is
/// how a process started in it sees its working directory.
fn locator_checkout(scratch: &Path) -> PathBuf {
    let root = std::fs::canonicalize(scratch)
        .expect("the scratch directory resolves")
        .join("checkout");
    std::fs::create_dir_all(root.join("cmake")).expect("create the module directory");
    std::fs::create_dir_all(root.join("probe").join("tests")).expect("create the probe");
    std::fs::copy(
        repo_root().join("cmake").join("SCEFindCodegen.cmake"),
        root.join("cmake").join("SCEFindCodegen.cmake"),
    )
    .expect("copy the locator");
    // `project(... NONE)`: no compiler probe, as in the test above.
    std::fs::write(
        root.join("probe").join("CMakeLists.txt"),
        format!(
            "cmake_minimum_required(VERSION 3.16)\n\
             project(sce_codegen_path_probe NONE)\n\
             include(\"{}/cmake/SCEFindCodegen.cmake\")\n\
             add_subdirectory(tests)\n",
            root.display()
        ),
    )
    .expect("write the probe");
    std::fs::write(
        root.join("probe").join("tests").join("CMakeLists.txt"),
        "message(STATUS \"RESOLVED=${SCE_CODEGEN}\")\n",
    )
    .expect("write the probe's subdirectory");
    root
}

/// Configure the probe of `checkout` from `checkout` itself, as a command
/// printed "from the root of a clean checkout" is run there. Returns CMake's
/// exit status and its combined output.
fn configure_from(cmake: &Path, checkout: &Path, define: Option<&str>) -> (bool, String) {
    let mut cmd = std::process::Command::new(cmake);
    cmd.current_dir(checkout)
        .arg("-S")
        .arg("probe")
        .arg("-B")
        .arg("probe/build");
    if let Some(define) = define {
        cmd.arg(define);
    }
    let out = cmd.output().expect("cmake runs");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// What the probe's subdirectory read `SCE_CODEGEN` as.
fn resolved_in_a_subdirectory(output: &str) -> Option<&str> {
    output.lines().find_map(|line| {
        line.split_once("RESOLVED=")
            .map(|(_, path)| path.trim_end())
    })
}

/// A relative generator path given with `-D` names the file from the
/// directory cmake ran in, in every subdirectory.
///
/// A gate printed `cmake -S . -B <tree> ... -DSCE_CODEGEN=target/debug/sce-codegen`
/// to be run from the root of a clean checkout, and the build that followed
/// stopped on "'tests/target/debug/sce-codegen', needed by
/// 'tests/w3c/aot_briefs.checked', missing": the untyped cache entry kept the
/// relative text, and the generation rules of `tests/` resolved it against
/// their own build directory. The stub sits where the locator's own search
/// does not look, so only the path as given can name it.
///
/// The cache then holds an absolute path, which the stale-path check reads
/// as it reads one the search wrote: the second configure, after the stub is
/// gone, drops it.
#[test]
fn a_relative_generator_path_names_the_file_from_where_cmake_ran() {
    let Some(cmake) = common::cmake::cmake_or_skip("resolve the generator by the CMake locator")
    else {
        return;
    };
    let scratch = tempfile::tempdir().expect("scratch dir");
    let checkout = locator_checkout(scratch.path());
    std::fs::create_dir_all(checkout.join("bin")).expect("create the stub's directory");
    let stub = checkout.join("bin").join("sce-codegen");
    common::executable::install_executable(&stub, "#!/bin/sh\nexit 0\n").expect("install stub");

    let (ok, first) = configure_from(&cmake, &checkout, Some("-DSCE_CODEGEN=bin/sce-codegen"));
    assert!(
        ok,
        "the configure refused a generator path that names a file:\n{first}"
    );
    let expected = stub.display().to_string();
    assert_eq!(
        resolved_in_a_subdirectory(&first),
        Some(expected.as_str()),
        "a subdirectory read the generator path otherwise than as the file it \
         names from where cmake ran; its rules resolve a relative path against \
         their own build directory:\n{first}"
    );

    std::fs::remove_file(&stub).expect("remove the stub the cache names");
    let (_, second) = configure_from(&cmake, &checkout, None);
    assert!(
        second.contains(&format!(
            "SCE: cached sce-codegen '{expected}' no longer exists"
        )),
        "the cache kept a generator path given relative after its file was \
         gone:\n{second}"
    );
}

/// An empty `-DSCE_CODEGEN=` names no generator, and the search runs.
///
/// Kept as an entry, empty, it is a result `find_program` takes as found
/// already: the search would not run, and the configure would stop on "not
/// found" with a generator in the checkout's debug profile.
#[test]
fn an_empty_generator_path_leaves_the_search_to_run() {
    let Some(cmake) = common::cmake::cmake_or_skip("resolve the generator by the CMake locator")
    else {
        return;
    };
    let scratch = tempfile::tempdir().expect("scratch dir");
    let checkout = locator_checkout(scratch.path());
    let profile = checkout.join("target").join("debug");
    std::fs::create_dir_all(&profile).expect("create the profile directory");
    let stub = profile.join("sce-codegen");
    common::executable::install_executable(&stub, "#!/bin/sh\nexit 0\n").expect("install stub");

    let (ok, output) = configure_from(&cmake, &checkout, Some("-DSCE_CODEGEN="));
    assert!(
        ok,
        "an empty generator path stopped the configure:\n{output}"
    );
    assert_eq!(
        resolved_in_a_subdirectory(&output),
        Some(stub.display().to_string().as_str()),
        "the search did not find the generator in the checkout's debug \
         profile:\n{output}"
    );
}

/// The release fallback must actually resolve, in both directions.
///
/// A search order is the kind of thing that reads correct and is
/// inert: the locators are the only reason a tree holding an older
/// release build still works, and nothing else in the suite would
/// notice if the second candidate were never consulted. This drives
/// the shell locator — the one the regen scripts and the Go harnesses
/// share — against a sandbox holding one profile at a time.
#[test]
fn the_shell_locator_finds_the_generator_in_either_profile() {
    let root = repo_root();
    let sandbox = std::env::temp_dir().join(format!("sce-codegen-locator-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);

    let resolve = |profiles: &[&str]| -> String {
        let _ = std::fs::remove_dir_all(&sandbox);
        for profile in profiles {
            let dir = sandbox.join("target").join(profile);
            std::fs::create_dir_all(&dir).expect("create sandbox profile dir");
            let binary = dir.join("sce-codegen");
            common::executable::install_executable(&binary, "#!/bin/sh\nexit 0\n")
                .expect("install stub");
        }
        let script = format!(
            "set -euo pipefail\nsource {}/scripts/lib/sce_codegen.sh\nsce_codegen_path {}\n",
            root.display(),
            sandbox.display(),
        );
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(&script)
            .output()
            .expect("bash runs the locator");
        assert!(
            out.status.success(),
            "the locator failed for profiles {profiles:?}:\n{}",
            String::from_utf8_lossy(&out.stderr),
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };

    let debug_only = resolve(&["debug"]);
    let release_only = resolve(&["release"]);
    let both = resolve(&["release", "debug"]);
    let _ = std::fs::remove_dir_all(&sandbox);

    assert!(
        debug_only.ends_with("target/debug/sce-codegen"),
        "a tree holding only a debug build must resolve to it; got {debug_only:?}",
    );
    assert!(
        release_only.ends_with("target/release/sce-codegen"),
        "a tree holding only a release build must still work — that is the \
         entire reason the second candidate exists; got {release_only:?}",
    );
    assert!(
        both.ends_with("target/debug/sce-codegen"),
        "with both profiles present the freshly built profile must win, or a \
         stale release binary silently outranks it; got {both:?}",
    );
}

/// A binary that exists is not the same as a binary built from these
/// sources, and the shell locator must ask.
///
/// `sce_codegen_require` handed back whatever `target/` held. That is
/// the locator the 46 regen scripts go through, so
/// `regen_all_committed_trees.sh` refreshed the W3C trees with a
/// generator predating the edit being regenerated for — and then
/// rebuilt mid-script, for a later phase that happened to go through
/// cargo, leaving one working tree holding artifacts from two different
/// generators. The other three locators already avoid this: CMake asks
/// `verify-generator`, Gradle and the Python harness rebuild whenever
/// cargo is present.
///
/// Driven against a sandbox rather than read: the property is which of
/// two commands the function runs, and a stale binary is exactly what
/// the real tree does not have when the suite runs.
#[test]
fn the_shell_locator_rebuilds_a_generator_that_disagrees_with_the_tree() {
    let root = repo_root();
    let sandbox = std::env::temp_dir().join(format!("sce-codegen-witness-{}", std::process::id()));

    // `verify_exit` is what the planted binary answers `verify-generator`
    // with: 20 is the CLI's "stale or unwitnessed", 0 is "current".
    let run = |verify_exit: i32| -> (String, bool) {
        let _ = std::fs::remove_dir_all(&sandbox);
        let bin_dir = sandbox.join("target/debug");
        let fake_path = sandbox.join("fakebin");
        std::fs::create_dir_all(&bin_dir).expect("create sandbox profile dir");
        std::fs::create_dir_all(&fake_path).expect("create fake PATH dir");

        let write_exec = |path: &std::path::Path, body: &str| {
            common::executable::install_executable(path, body).expect("install stub");
        };

        write_exec(
            &bin_dir.join("sce-codegen"),
            &format!(
                "#!/bin/sh\ncase \"$1\" in verify-generator) exit {verify_exit};; esac\nexit 0\n"
            ),
        );
        // Stands in for the rebuild: records that it ran, and leaves a
        // binary that agrees with the tree.
        write_exec(
            &fake_path.join("cargo"),
            &format!(
                "#!/bin/sh\ntouch {sandbox}/rebuilt\n\
                 printf '#!/bin/sh\\nexit 0\\n' > {sandbox}/target/debug/sce-codegen\n\
                 chmod 755 {sandbox}/target/debug/sce-codegen\nexit 0\n",
                sandbox = sandbox.display()
            ),
        );

        let script = format!(
            "set -euo pipefail\nexport PATH={fake}:$PATH\nsource {root}/scripts/lib/sce_codegen.sh\n\
             sce_codegen_require {sandbox}\n",
            fake = fake_path.display(),
            root = root.display(),
            sandbox = sandbox.display(),
        );
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(&script)
            .output()
            .expect("bash runs the locator");
        assert!(
            out.status.success(),
            "the locator failed with verify exit {verify_exit}:\n{}",
            String::from_utf8_lossy(&out.stderr),
        );
        (
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
            sandbox.join("rebuilt").exists(),
        )
    };

    let (stale_path, stale_rebuilt) = run(20);
    let (current_path, current_rebuilt) = run(0);
    let _ = std::fs::remove_dir_all(&sandbox);

    assert!(
        stale_rebuilt,
        "a generator that disagrees with the tree was handed straight back — \
         every regen script would then re-stamp committed trees with it",
    );
    assert!(
        stale_path.ends_with("target/debug/sce-codegen"),
        "after the rebuild the locator must still name the binary; got {stale_path:?}",
    );
    assert!(
        !current_rebuilt,
        "a generator that already agrees with the tree was rebuilt anyway — the \
         witness exists so a prebuilt binary works where cargo is absent",
    );
    assert!(
        current_path.ends_with("target/debug/sce-codegen"),
        "a current generator must be handed back as found; got {current_path:?}",
    );
}

/// A generator whose rebuild FAILED is refused, not replaced by the stale binary
/// the failed build left in `target/`.
///
/// The locator rebuilt a generator that disagreed with the tree and then looked
/// for a binary without asking whether the build had succeeded, so a tree whose
/// sources did not compile was regenerated with the generator of the sources
/// before the edit. A mutation round measured it (2026-10-15): the edit left a
/// `format!` argument unused, the generator did not compile, every regenerated
/// file came out unchanged, and the round said the test binaries were
/// byte-identical instead of quoting the compiler.
///
/// Driven against a sandbox: the planted binary answers `verify-generator` as
/// stale, and the stand-in for cargo fails the way a compile error does.
///
/// Called the way the regen scripts call it, `CODEGEN="$(sce_codegen_require ..)"`:
/// `set -e` is not inherited into a command substitution, so a failure the
/// function does not turn into its own exit status is invisible to the caller.
/// A bare call would be stopped by `set -e` whatever the function does, and the
/// test would pass against the defect it exists for.
#[test]
fn the_shell_locator_refuses_when_the_rebuild_fails() {
    let root = repo_root();
    let sandbox =
        std::env::temp_dir().join(format!("sce-codegen-failed-build-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&sandbox);
    let bin_dir = sandbox.join("target/debug");
    let fake_path = sandbox.join("fakebin");
    std::fs::create_dir_all(&bin_dir).expect("create sandbox profile dir");
    std::fs::create_dir_all(&fake_path).expect("create fake PATH dir");

    common::executable::install_executable(
        &bin_dir.join("sce-codegen"),
        "#!/bin/sh\ncase \"$1\" in verify-generator) exit 20;; esac\nexit 0\n",
    )
    .expect("install the stale generator");
    common::executable::install_executable(
        &fake_path.join("cargo"),
        "#!/bin/sh\necho 'error: could not compile `sce-build`' >&2\nexit 101\n",
    )
    .expect("install the failing cargo");

    let script = format!(
        "set -euo pipefail\nexport PATH={fake}:$PATH\nsource {root}/scripts/lib/sce_codegen.sh\n\
         CODEGEN=\"$(sce_codegen_require {sandbox})\"\nprintf '%s\\n' \"$CODEGEN\"\n",
        fake = fake_path.display(),
        root = root.display(),
        sandbox = sandbox.display(),
    );
    let out = std::process::Command::new("bash")
        .arg("-c")
        .arg(&script)
        .output()
        .expect("bash runs the locator");
    let _ = std::fs::remove_dir_all(&sandbox);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "a failed rebuild was answered with a generator; stdout {stdout:?}",
    );
    assert!(
        !stdout.contains("target/debug/sce-codegen"),
        "the stale binary was named after the rebuild failed; got {stdout:?}",
    );
    assert!(
        stderr.contains("could not compile"),
        "the compiler's own refusal must reach the caller; got {stderr:?}",
    );
}

/// What one ask of the shell locator came to.
struct Located {
    /// The path it printed, relative to the root it was asked of.
    path: String,
    stderr: String,
    /// Whether it ran cargo.
    built: bool,
}

/// Ask `function` of the shell locator for the generator of a checkout that
/// holds a given one (`bin/sce-codegen`), a built one
/// (`target/debug/sce-codegen`), or neither: each with the exit status it
/// answers `verify-generator` with (0 built from these sources, 20 from
/// others), after saying which of the two it is. The stand-in for cargo records
/// that it ran and leaves a built one that answers 0.
fn ask_the_shell_locator(function: &str, given: Option<i32>, built: Option<i32>) -> Located {
    let scratch = tempfile::tempdir().expect("scratch dir");
    let checkout = scratch.path().join("checkout");
    let shims = scratch.path().join("shims");
    let record = scratch.path().join("cargo-ran");
    std::fs::create_dir_all(&shims).expect("create the stand-in's directory");
    for (place, answer) in [("bin", given), ("target/debug", built)] {
        let dir = checkout.join(place);
        std::fs::create_dir_all(&dir).expect("create the generator's directory");
        if let Some(status) = answer {
            common::executable::install_executable(
                &dir.join("sce-codegen"),
                format!("#!/bin/sh\necho 'the witness of {place}' >&2\nexit {status}\n"),
            )
            .expect("install a generator");
        }
    }
    common::executable::install_executable(
        &shims.join("cargo"),
        format!(
            "#!/bin/sh\ntouch '{record}'\n\
             printf '#!/bin/sh\\nexit 0\\n' > '{built}'\nchmod 755 '{built}'\n",
            record = record.display(),
            built = checkout.join("target/debug/sce-codegen").display(),
        ),
    )
    .expect("install the stand-in for cargo");

    // As the scripts call it: `set -e` does not reach into the substitution.
    let out = std::process::Command::new("bash")
        .arg("-c")
        .arg("set -euo pipefail; source \"$1\"; found=\"$(\"$2\" \"$3\")\"; printf '%s\\n' \"$found\"")
        .arg("locator")
        .arg(repo_root().join("scripts/lib/sce_codegen.sh"))
        .arg(function)
        .arg(&checkout)
        .env(
            "PATH",
            format!(
                "{}:{}",
                shims.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .output()
        .expect("bash runs the locator");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "{function} found no generator with one given answering {given:?} and one built \
         answering {built:?}:\n{stderr}"
    );
    let printed = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let path = printed
        .strip_prefix(&format!("{}/", checkout.display()))
        .unwrap_or_else(|| panic!("{function} named a path outside the checkout: {printed:?}"))
        .to_string();
    Located {
        path,
        stderr,
        built: record.exists(),
    }
}

/// A generator the run was given is the one it runs, whatever this checkout has
/// built, and nothing is built beside it.
#[test]
fn the_shell_locator_takes_the_generator_a_run_was_given() {
    for built in [None, Some(0), Some(20)] {
        let located = ask_the_shell_locator("sce_codegen_require", Some(0), built);
        assert_eq!(
            located.path, "bin/sce-codegen",
            "with a built generator answering {built:?}, the given one was not taken"
        );
        assert!(
            !located.built,
            "the given generator was taken and one was built all the same"
        );
        assert!(
            !located.stderr.contains("is not the generator"),
            "a given generator that is used was reported as one that is not:\n{}",
            located.stderr
        );
    }
    assert_eq!(
        ask_the_shell_locator("sce_codegen_path", Some(0), Some(0)).path,
        "bin/sce-codegen"
    );
}

/// A given generator built from other sources is never run: the search goes on
/// to this checkout's own, current or built now, and what the given one answered
/// is said, since the build that follows is a cost the given one was there to
/// save.
#[test]
fn the_shell_locator_passes_over_a_given_generator_of_other_sources() {
    for (built, must_build) in [(Some(0), false), (Some(20), true), (None, true)] {
        let located = ask_the_shell_locator("sce_codegen_require", Some(20), built);
        assert_eq!(
            located.path, "target/debug/sce-codegen",
            "with a built generator answering {built:?}"
        );
        assert_eq!(
            located.built, must_build,
            "with a built generator answering {built:?}"
        );
        assert!(
            located
                .stderr
                .contains("bin/sce-codegen is not the generator of the sources")
                && located.stderr.contains("the witness of bin"),
            "the given generator was passed over and what it answered was not said:\n{}",
            located.stderr
        );
    }
}

/// A caller whose next step finds the generator in cargo's own place is given
/// that one, built when it must be: a given generator elsewhere does not serve
/// a CMake tree that names `target/debug`.
#[test]
fn the_shell_locator_provides_the_built_generator_to_a_build_that_finds_its_own() {
    for (built, must_build) in [(Some(0), false), (Some(20), true), (None, true)] {
        let located = ask_the_shell_locator("sce_codegen_require_built", Some(0), built);
        assert_eq!(
            located.path, "target/debug/sce-codegen",
            "with a built generator answering {built:?}"
        );
        assert_eq!(
            located.built, must_build,
            "with a built generator answering {built:?}"
        );
    }
}

/// What one run of `scripts/build_codegen_product.sh` left.
struct ProductBuild {
    ok: bool,
    stderr: String,
    /// What `bin/sce-codegen` holds afterwards, when there is one.
    product: Option<String>,
    /// What cargo was run with: its words, and `CARGO_INCREMENTAL`.
    cargo: String,
}

/// Run the script that builds the generator to be given to other runs, in a
/// checkout of its own that holds one from before. The stand-in for cargo
/// records what it was run with and leaves a program that carries `names` and
/// answers `verify-generator` with `status`; `<home>` and `<checkout>` in
/// `names` stand for Cargo's home and the checkout.
fn build_the_product(names: &str, status: i32) -> ProductBuild {
    let scratch = tempfile::tempdir().expect("scratch dir");
    // Links resolved, as git names the root it is asked for.
    let scratch = std::fs::canonicalize(scratch.path()).expect("the scratch directory resolves");
    let checkout = scratch.join("checkout");
    let home = scratch.join("cargo-home");
    let shims = scratch.join("shims");
    let record = scratch.join("cargo-ran");
    for dir in [
        &checkout.join("scripts/lib"),
        &checkout.join("bin"),
        &checkout.join("target/debug"),
        &home,
        &shims,
    ] {
        std::fs::create_dir_all(dir).expect("create the checkout");
    }
    for file in [
        "scripts/build_codegen_product.sh",
        "scripts/lib/sce_codegen.sh",
        "scripts/lib/reproducible_paths.sh",
    ] {
        std::fs::copy(repo_root().join(file), checkout.join(file)).expect("copy the script");
    }
    let made = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .arg(&checkout)
        .status()
        .expect("git runs");
    assert!(made.success(), "git made no repository of the checkout");
    let product = checkout.join("bin/sce-codegen");
    common::executable::install_executable(&product, "#!/bin/sh\n# from before\nexit 0\n")
        .expect("install the product from before");
    let carried = names
        .replace("<home>", &home.display().to_string())
        .replace("<checkout>", &checkout.display().to_string());
    common::executable::install_executable(
        &shims.join("cargo"),
        format!(
            "#!/bin/sh\necho \"$* incremental=$CARGO_INCREMENTAL\" > '{record}'\n\
             printf '#!/bin/sh\\n# %s\\necho the witness said no >&2\\nexit {status}\\n' '{carried}' \
             > '{built}'\nchmod 755 '{built}'\n",
            record = record.display(),
            built = checkout.join("target/debug/sce-codegen").display(),
        ),
    )
    .expect("install the stand-in for cargo");

    let out = std::process::Command::new("bash")
        .arg("scripts/build_codegen_product.sh")
        .current_dir(&checkout)
        .env("CARGO_HOME", &home)
        .env_remove("SCE_CARGO_HOME_MAPPED")
        .env(
            "PATH",
            format!(
                "{}:{}",
                shims.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .output()
        .expect("bash runs the script");
    ProductBuild {
        ok: out.status.success(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        product: std::fs::read_to_string(&product).ok(),
        cargo: std::fs::read_to_string(&record).unwrap_or_default(),
    }
}

/// The generator handed to other runs is the program cargo built from the lock
/// file, linked without its debug info and compiled without the incremental
/// partition, in the place a run looks for a given one.
#[test]
fn the_product_is_the_generator_built_without_what_rests_on_the_checkout() {
    let built = build_the_product("compiled from registry/src", 0);
    assert!(built.ok, "the product was not built:\n{}", built.stderr);
    let product = built
        .product
        .expect("the product is where it is looked for");
    assert!(
        product.contains("compiled from registry/src"),
        "the product is not what this build made:\n{product}"
    );
    for word in [
        "--locked",
        "--bin sce-codegen",
        "-C strip=debuginfo",
        "incremental=0",
    ] {
        assert!(
            built.cargo.contains(word),
            "cargo was not given {word}: {}",
            built.cargo
        );
    }
}

/// A generator that names the machine it was built on is not handed out, nor is
/// one its readers would pass over, and neither leaves the one from before in
/// its place.
#[test]
fn a_product_that_names_a_machine_or_answers_for_other_sources_is_not_handed_out() {
    for (names, status, said) in [
        ("<home>/registry/src/a.rs", 0, "names "),
        ("<checkout>/sce-build/src/lib.rs", 0, "names "),
        ("nothing", 20, "the witness said no"),
    ] {
        let built = build_the_product(names, status);
        assert!(
            !built.ok,
            "a generator that carries {names} and answers {status} was handed out"
        );
        assert!(
            built.stderr.contains(said),
            "the refusal of one that carries {names} and answers {status} does not say why:\n{}",
            built.stderr
        );
        assert_eq!(
            built.product, None,
            "the refusal of one that carries {names} and answers {status} left a product"
        );
    }
}

/// The Python locator hands back no generator that answers it was not built from
/// the checkout it locates in, whether it found one a download left or one cargo
/// just built, and hands back one that answers it was.
///
/// Driven against a sandbox: the planted binary answers `verify-generator` with
/// 20, the CLI's "stale or unwitnessed", or 0, and records what it was asked; the
/// stand-in for cargo succeeds and builds nothing, so the planted binary is what
/// the locator finds. The question is the generator's own, asked of the root the
/// locator was given; the locator holds no copy of the comparison.
#[test]
fn the_python_locator_refuses_a_generator_not_built_from_its_checkout() {
    let root = repo_root();
    let sandbox = std::env::temp_dir().join(format!("sce-codegen-python-{}", std::process::id()));

    let run = |verify_exit: i32| -> (std::process::Output, String) {
        let _ = std::fs::remove_dir_all(&sandbox);
        let bin_dir = sandbox.join("target/debug");
        let fake_path = sandbox.join("fakebin");
        std::fs::create_dir_all(&bin_dir).expect("create sandbox profile dir");
        std::fs::create_dir_all(&fake_path).expect("create fake PATH dir");
        common::executable::install_executable(
            &bin_dir.join("sce-codegen"),
            format!(
                "#!/bin/sh\ncase \"$1\" in verify-generator)\n  \
                 echo \"$@\" > {sandbox}/asked\n  \
                 echo 'built from other sources than these' >&2\n  \
                 exit {verify_exit};;\nesac\nexit 0\n",
                sandbox = sandbox.display()
            ),
        )
        .expect("install the planted generator");
        common::executable::install_executable(&fake_path.join("cargo"), "#!/bin/sh\nexit 0\n")
            .expect("install the stand-in for cargo");

        let program = format!(
            "import sys\nfrom pathlib import Path\nsys.path.insert(0, {tests:?})\n\
             import _sce_codegen\nprint(_sce_codegen.require(Path({sandbox:?})))\n",
            tests = root
                .join("backends/python/forge-runtime/tests")
                .display()
                .to_string(),
            sandbox = sandbox.display().to_string(),
        );
        let path = format!(
            "{}:{}",
            fake_path.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = std::process::Command::new("python3")
            .arg("-B")
            .arg("-c")
            .arg(&program)
            .env("PATH", path)
            .output()
            .expect("python3 runs the locator");
        let asked = std::fs::read_to_string(sandbox.join("asked")).unwrap_or_default();
        (out, asked)
    };

    let (stale, stale_asked) = run(20);
    let (current, current_asked) = run(0);
    let _ = std::fs::remove_dir_all(&sandbox);

    let expected_question = format!("verify-generator --root {}", sandbox.display());
    let stale_stdout = String::from_utf8_lossy(&stale.stdout);
    let stale_stderr = String::from_utf8_lossy(&stale.stderr);
    assert!(
        !stale.status.success(),
        "a generator that answered it was built from other sources was handed \
         back: {stale_stdout:?}"
    );
    assert!(
        !stale_stdout.contains("sce-codegen"),
        "the refused generator was named: {stale_stdout:?}"
    );
    assert!(
        stale_stderr.contains("is not the generator of")
            && stale_stderr.contains("built from other sources than these")
            && stale_stderr.contains("cargo build --bin sce-codegen --features cli -p sce-build"),
        "the refusal must say what was refused, carry the generator's answer and \
         the command that repairs it: {stale_stderr}"
    );
    assert_eq!(stale_asked.trim(), expected_question);

    assert!(
        current.status.success(),
        "a generator that answered it was built from these sources was refused: {}",
        String::from_utf8_lossy(&current.stderr)
    );
    assert!(
        String::from_utf8_lossy(&current.stdout)
            .trim()
            .ends_with("target/debug/sce-codegen"),
        "a current generator must be handed back as found: {:?}",
        String::from_utf8_lossy(&current.stdout)
    );
    assert_eq!(current_asked.trim(), expected_question);
}

/// The question both tasks of the root Gradle build put to a generator is the
/// generator's own: `verify-generator --root <checkout>`, a yes by its exit
/// status alone.
fn assert_the_generator_answers_for_itself(root_build: &str) {
    let answer = root_build
        .split_once("class SceCodegenAnswer(")
        .and_then(|(_, after)| after.split_once("\n}"))
        .expect("build.gradle.kts declares `SceCodegenAnswer`")
        .0;
    for needle in [
        "commandLine(program.absolutePath, \"verify-generator\", \"--root\", checkout)",
        "val yes: Boolean get() = result.exitValue == 0",
    ] {
        assert!(
            answer.contains(needle),
            "`SceCodegenAnswer` no longer has {needle}:\n{answer}"
        );
    }
}

/// Gradle builds the generator unless the one in cargo's place answers that it
/// was built from this checkout's sources, the rule of the shell locator's
/// `sce_codegen_require_built`: with none there, or with one of other sources,
/// cargo builds it, whatever Gradle remembers of an earlier run, and a file
/// being there is no answer. Whichever way it goes the build's log says so. Read
/// rather than run: Gradle is not run by this suite.
///
/// Turns red if a branch of the predicate takes a generator nobody asked
/// (`return true`), if the answer is not the task's, or if the task is given an
/// input list, by which Gradle would call a generator of other sources up to
/// date.
#[test]
fn gradle_builds_the_generator_unless_the_one_in_place_answers_for_the_checkout() {
    let root_build = std::fs::read_to_string(repo_root().join("build.gradle.kts"))
        .expect("read build.gradle.kts");
    assert_the_generator_answers_for_itself(&root_build);
    let task_type = root_build
        .split_once("abstract class BuildSceCodegen : Exec() {")
        .and_then(|(_, after)| after.split_once("\n}"))
        .expect("build.gradle.kts declares the task type `BuildSceCodegen`")
        .0;
    for needle in [
        "onlyIf(\"cargo is on PATH\")",
        "!holdsTheCheckoutsGenerator()",
        "outputs.upToDateWhen { false }",
        "if (!program.isFile) {\n            return false\n        }",
        "SceCodegenAnswer(execOperations, program, checkout.get())",
        "return answer.yes",
    ] {
        assert!(
            task_type.contains(needle),
            "`BuildSceCodegen` no longer has {needle}:\n{task_type}"
        );
    }
    assert!(
        !task_type.contains("return true"),
        "a branch of `BuildSceCodegen` keeps a generator that was not asked:\n{task_type}"
    );
    assert_eq!(
        task_type.matches("logger.lifecycle(").count(),
        3,
        "a generator is kept, refused or could not be asked, and the log says which:\n{task_type}"
    );

    let registered = root_build
        .split_once("tasks.register<BuildSceCodegen>(\"buildSceCodegen\") {")
        .and_then(|(_, after)| after.split_once("\n}"))
        .expect("build.gradle.kts registers `buildSceCodegen` of its type")
        .0;
    for needle in [
        "commandLine(sceCodegenBuildArgs)",
        "built.set(rootProject.layout.projectDirectory.file(sceCodegenBuiltRelative))",
        "checkout.set(rootProject.projectDir.absolutePath)",
    ] {
        assert!(
            registered.contains(needle),
            "`buildSceCodegen` is no longer registered with {needle}:\n{registered}"
        );
    }
    for refused in ["onlyIf", "inputs."] {
        assert!(
            !registered.contains(refused),
            "`buildSceCodegen` is registered with `{refused}`, and whether it runs is its \
             type's to say:\n{registered}"
        );
    }
}

/// Every Gradle task that generates with `sce-codegen` runs a binary the root
/// build held to the checkout's sources: it depends on `:verifySceCodegen`,
/// which asks the binary the modules run (`sceCodegenRelative`)
/// `verify-generator --root <checkout>` after `:buildSceCodegen`, and so fails
/// the build on any answer but yes. A task that depended on `:buildSceCodegen`
/// alone would generate with a downloaded artifact of another revision
/// unasked. The task is of a type whose binary is a declared input file and
/// whose skip is its own predicate over that property, the form the
/// configuration cache stores, never a value of the script captured in a
/// closure. Read rather than run: Gradle is not run by this suite.
#[test]
fn every_gradle_generation_runs_a_generator_held_to_the_checkout() {
    let root = repo_root();
    let read = |relative: &str| {
        std::fs::read_to_string(root.join(relative))
            .unwrap_or_else(|e| panic!("read {relative}: {e}"))
    };

    let root_build = read("build.gradle.kts");
    let task_type = root_build
        .split_once("abstract class VerifySceCodegen : DefaultTask() {")
        .and_then(|(_, after)| after.split_once("\n}"))
        .expect("build.gradle.kts declares the task type `VerifySceCodegen`")
        .0;
    for needle in [
        "@get:InputFile",
        "abstract val codegen: RegularFileProperty",
        "abstract val execOperations: ExecOperations",
        "onlyIf(",
        "codegen.get().asFile.isFile",
        "SceCodegenAnswer(execOperations, program, checkout.get())",
        "if (!answer.yes)",
        "throw GradleException(",
    ] {
        assert!(
            task_type.contains(needle),
            "`VerifySceCodegen` no longer has {needle}:\n{task_type}"
        );
    }
    assert_the_generator_answers_for_itself(&root_build);
    let registered = root_build
        .split_once("tasks.register<VerifySceCodegen>(\"verifySceCodegen\") {")
        .and_then(|(_, after)| after.split_once("\n}"))
        .expect("build.gradle.kts registers `verifySceCodegen` of its type")
        .0;
    for needle in [
        "dependsOn(\"buildSceCodegen\")",
        "codegen.set(rootProject.layout.projectDirectory.file(sceCodegenRelative))",
        "checkout.set(rootProject.projectDir.absolutePath)",
    ] {
        assert!(
            registered.contains(needle),
            "`verifySceCodegen` is no longer registered with {needle}:\n{registered}"
        );
    }
    assert!(
        !registered.contains("onlyIf"),
        "the registration captures a value of the script in a predicate, which the \
         configuration cache refuses; the skip is the task type's own"
    );

    let mut generating = 0;
    for relative in tracked_files()
        .into_iter()
        .filter(|path| path.ends_with(".gradle.kts") && path != "build.gradle.kts")
    {
        let text = read(relative.as_str());
        let direct = text.matches("dependsOn(\":buildSceCodegen\")").count();
        assert_eq!(
            direct, 0,
            "{relative} depends on `:buildSceCodegen` directly, so it would generate \
             with a binary nobody held to the checkout; depend on `:verifySceCodegen`"
        );
        generating += text.matches("dependsOn(\":verifySceCodegen\")").count();
    }
    // The six generating tasks of forge-runtime, w3c's and lowered-ecma262's:
    // a scan that found none would pass as loudly as a clean tree.
    assert!(
        generating >= 8,
        "only {generating} Gradle tasks depend on `:verifySceCodegen`"
    );
}

/// The scripts that write committed trees and must stay, named so that a scan
/// whose selection matched nothing still fails. ADR 0097 retired the per-stem
/// regen scripts (90 of them on 2026-11-16, 6 left after it) for the trees
/// `tools/codegen/trees/*.toml` declares, so a floor on how many scripts the
/// naming convention finds measures retirements, not the scan: these two are
/// what the convention and the declared trees are reached by.
const TREE_ENTRY_POINTS: &[&str] = &[
    // The one command for a declared tree, for a person and for a casefile's
    // `mutation_regen` alike.
    "scripts/materialize.sh",
    // Every committed tree in one run, the declared ones through `materialize`.
    "scripts/regen_all_committed_trees.sh",
];

/// Scripts of the regen naming convention that reach no generator binary, each
/// with why. Each is held to that: a code line of one that names the generator
/// fails the test, since it would then reach a binary without the locator.
const REACHES_NO_GENERATOR: &[(&str, &str)] = &[
    (
        "scripts/regen_bazel_crates.sh",
        "writes cargo-bazel-lock.json with crate_universe's own program from \
         Cargo.lock and the manifests (docs/adr/0237, D1); no document is read \
         and nothing the generator writes is written",
    ),
    (
        "scripts/regen_corpus_expected_logs.sh",
        "writes the expected logs of the TTCN-3 corpus by running the Rust runner \
         programs cargo builds; the trees those are built from are written by their \
         crate's build script into its OUT_DIR (docs/adr/0097), not by this script",
    ),
];

/// Every script that writes committed trees reaches the generator through the
/// shell locator.
///
/// The locator is not only where the binary is found — it is also where a
/// binary built from other sources is rebuilt before use, by asking its
/// witness (`verify-generator`). A script that reaches the generator some other
/// way can refresh a committed tree with a generator predating the very edit
/// it regenerates for, and one commit then holds trees from two generators.
///
/// The scripts are the regen naming convention (`scripts/regen_*.sh`) and the
/// entry of the declared trees (`scripts/materialize.sh`). Stated over the
/// scripts rather than over the locator, because the rebuild lives in one place
/// and a test that read it back there would be asking the fix whether it
/// applied itself. What can actually drift is a script that stops going
/// through the locator.
#[test]
fn every_regen_script_sources_the_shell_locator() {
    let root = repo_root();
    let mut scanned: Vec<String> = Vec::new();
    let mut orphans: Vec<String> = Vec::new();
    let mut exemptions_broken: Vec<String> = Vec::new();

    for rel in tracked_files() {
        let Some(name) = rel.strip_prefix("scripts/") else {
            continue;
        };
        let by_convention = name.starts_with("regen_") && name.ends_with(".sh");
        if !by_convention && !TREE_ENTRY_POINTS.contains(&rel.as_str()) {
            continue;
        }
        scanned.push(rel.clone());
        let text = std::fs::read_to_string(root.join(&rel))
            .unwrap_or_else(|e| panic!("{rel} is tracked and cannot be read: {e}"));
        if REACHES_NO_GENERATOR.iter().any(|(path, _)| *path == rel) {
            if code_lines(&text)
                .any(|(_, l)| l.contains("sce-codegen") || l.contains("sce_codegen"))
            {
                exemptions_broken.push(rel);
            }
            continue;
        }
        if !code_lines(&text).any(|(_, l)| l.contains("lib/sce_codegen.sh")) {
            orphans.push(rel);
        }
    }

    let missing: Vec<&&str> = TREE_ENTRY_POINTS
        .iter()
        .filter(|entry| !scanned.iter().any(|rel| rel == *entry))
        .collect();
    assert!(
        missing.is_empty(),
        "the scan did not reach {missing:?} (it read {scanned:?}), so the selection \
         this walks moved and a clean result would mean nothing",
    );
    let stale: Vec<&str> = REACHES_NO_GENERATOR
        .iter()
        .map(|(path, _)| *path)
        .filter(|path| !scanned.iter().any(|rel| rel == path))
        .collect();
    assert!(
        stale.is_empty(),
        "{stale:?} is listed as reaching no generator and is no script the scan \
         reads; drop the entry rather than keep an allowance a script could take",
    );
    assert!(
        exemptions_broken.is_empty(),
        "{exemptions_broken:?} is listed as reaching no generator and names it on a \
         code line: source scripts/lib/sce_codegen.sh and drop the entry",
    );
    assert!(
        orphans.is_empty(),
        "{} regen script(s) do not source scripts/lib/sce_codegen.sh, so they \
         inherit neither the binary search nor the rebuild of a stale binary, \
         and can regenerate a committed tree with the wrong generator: \
         {orphans:#?}",
        orphans.len(),
    );
}
