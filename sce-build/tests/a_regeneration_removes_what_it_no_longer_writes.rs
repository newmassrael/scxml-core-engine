// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A regeneration removes each generated file the generator no longer writes,
//! names it, and touches nothing written by hand.
//!
//! Regenerating used to write what the generator produces now and remove
//! nothing. Measured 2026-10-21: when the escaping of a synthesized invoke id
//! changed (`invokedChild` became `0zinvokedzuchild`), the regeneration wrote
//! `test192__sce_synth_invoke__0zinvokedzuchild_sm.rs` and its Kotlin twin
//! beside the old `..._invokedChild` files, and the old ones stayed committed
//! for days. `regen-reproduces` compared the files a run writes and could not
//! see one it no longer writes.
//!
//! What is held here is `scripts/lib/sce_generated_tree.sh`, sourced the way
//! the regen scripts and `scripts/gates/regen-reproduces.sh` source it, so what
//! runs is the code a regeneration runs and not a copy of it:
//!
//! * a planted generated file the run does not write again leaves the tree, is
//!   named by the settle, and is named again by `sce_generated_tree_unproduced`,
//!   the reading `regen-reproduces` fails on;
//! * a failed run puts every file back;
//! * clearing a directory takes each kind of generated file and leaves a
//!   hand-written one;
//! * every file of the committed trees the regeneration sets aside is either
//!   recognised as generated or carries a licence header, so a new kind of
//!   generated file the rules miss is found here rather than left behind;
//! * every step of the regeneration is run by one bx action, read from the
//!   actions' run lines, every generated file of a step's trees is an output of
//!   the action that runs it, so a removal made on a build machine comes back
//!   instead of refusing the run, and no action reads or writes what another
//!   writes, so each runs, and can be kept, on its own;
//! * an action that runs several steps keeps what their separate actions were
//!   held to: each of its outputs is one step's, no two can be one path, and
//!   none can be a file the action reads;
//! * every committed file of a declared tree (`tools/codegen/trees`) is an
//!   output of a regen action, so no declared tree is one the regeneration
//!   never writes;
//! * no file written by hand lies under an output of a cached action, whose
//!   restored result replaces everything its outputs cover;
//! * the Swift test package commits no generated file and no regeneration
//!   writes into it: its build tool plugin writes each tree a target compiles,
//!   declared as a build output (docs/adr/0097, the amendment of 2026-12-16).
//!
//! The generated files planted here carry the header the generator renders
//! (`render_header`) and the stub it writes (`stub_document`), so a rule of the
//! helper that drifts from the generator's own spelling fails here.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use sce_build::action::materialize::is_generated_file;
use sce_build::action::tree::{trees, TreeManifest};
use sce_build::forge::drift::{render_header, DriftHeader};
use sce_build::parser::SCXMLParser;
use tempfile::tempdir;

const HELPER: &str = "scripts/lib/sce_generated_tree.sh";

/// An mtime no run of the test writes: 2000-01-01T00:00:00Z.
const OLD_MTIME_SECS: u64 = 946_684_800;

/// Run `script` under `bash -c` in `dir`, with the helper sourced first.
fn with_helper(dir: &Path, script: &str) -> Output {
    let helper = common::repository::root().join(HELPER);
    Command::new("bash")
        .arg("-c")
        .arg(format!(
            "set -euo pipefail\nsource '{}'\n{script}",
            helper.display()
        ))
        .current_dir(dir)
        .output()
        .expect("run bash with the generated-tree helper sourced")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `body` behind the drift header the generator puts on a file of this
/// comment prefix.
fn generated(prefix: &str, body: &str) -> String {
    let header = render_header(
        &DriftHeader {
            source_hash: [0; 32],
            seeds: vec!["generated.scxml".to_string()],
        },
        prefix,
    );
    format!("{header}{body}")
}

/// A file a person wrote: what every hand-written file in the swept trees
/// opens with.
fn hand_written(body: &str) -> String {
    format!("// SPDX-License-Identifier: AGPL-3.0-only\n{body}")
}

/// The module index a Rust regen script writes for its directory.
fn module_index(body: &str) -> String {
    format!("// GENERATED -- DO NOT EDIT (scripts/regen_example.sh)\n{body}")
}

/// The sidecar the generator writes beside a machine directory.
fn sourcemap() -> String {
    "{\n  \"version\": 1,\n  \"source_hash\": \"00\",\n  \"symbols\": {}\n}\n".to_string()
}

/// The name table the generator writes beside a Rust machine, as it writes it.
fn name_table() -> String {
    sce_build::name_table::NameTable {
        machine: "machine".to_string(),
        states: vec!["s".to_string()],
        events: vec![String::new()],
    }
    .to_json("00")
}

/// The stub the generator writes for a hybrid invoke's child, and the name it
/// writes it under, asked of the generator for a document of the W3C corpus.
fn hybrid_stub() -> (String, String) {
    let path = common::repository::root().join("resources/216/test216.scxml");
    let path_str = path.to_str().expect("the resource path is UTF-8");
    let Ok(model) = SCXMLParser::new().parse_file(path_str) else {
        panic!("{path_str} does not parse");
    };
    let invoke = model
        .iter_hybrid_invokes()
        .next()
        .expect("test216 holds a hybrid invoke");
    let stub = invoke
        .stub_document()
        .expect("test216's hybrid invoke has a stub child");
    (format!("{}.scxml", invoke.child_name), stub)
}

fn write(root: &Path, rel: &str, contents: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("a planted file sits in a directory"))
        .unwrap_or_else(|e| panic!("create the directory of {rel}: {e}"));
    fs::write(&path, contents).unwrap_or_else(|e| panic!("write {rel}: {e}"));
}

fn read(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"))
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed:\n{}",
        text(&out.stderr)
    );
}

/// A repository holding one generated tree, `gen`, with a file of every kind
/// the helper recognises, a hand-written file inside it, and a generated file
/// outside it; everything staged, as a checkout's tracked files are. `next`
/// holds what the stand-in generation writes into `gen`.
fn planted_repository(dir: &Path) {
    let (stub_name, stub) = hybrid_stub();
    git(dir, &["init", "-q"]);
    write(
        dir,
        "gen/kept_sm.rs",
        &generated("//", "pub struct Kept;\n"),
    );
    write(
        dir,
        "gen/rewritten_sm.rs",
        &generated("//", "pub struct Old;\n"),
    );
    write(
        dir,
        "gen/stale_sm.rs",
        &generated("//", "pub struct Stale;\n"),
    );
    write(dir, "gen/mod.rs", &module_index("mod kept_sm;\n"));
    write(dir, &format!("gen/{stub_name}"), &stub);
    write(dir, "gen/sub/sce_sourcemap.json", &sourcemap());
    write(
        dir,
        "gen/hand_test.rs",
        &hand_written("#[test]\nfn t() {}\n"),
    );
    write(
        dir,
        "other/stale_sm.rs",
        &generated("//", "pub struct Outside;\n"),
    );

    write(
        dir,
        "next/kept_sm.rs",
        &generated("//", "pub struct Kept;\n"),
    );
    write(
        dir,
        "next/rewritten_sm.rs",
        &generated("//", "pub struct New;\n"),
    );
    write(
        dir,
        "next/new_sm.rs",
        &generated("//", "pub struct Added;\n"),
    );
    write(dir, "next/mod.rs", &module_index("mod kept_sm;\n"));
    write(dir, &format!("next/{stub_name}"), &stub);
    git(dir, &["add", "-A"]);
}

/// A generated file the run does not write again leaves the tree, and is
/// named twice: by the settle, and by the reading `regen-reproduces` fails on.
///
/// Turns red if `sce_generated_tree_settle` put back a file the run did not
/// write again (the `else` arm that collects `unproduced`), or if
/// `sce_generated_tree_unproduced` stopped asking git for deleted files.
#[test]
fn a_file_the_run_does_not_write_again_leaves_the_tree_and_is_named() {
    let dir = tempdir().expect("temp repository");
    let repo = dir.path();
    planted_repository(repo);

    let out = with_helper(
        repo,
        &format!(
            "touch -d @{OLD_MTIME_SECS} gen/kept_sm.rs\n\
             sce_generated_tree_stash gen\n\
             if [[ -e gen/kept_sm.rs || -e gen/stale_sm.rs ]]; then\n\
             \x20   echo 'the stash left a generated file in place' >&2; exit 3\n\
             fi\n\
             if [[ ! -e gen/hand_test.rs ]]; then\n\
             \x20   echo 'the stash took a hand-written file' >&2; exit 3\n\
             fi\n\
             cp -R next/. gen/\n\
             sce_generated_tree_settle 0\n\
             sce_generated_tree_unproduced\n"
        ),
    );
    let stderr = text(&out.stderr);
    assert!(out.status.success(), "the run failed:\n{stderr}");

    for gone in ["gen/stale_sm.rs", "gen/sub/sce_sourcemap.json"] {
        assert!(
            !repo.join(gone).exists(),
            "{gone} was generated before and not written again, and it is still there"
        );
        assert!(
            stderr.contains(gone),
            "the settle removed {gone} without naming it:\n{stderr}"
        );
    }
    assert!(
        !repo.join("gen/sub").exists(),
        "the directory the removal emptied is still there"
    );

    let unproduced: BTreeSet<String> = text(&out.stdout).lines().map(str::to_string).collect();
    let expected: BTreeSet<String> = ["gen/stale_sm.rs", "gen/sub/sce_sourcemap.json"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(
        unproduced, expected,
        "the files regen-reproduces is told are no longer produced are not \
         the ones the run stopped writing"
    );

    let kept_mtime = fs::metadata(repo.join("gen/kept_sm.rs"))
        .and_then(|m| m.modified())
        .expect("gen/kept_sm.rs has an mtime");
    assert_eq!(
        kept_mtime,
        SystemTime::UNIX_EPOCH + Duration::from_secs(OLD_MTIME_SECS),
        "a file the run wrote again with the same bytes did not get its old \
         copy back, so its mtime no longer says when its bytes changed"
    );
    assert_eq!(
        read(repo, "gen/rewritten_sm.rs"),
        generated("//", "pub struct New;\n"),
        "a file the run rewrote lost its new bytes to the copy set aside"
    );
    assert!(
        repo.join("gen/new_sm.rs").is_file(),
        "a file the run wrote for the first time is gone"
    );
    assert_eq!(
        read(repo, "gen/hand_test.rs"),
        hand_written("#[test]\nfn t() {}\n"),
        "a hand-written file in a generated tree changed"
    );
    assert!(
        repo.join("other/stale_sm.rs").is_file(),
        "a generated file outside the trees the run set aside was removed"
    );
}

/// A run that fails says nothing about what the generator no longer writes, so
/// every file goes back as it was — through the EXIT trap, the shape
/// `regen_all_committed_trees.sh` uses.
///
/// Turns red if the settle judged a failed run like a finished one (the
/// `status != 0` arm), or if `sce_generated_tree_on_exit` swallowed the
/// script's exit status.
#[test]
fn a_failed_run_puts_every_file_back() {
    let dir = tempdir().expect("temp repository");
    let repo = dir.path();
    planted_repository(repo);

    let out = with_helper(
        repo,
        "trap sce_generated_tree_on_exit EXIT\n\
         sce_generated_tree_stash gen\n\
         printf 'half written\\n' > gen/rewritten_sm.rs\n\
         false\n",
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "the script's own failure did not reach its exit status:\n{}",
        text(&out.stderr)
    );
    assert_eq!(
        read(repo, "gen/stale_sm.rs"),
        generated("//", "pub struct Stale;\n"),
        "a failed run removed a file it never got to write"
    );
    assert_eq!(
        read(repo, "gen/rewritten_sm.rs"),
        generated("//", "pub struct Old;\n"),
        "a failed run left a half-written file in place of the one set aside"
    );
    assert_eq!(
        read(repo, "gen/sub/sce_sourcemap.json"),
        sourcemap(),
        "a failed run removed a sidecar it never got to write"
    );
}

/// Clearing a directory takes every kind of file the generator writes and
/// leaves what a person wrote, whatever its name; `--recursive` reaches below.
///
/// Turns red if any rule of `sce_generated_file` stops recognising what the
/// generator writes (the drift banner, the module index banner, the sourcemap,
/// the name table, the hybrid stub), or starts taking a hand-written file.
#[test]
fn clearing_a_directory_takes_only_what_the_generator_wrote() {
    let dir = tempdir().expect("temp directory");
    let root = dir.path();
    let (stub_name, stub) = hybrid_stub();
    write(root, "d/machine_sm.rs", &generated("//", "pub struct M;\n"));
    write(
        root,
        "d/machine_sm.py",
        &generated("#", "class M:\n    pass\n"),
    );
    write(root, "d/mod.rs", &module_index("mod machine_sm;\n"));
    write(root, "d/sce_sourcemap.json", &sourcemap());
    write(root, "d/machine.names.json", &name_table());
    write(root, &format!("d/{stub_name}"), &stub);
    // Hand-written, under names a pattern would have taken or that resemble
    // generated output.
    write(
        root,
        "d/machine_test_sm.rs",
        &hand_written("#[test]\nfn t() {}\n"),
    );
    write(
        root,
        "d/test_machine.py",
        "# SPDX-License-Identifier: AGPL-3.0-only\nimport unittest\n",
    );
    write(root, "d/notes.json", &sourcemap());
    write(root, "d/settings.names.json", "{\"v\": 1}\n");
    write(
        root,
        "d/other_hybrid0.scxml",
        "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\"/>\n",
    );
    write(
        root,
        "d/pkg/nested_sm.go",
        &generated("//", "package pkg\n"),
    );

    let shallow = with_helper(root, "sce_generated_tree_clear d\n");
    assert!(
        shallow.status.success(),
        "clearing failed:\n{}",
        text(&shallow.stderr)
    );
    let generated_names = [
        "d/machine_sm.rs".to_string(),
        "d/machine_sm.py".to_string(),
        "d/mod.rs".to_string(),
        "d/sce_sourcemap.json".to_string(),
        "d/machine.names.json".to_string(),
        format!("d/{stub_name}"),
    ];
    for gone in &generated_names {
        assert!(
            !root.join(gone).exists(),
            "{gone} is generator output and clearing left it"
        );
    }
    for kept in [
        "d/machine_test_sm.rs",
        "d/test_machine.py",
        "d/notes.json",
        "d/settings.names.json",
        "d/other_hybrid0.scxml",
    ] {
        assert!(
            root.join(kept).is_file(),
            "{kept} was written by hand and clearing removed it"
        );
    }
    assert!(
        root.join("d/pkg/nested_sm.go").is_file(),
        "clearing without --recursive reached below the directory"
    );

    let deep = with_helper(root, "sce_generated_tree_clear --recursive d\n");
    assert!(
        deep.status.success(),
        "clearing --recursive failed:\n{}",
        text(&deep.stderr)
    );
    assert!(
        !root.join("d/pkg").exists(),
        "clearing --recursive left a generated file below, or the directory it emptied"
    );
    assert!(
        root.join("d/machine_test_sm.rs").is_file(),
        "clearing --recursive removed a hand-written file"
    );
}

/// The tree that stays committed because the generator is compiled from it
/// (`tools/codegen/trees/runtime-rust.toml`; docs/adr/0097, the amendment of
/// 2026-11-17): a declared tree whose committed files a scan reads whatever
/// else becomes a build output.
const BOOTSTRAP_TREE: &str = "runtime-rust";

/// The trees `regen_all_committed_trees.sh` sets aside, as the helper names
/// them, relative to the repository root.
fn swept_trees() -> Vec<String> {
    let out = with_helper(&common::repository::root(), "sce_generated_trees\n");
    assert!(
        out.status.success(),
        "sce_generated_trees failed:\n{}",
        text(&out.stderr)
    );
    let trees: Vec<String> = text(&out.stdout).lines().map(str::to_string).collect();
    assert!(
        trees.len() >= 10,
        "only {} tree(s) are set aside — the list was emptied, not the tree",
        trees.len()
    );
    trees
}

/// Every committed file of the swept trees is recognised as generated or was
/// written by hand.
///
/// A file the rules do not recognise is one the regeneration neither sets aside
/// nor removes: the stale-file shape this suite exists for, coming back
/// through a kind of file nobody taught the helper. Every hand-written file in
/// these trees opens with its licence header, which is what the second half of
/// the split reads.
#[test]
fn every_file_of_a_swept_tree_is_generated_or_written_by_hand() {
    let root = common::repository::root();
    let trees = swept_trees();
    let tree_refs: Vec<&str> = trees.iter().map(String::as_str).collect();
    let tracked: Vec<String> = common::repository::paths_git_tracks(&tree_refs)
        .into_iter()
        .filter(|rel| root.join(rel).is_file())
        .collect();

    let listing = with_helper(
        &root,
        &format!("sce_generated_tree_files {}\n", tree_refs.join(" ")),
    );
    assert!(
        listing.status.success(),
        "sce_generated_tree_files failed:\n{}",
        text(&listing.stderr)
    );
    let recognised: BTreeSet<String> = text(&listing.stdout).lines().map(str::to_string).collect();

    let mut unaccounted = Vec::new();
    let mut by_hand = 0usize;
    for rel in &tracked {
        let first = read(&root, rel)
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        let hand = first.contains("SPDX-License-Identifier");
        if recognised.contains(rel) {
            assert!(
                !hand,
                "{rel} opens with a licence header and is taken for generated"
            );
        } else if hand {
            by_hand += 1;
        } else {
            unaccounted.push(rel.clone());
        }
    }
    assert!(
        unaccounted.is_empty(),
        "{} committed file(s) in the trees a regeneration sets aside are neither \
         recognised as generated nor written by hand, so a regeneration that \
         stopped writing one would leave it behind. Teach `sce_generated_file` in \
         {HELPER} the header they carry:\n  {}",
        unaccounted.len(),
        unaccounted.join("\n  ")
    );

    // Each kind of generated file is held by the planted repositories above
    // (`clearing_a_directory_takes_only_what_the_generator_wrote`): the W3C
    // trees that held the last committed sourcemaps and hybrid stubs are build
    // outputs now (docs/adr/0097, the amendments of 2026-11-17 and
    // 2026-12-17). What the committed trees still hold is held to the banner
    // rule here, read apart from the helper: every committed file that opens
    // with the banner is one it recognises, and there is one.
    let bannered: Vec<&String> = tracked
        .iter()
        .filter(|rel| {
            read(&root, rel)
                .lines()
                .next()
                .is_some_and(|first| first.contains("SCE-GENERATED "))
        })
        .collect();
    assert!(
        !bannered.is_empty(),
        "no committed file of the swept trees opens with the drift banner — the scan \
         is broken, not the tree"
    );
    let missed: Vec<&&String> = bannered
        .iter()
        .filter(|rel| !recognised.contains(**rel))
        .collect();
    assert!(
        missed.is_empty(),
        "committed file(s) that open with the drift banner and that the helper does not \
         recognise as generated: {missed:#?}"
    );
    assert!(
        by_hand >= 1,
        "no hand-written file was found in the swept trees — the split read nothing"
    );
}

/// The steps of `regen_all_committed_trees.sh`, as the helper names them.
fn regen_steps() -> Vec<String> {
    let out = with_helper(&common::repository::root(), "sce_regen_steps\n");
    assert!(
        out.status.success(),
        "sce_regen_steps failed:\n{}",
        text(&out.stderr)
    );
    let steps: Vec<String> = text(&out.stdout).lines().map(str::to_string).collect();
    assert!(
        steps.len() >= 10,
        "only {} step(s) are named — the list was emptied, not the script",
        steps.len()
    );
    steps
}

/// The trees step `step` sets aside, as the helper names them.
fn step_trees(step: &str) -> Vec<String> {
    let out = with_helper(
        &common::repository::root(),
        &format!("sce_generated_trees {step}\n"),
    );
    assert!(
        out.status.success(),
        "sce_generated_trees {step} failed:\n{}",
        text(&out.stderr)
    );
    text(&out.stdout).lines().map(str::to_string).collect()
}

/// What step `step` writes, as the helper names it: the trees it sets aside and
/// the files it writes outside them (`sce_regen_step_writes`).
fn step_writes(step: &str) -> Vec<String> {
    let out = with_helper(
        &common::repository::root(),
        &format!("sce_regen_step_writes {step}\n"),
    );
    assert!(
        out.status.success(),
        "sce_regen_step_writes {step} failed:\n{}",
        text(&out.stderr)
    );
    text(&out.stdout).lines().map(str::to_string).collect()
}

/// The script an action gives its steps to, as a run line names it.
const REGEN_SCRIPT: &str = "scripts/regen_all_committed_trees.sh";

/// The steps the action's `run` gives the regeneration script, in the order it
/// names them; none for an action that runs anything else. The run line is the
/// one list of the steps an action runs, so every reading of them is this one.
fn steps_run_by(action: &BxAction) -> Vec<String> {
    let mut words = action.run.split_whitespace();
    if words.next() != Some(REGEN_SCRIPT) {
        return Vec::new();
    }
    words.map(str::to_string).collect()
}

/// The name of the action whose run line names `step`.
fn action_running<'a>(actions: &'a BTreeMap<String, BxAction>, step: &str) -> &'a str {
    let running: Vec<&str> = actions
        .iter()
        .filter(|(_, action)| steps_run_by(action).iter().any(|named| named == step))
        .map(|(name, _)| name.as_str())
        .collect();
    let [name] = running.as_slice() else {
        panic!("the step {step} is run by {running:?} of bx.toml, not by one action");
    };
    name
}

/// One `[actions.<name>]` table of bx.toml: its command and its patterns.
#[derive(Debug, Default)]
struct BxAction {
    run: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    /// What it makes for the runs that name it, which is no file of the tree
    /// (`products`, bx RFC 0105).
    products: Vec<String>,
    /// The actions it declares it runs after (`deps`, bx RFC 0029 section 4.8).
    deps: Vec<String>,
    /// Whether bx keeps its result by the digest of its inputs (`cache = true`,
    /// bx RFC 0003 section 9).
    cache: bool,
}

/// The double-quoted strings of one line of bx.toml.
fn quoted(line: &str) -> Vec<String> {
    line.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn push_patterns(action: &mut BxAction, key: &str, patterns: Vec<String>) {
    match key {
        "inputs" => action.inputs.extend(patterns),
        "outputs" => action.outputs.extend(patterns),
        "products" => action.products.extend(patterns),
        _ => panic!("{key} is no list of patterns an action holds"),
    }
}

/// Every `[actions.<name>]` table of bx.toml, by name.
///
/// Read in the shape bx.toml writes them: `run = '...'`, `deps = [...]` and
/// `cache = true` each on one line, and `inputs`, `outputs` and `products` each
/// either on one line or as an array of one double-quoted pattern a line.
/// Comment lines are skipped.
fn bx_actions() -> BTreeMap<String, BxAction> {
    let manifest = read(&common::repository::root(), "bx.toml");
    let mut actions: BTreeMap<String, BxAction> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut open_list: Option<&'static str> = None;
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(key) = open_list {
            let name = current.as_ref().expect("an open list is inside an action");
            let action = actions.get_mut(name).expect("the action was recorded");
            push_patterns(action, key, quoted(line));
            if line.ends_with(']') {
                open_list = None;
            }
            continue;
        }
        if line.starts_with('[') {
            current = line
                .strip_prefix("[actions.")
                .and_then(|rest| rest.strip_suffix(']'))
                .map(str::to_string);
            if let Some(name) = &current {
                actions.entry(name.clone()).or_default();
            }
            continue;
        }
        let Some(name) = current.as_ref() else {
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let action = actions.get_mut(name).expect("the action was recorded");
        match key {
            "run" => action.run = value.trim_matches(['\'', '"']).to_string(),
            "deps" => action.deps.extend(quoted(value)),
            "cache" => action.cache = value == "true",
            "inputs" | "outputs" | "products" => {
                push_patterns(action, key, quoted(value));
                if !value.ends_with(']') {
                    open_list = Some(match key {
                        "inputs" => "inputs",
                        "outputs" => "outputs",
                        _ => "products",
                    });
                }
            }
            _ => {}
        }
    }
    assert!(
        !actions.is_empty(),
        "no [actions.<name>] table was read out of bx.toml"
    );
    actions
}

/// Whether one path component matches one pattern component, where `*` is any
/// run of characters and `?` one character, as bx reads them.
fn component_matches(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|n| component_matches(rest, &text[n..])),
        Some((b'?', rest)) => !text.is_empty() && component_matches(rest, &text[1..]),
        Some((c, rest)) => text.first() == Some(c) && component_matches(rest, &text[1..]),
    }
}

fn components_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|n| components_match(rest, &path[n..])),
        Some((p, rest)) => {
            path.first()
                .is_some_and(|c| component_matches(p.as_bytes(), c.as_bytes()))
                && components_match(rest, &path[1..])
        }
    }
}

/// Whether `pattern` covers `path`: it matches the path or a directory above
/// it, which is how bx judges an action's declared outputs.
fn covers(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    (1..=path.len()).any(|n| components_match(&pattern, &path[..n]))
}

fn is_wild(component: &str) -> bool {
    component.contains(['*', '?'])
}

/// Whether some path could be covered by both patterns, as bx decides it
/// (bx RFC 0003, section 6): component by component, two literals meet when
/// they are the same, a literal and a wildcard component when the wildcard
/// matches the literal, two wildcard components always, and `**` meets
/// anything; a pattern that ends while every component so far met covers what
/// is under it.
fn may_overlap(a: &str, b: &str) -> bool {
    for (x, y) in a.split('/').zip(b.split('/')) {
        if x == "**" || y == "**" {
            return true;
        }
        let meet = match (is_wild(x), is_wild(y)) {
            (false, false) => x == y,
            (true, false) => component_matches(x.as_bytes(), y.as_bytes()),
            (false, true) => component_matches(y.as_bytes(), x.as_bytes()),
            (true, true) => true,
        };
        if !meet {
            return false;
        }
    }
    true
}

/// The overlap rule read here is the one bx applies, on the examples its RFC
/// gives and on the two shapes bx.toml leans on.
///
/// Turns red if `may_overlap` stopped treating a pattern that ends as covering
/// what is under it (the `sce-specs/src/*` case), or matched a wildcard against
/// a literal it does not match (the `*/*.go` case).
#[test]
fn the_overlap_rule_is_the_one_bx_applies() {
    assert!(!may_overlap(
        "crates/*/Cargo.toml",
        "crates/tests/src/gen/**"
    ));
    assert!(may_overlap("gen/*.rs", "gen/*.go"));
    assert!(may_overlap(
        "sce-specs/src/*",
        "sce-specs/src/*/generated/**"
    ));
    assert!(!may_overlap(
        "backends/go/forge-runtime/*/*.go",
        "backends/go/forge-runtime/round_trip/generated/**"
    ));
    assert!(!may_overlap(
        "backends/kotlin/tests/src/test/kotlin/com/sce/w3c/W3CTestBase.kt",
        "backends/kotlin/tests/src/test/kotlin/com/sce/w3c/Test*.kt"
    ));
}

/// The actions bx.toml declares that are no step of the regeneration, each
/// with its command: `bx --actions` runs them beside the steps, so each is
/// one whose run is right there. The CBOR pin of docs/adr/0101 step 0 writes
/// its pin once and holds it on every later run, so beside the steps it
/// checks that a regeneration moved no pinned byte. The https client core's
/// trace corpora (ADR 0181) are what the Rust core's own tests drive it
/// through, and those tests compile the trees two steps write, so the action
/// is ordered after those steps by its `deps`
/// ([`no_regen_action_reads_or_writes_what_another_writes`]). The resolution of
/// the Bazel crates (docs/adr/0237, D6) is what crate_universe's program writes
/// of Cargo.lock and the manifests, with no generator and no order: the self-test
/// of tools/git-hooks/gate_registry.py holds its inputs to what it is made of.
const ACTIONS_BESIDE_THE_STEPS: [(&str, &str); 3] = [
    ("capture-cbor-pin", "scripts/capture_cbor_pin.sh"),
    ("regen-bazel-crates", "scripts/regen_bazel_crates.sh"),
    (
        "regen-mesh-https-corpora",
        "env UPDATE_GOLDEN=1 cargo test -p sce-rust-mesh --features https --lib -- \
         https::client_core::tests::the_trace_corpus_is_what_these_tests_drive_the_core_through \
         https::fresh_step_corpus",
    ),
];

/// The actions bx.toml declares that write what the steps read, each with
/// its command: a source the steps compile, which nothing a regen action
/// writes feeds. The forge conformance cases the Python models write
/// (`tests/forge/conformance/gen_cases.py`) are read by the generator
/// (`sce-build/crates/emit/src/conformance.rs`) into the goldens and the CBOR pin, so
/// those run after it wherever both run, as bx orders an
/// action that reads what another writes (bx RFC 0029, section 4.8), with no
/// `deps` of a step's own; a run of the cases takes more than an hour, which is
/// why it is an action at all, kept apart from every step.
const SOURCES_OF_THE_STEPS: [(&str, &str); 1] = [(
    "conformance-cases",
    "python3 tests/forge/conformance/gen_cases.py",
)];

/// The actions bx.toml declares that make what the steps run, each with its
/// command: a product (bx RFC 0105) is laid in the copy of each run that names
/// it and is no file of the tree, so the action writes nothing and declares no
/// output. The generator is built so, once for every action and every unit of a
/// landing that runs it (docs/adr/0097, the amendment "the generator is built
/// once for a landing"); its readers, its place and its inputs are held by the
/// self-test of tools/git-hooks/gate_registry.py.
const PRODUCTS_OF_THE_STEPS: [(&str, &str); 1] =
    [("sce-codegen", "scripts/build_codegen_product.sh")];

/// Every step of the regeneration is run by one bx action, which is the
/// script given its steps, and bx.toml declares no other action but those of
/// [`ACTIONS_BESIDE_THE_STEPS`], [`SOURCES_OF_THE_STEPS`] and
/// [`PRODUCTS_OF_THE_STEPS`], each with its command. An action of one step is
/// named `regen-<step>`; one of several is named after none of them, so that a
/// name never says one step and runs more.
/// The step that writes the generator's own tree is the last of its action,
/// since a step after it would compile the generator again.
///
/// The second half is what lets the bare `bx --actions`, which runs every
/// declared action, stand for "regenerate everything". Turns red if a step is
/// added to `sce_regen_steps` and to no action's `run` (or the other way
/// round), if two actions run one step, if `runtime-rust` is moved off the end
/// of the run of `regen-trees`, or if an action that is no step is declared
/// without the callers of `bx --actions` being given a list.
#[test]
fn every_step_is_run_by_one_bx_action() {
    let actions = bx_actions();
    let steps = regen_steps();
    let mut run: Vec<String> = Vec::new();
    let mut apart: BTreeSet<&str> = BTreeSet::new();
    for (name, action) in &actions {
        let named = steps_run_by(action);
        if named.is_empty() {
            apart.insert(name);
            continue;
        }
        if let [step] = named.as_slice() {
            assert_eq!(
                *name,
                format!("regen-{step}"),
                "[actions.{name}] runs the one step {step} and is not named for it"
            );
        } else {
            assert!(
                name.starts_with("regen-") && !steps.iter().any(|s| *name == format!("regen-{s}")),
                "[actions.{name}] runs {named:?} and is named for one step of them, or for none \
                 of the regeneration"
            );
        }
        if let Some(at) = named.iter().position(|step| step == BOOTSTRAP_TREE) {
            assert_eq!(
                at + 1,
                named.len(),
                "[actions.{name}] runs {:?} after {BOOTSTRAP_TREE}, which writes the tree the \
                 generator is compiled from: each time it moves, those steps compile the \
                 generator again",
                &named[at + 1..]
            );
        }
        assert!(
            !action.inputs.is_empty() && !action.outputs.is_empty(),
            "[actions.{name}] declares no inputs or no outputs"
        );
        run.extend(named);
    }
    run.sort();
    let mut expected = steps;
    expected.sort();
    assert_eq!(
        run, expected,
        "the steps the actions of bx.toml run are not the steps of {REGEN_SCRIPT}, each once"
    );
    let beside: BTreeSet<&str> = ACTIONS_BESIDE_THE_STEPS
        .iter()
        .chain(SOURCES_OF_THE_STEPS.iter())
        .chain(PRODUCTS_OF_THE_STEPS.iter())
        .map(|(name, _)| *name)
        .collect();
    assert_eq!(
        apart, beside,
        "the actions of bx.toml that run no step of {REGEN_SCRIPT} are not the actions \
         beside them"
    );
    for (name, run) in ACTIONS_BESIDE_THE_STEPS
        .into_iter()
        .chain(SOURCES_OF_THE_STEPS)
    {
        let action = &actions[name];
        assert_eq!(action.run, run, "[actions.{name}] does not run {run}");
        assert!(
            !action.inputs.is_empty() && !action.outputs.is_empty(),
            "[actions.{name}] declares no inputs or no outputs"
        );
        assert!(
            action.products.is_empty(),
            "[actions.{name}] makes {:?}, and writes files of the tree",
            action.products
        );
    }
    for (name, run) in PRODUCTS_OF_THE_STEPS {
        let action = &actions[name];
        assert_eq!(action.run, run, "[actions.{name}] does not run {run}");
        assert!(
            !action.inputs.is_empty() && !action.products.is_empty(),
            "[actions.{name}] declares no inputs or no products"
        );
        assert!(
            action.outputs.is_empty() && action.cache,
            "[actions.{name}] makes a product, so bx keeps it by its inputs (`cache = true`) and \
             it writes no file of the tree; it declares cache = {} and the outputs {:?}",
            action.cache,
            action.outputs
        );
    }
}

/// What an action of several steps declares as one list is each step's, as it
/// was when each step was an action. Every output is of exactly one of its
/// steps and every step has one, by what the helper says each writes, so the
/// list says whose a file is: a shard of `regen-reproduces` that runs some of
/// the steps reads it so (`regen_outputs` of scripts/lib/workspace_shards.py).
/// No two outputs can be one path, which would be two steps writing it, and no
/// output can be one of the action's inputs, which would be a step reading what
/// another writes: between two actions each is refused by
/// [`no_regen_action_reads_or_writes_what_another_writes`], and inside one
/// nothing else looks. Turns red if a step's outputs are left in
/// `regen-trees` when its word leaves the run, if a step is added to the run
/// without its outputs, or if an input of it is widened over a tree one of its
/// steps writes (`backends/rust/runtime/**`).
#[test]
fn an_action_of_several_steps_keeps_them_apart() {
    let actions = bx_actions();
    let mut shared = 0usize;
    let mut problems = Vec::new();
    for (name, action) in &actions {
        let steps = steps_run_by(action);
        if steps.len() < 2 {
            continue;
        }
        shared += 1;
        let writes: Vec<(&String, Vec<String>)> =
            steps.iter().map(|step| (step, step_writes(step))).collect();
        let writers = |output: &str| -> Vec<&String> {
            writes
                .iter()
                .filter(|(_, paths)| paths.iter().any(|path| may_overlap(output, path)))
                .map(|(step, _)| *step)
                .collect()
        };
        let mut writing: BTreeSet<&String> = BTreeSet::new();
        for (at, output) in action.outputs.iter().enumerate() {
            let of = writers(output);
            if of.len() != 1 {
                problems.push(format!(
                    "[actions.{name}] has the output `{output}`, written by {of:?} of its steps"
                ));
            }
            writing.extend(of);
            for other in &action.outputs[at + 1..] {
                if may_overlap(output, other) {
                    problems.push(format!(
                        "[actions.{name}] has the outputs `{output}` and `{other}`, which can be \
                         one path"
                    ));
                }
            }
            for input in action.inputs.iter().filter(|i| may_overlap(i, output)) {
                problems.push(format!(
                    "[actions.{name}] reads `{input}`, which can be `{output}`, which it writes"
                ));
            }
        }
        for step in steps.iter().filter(|step| !writing.contains(step)) {
            problems.push(format!(
                "[actions.{name}] runs the step {step} and has no output it writes"
            ));
        }
    }
    assert!(
        shared >= 1,
        "no action of bx.toml runs several steps, so nothing was held here, or the reading of the \
         run lines is broken"
    );
    assert!(
        problems.is_empty(),
        "{} problem(s) in the actions of several steps:\n  {}",
        problems.len(),
        problems.join("\n  ")
    );
}

/// Every committed generated file of a step's trees is covered by an output of
/// the bx action that runs the step.
///
/// The step sets those files aside and settles them when it ends, so the
/// removal of one it no longer writes is a change of that step alone, which bx
/// carries back from a build machine like a write; a change outside the
/// action's declared outputs refuses its whole result. Turns red if a tree is
/// added to a step in `sce_generated_trees` without an output of its action,
/// or if an output is narrowed past a generated file (`Test*.kt`).
#[test]
fn every_generated_file_of_a_step_is_an_output_of_its_action() {
    let root = common::repository::root();
    let actions = bx_actions();
    let mut checked = 0usize;
    let mut uncovered = Vec::new();
    let mut unlisted = Vec::new();
    for step in regen_steps() {
        let action = &actions[action_running(&actions, &step)];
        let trees = step_trees(&step);
        if trees.is_empty() {
            continue;
        }
        let tree_refs: Vec<&str> = trees.iter().map(String::as_str).collect();
        let tracked: BTreeSet<String> = common::repository::paths_git_tracks(&tree_refs)
            .into_iter()
            .collect();
        let listing = with_helper(
            &root,
            &format!("sce_generated_tree_files {}\n", tree_refs.join(" ")),
        );
        assert!(
            listing.status.success(),
            "sce_generated_tree_files failed for step {step}:\n{}",
            text(&listing.stderr)
        );
        let listing = text(&listing.stdout);
        let listed: BTreeSet<&str> = listing
            .lines()
            .filter(|file| tracked.contains(*file))
            .collect();
        for file in &listed {
            checked += 1;
            if !action.outputs.iter().any(|o| covers(o, file)) {
                uncovered.push(format!("{file} (step {step})"));
            }
        }
        for file in tracked
            .iter()
            .filter(|file| !listed.contains(file.as_str()))
        {
            if is_generated_file(&root.join(file)).expect("a tracked file reads") {
                unlisted.push(format!("{file} (step {step})"));
            }
        }
    }
    // The steps' trees leave the repository one by one (docs/adr/0097), so
    // no count of their files holds; the scan is held instead to every
    // committed file that carries the generated banner in them.
    assert!(
        unlisted.is_empty(),
        "{} committed generated file(s) in the steps' trees are not listed by \
         sce_generated_tree_files — the scan is broken, not the tree:\n  {}",
        unlisted.len(),
        unlisted.join("\n  ")
    );
    assert!(
        checked >= 1 || regen_steps().iter().all(|step| step_trees(step).is_empty()),
        "no committed generated file was found in the steps' trees — the scan \
         is broken, not the tree"
    );
    assert!(
        uncovered.is_empty(),
        "{} committed generated file(s) a step may remove are outside every \
         output of the action of bx.toml that runs the step, so removing one \
         would refuse the action's whole result:\n  {}",
        uncovered.len(),
        uncovered.join("\n  ")
    );
}

/// No regen action reads or writes a path another regen action writes, but an
/// action beside the steps that reads what a step writes and declares it runs
/// after that step, and an action that reads what a source of the steps
/// ([`SOURCES_OF_THE_STEPS`]) writes.
///
/// bx refuses two actions that write the same path, and runs an action that
/// reads what another writes after it, in one chain: on one machine, with no
/// result kept (bx RFC 0029, section 4.8). The actions are declared apart so
/// that each is cached and spread on its own, so a meeting of two actions is
/// either a read-after-write that belongs in one step, or a pattern drawn wider
/// than what it reads; the steps of one action are held the same way by
/// [`an_action_of_several_steps_keeps_them_apart`]. An action of [`ACTIONS_BESIDE_THE_STEPS`] whose command
/// compiles what a step writes reads it in fact; it names the action that runs
/// the step in its `deps`, and the order is the declaration's and not a
/// pattern's accident. An action of the steps declares no `deps`, and every action a `deps` names is one whose
/// outputs the reader's inputs meet, so an order no read asks for is refused.
/// An action of [`PRODUCTS_OF_THE_STEPS`] is read on purpose: bx makes the
/// product before its readers and in no chain with them. It is held as a
/// reader, since one that read what a step writes would run after the action
/// that reads its product, and its products as what no other action writes.
/// Turns red if a source reads what any action writes, or if an input over
/// a whole directory reaches into another step's outputs (`tests/forge/**`
/// would reach the goldens), or if a language step's output is widened over
/// the hand-written files the generator compiles in.
#[test]
fn no_regen_action_reads_or_writes_what_another_writes() {
    let actions = bx_actions();
    let beside: BTreeSet<&str> = ACTIONS_BESIDE_THE_STEPS
        .iter()
        .map(|(name, _)| *name)
        .collect();
    let sources: BTreeSet<&str> = SOURCES_OF_THE_STEPS.iter().map(|(name, _)| *name).collect();
    let made: BTreeSet<&str> = PRODUCTS_OF_THE_STEPS
        .iter()
        .map(|(name, _)| *name)
        .collect();
    let mut meetings = Vec::new();
    for (name, action) in &actions {
        if !beside.contains(name.as_str()) && !action.deps.is_empty() {
            meetings.push(format!(
                "{name} runs steps and declares deps {:?}: a step runs apart",
                action.deps
            ));
        }
        for dep in &action.deps {
            let reads_it = actions.get(dep).is_some_and(|d| {
                d.outputs
                    .iter()
                    .any(|out| action.inputs.iter().any(|i| may_overlap(i, out)))
            });
            if !reads_it {
                meetings.push(format!(
                    "{name} declares it runs after {dep}, and reads nothing {dep} writes"
                ));
            }
        }
    }
    for (writer, w) in &actions {
        for (other, o) in &actions {
            if writer == other {
                continue;
            }
            // A source is read where it is written: bx runs its readers after
            // it. What a source reads is no other action's, which the loop
            // holds it to as a reader like any other. A product is read
            // where it is laid, and what makes it is held the same way.
            let ordered = (beside.contains(other.as_str()) && o.deps.contains(writer))
                || sources.contains(writer.as_str())
                || made.contains(writer.as_str());
            for out in w.outputs.iter().chain(&w.products) {
                for input in o.inputs.iter().filter(|i| !ordered && may_overlap(i, out)) {
                    meetings.push(format!(
                        "{other} reads `{input}`, which can be `{out}`, written by {writer}"
                    ));
                }
                if writer < other {
                    let written = o.outputs.iter().chain(&o.products);
                    for theirs in written.filter(|t| may_overlap(t, out)) {
                        meetings.push(format!(
                            "{writer} writes `{out}` and {other} writes `{theirs}`, \
                             which can be the same path"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        meetings.is_empty(),
        "{} meeting(s) between the regen actions of bx.toml:\n  {}",
        meetings.len(),
        meetings.join("\n  ")
    );
}

/// The path of the index file an `[[index]]` rule writes for `directory`, as
/// `materialize` places it: `{dir}` in `file` stands for the directory's path,
/// and a plain name is a file inside the directory. A `directory` that is a
/// pattern gives a pattern.
fn index_path(directory: &str, file: &str) -> String {
    if file.contains("{dir}") {
        file.replace("{dir}", directory)
    } else {
        format!("{directory}/{file}")
    }
}

/// The files of `tracked` that an `[[index]]` rule of `manifest` writes. Each
/// opens with a licence header, so its first line does not say it is
/// generated: the rule does.
fn index_files<'a>(manifest: &TreeManifest, tracked: &'a [String]) -> Vec<&'a str> {
    let mut files = Vec::new();
    for index in &manifest.index {
        let pattern = index_path(&index.directories, &index.file);
        let left: Vec<String> = index
            .except
            .iter()
            .map(|dir| index_path(dir, &index.file))
            .collect();
        files.extend(
            tracked
                .iter()
                .map(String::as_str)
                .filter(|rel| matches_whole(&pattern, rel) && !left.iter().any(|l| l == rel)),
        );
    }
    files
}

/// Whether `pattern` matches the whole of `path`, component by component.
fn matches_whole(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    components_match(&pattern, &path)
}

/// Every committed file of a declared tree (`tools/codegen/trees/<tree>.toml`)
/// is an output of a regen action of bx.toml: each generated file under the
/// tree's roots, but for a directory the tree leaves to another, and each index
/// file its `[[index]]` rules write, which opens with a licence header and so
/// is not taken for generated by its first line.
///
/// A declared tree no action writes is one `bx --actions` never regenerates,
/// so a template or generator change leaves it stale until the bridge test
/// (`a_declared_tree_reproduces_its_committed_tree`) reads it. Measured
/// 2026-11-17: `runtime-rust` was declared with its two files written by hand,
/// and no step or action wrote it. Turns red if a tree is declared without an
/// action whose outputs hold it, or if an action's outputs are narrowed past
/// one of a tree's files (`backends/rust/runtime/generated/**`).
#[test]
fn every_declared_tree_is_an_output_of_a_regen_action() {
    let root = common::repository::root();
    let actions = bx_actions();
    let outputs: Vec<&str> = actions
        .values()
        .flat_map(|action| action.outputs.iter().map(String::as_str))
        .collect();
    let manifests = trees(&root).expect("the tree manifests read");
    assert!(
        manifests.len() >= 10,
        "only {} tree(s) are declared — the manifests were not read, or were emptied",
        manifests.len()
    );
    let tracked: Vec<String> = common::repository::paths_git_tracks(&[])
        .into_iter()
        .filter(|rel| root.join(rel).is_file())
        .collect();

    let mut bootstrap = 0usize;
    let mut uncovered = Vec::new();
    for manifest in &manifests {
        let head = &manifest.tree;
        let mut files: BTreeSet<&str> = BTreeSet::new();
        for rel in tracked.iter().map(String::as_str) {
            let owned = head.roots.iter().any(|r| covers(r, rel))
                && !head.except.iter().any(|e| covers(e, rel));
            if owned && is_generated_file(&root.join(rel)).expect("a tracked file reads") {
                files.insert(rel);
            }
        }
        files.extend(index_files(manifest, &tracked));
        for file in files {
            if head.name == BOOTSTRAP_TREE {
                bootstrap += 1;
            }
            if !outputs.iter().any(|output| covers(output, file)) {
                uncovered.push(format!("{file} (tree {})", head.name));
            }
        }
    }
    // Most declared trees are build outputs and commit nothing to check
    // (docs/adr/0097), so the floor is the one tree that stays committed:
    // none of its files found means the scan read nothing.
    assert!(
        bootstrap >= 1,
        "no committed file of the tree {BOOTSTRAP_TREE} was found — the scan is broken, \
         not the tree"
    );
    assert!(
        uncovered.is_empty(),
        "{} committed file(s) of a declared tree are outside every output of the \
         regen actions of bx.toml, so no step of scripts/regen_all_committed_trees.sh \
         writes them and `bx --actions` leaves them stale. Give the tree a step, in \
         `sce_regen_steps` and in the run of an action whose outputs hold it:\n  {}",
        uncovered.len(),
        uncovered.join("\n  ")
    );
}

/// A committed file a derive action writes and will go on writing (the embed manifest's
/// runtime-cpp header stays derived: ADR 0097, amendment of 2026-12-17), which the scan
/// reaches when it reads the outputs at all. A count would fall with every tree ADR 0097
/// stops committing, and a floor under it would only mark how far that has gone.
const SCAN_ANCHOR: &str = "sce/include/generated/error_reason.h";

/// No file written by hand lies under an output of a derive action.
///
/// An action's outputs are what its generator writes and nothing else: bx
/// restores a cached result by replacing every file its outputs cover and
/// removing each one the run did not write (bx RFC 0003, section 12,
/// `--isolate`), so a test beside the machines of a stem, under an output drawn
/// over the stem's whole directory, would be deleted by the first hit. The
/// declaration is held whether or not the action is cached today, so turning
/// `cache = true` on is never what makes it untrue. An output is
/// judged where it meets a tree: a root of a declared tree
/// (`tools/codegen/trees`) or a tree a step sets aside. A committed file it
/// covers there is the generator's when it says so (`is_generated_file`) or is
/// the index file a declared tree's `[[index]]` rule writes; any other is
/// written by hand. Turns red if an action's output covers a directory of
/// tests (`backends/go/tests/integration/**`), or if an
/// output is widened over a file written by hand (`com/sce/integration/*`
/// reaches `package-info.kt`).
#[test]
fn no_action_output_covers_a_file_written_by_hand() {
    let root = common::repository::root();
    let actions = bx_actions();
    let manifests = trees(&root).expect("the tree manifests read");
    let mut tree_roots: Vec<String> = manifests
        .iter()
        .flat_map(|manifest| manifest.tree.roots.iter().cloned())
        .collect();
    tree_roots.extend(swept_trees());
    let tracked: Vec<String> = common::repository::paths_git_tracks(&[])
        .into_iter()
        .filter(|rel| root.join(rel).is_file())
        .collect();
    let indexes: BTreeSet<&str> = manifests
        .iter()
        .flat_map(|manifest| index_files(manifest, &tracked))
        .collect();

    let mut judged = 0usize;
    let mut reached_anchor = false;
    let mut by_hand = Vec::new();
    for (name, action) in &actions {
        let meeting_a_tree = action
            .outputs
            .iter()
            .filter(|output| tree_roots.iter().any(|tree| may_overlap(output, tree)));
        for output in meeting_a_tree {
            for rel in tracked.iter().filter(|rel| covers(output, rel)) {
                judged += 1;
                reached_anchor |= rel == SCAN_ANCHOR;
                let generated = indexes.contains(rel.as_str())
                    || is_generated_file(&root.join(rel)).expect("a tracked file reads");
                if !generated {
                    by_hand.push(format!("{rel} (`{output}`, [actions.{name}])"));
                }
            }
        }
    }
    assert!(
        judged >= 1 && reached_anchor,
        "the scan judged {judged} committed file(s) under the outputs of the actions and \
         did not reach {SCAN_ANCHOR}, which a derive action still writes — the scan is \
         broken, not the tree"
    );
    assert!(
        by_hand.is_empty(),
        "{} file(s) written by hand lie under an output of an action of bx.toml, and \
         restoring its result removes every file there the run did not write. Name the \
         generated files alone (a `place` and a `keep` pattern of the tree's manifest), or \
         move the generated files into a directory of their own:\n  {}",
        by_hand.len(),
        by_hand.join("\n  ")
    );
}

/// The Swift test package, whose declared trees its own build writes.
const SWIFT_TEST_PACKAGE: &str = "backends/swift/tests";

/// The package's build tool plugin, whose table names the tree each target
/// that applies it compiles.
const SWIFT_BUILD_PLUGIN: &str =
    "backends/swift/tests/Plugins/MaterializeTree/MaterializeTree.swift";

/// The directory of the package that holds the roots of its trees, below which
/// a target's root has the path the target's directory has in the package.
const SWIFT_GENERATED_ROOT: &str = "Generated";

/// The plugin's table, target to tree: the `"<target>": "<tree>",` lines of
/// its `static let trees`, read out of its source.
fn swift_plugin_trees() -> BTreeMap<String, String> {
    let source = read(&common::repository::root(), SWIFT_BUILD_PLUGIN);
    let table: BTreeMap<String, String> = source
        .lines()
        .skip_while(|line| !line.contains("static let trees: [String: String] = ["))
        .skip(1)
        .take_while(|line| line.trim() != "]")
        .filter_map(|line| match quoted(line).as_slice() {
            [target, tree] => Some((target.clone(), tree.clone())),
            _ => None,
        })
        .collect();
    assert!(
        table.len() >= 4,
        "only {} target(s) were read out of the table of {SWIFT_BUILD_PLUGIN} — the \
         reading is broken, not the table",
        table.len()
    );
    table
}

/// The actions `[land] derive` of bx.toml names: the actions the landing
/// queue runs on a candidate, committing what each writes beside it. Held to
/// the action that writes the tree the generator is compiled from, which is
/// derived as long as it is committed: a reading without it read nothing.
fn land_derive() -> Vec<String> {
    let manifest = read(&common::repository::root(), "bx.toml");
    let mut in_land = false;
    let mut in_list = false;
    let mut derived = Vec::new();
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if in_list {
            derived.extend(quoted(line));
            in_list = !line.ends_with(']');
            continue;
        }
        if line.starts_with('[') {
            in_land = line == "[land]";
            continue;
        }
        let value = line
            .strip_prefix("derive")
            .map(str::trim_start)
            .and_then(|rest| rest.strip_prefix('='))
            .map(str::trim);
        if let (true, Some(value)) = (in_land, value) {
            derived.extend(quoted(value));
            in_list = !value.ends_with(']');
        }
    }
    let actions = bx_actions();
    let bootstrap = action_running(&actions, BOOTSTRAP_TREE);
    assert!(
        derived.iter().any(|name| name == bootstrap),
        "`[land] derive` in bx.toml was read as {derived:?}, without {bootstrap}, which \
         writes the tree the generator is compiled from — the reading is broken, not the list"
    );
    derived
}

/// How many files git tracks under `directories`, and those of them that are
/// generator output (`is_generated_file`), repository-relative.
fn committed_files(directories: &[&str]) -> (usize, Vec<String>) {
    let root = common::repository::root();
    let tracked: Vec<String> = common::repository::paths_git_tracks(directories)
        .into_iter()
        .filter(|rel| root.join(rel).is_file())
        .collect();
    let generated = tracked
        .iter()
        .filter(|rel| is_generated_file(&root.join(rel)).expect("a tracked file reads"))
        .cloned()
        .collect();
    (tracked.len(), generated)
}

/// What writes into one of `directories` when the trees are regenerated: a
/// regen action with an output there, or a step of
/// `regen_all_committed_trees.sh` that sets a tree there aside.
fn regeneration_writers(actions: &BTreeMap<String, BxAction>, directories: &[&str]) -> Vec<String> {
    let mut writers: Vec<String> = Vec::new();
    for (name, action) in actions {
        for output in &action.outputs {
            if directories
                .iter()
                .any(|directory| may_overlap(output, directory))
            {
                writers.push(format!("[actions.{name}] writes `{output}`"));
            }
        }
    }
    for step in regen_steps() {
        for tree in step_trees(&step) {
            if directories
                .iter()
                .any(|directory| may_overlap(&tree, directory))
            {
                writers.push(format!("the step {step} sets {tree} aside"));
            }
        }
    }
    writers
}

/// The Swift test package commits no generated file: each tree a target of it
/// compiles is written by its build tool plugin at the start of every build
/// (docs/adr/0097, the amendment of 2026-12-16), so a generated file in the
/// package is a copy of a build output that the next template change leaves
/// stale while it reads as the code under test. Turns red if a tree is placed
/// back into a target's directory and committed, or if the conformance harness
/// is committed beside the tests again
/// (`Tests/StaticDatamodelTests/NumericalConformanceTests.swift`).
#[test]
fn the_swift_test_package_commits_no_generated_file() {
    let (tracked, generated) = committed_files(&[SWIFT_TEST_PACKAGE]);
    assert!(
        tracked >= 50,
        "only {tracked} committed file(s) were read under {SWIFT_TEST_PACKAGE} — the scan \
         is broken, not the package"
    );
    assert!(
        generated.is_empty(),
        "{} generated file(s) are committed in {SWIFT_TEST_PACKAGE}, whose build writes \
         its trees (docs/adr/0097, the amendment of 2026-12-16): remove them from git, and \
         write a tree into the checkout with `scripts/materialize.sh <tree>`, under \
         {SWIFT_TEST_PACKAGE}/{SWIFT_GENERATED_ROOT}, which git ignores:\n  {}",
        generated.len(),
        generated.join("\n  ")
    );
}

/// No regeneration writes into the Swift test package: no regen action has an
/// output there, no step of `regen_all_committed_trees.sh` sets a tree of it
/// aside, and `[land] derive` names only declared actions, so the landing queue
/// commits no tree of the package either. The package's build writes them, so
/// a step that wrote them again would commit a copy of a build output, and its
/// action cost a landing 18 to 27 minutes (measured 2026-12-16). Turns red if
/// `[actions.regen-swift-tests]` or its step comes back, under that name or
/// another, or if the derive list names an action bx.toml no longer declares.
#[test]
fn no_regeneration_writes_into_the_swift_test_package() {
    let actions = bx_actions();
    let mut writers = regeneration_writers(&actions, &[SWIFT_TEST_PACKAGE]);
    let derived = land_derive();
    for name in &derived {
        if !actions.contains_key(name) {
            writers.push(format!(
                "`[land] derive` names {name}, which bx.toml does not declare"
            ));
        }
    }
    assert!(
        writers.is_empty(),
        "a regeneration writes into {SWIFT_TEST_PACKAGE}, whose build writes its trees \
         (docs/adr/0097, the amendment of 2026-12-16):\n  {}",
        writers.join("\n  ")
    );
}

/// The Go packages whose trees `go generate` writes: each holds a `doc.go`
/// whose `//go:generate ./generate.sh` directive runs the script beside it,
/// which materializes the trees the package's tests compile.
const GO_GENERATE_DIRS: [&str; 2] = [
    "backends/go/tests/integration",
    "backends/go/forge-runtime/round_trip",
];

/// The Go packages whose trees `go generate` writes commit no generated file
/// (docs/adr/0097, the amendment of 2026-12-17): a generated file committed
/// there is a copy of what the script writes before the tests compile, which
/// the next template change leaves stale while it reads as the code under
/// test. Turns red if a tree of one of them is committed again
/// (`git add -f backends/go/tests/integration/static_datamodel`).
#[test]
fn the_go_generate_packages_commit_no_generated_file() {
    let (tracked, generated) = committed_files(&GO_GENERATE_DIRS);
    assert!(
        tracked >= 100,
        "only {tracked} committed file(s) were read under {GO_GENERATE_DIRS:?} — the scan is \
         broken, not the packages"
    );
    assert!(
        generated.is_empty(),
        "{} generated file(s) are committed in the Go packages whose trees `go generate` \
         writes (docs/adr/0097, the amendment of 2026-12-17): remove them from git; the \
         package's generate.sh writes them into the checkout, where git ignores them:\n  {}",
        generated.len(),
        generated.join("\n  ")
    );
}

/// No regeneration writes into the Go packages whose trees `go generate`
/// writes: no regen action has an output there and no step of
/// `regen_all_committed_trees.sh` sets a tree of them aside, so the landing
/// queue commits no copy of what their scripts write. Turns red if
/// `[actions.regen-go-integration]` or `[actions.regen-go-round-trip]`, or a
/// step of either, comes back under any name.
#[test]
fn no_regeneration_writes_into_the_go_generate_packages() {
    let writers = regeneration_writers(&bx_actions(), &GO_GENERATE_DIRS);
    assert!(
        writers.is_empty(),
        "a regeneration writes into a Go package whose trees `go generate` writes \
         (docs/adr/0097, the amendment of 2026-12-17):\n  {}",
        writers.join("\n  ")
    );
}

/// Each Go package of [`GO_GENERATE_DIRS`] runs its script by a `go:generate`
/// directive, every tree with a root in the package is one its script
/// writes and says `committed = false`, git ignores a machine written under
/// each root, and git ignores no file the package commits, so the tests
/// written by hand beside the machines stay tracked. Turns red if the
/// directive goes, if a manifest rooted in a package loses `committed = false`
/// or is not named by the package's script, or if a `.gitignore` line for the
/// roots goes or widens over a test.
#[test]
fn every_tree_go_generate_writes_is_a_build_output_of_its_package() {
    let root = common::repository::root();
    let manifests = trees(&root).expect("the tree manifests read");
    let mut problems: Vec<String> = Vec::new();
    let mut written = 0usize;
    for dir in GO_GENERATE_DIRS {
        let doc = read(&root, &format!("{dir}/doc.go"));
        if !doc
            .lines()
            .any(|line| line == "//go:generate ./generate.sh")
        {
            problems.push(format!(
                "{dir}/doc.go has no `//go:generate ./generate.sh` directive"
            ));
        }
        let script = read(&root, &format!("{dir}/generate.sh"));
        let inside = format!("{dir}/");
        for manifest in &manifests {
            let head = &manifest.tree;
            if !head
                .roots
                .iter()
                .any(|tree_root| tree_root.starts_with(&inside))
            {
                continue;
            }
            written += 1;
            if !script
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .any(|word| word == head.name)
            {
                problems.push(format!(
                    "the tree {} has a root in {dir}, and {dir}/generate.sh does not name it",
                    head.name
                ));
            }
            if head.committed {
                problems.push(format!(
                    "the tree {} is written by {dir}/generate.sh and does not say \
                     `committed = false`",
                    head.name
                ));
            }
            for tree_root in &head.roots {
                let probe = format!("{}/a_machine_sm.go", tree_root.replace('*', "a_machine"));
                let ignored = Command::new("git")
                    .args(["check-ignore", "-q", "--no-index", probe.as_str()])
                    .current_dir(&root)
                    .status()
                    .expect("run git check-ignore")
                    .success();
                if !ignored {
                    problems.push(format!(
                        "git does not ignore {probe}, so a machine {dir}/generate.sh writes \
                         could be committed"
                    ));
                }
            }
        }
    }
    let tracked = common::repository::paths_git_tracks(&GO_GENERATE_DIRS);
    let ignored = Command::new("git")
        .args(["check-ignore", "--no-index", "--"])
        .args(&tracked)
        .current_dir(&root)
        .output()
        .expect("run git check-ignore");
    let ignored = text(&ignored.stdout);
    for file in ignored.lines() {
        problems.push(format!(
            "git ignores {file}, a file the package commits: a `.gitignore` line drawn for a \
             tree reaches a file written by hand"
        ));
    }
    assert!(
        written >= 3,
        "only {written} tree(s) were found rooted in {GO_GENERATE_DIRS:?} — the reading is \
         broken, not the packages"
    );
    assert!(
        problems.is_empty(),
        "the Go packages' trees are not the outputs of their `go generate` scripts \
         (docs/adr/0097, the amendment of 2026-12-17):\n  {}",
        problems.join("\n  ")
    );
}

/// The oracles an action of bx.toml can write, each a file of its set: the
/// goldens `forge_goldens` judges the generator by, the conformance cases
/// the independent Python models answer (`gen_cases.py`), the CBOR pin, and
/// the two corpora the C++ HTTPS core is held to the Rust core by.
const ORACLES: [&str; 8] = [
    "tests/forge/expected/a_golden.rs",
    "tests/forge/conformance/numerical_reference.json",
    "tests/forge/conformance/graph_cases.json",
    "tests/forge/conformance/view_cases.json",
    "tests/forge/conformance/view_page_cases.json",
    "tests/forge/cbor_pin/captured.json",
    "tests/mesh_corpora/https_client_core_corpus.json",
    "tests/mesh_corpora/https_fresh_step_corpus.json",
];

/// A file of [`ORACLES`] is what a test judges the code by (docs/adr/0097,
/// section 8): an author writes it again with the change that moves it, and the
/// diff is read in review. So the landing queue derives none of them, since an
/// oracle it wrote would be one no review read, and an action that writes each
/// stays declared, so that an author can write it on a build machine
/// (`bx --action`). Turns red if `[land] derive` names an action with one of
/// them among its outputs (`regen-forge-goldens`, `conformance-cases`), or if
/// no declared action writes one.
#[test]
fn the_landing_queue_derives_no_test_oracle() {
    let actions = bx_actions();
    let derived = land_derive();
    let mut problems = Vec::new();
    for oracle in ORACLES {
        let writers: Vec<&String> = actions
            .iter()
            .filter(|(_, action)| action.outputs.iter().any(|o| covers(o, oracle)))
            .map(|(name, _)| name)
            .collect();
        if writers.is_empty() {
            problems.push(format!(
                "no action of bx.toml writes {oracle}, so an author has no way to write it \
                 on a build machine"
            ));
        }
        problems.extend(
            writers
                .into_iter()
                .filter(|name| derived.contains(name))
                .map(|name| {
                    format!(
                        "`[land] derive` names {name}, which writes {oracle}: the landing \
                         queue would commit an oracle no review read"
                    )
                }),
        );
    }
    assert!(
        problems.is_empty(),
        "a test's oracle is an author's to write (docs/adr/0097, the amendments of \
         2026-12-17):\n  {}",
        problems.join("\n  ")
    );
}

/// The landing queue commits what its derive writes, so every action
/// `[land] derive` names writes some file git tracks: an action whose outputs
/// cover only ignored trees runs on every landing its inputs reach and commits
/// nothing (docs/adr/0097, the amendment of 2026-12-17). Turns red if the derive
/// names an action whose outputs no tracked file is under, such as
/// `regen-python-w3c`, or an action bx.toml does not declare.
#[test]
fn the_landing_queue_derives_only_what_is_committed() {
    let actions = bx_actions();
    let derived = land_derive();
    let tracked = common::repository::paths_git_tracks(&[]);
    assert!(
        tracked.len() >= 1000,
        "only {} tracked file(s) were read — the listing is broken, not the tree",
        tracked.len()
    );
    let mut idle = Vec::new();
    for name in &derived {
        let Some(action) = actions.get(name) else {
            idle.push(format!("{name}, which bx.toml does not declare"));
            continue;
        };
        let writes_tracked = tracked
            .iter()
            .any(|file| action.outputs.iter().any(|output| covers(output, file)));
        if !writes_tracked {
            idle.push(format!(
                "{name}, whose outputs {:?} cover no tracked file",
                action.outputs
            ));
        }
    }
    assert!(
        idle.is_empty(),
        "`[land] derive` in bx.toml names action(s) that commit nothing, so every \
         landing their inputs reach runs them for nothing:\n  {}",
        idle.join("\n  ")
    );
}

/// Each tree the Swift build tool plugin writes is declared as a build output
/// (`committed = false`) whose roots are exactly the roots of the targets that
/// compile it, `<package>/Generated/<the target's directory>`; a root lies in no
/// target's directory, so a copy `scripts/materialize.sh` writes into the
/// checkout is compiled by nothing, and git ignores it. Every tree with a root
/// in the package is one the plugin writes, and every target the plugin serves
/// holds a Swift file written by hand, since SwiftPM refuses a target with no
/// sources of its own. Turns red if a manifest's root moves back into
/// `Sources/<target>` (the target would compile a copy beside the plugin's),
/// if a tree of the table loses `committed = false`, if a target is added to
/// the table and not to a manifest (or the other way round), or if the
/// `.gitignore` line for the roots goes.
#[test]
fn every_tree_the_swift_build_writes_is_a_build_output_of_its_targets() {
    let root = common::repository::root();
    let package = root.join(SWIFT_TEST_PACKAGE);
    let table = swift_plugin_trees();
    let manifests = trees(&root).expect("the tree manifests read");
    let by_hand = |path: &Path| {
        path.extension()
            .is_some_and(|extension| extension == "swift")
            && !is_generated_file(path).expect("a file of the package reads")
    };
    let mut problems: Vec<String> = Vec::new();
    let mut roots_of: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (target, tree) in &table {
        let directories: Vec<String> = ["Sources", "Tests"]
            .iter()
            .map(|kind| format!("{kind}/{target}"))
            .filter(|directory| package.join(directory).is_dir())
            .collect();
        let [directory] = directories.as_slice() else {
            problems.push(format!(
                "the target {target} of the plugin's table has {} directories in \
                 {SWIFT_TEST_PACKAGE} (Sources/{target}, Tests/{target}), not one",
                directories.len()
            ));
            continue;
        };
        let holds_one = fs::read_dir(package.join(directory))
            .expect("a target's directory reads")
            .filter_map(Result::ok)
            .any(|entry| by_hand(&entry.path()));
        if !holds_one {
            problems.push(format!(
                "{SWIFT_TEST_PACKAGE}/{directory} holds no Swift file written by hand, and \
                 SwiftPM refuses a target with no sources of its own"
            ));
        }
        roots_of.entry(tree.as_str()).or_default().insert(format!(
            "{SWIFT_TEST_PACKAGE}/{SWIFT_GENERATED_ROOT}/{directory}"
        ));
    }
    for manifest in &manifests {
        let head = &manifest.tree;
        let in_package = head
            .roots
            .iter()
            .any(|tree_root| may_overlap(tree_root, SWIFT_TEST_PACKAGE));
        match roots_of.get(head.name.as_str()) {
            None if in_package => problems.push(format!(
                "the tree {} has a root in {SWIFT_TEST_PACKAGE}, and no target of the \
                 table of {SWIFT_BUILD_PLUGIN} compiles it",
                head.name
            )),
            None => {}
            Some(wanted) => {
                if head.committed {
                    problems.push(format!(
                        "the tree {} is written by the build and does not say \
                         `committed = false`",
                        head.name
                    ));
                }
                let declared: BTreeSet<String> = head.roots.iter().cloned().collect();
                if declared != *wanted {
                    problems.push(format!(
                        "the tree {} declares the roots {declared:?}, and the targets \
                         that compile it compile {wanted:?}",
                        head.name
                    ));
                }
            }
        }
    }
    for tree in roots_of.keys() {
        if !manifests.iter().any(|manifest| manifest.tree.name == *tree) {
            problems.push(format!(
                "the table of {SWIFT_BUILD_PLUGIN} names the tree {tree}, which \
                 tools/codegen/trees does not declare"
            ));
        }
    }
    for wanted in roots_of.values().flatten() {
        let probe = format!("{wanted}/a_machine_sm.swift");
        let ignored = Command::new("git")
            .args(["check-ignore", "-q", "--no-index", probe.as_str()])
            .current_dir(&root)
            .status()
            .expect("run git check-ignore")
            .success();
        if !ignored {
            problems.push(format!(
                "git does not ignore {probe}, so a copy `scripts/materialize.sh` writes \
                 could be committed"
            ));
        }
    }
    assert!(
        problems.is_empty(),
        "the Swift test package's trees are not the build outputs its build tool plugin \
         writes (docs/adr/0097, the amendment of 2026-12-16):\n  {}",
        problems.join("\n  ")
    );
}

/// The Kotlin modules whose build writes the trees they compile, each naming
/// them in its build file (`extra["sceTrees"]`, which
/// `gradle/sce-generated-trees.gradle.kts` reads).
const KOTLIN_TREE_MODULES: [&str; 4] = [
    "backends/kotlin/w3c",
    "backends/kotlin/tests",
    "backends/kotlin/method-size",
    "backends/kotlin/mesh",
];

/// The trees a Kotlin module's build writes: the names of the
/// `extra["sceTrees"] = listOf(...)` line of its build file.
fn kotlin_module_trees(module: &str) -> Vec<String> {
    let source = read(
        &common::repository::root(),
        &format!("{module}/build.gradle.kts"),
    );
    let names: Vec<String> = source
        .lines()
        .filter(|line| line.trim_start().starts_with("extra[\"sceTrees\"]"))
        .flat_map(quoted)
        .filter(|name| name != "sceTrees")
        .collect();
    assert!(
        !names.is_empty(),
        "{module}/build.gradle.kts names no tree in `extra[\"sceTrees\"]` — the reading is \
         broken, or the module stopped writing the trees it compiles"
    );
    names
}

/// The Kotlin modules that compile generated machines commit no generated
/// file: each writes its trees into its own sources when it builds
/// (`gradle/sce-generated-trees.gradle.kts`; docs/adr/0097, the amendment of
/// 2026-12-17), so a generated file committed there is a copy of a build
/// output that the next template change leaves stale while it reads as the
/// code under test. Turns red if a tree of one of them is committed again
/// (`git add -f backends/kotlin/w3c/src/main/kotlin/com/sce/generated`).
#[test]
fn the_kotlin_modules_commit_no_generated_file() {
    let (tracked, generated) = committed_files(&KOTLIN_TREE_MODULES);
    assert!(
        tracked >= 100,
        "only {tracked} committed file(s) were read under {KOTLIN_TREE_MODULES:?} — the \
         scan is broken, not the modules"
    );
    assert!(
        generated.is_empty(),
        "{} generated file(s) are committed in the Kotlin modules whose build writes their \
         trees (docs/adr/0097, the amendment of 2026-12-17): remove them from git; \
         `scripts/materialize.sh <tree>` or the module's build writes a tree into the \
         checkout, where git ignores it:\n  {}",
        generated.len(),
        generated.join("\n  ")
    );
}

/// No regeneration writes into the Kotlin modules whose build writes their
/// trees: no regen action has an output there and no step of
/// `regen_all_committed_trees.sh` sets a tree of them aside, so the landing
/// queue commits no copy of their build outputs. Turns red if
/// `[actions.regen-kotlin-tests]` or `[actions.regen-kotlin-method-size]`, or a
/// step of either, comes back under any name.
#[test]
fn no_regeneration_writes_into_the_kotlin_modules() {
    let writers = regeneration_writers(&bx_actions(), &KOTLIN_TREE_MODULES);
    assert!(
        writers.is_empty(),
        "a regeneration writes into a Kotlin module whose build writes its trees \
         (docs/adr/0097, the amendment of 2026-12-17):\n  {}",
        writers.join("\n  ")
    );
}

/// Each tree a Kotlin module's build writes is declared as a build output
/// (`committed = false`), every root of it lies in that module, git ignores
/// what it writes there, and every tree with a root in one of the modules is
/// one that module's build writes. Turns red if a manifest named by a module
/// loses `committed = false`, if a module names a tree no manifest declares or
/// whose root lies outside it, if a manifest gains a root in a module that does
/// not name it, or if a `.gitignore` line for the roots goes.
#[test]
fn every_tree_a_kotlin_module_builds_is_a_build_output_of_it() {
    let root = common::repository::root();
    let manifests = trees(&root).expect("the tree manifests read");
    let mut problems: Vec<String> = Vec::new();
    let mut written: BTreeSet<String> = BTreeSet::new();
    for module in KOTLIN_TREE_MODULES {
        let inside = format!("{module}/");
        for name in kotlin_module_trees(module) {
            let Some(manifest) = manifests.iter().find(|manifest| manifest.tree.name == name)
            else {
                problems.push(format!(
                    "{module} names the tree {name}, which tools/codegen/trees does not declare"
                ));
                continue;
            };
            let head = &manifest.tree;
            if head.committed {
                problems.push(format!(
                    "the tree {name} is written by the build of {module} and does not say \
                     `committed = false`"
                ));
            }
            for tree_root in &head.roots {
                if !tree_root.starts_with(&inside) {
                    problems.push(format!(
                        "the tree {name} has the root {tree_root}, outside {module}, whose build \
                         writes it"
                    ));
                    continue;
                }
                let probe = format!("{}/AMachineSm.kt", tree_root.replace('*', "a_machine"));
                let ignored = Command::new("git")
                    .args(["check-ignore", "-q", "--no-index", probe.as_str()])
                    .current_dir(&root)
                    .status()
                    .expect("run git check-ignore")
                    .success();
                if !ignored {
                    problems.push(format!(
                        "git does not ignore {probe}, so a file the build of {module} writes \
                         could be committed"
                    ));
                }
            }
            written.insert(name);
        }
    }
    for manifest in &manifests {
        let head = &manifest.tree;
        let in_a_module = head.roots.iter().any(|tree_root| {
            KOTLIN_TREE_MODULES
                .iter()
                .any(|module| may_overlap(tree_root, module))
        });
        if in_a_module && !written.contains(&head.name) {
            problems.push(format!(
                "the tree {} has a root in a Kotlin module whose build writes its trees, and \
                 no module names it in `extra[\"sceTrees\"]`",
                head.name
            ));
        }
    }
    assert!(
        written.len() >= 4,
        "only {} tree(s) were read out of the build files of {KOTLIN_TREE_MODULES:?} — the \
         reading is broken, not the modules",
        written.len()
    );
    assert!(
        problems.is_empty(),
        "the Kotlin modules' trees are not the build outputs their builds write \
         (docs/adr/0097, the amendment of 2026-12-17):\n  {}",
        problems.join("\n  ")
    );
}
