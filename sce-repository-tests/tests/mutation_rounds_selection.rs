// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The `mutation-rounds` gate runs a round for the casefiles a change reaches,
// and for no others.
//
// `mutation-cases` asks the cheap half of the mutation question — does every
// case still find an unambiguous anchor. It says in its own header that it
// answers no more than that: it does not build and does not run a test, so a
// case whose mutated tree stopped COMPILING, or one the suite no longer turns
// red for, reads as present and proves nothing. `mutation-rounds` is the
// other half, and the thing that makes it affordable on a push is that it
// runs a round only where a declared target actually moved.
//
// That selection is the whole gate. Get it wrong in one direction and pushes
// grow an hour; wrong in the other and the gate reports green for having run
// nothing — the failure mode the corpus already produced once, when
// `parallel_microstep_owns_exit_and_entry.cases` sat in the debt registry as
// CAUGHT 1/1 while it was in fact INCONCLUSIVE.
//
// So the selection is asserted here rather than the rounds. `SCE_MUTATION_
// ROUNDS_DRY_RUN=1` stops the gate once it has chosen, which is what makes
// the choosing observable in milliseconds instead of an hour. The rounds
// themselves belong to `scripts/mutate`, and `mutation_case_liveness.rs`
// covers that half.
//
// The change sets below are written into a temp file, never into the
// repository: what the gate reads is a list of paths, and a test that had to
// touch those paths to be selected would be editing the tree it is judging.
//
// Two of these run the lane's own shell rather than the gate — see
// `the_lane_configures_a_cmake_tree_when_the_selection_needs_one` and
// `the_lane_prepares_the_tree_the_rounds_judge`. The gate answering correctly
// is only half of the property, and the half that was already true when the
// lane had been wrong for 34 commits.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use tempfile::tempdir;

use common::gate_selectors::gate_shell;
use sce_repository_tests as common;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent directory")
        .to_path_buf()
}

/// The Containerfile of the image `mutation-rounds` runs in (its registry entry's
/// `container`, ADR 0145).
const HOST_IMAGE: &str = "tools/ci-images/host/Containerfile";

/// What the gate reads, and so what every copy of the tree it runs in carries:
/// the harness and the gate, the corpus, the workflow whose ceiling the gate
/// sizes each job against (`scripts/lib/mutation_rounds_cost.sh`), and the
/// release pin. A casefile that sources `scripts/lib/queue_sanitizer.sh` reads
/// `rust-toolchain.toml` through `scripts/lib/rust_toolchains.sh` while it is
/// only being declared, so a copy without the pin cannot declare the corpus.
const GATE_TREE: [&str; 4] = [
    "scripts",
    "sce-build/tests/mutations",
    ".github/workflows/mutation-rounds.yml",
    "rust-toolchain.toml",
];

/// A copy of the harness, the gate and the corpus under a fresh git index.
///
/// A copy rather than the checkout itself: the gate enumerates its corpus with
/// `git ls-files`, so the tree it runs in has to be a repository, and the one
/// thing this fixture must not have is the `build/` the real checkout carries.
/// It is also a tree that is not a cargo workspace, which is the state the
/// harness's oracle resolution has to answer "no paths" in rather than refuse.
fn gate_fixture() -> tempfile::TempDir {
    let dir = tempdir().expect("tempdir");
    for entry in GATE_TREE {
        let dest = dir.path().join(entry);
        fs::create_dir_all(dest.parent().expect("a parent")).expect("create the fixture tree");
        copy_tree(&repo_root().join(entry), &dest);
    }
    for args in [vec!["init", "-q"], vec!["add", "-A"]] {
        let out = Command::new("git")
            .args(&args)
            .current_dir(dir.path())
            .output()
            .expect("prepare the fixture index");
        assert!(out.status.success(), "git {args:?} failed in the fixture");
    }
    assert!(
        !dir.path().join("build/CMakeCache.txt").exists(),
        "this tree was supposed to be the one without a CMake cache"
    );
    dir
}

/// Run the gate in dry-run mode over a change set from a tree that has no
/// configured CMake build, and return what it chose.
///
/// The workflow's runner is such a tree: it asks this dry run which casefiles
/// a push reaches and configures CMake only when one of them says it needs
/// it. So the answer has to be available *before* the tree exists, and the
/// only way to assert that is to ask from somewhere the tree does not.
fn selection_without_a_cmake_tree(changed: &[&str]) -> (bool, BTreeMap<String, String>, String) {
    let dir = gate_fixture();
    let changed_file = dir.path().join("changed.txt");
    fs::write(&changed_file, changed.join("\n") + "\n").expect("write change set");

    let out = gate_shell()
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(dir.path())
        .env("SCE_GATE_CHANGED_FILE", &changed_file)
        .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
        .output()
        .expect("run the gate");
    (
        out.status.success(),
        report(&String::from_utf8_lossy(&out.stdout)),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// Parse the gate's dry-run report: one line per selected casefile, its runner
/// in the second column.
///
/// The runner shares the line because the caller has to act on it before the
/// rounds — the workflow installs CMake and configures a tree only when the
/// selection contains a ctest round — and the one alternative to reading it
/// here is deriving it a second time somewhere else. That second derivation
/// existed in the lane's shell and was wrong on every push that needed it.
///
/// Split rather than tolerated: a line without the column is a report this
/// test cannot answer for, and accepting it would make every assertion below
/// hold vacuously the day the column is dropped.
fn report(stdout: &str) -> BTreeMap<String, String> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut columns = line.split('\t');
            let (casefile, runner, shards) = (columns.next(), columns.next(), columns.next());
            let (Some(casefile), Some(runner), Some(shards)) = (casefile, runner, shards) else {
                panic!(
                    "⚠ every dry-run line must be `casefile<TAB>runner<TAB>shards`; the \
                     workflow reads the second column to decide whether to configure a \
                     CMake tree and the third to decide how many jobs the casefile is \
                     worth. Got: {line:?}"
                )
            };
            // A shard count is what stops a round reaching the lane's ceiling,
            // so it has to be a number a job can be expanded from. Zero is the
            // dangerous spelling: a casefile of no jobs is in no
            // matrix, and a casefile that quietly stops being run is the
            // absent verdict this whole lane exists to end.
            let count: usize = shards.parse().unwrap_or_else(|_| {
                panic!("⚠ the shard column of {casefile:?} is not a number: {shards:?}")
            });
            assert!(
                count >= 1,
                "⚠ {casefile} is worth {count} job(s), so the matrix would expand it \
                 into nothing and the lane would report green having run no round on it"
            );
            (casefile.to_string(), runner.to_string())
        })
        .collect()
}

/// Run the gate in dry-run mode over a change set, and return what it chose.
///
/// `SCE_GATE_CHANGED_FILE` is the same channel `scripts/gate` fills from
/// `--changed-from`, so this drives the gate through the interface the push
/// hook uses rather than through one built for the test.
fn selection_for(changed: &[&str]) -> (bool, BTreeMap<String, String>, String) {
    let dir = tempdir().expect("tempdir");
    let changed_file = dir.path().join("changed.txt");
    fs::write(&changed_file, changed.join("\n") + "\n").expect("write change set");

    // Every selector the gate reads is cleared by `gate_shell`, so what
    // follows is this scenario's whole input rather than its input plus
    // whatever the caller's environment happened to hold.
    let out = gate_shell()
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(repo_root())
        .env("SCE_GATE_CHANGED_FILE", &changed_file)
        .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
        .output()
        .expect("run the gate");

    (
        out.status.success(),
        report(&String::from_utf8_lossy(&out.stdout)),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// What `scripts/mutate --declares` says about one casefile.
#[derive(Clone, Default)]
struct Declaration {
    runner: Option<String>,
    suite: Option<String>,
    /// Whether it declares how long one of its test binaries may run.
    bounded: bool,
    targets: Vec<String>,
    oracles: Vec<String>,
    needs: Vec<String>,
}

/// The declarations of `casefiles`, asked of the harness in ONE invocation.
///
/// The harness owns the casefile vocabulary, so this asks it rather than
/// matching the casefiles' text. What changed is how many times it is asked:
/// the helpers below used to start `scripts/mutate` once per question, and the
/// tests that sweep the corpus ask hundreds, each start costing about half a
/// second. That arithmetic, repeated by every test in this file and by the gate
/// each of them runs, is what carried this binary's unmutated baseline to 297
/// of the 300 seconds `scripts/mutate` allows it.
///
/// Given several casefiles the harness introduces each block with a
/// `casefile<TAB>path` line; given exactly one it prints no such line, as it
/// always has. Output before the first header, when there should be one, is a
/// protocol break and refuses rather than being attributed to the wrong file.
fn declarations_of(casefiles: &[String]) -> BTreeMap<String, Declaration> {
    let out = Command::new("scripts/mutate")
        .arg("--declares")
        .args(casefiles)
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --declares");
    assert!(
        out.status.success(),
        "`scripts/mutate --declares` over {} casefile(s) failed:\n{}",
        casefiles.len(),
        String::from_utf8_lossy(&out.stderr)
    );
    let mut found: BTreeMap<String, Declaration> = BTreeMap::new();
    let mut current: Option<String> = match casefiles {
        [only] => Some(only.clone()),
        _ => None,
    };
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let (key, value) = line.split_once('\t').unwrap_or((line, ""));
        if key == "casefile" {
            found.entry(value.to_string()).or_default();
            current = Some(value.to_string());
            continue;
        }
        let name = current.as_ref().unwrap_or_else(|| {
            panic!("`scripts/mutate --declares` printed `{line}` before naming a casefile")
        });
        let declaration = found.entry(name.clone()).or_default();
        match key {
            "runner" => declaration.runner = Some(value.to_string()),
            "suite" => declaration.suite = Some(value.to_string()),
            "timeout" => declaration.bounded = true,
            "target" => declaration.targets.push(value.to_string()),
            "oracle" => declaration.oracles.push(value.to_string()),
            "needs" => declaration.needs.push(value.to_string()),
            _ => {}
        }
    }
    found
}

/// The declaration of one casefile, out of a single batch call for the whole
/// tracked corpus that every test in this process shares.
///
/// A casefile that is not in the corpus is asked about on its own, as every
/// caller used to: nothing here depends on the answer for it being cached.
fn declaration(casefile: &str) -> Declaration {
    static CORPUS: OnceLock<BTreeMap<String, Declaration>> = OnceLock::new();
    let corpus = CORPUS.get_or_init(|| declarations_of(&casefiles()));
    match corpus.get(casefile) {
        Some(declaration) => declaration.clone(),
        None => declarations_of(&[casefile.to_string()])
            .remove(casefile)
            .unwrap_or_default(),
    }
}

/// Every tracked casefile, and the targets it declares, asked of the harness
/// that owns the casefile vocabulary.
fn declared_targets(casefile: &str) -> Vec<String> {
    declaration(casefile).targets
}

/// The oracles a casefile resolves: the test whose assertions produced its
/// verdicts, plus the casefile itself.
///
/// The other half of what retires a verdict. `declared_targets` above answers
/// "what does a case break"; this answers "what noticed" — and a change to the
/// noticing side invalidates the last verdict exactly as a change to the broken
/// side does. Asked of the harness rather than derived here, for the reason the
/// harness's own header gives: a second reader of the casefile vocabulary is a
/// copy, and the copy is what goes stale.
fn declared_oracles(casefile: &str) -> Vec<String> {
    declaration(casefile).oracles
}

/// Every path git tracks, for asking whether a declaration names a real file
/// rather than one somebody moved.
fn tracked_files() -> BTreeSet<String> {
    common::repository::paths_git_tracks(&[])
        .into_iter()
        .collect()
}

/// Copy a file or directory recursively, preserving the executable bit —
/// `scripts/gates/*.sh` and `scripts/mutate` are run, not read.
fn copy_tree(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).expect("create directory");
        for entry in fs::read_dir(from).expect("read directory") {
            let entry = entry.expect("dir entry");
            copy_tree(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        fs::copy(from, to).expect("copy file");
    }
}

/// The services a casefile says its round needs running, asked of the harness
/// that owns the vocabulary.
fn declared_needs(casefile: &str) -> Vec<String> {
    declaration(casefile).needs
}

/// Whether a casefile drives its round through ctest — the same line the
/// workflow reads to decide whether to configure CMake.
fn declares_ctest(casefile: &str) -> bool {
    declared_runner(casefile) == "ctest"
}

/// The runner a casefile declares, read from the harness that owns the
/// casefile vocabulary rather than by matching its text.
fn declared_runner(casefile: &str) -> String {
    declaration(casefile)
        .runner
        .unwrap_or_else(|| panic!("{casefile} declares no runner"))
}

/// The suite a casefile declares, in the harness's one line of it.
fn declared_suite(casefile: &str) -> String {
    declaration(casefile)
        .suite
        .unwrap_or_else(|| panic!("{casefile} declares no suite"))
}

fn casefiles() -> Vec<String> {
    common::repository::paths_git_tracks(&["sce-build/tests/mutations/*.cases"])
}

/// A change that touches no declared target selects nothing, and says so.
///
/// The important half is the exit status: choosing nothing is a legitimate
/// outcome on most pushes, so it has to be a pass. The other half is that it
/// is a pass which SAYS what it did — a gate silent about having run nothing
/// is indistinguishable from one that ran everything.
#[test]
fn a_change_touching_no_declared_target_selects_nothing() {
    let (ok, chosen, log) = selection_for(&["README.md", "docs/nothing/at/all.md"]);

    assert!(ok, "selecting nothing must pass; the gate said:\n{log}");
    assert!(
        chosen.is_empty(),
        "no declared target was touched, so no round is owed: {chosen:?}"
    );
    assert!(
        log.contains("0 of "),
        "⚠ the gate must report the count it chose, including zero. Silence \
         about having examined nothing is what lets a gate read as a pass it \
         never earned. Log was:\n{log}"
    );
}

/// A change that touches a declared target selects that casefile, and only
/// the casefiles that declare the touched path.
///
/// Driven off the corpus rather than a fixture: the property is about the
/// real declarations, and a fixture casefile would assert that the gate can
/// match a string the test itself wrote on both sides.
#[test]
fn a_change_to_a_declared_target_selects_exactly_its_casefiles() {
    let corpus = casefiles();
    assert!(
        corpus.len() >= 20,
        "the sweep found only {} casefile(s), so this test is not measuring \
         the corpus it claims to",
        corpus.len()
    );

    // A target declared by exactly one casefile makes the "and only" half
    // observable. Picking it by measurement rather than by name keeps the
    // test from going stale when a casefile is renamed.
    let mut owners: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for casefile in &corpus {
        for target in declared_targets(casefile) {
            owners.entry(target).or_default().push(casefile.clone());
        }
    }
    let (target, owner) = owners
        .iter()
        .find(|(target, files)| files.len() == 1 && !a_tree_is_made_of(target))
        .map(|(t, files)| (t.clone(), files[0].clone()))
        .expect("some declared target belongs to exactly one casefile");

    let (ok, chosen, log) = selection_for(&[&target]);

    assert!(ok, "the gate failed while choosing:\n{log}");
    assert_eq!(
        chosen.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([owner.clone()]),
        "⚠ touching `{target}` must select `{owner}` and nothing else. Selecting \
         more turns every push into a mutation sweep; selecting less leaves the \
         case that guards `{target}` unverified on the one push that could have \
         broken it."
    );
}

/// The tree a `<tree>:<path>` target names, when it is one: a tree manifest
/// under `tools/codegen/trees` (docs/adr/0097, answer 7).
fn tree_of_target(target: &str) -> Option<&str> {
    let (tree, path) = target.split_once(':')?;
    let named = !path.is_empty()
        && !tree.is_empty()
        && tree
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    (named
        && repo_root()
            .join(format!("tools/codegen/trees/{tree}.toml"))
            .is_file())
    .then_some(tree)
}

/// Whether `path` is of what any tree is made of, so that a change to it
/// rightly selects every round that mutates a tree's output as well as the
/// rounds that name it: the generator outside its tests, the templates, the
/// standard library, the lockfile, and every statechart and deploy file. A
/// test that asks whether the selection is exact asks it of another path.
fn a_tree_is_made_of(path: &str) -> bool {
    (path.starts_with("sce-build/") && !path.starts_with("sce-build/tests/"))
        || path.starts_with("stdlib/")
        || path.starts_with("tools/codegen/templates/")
        || path == "Cargo.lock"
        || path.ends_with(".scxml")
        || path.ends_with("deploy.yaml")
}

/// Whether a casefile mutates a file of a tree the checkout does not commit.
fn declares_a_tree_target(casefile: &str) -> bool {
    declared_targets(casefile)
        .iter()
        .any(|target| tree_of_target(target).is_some())
}

/// A file of a tree the checkout does not commit is in no change set, so a
/// casefile that mutates one (`<tree>:<path>`) is reached by a change to what
/// the tree is made of: its manifest here, and nothing that is not.
///
/// While the tree was committed, the change that moved its file put the file
/// in the change set. Without this, a casefile whose every target is such a
/// file would never be selected again, which is a verdict nothing re-proves.
#[test]
fn a_change_to_what_a_tree_is_made_of_selects_the_rounds_that_mutate_its_output() {
    let corpus = casefiles();
    let manifest = "tools/codegen/trees/rust-integration.toml";
    let tree_rounds: BTreeSet<String> = corpus
        .iter()
        .filter(|casefile| {
            declared_targets(casefile)
                .iter()
                .any(|target| tree_of_target(target) == Some("rust-integration"))
        })
        .cloned()
        .collect();
    assert!(
        !tree_rounds.is_empty(),
        "no casefile mutates a file of `rust-integration`, so this test asserts nothing"
    );
    let named_by_path: BTreeSet<String> = corpus
        .iter()
        .filter(|casefile| {
            declared_targets(casefile)
                .into_iter()
                .chain(declared_oracles(casefile))
                .any(|path| path == manifest)
        })
        .cloned()
        .collect();

    // Beside a path that moves no tree and sorts ahead of the manifest: a tree is
    // asked about once, and the answer has to be about the whole change set.
    let (ok, chosen, log) = selection_for(&["docs/nothing/at/all.md", manifest]);
    assert!(ok, "the gate failed while choosing:\n{log}");
    let chosen: BTreeSet<String> = chosen.keys().cloned().collect();
    let expected: BTreeSet<String> = tree_rounds.union(&named_by_path).cloned().collect();
    assert_eq!(
        chosen, expected,
        "⚠ a change to `{manifest}` must select every casefile that mutates a file of \
         the tree, and only those and the ones that name the manifest itself.\n{log}"
    );

    let (ok, chosen, log) = selection_for(&["docs/nothing/at/all.md"]);
    assert!(ok, "the gate failed while choosing:\n{log}");
    assert!(
        chosen
            .keys()
            .all(|casefile| !tree_rounds.contains(casefile)),
        "⚠ a change to nothing a tree is made of selected a round that mutates its \
         output: {chosen:?}\n{log}"
    );
}

/// A dry run answers even when what it selects would need a CMake tree.
///
/// This is the case the workflow asks about and the one the gate used to
/// refuse: the "no configured tree" precondition ran ahead of the dry-run
/// exit, so selecting a ctest casefile — the answer that means *build one* —
/// exited 3 before printing it. Measured on the first push to touch a C11
/// template: the selection step went red for having been asked.
///
/// Driven from the real ctest casefiles' declared targets rather than a
/// written path, so a corpus that stops declaring one fails here instead of
/// passing against a shape nothing has.
///
/// ONE RUN FOR ALL OF THEM, AND THE ANSWER CHECKED EXACTLY. This used to run the
/// gate once per ctest casefile, 47 of them, in a fresh copy of the tree each
/// time, and that loop alone was 1,924 of the 3,285 seconds this binary takes
/// serially — the reason its unmutated baseline sat at 257 to 297 of the 300
/// seconds `scripts/mutate` allows, and so the reason the mutation round for
/// this very file crossed the cap on 2026-10-01. A run per casefile bought
/// nothing the one run does not: the property is that the dry run answers
/// without a tree and says `ctest` for a ctest round, and the change set here
/// holds every ctest casefile's first target at once.
///
/// What a run per casefile did guard — that the gate chooses a casefile for
/// ITS target, and not by accident of another path in the change set — is held
/// by comparing the whole answer to the one the declarations imply. The
/// expected set is the casefiles with a declared target or oracle among the
/// touched paths, worked out from the same `--declares` answers the gate reads,
/// and the chosen set has to equal it: a casefile the gate failed to match is
/// missing from it, and one it matched wrongly is extra, whichever other path
/// in the change set happened to reach it.
#[test]
fn a_dry_run_answers_for_a_casefile_that_would_need_a_cmake_tree() {
    let corpus = casefiles();
    let ctest_casefiles: Vec<String> = corpus
        .iter()
        .filter(|casefile| declares_ctest(casefile))
        .cloned()
        .collect();
    assert!(
        !ctest_casefiles.is_empty(),
        "the corpus declares no ctest casefile, so this test asserts nothing"
    );

    let touched: BTreeSet<String> = ctest_casefiles
        .iter()
        .map(|casefile| {
            declared_targets(casefile)
                .first()
                .cloned()
                .unwrap_or_else(|| panic!("{casefile} declares no target"))
        })
        .collect();
    let changed: Vec<&str> = touched.iter().map(String::as_str).collect();
    let (ok, chosen, log) = selection_without_a_cmake_tree(&changed);
    assert!(
        ok,
        "the gate refused to *choose* for want of a tree it would only \
         need in order to *run*:\n{log}"
    );

    let expected: BTreeSet<String> = corpus
        .iter()
        .filter(|casefile| {
            declared_targets(casefile)
                .into_iter()
                .chain(declared_oracles(casefile))
                .any(|path| touched.contains(&path))
        })
        .cloned()
        .collect();
    // A casefile that mutates a tree the checkout does not commit is reached
    // by a change to what the tree is made of, which these paths may be; that
    // rule is held by its own test, so such a casefile is set aside here.
    let chosen_by_path: BTreeSet<String> = chosen
        .keys()
        .filter(|casefile| expected.contains(*casefile) || !declares_a_tree_target(casefile))
        .cloned()
        .collect();
    assert_eq!(
        chosen_by_path, expected,
        "⚠ the casefiles chosen for the first target of every ctest casefile must \
         be exactly the ones whose declarations name one of those paths. Missing \
         means the gate failed to match a casefile to its own target; extra means \
         it matched one to a path it does not declare.\n{log}"
    );

    for casefile in &ctest_casefiles {
        assert_eq!(
            chosen.get(casefile).map(String::as_str),
            Some("ctest"),
            "⚠ {casefile}'s first target must select it AND report that its round \
             runs through ctest. Selecting it without saying so leaves the lane to \
             work the runner out for itself, which is the derivation that was \
             wrong for 34 commits. Chose: {chosen:?}\n{log}"
        );
    }
    for (casefile, runner) in &chosen {
        assert_eq!(
            runner,
            &declared_runner(casefile),
            "⚠ the runner the dry run reports for {casefile} must be the one it declares"
        );
    }
}

/// The indentation width of a line, in characters.
fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The `run: |` body of the workflow step carrying the given `id:`, dedented
/// so it can be executed the way the runner executes it.
///
/// Lifted rather than restated: a test that carried its own copy of the
/// lane's shell would keep passing while the lane it describes went wrong,
/// which is the exact failure this file now exists to prevent.
fn run_body(workflow: &str, step_id: &str) -> String {
    let lines: Vec<&str> = workflow.lines().collect();
    let id_at = lines
        .iter()
        .position(|line| line.trim() == format!("id: {step_id}"))
        .unwrap_or_else(|| panic!("the workflow has no step with `id: {step_id}`"));
    let run_at = lines[id_at..]
        .iter()
        .position(|line| line.trim() == "run: |")
        .map(|offset| id_at + offset)
        .unwrap_or_else(|| panic!("step `{step_id}` has no `run: |` block"));

    let outer = indent_of(lines[run_at]);
    let body: Vec<&str> = lines[run_at + 1..]
        .iter()
        .take_while(|line| line.trim().is_empty() || indent_of(line) > outer)
        .copied()
        .collect();
    let pad = body
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent_of(line))
        .min()
        .expect("the block is not empty");
    body.iter()
        .map(|line| line.get(pad..).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The `if:` condition of the workflow step carrying the given `name:`.
fn step_condition(workflow: &str, step_name: &str) -> String {
    let lines: Vec<&str> = workflow.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim() == format!("- name: {step_name}"))
        .unwrap_or_else(|| panic!("the workflow has no step named {step_name:?}"));
    lines[at + 1..]
        .iter()
        .take_while(|line| !line.trim().starts_with("- name:"))
        .find_map(|line| line.trim().strip_prefix("if: "))
        .unwrap_or_else(|| panic!("step {step_name:?} declares no `if:` condition"))
        .to_string()
}

/// The steps of the workflow that run a round: each step whose `run:` is one
/// `scripts/gate <slug>`, as `(its `if:` condition, the slug)`.
fn round_steps(workflow: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = workflow.lines().collect();
    let mut steps = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if !line.trim().starts_with("- name: ") {
            continue;
        }
        let body: Vec<&str> = lines[at + 1..]
            .iter()
            .take_while(|l| !l.trim().starts_with("- name:"))
            .copied()
            .collect();
        let Some(slug) = body
            .iter()
            .find_map(|l| l.trim().strip_prefix("run: scripts/gate "))
        else {
            continue;
        };
        let condition = body
            .iter()
            .find_map(|l| l.trim().strip_prefix("if: "))
            .unwrap_or("")
            .to_string();
        steps.push((condition, slug.trim().to_string()));
    }
    steps
}

/// Whether a round step's `if:` admits a job whose matrix entry names
/// `runner`. The conditions this lane writes are one comparison of
/// `matrix.runner` with a quoted runner; any other shape is refused, so a
/// condition this reading cannot evaluate is not read as one that admits.
fn admits(condition: &str, runner: &str) -> bool {
    let condition = condition.trim();
    if let Some(value) = condition.strip_prefix("matrix.runner == ") {
        return value.trim_matches('\'') == runner;
    }
    if let Some(value) = condition.strip_prefix("matrix.runner != ") {
        return value.trim_matches('\'') != runner;
    }
    panic!(
        "⚠ a round step is conditioned on `{condition}`, which is not one comparison of \
         `matrix.runner`: the route from a runner to its gate is no longer readable here"
    );
}

/// The Containerfile a gate's registry entry names as its image, or nothing.
fn gate_image(slug: &str) -> Option<String> {
    let entry = fs::read_to_string(repo_root().join(format!("tools/git-hooks/gates/{slug}.py")))
        .unwrap_or_else(|e| panic!("read the registry entry of {slug}: {e}"));
    entry.lines().find_map(|l| {
        let value = l.trim().strip_prefix("\"container\":")?;
        Some(
            value
                .trim()
                .trim_end_matches(',')
                .trim_matches('"')
                .to_string(),
        )
    })
}

/// Every runner the corpus declares is routed to a gate in the image that
/// holds its toolchain.
///
/// A rounds job runs casefiles of one runner, and what a round needs is its
/// runner's toolchain. Until ADR 0145 the job installed it by CONDITION —
/// `matrix.runner == 'ctest'` built a CMake tree, `'go'` set up Go — and the
/// shape of the defect this repository paid for twice was a lane that did not
/// install what a round needed: `baseline is not green`, a true sentence about a
/// missing tool phrased as a defect in the tree. The rev-pinned validator cost
/// two casefiles their rounds that way (2026-08-25).
///
/// Now no step installs anything: each round runs in its gate's image, a
/// Swift round in the swift image (`mutation-swift`) and every other in
/// the host image (`mutation-rounds`). So the question this asks is the route:
/// every runner the corpus declares, read through `scripts/mutate --declares`,
/// is admitted by exactly one round step, and the gate that step runs is in the
/// image of that runner's family. Add a casefile in a new language and this
/// still has to hold, which is the moment to decide which image runs it.
#[test]
fn every_runner_the_corpus_declares_is_provisioned_in_the_rounds_job() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");

    let corpus = casefiles();
    assert!(
        corpus.len() >= 5,
        "⚠ the corpus reports {} casefile(s); this test derives its answer from \
         them, and an empty sweep would pass by having nothing to check",
        corpus.len()
    );

    let runners: BTreeSet<String> = corpus.iter().map(|c| declared_runner(c)).collect();
    assert!(
        runners.len() >= 5,
        "⚠ the corpus declares {} runner(s): {runners:?}. Six are expected — \
         cargo, ctest, go, gradle, pytest and swift — and a smaller set means \
         either a runner was dropped or this derivation stopped reading them, \
         which would make the sweep below vacuous",
        runners.len()
    );
    assert!(
        runners.contains("swift"),
        "⚠ the corpus declares no `swift` runner, so the route to the swift image \
         is not measured here: {runners:?}"
    );

    let steps = round_steps(&workflow);
    assert!(
        steps.len() >= 2,
        "⚠ the workflow has {} round step(s); a round runs in the host image or \
         the swift image, one step each: {steps:?}",
        steps.len()
    );

    for runner in &runners {
        let routes: Vec<&(String, String)> = steps
            .iter()
            .filter(|(condition, _)| admits(condition, runner))
            .collect();
        assert_eq!(
            routes.len(),
            1,
            "⚠ a `{runner}` round is admitted by {} round step(s) of \
             .github/workflows/mutation-rounds.yml ({routes:?}); exactly one runs \
             it, or its job runs no round or two",
            routes.len()
        );
        let slug = &routes[0].1;
        let family = if runner == "swift" { "swift" } else { "host" };
        let wanted = format!("tools/ci-images/{family}/Containerfile");
        assert_eq!(
            gate_image(slug).as_deref(),
            Some(wanted.as_str()),
            "⚠ a `{runner}` round runs `scripts/gate {slug}`, whose image is not \
             {wanted}, the one that holds a `{runner}` round's toolchain. A round \
             whose toolchain its image lacks does not report a missing tool — it \
             reports the baseline it could not run, as though the tree were broken."
        );
    }
}

/// How many `mutation_case` declarations a casefile holds.
fn declared_case_count(casefile: &str) -> usize {
    fs::read_to_string(repo_root().join(casefile))
        .unwrap_or_else(|e| panic!("read {casefile}: {e}"))
        .lines()
        .filter(|line| line.starts_with("mutation_case "))
        .count()
}

/// The lane expands a casefile too large for one job into ALL of its slices.
///
/// `matrix_of` checks that a casefile's shards are the complete run 1..N, and
/// that check is worth nothing if it is only ever handed casefiles worth one
/// job — where 1..1 is satisfied by the single entry any expansion produces.
/// The precondition is therefore forced here rather than left to whichever
/// casefile a sibling test happens to select first: this one goes looking for
/// the casefile with the MOST cases and asserts, before anything else, that it
/// really is worth more than one job.
///
/// Without that, dropping the last slice from the expansion would be caught
/// only by the count check — for the wrong reason, and not at all on a
/// selection where the arithmetic happened to come out at one.
#[test]
fn a_casefile_too_large_for_one_job_is_expanded_into_all_of_them() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body(&workflow, "select");

    let largest = casefiles()
        .into_iter()
        .max_by_key(|casefile| declared_case_count(casefile))
        .expect("⚠ the corpus is empty");
    let cases = declared_case_count(&largest);

    // The change set that reaches it: its own first declared target.
    let targets = declared_targets(&largest);
    let target = targets
        .first()
        .unwrap_or_else(|| panic!("⚠ {largest} declares no target"));

    let (outputs, log) = lane_selection(&script, target);
    let matrix = matrix_of(&outputs, &log);

    let shards = matrix
        .iter()
        .filter(|(casefile, _)| casefile == &largest)
        .count();
    assert!(
        shards > 1,
        "⚠ the corpus's largest casefile — {largest}, {cases} case(s) — is \
         worth {shards} job(s), so the shard-coverage check in `matrix_of` \
         only ever sees the trivial run 1..1 and would pass over an expansion \
         that dropped a slice. Either the corpus shrank below the \
         cases-per-job in `scripts/gates/mutation-rounds.sh`, or the \
         arithmetic stopped dividing.\n{log}"
    );
}

/// A push's round holds a bounded number of jobs, and names what it left out.
///
/// The group lets one round run and one wait, and the round in flight is not
/// cancelled, so how long a push's round lasts is how long every later push goes
/// without a verdict. Measured 2026-10-03: a push whose range reached back to
/// the last verdict selected 147 of 203 casefiles, 207 jobs, about a day at
/// eight at a time, and forty consecutive push rounds on `main` ended
/// `cancelled` behind it. So a push runs at most `SCE_PUSH_ROUND_JOBS` jobs.
///
/// What it must not do is lose the rest. Every selected casefile is either in
/// the matrix or in `deferred`, which is what the annotation and the summary
/// are written from — a deferred casefile that nothing mentions is an absent
/// verdict that reads as green. And the cap is for a PUSH: a dispatch runs what
/// it is asked in a group no push waits behind, and a pull request has a group
/// of its own, so neither is cut.
///
/// The whole corpus is named explicitly to make a selection past the ceiling,
/// since the cap keys on the event and not on how the selection was reached.
/// The uncapped events are asked for a part of it (`a_part_of_the_corpus`).
#[test]
fn a_push_runs_a_bounded_number_of_jobs_and_names_what_it_left_out() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body(&workflow, "select");
    let env = step_env(&workflow, "Which casefiles does this change reach");
    let ceiling: usize = env
        .get("SCE_PUSH_ROUND_JOBS")
        .unwrap_or_else(|| {
            panic!(
                "⚠ the selection step sets no `SCE_PUSH_ROUND_JOBS`, so a push's round is \
                 bounded by nothing but what its range happened to reach"
            )
        })
        .trim_matches('\'')
        .parse()
        .expect("⚠ `SCE_PUSH_ROUND_JOBS` is a whole number of jobs");
    assert!(ceiling > 0, "⚠ a ceiling of zero is no ceiling");
    let ceiling_text = ceiling.to_string();
    let everything: BTreeSet<String> = casefiles().into_iter().collect();

    let push = [
        ("SCE_ROUND_EVENT", "push"),
        ("SCE_PUSH_ROUND_JOBS", ceiling_text.as_str()),
        ("SCE_MUTATION_ROUNDS", "all"),
    ];
    let (outputs, log) = lane_selection_with(&script, "", &push);
    let jobs = jobs_of(&outputs, &log);
    assert!(
        jobs.len() <= ceiling,
        "⚠ a push's round runs {} job(s), past its ceiling of {ceiling}:\n{log}",
        jobs.len()
    );
    let ran: BTreeSet<String> = jobs.into_iter().flat_map(|job| job.casefiles).collect();
    let deferred: BTreeSet<String> = outputs
        .get("deferred")
        .unwrap_or_else(|| panic!("⚠ the step recorded no `deferred` output:\n{log}"))
        .split(',')
        .filter(|casefile| !casefile.is_empty())
        .map(str::to_string)
        .collect();
    assert!(
        !deferred.is_empty(),
        "⚠ the whole corpus fits in {ceiling} job(s), so this test no longer forces a \
         selection past the ceiling and asserts nothing about it:\n{log}"
    );
    assert!(
        ran.is_disjoint(&deferred),
        "⚠ a casefile is both run and deferred:\n{log}"
    );
    assert_eq!(
        ran.union(&deferred).cloned().collect::<BTreeSet<_>>(),
        everything,
        "⚠ a selected casefile is neither in the matrix nor named as deferred — an absent \
         verdict that reads as green:\n{log}"
    );
    assert!(
        log.contains("deferred:"),
        "⚠ the step does not say in its log which casefiles it left out:\n{log}"
    );

    let part = a_part_of_the_corpus();
    for event in ["workflow_dispatch", "pull_request"] {
        let uncapped = [
            ("SCE_ROUND_EVENT", event),
            ("SCE_PUSH_ROUND_JOBS", ceiling_text.as_str()),
            ("SCE_MUTATION_ROUNDS", part.as_str()),
        ];
        let (outputs, log) = lane_selection_with(&script, "", &uncapped);
        assert_eq!(
            outputs.get("deferred").map(String::as_str),
            Some(""),
            "⚠ a `{event}` run is capped, and nothing else would run what it left out:\n{log}"
        );
        assert!(
            jobs_of(&outputs, &log).len() > ceiling,
            "⚠ a `{event}` run holds no more than a push's {ceiling} job(s):\n{log}"
        );
    }
}

/// The lane says that its rounds judged nothing in a job that says nothing else, for every event:
/// a round that could not run is as red as one that found a mutant living.
///
/// Turns red if the step reads another count than the selection's or leaves a part out.
#[test]
fn a_job_of_its_own_says_that_the_rounds_judged_nothing() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    assert_eq!(
        step_env(&workflow, "Count the verdicts")["ASKED"],
        "${{ needs.select.outputs.count }}"
    );
    let job = workflow
        .split("\n  answered:\n")
        .nth(1)
        .expect("the job that counts the verdicts");
    let (job, _) = job.split_once("\n    steps:\n").expect("its steps");
    assert!(job.contains("needs: [select, rounds]"), "{job}");
    assert!(
        job.contains("!cancelled()") && !job.contains("github.event_name"),
        "⚠ the job is skipped where a round is red, or for some event:\n{job}"
    );

    let dir = gate_fixture();
    let root = dir.path();
    let script = run_body_named(&workflow, "Count the verdicts");
    fs::write(root.join("step.sh"), &script).expect("write the step script");
    let counted = |verdicts: [&str; 2]| {
        for (job, verdict) in verdicts.iter().enumerate() {
            let part = root.join(format!("tmp/parts/mutation-rounds-part-{job}"));
            fs::create_dir_all(&part).expect("create a job's part");
            let row = format!(
                "casefile\tverdict\tat\trun\tcommit\tminutes\tcases\topened\tshard\n\
                 {job}.cases\t{verdict}\t2026-12-28T00:00:00Z\t7\tc\t9\t1\tyes\t1/1\n"
            );
            fs::write(part.join("a.tsv"), row).expect("write a job's verdict");
        }
        let out = gate_shell()
            .args(["-e", "step.sh"])
            .current_dir(root)
            .env("ASKED", "2")
            .output()
            .expect("run the step");
        let said =
            [&out.stdout, &out.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        (out.status.code(), said.concat())
    };
    let (code, said) = counted(["red", "red"]);
    assert_eq!(code, Some(0), "both were judged:\n{said}");
    assert!(said.contains("2 of the 2 casefile(s)"), "{said}");
    let (code, said) = counted(["none", "none"]);
    assert_eq!(code, Some(1), "⚠ no round judged:\n{said}");
    assert!(said.contains("judged nothing::0 of the 2"), "{said}");
}

/// A casefile a night found red is asked about over the paths since it was green, by the gate's
/// own selection (docs/adr/0251, D5).
///
/// Turns red if the step asks over another range, reads the selection of another commit, or ends
/// green over a casefile that nothing it declares had moved for.
#[test]
fn a_night_asks_the_selection_why_no_push_found_a_red() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body_named(&workflow, "Ask why no push found what is red");
    let dir = gate_fixture();
    let root = dir.path();
    // The runner reads the entry of every gate, which this tree does not hold; the tests of the
    // selection's own step run it.
    write_shim(
        &root.join("scripts/gate"),
        "exec bash \"scripts/gates/$1.sh\"\n",
    );
    let corpus = casefiles();
    let (moved, target) = corpus
        .iter()
        .find_map(|casefile| {
            declared_targets(casefile)
                .into_iter()
                .find(|target| {
                    tree_of_target(target).is_none()
                        && !a_tree_is_made_of(target)
                        && !root.join(target).exists()
                })
                .map(|target| (casefile, target))
        })
        .expect("a casefile declares a target the fixture does not hold yet");
    let still = corpus
        .iter()
        .find(|casefile| {
            !declared_targets(casefile).contains(&target)
                && !declared_oracles(casefile).contains(&target)
        })
        .expect("a casefile of another target");

    fixture_git(root, &["commit", "-q", "-m", "green"]);
    let first = fixture_git(root, &["rev-parse", "HEAD"]);
    let held = root.join(&target);
    fs::create_dir_all(held.parent().expect("a parent")).expect("create the target's directory");
    fs::write(&held, "what turned it red\n").expect("write the target");
    fixture_git(root, &["add", "-A"]);
    fixture_git(root, &["commit", "-q", "-m", "red"]);
    let second = fixture_git(root, &["rev-parse", "HEAD"]);

    let asked = |unasked: &str| {
        fs::create_dir_all(root.join("tmp")).expect("create the directory");
        fs::write(root.join("tmp/unasked"), unasked).expect("write what is asked about");
        fs::write(root.join("step.sh"), &script).expect("write the step script");
        let out = gate_shell()
            .args(["-e", "step.sh"])
            .current_dir(root)
            .env("GITHUB_SHA", &second)
            .env("GITHUB_STEP_SUMMARY", root.join("summary.md"))
            .env("SCE_KEPT_RUNS_AT", format!("7,{second}"))
            .env("SCE_GATE_CONTAINER", HOST_IMAGE)
            .output()
            .expect("run the step");
        let said =
            [&out.stdout, &out.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned());
        (out.status.code(), said.concat())
    };
    let (code, said) = asked(&format!("{first}\t{moved}\n"));
    assert_eq!(code, Some(0), "⚠ a push owed it a round:\n{said}");
    assert!(said.contains(&format!("- {moved} (")), "{said}");
    for unasked in [
        format!("{first}\t{still}\n"),
        format!("{second}\t{moved}\n"),
    ] {
        let (code, said) = asked(&unasked);
        assert_eq!(code, Some(1), "⚠ nothing it declares moved:\n{said}");
        assert!(
            said.contains("what they read is not what they declare"),
            "{said}"
        );
    }
}

/// Run the workflow's selection step over a change set and return the outputs
/// it recorded, plus its combined log.
fn lane_selection(script: &str, changed: &str) -> (BTreeMap<String, String>, String) {
    lane_selection_with(script, changed, &[])
}

/// [`lane_selection`] with more of the step's `env:` supplied: the settings the
/// step reads that are not the change set, the event and the ceiling among them.
fn lane_selection_with(
    script: &str,
    changed: &str,
    extra_env: &[(&str, &str)],
) -> (BTreeMap<String, String>, String) {
    let (succeeded, outputs, log) = lane_selection_status(script, changed, extra_env);
    assert!(
        succeeded,
        "the lane's selection step failed for change set `{changed}`:\n{log}"
    );
    (outputs, log)
}

/// [`lane_selection_with`] for a run the step may refuse: whether it exited
/// zero, the outputs it recorded, and its combined log.
fn lane_selection_status(
    script: &str,
    changed: &str,
    extra_env: &[(&str, &str)],
) -> (bool, BTreeMap<String, String>, String) {
    let dir = tempdir().expect("tempdir");
    let changed_file = dir.path().join("changed.txt");
    fs::write(&changed_file, format!("{changed}\n")).expect("write change set");
    let step = dir.path().join("step.sh");
    fs::write(&step, script).expect("write the step script");
    let github_output = dir.path().join("github_output");
    fs::write(&github_output, "").expect("create the outputs file");
    let runner_temp = dir.path().join("runner_temp");
    fs::create_dir(&runner_temp).expect("create the runner temp directory");

    // `bash -e <file>` is how the runner invokes a `run:` block
    // (`shell: /usr/bin/bash -e {0}`), and the difference matters: a step
    // whose script only works when sourced by an interactive shell is not the
    // step CI runs.
    let out = gate_shell()
        .arg("-e")
        .arg(&step)
        .current_dir(repo_root())
        // The step-level `env:` of that job, supplied here because the test
        // executes the body rather than the YAML around it. What the job does
        // NOT set is cleared by `gate_shell`, which is the same list this step
        // would inherit on a real runner.
        .env("SCE_GATE_CHANGED_FILE", &changed_file)
        .env("GITHUB_OUTPUT", &github_output)
        .env("RUNNER_TEMP", &runner_temp)
        // The gate runs in the host image wherever it runs (ADR 0145), and
        // `scripts/gate` runs a gate where it is when SCE_GATE_CONTAINER names
        // the image it is in. The selection builds and installs nothing, so
        // this process stands in for that image, and the step's choosing is
        // what is measured, not a container's start.
        .env("SCE_GATE_CONTAINER", HOST_IMAGE)
        .envs(extra_env.iter().copied())
        .output()
        .expect("run the workflow's selection step");

    let log = format!(
        "--- stdout ---\n{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let recorded = fs::read_to_string(&github_output).expect("read the outputs file");
    let outputs = recorded
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    (out.status.success(), outputs, log)
}

/// The most jobs GitHub expands from one matrix. A larger one is not run at
/// all: the job that would carry it is never created, and the run ends
/// `failure` with every job it does have green.
const GITHUB_MATRIX_LIMIT: usize = 256;

/// Every fifth casefile, by name: more jobs than a push's ceiling, and fewer
/// than the matrix limit the whole corpus is refused for.
fn a_part_of_the_corpus() -> String {
    let part: Vec<String> = casefiles().into_iter().step_by(5).collect();
    part.join(",")
}

/// A night judges what waited longest, inside its minutes and inside what GitHub
/// expands from one matrix (docs/adr/0251, D3).
///
/// The clock used to start the whole corpus in one run. GitHub expands at most
/// [`GITHUB_MATRIX_LIMIT`] jobs from one matrix, and by 2026-10-18 the corpus
/// was 401 casefiles in 513 jobs, so from 2026-09-20 every run of the clock ended
/// `failure` with the selection job green and no round job created. A seventh of
/// the corpus a day was then more than a day of the shared runners.
///
/// So this drives the selection step as the clock does, over the page of nothing
/// and over one that says of a single casefile that it waited longest. How a night
/// chooses over many nights is `a_night_judges_what_waited_longest`'s. What the
/// step must not do is let a matrix past the limit through to the runner: the
/// whole corpus asked for by name is refused, with the reason in the log.
#[test]
fn a_night_is_the_step_with_a_page_and_minutes() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body(&workflow, "select");

    let cron = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("- cron: "))
        .unwrap_or_else(|| panic!("⚠ the workflow carries no `cron:` entry, so there is no night"))
        .trim_matches('\'');
    let fields: Vec<&str> = cron.split_whitespace().collect();
    assert_eq!(
        fields.get(2..),
        Some(&["*", "*", "*"][..]),
        "⚠ the cron `{cron}` does not fire every day, so a night is not one"
    );

    let dir = tempdir().expect("tempdir");
    let page = dir.path().join("page.tsv");
    let night = |rows: &str| {
        let header = "casefile\tverdict\tat\trun\tcommit\tminutes\tcases\topened\tshard\n";
        fs::write(&page, format!("{header}{rows}")).expect("write the page");
        let page = page.to_str().expect("a path in UTF-8");
        let asked = [
            ("SCE_ROUND_EVENT", "schedule"),
            ("SCE_MUTATION_ROUNDS", "all"),
            ("SCE_NIGHT", "true"),
            ("SCE_NIGHT_PAGE", page),
        ];
        let (outputs, log) = lane_selection_with(&script, "", &asked);
        assert_eq!(
            outputs.get("night").map(String::as_str),
            Some("true"),
            "⚠ the step does not say that this is a night, so nothing makes its page:\n{log}"
        );
        (jobs_of(&outputs, &log), log)
    };

    // What the step says it planned: that it is what the casefiles took is held where the pages
    // are made up. A night is half of a day at the 1.9 jobs a run of this lane was given at once.
    let (jobs, log) = night("");
    let (planned, given) = log
        .lines()
        .find_map(|line| {
            let (_, minutes) = line.split_once(&format!(" in {} job(s), ", jobs.len()))?;
            minutes.split_once(" minutes: ")?.0.split_once(" of ")
        })
        .unwrap_or_else(|| panic!("⚠ the step does not say what the night plans:\n{log}"));
    let planned: usize = planned.parse().expect("⚠ a number of minutes");
    let given: usize = given.parse().expect("⚠ a number of minutes");
    assert!(
        planned <= given && planned > given / 2,
        "⚠ a night of {given} minutes plans {planned}:\n{log}"
    );
    assert_eq!(given, 12 * 60 * 19 / 10, "⚠ a night is not twelve hours");
    assert!(
        jobs.len() <= GITHUB_MATRIX_LIMIT,
        "⚠ {} jobs:\n{log}",
        jobs.len()
    );

    // The last by name, which a night that did not read its page would leave out.
    let corpus = casefiles();
    let waited = corpus.last().expect("⚠ the corpus is empty");
    let rows: String = corpus
        .iter()
        .map(|casefile| {
            let day = if casefile == waited { "01" } else { "02" };
            format!("{casefile}\tgreen\t2026-12-{day}T00:00:00Z\t1\tcafe\t0\t0\tno\t-\n")
        })
        .collect();
    let (jobs, log) = night(&rows);
    assert!(
        jobs.iter().any(|job| job.casefiles.contains(waited)),
        "⚠ the night leaves out `{waited}`, which waited longest:\n{log}"
    );

    // Everything by name is a matrix GitHub would not expand, and says so here.
    let (succeeded, outputs, log) = lane_selection_status(
        &script,
        "",
        &[
            ("SCE_ROUND_EVENT", "workflow_dispatch"),
            ("SCE_MUTATION_ROUNDS", "all"),
        ],
    );
    assert!(
        !succeeded && log.contains(&format!("at most {GITHUB_MATRIX_LIMIT}")),
        "⚠ the whole corpus was handed to the runner as one matrix past the limit:\n{log}"
    );
    assert!(
        !outputs.contains_key("matrix"),
        "⚠ the refused selection still recorded a matrix for the rounds job:\n{log}"
    );
}

/// What the gate says of every casefile, a line's columns each.
fn columns_of_the_corpus() -> Vec<Vec<String>> {
    let out = gate_shell()
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(repo_root())
        .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
        .env("SCE_MUTATION_ROUNDS", "all")
        .output()
        .expect("run the gate");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect()
}

/// The lane configures a CMake tree exactly when the selection needs one.
///
/// Every other test in this file asks the gate. This one asks the *lane*, and
/// that distinction is the finding it records rather than a stylistic one.
///
/// The gate was never wrong here: it reads every casefile's runner in order to
/// refuse a ctest round without a configured tree. What was wrong was the
/// lane's own second derivation of that same fact,
///
/// ```text
/// scripts/mutate --declares "$casefile" | grep -qx "runner<TAB>ctest"
/// ```
///
/// which under `set -o pipefail` reports the pipeline's last failing member:
/// `grep -q` leaves at the first match, the writer takes SIGPIPE, and the
/// status is 141. Measured 20/20 on this repository — deterministic, not a
/// race. So the lane answered "no tree needed" precisely when one was, skipped
/// its configure step, and the rounds refused for the want of the tree the
/// step had just declined to build. `ai_loop_history_cpp`,
/// `c11_datamodel_reader` and the three `parallel_*` casefiles went 34 commits
/// without one CI round because of it — including
/// `parallel_microstep_owns_exit_and_entry`, the case whose silent
/// INCONCLUSIVE is the reason this gate was written.
///
/// The oracle asks `scripts/mutate --declares`, which is where a runner is
/// declared. Asking the gate would be asking the thing under test to grade
/// itself.
#[test]
fn the_lane_configures_a_cmake_tree_when_the_selection_needs_one() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body(&workflow, "select");

    assert!(
        script.contains("scripts/gate mutation-rounds"),
        "⚠ the selection step no longer runs the gate, so this test would be \
         asserting over a script that decides nothing:\n{script}"
    );
    assert!(
        !script.contains("${{"),
        "⚠ the selection step now interpolates a workflow expression, which \
         bash sees literally — this test would be running a different string \
         than CI does. Move the expression into the step's `env:`:\n{script}"
    );
    assert_eq!(
        step_condition(&workflow, "Cache CMake Build").trim(),
        "matrix.runner == 'ctest'",
        "⚠ the step that restores the tree a ctest round's gate configures must \
         key off the runner the selection step recorded for THIS casefile. A \
         verdict nothing reads is the same silence as no verdict at all, and a \
         lane-wide answer would make every cargo casefile in a mixed selection \
         pay for a tree it never opens."
    );
    assert_eq!(
        run_body_named(&workflow, "Run the round").trim(),
        "scripts/gate mutation-rounds",
        "⚠ the round must be the gate, not a recipe restated in the lane."
    );
    // Every round step, one per image, hands its gate the casefile.
    let named = workflow
        .lines()
        .filter(|l| l.trim() == "SCE_MUTATION_ROUNDS: ${{ matrix.casefile }}")
        .count();
    let rounds = round_steps(&workflow).len();
    assert!(
        rounds >= 2 && named == rounds,
        "⚠ the round must run the casefile the matrix named, through the gate's \
         own subset channel, in each of the {rounds} round step(s); {named} of them \
         do. Any second derivation here is the shape of defect that had this lane \
         answering for a different set than it selected."
    );

    // Which runner each casefile drives its round through, from the
    // declaration rather than from the gate.
    let corpus = casefiles();
    let mut ctest_target = None;
    let mut cargo_target = None;
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for casefile in &corpus {
        for target in declared_targets(casefile) {
            owners.entry(target).or_default().push(casefile.clone());
        }
    }
    for (target, casefiles) in &owners {
        if casefiles.iter().any(|casefile| declares_ctest(casefile)) {
            ctest_target.get_or_insert_with(|| target.clone());
        } else {
            cargo_target.get_or_insert_with(|| target.clone());
        }
    }
    let ctest_target = ctest_target.expect(
        "the corpus declares no ctest casefile, so this test cannot observe the \
         answer it exists to assert",
    );
    let cargo_target = cargo_target
        .expect("the corpus declares no cargo-only target, so the negative half is vacuous");

    let (chose_ctest, ctest_log) = lane_selection(&script, &ctest_target);
    let ctest_matrix = matrix_of(&chose_ctest, &ctest_log);
    assert!(
        ctest_matrix.iter().any(|(_, runner)| runner == "ctest"),
        "⚠ touching `{ctest_target}` selects a casefile whose round runs through \
         ctest, so its job must configure a CMake tree. A matrix that says \
         `cargo` here does not skip a round — the round then refuses (exit 3) \
         for the want of that tree and the lane goes red.\n{ctest_log}"
    );
    assert_ne!(
        chose_ctest.get("count").map(String::as_str),
        Some("0"),
        "the ctest change set selected nothing, so the answer above says \
         nothing:\n{ctest_log}"
    );

    let (chose_cargo, cargo_log) = lane_selection(&script, &cargo_target);
    let cargo_matrix = matrix_of(&chose_cargo, &cargo_log);
    assert!(
        cargo_matrix.iter().all(|(_, runner)| runner != "ctest"),
        "⚠ touching `{cargo_target}` selects only cargo rounds, and paying for a \
         CMake configure-and-build on those jobs is what makes an unfiltered \
         workflow expensive enough to be switched off.\n{cargo_log}"
    );
    assert_ne!(
        chose_cargo.get("count").map(String::as_str),
        Some("0"),
        "the cargo change set selected nothing, so the answer above says \
         nothing:\n{cargo_log}"
    );
}

/// One job of the matrix.
struct Job {
    casefiles: Vec<String>,
    runner: String,
}

/// Every casefile of the `matrix` output with its runner, once for each job
/// that runs it.
fn matrix_of(outputs: &BTreeMap<String, String>, log: &str) -> Vec<(String, String)> {
    jobs_of(outputs, log)
        .into_iter()
        .flat_map(|job| {
            let runner = job.runner;
            job.casefiles
                .into_iter()
                .map(move |casefile| (casefile, runner.clone()))
        })
        .collect()
}

/// The `matrix` output, read the way `fromJSON` in the workflow reads it.
///
/// Parsed rather than pattern-matched: the value is expanded by the runner
/// into `strategy.matrix.include`, and a string that merely *looks* like an
/// array fails there — at which point the lane reports a configuration error
/// and every round it was going to run silently does not happen. So the test
/// requires the same thing the runner does, on output the step really wrote.
fn jobs_of(outputs: &BTreeMap<String, String>, log: &str) -> Vec<Job> {
    let raw = outputs
        .get("matrix")
        .unwrap_or_else(|| panic!("⚠ the selection step recorded no `matrix` output:\n{log}"));
    let parsed: serde_json::Value = serde_json::from_str(raw).unwrap_or_else(|error| {
        panic!("⚠ `matrix` is not JSON the runner could expand ({error}): {raw}\n{log}")
    });
    let entries = parsed
        .get("include")
        .and_then(serde_json::Value::as_array)
        .unwrap_or_else(|| {
            panic!("⚠ `matrix` must carry an `include` array, which is the shape the runner expands a generated matrix from: {raw}\n{log}")
        });

    let tracked = casefiles().into_iter().collect::<BTreeSet<_>>();
    // Every shard each casefile was expanded into, so the check below can ask
    // whether the slices actually cover the file. A matrix that emitted
    // `1/6 … 5/6` would look entirely healthy — six jobs, all green — while
    // the sixth slice's cases were never measured by anything.
    let mut shards_of: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
    let rounds = entries
        .iter()
        .map(|entry| {
            let held: Vec<String> = entry
                .get("casefile")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| panic!("⚠ a matrix entry names no casefile: {entry}\n{log}"))
                .split(',')
                .map(str::to_string)
                .collect();
            for casefile in &held {
                assert!(
                    tracked.contains(casefile),
                    "⚠ the matrix names `{casefile}`, which is not a casefile in the \
                     corpus — a job that would fail on its own argument.\n{log}"
                );
            }
            let title = entry.get("title").and_then(serde_json::Value::as_str);
            let wanted = match held.len() {
                1 => held[0].clone(),
                several => format!("{} and {} more", held[0], several - 1),
            };
            assert_eq!(
                title,
                Some(wanted.as_str()),
                "⚠ the job's name does not say what it holds: {entry}\n{log}"
            );
            let runner = entry
                .get("runner")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| {
                    panic!("⚠ a matrix entry carries no runner, so its job cannot know whether to build a tree: {entry}\n{log}")
                })
                .to_string();
            let shard = entry
                .get("shard")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_else(|| {
                    panic!("⚠ a matrix entry carries no shard, so its job would run the whole casefile — the shape whose rounds reached the lane's 330-minute ceiling and were cancelled: {entry}\n{log}")
                });
            let (index, of) = shard.split_once('/').unwrap_or_else(|| {
                panic!("⚠ a matrix entry's shard is not `I/N`, which is what `scripts/mutate --shard` refuses: {shard}\n{log}")
            });
            let parse = |what: &str, raw: &str| -> usize {
                raw.parse().unwrap_or_else(|_| {
                    panic!("⚠ a matrix entry's shard {what} is not a number: {shard}\n{log}")
                })
            };
            assert!(
                held.len() == 1 || shard == "1/1",
                "⚠ a job of several casefiles names one slice of them all: {entry}\n{log}"
            );
            for casefile in &held {
                shards_of
                    .entry(casefile.clone())
                    .or_default()
                    .push((parse("index", index), parse("count", of)));
            }
            Job {
                casefiles: held,
                runner,
            }
        })
        .collect::<Vec<_>>();

    // The slices have to cover the casefile exactly: every index from 1 to N
    // once, all agreeing on N. `scripts/mutate --shard` refuses an index
    // outside its casefile, so a duplicate or a gap does not go red on the
    // runner — it goes green having measured the same cases twice and some
    // cases never.
    for (casefile, mut shards) in shards_of.clone() {
        shards.sort_unstable();
        let of = shards[0].1;
        let expected: Vec<(usize, usize)> = (1..=of).map(|index| (index, of)).collect();
        assert_eq!(
            shards, expected,
            "⚠ the shards of `{casefile}` do not cover it: the matrix expanded \
             {shards:?} where {of} slice(s) numbered 1..{of} are what \
             `--shard` partitions the cases into. A missing index is a set of \
             cases no job runs, reported as a lane that passed.\n{log}"
        );
    }

    let count: usize = outputs
        .get("count")
        .and_then(|value| value.parse().ok())
        .unwrap_or_else(|| panic!("⚠ the selection step recorded no usable `count`:\n{log}"));
    assert_eq!(
        shards_of.len(),
        count,
        "⚠ the matrix and the count answer for different sets: {count} casefile(s) \
         selected, {} appear in the matrix. One of them is what a reader \
         believes. `count` stays a count of CASEFILES — it is what decides \
         whether the rounds job runs at all — while the matrix is one entry \
         per JOB, which is a shard.\n{log}",
        shards_of.len()
    );

    rounds
}

/// The `run:` body of the workflow step carrying the given `name:`, whether it
/// is a `run: |` block or a single command on the `run:` line itself.
///
/// Both forms are executed here, because both are forms the runner executes.
/// A test that only understood the block would silently stop asserting the day
/// a step shrank to one line — which is the shape a step has once it stops
/// carrying a recipe of its own, and therefore exactly the shape this file
/// wants to keep.
fn run_body_named(workflow: &str, step_name: &str) -> String {
    let lines: Vec<&str> = workflow.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim() == format!("- name: {step_name}"))
        .unwrap_or_else(|| panic!("the workflow has no step named {step_name:?}"));
    let run_at = lines[at + 1..]
        .iter()
        .take_while(|line| !line.trim().starts_with("- name:"))
        .position(|line| line.trim().starts_with("run:"))
        .map(|offset| at + 1 + offset)
        .unwrap_or_else(|| panic!("step {step_name:?} has no `run:`"));

    let inline = lines[run_at]
        .trim()
        .strip_prefix("run:")
        .expect("a run: line")
        .trim();
    if inline != "|" {
        return inline.to_string();
    }

    let outer = indent_of(lines[run_at]);
    let body: Vec<&str> = lines[run_at + 1..]
        .iter()
        .take_while(|line| line.trim().is_empty() || indent_of(line) > outer)
        .copied()
        .collect();
    let pad = body
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent_of(line))
        .min()
        .expect("the block is not empty");
    body.iter()
        .map(|line| line.get(pad..).unwrap_or("").to_string())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every casefile names the test that caught it, and the name resolves.
///
/// A casefile declares a SELECTOR — `--test datamodel_read_accessor`, `-R
/// '^IntegrationTests$'` — and a selector is not a path, so nothing about it
/// tells the gate which file to watch. Until this existed the answer was
/// nothing: 19 of the 30 casefiles had no path on the oracle side at all, and
/// the remaining 11 were covered by the accident that their cases mutate their
/// own test file.
///
/// Two claims, and the second is what keeps the first from being decorative:
/// every casefile resolves at least one oracle beyond itself, and every path it
/// names is tracked. An oracle naming a file somebody moved is a watch on
/// nothing, and it would read exactly like a watch that works.
#[test]
fn every_casefile_names_the_test_that_catches_it() {
    let corpus = casefiles();
    assert!(
        corpus.len() >= 20,
        "the sweep found only {} casefile(s), so this test is not measuring the \
         corpus it claims to",
        corpus.len()
    );
    let tracked = tracked_files();

    for casefile in &corpus {
        let oracles = declared_oracles(casefile);
        assert!(
            oracles.contains(casefile),
            "⚠ {casefile} does not name ITSELF as an oracle. Its text decides \
             which edit is applied and where, so a change to it retires the \
             verdict as surely as a change to the source under study — and a \
             casefile edit selecting no round is measured, not hypothetical. \
             Got: {oracles:?}"
        );
        let tests: Vec<&String> = oracles.iter().filter(|path| *path != casefile).collect();
        assert!(
            !tests.is_empty(),
            "⚠ {casefile} names no test-side oracle. Weaken the assertion that \
             catches its cases and every one of them keeps the verdict it last \
             earned. A cargo selector resolves this from `--test`; a ctest one \
             cannot, and declares `mutation_oracles` instead — measured from \
             which tests the round actually reds, not guessed."
        );
        for path in tests {
            assert!(
                tracked.contains(path.as_str()),
                "⚠ {casefile} names the oracle `{path}`, which git does not \
                 track. A path that moved makes this a watch on nothing."
            );
        }
    }
}

/// A change to the test that catches a case selects that case's round.
///
/// The property K2 named and the corpus did not have. Driven off every
/// casefile's own declaration, so it covers the corpus rather than a sample,
/// and asserted in one gate invocation because the gate reads all thirty
/// declarations on every call.
#[test]
fn a_change_to_an_oracle_selects_the_round_it_belongs_to() {
    let corpus = casefiles();
    let mut owners: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for casefile in &corpus {
        for oracle in declared_oracles(casefile) {
            owners.entry(oracle).or_default().push(casefile.clone());
        }
    }
    let every_oracle: Vec<&str> = owners.keys().map(String::as_str).collect();

    let (ok, chosen, log) = selection_for(&every_oracle);
    assert!(ok, "the gate failed while choosing:\n{log}");
    for casefile in &corpus {
        assert!(
            chosen.contains_key(casefile),
            "⚠ every oracle in the corpus was in the change set and {casefile} \
             was still not selected, so nothing re-proves its cases when the \
             test that catches them changes. Chose: {chosen:?}\n{log}"
        );
    }

    // And exactly, for an oracle that belongs to one casefile alone: selecting
    // everything on every change would be the other failure — a corpus sweep
    // on every push, which is the version of this gate that gets switched off.
    //
    // "Alone" is of the file and not only of the oracle role: a file one casefile
    // reads as its oracle can be what a casefile mutates, its own or another's
    // (`hazard.rs` is the oracle of one round and the target of two), and a
    // change to it rightly selects every round that names it. Such a file says
    // nothing of whether the selection is exact, so it is not the one asked.
    // Taking the first sole oracle in path order without this asked it the day
    // the oracles that sorted before it left the tree (2026-10-14).
    let targets: BTreeSet<String> = corpus.iter().flat_map(|c| declared_targets(c)).collect();
    let (sole, owner) = owners
        .iter()
        .find(|(oracle, files)| {
            files.len() == 1
                && oracle.ends_with(".rs")
                && !targets.contains(*oracle)
                && !a_tree_is_made_of(oracle)
        })
        .map(|(oracle, files)| (oracle.clone(), files[0].clone()))
        .expect("some oracle belongs to exactly one casefile and is no casefile's target");
    let (ok, chosen, log) = selection_for(&[&sole]);
    assert!(ok, "the gate failed while choosing:\n{log}");
    assert_eq!(
        chosen.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([owner.clone()]),
        "⚠ `{sole}` is the oracle of `{owner}` and of nothing else, so it must \
         select that round and no other.\n{log}"
    );
}

/// The `env:` mapping of the workflow step carrying the given `name:`.
fn step_env(workflow: &str, step_name: &str) -> BTreeMap<String, String> {
    step_mapping(workflow, step_name, "env:")
}

/// The mapping under `key` (`env:`, `with:`) of the workflow step carrying
/// the given `name:`, empty where the step has none.
fn step_mapping(workflow: &str, step_name: &str, key: &str) -> BTreeMap<String, String> {
    let lines: Vec<&str> = workflow.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim() == format!("- name: {step_name}"))
        .unwrap_or_else(|| panic!("the workflow has no step named {step_name:?}"));
    let step: Vec<&str> = lines[at + 1..]
        .iter()
        .take_while(|line| !line.trim().starts_with("- name:"))
        .copied()
        .collect();
    let key_at = match step.iter().position(|line| line.trim() == key) {
        Some(at) => at,
        None => return BTreeMap::new(),
    };
    let outer = indent_of(step[key_at]);
    step[key_at + 1..]
        .iter()
        .take_while(|line| line.trim().is_empty() || indent_of(line) > outer)
        .filter(|line| !line.trim().starts_with('#') && !line.trim().is_empty())
        .filter_map(|line| line.trim().split_once(": "))
        .map(|(key, value)| (key.to_string(), value.trim().to_string()))
        .collect()
}

/// A ctest round compiles its tree through the shared compile cache, and
/// stores nothing in it.
///
/// Its first build, and the build that restores the tree after a case, compile
/// what the C++ suite has compiled of the same commit, so they are to be read
/// from the store and not compiled again. What a round compiles in between is
/// a mutant: no run asks for it again, and stored it takes the room of an
/// object some lane would have asked for.
#[test]
fn a_ctest_round_reads_the_compile_cache_and_never_writes_it() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let cache = step_mapping(
        &workflow,
        "Compile through the shared compile cache",
        "with:",
    );
    assert_eq!(
        cache.get("cmake").map(String::as_str),
        Some("${{ matrix.runner == 'ctest' }}"),
        "⚠ the C and C++ of a ctest round do not compile through the cache: {cache:?}"
    );
    assert_eq!(
        cache.get("write").map(String::as_str),
        Some("false"),
        "⚠ a round stores the mutants it compiles: {cache:?}"
    );
}

/// The step that chooses and the step that runs are handed the same inputs.
///
/// They are two invocations of one gate, and every input that narrows the
/// corpus has to reach both: the first decides whether a CMake tree is
/// configured, the second decides which rounds execute. An input that reaches
/// only one of them makes the lane install for a set it will not run, or run a
/// set it never prepared for — and this lane has already paid for that exact
/// asymmetry once, when the selection answered "no tree needed" for a push
/// whose rounds then needed one.
///
/// That was asserted as equality between the two `env:` mappings while both
/// steps lived in one job and the rounds re-applied the selection themselves.
/// They no longer do: the casefiles are a matrix, one job each, and the
/// selection is applied once — in the job that computed it. So the property
/// is now that there is exactly ONE channel between them, and the round takes
/// its subset from that channel and from nothing else.
///
/// Which is the same invariant stated where it now lives. A round that also
/// read a change set would be narrowing a second time, on an input its job
/// does not even have (`changed.txt` is written in the selection's workspace),
/// and a round that read `inputs.casefiles` would be answering the dispatch
/// again after the selection already had.
#[test]
fn the_selection_narrows_and_the_round_only_obeys() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");

    let select = step_env(&workflow, "Which casefiles does this change reach");
    assert_eq!(
        select.get("SCE_GATE_CHANGED_FILE").map(String::as_str),
        Some("${{ steps.changed.outputs.file }}"),
        "⚠ the selection must be handed the push's range, or it answers for the \
         whole corpus on every push"
    );
    assert_eq!(
        select.get("SCE_MUTATION_ROUNDS").map(String::as_str),
        Some(
            "${{ (github.event_name == 'schedule' || github.event_name == 'workflow_dispatch') \
             && (inputs.casefiles != '' && inputs.casefiles || 'all') || '' }}"
        ),
        "⚠ the selection must be handed the dispatch's subset, or asking for one \
         casefile runs all of them — and an event that means everything must be \
         handed `all`, or the sweep selects nothing. See \
         `an_event_that_means_everything_is_handed_the_whole_corpus`."
    );

    let run = step_env(&workflow, "Run the round");
    assert_eq!(
        run,
        BTreeMap::from([
            (
                "SCE_MUTATION_ROUNDS".to_string(),
                "${{ matrix.casefile }}".to_string()
            ),
            (
                "SCE_MUTATION_SHARD".to_string(),
                "${{ matrix.shard }}".to_string()
            ),
            (
                "SCE_MUTATION_BUILD_AFTER_EACH".to_string(),
                "${{ matrix.after_each }}".to_string()
            ),
        ]),
        "⚠ the round is handed something other than exactly what its matrix \
         entry names. The keys are the same property: the selection decided \
         which casefile, how many slices and how it is built, and the round obeys. A key here \
         reading anything but `matrix.` is a second narrowing, made in a job \
         that does not hold the inputs the first one used — which is the \
         asymmetry this lane already paid for once, in the other direction. A \
         MISSING `SCE_MUTATION_SHARD` is the same defect the other way: every \
         job would run the whole casefile, which is the shape whose rounds \
         reached the 330-minute ceiling and were cancelled."
    );
    for (key, value) in &run {
        assert!(
            value.starts_with("${{ matrix.") && value.ends_with(" }}"),
            "⚠ `{key}` is handed `{value}`, which does not come from the matrix \
             entry this job was scheduled as. The selection is the only place \
             the subset is decided."
        );
    }
}

/// Run the gate in dry-run mode with a named subset, and return what it chose.
///
/// The sibling of `selection_for`, through the gate's OTHER input: that one
/// hands it a change set, this one hands it `SCE_MUTATION_ROUNDS`. Both are
/// real channels the lane uses — a push fills the first, a dispatch and now a
/// scheduled run fill the second — so both are driven here rather than
/// asserted about.
fn selection_named(subset: &str) -> (bool, BTreeMap<String, String>, String) {
    // No change set at all, which is the state a scheduled run is in: the
    // workflow's `Resolve the change set` step writes no file for an event
    // that carries no range. `gate_shell` is what makes that absence real
    // rather than dependent on the caller's environment.
    let out = gate_shell()
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(repo_root())
        .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
        .env("SCE_MUTATION_ROUNDS", subset)
        .output()
        .expect("run the gate");

    (
        out.status.success(),
        report(&String::from_utf8_lossy(&out.stdout)),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// The two events that mean "everything" reach every casefile, and reach them
/// because they say so rather than by falling through.
///
/// Three things have to hold together, and the middle one is the one that is
/// easy to get wrong — twice, as it turned out:
///
///   1. the workflow actually has a `schedule:` trigger — routing without a
///      trigger is dead code;
///   2. `schedule` AND a `workflow_dispatch` with an empty input are handed
///      `all` EXPLICITLY. The tempting reading is that neither carries a
///      range, so the gate runs the corpus by itself. It does not. Handed no
///      change file the gate derives a range from the tracking ref, and at the
///      tip of `main` that range is empty: measured on this repository,
///      `0 of 84 casefile(s)` for both. A weekly lane that ran nothing would
///      PASS, which is the same absent-verdict-reading-as-green the trigger
///      exists to end — and the dispatch had been promising "Empty runs the
///      corpus" in its own input description while doing exactly that;
///   3. the value they are handed really does select the whole corpus, asked
///      of the gate rather than assumed of it.
///
/// The floor on (3) is the whole corpus and not a constant, so a casefile
/// added tomorrow is covered without editing this test — and the separate
/// assertion that the corpus is non-trivial is what stops an empty
/// `git ls-files` from making the comparison hold vacuously.
///
/// What is deliberately NOT asserted: what an EMPTY value selects. It reaches
/// the gate's tracking-ref derivation, whose answer depends on the checkout —
/// `0 of 84` here, the whole corpus on a clone with no upstream — so pinning
/// it would be pinning the environment rather than the routing.
#[test]
fn an_event_that_means_everything_is_handed_the_whole_corpus() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");

    // (1) The trigger exists, with a cron under it.
    let schedule_at = workflow
        .lines()
        .position(|line| line.trim() == "schedule:")
        .expect(
            "⚠ the workflow declares no `schedule:` trigger, so nothing ever runs the \
             corpus whole and a casefile whose targets go quiet is never judged again",
        );
    assert!(
        workflow
            .lines()
            .skip(schedule_at + 1)
            .take(3)
            .any(|line| line.trim().starts_with("- cron:")),
        "⚠ `schedule:` must carry a cron entry; a trigger with no schedule never fires"
    );

    // (2) The routing names the corpus for BOTH events that mean "everything",
    // and turns an empty subset into `all` rather than into silence.
    //
    // Three needles rather than one exact string, because the property is what
    // the expression decides and not how it is spelled: each names one event
    // that must be routed, and the third is the fallback an empty
    // `inputs.casefiles` lands on. A cosmetic rewrite keeps them; deleting a
    // branch does not.
    let select = step_env(&workflow, "Which casefiles does this change reach");
    let routed = select
        .get("SCE_MUTATION_ROUNDS")
        .map(String::as_str)
        .expect("the selection step must set SCE_MUTATION_ROUNDS");
    for needle in [
        "github.event_name == 'schedule'",
        "github.event_name == 'workflow_dispatch'",
        "|| 'all'",
    ] {
        assert!(
            routed.contains(needle),
            "⚠ an event that means the whole corpus must be handed `all` by \
             name, and {needle:?} is missing. Relying on the absent change set \
             is the trap both of these fell into: the gate reads an empty \
             `SCE_MUTATION_ROUNDS` as the ABSENCE of a request, derives a range \
             from the tracking ref instead, and answers `0 of 84`. Measured for \
             a scheduled run and for a dispatch with an empty input — the \
             second having promised \"Empty runs the corpus\" in its own \
             description the whole time. Got: {routed:?}"
        );
    }

    // (3) That value really does reach every casefile — asked, not assumed.
    let corpus = casefiles();
    assert!(
        corpus.len() > 1,
        "⚠ the corpus enumeration came back with {} entries; every comparison \
         below would hold vacuously",
        corpus.len()
    );
    let (ok, chosen, log) = selection_named("all");
    assert!(
        ok,
        "selecting the whole corpus must pass; the gate said:\n{log}"
    );
    let missing: Vec<&String> = corpus.iter().filter(|c| !chosen.contains_key(*c)).collect();
    assert!(
        missing.is_empty(),
        "⚠ `all` left {} of {} casefile(s) unselected, so whoever asks for all would \
         not reach them: {missing:?}",
        missing.len(),
        corpus.len()
    );
}

/// Run a shell body in a checkout that has neither a `target/` nor a `build/`,
/// with `cmake` and `cargo` replaced by shims that record their arguments, and
/// return the commands it ran.
///
/// The fixture is the environment CI has and a developer's machine does not.
/// Every workstation in this project carries a built generator under
/// `target/debug`, so a preparation that forgets to produce one still
/// configures here and fails only on a runner — which is precisely what
/// happened: the lane's ctest path was reached for the first time in 34
/// commits on 2026-08-17 and stopped at `SCEFindCodegen.cmake:55`, "sce-codegen
/// not found", before a single round ran.
///
/// The shims record rather than execute because what is under test is the
/// recipe, not CMake: a real configure-and-build is the half-hour this lane
/// pays in CI, and asserting over it here would buy nothing the recorded
/// argument lists do not already say.
fn prepared_by(body: &str) -> (Vec<String>, String) {
    prepared_over(None, body)
}

/// The same in a checkout whose `build/` was configured before, with `cache` as
/// its `CMakeCache.txt`.
fn prepared_over(cache: Option<&str>, body: &str) -> (Vec<String>, String) {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    copy_tree(&repo_root().join("scripts"), &root.join("scripts"));
    if let Some(cache) = cache {
        let build = root.join("build");
        fs::create_dir(&build).expect("create the configured tree");
        fs::write(build.join("CMakeCache.txt"), cache).expect("write its cache");
        fs::write(build.join("build.ninja"), "").expect("write its build file");
    }

    // `scripts/gates/lib.sh` resolves the repository root with git, so the
    // fixture has to be one. Nothing is committed: the preparation reads
    // files, not history.
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .output()
        .expect("git init the fixture");
    assert!(init.status.success(), "git init failed in the fixture");

    let log = root.join("commands.log");
    let shims = root.join("shims");
    fs::create_dir(&shims).expect("create the shim directory");
    // What a configure keeps of the environment it is started in, the cmake shim
    // keeps too: the launcher of a tree is read back from its cache.
    write_shim(
        &shims.join("cmake"),
        "printf 'cmake %s\\n' \"$*\" >> \"$SCE_SHIM_LOG\"\n\
         if [[ \"$1\" == -B && ! -f \"$2/CMakeCache.txt\" ]]; then\n\
         \x20 mkdir -p \"$2\"\n\
         \x20 printf 'CMAKE_CXX_COMPILER_LAUNCHER:STRING=%s\\n' \\\n\
         \x20   \"${CMAKE_CXX_COMPILER_LAUNCHER:-}\" > \"$2/CMakeCache.txt\"\n\
         fi\n",
    );
    write_shim(
        &shims.join("ninja"),
        "printf 'ninja %s\\n' \"$*\" >> \"$SCE_SHIM_LOG\"\n",
    );
    // The cargo shim leaves a binary behind because the real one would, and
    // because the resolver asks again afterwards: a shim that only recorded
    // the build would make `sce_codegen_require` report "the build produced no
    // binary" and the preparation would fail for the fixture's reason rather
    // than the tree's.
    write_shim(
        &shims.join("cargo"),
        "printf 'cargo %s\\n' \"$*\" >> \"$SCE_SHIM_LOG\"\n\
         mkdir -p \"$SCE_SHIM_ROOT/target/debug\"\n\
         printf '#!/usr/bin/env bash\\nexit 0\\n' > \"$SCE_SHIM_ROOT/target/debug/sce-codegen\"\n\
         chmod +x \"$SCE_SHIM_ROOT/target/debug/sce-codegen\"\n",
    );

    let step = root.join("step.sh");
    fs::write(&step, body).expect("write the step script");

    // `bash -e <file>` is how the runner invokes a `run:` block
    // (`shell: /usr/bin/bash -e {0}`).
    //
    // Through `gate_shell` even though this step prepares a tree rather than
    // running the gate: it is a step of the SAME job, so on a real runner it
    // carries that job's selectors, and a step that starts calling the gate
    // tomorrow would otherwise reintroduce the leak silently.
    let out = gate_shell()
        .arg("-e")
        .arg(&step)
        .current_dir(root)
        .env(
            "PATH",
            format!(
                "{}:{}",
                shims.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("SCE_SHIM_LOG", &log)
        .env("SCE_SHIM_ROOT", root)
        // A developer with a build directory pinned in their environment would
        // otherwise have the fixture point at their tree.
        .env_remove("SCE_W3C_BUILD_DIR")
        // The compiler cache a lane hands its image.
        .env("CMAKE_C_COMPILER_LAUNCHER", "/cache/sccache")
        .env("CMAKE_CXX_COMPILER_LAUNCHER", "/cache/sccache")
        .output()
        .expect("run the tree preparation");

    let report = format!(
        "--- stdout ---\n{}\n--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success(),
        "the tree preparation failed in a checkout with no target/ and no \
         build/ — which is every runner:\n{report}"
    );
    let commands = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .collect();
    (commands, report)
}

fn write_shim(path: &Path, body: &str) {
    common::executable::install_executable(path, format!("#!/usr/bin/env bash\n{body}"))
        .expect("install a shim");
}

/// Casefiles of one suite share a job, and with it the build before the first
/// case, up to the cases a job of their runner is measured to finish
/// (docs/adr/0251, D1).
///
/// Turns red if a job holds casefiles of two suites, whose second would build
/// everything again behind the first; if it holds more cases than fit it; if a
/// casefile that bounds its own test binaries, whose cost the model does not
/// price, shares one; or if two jobs of a suite are left that one could hold.
#[test]
fn casefiles_of_one_suite_share_a_job_up_to_what_it_finishes() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let script = run_body(&workflow, "select");
    let part = a_part_of_the_corpus();
    let asked = [
        ("SCE_ROUND_EVENT", "workflow_dispatch"),
        ("SCE_MUTATION_ROUNDS", part.as_str()),
    ];
    let (outputs, log) = lane_selection_with(&script, "", &asked);
    let jobs = jobs_of(&outputs, &log);

    let corpus = columns_of_the_corpus();
    let mut most: BTreeMap<&str, usize> = BTreeMap::new();
    let mut bounded = 0;
    for columns in &corpus {
        let (casefile, suite) = (columns[0].as_str(), columns[5].as_str());
        most.insert(casefile, columns[4].parse().expect("a count of cases"));
        if declaration(casefile).bounded {
            bounded += 1;
            assert_eq!(
                suite, casefile,
                "⚠ `{casefile}` bounds its own test binaries, which no promise of a shared job \
                 counts, and the gate lends it another's suite"
            );
        } else {
            assert_eq!(
                suite,
                declared_suite(casefile),
                "⚠ the gate names another suite for `{casefile}` than it declares"
            );
        }
    }
    assert!(
        bounded > 0,
        "⚠ no casefile bounds its own test binaries, so nothing here holds that one has its \
         job alone"
    );

    let mut shared = 0;
    let mut open: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for job in &jobs {
        let first = &job.casefiles[0];
        let cases: usize = job
            .casefiles
            .iter()
            .map(|casefile| declared_case_count(casefile))
            .sum();
        let suite = declared_suite(first);
        if job.casefiles.len() > 1 {
            shared += 1;
            for casefile in &job.casefiles {
                assert_eq!(
                    declared_suite(casefile),
                    suite,
                    "⚠ `{casefile}` shares a job with `{first}` and not its suite, so the job \
                     builds twice"
                );
                assert!(
                    !declaration(casefile).bounded,
                    "⚠ `{casefile}` bounds its own test binaries, which the job's promise does \
                     not count, and shares a job"
                );
            }
            assert!(
                cases <= most[first.as_str()],
                "⚠ a job of {cases} cases, and {} is what it is measured to finish: {:?}",
                most[first.as_str()],
                job.casefiles
            );
        }
        if cases <= most[first.as_str()] && !declaration(first).bounded {
            open.entry(suite).or_default().push(cases);
        }
    }
    assert!(
        shared > 0,
        "⚠ no job of the part holds two casefiles:\n{log}"
    );
    for (suite, mut held) in open {
        held.sort_unstable();
        if let [least, next, ..] = held[..] {
            let any = jobs
                .iter()
                .find(|job| declared_suite(&job.casefiles[0]) == suite)
                .expect("a job of the suite");
            assert!(
                least + next > most[any.casefiles[0].as_str()],
                "⚠ two jobs of `{suite}` hold {least} and {next} cases, which one finishes"
            );
        }
    }
}

/// A red casefile leaves the ones behind it their verdicts, and one that could
/// not put its tree back leaves them none, by name.
///
/// Turns red if the gate stops at the first red casefile, begins another on a
/// tree a round left mutated, or ends without saying which have no verdict.
#[test]
fn a_tree_that_was_not_put_back_ends_the_job_and_a_red_casefile_does_not() {
    let corpus: Vec<String> = casefiles()
        .into_iter()
        .filter(|casefile| is_cargo_casefile(casefile) && declared_needs(casefile).is_empty())
        .take(2)
        .collect();
    let named = [corpus[0].as_str(), corpus[1].as_str()];
    let unjudged = "casefile(s) have no verdict";

    let whole = round_argv_ending(&named, Some("1/1"), 0);
    assert!(
        whole.ok,
        "⚠ two whole casefiles were refused:\n{}",
        whole.log
    );
    assert_eq!(whole.argv, corpus, "{}", whole.log);

    let red = round_argv_ending(&named, Some("1/1"), 1);
    assert!(!red.ok, "⚠ two red casefiles passed:\n{}", red.log);
    assert_eq!(red.argv, corpus, "{}", red.log);
    assert!(!red.log.contains(unjudged), "{}", red.log);

    // What `mutation_stop_round` ends with, and what a killed round does.
    for status in [4, 137] {
        let left = round_argv_ending(&named, Some("1/1"), status);
        assert!(
            !left.ok,
            "⚠ a round that left its tree passed:\n{}",
            left.log
        );
        assert_eq!(left.argv, corpus[..1], "{}", left.log);
        assert!(
            left.log
                .lines()
                .any(|line| line.ends_with(&format!("nothing was judged on it: {}", corpus[1]))),
            "⚠ the casefile that was not begun is not named:\n{}",
            left.log
        );
    }
}

/// What a round ended with is left for the lane's page, a casefile a file, with the
/// minutes it took (docs/adr/0251, D3).
///
/// Turns red if a round that could not run, or that left its tree, is written down
/// as a verdict; if a casefile no round was begun for is; or if the build before the
/// job's first case is counted to a casefile behind it.
#[test]
fn a_round_leaves_the_page_what_it_ended_with() {
    let corpus: Vec<String> = casefiles()
        .into_iter()
        .filter(|casefile| is_cargo_casefile(casefile) && declared_needs(casefile).is_empty())
        .take(2)
        .collect();
    let named = [corpus[0].as_str(), corpus[1].as_str()];
    for (status, verdict, rounds) in [
        (0, "green", 2),
        (1, "red", 2),
        (3, "none", 2),
        (4, "none", 1),
        (137, "none", 1),
    ] {
        let run = round_argv_ending(&named, Some("1/1"), status);
        let told: Vec<(&str, &str, &str, &str, &str)> = run
            .rows
            .iter()
            .map(|row| {
                let columns: Vec<&str> = row.split('\t').collect();
                (columns[0], columns[1], columns[6], columns[7], columns[8])
            })
            .collect();
        let cases = [&corpus[0], &corpus[1]].map(|casefile| declared_case_count(casefile));
        let cases = cases.map(|count| count.to_string());
        let wanted = [
            (named[0], verdict, cases[0].as_str(), "yes", "1/1"),
            (named[1], verdict, cases[1].as_str(), "no", "1/1"),
        ];
        assert_eq!(told, wanted[..rounds], "status {status}:\n{}", run.log);

        // The job began ten minutes before its first round.
        let minutes: Vec<u64> = run
            .rows
            .iter()
            .map(|row| row.split('\t').nth(5).expect("the minutes"))
            .map(|column| column.parse().expect("a number of minutes"))
            .collect();
        assert!(minutes[0] >= 10, "{minutes:?}\n{}", run.log);
        assert!(
            minutes[1..].iter().all(|took| *took < 10),
            "{minutes:?}\n{}",
            run.log
        );
    }
}

/// A casefile whose last build was not its first one's goes to the page with what
/// differed, and the one the page holds to a build after each case is run so, and no
/// other (docs/adr/0251, D2).
///
/// Turns red if the page is not told, so that a night judges the casefile the same
/// way and leaves it without a verdict again; or if the lane's word for how to run it
/// does not reach the harness, or reaches the casefile beside it.
#[test]
fn a_casefile_that_was_built_otherwise_is_run_with_a_build_after_each_case() {
    let corpus: Vec<String> = casefiles()
        .into_iter()
        .filter(|casefile| is_cargo_casefile(casefile) && declared_needs(casefile).is_empty())
        .take(2)
        .collect();
    let named = [corpus[0].as_str(), corpus[1].as_str()];
    let left = |run: &RoundArgv| -> Vec<String> {
        run.rows
            .iter()
            .map(|row| row.split('\t').nth(9).expect("what it left").to_string())
            .collect()
    };

    let differed = [("SCE_ROUND_LEFT", "target/debug/liba.rlib build/b.o")];
    let run = round_argv_given(&named, Some("1/1"), 4, &differed);
    assert_eq!(
        left(&run),
        ["target/debug/liba.rlib build/b.o"],
        "{}",
        run.log
    );

    let held = [("SCE_MUTATION_BUILD_AFTER_EACH", named[1])];
    let run = round_argv_given(&named, Some("1/1"), 0, &held);
    let wanted = [
        named[0].to_string(),
        format!("--build-after-each-case {}", named[1]),
    ];
    assert_eq!(run.argv, wanted, "{}", run.log);
    assert_eq!(left(&run), ["-", "-"], "{}", run.log);

    // Both gates of the lane are handed the matrix's word for it.
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("the lane");
    for step in ["Run the round", "Run the Swift round"] {
        assert_eq!(
            step_env(&workflow, step)["SCE_MUTATION_BUILD_AFTER_EACH"],
            "${{ matrix.after_each }}",
            "{step}"
        );
    }
}

/// What the gate handed `scripts/mutate` for each round it ran, what it left for
/// the page, and whether it finished.
struct RoundArgv {
    ok: bool,
    argv: Vec<String>,
    /// The rows of the page, by casefile.
    rows: Vec<String>,
    log: String,
}

/// Make `command` a run of the gate where the runner is, whatever the test
/// itself runs in.
///
/// `SCE_GATE_CONTAINER` says a run is already in an image (`gate_in_container`
/// in scripts/gate sets it, ADR 0145), and the lanes run this suite in one. A
/// gate this test starts inherits it and runs as in the image: it configures a
/// CMake tree and installs the rev-pinned validator, and the copy of the tree a
/// fixture holds has neither the build nor the workflow that pins the
/// validator. `gate_shell` keeps the variable, since it says where the test
/// runs; a fixture whose scenario is the run where the runner is says so here,
/// and one whose scenario is the image names the image (`image_rounds`).
fn where_the_runner_is(command: &mut Command) {
    command.env_remove("SCE_GATE_CONTAINER");
}

/// Run the gate over a named selection with the harness replaced by a shim
/// that records its whole command line.
///
/// A copy under a fresh index rather than the checkout, for the reason
/// `rounds_observed` gives: the gate enumerates its corpus with `git ls-files`,
/// and this tree must not carry the `build/` that would let a ctest round past
/// the precondition.
///
/// The shim delegates every QUERY — `--declares` above all, which the gate
/// runs once per casefile before choosing anything — and intercepts only the
/// round itself. Discriminating on "the first argument starts with a dash"
/// would have worked until the round grew an option of its own, which is
/// precisely what this test is about.
fn round_argv(rounds: &[&str], shard: Option<&str>) -> RoundArgv {
    round_argv_ending(rounds, shard, 0)
}

/// [`round_argv`] where every round ends with `status`, in a job that began ten
/// minutes ago.
fn round_argv_ending(rounds: &[&str], shard: Option<&str>, status: i32) -> RoundArgv {
    round_argv_given(rounds, shard, status, &[])
}

/// [`round_argv_ending`], with `given` in the environment of the gate. Every round
/// leaves the products `SCE_ROUND_LEFT` names as ones built otherwise after its last
/// case, where the gate reads them.
fn round_argv_given(
    rounds: &[&str],
    shard: Option<&str>,
    status: i32,
    given: &[(&str, &str)],
) -> RoundArgv {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    for entry in GATE_TREE {
        let dest = root.join(entry);
        fs::create_dir_all(dest.parent().expect("a parent")).expect("create the fixture tree");
        copy_tree(&repo_root().join(entry), &dest);
    }

    let harness = root.join("scripts/mutate-under-test");
    fs::rename(root.join("scripts/mutate"), &harness).expect("move the harness aside");
    let observed = root.join("argv.txt");
    write_shim(
        &root.join("scripts/mutate"),
        &format!(
            "for arg in \"$@\"; do\n\
             \x20 case \"$arg\" in\n\
             \x20   --declares|--check|--targets) exec '{harness}' \"$@\" ;;\n\
             \x20 esac\n\
             done\n\
             printf '%s\\n' \"$*\" >> \"$SCE_ROUND_ARGV\"\n\
             for left in ${{SCE_ROUND_LEFT:-}}; do\n\
             \x20 printf '%s\\n' \"$left\" >> \"$SCE_MUTATION_PRODUCTS_LEFT\"\n\
             done\n\
             exit {status}\n",
            harness = harness.display()
        ),
    );

    for args in [vec!["init", "-q"], vec!["add", "-A"]] {
        let out = Command::new("git")
            .args(&args)
            .current_dir(root)
            .output()
            .expect("prepare the fixture index");
        assert!(out.status.success(), "git {args:?} failed in the fixture");
    }

    let began = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock past 1970")
        .as_secs()
        - 600;
    let mut command = gate_shell();
    where_the_runner_is(&mut command);
    command
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(root)
        .env("SCE_MUTATION_ROUNDS", rounds.join(","))
        .env("SCE_MUTATION_JOB_STARTED", began.to_string())
        .env("SCE_MUTATION_VERDICTS", "tmp/verdicts")
        .env("SCE_KEPT_RUNS_AT", "7,0123456789abcdef")
        .env("SCE_ROUND_ARGV", &observed)
        .envs(given.iter().copied());
    if let Some(shard) = shard {
        command.env("SCE_MUTATION_SHARD", shard);
    }
    let out = command.output().expect("run the gate");
    let mut rows: Vec<String> = fs::read_dir(root.join("tmp/verdicts"))
        .into_iter()
        .flatten()
        .map(|entry| fs::read_to_string(entry.expect("an entry").path()).expect("a row"))
        .flat_map(|text| text.lines().skip(1).map(str::to_string).collect::<Vec<_>>())
        .collect();
    rows.sort();

    RoundArgv {
        ok: out.status.success(),
        argv: fs::read_to_string(&observed)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect(),
        rows,
        log: format!(
            "--- stdout ---\n{}\n--- stderr ---\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// What a run of a gate script did in a fixture standing in for its image: its
/// status, what it handed `scripts/mutate` for each round, and the order in
/// which the tree and the validator were prepared (`prepare`, `install`), with
/// the run's combined log.
struct ImageRun {
    ok: bool,
    argv: Vec<String>,
    prepared: Vec<String>,
    log: String,
}

/// Run `gate` (a script under `scripts/gates/`) over the named casefiles in a
/// copy of the tree, as a run inside `image` (SCE_GATE_CONTAINER, which
/// `gate_in_container` sets) or, with `None`, as a run where the runner is.
///
/// The harness is replaced by the shim `round_argv` uses, and the two scripts a
/// run in an image calls before its rounds by shims that say they were called:
/// the tree's preparation leaves the `build/CMakeCache.txt` a configure would,
/// and the validator's installer installs nothing.
fn image_rounds(gate: &str, image: Option<&str>, rounds: &[&str]) -> ImageRun {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    for entry in GATE_TREE {
        let dest = root.join(entry);
        fs::create_dir_all(dest.parent().expect("a parent")).expect("create the fixture tree");
        copy_tree(&repo_root().join(entry), &dest);
    }
    let harness = root.join("scripts/mutate-under-test");
    fs::rename(root.join("scripts/mutate"), &harness).expect("move the harness aside");
    write_shim(
        &root.join("scripts/mutate"),
        &format!(
            "for arg in \"$@\"; do\n\
             \x20 case \"$arg\" in\n\
             \x20   --declares|--check|--targets) exec '{harness}' \"$@\" ;;\n\
             \x20 esac\n\
             done\n\
             printf '%s\\n' \"$*\" >> \"$SCE_ROUND_ARGV\"\n",
            harness = harness.display()
        ),
    );
    write_shim(
        &root.join("scripts/prepare_ctest_tree.sh"),
        "printf 'prepare\\n' >> \"$SCE_SHIM_LOG\"\n\
         mkdir -p build\n\
         : > build/CMakeCache.txt\n",
    );
    write_shim(
        &root.join("scripts/install_mnemosyne_cli.sh"),
        "printf 'install\\n' >> \"$SCE_SHIM_LOG\"\n",
    );
    for args in [vec!["init", "-q"], vec!["add", "-A"]] {
        let out = Command::new("git")
            .args(&args)
            .current_dir(root)
            .output()
            .expect("prepare the fixture index");
        assert!(out.status.success(), "git {args:?} failed in the fixture");
    }

    let observed = root.join("argv.txt");
    let shim_log = root.join("prepared.txt");
    let mut command = gate_shell();
    command
        .arg(gate)
        .current_dir(root)
        .env("SCE_MUTATION_ROUNDS", rounds.join(","))
        .env("SCE_ROUND_ARGV", &observed)
        .env("SCE_SHIM_LOG", &shim_log);
    if let Some(image) = image {
        command.env("SCE_GATE_CONTAINER", image);
    } else {
        where_the_runner_is(&mut command);
    }
    let out = command.output().expect("run the gate");
    let lines = |path: &Path| -> Vec<String> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect()
    };
    ImageRun {
        ok: out.status.success(),
        argv: lines(&observed),
        prepared: lines(&shim_log),
        log: format!(
            "--- stdout ---\n{}\n--- stderr ---\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// A casefile whose round needs nothing but its runner: no service and no
/// toolchain of its own.
fn a_plain_casefile_of(runner: &str) -> String {
    casefiles()
        .into_iter()
        .find(|casefile| {
            declared_runner(casefile) == runner
                && declared_needs(casefile).is_empty()
                && !fs::read_to_string(repo_root().join(casefile))
                    .unwrap_or_default()
                    .contains("mutation_env ")
        })
        .unwrap_or_else(|| panic!("⚠ the corpus holds no `{runner}` casefile that declares no service and no toolchain"))
}

/// In an image, the gate configures the tree a ctest round needs and provides
/// the rev-pinned validator before the round; where the runner is, it refuses
/// the round for want of a tree it was not handed.
///
/// The lane's job configured the tree on the runner until ADR 0145, and a tree
/// configured there names the runner's compilers, which the image does not
/// have; the image's home starts without the validator the citation suites
/// refuse to run without. So both are the gate's in an image (SCE_GATE_CONTAINER),
/// before any round, and the run where the runner is keeps its refusal, which is
/// exit 3 and no verdict.
#[test]
fn in_an_image_the_gate_prepares_what_a_ctest_round_needs() {
    let casefile = a_plain_casefile_of("ctest");

    let run = image_rounds(
        "scripts/gates/mutation-rounds.sh",
        Some(HOST_IMAGE),
        &[&casefile],
    );
    assert!(run.ok, "⚠ the gate failed in the image:\n{}", run.log);
    assert_eq!(
        run.prepared,
        vec!["prepare".to_string(), "install".to_string()],
        "⚠ in the image the gate must configure the tree its ctest round needs \
         and put the rev-pinned validator in the image's home, each once, before \
         the round; it did {:?}\n{}",
        run.prepared,
        run.log
    );
    assert_eq!(
        run.argv.len(),
        1,
        "⚠ one casefile was named, so one round should have run: {:?}\n{}",
        run.argv,
        run.log
    );
    assert!(
        run.argv[0].contains(&casefile),
        "⚠ the round ran something other than the casefile it was named: {}\n{}",
        run.argv[0],
        run.log
    );

    let outside = image_rounds("scripts/gates/mutation-rounds.sh", None, &[&casefile]);
    assert!(
        !outside.ok && outside.argv.is_empty(),
        "⚠ where the runner is, with no tree, the ctest round must be refused \
         before it runs; it ran {:?}\n{}",
        outside.argv,
        outside.log
    );
    assert!(
        outside.prepared.is_empty(),
        "⚠ where the runner is the gate prepared {:?}: the machine's own tree and \
         validator are not the gate's to make there\n{}",
        outside.prepared,
        outside.log
    );
    assert!(
        outside.log.contains("no configured CMake tree at build/"),
        "⚠ refused, but not for the reason under test:\n{}",
        outside.log
    );
}

/// A round runs only in the image its runner needs: the host gate refuses a
/// Swift casefile it is named, the Swift gate refuses a cargo one, and the Swift
/// gate runs a Swift round without the validator, which no Swift oracle needs.
///
/// The lane routes each matrix entry to the gate of its runner
/// (`every_runner_the_corpus_declares_is_provisioned_in_the_rounds_job`); this is
/// the other half, the gate refusing a round its image cannot run rather than
/// reporting the baseline it could not build as a defect in the tree.
#[test]
fn a_round_runs_only_in_the_image_its_runner_needs() {
    let swift = a_plain_casefile_of("swift");
    let cargo = a_cargo_casefile();
    const SWIFT_GATE_SCRIPT: &str = "scripts/gates/mutation-swift.sh";
    const SWIFT_IMAGE: &str = "tools/ci-images/swift/Containerfile";

    let host_named_swift = image_rounds(
        "scripts/gates/mutation-rounds.sh",
        Some(HOST_IMAGE),
        &[&swift],
    );
    assert!(
        !host_named_swift.ok && host_named_swift.argv.is_empty(),
        "⚠ the host gate ran a Swift round it cannot build: {:?}\n{}",
        host_named_swift.argv,
        host_named_swift.log
    );
    assert!(
        host_named_swift.log.contains("run in another image")
            && host_named_swift.log.contains("scripts/gate mutation-swift"),
        "⚠ refused, but without naming the gate that runs it:\n{}",
        host_named_swift.log
    );

    let swift_named_cargo = image_rounds(SWIFT_GATE_SCRIPT, Some(SWIFT_IMAGE), &[&cargo]);
    assert!(
        !swift_named_cargo.ok && swift_named_cargo.argv.is_empty(),
        "⚠ the Swift gate ran a cargo round its image does not hold: {:?}\n{}",
        swift_named_cargo.argv,
        swift_named_cargo.log
    );
    assert!(
        swift_named_cargo
            .log
            .contains("scripts/gate mutation-rounds."),
        "⚠ refused, but without naming the gate that runs it:\n{}",
        swift_named_cargo.log
    );

    let swift_round = image_rounds(SWIFT_GATE_SCRIPT, Some(SWIFT_IMAGE), &[&swift]);
    assert!(
        swift_round.ok,
        "⚠ the Swift gate failed on a Swift round:\n{}",
        swift_round.log
    );
    assert_eq!(
        swift_round.argv.len(),
        1,
        "⚠ one Swift casefile was named, so one round should have run: {:?}\n{}",
        swift_round.argv,
        swift_round.log
    );
    assert!(
        swift_round.prepared.is_empty(),
        "⚠ the Swift gate prepared {:?} for a Swift round, which needs neither a \
         CMake tree nor the validator\n{}",
        swift_round.prepared,
        swift_round.log
    );
}

/// Whether a casefile's rounds are cargo rounds: no ctest selector, because the
/// fixtures below deliberately carry no configured tree, and run by the gate as
/// itself, in the host image, which a Swift round is not ("Two gates over one
/// corpus" in scripts/gates/mutation-rounds.sh).
fn is_cargo_casefile(casefile: &str) -> bool {
    declared_runner(casefile) == "cargo"
}

/// A cargo casefile whose round the fixture above can reach.
fn a_cargo_casefile() -> String {
    casefiles()
        .into_iter()
        .find(|casefile| is_cargo_casefile(casefile) && declared_needs(casefile).is_empty())
        .expect("⚠ the corpus holds no cargo casefile that declares no service")
}

/// The lane's job carries a slice, and the slice reaches the harness.
///
/// This is the last link of the repair, and the quietest one to lose. The
/// matrix names a shard, the gate is handed it in `SCE_MUTATION_SHARD` — and
/// if the gate then called `scripts/mutate` without it, every job of a sharded
/// casefile would run the WHOLE casefile: the same cases measured N times, in
/// N jobs each of which reaches the 330-minute ceiling the sharding exists to
/// stay under. Eight rounds of dispatch 32803356117 ended exactly that way.
/// Nothing in the lane's output would say so.
#[test]
fn the_shard_the_lane_names_reaches_the_harness() {
    let casefile = a_cargo_casefile();

    let sharded = round_argv(&[&casefile], Some("2/3"));
    assert!(
        sharded.ok,
        "⚠ the gate failed while running the sharded round:\n{}",
        sharded.log
    );
    assert_eq!(
        sharded.argv.len(),
        1,
        "⚠ one casefile was named, so exactly one round should have run: \
         {:?}\n{}",
        sharded.argv,
        sharded.log
    );
    assert!(
        sharded.argv[0].contains("--shard 2/3"),
        "⚠ the gate ran the round without the slice it was handed. It called \
         `scripts/mutate {}` where `SCE_MUTATION_SHARD=2/3` was set, so this \
         job would measure the whole casefile — and so would every other job \
         of it.\n{}",
        sharded.argv[0],
        sharded.log
    );
    assert!(
        sharded.argv[0].contains(&casefile),
        "⚠ the round ran something other than the casefile it was named: {}\n{}",
        sharded.argv[0],
        sharded.log
    );

    // And the by-hand shape is unchanged: no variable, no option, whole file.
    // A gate that passed `--shard 1/1` unconditionally would work, but it
    // would put a slice in every ledger record and make every by-hand round
    // read as one shard of something.
    let whole = round_argv(&[&casefile], None);
    assert!(
        whole.ok,
        "⚠ the gate failed while running the unsharded round:\n{}",
        whole.log
    );
    assert!(
        !whole.argv[0].contains("--shard"),
        "⚠ a round nobody sharded was given a slice anyway: {}\n{}",
        whole.argv[0],
        whole.log
    );
}

/// A slice names one casefile: a lane job that holds several holds each whole.
///
/// Naming one alongside a wider selection would run the same slice NUMBER of
/// several different files — cases 5-8 of one and 5-8 of another — which is
/// never what a caller means and would be recorded as though each casefile had
/// been sharded deliberately.
#[test]
fn a_shard_named_over_more_than_one_casefile_is_refused() {
    let corpus: Vec<String> = casefiles()
        .into_iter()
        .filter(|casefile| is_cargo_casefile(casefile) && declared_needs(casefile).is_empty())
        .take(2)
        .collect();
    assert_eq!(
        corpus.len(),
        2,
        "⚠ the corpus has fewer than two cargo casefiles declaring no service, \
         so this test cannot name a selection wider than one"
    );

    let run = round_argv(&[&corpus[0], &corpus[1]], Some("1/2"));
    assert!(
        !run.ok,
        "⚠ the gate accepted one slice across two casefiles and ran {:?}\n{}",
        run.argv, run.log
    );
    assert!(
        run.argv.is_empty(),
        "⚠ the gate refused, but only after running {:?} — a round that was \
         measured under a slice nobody meant is worse than one that did not \
         run.\n{}",
        run.argv,
        run.log
    );
    assert!(
        run.log.contains("one slice of ONE casefile"),
        "⚠ refused, but not for the reason under test:\n{}",
        run.log
    );
}

/// A recorded `cmake` invocation that configures a tree rather than building
/// one.
fn is_configure(command: &str) -> bool {
    command.starts_with("cmake ") && !command.contains("--build")
}

/// The lane prepares the tree the rounds judge, by the same recipe the gates
/// judge it with.
///
/// Its sibling above asserts that the lane ASKS for a tree when the selection
/// needs one. This one asserts that what it then produces is a tree — and the
/// distinction is not academic: the lane got the asking right on 2026-08-17,
/// reached its own configure step for the first time in 34 commits, and went
/// red inside it.
///
/// Two independent defects were in that one step, and both are the same shape:
/// a recipe written out here instead of delegated.
///
///   * `cmake -S . -B build` with no generator built first. The configure
///     resolves `sce-codegen` and stops with a FATAL_ERROR without one
///     (`cmake/SCEFindCodegen.cmake`), so the step could not have worked on any
///     runner. Every sibling lane that configures this tree carries a "Build
///     sce-codegen" step; this one did not, and nothing said so because nothing
///     ran it.
///   * `-DCMAKE_BUILD_TYPE=Debug`, against the `RelWithDebInfo` every gate
///     requires — `sce_main_build_dir` refuses a tree configured any other way,
///     in as many words. The lane would have built a tree (with AddressSanitizer
///     on, per the configure's own log) that the gate it exists to serve would
///     then have rejected.
///
/// So the assertion is not "the step names a build type"; it is that the step's
/// configure IS the gates' configure, compared by running both. A recipe
/// restated here can drift from the one the gates use; a delegated one cannot.
///
/// Since ADR 0145 the preparation is the gate's own, run in its image (a tree
/// configured on the runner would name the runner's compilers), so what is run
/// here is the line of `scripts/gates/mutation-rounds.sh` that prepares it.
#[test]
fn the_lane_prepares_the_tree_the_rounds_judge() {
    let gate_script = fs::read_to_string(repo_root().join("scripts/gates/mutation-rounds.sh"))
        .expect("read the mutation-rounds gate");
    let step = gate_script
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .find(|l| l.starts_with("bash scripts/prepare_ctest_tree.sh"))
        .map(|l| format!("{}\n", l.trim_end_matches('\\').trim()))
        .expect("⚠ the gate no longer runs scripts/prepare_ctest_tree.sh, so nothing prepares the tree its ctest rounds need");

    let (lane, lane_log) = prepared_by(&step);
    // What the gates do when they need this tree, run the same way. The
    // comparison is between two executions rather than against a written-down
    // expectation, so it keeps holding through a change to the configure and
    // fails the moment the lane stops making the same call.
    let (gate, gate_log) = prepared_by("source scripts/gates/lib.sh\nsce_main_build_dir\n");

    let first_cmake = lane
        .iter()
        .position(|command| command.starts_with("cmake "))
        .unwrap_or_else(|| {
            panic!("⚠ the step ran no cmake at all, so it prepares nothing:\n{lane_log}")
        });
    assert!(
        lane[..first_cmake]
            .iter()
            .any(|command| command.contains("--bin sce-codegen")),
        "⚠ the step configures before anything builds sce-codegen. A runner's \
         checkout has no `target/`, the configure resolves the generator and \
         stops with a FATAL_ERROR without it, and that is the red this lane \
         carried on its first ctest push. Commands were: {lane:?}\n{lane_log}"
    );

    let lane_configure = lane.iter().find(|command| is_configure(command));
    let gate_configure = gate.iter().find(|command| is_configure(command));
    assert!(
        gate_configure.is_some(),
        "⚠ `sce_main_build_dir` configured nothing in a tree that has no \
         `build/`, so the comparison below would hold vacuously:\n{gate_log}"
    );
    assert_eq!(
        lane_configure, gate_configure,
        "⚠ the lane must configure the tree through `sce_main_build_dir`, not \
         with a recipe of its own. The gate refuses a tree configured any other \
         way — build type, `BUILD_TESTS`, `SCE_ENABLE_MESH` — so a second \
         recipe here builds something the rounds then decline to judge.\n\
         lane: {lane:?}\ngate: {gate:?}"
    );

    // Configured and not built: what a round builds is the round's to decide,
    // because only it knows which executables its tests run. A whole-tree build
    // here was 60 to 75 minutes of every C++ round job on run 39948952108, and
    // the attribution it once bought is the baseline's now — a baseline that
    // does not build stops the round with the build's own output.
    assert!(
        !lane
            .iter()
            .any(|command| command.starts_with("cmake --build")),
        "⚠ the lane builds the tree before the round has said what it runs. \
         `scripts/mutate` builds the closure of the selected tests itself, and a \
         whole-tree build first is the setup cost that put C++ rounds past the \
         lane's ceiling. Commands were: {lane:?}\n{lane_log}"
    );
}

/// The tree of a round compiles through the launcher that shows a warning, in
/// front of the compiler cache the lane handed over, whoever configured the tree
/// first: one a gate configured is told, and one made here is configured once.
#[test]
fn a_tree_a_gate_configured_is_given_the_launcher_that_shows_warnings() {
    let round = "bash scripts/prepare_ctest_tree.sh\n";
    let told = |commands: &[String]| -> Vec<String> {
        commands
            .iter()
            .filter(|command| command.contains("COMPILER_LAUNCHER="))
            .cloned()
            .collect()
    };
    let of_a_gate = "CMAKE_BUILD_TYPE:STRING=RelWithDebInfo\nCMAKE_GENERATOR:INTERNAL=Ninja\n";

    let (commands, log) = prepared_over(Some(of_a_gate), round);
    let configures = told(&commands);
    assert_eq!(configures.len(), 1, "{commands:?}\n{log}");
    for lang in ["C", "CXX"] {
        let launcher = format!(" -DCMAKE_{lang}_COMPILER_LAUNCHER=");
        let given = configures[0]
            .split_once(&launcher)
            .unwrap_or_else(|| panic!("no launcher for {lang}: {}", configures[0]))
            .1;
        let given = given.split(' ').next().expect("a value");
        assert!(
            given.ends_with("/scripts/lib/compile_showing_warnings.sh;/cache/sccache"),
            "the launcher of {lang} is {given}"
        );
    }

    // A tree made here is configured once, with the launcher in the environment.
    let (commands, log) = prepared_by(round);
    assert_eq!(told(&commands), Vec::<String>::new(), "{log}");
    assert_eq!(
        commands
            .iter()
            .filter(|command| command.starts_with("cmake "))
            .count(),
        1,
        "{commands:?}\n{log}"
    );
}

/// The intersection is exact because both sides are repository-relative paths
/// written by the same tooling. A prefix or substring match would pull in
/// every casefile under a directory somebody touched, which is how a
/// change-scoped gate quietly becomes an unconditional one.
///
/// The target is one whose resembling paths are of nothing a tree is made of:
/// a change under `sce-build/` rightly selects every round that mutates a
/// `<tree>:<path>` file (`a_tree_is_made_of`), so a resemblance there would
/// be selected by that rule and say nothing about how a path is matched.
#[test]
fn a_path_that_only_resembles_a_declared_target_selects_nothing() {
    let corpus = casefiles();
    let (target, parent, neighbour) = corpus
        .iter()
        .flat_map(|casefile| declared_targets(casefile))
        .filter(|target| tree_of_target(target).is_none())
        .find_map(|target| {
            let parent = Path::new(&target).parent()?.to_string_lossy().to_string();
            let neighbour = format!("{target}.orig");
            (!parent.is_empty() && !a_tree_is_made_of(&parent) && !a_tree_is_made_of(&neighbour))
                .then_some((target, parent, neighbour))
        })
        .expect("the corpus declares a target outside what any tree is made of");

    let (ok, chosen, log) = selection_for(&[&parent, &neighbour]);

    assert!(ok, "the gate failed while choosing:\n{log}");
    assert!(
        chosen.is_empty(),
        "⚠ `{parent}` and `{neighbour}` are not `{target}`, and matching them \
         would make one edit anywhere under a directory pull in every casefile \
         that declares a file there: {chosen:?}"
    );
}

/// What git answers in a repository a test made, under an identity of its own.
fn fixture_git(at: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=fixture"])
        .args(["-c", "user.email=fixture@example.invalid"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(at)
        .output()
        .expect("git runs in the fixture");
    assert!(
        out.status.success(),
        "git {args:?} failed in the fixture: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A declared target moved elsewhere is a change to the casefile that names it,
/// whether the move is committed or still staged.
///
/// Asked of the range the gate derives for itself, from the upstream to the
/// working tree. git names a moved file by its new path alone unless it is told
/// not to look for moves, and the casefile declares the path it left: its anchor
/// is gone, and the round that would say so was the one not selected.
#[test]
fn a_declared_target_moved_elsewhere_selects_its_casefile() {
    let dir = gate_fixture();
    let corpus = casefiles();
    let (casefile, target) = corpus
        .iter()
        .find_map(|casefile| {
            declared_targets(casefile)
                .into_iter()
                .find(|target| {
                    tree_of_target(target).is_none()
                        && !a_tree_is_made_of(target)
                        && !dir.path().join(target).exists()
                })
                .map(|target| (casefile, target))
        })
        .expect("a casefile declares a target the fixture does not hold yet");

    let held = dir.path().join(&target);
    fs::create_dir_all(held.parent().expect("a parent")).expect("create the target's directory");
    fs::write(&held, "a text that is the same wherever it stands\n").expect("write the target");
    fs::create_dir(dir.path().join("moved")).expect("create the directory it moves to");
    fixture_git(dir.path(), &["add", "-A"]);
    fixture_git(
        dir.path(),
        &["commit", "-q", "-m", "the target in its place"],
    );
    fixture_git(dir.path(), &["branch", "upstream"]);
    fixture_git(dir.path(), &["branch", "-q", "--set-upstream-to=upstream"]);
    fixture_git(dir.path(), &["mv", &target, "moved/elsewhere.txt"]);

    for state in ["staged", "committed"] {
        if state == "committed" {
            fixture_git(dir.path(), &["commit", "-q", "-m", "the target moved"]);
        }
        let out = gate_shell()
            .arg("scripts/gates/mutation-rounds.sh")
            .current_dir(dir.path())
            .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
            // A landing derives no range and runs the corpus.
            .env_remove("SCE_GATE_LANDING")
            .output()
            .expect("run the gate");
        let log = String::from_utf8_lossy(&out.stderr).to_string();
        assert!(
            out.status.success(),
            "the gate failed while choosing:\n{log}"
        );
        let chosen = report(&String::from_utf8_lossy(&out.stdout));
        assert!(
            chosen.contains_key(casefile),
            "⚠ `{target}` was moved ({state}), and `{casefile}`, which edits it, \
             was not selected: the change was listed by the file's new path \
             alone. Chosen: {chosen:?}\n{log}"
        );
        assert!(
            chosen.len() < corpus.len(),
            "the gate resolved no range and ran the corpus, so this measured no \
             selection:\n{log}"
        );
    }
}

/// The lane's own listing of a change, which it hands the gate, names both
/// paths of a file that moved.
///
/// The step is executed as the workflow spells it, with the values of a pull
/// request: a gate that reads the set rightly selects nothing for a path the
/// lane left out of it.
#[test]
fn the_lane_lists_both_paths_of_a_file_that_moved() {
    let workflow = fs::read_to_string(repo_root().join(".github/workflows/mutation-rounds.yml"))
        .expect("read the mutation-rounds workflow");
    let dir = tempdir().expect("tempdir");
    fixture_git(dir.path(), &["init", "-q"]);
    fs::create_dir(dir.path().join("left")).expect("create the directory it leaves");
    fs::create_dir(dir.path().join("came")).expect("create the directory it comes to");
    fs::write(
        dir.path().join("left/place.txt"),
        "a text that is the same wherever it stands\n",
    )
    .expect("write the file");
    fixture_git(dir.path(), &["add", "-A"]);
    fixture_git(dir.path(), &["commit", "-q", "-m", "a file in its place"]);
    let base = fixture_git(dir.path(), &["rev-parse", "HEAD"]);
    fixture_git(dir.path(), &["mv", "left/place.txt", "came/place.txt"]);
    fixture_git(dir.path(), &["commit", "-q", "-m", "the file moved"]);
    let tip = fixture_git(dir.path(), &["rev-parse", "HEAD"]);

    let script = [
        ("github.event_name", "pull_request"),
        ("github.event.pull_request.base.sha", base.as_str()),
        ("github.sha", tip.as_str()),
        ("github.repository", "unused"),
        ("github.ref_name", "unused"),
        ("github.event.before", "unused"),
    ]
    .iter()
    .fold(run_body(&workflow, "changed"), |script, (name, value)| {
        script.replace(&format!("${{{{ {name} }}}}"), value)
    });
    assert!(
        !script.contains("${{"),
        "⚠ the step reads a workflow expression this test gives no value, so it \
         would run another string than CI does:\n{script}"
    );
    let step = dir.path().join("step.sh");
    fs::write(&step, script).expect("write the step script");
    let github_output = dir.path().join("github_output");
    fs::write(&github_output, "").expect("create the outputs file");
    let out = gate_shell()
        .arg("-e")
        .arg(&step)
        .current_dir(dir.path())
        .env("GITHUB_OUTPUT", &github_output)
        .output()
        .expect("run the workflow's step");
    assert!(
        out.status.success(),
        "the step failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let listed = fs::read_to_string(dir.path().join("changed.txt"))
        .expect("the step resolved the range and wrote the change set");
    assert_eq!(
        listed.lines().collect::<BTreeSet<_>>(),
        BTreeSet::from(["left/place.txt", "came/place.txt"]),
        "⚠ a file that moved is a change to the path it left as much as to the one \
         it came to"
    );
}

/// The one function in the Rust test harness that asserts the W3C BasicHTTP
/// fixture server is reachable, and panics with instructions when it is not
/// (`backends/rust/tests/src/harness.rs`). A test that calls it cannot pass
/// without a listener on the fixture endpoint, so a round over such a suite
/// needs one started for it.
///
/// Matched as a CALL — the name followed by its open paren — rather than as a
/// bare mention. The first shape of this scan looked for the name alone and
/// flagged `mutation_rounds_selection.cases`, whose oracle is THIS file, which
/// mentions the name in the line below. A scanner that cannot tell a call from
/// the string it searches for reports itself.
const HTTP_HARNESS_ENTRY: &str = "setup_http_test";

/// A suite that cannot pass without the W3C fixture server says so, so the gate
/// can start one.
///
/// The requirement is invisible in a selector. `--test send_namelist_over_http`
/// names a target, not a socket, and the only place the socket appears is
/// inside the test's own source — where nothing choosing rounds ever looks. So
/// `send_namelist_reaches_the_form.cases` was authored on a machine that had
/// the server up from an earlier gate, and went red in CI on every run it ever
/// had: `baseline is not green (1 failing)`, which is the harness reporting the
/// guard's panic as an ordinary failing test. Two CI runs and 34 hours before
/// anybody read past the verdict to the socket.
///
/// Asserted from the ORACLE side rather than from a list of casefile names,
/// because a list would be the same missing-declaration failure with an extra
/// place to forget it. The oracle is the test that noticed — the file the
/// harness already resolves through `cargo metadata` — and whether it calls the
/// harness entry above is a fact about that file, not about anybody's memory.
///
/// What it does not reach, stated rather than discovered later: a suite that
/// talks to the server from a module the selector pulls in rather than from the
/// oracle's own source. The floor below is what keeps that from silently
/// becoming "no casefile needs anything" — a scan that matches nothing is
/// indistinguishable from a corpus that is clean.
#[test]
fn a_casefile_whose_suite_needs_the_http_fixture_declares_it() {
    let mut needing: Vec<String> = Vec::new();
    let mut undeclared: Vec<(String, String)> = Vec::new();

    let call = format!("{HTTP_HARNESS_ENTRY}(");
    for casefile in casefiles() {
        let Some(oracle) = declared_oracles(&casefile).into_iter().find(|oracle| {
            oracle.ends_with(".rs")
                && fs::read_to_string(repo_root().join(oracle))
                    .map(|src| src.contains(&call))
                    .unwrap_or(false)
        }) else {
            continue;
        };
        needing.push(casefile.clone());
        if !declared_needs(&casefile)
            .iter()
            .any(|service| service == "http-fixture")
        {
            undeclared.push((casefile, oracle));
        }
    }

    assert!(
        !needing.is_empty(),
        "⚠ no casefile in the corpus resolves an oracle that calls \
         `{HTTP_HARNESS_ENTRY}`, so this test asserted nothing. Either the \
         harness entry was renamed — re-aim `HTTP_HARNESS_ENTRY` at whatever \
         asserts the server is reachable now — or `declared_oracles` stopped \
         resolving cargo oracles to paths, which would blind the change-set \
         intersection at the same stroke."
    );

    assert!(
        undeclared.is_empty(),
        "⚠ {} casefile(s) drive a suite that calls `{HTTP_HARNESS_ENTRY}` and do \
         not declare `mutation_needs http-fixture`: {undeclared:?}\n\
         Without the declaration nothing starts the W3C fixture server for the \
         round, the suite's own guard refuses for want of a socket, and the \
         round reports `baseline is not green` — a true verdict about the wrong \
         thing, which is what this casefile's first two CI runs both said.",
        undeclared.len()
    );
}

/// A stand-in for the W3C BasicHTTP fixture server, put where the gate looks
/// for the real one. It records that it is up, un-records it when stopped, and
/// binds no port.
///
/// The port is the reason it is a stand-in. This test runs inside `cargo test
/// --workspace`, which the `workspace-tests` gate runs with a real fixture
/// server already up and its port exported in `SCE_W3C_HTTP_PORT`: a second
/// server told that port would refuse to bind. What is under test is whether
/// the gate PROVISIONS a declared service around the round that declared it,
/// not the service's HTTP.
///
/// The marker is written at start and removed on the way out, which is what
/// makes "was the service up while THIS round ran" a fact the round reads
/// rather than a claim about the gate's source. The ceiling is what keeps a
/// stand-in the gate forgot to stop from outliving the tree it was written
/// into.
const STANDIN_SERVICE: &str = r#"
const fs = require('fs');
const http = require('http');
const marker = process.env.SCE_ROUND_SERVICE_MARKER;
const stop = () => {
    try { fs.unlinkSync(marker); } catch (err) { /* already stopped */ }
    process.exit(0);
};
process.on('SIGTERM', stop);
process.on('SIGINT', stop);
// ANY exit removes the marker, not just a signalled one. A stand-in that died
// on its own — losing a bind, say — used to leave the file behind, and the
// round after it then read "the service is still up": a true statement about
// a process that was already gone, and a diagnosis that costs an hour.
process.on('exit', () => { try { fs.unlinkSync(marker); } catch (err) { /* already gone */ } });
// Loudly, so the gate's log says what happened instead of the next round
// inheriting a mystery.
process.on('uncaughtException', (err) => { console.error(`standin: ${err.message}`); process.exit(1); });
// The marker BEFORE the ready line, so a caller that waits for the line has
// thereby waited for the marker too.
fs.writeFileSync(marker, `${process.pid}\n`);
// The gate waits for `[READY] port=<n>` on this process's own output and
// exports <n> as the port, because that line is the readiness the real
// server signals. A stand-in that only listened answered a question the gate
// no longer asks, and every round then failed on the gate's 30s deadline.
// `'localhost'`, spelled exactly as the real server spells it, so the port the
// line names is one a round dialing `localhost` reaches. Port 0 is what the
// gate passes when its caller named none; the line names the port the kernel
// chose, not the one asked for.
const server = http.createServer((req, res) => { res.writeHead(200); res.end('standin'); });
server.listen(Number(process.argv[2] || 0), 'localhost', () => {
    console.log(`[READY] port=${server.address().port}`);
});
setTimeout(stop, 60000);
"#;

/// What each round saw of the service the gate was meant to provision for it,
/// and whether anything was left running afterwards.
struct RoundsRun {
    ok: bool,
    /// One `(casefile, "up" | "down")` per round, in the order they ran.
    observed: Vec<(String, String)>,
    service_outlived_the_run: bool,
    log: String,
}

/// Run the gate over the named rounds and record, from INSIDE each round,
/// whether the declared service was up while that round ran.
///
/// The rounds are stood in for; the gate is not. A real round is a rebuild plus
/// a suite run — 139s for the cheapest cargo casefile in this corpus — and what
/// is under test is which rounds the gate wraps in a service, not what any
/// round concludes. Every DECLARATION query still reaches the real harness:
/// `needs` is read out of `scripts/mutate --declares`, and a stand-in answering
/// that would be this test writing both sides of the answer.
///
/// A copy under a fresh index rather than the checkout, for the reason
/// `selection_without_a_cmake_tree` gives: the gate enumerates its corpus with
/// `git ls-files`, so the tree has to be a repository — and this one must not
/// carry the `build/` that would let a ctest round past the precondition.
fn rounds_observed(rounds: &[&str]) -> RoundsRun {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    for entry in GATE_TREE {
        let dest = root.join(entry);
        fs::create_dir_all(dest.parent().expect("a parent")).expect("create the fixture tree");
        copy_tree(&repo_root().join(entry), &dest);
    }
    assert!(
        !root.join("build/CMakeCache.txt").exists(),
        "this tree was supposed to be the one without a CMake cache"
    );

    // The real harness moved aside, with a stand-in in its place that answers a
    // ROUND and delegates every query. `--declares` is where the `needs` key is
    // produced, so it has to stay the real one: a case that stops emitting the
    // key must still reach the gate through this fixture.
    let harness = root.join("scripts/mutate-under-test");
    fs::rename(root.join("scripts/mutate"), &harness).expect("move the harness aside");
    let marker = root.join("service.pid");
    let observed = root.join("rounds.tsv");
    write_shim(
        &root.join("scripts/mutate"),
        &format!(
            "if [[ \"${{1:-}}\" == -* ]]; then exec '{harness}' \"$@\"; fi\n\
             if [[ -e \"$SCE_ROUND_SERVICE_MARKER\" ]]; then state=up; else state=down; fi\n\
             printf '%s\\t%s\\n' \"$1\" \"$state\" >> \"$SCE_ROUND_OBSERVED\"\n",
            harness = harness.display()
        ),
    );

    fs::create_dir_all(root.join("tests/w3c")).expect("create the fixture's service directory");
    fs::write(
        root.join("tests/w3c/standalone_http_server.js"),
        STANDIN_SERVICE,
    )
    .expect("write the stand-in service");
    // The REAL endpoint owner, not a stand-in. `sce_gate_http_fixture_server`
    // resolves where the listener answers by reading this header
    // (§scxml-C-2-3), and refuses rather than defaulting when it cannot — so a
    // fixture tree that carries the service but not the fact the service is
    // addressed by fails the gate before any round runs. Copied rather than
    // written here because a second spelling of the endpoint is the thing
    // `http-endpoint-ssot` exists to refuse.
    fs::copy(
        repo_root().join("tests/w3c/basic_http_test_endpoint.h"),
        root.join("tests/w3c/basic_http_test_endpoint.h"),
    )
    .expect("copy the endpoint owner");

    for args in [vec!["init", "-q"], vec!["add", "-A"]] {
        let out = Command::new("git")
            .args(&args)
            .current_dir(root)
            .output()
            .expect("prepare the fixture index");
        assert!(out.status.success(), "git {args:?} failed in the fixture");
    }

    let mut command = gate_shell();
    where_the_runner_is(&mut command);
    let out = command
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(root)
        .env("SCE_MUTATION_ROUNDS", rounds.join(","))
        .env("SCE_ROUND_SERVICE_MARKER", &marker)
        .env("SCE_ROUND_OBSERVED", &observed)
        // A port of this test's OWN, because the port `workspace-tests`
        // exported is already held when this runs: that gate starts a
        // gate-wide fixture server and exports its port, and this test executes
        // another gate inside that one, which would inherit the variable. The
        // stand-in then loses the bind, dies before anything signals it, and
        // leaves its marker behind — which reads as "the service was still up
        // for the round after", a true statement about the wrong thing.
        // `sce_http_endpoint_port` honours this variable: it is what names the
        // endpoint's port, which has no default.
        .env("SCE_W3C_HTTP_PORT", "18080")
        // The selection is settled by the variable above; a dry run would stop
        // the gate before the loop this test is about, and a change set left in
        // a developer's environment would choose a different set of rounds.
        // Both are cleared by `gate_shell`, along with the shard — which is the
        // one this site was measured leaking on 2026-08-30.
        .output()
        .expect("run the gate");

    let service_outlived_the_run = marker.exists();
    if service_outlived_the_run {
        // Reaped here rather than left to the stand-in's own ceiling: the
        // assertion below is about to fail, and a failing test must not leave a
        // process behind to explain.
        if let Ok(pid) = fs::read_to_string(&marker) {
            let _ = Command::new("kill").arg(pid.trim()).status();
        }
    }

    RoundsRun {
        ok: out.status.success(),
        observed: fs::read_to_string(&observed)
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let (casefile, state) = line.split_once('\t').unwrap_or_else(|| {
                    panic!("⚠ every round line must be `casefile<TAB>state`; got {line:?}")
                });
                (casefile.to_string(), state.to_string())
            })
            .collect(),
        service_outlived_the_run,
        log: format!(
            "--- stdout ---\n{}\n--- stderr ---\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    }
}

/// The declaration reaches something that acts on it — measured by running the
/// gate and asking the rounds what was up while they ran.
///
/// The half above proves a casefile SAYS what it needs; this proves the gate
/// provides it, and provides it around one round rather than around the whole
/// run. Neither implies the other: a declaration nothing reads is a comment,
/// and a gate that started a server unconditionally would break the ctest
/// rounds beside it, whose C11 entries bring up their own listener on the same
/// port through the `w3c_c_http_server` CMake fixture and whose C++ W3C runner
/// binds it directly.
///
/// This was a source scan first — `lib.sh` defines the scoped helper, the gate
/// reads the `needs` key, the gate mentions the helper — and the corpus
/// measured what that was worth. `the gate reads the service and provisions
/// nothing` deletes the two lines that wrap the round, and the scan kept
/// passing: the helper's NAME survives the deletion, in the comment three lines
/// above it. SURVIVED 0/11 red, CI run 32540592390. A check that greps for a
/// name cannot tell a call from the prose describing it, and this file has now
/// been on both sides of that mistake — `HTTP_HARNESS_ENTRY` above matches a
/// call for the same reason.
///
/// So the observation is made from inside the rounds. Three of them: one before
/// the declaring round, the declaring round, one after. `down, up, down` is the
/// whole clause — the service is not up before the round that asked for it, is
/// up while that round runs, and is down again by the next — and no arrangement
/// of source text produces it without the gate actually starting and stopping a
/// process.
#[test]
fn the_gate_starts_the_declared_service_for_that_round_and_no_other() {
    let corpus = casefiles();
    assert!(
        corpus.len() >= 20,
        "the sweep found only {} casefile(s), so this test is not measuring \
         the corpus it claims to",
        corpus.len()
    );

    let needs_of: BTreeMap<String, Vec<String>> = corpus
        .iter()
        .map(|casefile| (casefile.clone(), declared_needs(casefile)))
        .collect();

    // Cargo rounds throughout: the fixture has no configured CMake tree on
    // purpose, and the gate refuses a ctest round for that before it reaches
    // the loop under test — a refusal is exit 3, not a verdict.
    let declaring = corpus
        .iter()
        .find(|casefile| {
            needs_of[*casefile]
                .iter()
                .any(|need| need == "http-fixture")
                && is_cargo_casefile(casefile)
        })
        .unwrap_or_else(|| {
            panic!(
                "⚠ no cargo casefile in the corpus declares `mutation_needs \
                 http-fixture`, so this test asserted nothing. Either the \
                 declaration was dropped — `send_namelist_reaches_the_form.cases` \
                 carried it — or the service vocabulary moved and this test has \
                 to be re-aimed at whatever names an outside service now."
            )
        })
        .clone();
    let controls: Vec<String> = corpus
        .iter()
        .filter(|casefile| needs_of[*casefile].is_empty() && is_cargo_casefile(casefile))
        .take(2)
        .cloned()
        .collect();
    assert_eq!(
        controls.len(),
        2,
        "⚠ the corpus has fewer than two cargo casefiles that declare no \
         service, so the rounds either side of the declaring one cannot be \
         chosen and the scoping half of this test would assert nothing."
    );

    let order = vec![
        controls[0].as_str(),
        declaring.as_str(),
        controls[1].as_str(),
    ];
    let run = rounds_observed(&order);

    assert!(
        run.ok,
        "⚠ the gate failed while running the rounds:\n{}",
        run.log
    );
    let ran: Vec<&str> = run
        .observed
        .iter()
        .map(|(casefile, _)| casefile.as_str())
        .collect();
    assert_eq!(
        ran, order,
        "⚠ the gate must run every round it was named, in order. Anything else \
         and the states below belong to rounds other than the ones this test \
         chose:\n{}",
        run.log
    );

    assert_eq!(
        run.observed[1].1, "up",
        "⚠ `{declaring}` declares `mutation_needs http-fixture` and its round \
         ran with the service down. That is the defect exactly: the requirement \
         is knowable everywhere and acted on nowhere. The round then reaches \
         its baseline, the suite's own guard refuses for want of a socket, and \
         the harness reports `baseline is not green (1 failing)` — a true \
         verdict about the wrong thing, which is what this casefile's first two \
         CI runs both said.\n{}",
        run.log
    );
    assert_eq!(
        run.observed[0].1, "down",
        "⚠ the service was already up for `{}`, which declares none. A gate-wide \
         `sce_gate_http_fixture_server` does that, and it is why the scoped form \
         exists: the ctest rounds beside these bind the endpoint themselves and \
         fail against a listener already held.\n{}",
        controls[0], run.log
    );
    assert_eq!(
        run.observed[2].1, "down",
        "⚠ the service was still up for `{}`, the round AFTER the one that \
         declared it. `sce_gate_with_http_fixture_server` must stop it — and \
         `wait` for it — before the loop's next turn, or the port is still held \
         when a ctest round tries to bind it.\n{}",
        controls[1], run.log
    );
    assert!(
        !run.service_outlived_the_run,
        "⚠ the gate exited with the service it started still running. A fixture \
         server that outlives its gate is what the next suite trips over, which \
         is why the start arms an exit cleanup as well as the scoped stop.\n{}",
        run.log
    );
}

// ── Declaring the corpus in one call ───────────────────────────────
//
// `scripts/mutate --declares` takes several casefiles and declares them in one
// process. The gate depends on it for its cost — 169 starts at about half a
// second each was most of what this binary's unmutated baseline spent — and the
// tests below are what stop the saving from being a different answer.

/// A casefile the harness accepts, declaring one cargo selector and one target,
/// for the fixtures below.
const MINIMAL_CASEFILE: &str = "\
mutation_tests -p sce-repository-tests --test mutation_rounds_selection
mutation_targets scripts/mutate
mutation_case \"a case\" <<'PY'
edit(\"scripts/mutate\", \"a\", \"b\")
PY
";

/// The harness's own words for a declaration, unparsed.
fn declares_raw(casefiles: &[&str]) -> std::process::Output {
    Command::new("scripts/mutate")
        .arg("--declares")
        .args(casefiles)
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --declares")
}

/// One call over several casefiles prints exactly what one call each prints.
///
/// The whole corpus was compared this way when the batch was written — 169
/// casefiles, old harness against new, byte for byte — and that comparison is
/// too slow to run in a binary that every mutation case runs again. A spread
/// across the corpus is not: it takes in both runners, a casefile that needs a
/// service, and casefiles from the front, middle and back of the listing, which
/// is where a state leaking from one declaration into the next would show.
#[test]
fn one_call_declares_several_casefiles_exactly_as_one_call_each_would() {
    let corpus = casefiles();
    let mut sample: BTreeSet<String> = corpus
        .iter()
        .step_by((corpus.len() / 10).max(1))
        .cloned()
        .collect();
    sample.extend(corpus.iter().find(|c| declares_ctest(c)).cloned());
    sample.extend(
        corpus
            .iter()
            .find(|c| !declared_needs(c).is_empty())
            .cloned(),
    );
    let sample: Vec<String> = sample.into_iter().collect();
    assert!(
        sample.len() >= 8,
        "only {} casefile(s) sampled, so a leak between declarations has little to leak into",
        sample.len()
    );

    let mut expected = String::new();
    for casefile in &sample {
        let single = declares_raw(&[casefile]);
        assert!(single.status.success(), "{casefile} did not declare alone");
        expected.push_str(&format!(
            "casefile\t{casefile}\n{}",
            String::from_utf8_lossy(&single.stdout)
        ));
    }

    let refs: Vec<&str> = sample.iter().map(String::as_str).collect();
    let batch = declares_raw(&refs);
    assert!(
        batch.status.success(),
        "the batch did not declare:\n{}",
        String::from_utf8_lossy(&batch.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&batch.stdout),
        expected,
        "⚠ declaring several casefiles in one process must print what declaring \
         each in a process of its own prints, introduced by a `casefile` line. \
         Anything else is the batch saying something about a casefile that the \
         casefile does not say about itself."
    );
}

/// A casefile that cannot be declared stops the batch, and is named.
///
/// The gate's contract is that a declaration it cannot read is a stop, not a
/// casefile quietly missing from the selection — "the silent coverage loss the
/// gate exists to remove". With one call per casefile the gate knew which file
/// failed because it had asked about it; with one call for all of them the
/// harness has to say so, and has to stop rather than carry on past it.
///
/// The broken casefile misspells a declaration. Sourced with `-e` that kills the
/// declaration at the typo; with `-e` ignored it would be skipped and the
/// casefile declared without that line, which is the failure this guards: a
/// shell rule — `-e` does not apply on the left of `||` — made it reachable.
#[test]
fn a_casefile_that_cannot_be_declared_stops_the_batch_and_is_named() {
    let dir = tempdir().expect("tempdir");
    let good = dir.path().join("good.cases");
    let broken = dir.path().join("broken.cases");
    let after = dir.path().join("after.cases");
    fs::write(&good, MINIMAL_CASEFILE).expect("write the good casefile");
    fs::write(&after, MINIMAL_CASEFILE).expect("write the casefile after");
    fs::write(
        &broken,
        "mutation_tests -p sce-repository-tests --test mutation_rounds_selection\n\
         mutation_targest scripts/mutate\n\
         mutation_targets scripts/mutate\n",
    )
    .expect("write the broken casefile");

    let (good_s, broken_s, after_s) = (
        good.to_str().expect("utf-8"),
        broken.to_str().expect("utf-8"),
        after.to_str().expect("utf-8"),
    );
    let out = declares_raw(&[good_s, broken_s, after_s]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert!(
        !out.status.success(),
        "⚠ a casefile with a misspelled declaration was declared anyway:\n{stdout}"
    );
    assert!(
        stderr.contains(broken_s),
        "⚠ the failure must name the casefile it is about, since the caller asked \
         about all of them at once:\n{stderr}"
    );
    assert!(
        stdout.contains(&format!("casefile\t{good_s}")),
        "the casefile before the broken one was declared and must be in the output:\n{stdout}"
    );
    assert!(
        !stdout.contains(&format!("casefile\t{after_s}")),
        "⚠ the batch carried on past a casefile it could not declare:\n{stdout}"
    );
}

/// Casefiles declared in one process share nothing, and list a path once.
///
/// Sharing a process is safe only because each casefile is declared in a
/// subshell that starts from the same blank state. If one casefile's targets
/// reached the next, the gate would select rounds for changes to files their
/// casefile never named. And a path named twice, or named as nothing at all,
/// reaches the snapshot and the hash list the restore is checked against — the
/// reason the list is de-duplicated and the blank entry dropped.
#[test]
fn casefiles_declared_in_one_process_share_nothing_and_list_each_path_once() {
    let dir = tempdir().expect("tempdir");
    let first = dir.path().join("first.cases");
    let second = dir.path().join("second.cases");
    fs::write(
        &first,
        "mutation_tests -p sce-repository-tests --test mutation_rounds_selection\n\
         mutation_targets only/in/the/first.rs \"\" \"  \" only/in/the/first.rs\n\
         mutation_case \"a case\" <<'PY'\npass\nPY\n",
    )
    .expect("write the first casefile");
    fs::write(
        &second,
        "mutation_tests -p sce-repository-tests --test mutation_rounds_selection\n\
         mutation_targets only/in/the/second.rs\n\
         mutation_case \"a case\" <<'PY'\npass\nPY\n\
         mutation_case \"another\" <<'PY'\npass\nPY\n",
    )
    .expect("write the second casefile");

    let both = declarations_of(&[
        first.to_str().expect("utf-8").to_string(),
        second.to_str().expect("utf-8").to_string(),
    ]);
    let first_d = &both[first.to_str().expect("utf-8")];
    let second_d = &both[second.to_str().expect("utf-8")];

    assert_eq!(
        first_d.targets,
        vec!["only/in/the/first.rs".to_string()],
        "⚠ a path named twice and two blank entries must come out as the one path"
    );
    assert_eq!(
        second_d.targets,
        vec!["only/in/the/second.rs".to_string()],
        "⚠ the second casefile declared something the first one named: a \
         declaration leaked between casefiles in the same process"
    );
}

/// The gate declares the corpus by asking the harness ONCE.
///
/// A recording wrapper stands in front of the harness in a copy of the tree and
/// the gate is run dry over the whole corpus. This is the structure the saving
/// rests on, and the one thing a correct answer cannot show: a gate that went
/// back to one call per casefile would select exactly the same rounds, only
/// 169 times slower, and every other test here would stay green.
#[test]
fn the_gate_declares_the_corpus_in_one_call() {
    let dir = gate_fixture();
    let scripts = dir.path().join("scripts");
    fs::rename(scripts.join("mutate"), scripts.join("mutate.real")).expect("move the harness");
    write_shim(
        &scripts.join("mutate"),
        "printf '%s\\n' \"$*\" >> \"$SCE_SHIM_LOG\"\n\
         exec \"$(dirname \"$0\")/mutate.real\" \"$@\"\n",
    );
    let log = dir.path().join("mutate-calls.log");

    let out = gate_shell()
        .arg("scripts/gates/mutation-rounds.sh")
        .current_dir(dir.path())
        .env("SCE_MUTATION_ROUNDS", "all")
        .env("SCE_MUTATION_ROUNDS_DRY_RUN", "1")
        .env("SCE_SHIM_LOG", &log)
        .output()
        .expect("run the gate");
    assert!(
        out.status.success(),
        "the gate failed in the recording fixture:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let calls: Vec<String> = fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.split_whitespace().next() == Some("--declares"))
        .map(str::to_string)
        .collect();
    assert_eq!(
        calls.len(),
        1,
        "⚠ the gate asked the harness for declarations {} times. It must ask once, \
         for the whole corpus: each call is a process start and a pass over the \
         workspace, and 169 of them are what this lane's selection test paid for \
         until 2026-10-01.\n{calls:?}",
        calls.len()
    );
    assert_eq!(
        calls[0].split_whitespace().count(),
        1 + casefiles().len(),
        "⚠ the one call must carry every tracked casefile, or the casefiles left \
         out are never selected and nothing says so"
    );
}

/// A `-p` that names no package falls back to the whole workspace.
///
/// The oracle resolution reads the workspace's test sources once and each
/// casefile looks its selector up in that table. The lookup's scoping rule is
/// older than the table and is kept exactly: a selector with no `-p`, or one
/// that names only packages the workspace does not have, reaches every member.
#[test]
fn a_selector_naming_no_package_is_resolved_across_the_workspace() {
    let dir = tempdir().expect("tempdir");
    let casefile = dir.path().join("no-such-package.cases");
    fs::write(
        &casefile,
        "mutation_tests -p no_such_package_in_this_workspace --test mutation_rounds_selection\n\
         mutation_targets scripts/mutate\n\
         mutation_case \"a case\" <<'PY'\npass\nPY\n",
    )
    .expect("write the casefile");
    let path = casefile.to_str().expect("utf-8").to_string();

    let declared = declarations_of(std::slice::from_ref(&path));
    assert!(
        declared[&path]
            .oracles
            .iter()
            .any(|oracle| oracle == "sce-repository-tests/tests/mutation_rounds_selection.rs"),
        "⚠ a selector naming a package this workspace lacks must still find its \
         test target in the member that has it. Oracles: {:?}",
        declared[&path].oracles
    );
}
