// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Every CMake step that runs the code generator must declare the
// templates as an input.
//
// A generated source file depends on two things: the SCXML it was
// rendered from, and the ~120 jinja2 templates that rendered it. CMake
// is told about the first by `DEPENDS` and about the second only by a
// `DEPFILE`, which `sce-codegen --write-deps` writes. A step missing the
// depfile does not fail loudly — it silently reuses a stale artefact
// after a template edit, so a template fix appears not to work and the
// build reports success. Measured before this gate existed:
//
//   editing `templates/state_machine.jinja2`      →  0 of 21 C++
//     integration artefacts regenerated
//   editing `templates/c/state_machine.c.jinja2`  → 74 of 270 C11
//     artefacts regenerated (the rest reached only via a dependency
//     chain, which is coincidence rather than declared dependency)
//
// The defect cost real time: a C11 template fix in this repo had to be
// forced through with a manual `rm` of the generated `.c`, twice, before
// the cause was found. `docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md` claimed
// "the build itself is the §6.2.6 freshness invariant" for the C11
// backend, which was false for exactly this reason.
//
// This is a source-scanning gate, so it carries a floor: a scan that
// silently matches nothing reads every bit as green as a correct tree.

use sce_repository_tests as common;

use std::path::{Path, PathBuf};

/// Roots under which every CMake file is scanned.
///
/// Discovered from what git tracks under them, not listed. A hand-kept
/// list is what made the first version of this gate read as full coverage
/// while checking 12 of the 153 codegen steps in the tree — it named the
/// three files the author happened to be editing, and the generator is
/// invoked from nine. The same defect the gate exists to catch, in the
/// gate.
const SCAN_ROOTS: &[&str] = &["cmake", "tests", "backends"];

/// Measured lower bound on codegen invocations found that way — read
/// off a run with the floor set impossibly high, not guessed. A step that
/// stops being scanned (renamed file, changed invocation spelling, a root
/// dropped above) pushes the count below it.
///
/// Coverage is measured per site rather than assumed: deleting any single
/// `DEPFILE` keyword turns this gate red.
///
/// A site is a command as written, not a generation the build runs: the
/// Mesh fixtures of the test tree, 139 commands written out one per file
/// until 2026-11-03, are now every one declared by the single command in
/// `_sce_codegen_generation_declare` (cmake/SCECodegenPlan.cmake), which
/// every `sce_codegen_generation` call is declared by, which is why the
/// floor fell from 150 to the 38 sites measured then. The C11 tests' 19
/// commands, the four projects configured on their own (`backends/<c|cpp>/
/// forge-runtime/tests/<round_trip|conformance>`) and the public functions
/// of `cmake/SCECodegen.cmake` went the same way on 2026-11-04: the sites
/// left are that one command and the six the W3C and integration routes
/// declare from their own plans, counted by reading every file the scan
/// reads.
const MIN_CODEGEN_INVOCATIONS: usize = 7;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent directory")
        .to_path_buf()
}

/// Split a CMake file into `add_custom_command(...)` bodies by tracking
/// parenthesis depth. A brace-counting split rather than a regex because
/// these blocks nest quoted parens (generator expressions, shell
/// fragments) that a non-greedy match would cut short — the same failure
/// mode that made an earlier literal-scanning gate report truncated
/// values as correct.
fn custom_command_bodies(text: &str) -> Vec<String> {
    const OPEN: &str = "add_custom_command(";
    let mut out = Vec::new();
    let bytes: Vec<char> = text.chars().collect();
    let mut search_from = 0usize;

    while let Some(rel) = text[search_from..].find(OPEN) {
        let start_byte = search_from + rel + OPEN.len();
        let start = text[..start_byte].chars().count();
        let mut depth = 1usize;
        let mut i = start;
        let mut in_quote = false;
        while i < bytes.len() && depth > 0 {
            match bytes[i] {
                '"' => in_quote = !in_quote,
                '(' if !in_quote => depth += 1,
                ')' if !in_quote => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        out.push(bytes[start..i.saturating_sub(1)].iter().collect());
        search_from = start_byte;
    }
    out
}

/// Does this command body invoke the generator to write files a build
/// compiles?
///
/// Every spelling a generation has, and matching only the first would leave
/// a site unscanned: the routes inline the binary and `generate` on the
/// COMMAND line (`generate-conformance` spells the same prefix), a document
/// set is `orchestrate`, and the one command of `sce_codegen_generation`
/// (cmake/SCECodegenPlan.cmake) runs the command its plan names
/// (`"${SCE_CODEGEN}" ${<PREFIX>_RUN}`), which is any of the three.
/// Targeting one spelling reads as full coverage while silently skipping the
/// others — the failure mode of aiming a scan at a single name. A command
/// assembled in a variable before it is run is refused outright by
/// `no_cmake_file_of_the_tree_declares_a_generation_by_hand`.
fn runs_codegen(body: &str) -> bool {
    body.contains("SCE_CODEGEN}\" generate")
        || body.contains("SCE_CODEGEN} generate")
        || body.contains("SCE_CODEGEN}\" orchestrate")
        || body.contains("SCE_CODEGEN} orchestrate")
        || (body.contains("SCE_CODEGEN}\" ${") && body.contains("_RUN}"))
}

/// Every `CMakeLists.txt` / `*.cmake` under `SCAN_ROOTS`, skipping build
/// output. Sorted so a failure lists files in a stable order.
///
/// Tracked rather than walked: a CMake file nobody committed is not a step
/// the build runs, and a walk read whatever a local configure had written.
fn cmake_files(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = common::repository::paths_git_tracks(SCAN_ROOTS)
        .into_iter()
        .filter(|rel| {
            let (dirs, name) = rel.rsplit_once('/').unwrap_or(("", rel));
            // Generated trees restate the source commands; scanning them
            // would double-count and pin the floor to whatever happens to
            // be configured locally.
            let generated = dirs.split('/').any(|d| d == "build" || d.starts_with('.'));
            !generated && (name == "CMakeLists.txt" || name.ends_with(".cmake"))
        })
        .map(|rel| root.join(rel))
        .collect();
    found.sort();
    found
}

#[test]
fn every_codegen_step_declares_its_template_inputs() {
    let root = repo_root();
    let mut violations: Vec<String> = Vec::new();
    let mut scanned = 0usize;

    for path in cmake_files(&root) {
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!("{rel} is readable: {e} — the gate cannot scan what it cannot open")
        });

        for body in custom_command_bodies(&text) {
            if !runs_codegen(&body) {
                continue;
            }
            scanned += 1;

            let output = body
                .lines()
                .find_map(|l| l.trim().strip_prefix("OUTPUT "))
                .unwrap_or("<unnamed>")
                .trim()
                .to_string();

            // Both halves are required and neither implies the other:
            // `--write-deps` without `DEPFILE` writes a file nobody
            // reads, and `DEPFILE` without `--write-deps` points CMake
            // at a file that is never produced.
            //
            // In the command itself: every command that runs the generator
            // names its arguments on its COMMAND line, and one assembled
            // in a variable first is refused by
            // `no_cmake_file_of_the_tree_declares_a_generation_by_hand`.
            let writes = body.contains("--write-deps");
            // `DEPFILE` as a CMake keyword, which is an argument of its
            // own on its own line — not as a substring. Substring
            // matching passed unconditionally because the depfile paths
            // are held in variables *named* `_PARENT_DEPFILE` /
            // `_CHILD_DEPFILE`, so `--write-deps "${_PARENT_DEPFILE}"`
            // satisfied the check on its own. Deleting the real keyword
            // left the gate green; only mutating each fixed site
            // individually surfaced it.
            let declares = body.lines().any(|l| l.trim_start().starts_with("DEPFILE "));

            // No escape hatch. This gate used to accept a step that
            // merely named `.jinja2` files in `DEPENDS`, because the two
            // `generate-conformance` harness steps had no other option —
            // that subcommand took no `--write-deps`, so they listed
            // `harness.*.jinja2` plus a `file(GLOB ... CONFIGURE_DEPENDS)`
            // over the per-kind fragments.
            //
            // A hand-written list is strictly weaker than a depfile and
            // the two steps showed both ways it is weaker: the glob named
            // the fragments the scaffold includes directly and nothing
            // *those* pull in, and neither step named a single fixture
            // document even though the harness folds every one of them
            // into its `source-hash`. Once `generate-conformance` learned
            // `--write-deps` the exemption had nothing left to protect,
            // and keeping it would leave the gate accepting the weaker
            // declaration from any step that happens to spell `.jinja2`.
            if !(writes && declares) {
                violations.push(format!(
                    "{rel}: codegen step for {output} is missing {}\n  \
                     A template edit will leave its output stale and the build will \
                     reuse it silently. Add `--write-deps \"<output>.d\"` to the \
                     COMMAND and `DEPFILE \"<output>.d\"` to the command, as \
                     SCECodegen.cmake does.",
                    match (writes, declares) {
                        (false, false) => "both `--write-deps` and `DEPFILE`",
                        (false, true) => "`--write-deps` (DEPFILE names a file nothing writes)",
                        _ => "`DEPFILE` (the depfile is written but never read)",
                    }
                ));
            }
        }
    }

    assert!(
        violations.is_empty(),
        "codegen steps do not declare their template inputs:\n\n{}",
        violations.join("\n\n"),
    );

    assert!(
        scanned >= MIN_CODEGEN_INVOCATIONS,
        "scanned only {scanned} codegen invocations, floor {MIN_CODEGEN_INVOCATIONS} — \
         the scan stopped matching, so a green result here means nothing was checked \
         rather than that everything passed",
    );
}
