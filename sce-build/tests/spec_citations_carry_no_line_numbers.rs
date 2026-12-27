// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A spec citation names a section, never a line number.
//
// `§mesh-16.5` is checked: mnemosyne resolves the anchor and fails the
// push when it does not exist. `L3500` is checked by nobody, and drifts
// the moment anyone inserts a paragraph above it. The two look equally
// authoritative in a comment, which is the problem — a reader who
// follows the line number lands somewhere unrelated and has no way to
// tell that the citation was ever right.
//
// Measured before this gate: every one of the 32 line citations in the
// tree was stale. Not most — all of them. `§16.5 L3500` pointed at a
// Zenoh SHM table 262 lines above the section it named; `§9.6 L1393`
// was 99 lines off. They were correct when written and the spec grew.
//
// So the fix is not to correct the numbers, which would decay again on
// the next edit, but to stop carrying them: the anchor already locates
// the section, and it is the half that stays true.
//
// Prose that happens to contain `L` or `line` followed by digits is not
// the target; the pattern is anchored on a spec citation, so only a line
// number attached to one is rejected.

use crate::common;

use std::path::{Path, PathBuf};

use sce_build::generator::Language;

/// Directories scanned for citations, with the source roots of the generator's
/// packages (`common::generator_sources`). Every file git tracks under them is
/// read, rather than a list of files — a gate that reads a hand-kept file
/// list reports full coverage while checking whatever the author had open
/// (measured, in this repo, at 8%).
const SCAN_ROOTS: &[&str] = &["sce/include", "tools", "tests", "backends"];

/// Extensions scanned that belong to no one backend; each backend's own
/// source extensions are [`backend_source_extensions`].
const EXTENSIONS: &[&str] = &["jinja2"];

/// The extensions a backend's sources are written in, all scanned.
///
/// A `match` naming every backend rather than a list of extensions, so a new
/// backend does not compile here until its sources are scanned: a list would
/// leave its citations unread and the gate would stay green.
fn backend_source_extensions(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &["rs"],
        Language::Cpp => &["h", "hpp", "cpp", "inl"],
        Language::Kotlin => &["kt"],
        Language::Go => &["go"],
        Language::Python => &["py"],
        Language::C11 => &["c", "h"],
        Language::Swift => &["swift"],
    }
}

/// A spec document this gate governs: the text a citation into it starts
/// with, and a floor on how many such citations the scan must see, so a scan
/// that stops matching cannot report a clean tree.
struct GovernedSpec {
    document: &'static str,
    anchors: &'static [&'static str],
    min_citations: usize,
}

/// The governed documents.
///
/// `SCE_MESH.md` is cited by its file name. The Protocol-Synthesis RFC is
/// cited by its file name, its section tokens (`§synth-` and the section's
/// id), its title, and the `RFC §` short form diagnostic messages use (the
/// section's number after it); a line number after any of them is refused.
///
/// The RFC was once held at a pinned line count instead, so that over a
/// thousand citations naming its lines kept resolving. The pin bound every
/// edit of the RFC to re-pointing the citations past it, and a correction that
/// changed the count moved every number below it without failing anything. The
/// citations now name the section alone and the pin is gone: the RFC may grow,
/// and the token is the part of a citation that stays true.
const GOVERNED: &[GovernedSpec] = &[
    GovernedSpec {
        document: "SCE_MESH.md",
        anchors: &["SCE_MESH.md"],
        // Measured at 2472 when the synth RFC joined.
        min_citations: 800,
    },
    GovernedSpec {
        document: "docs/spec/synth/rfc-sce-protocol-synthesis.md",
        anchors: &[
            "rfc-sce-protocol-synthesis.md",
            "§synth-",
            "Protocol-Synthesis RFC",
            "RFC §",
        ],
        // Measured at 11618 when the pin was retired.
        min_citations: 9000,
    },
];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// Every tracked source under `SCAN_ROOTS` and under the generator's source
/// roots carrying one of `EXTENSIONS` or a backend's source extension.
///
/// Tracked rather than walked: a citation in a file nobody committed is
/// nobody's citation, and a walk judged whatever lay beside the sources.
fn source_files(root: &Path) -> Vec<PathBuf> {
    let generator: Vec<String> = common::generator_sources::packages(root)
        .into_iter()
        .map(|package| {
            package
                .root
                .strip_prefix(root)
                .expect("a package of the workspace is in the checkout")
                .display()
                .to_string()
        })
        .collect();
    let mut roots = SCAN_ROOTS.to_vec();
    roots.extend(generator.iter().map(String::as_str));
    let mut found: Vec<PathBuf> = common::repository::paths_git_tracks(&roots)
        .into_iter()
        .filter(|rel| {
            let (dirs, _) = rel.rsplit_once('/').unwrap_or(("", rel));
            // `build` / `target` hold generated copies of the same
            // comments; scanning them double-reports one defect.
            let generated = dirs
                .split('/')
                .any(|d| matches!(d, "build" | "target" | "node_modules") || d.starts_with('.'));
            !generated
                && Path::new(rel)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| {
                        EXTENSIONS.contains(&e)
                            || Language::ALL
                                .iter()
                                .any(|language| backend_source_extensions(*language).contains(&e))
                    })
        })
        .map(|rel| root.join(rel))
        .collect();
    found.sort();
    found
}

/// The text a citation wrapped onto the next line continues with: the next
/// line without its indentation and its comment marker.
fn continuation(next: &str) -> &str {
    let trimmed = next.trim_start();
    ["///", "//!", "//", "*", "#", "--"]
        .iter()
        .find_map(|marker| trimmed.strip_prefix(marker))
        .unwrap_or(trimmed)
        .trim_start()
}

/// Does a line number follow this citation closely enough to be read as
/// part of it?
///
/// "Closely enough" is a short window rather than the rest of the line:
/// a citation is often followed by prose, and that prose may legitimately
/// contain a capital L before digits. The window covers the shapes the
/// tree used — `§x L123`, `§x, L123`, `§x (L123)`, `§x rule 12, L123`,
/// `§x L123-456`, `§x line 123`, `§x lines 123-456` — and runs onto the
/// next line, where a wrapped comment puts the number after its `§`.
fn line_number_follows(rest: &str) -> Option<String> {
    const WINDOW: usize = 48;
    let window: Vec<char> = rest.chars().take(WINDOW).collect();
    for i in 0..window.len() {
        // A preceding alphanumeric means this is part of a word
        // (`HTML5000`, `pipeline 200`), not a line reference.
        if i > 0 && (window[i - 1].is_alphanumeric() || window[i - 1] == '_') {
            continue;
        }
        let Some(marker) = line_marker(&window[i..]) else {
            continue;
        };
        let digits = window[i + marker..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        if digits >= 3 {
            return Some(window[i..i + marker + digits].iter().collect());
        }
    }
    None
}

/// The length of the line marker `text` starts with: an `L` directly before
/// the number, or `line` / `lines` and the space after it.
fn line_marker(text: &[char]) -> Option<usize> {
    if text.first() == Some(&'L') {
        return Some(1);
    }
    let word: String = text
        .iter()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    if word != "line" && word != "lines" {
        return None;
    }
    let gap = text[word.len()..]
        .iter()
        .take_while(|c| c.is_whitespace())
        .count();
    (gap > 0).then_some(word.len() + gap)
}

#[test]
fn spec_citations_name_a_section_not_a_line() {
    let root = repo_root();
    let mut violations: Vec<String> = Vec::new();
    let mut scanned = vec![0usize; GOVERNED.len()];

    for path in source_files(&root) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // binary or unreadable; nothing to cite
        };
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        let lines: Vec<&str> = text.lines().collect();

        for (lineno, line) in lines.iter().enumerate() {
            let next = lines.get(lineno + 1).copied().map_or("", continuation);
            for (spec, seen) in GOVERNED.iter().zip(scanned.iter_mut()) {
                for anchor in spec.anchors {
                    let mut from = 0usize;
                    while let Some(at) = line[from..].find(anchor) {
                        let start = from + at + anchor.len();
                        *seen += 1;
                        let rest = format!("{} {next}", &line[start..]);
                        if let Some(found) = line_number_follows(&rest) {
                            violations.push(format!(
                                "{rel}:{}: cites {} with `{found}`\n  {}\n  \
                                 Line numbers in a spec citation are checked by nothing and go \
                                 stale on the next edit. Cite the section token alone; it \
                                 resolves and is verified.",
                                lineno + 1,
                                spec.document,
                                line.trim(),
                            ));
                        }
                        from = start;
                    }
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "spec citations carry line numbers:\n\n{}",
        violations.join("\n\n"),
    );

    for (spec, seen) in GOVERNED.iter().zip(&scanned) {
        assert!(
            *seen >= spec.min_citations,
            "scanned only {seen} citations of {}, floor {} — the scan stopped matching, so a \
             green result means nothing was checked",
            spec.document,
            spec.min_citations,
        );
    }
}
