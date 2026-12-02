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
// Prose that happens to contain `L` followed by digits is not the
// target; the pattern is anchored on a spec citation, so only a line
// number attached to one is rejected.

mod common;

use std::path::{Path, PathBuf};

use sce_build::generator::Language;

/// Directories scanned for citations. Every file git tracks under them is
/// read, rather than a list of files — a gate that reads a hand-kept file
/// list reports full coverage while checking whatever the author had open
/// (measured, in this repo, at 8%).
const SCAN_ROOTS: &[&str] = &["sce-build/src", "sce/include", "tools", "tests", "backends"];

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

/// Spec documents whose citations this gate governs.
///
/// `SCE_MESH.md` only, and the exclusion is a decision rather than an
/// oversight. `rfc-sce-protocol-synthesis.md` is held at a pinned line
/// count (`SYNTH_RFC_LINES`) — corrections are rewritten to the same line
/// count on purpose, and over a thousand citations across the tree depend
/// on that (`MIN_SYNTH_RFC_CITATIONS` is the floor). Its line
/// numbers are a maintained contract, not drift waiting to happen, so
/// forbidding them there would break a working convention to enforce a
/// rule it does not need.
///
/// A document that later stops pinning its line count belongs here.
const SPEC_DOCS: &[&str] = &["SCE_MESH.md"];

/// The synth RFC's pinned length. See [`SYNTH_RFC`].
///
/// In-place corrections keep the count. A new section cannot: re-wrapping
/// prose does not give back a section's worth of lines, and the RFC has to
/// be able to grow. When it does, in the same commit set this to the new
/// length and re-point every citation whose number sits at or past the
/// insertion — those numbers moved with the text above them, and nothing
/// else fails when they do.
///
/// Find them by the shapes the tree uses, not only the one counted below:
/// `§synth-8 Q8 line 3747` has a word between the token and the number, and
/// a wrapped comment can put the number on the line after its `§`. Re-point
/// each to the text it quotes rather than adding the insertion's size — a
/// citation can already be wrong for reasons older than the insertion
/// (`line 3382` named a testing-requirements heading when the item it
/// described was at 3551).
///
/// History: 4053 until `8c74ee9cf8` added the queue-kind section (+387 lines);
/// 4440 until section 5.Q (the session runtime of a tokio host) went in after
/// 5.P, with the citations of sections 6 to 8 and Appendix C re-pointed (+44);
/// 4484 until section 5.R (the queries a machine serves) went in after 5.Q,
/// with the same citations re-pointed again (+60);
/// 4544 until section 5.S (the `broadcast-log` kind) went in after 5.R, with
/// the one citation that sat past it re-pointed (`§synth-8 Q8`, 4233 to 4404,
/// in eight places: the driver-class diagnostic and its text) (+171);
/// 4715 until the per-file input closure went into sections 5.O and 6.2.6
/// and the ZInt64 decode rule into Appendix B, with the citations past
/// line 3248 re-pointed: `§synth-8 Q8` 4404 to 4420, the sourcemap and
/// `addr2sce` lines of 5.O by one, the C11 items of section 7 (+31);
/// 4746 until the amendments of 2026-11-28 and 2026-11-29 (ADR 0166 into
/// 5.G, ADR 0164 and 0165 into 5.H, ADR 0086 section 16 into 5.P, the
/// order amendment into section 7), with the corrections above 5.G
/// re-wrapped to give their lines back and every citation past the old
/// line 1676 re-pointed to the text it named (+58).
const SYNTH_RFC_LINES: usize = 4804;

/// The document the exclusion above is granted to.
const SYNTH_RFC: &str = "docs/spec/synth/rfc-sce-protocol-synthesis.md";

/// Measured floor on citations into the synth RFC, so a scan that stops
/// matching cannot report a clean tree. Measured at 1316 when this gate
/// landed.
const MIN_SYNTH_RFC_CITATIONS: usize = 1200;

/// Measured floor on citations seen, so a scan that stops matching
/// cannot pass as a clean tree.
const MIN_CITATIONS_SCANNED: usize = 800;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

/// Every tracked source under `SCAN_ROOTS` carrying one of `EXTENSIONS` or
/// a backend's source extension.
///
/// Tracked rather than walked: a citation in a file nobody committed is
/// nobody's citation, and a walk judged whatever lay beside the sources.
fn source_files(root: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = common::repository::paths_git_tracks(SCAN_ROOTS)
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

/// Does a line number follow this citation closely enough to be read as
/// part of it?
///
/// "Closely enough" is a short window rather than the rest of the line:
/// a citation is often followed by prose, and that prose may legitimately
/// contain a capital L before digits. The window covers the shapes the
/// tree actually used — `§x L123`, `§x, L123`, `§x (L123)`, `§x rule 12,
/// L123`, `§x L123-456`.
fn line_number_follows(rest: &str) -> Option<String> {
    const WINDOW: usize = 48;
    let window: String = rest.chars().take(WINDOW).collect();
    let bytes: Vec<char> = window.chars().collect();
    for i in 0..bytes.len() {
        if bytes[i] != 'L' {
            continue;
        }
        let digits: String = bytes[i + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if digits.len() < 3 {
            continue;
        }
        // A preceding alphanumeric means this is part of a word
        // (`HTML5000`), not a line reference.
        if i > 0 && (bytes[i - 1].is_alphanumeric() || bytes[i - 1] == '_') {
            continue;
        }
        return Some(format!("L{digits}"));
    }
    None
}

#[test]
fn spec_citations_name_a_section_not_a_line() {
    let root = repo_root();
    let mut violations: Vec<String> = Vec::new();
    let mut scanned = 0usize;

    for path in source_files(&root) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue; // binary or unreadable; nothing to cite
        };
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();

        for (lineno, line) in text.lines().enumerate() {
            for doc in SPEC_DOCS {
                let mut from = 0usize;
                while let Some(at) = line[from..].find(doc) {
                    let start = from + at + doc.len();
                    scanned += 1;
                    if let Some(found) = line_number_follows(&line[start..]) {
                        violations.push(format!(
                            "{rel}:{}: cites {doc} with {found}\n  {}\n  \
                             Line numbers in a spec citation are checked by nothing and go stale \
                             on the next edit — every one in this tree was wrong when the rule \
                             landed. Cite the section anchor alone; it resolves and is verified.",
                            lineno + 1,
                            line.trim(),
                        ));
                    }
                    from = start;
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "spec citations carry line numbers:\n\n{}",
        violations.join("\n\n"),
    );

    assert!(
        scanned >= MIN_CITATIONS_SCANNED,
        "scanned only {scanned} spec citations, floor {MIN_CITATIONS_SCANNED} — the scan \
         stopped matching, so a green result means nothing was checked",
    );
}

/// The synth RFC's exclusion above rests on one claim: its line count is
/// pinned, so a citation written today still resolves tomorrow. Nothing
/// enforced that claim — the convention lived in a comment, and an author
/// who inserted a paragraph would silently move every citation below it.
/// Measured at the time this gate landed: 1316 citations across the tree
/// name a line in that file, and 985 of them point below line 682.
///
/// So the pin is asserted here. Correcting content means re-wrapping nearby
/// prose to give the line back — which is what "corrections are rewritten
/// to the same line count" already meant, now said out loud. Adding a
/// section moves the pin and the citations below it together; see
/// [`SYNTH_RFC_LINES`] for how.
///
/// This does not check that a given line still says what its citation
/// claims; content can be rewritten in place under a stable count. It
/// catches the failure that rots every downstream citation at once, which
/// is insertion and deletion.
#[test]
fn synth_rfc_holds_its_pinned_line_count() {
    let path = repo_root().join(SYNTH_RFC);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    // Trailing-newline-insensitive: a file ending in "\n" splits to a final
    // empty element that is not a line.
    let lines = text.lines().count();
    assert_eq!(
        lines, SYNTH_RFC_LINES,
        "{SYNTH_RFC} is {lines} lines, pinned at {SYNTH_RFC_LINES}. Citations across the \
         tree name absolute line numbers in this file, so an insertion or deletion moves \
         every one below it and none of them would fail. To correct content, re-wrap prose \
         nearby to return the line. To add or remove a section, set SYNTH_RFC_LINES to the \
         new length and re-point the citations at or past the insertion in the same commit \
         (its doc comment says how to find them). If the pin is being retired on purpose, \
         add this document to SPEC_DOCS above so the citations are forbidden instead, and \
         update both in the same commit.",
    );
}

/// The pin above is only worth having while citations depend on it. If that
/// number collapses, the pin has become ceremony and should be retired
/// deliberately rather than kept out of habit — this floor is what forces
/// that decision to be made rather than drifted into.
#[test]
fn the_synth_rfc_pin_still_has_dependents() {
    // `source_files` walks every SCAN_ROOTS entry itself, so it takes the
    // repo root — joining a root name onto it again would walk
    // `sce-build/src/sce-build/src` and count nothing.
    let mut found = 0usize;
    for file in source_files(&repo_root()) {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        found += count_synth_rfc_line_citations(&text);
    }
    assert!(
        found >= MIN_SYNTH_RFC_CITATIONS,
        "only {found} citations name a line in {SYNTH_RFC}, floor {MIN_SYNTH_RFC_CITATIONS}. \
         Either the scan stopped matching, or the tree has moved to section anchors — in \
         which case retire the pin and move this document into SPEC_DOCS.",
    );
}

/// Count `§synth-5-B line 488` shaped citations, including the `L488` and
/// `lines 2232-2540` forms.
/// Anchored on the `§` so prose containing a bare "line 12" is not counted.
fn count_synth_rfc_line_citations(text: &str) -> usize {
    let mut count = 0;
    for (idx, _) in text.match_indices('§') {
        let rest = &text[idx + '§'.len_utf8()..];
        // Section token: digits, letters, dots and dashes (`synth-5-J-2`).
        let sec_len = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-'))
            .unwrap_or(rest.len());
        if sec_len == 0 {
            continue;
        }
        let after = rest[sec_len..].trim_start();
        let after = match after.strip_prefix("lines") {
            Some(r) => r,
            None => match after.strip_prefix("line") {
                Some(r) => r,
                None => match after.strip_prefix('L') {
                    Some(r) => r,
                    None => continue,
                },
            },
        };
        if after.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            count += 1;
        }
    }
    count
}
