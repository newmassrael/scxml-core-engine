// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Every machine this repository authors is lint-clean, and something can
// generate it.
//
// The design-time lints are off by default because the W3C corpus
// declares unreachable states on purpose — a fixture proving `initial`
// is respected has states no event can enter — so a lint that refused
// them would be wrong about conformance. A document this repository
// writes carries no such excuse, which is what `--lint` is for.
//
// ⚠ WHY THIS MOVED. `scripts/gates/example-codegen.sh` held this sweep
// over a hand-written pair of directories (`examples/*.scxml` and
// `integration_resources/*/*.scxml`), and it is `ci_only`, so the claim
// was judged in one workflow over 56 of the tracked statecharts.
// Measured 2026-09-22 over the derived population instead: `check`
// accepts 228 of them and the lints refused 12 — ten `<xi:include>`
// fragments, whose unreachable states are what being a fragment means;
// `tests/mesh/srcexpr_miss.scxml`, whose unreachable state worked around
// the generator emitting no transport for a srcexpr-only document; and
// the no_std probe, whose deliberate event-handling gaps were
// undeclared. The first is a property of the document (so `corpus`
// excludes fragments), and the other two were repaired rather than
// exempted.
//
// ⚠ THE ONE KIND OF DOCUMENT THAT CANNOT BE REPAIRED is a probe whose
// SUBJECT is what a lint flags: `a_delay_is_a_css2_time` writes a bare-number
// `delay` because proving that every backend raises the argument error at
// such a send takes a document that writes one (2026-10-12, when
// `scxml/send-delay-invalid` was added and this sweep refused it). That is the
// excuse the W3C corpus has for its illegal expressions, so it is named, in
// `PROBES`, with the exact codes it must be refused by and the reason. The
// entry is checked both ways: a probe refused by anything else, or by nothing,
// fails here, so an exemption cannot outlive the thing it excuses. A document
// that writes down a chart another proof states (docs/adr/0191) is the same
// kind: repaired, it would no longer be that chart.
//
// The second half has the same shape. A document whose subject is a construct
// no generated lane lowers yet, or that a lane lowers only under a bound a
// deployment gives, is named in `REFUSED_BY_EVERY_BACKEND` with the code each
// language refuses it by, and held both ways as a probe is.

use crate::common;

use std::path::PathBuf;
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

struct Run {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
}

/// Authored machines the lints refuse on purpose: the document, the exact
/// codes it must be refused by, and why that is its point.
const PROBES: &[(&str, &[&str], &str)] = &[
    (
        "integration_resources/a_delay_is_a_css2_time/a_delay_is_a_css2_time.scxml",
        &["scxml/send-delay-invalid"],
        "its subject is the bare-number delay: every backend must raise the argument \
         error at that send, and only a document that writes one can show it",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/turnstile_altered.scxml",
        &["scxml/always-false-guard"],
        "its subject is turnstile.scxml with one transition taken out as the formal \
         coverage takes it out, its condition made false (docs/adr/0156, D16)",
    ),
    (
        "docs/formal/documents/single_region_deep_history.scxml",
        &["scxml/unreachable-state"],
        "it is Vertep's singleRegionDeepHistory as that proof writes it, a region of \
         two states of which only the first is ever entered (docs/adr/0191); its \
         model is written from it",
    ),
    (
        "integration_resources/single_region_deep_history/single_region_deep_history.scxml",
        &["scxml/unreachable-state"],
        "it runs Vertep's singleRegionDeepHistory as that proof writes it, a region of \
         two states of which only the first is ever entered (docs/adr/0191)",
    ),
];

/// Each language a document is refused in, with the code it is refused by.
type Refusals = &'static [(&'static str, &'static str)];

/// Authored machines no backend generates as this sweep checks them: the
/// document, each language with the code it refuses it by, and why. A
/// document listed here that a backend accepts, or that one refuses by
/// another code, fails the sweep, so an entry cannot outlive its reason.
const REFUSED_BY_EVERY_BACKEND: &[(&str, Refusals, &str)] = &[
    (
        "sce-build/tests/fixtures/append_policy/append_policy.scxml",
        UNSUPPORTED_EVERYWHERE,
        "its subject is an append that declares what it does when its list is full, \
         which no generated lane lowers yet: each refuses it by name, and the \
         Interpreter's lowering is the reference (docs/adr/0157, D4)",
    ),
    (
        "sce-build/tests/fixtures/append_policy/append_policy_at_a_key.scxml",
        UNSUPPORTED_EVERYWHERE,
        "the same append, of a list held at a key of a map (docs/adr/0157, D4)",
    ),
    (
        "sce-build/tests/fixtures/view_machine/held_desk.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, which only the Rust lane lowers and only under \
         the max_viewers a deployment gives (docs/adr/0151, D8); its tree gives 2 \
         (tools/codegen/trees/rust-static-datamodel.toml) and this sweep gives none",
    ),
    (
        "sce-build/tests/fixtures/view_machine/held_pages.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, read by pages, which only the Rust lane lowers \
         and only under the max_viewers a deployment gives (docs/adr/0151, D8); its tree \
         gives 2 (tools/codegen/trees/rust-static-datamodel.toml) and this sweep gives none",
    ),
    (
        "sce-build/tests/fixtures/readable_by_person/seen_tasks.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, read by pages, and the deployment beside it writes \
         the max_viewers the Rust lane keeps (docs/adr/0194, D7), which this sweep, reading \
         no deployment, gives none of",
    ),
    (
        "sce-build/tests/fixtures/readable_by_person/kind_tasks.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view whose viewers are of two kinds, read by pages, and the deployment \
         beside it writes the max_viewers the Rust lane keeps (docs/adr/0194, D7), which this \
         sweep, reading no deployment, gives none of",
    ),
    (
        "tests/server/documents/gated/catalog.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view whose viewers are of two kinds, read by pages, and the deployment \
         of its server writes the max_viewers the Rust lane keeps (docs/adr/0194, D7), which \
         this sweep, reading no deployment, gives none of",
    ),
    (
        "sce-build/tests/fixtures/readable_by_person/behind_tasks.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds the view of seen_tasks over what it follows of another machine's journal, \
         and the deployment beside it writes the max_viewers the Rust lane keeps \
         (docs/adr/0194, D7), which this sweep, reading no deployment, gives none of",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/view_pages.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, read by pages, which only the Rust lane lowers \
         and only under the max_viewers a deployment gives (docs/adr/0151, D8); it is the \
         subject of the model of a page (docs/adr/0194, D9) and no tree generates it",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/label_desk.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, searched by the members of a JSON object, which only \
         the Rust lane lowers and only under the max_viewers a deployment gives (docs/adr/0151, \
         D8); it is the subject of the model of such a page (docs/adr/0194, the amendment of \
         2026-12-31) and no tree generates it",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/price_desk.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, read by pages from a price on, which only the Rust \
         lane lowers and only under the max_viewers a deployment gives (docs/adr/0151, D8); \
         it is the subject of the model of a view's decimals (docs/adr/0162, D11) and no \
         tree generates it",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/kind_desk.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view whose viewers are of two kinds, which only the Rust lane lowers and \
         only under the max_viewers a deployment gives (docs/adr/0151, D8); it is the \
         subject of the model of such a viewer (docs/adr/0194, A2) and no tree generates it",
    ),
    (
        "sce-build/tests/fixtures/formal_properties/projects_desk.scxml",
        HELD_VIEW_WITH_A_VIEWER,
        "it holds a view with a viewer, which only the Rust lane lowers and only under \
         the max_viewers a deployment gives (docs/adr/0151, D8); it is the subject of \
         the formal obligation of noninterference (docs/adr/0169, D3) and no tree \
         generates it",
    ),
];

/// What every backend answers an append whose list is full under a policy.
const UNSUPPORTED_EVERYWHERE: Refusals = &[
    ("rust", "generate/unsupported-feature"),
    ("cpp", "generate/unsupported-feature"),
    ("kotlin", "generate/unsupported-feature"),
    ("go", "generate/unsupported-feature"),
    ("python", "generate/unsupported-feature"),
    ("c11", "generate/unsupported-feature"),
];

/// What every backend answers a held view with a viewer given no max_viewers.
const HELD_VIEW_WITH_A_VIEWER: Refusals = &[
    ("rust", "generate/unsupported-feature"),
    ("cpp", "view/backend-unsupported"),
    ("kotlin", "view/backend-unsupported"),
    ("go", "view/backend-unsupported"),
    ("python", "view/backend-unsupported"),
    ("c11", "view/backend-unsupported"),
];

/// Each language of a `check` manifest with the code it refused the document
/// by, and whether any accepted it.
fn verdicts(stdout: &str) -> (Vec<(String, String)>, bool) {
    let mut refused = Vec::new();
    let mut accepted = false;
    for line in stdout.lines().filter(|line| line.starts_with('{')) {
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let Some(languages) = manifest.get("languages").and_then(|l| l.as_array()) else {
            continue;
        };
        for verdict in languages {
            let field = |name: &str| {
                verdict
                    .get(name)
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            if field("status") == "ok" {
                accepted = true;
            } else {
                refused.push((field("language"), field("code")));
            }
        }
    }
    (refused, accepted)
}

/// What each language in `refused` says when it is asked for `document` by
/// name, one line each: the first record of its refusal. Asked only for a
/// document the sweep reports, so the report names the defect, not only the
/// code.
fn refusals(document: &str, refused: &[(String, String)]) -> String {
    refused
        .iter()
        .map(|(language, code)| {
            let out = Command::new(sce_codegen_bin())
                .args([
                    "check",
                    document,
                    "--error-format=json",
                    "-l",
                    language.as_str(),
                ])
                .current_dir(common::corpus::repo_root())
                .output()
                .expect("spawn sce-codegen");
            let stderr = String::from_utf8_lossy(&out.stderr);
            let message = stderr
                .lines()
                .filter(|line| line.starts_with('{'))
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .find_map(|record| {
                    record
                        .get("message")
                        .and_then(|m| m.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| stderr.trim().to_string());
            format!("  {language}: {code}: {message}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `code` of every record on a `--error-format=json` stderr, in order.
fn wire_codes(stderr: &str) -> Vec<String> {
    stderr
        .lines()
        .filter(|line| line.starts_with('{'))
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|record| {
            record
                .get("code")
                .and_then(|c| c.as_str())
                .map(str::to_string)
        })
        .collect()
}

/// The classes of platform a deployment places a machine on (`--platform-class`,
/// docs/adr/0086, section 16.3). No sweep knows which one a document is of, and a
/// document whose event holds more than a stack does is of an application
/// processor's alone, whose machine keeps its collections on the heap.
const PLATFORM_CLASSES: [&str; 2] = ["ap", "mcu"];

/// Whether a backend generates `document` for a machine of some class of platform.
fn accepted_on_a_platform(document: &str) -> bool {
    PLATFORM_CLASSES.iter().any(|class| {
        let out = Command::new(sce_codegen_bin())
            .args(["check", document, "--error-format=json", "--platform-class"])
            .arg(class)
            .current_dir(common::corpus::repo_root())
            .output()
            .expect("spawn sce-codegen");
        verdicts(&String::from_utf8_lossy(&out.stdout)).1
    })
}

fn check(document: &str, lint: bool) -> Run {
    let mut args = vec!["check", document, "--error-format=json"];
    if lint {
        args.push("--lint");
    }
    let out = Command::new(sce_codegen_bin())
        .args(&args)
        .current_dir(common::corpus::repo_root())
        .output()
        .expect("spawn sce-codegen");
    Run {
        exit: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// A machine this repository authors passes its own lints, and at least
/// one backend accepts it, on the platform of some deployment.
///
/// ⚠ THE SECOND HALF IS NOT IMPLIED BY THE FIRST. Without `--language`
/// the per-backend verdict rides the manifest and the exit stays 0
/// (SCE_ERROR_CONTRACT.md §10.3.1), so a document every backend rejects
/// would read as lint-clean. The flag is deliberately not passed: the
/// lints are a document-axis question, and naming a backend answers a
/// different one — `examples/smart_light` writes a `cpp:` guard only C++
/// lowers, so pinning Rust would turn "this document is lint-clean" into
/// "Rust can lower this document".
///
/// A document plain `check` refuses is out of scope here and reported by
/// whatever refuses it: a negative fixture exists to be refused, and the
/// lints have nothing to add to a document that never parsed. The floor
/// below is what keeps that filter from quietly emptying the sweep.
#[test]
fn every_authored_machine_is_lint_clean() {
    let documents = common::corpus::authored_machines();
    // 297 authored machines when this bound was set, of which `check`
    // accepted 228.
    assert!(
        documents.len() >= 250,
        "swept only {} authored machine(s)",
        documents.len()
    );

    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    let chunk = documents.len().div_ceil(threads).max(1);
    let (judged, mut violations, probed): (usize, Vec<String>, Vec<String>) =
        std::thread::scope(|scope| {
            let handles: Vec<_> = documents
                .chunks(chunk)
                .map(|slice| {
                    scope.spawn(move || {
                        let mut judged = 0usize;
                        let mut found = Vec::new();
                        let mut probed = Vec::new();
                        for document in slice {
                            if check(document, false).exit != Some(0) {
                                continue;
                            }
                            judged += 1;
                            let linted = check(document, true);
                            if linted.exit != Some(0) {
                                let codes = wire_codes(&linted.stderr);
                                match PROBES.iter().find(|(path, _, _)| *path == document) {
                                    Some((_, expected, _)) => {
                                        probed.push(document.clone());
                                        if !codes
                                            .iter()
                                            .map(String::as_str)
                                            .eq(expected.iter().copied())
                                        {
                                            found.push(format!(
                                                "{document}: a probe the lints must refuse by \
                                                 {expected:?}, refused by {codes:?}\n{}",
                                                linted.stderr.trim()
                                            ));
                                        }
                                    }
                                    None => found.push(format!(
                                        "{document}: --lint refuses it\n{}",
                                        linted.stderr.trim()
                                    )),
                                }
                            } else {
                                let (refused, unplaced) = verdicts(&linted.stdout);
                                let accepted = unplaced || accepted_on_a_platform(document);
                                let listed = REFUSED_BY_EVERY_BACKEND
                                    .iter()
                                    .find(|(path, _, _)| *path == document);
                                match listed {
                                    Some((_, expected, reason)) => {
                                        probed.push(document.clone());
                                        let as_listed = !accepted
                                            && refused
                                                .iter()
                                                .map(|(l, c)| (l.as_str(), c.as_str()))
                                                .eq(expected.iter().copied());
                                        if !as_listed {
                                            found.push(format!(
                                                "{document}: listed as refused by every \
                                                 backend ({reason}) as {expected:?}, but \
                                                 refused as {refused:?}{}\n{}",
                                                if accepted { " and accepted" } else { "" },
                                                refusals(document, &refused)
                                            ));
                                        }
                                    }
                                    None if !accepted => found.push(format!(
                                        "{document}: no backend accepts it, on any class of \
                                         platform; on none named:\n{}",
                                        refusals(document, &refused)
                                    )),
                                    None => {}
                                }
                            }
                        }
                        (judged, found, probed)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|h| h.join().expect("sweep thread"))
                .fold(
                    (0usize, Vec::new(), Vec::new()),
                    |(n, mut acc, mut seen), (judged, found, probed)| {
                        acc.extend(found);
                        seen.extend(probed);
                        (n + judged, acc, seen)
                    },
                )
        });

    // An exemption is held to the thing it excuses: a probe the lints no longer
    // refuse (the fixture changed, or the lint stopped firing) is a stale entry,
    // and so is a document listed as refused by every backend that the lints
    // refuse or that is no longer swept.
    for (path, expected, reason) in REFUSED_BY_EVERY_BACKEND {
        if !probed.iter().any(|seen| seen == path) {
            violations.push(format!(
                "{path}: listed as refused by every backend ({reason}) as {expected:?}, \
                 but the sweep never judged its generation; remove the entry or restore \
                 the document. Plain `check` answers it:\n{}",
                check(path, false).stderr.trim()
            ));
        }
    }
    for (path, expected, reason) in PROBES {
        if !probed.iter().any(|seen| seen == path) {
            violations.push(format!(
                "{path}: listed as a probe ({reason}) but --lint no longer refuses it by \
                 {expected:?}; remove the entry or restore the probe"
            ));
        }
    }

    assert!(
        judged >= 200,
        "only {judged} of {} authored machine(s) reached the lints; a filter \
         that stops accepting documents empties this sweep without failing it",
        documents.len()
    );
    assert!(
        violations.is_empty(),
        "{} authored machine(s) are not lint-clean:\n{}",
        violations.len(),
        violations.join("\n")
    );
}
