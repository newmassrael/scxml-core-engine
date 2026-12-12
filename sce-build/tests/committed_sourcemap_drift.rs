// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Committed-sourcemap drift gate.
//
// The `sce_sourcemap.json` sidecars checked into the backend test
// trees are generated artifacts, but nothing compared them against the
// generator that produces them:
//
//   - `sce-codegen verify` reads the drift header, and a JSON sidecar
//     carries no comment syntax to put one in.
//   - `b9_drift_detection::committed_generated_files_carry_the_current_header_shape`
//     reads every committed file that opens with the header banner, so
//     every sidecar falls through.
//   - The sidecar's own `source_hash` covers the *inputs*. A change in
//     what the emitter writes for unchanged inputs — new field, dropped
//     field, different value — does not move it.
//
// Measured consequence, and the reason this gate exists: the emitter
// was changed to populate `SourceSymbol::event`, which had been fed by
// a stub returning `None`. Every one of the 404 committed sidecars was
// then stale, and the full `sce-build` suite still passed with zero
// failures.
//
// The check is a regeneration comparison because nothing weaker can
// see that class of drift. It compares the `symbols` table only:
// `source_hash` depends on the input directory the caller names and
// belongs to the drift-hash axis, which has its own gate.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Trees holding committed backend output.
const COMMITTED_TREES: &[&str] = &[
    "backends/kotlin/w3c/src/main/kotlin/com/sce/generated",
    "backends/kotlin/tests/src/main/kotlin/com/sce/generated",
    "backends/go/tests/generated",
    "backends/python/tests/integration",
];

/// Directories searched for the SCXML a sidecar traces back to.
///
/// Deliberately narrower than "every `.scxml` in the repo": the
/// template-parity fixture tree reuses names like `main.scxml` across
/// its cases, and a basename index over it would be ambiguous. Over
/// these three roots the index is one-to-one, which
/// [`scxml_index_is_unambiguous`] asserts rather than assumes.
const SCXML_ROOTS: &[&str] = &[
    "resources",
    "integration_resources",
    "sce-build/tests/fixtures",
];

/// Fixture families under [`SCXML_ROOTS`] the index leaves out, as a path
/// prefix and the reason.
///
/// Narrowed the way the roots are, and for the same reason: a family whose
/// documents no tree is generated from can reuse a name a generated fixture
/// has, and an index over it would be ambiguous for nothing. A sidecar that
/// came to name one of them would not be resolved wrongly: its name would
/// be in no indexed document, which `committed_sourcemaps_match_regeneration`
/// refuses by name.
const NOT_INDEXED: &[(&str, &str)] = &[(
    "sce-build/tests/fixtures/formal_",
    "the documents the formal tests check against their models, each named \
     by its path; `door.scxml`, `keeper.scxml` and `static_counter.scxml` \
     there share their names with fixtures a tree is generated from",
)];

/// Paths git tracks, as repo-relative strings.
///
/// The index is built from tracked files only. `resources/` also holds
/// build products — the stub a hybrid invoke's generation writes beside
/// its fixture (`resources/**/*_hybrid<n>.scxml`, gitignored). Indexing
/// the working tree instead of the tracked set lets the gate regenerate
/// from a build product rather than from a source document.
fn tracked_paths() -> std::collections::BTreeSet<String> {
    common::repository::paths_git_tracks(&[])
        .into_iter()
        .collect()
}

/// Lower bound on the sidecars this gate must find. A walk that finds
/// nothing would satisfy every per-file assertion vacuously.
const MIN_SIDECARS: usize = 400;

/// Trees the checkout does not commit whose sidecars this gate reads as
/// their actions write them (docs/adr/0097): each tree, and the root under
/// it the sidecars lie in.
const MATERIALIZED_TREES: &[(&str, &str)] = &[("rust-w3c", "backends/rust/tests/src/generated")];

/// The sidecars of the trees: those git tracks under [`COMMITTED_TREES`],
/// then those of [`MATERIALIZED_TREES`] as `sce-codegen materialize` writes
/// them.
///
/// Tracked, not merely present: the committed trees accumulate untracked
/// build output, and a sidecar that is not committed is not a committed
/// artifact this gate has anything to say about. A tree that is not
/// committed is read where the generator under test writes it, and nowhere
/// else.
fn sidecars_of_the_trees() -> Vec<PathBuf> {
    let root = repo_root();
    let mut sidecars: Vec<PathBuf> = tracked_paths()
        .iter()
        .filter(|rel| rel.ends_with("/sce_sourcemap.json"))
        .filter(|rel| {
            COMMITTED_TREES
                .iter()
                .any(|tree| rel.starts_with(&format!("{tree}/")))
        })
        .map(|rel| root.join(rel))
        .collect();
    for (tree, under) in MATERIALIZED_TREES {
        let dir = common::materialized::file(env!("CARGO_BIN_EXE_sce-codegen"), tree, under);
        sidecars.extend(common::materialized::files_named(
            &dir,
            "sce_sourcemap.json",
        ));
    }
    sidecars
}

/// Basename → path for every tracked SCXML under [`SCXML_ROOTS`].
fn scxml_index() -> BTreeMap<String, Vec<PathBuf>> {
    let root = repo_root();
    let tracked = tracked_paths();
    let mut idx: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for rel in &tracked {
        if !rel.ends_with(".scxml") {
            continue;
        }
        if !SCXML_ROOTS
            .iter()
            .any(|r| rel.starts_with(&format!("{r}/")))
        {
            continue;
        }
        if NOT_INDEXED
            .iter()
            .any(|(prefix, _)| rel.starts_with(prefix))
        {
            continue;
        }
        let path = root.join(rel);
        let name = Path::new(rel)
            .file_name()
            .and_then(|f| f.to_str())
            .expect("scxml path has a filename")
            .to_string();
        idx.entry(name).or_default().push(path);
    }
    idx
}

/// The index this gate resolves through must be one-to-one.
///
/// If a basename ever becomes ambiguous, the gate would silently
/// regenerate from whichever path sorted first and compare a sidecar
/// against the wrong document.
#[test]
fn scxml_index_is_unambiguous() {
    let idx = scxml_index();
    let ambiguous: Vec<String> = idx
        .iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(name, paths)| format!("{name} -> {paths:?}"))
        .collect();
    assert!(
        ambiguous.is_empty(),
        "SCXML basenames must be unique across {SCXML_ROOTS:?}; ambiguous:\n  {}",
        ambiguous.join("\n  "),
    );
    assert!(
        idx.len() >= 100,
        "index found only {} documents; the roots it walks moved",
        idx.len(),
    );
    let tracked = tracked_paths();
    for (prefix, why) in NOT_INDEXED {
        assert!(
            !why.is_empty(),
            "{prefix} is left out of the index with no reason"
        );
        assert!(
            tracked
                .iter()
                .any(|rel| rel.starts_with(prefix) && rel.ends_with(".scxml")),
            "{prefix} leaves no tracked document out of the index; drop it"
        );
    }
}

/// Every `scxml_file` a committed sidecar names is a document an author
/// wrote, and opens.
///
/// Nothing checked this, and the tree showed why it needed to be: 38 of the
/// 41 `__sce_synth_invoke__` names in the Rust trees pointed at files that do
/// not exist, and three did only because an older generator had written them
/// to disk and they were never removed. A consumer resolving one of those
/// paths — `addr2sce` is the one in this repository — gets nothing back, and
/// no gate said so. The rows were no better: they counted lines of a text the
/// parser built in memory from the invoke's `<content>` (on test233 the
/// child's machine sat at line 3 of that text, its `<scxml>` at line 18 of the
/// parent).
///
/// A symbol of a machine written in-line now names the document that holds
/// its text and the rows its author wrote there, as any symbol does, and says
/// which document inside it its state path belongs to (`scxml_invoke_path`).
/// So no name carries the infix of a synthesised child, every name opens, and
/// a symbol that claims an invoke path names a document that holds an in-line
/// `<content>` machine for it to lead to.
#[test]
fn every_sourcemap_path_names_a_document_an_author_wrote() {
    const SYNTH_INFIX: &str = "__sce_synth_invoke__";
    let idx = scxml_index();
    let sidecars = sidecars_of_the_trees();
    assert!(
        sidecars.len() >= 100,
        "only {} committed sidecar(s) reached this gate",
        sidecars.len()
    );

    let holds_inline_machine = |base: &str| {
        idx.get(base)
            .and_then(|paths| paths.first())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .is_some_and(|t| t.contains("<content>") && t.matches("<scxml").count() > 1)
    };
    let mut wrong: Vec<String> = Vec::new();
    let mut in_line = 0usize;
    let mut resolved = 0usize;
    for sidecar in &sidecars {
        let text = std::fs::read_to_string(sidecar).expect("read sidecar");
        let doc: serde_json::Value = serde_json::from_str(&text).expect("sidecar is JSON");
        let symbols = doc
            .get("symbols")
            .and_then(|s| s.as_object())
            .expect("sidecar carries a symbols table");
        let at = sidecar
            .strip_prefix(repo_root())
            .unwrap_or(sidecar)
            .display()
            .to_string();
        for (symbol, entry) in symbols {
            let named = entry
                .get("scxml_file")
                .and_then(|f| f.as_str())
                .expect("every symbol names a scxml_file");
            let base = Path::new(named)
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or(named);
            if base.contains(SYNTH_INFIX) {
                wrong.push(format!(
                    "{at}: {symbol} -> {named} (a synthesised child's name, not the \
                     document that holds its text)"
                ));
                continue;
            }
            if !(idx.contains_key(base) || sidecar.with_file_name(base).exists()) {
                wrong.push(format!("{at}: {symbol} -> {named}"));
                continue;
            }
            resolved += 1;
            if entry.get("scxml_invoke_path").is_some() {
                if holds_inline_machine(base) {
                    in_line += 1;
                } else {
                    wrong.push(format!(
                        "{at}: {symbol} -> {named} claims an invoke path, and {base} holds \
                         no in-line <content> machine"
                    ));
                }
            }
        }
    }
    assert!(
        resolved > 0 && in_line > 0,
        "the scan resolved {resolved} name(s), {in_line} of them of an in-line child — \
         one of the two arms is not being exercised, so a clean result would mean nothing"
    );
    wrong.sort();
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "sourcemap symbol(s) name no document an author wrote:\n  {}\n A consumer \
         resolving one of these gets nothing back, or the wrong rows. Either the \
         document moved, the name is wrong, or the sidecar predates the generator \
         (regenerate the tree).",
        wrong.join("\n  ")
    );
}

/// `scxml_file` values differ by the path the generator was invoked
/// with, which is not what this gate is about. Compare on basenames.
fn normalise(symbols: &serde_json::Value) -> BTreeMap<String, serde_json::Value> {
    symbols
        .as_object()
        .expect("symbols is an object")
        .iter()
        .map(|(name, entry)| {
            let mut entry = entry.clone();
            if let Some(file) = entry.get("scxml_file").and_then(|v| v.as_str()) {
                let base = Path::new(file)
                    .file_name()
                    .and_then(|f| f.to_str())
                    .unwrap_or(file)
                    .to_string();
                entry["scxml_file"] = serde_json::Value::String(base);
            }
            (name.clone(), entry)
        })
        .collect()
}

/// Every committed sidecar equals what the current generator emits.
///
/// One backend is enough: the sidecar is backend-invariant by
/// contract, pinned by
/// `sourcemap_addr2sce::sourcemap_byte_identity_across_backends`. This
/// gate depends on that one and would otherwise have to regenerate
/// each sidecar six times to say the same thing.
#[test]
fn committed_sourcemaps_match_regeneration() {
    let sidecars = sidecars_of_the_trees();
    assert!(
        sidecars.len() >= MIN_SIDECARS,
        "found only {} committed sidecars; expected at least {MIN_SIDECARS}. \
         A walk that finds nothing certifies nothing.",
        sidecars.len(),
    );

    let idx = scxml_index();
    let root = repo_root();
    let scratch = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("committed-sourcemap-drift-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).expect("create scratch dir");

    let mut stale: Vec<String> = Vec::new();
    let mut compared = 0usize;

    for sidecar in &sidecars {
        let committed: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(sidecar).expect("read committed sidecar"),
        )
        .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", sidecar.display()));

        // A sidecar covers every machine emitted into its directory,
        // so it may name several documents: an authored parent, and any
        // external `src=` child. A child written in-line names the
        // document that holds its text, so it is reached through that
        // document, whose generation writes it, and never through a file
        // of its own. Rather than guess which document is "the parent" —
        // the naming rules differ per tree and got this wrong twice —
        // regenerate from every document the sidecar names and compare
        // against the union. Regenerating a parent re-emits its
        // children, so the union is idempotent over the overlap.
        let sources: std::collections::BTreeSet<String> = committed["symbols"]
            .as_object()
            .expect("symbols object")
            .values()
            .map(|s| {
                Path::new(s["scxml_file"].as_str().expect("scxml_file"))
                    .file_name()
                    .and_then(|f| f.to_str())
                    .expect("basename")
                    .to_string()
            })
            .collect();

        // A document an author wrote is regenerated from where it is
        // tracked. A document a generation writes (the stub of a hybrid
        // `<invoke>`) is regenerated from where the regeneration of the
        // document that starts it wrote it, as a build reads it: so the
        // authored ones first, and each run's directory kept until the
        // sidecar is compared.
        let (authored, written): (Vec<&String>, Vec<&String>) = sources
            .iter()
            .partition(|name| idx.contains_key(name.as_str()));
        let mut got: BTreeMap<String, serde_json::Value> = BTreeMap::new();
        let mut failed = false;
        let mut runs: Vec<PathBuf> = Vec::new();
        for (i, source_name) in authored.into_iter().chain(written).enumerate() {
            let source = match idx.get(source_name.as_str()) {
                Some(candidates) => candidates[0].clone(),
                None => runs
                    .iter()
                    .map(|run| run.join(source_name.as_str()))
                    .find(|path| path.is_file())
                    .unwrap_or_else(|| {
                        panic!(
                            "{} traces back to {source_name}, which is neither under \
                             {SCXML_ROOTS:?} nor written by the regeneration of a document \
                             that is",
                            sidecar.display(),
                        )
                    }),
            };
            let out_dir = scratch.join(format!("case-{compared}-{i}"));
            std::fs::create_dir_all(&out_dir).expect("create case dir");
            let run = Command::new(sce_codegen_bin())
                .arg("generate")
                .arg(&source)
                .arg("-l")
                .arg("rust")
                .arg("-o")
                .arg(&out_dir)
                .current_dir(&root)
                .output()
                .expect("invoke sce-codegen");
            if !run.status.success() {
                stale.push(format!(
                    "{}: regeneration from {} failed: {}",
                    sidecar.display(),
                    source.display(),
                    String::from_utf8_lossy(&run.stderr).trim(),
                ));
                failed = true;
                break;
            }
            // A committed sidecar whose regeneration emits none is
            // drift too — the strongest form of it — so it is reported
            // rather than skipped.
            let Ok(text) = std::fs::read_to_string(out_dir.join("sce_sourcemap.json")) else {
                stale.push(format!(
                    "{}: regenerating from {} emitted no sidecar at all",
                    sidecar.display(),
                    source.display(),
                ));
                failed = true;
                break;
            };
            let regenerated: serde_json::Value =
                serde_json::from_str(&text).expect("regenerated sidecar is JSON");
            got.extend(normalise(&regenerated["symbols"]));
            runs.push(out_dir);
        }
        for run in runs {
            let _ = std::fs::remove_dir_all(run);
        }
        compared += 1;
        if failed {
            continue;
        }

        let want = normalise(&committed["symbols"]);
        if want != got {
            let missing: Vec<&String> = want.keys().filter(|k| !got.contains_key(*k)).collect();
            let extra: Vec<&String> = got.keys().filter(|k| !want.contains_key(*k)).collect();
            let changed: Vec<&String> = want
                .keys()
                .filter(|k| got.get(*k).is_some_and(|v| v != &want[*k]))
                .collect();
            stale.push(format!(
                "{}: symbols differ (missing {missing:?}, extra {extra:?}, changed {changed:?})",
                sidecar.display(),
            ));
        }
    }

    let _ = std::fs::remove_dir_all(&scratch);

    assert!(
        stale.is_empty(),
        "{} of {compared} sourcemaps of the trees disagree with the generator. A \
         committed tree is refreshed by `scripts/regen_all_committed_trees.sh`; a \
         materialized one disagreeing means a tree action and `generate` write \
         different sidecars for one document.\n  {}",
        stale.len(),
        stale
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  "),
    );
    assert!(
        compared >= MIN_SIDECARS,
        "compared only {compared} sidecars; expected at least {MIN_SIDECARS}",
    );
}

/// SCXML line numbers named by the in-source markers in `text`.
///
/// Three spellings, one meaning — the backends differ because `#line`
/// and `//line` are understood by the C and Go toolchains while the
/// rest can only carry a comment:
///   `// SCE-MAP: file.scxml:12`  ·  `#line 12 "file.scxml"`  ·
///   `//line file.scxml:12`
///
/// The comment form is read by `forge::sourcemap::read_marker`, the one
/// rule production reads markers with, so this gate cannot read a marker
/// differently from the walker that runs after every generate. The two
/// directives keep their own parse: their grammar belongs to the C and Go
/// toolchains, not to SCE.
fn marker_lines(text: &str) -> std::collections::BTreeSet<u32> {
    let mut out = std::collections::BTreeSet::new();
    for line in text.lines() {
        if let Some(marker) = sce_build::forge::sourcemap::read_marker(line) {
            let marker = marker.unwrap_or_else(|unreadable| panic!("{unreadable}: {line}"));
            out.insert(marker.scxml_line);
            continue;
        }
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("//line ") {
            if let Some((_, n)) = rest.trim().rsplit_once(':') {
                if let Ok(n) = n.parse::<u32>() {
                    out.insert(n);
                }
            }
        } else if let Some(rest) = line.strip_prefix("#line ") {
            if let Ok(n) = rest.split_whitespace().next().unwrap_or("").parse::<u32>() {
                out.insert(n);
            }
        }
    }
    out
}

/// Lower bound on the directories this gate must judge.
///
/// Measured at 340 of the 404 committed sidecars once
/// [`has_markable_sites`] skips the documents with no executable
/// content. Pinned below that so ordinary fixture churn does not trip
/// it, but high enough that a precondition bug which silences most of
/// the sweep cannot pass as a green run.
const MIN_MARKER_DIRS: usize = 300;

/// Whether a document has any site a per-symbol marker could sit on.
///
/// Entry/exit dispatch arms and transition-action bodies are the only
/// emitted code attributable to a state; a document whose states carry
/// no executable content emits one shared dispatch function per axis
/// and there is nothing for a second marker value to name. Asking such
/// a document for two distinct marker values is asking the emitter to
/// invent a location.
///
/// The two halves are read from different places because the sidecar
/// records only one of them: `_on_entry_*` / `_on_exit_*` symbols exist
/// per action, but `_transition_<i>` exists whether or not the
/// transition has a body. The transition axis is therefore read off
/// the emitted markers instead. Neither half can silence the gate on
/// its own — a regression that collapsed every call site back to the
/// document root would leave the 338 action-bearing documents judged.
fn has_markable_sites(map: &serde_json::Value, marker_text: &[String]) -> bool {
    let has_action_symbol = map["symbols"]
        .as_object()
        .expect("symbols object")
        .keys()
        .any(|k| k.contains("_on_entry_") || k.contains("_on_exit_"));
    has_action_symbol
        || marker_text
            .iter()
            .any(|text| text.contains(":: _transition_"))
}

/// In-source markers must distinguish the states they sit in.
///
/// The markers exist so a listing-only context — a JTAG hard-fault
/// trace, a panic backtrace — can be walked back to SCXML without the
/// sidecar. A marker that names the same line in every function cannot
/// do that, and `validate_emitted_files_have_markers` cannot tell:
/// it checks that the string `SCE-MAP:` occurs, which a file naming
/// one location ten times satisfies exactly as well as a file naming
/// ten.
///
/// Measured before this gate existed: every committed tree carried a
/// single distinct marker value per file, because every call site
/// passed `model.source_location` — the document root — rather than
/// the location of the state or transition it sat in.
///
/// The sidecar beside the emitted files says how many distinct source
/// lines that document actually has, which is what makes this a
/// comparison rather than a magic number.
#[test]
fn committed_markers_distinguish_the_states_they_sit_in() {
    let sidecars = sidecars_of_the_trees();
    assert!(
        sidecars.len() >= MIN_SIDECARS,
        "found only {} committed sidecars; expected at least {MIN_SIDECARS}",
        sidecars.len(),
    );

    let mut flat: Vec<String> = Vec::new();
    let mut judged = 0usize;

    for sidecar in &sidecars {
        let dir = sidecar.parent().expect("sidecar has a parent directory");
        let map: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(sidecar).expect("read sidecar"))
                .expect("sidecar is JSON");
        let want: std::collections::BTreeSet<u64> = map["symbols"]
            .as_object()
            .expect("symbols object")
            .values()
            .filter_map(|s| s["line_range"][0].as_u64())
            .collect();
        // A document whose symbols all start on one line has nothing
        // for a marker to distinguish.
        if want.len() < 2 {
            continue;
        }

        let mut got = std::collections::BTreeSet::new();
        let mut sources: Vec<String> = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_source = path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e, "rs" | "kt" | "go" | "py" | "c" | "h" | "cpp"));
            if !is_source {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path) {
                got.extend(marker_lines(&text));
                sources.push(text);
            }
        }
        if !has_markable_sites(&map, &sources) {
            continue;
        }
        judged += 1;
        if got.len() < 2 {
            flat.push(format!(
                "{}: {} distinct source lines in the sidecar but {} distinct \
                 marker value(s) in the emitted files",
                dir.display(),
                want.len(),
                got.len(),
            ));
        }
    }

    assert!(
        flat.is_empty(),
        "{} of {judged} emitted directories carry markers that cannot tell \
         their states apart. The call sites must pass the state's or \
         transition's own `source_location`, not the document root:\n  {}",
        flat.len(),
        flat.iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  "),
    );
    assert!(
        judged >= MIN_MARKER_DIRS,
        "judged only {judged} directories; expected at least \
         {MIN_MARKER_DIRS}. A gate that judges nothing certifies nothing.",
    );
}

/// The published sourcemap schema, compiled as draft-07.
fn sourcemap_schema() -> serde_json::Value {
    serde_json::from_str(include_str!("../../schemas/sce-sourcemap.v1.schema.json"))
        .expect("sourcemap schema is valid JSON")
}

/// Schema violations for one sidecar document, as message strings.
fn sourcemap_schema_violations(instance: &serde_json::Value) -> Vec<String> {
    let schema_value = sourcemap_schema();
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema_value)
        .expect("sourcemap schema compiles as draft-07");
    // Bound to a local so the `Result`'s temporary — which carries the
    // borrow of `validator` — drops before `validator` does.
    let msgs: Vec<String> = match validator.validate(instance) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    msgs
}

/// Every committed sidecar is valid against
/// `schemas/sce-sourcemap.v1.schema.json`.
///
/// Nothing else asserts this. [`committed_sourcemaps_match_regeneration`]
/// compares committed bytes against the generator, so the two sides
/// are free to drift away from the schema together and stay green.
/// The guards in `forge::sourcemap` compare the schema *file* against
/// Rust constants — the version const, the `kind` enum — which is a
/// property of the schema, not of any document it claims to describe.
///
/// Paired with the regeneration gate above, this covers what the
/// generator emits as well: the committed documents are pinned equal
/// to a fresh emission, so validating them validates that emission.
#[test]
fn committed_sourcemaps_validate_against_the_wire_schema() {
    let sidecars = sidecars_of_the_trees();
    assert!(
        sidecars.len() >= MIN_SIDECARS,
        "found only {} committed sidecars; expected at least \
         {MIN_SIDECARS}. A walk that finds nothing certifies nothing.",
        sidecars.len(),
    );

    let mut violations: Vec<String> = Vec::new();
    for sidecar in &sidecars {
        let instance: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(sidecar).expect("read sidecar"))
                .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", sidecar.display()));
        let msgs = sourcemap_schema_violations(&instance);
        if !msgs.is_empty() {
            violations.push(format!("\n{}: {msgs:?}", sidecar.display()));
        }
    }

    assert!(
        violations.is_empty(),
        "{} of {} committed sidecars violate \
         schemas/sce-sourcemap.v1.schema.json:{}",
        violations.len(),
        sidecars.len(),
        violations
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join(""),
    );
}

/// A sidecar the schema must reject, built by changing exactly one
/// thing in a committed document.
///
/// The control assertion pins the rejection to the mutated field. A
/// hand-typed document rejects for whichever constraint it trips
/// first, which makes a negative case pass while proving nothing
/// about the constraint it is named after.
fn assert_one_change_is_rejected(
    why: &str,
    mutate: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) {
    let sidecars = sidecars_of_the_trees();
    let first = sidecars.first().expect("at least one committed sidecar");
    let mut doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(first).expect("read sidecar"))
            .expect("sidecar is JSON");
    assert!(
        sourcemap_schema_violations(&doc).is_empty(),
        "the control document must be valid before mutation, \
         otherwise the rejection below proves nothing: {}",
        first.display(),
    );
    mutate(doc.as_object_mut().expect("sidecar is an object"));
    assert!(
        !sourcemap_schema_violations(&doc).is_empty(),
        "schema must reject this document ({why}): {doc}",
    );
}

#[test]
fn sourcemap_schema_rejects_an_unknown_symbol_kind() {
    assert_one_change_is_rejected("kind outside the declared enum", |obj| {
        let symbols = obj
            .get_mut("symbols")
            .and_then(|s| s.as_object_mut())
            .expect("symbols object");
        let key = symbols.keys().next().expect("at least one symbol").clone();
        symbols[&key]["kind"] = serde_json::Value::String("no-such-kind".to_string());
    });
}

#[test]
fn sourcemap_schema_rejects_a_missing_required_field() {
    assert_one_change_is_rejected("line_range absent", |obj| {
        let symbols = obj
            .get_mut("symbols")
            .and_then(|s| s.as_object_mut())
            .expect("symbols object");
        let key = symbols.keys().next().expect("at least one symbol").clone();
        symbols[&key]
            .as_object_mut()
            .expect("symbol is an object")
            .remove("line_range");
    });
}

/// The schema closes both the document and each symbol. An emitter
/// that starts writing a field without declaring it would otherwise
/// ship sidecars every external validator rejects.
#[test]
fn sourcemap_schema_rejects_an_undeclared_field() {
    assert_one_change_is_rejected("field not declared in properties", |obj| {
        obj.insert("wcet_budget_us".to_string(), serde_json::Value::from(42u32));
    });
}
