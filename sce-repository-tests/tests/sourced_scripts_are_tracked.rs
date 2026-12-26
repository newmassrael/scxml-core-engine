// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// A script this repo sources must exist in a fresh checkout.
//
// `.gitignore` carried an unanchored `lib/` rule aimed at build output.
// It also matched `scripts/lib/`, which is source: the shell locator
// that 54 `regen_*.sh` scripts and `backends/go/forge-runtime/
// generate.sh` source. The file was present on every developer machine
// and absent from every CI checkout, so the failure mode was "green
// locally, red in CI" across four jobs at once —
// `codegen_binary_resolution`, `generate-integration`, the Go
// conformance generate, and every regen script.
//
// Nothing could see it: the scripts run fine locally, `git status` says
// clean because the file is ignored rather than untracked, and no test
// asked whether a sourced path is something git would hand a fresh
// clone. This gate asks exactly that.
//
// And one thing a checkout must not hand anyone: a lock file of a crate
// outside the workspace. Such a crate is given a copy of the workspace's
// lock before it is built, so its directory ignores the file. The
// fuzzer's (`backends/rust/assurance/fuzz`) was committed instead, no
// build of the workspace read it, and it stayed behind the manifests for
// a week before anyone resolved it.

use sce_repository_tests as common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::sourced::{sourced_by, Sourced};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent")
        .to_path_buf()
}

/// TRACKED only, never what the repository merely holds: an untracked
/// script a gate sources is exactly what this suite exists to report, so
/// a population that counted it would call it fine.
fn tracked_paths() -> BTreeSet<String> {
    common::repository::paths_git_tracks(&[])
        .into_iter()
        .collect()
}

/// Every shell script git tracks, with its text: each `.sh` file, and each file
/// of no extension whose first line hands it to a shell, which is what the
/// hooks, `scripts/gate` and `scripts/mutate` are.
fn shell_scripts(tracked: &BTreeSet<String>) -> Vec<(&str, String)> {
    let root = repo_root();
    tracked
        .iter()
        .filter_map(|path| {
            let extension = Path::new(path).extension();
            if extension.is_some_and(|extension| extension != "sh") {
                return None;
            }
            let text = std::fs::read_to_string(root.join(path)).ok()?;
            let handed_to_a_shell = || {
                text.lines().next().is_some_and(|first| {
                    first.starts_with("#!")
                        && first
                            .split(['/', ' '])
                            .any(|word| matches!(word, "sh" | "bash"))
                })
            };
            (extension.is_some() || handed_to_a_shell()).then_some((path.as_str(), text))
        })
        .collect()
}

/// Lower bound on the `source`/`.` lines this gate must place in the
/// checkout. A scan that matches nothing would pass while proving nothing.
const MIN_SOURCE_DIRECTIVES: usize = 150;

/// The lines whose file the run decides and the script's text does not, by the
/// script and the word it sources. Any other line the reader cannot place
/// fails below, so that a new spelling is taught to it
/// (`common::sourced`) and not passed over: while it passed over what it
/// could not read, this gate read 71 of the 178 lines there were.
const DECIDED_BY_THE_RUN: [(&str, &str); 3] = [
    // The Emscripten SDK the machine has installed.
    ("scripts/gates/lib.sh", "\"${emsdk_env}\""),
    // The casefile the mutation harness was asked to run.
    ("scripts/mutate", "\"$CASEFILE\""),
    // A library of the harness's own list, which `--harness` sources whole.
    ("scripts/mutate", "\"$SCE_REPO_ROOT/scripts/lib/$name\""),
];

/// Every file of this repository a tracked shell script sources is itself
/// tracked. A line naming a file of the machine, like `/etc/os-release`, is
/// not this repository's to guarantee.
#[test]
fn every_sourced_repo_path_is_tracked() {
    let tracked = tracked_paths();
    let mut placed = 0usize;
    let mut missing: Vec<String> = Vec::new();
    let mut undecided: BTreeSet<(String, String)> = BTreeSet::new();

    for (script, text) in shell_scripts(&tracked) {
        for sourced in sourced_by(script, &text) {
            match sourced {
                Sourced::InCheckout(path) => {
                    placed += 1;
                    if !tracked.contains(&path) {
                        missing.push(format!(
                            "{script} sources {path:?}, which git does not track"
                        ));
                    }
                }
                Sourced::Undecided(word) => {
                    undecided.insert((script.to_string(), word));
                }
                Sourced::OfTheMachine(_) => {}
            }
        }
    }

    assert!(
        missing.is_empty(),
        "{} sourced path(s) are absent from a fresh checkout — present \
         locally only, so this passes on a developer machine and fails \
         in CI:\n  {}",
        missing.len(),
        missing.join("\n  "),
    );
    let listed: BTreeSet<(String, String)> = DECIDED_BY_THE_RUN
        .iter()
        .map(|(script, word)| (script.to_string(), word.to_string()))
        .collect();
    assert_eq!(
        undecided, listed,
        "the lines whose file the script's text does not decide are not the ones listed: name the \
         file from the root of the checkout or from the script's own directory, or teach \
         common::sourced the spelling"
    );
    assert!(
        placed >= MIN_SOURCE_DIRECTIVES,
        "found only {placed} in-repo source directives; expected at \
         least {MIN_SOURCE_DIRECTIVES}. A scan that matches nothing \
         certifies nothing.",
    );
}

/// A word is placed by what the lines above it say its variables hold: a
/// library named from the script's own directory is the one beside the script,
/// and not the one of that name below the root.
#[test]
fn a_sourced_word_is_placed_as_the_shell_expands_it() {
    let text = r##"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SCE_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
source "${SCRIPT_DIR}/lib/beside.sh"
source "${SCE_ROOT}/scripts/lib/below_root.sh"
. "$(dirname "${BASH_SOURCE[0]}")/../lib/up.sh" an-argument
source "$(cd "$(dirname "$0")" && pwd)/run.sh"
source scripts/lib/literal.sh
source "$(pwd)/scripts/lib/here.sh" >/dev/null || true
REPO_ROOT="$(git rev-parse --show-toplevel)"
    source "$REPO_ROOT/scripts/lib/top.sh"
source "$SCE_REPO_ROOT/scripts/lib/shared.sh"
BUDGET="scripts/first.budget"
source "$BUDGET"
local BUDGET="$SCRIPT_DIR/second.budget"
source "$BUDGET"
source /etc/os-release
source "$SCE_REPO_ROOT/../outside.sh"
source on_path.sh
# source "$REPO_ROOT/scripts/lib/a_comment.sh"
source "$ELSEWHERE/unknown.sh"
source "$(locate it)/unknown.sh"
"##;
    let in_checkout = |path: &str| Sourced::InCheckout(path.to_string());
    let of_the_machine = |path: &str| Sourced::OfTheMachine(path.to_string());
    let undecided = |word: &str| Sourced::Undecided(word.to_string());

    assert_eq!(
        sourced_by("scripts/tools/x.sh", text),
        [
            in_checkout("scripts/tools/lib/beside.sh"),
            in_checkout("scripts/lib/below_root.sh"),
            in_checkout("scripts/lib/up.sh"),
            in_checkout("scripts/tools/run.sh"),
            in_checkout("scripts/lib/literal.sh"),
            in_checkout("scripts/lib/here.sh"),
            in_checkout("scripts/lib/top.sh"),
            in_checkout("scripts/lib/shared.sh"),
            in_checkout("scripts/first.budget"),
            in_checkout("scripts/tools/second.budget"),
            of_the_machine("/etc/os-release"),
            of_the_machine("./../outside.sh"),
            of_the_machine("on_path.sh"),
            undecided("\"$ELSEWHERE/unknown.sh\""),
            undecided("\"$(locate it)/unknown.sh\""),
        ]
    );
}

/// The lock file of the workspace is the one the repository tracks. A crate
/// that is a workspace of its own ignores the copy it is given of it: a
/// second tracked one is read by no build of this workspace, so nothing
/// tells when it no longer fits its manifests.
#[test]
fn the_workspaces_lock_file_is_the_only_one_tracked() {
    let locks: Vec<String> = tracked_paths()
        .into_iter()
        .filter(|path| path.rsplit('/').next() == Some("Cargo.lock"))
        .collect();
    assert_eq!(
        locks,
        ["Cargo.lock"],
        "give the crate's directory a .gitignore that names Cargo.lock, and have what builds the \
         crate copy the workspace's there first (common::run_cargo_offline_first, \
         scripts/fuzz/run.sh)"
    );
}
