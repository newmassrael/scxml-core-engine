// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The mutation harness tells the truth about its own verdicts.
//
// Two halves. `scripts/mutate --check` refuses the shapes a dead mutation
// case takes, and the parsers in `scripts/lib/mutation_failures.sh` name the
// tests a CAUGHT verdict is made of. Both are checked here against inputs
// built to break them, because both are the kind of code whose failure looks
// exactly like success: a refusal that stopped refusing reads as a clean
// corpus, and a parser that stopped matching reads as a verdict with nothing
// to attribute.
//
// The gate `mutation-cases` runs that mode over every casefile in
// `sce-build/tests/mutations/` on every push, and a gate is only worth its
// runtime if it can turn red. This file is where that is established: each
// case below hands the harness a casefile built to be broken in exactly one
// way and requires a non-zero exit naming that way, plus one built to be
// sound and required to pass.
//
// The shapes are not invented. Every one of them was found in the corpus the
// first time the mode ran:
//
//   - an anchor that matches several places, so `edit()`'s "replace the
//     first" was aiming at whichever backend happened to appear earliest in
//     `sce_codegen.rs` — three cases in two files, one of them the pair whose
//     anchor closed two `format!` calls where the cases meant one each;
//   - a selector whose `--lib` this check first rejected outright, because
//     cargo reports a library target under its crate type (`rlib`) rather
//     than under the word `lib`. That was a defect in the checker, and it is
//     pinned below so the checker cannot reacquire it.
//
// The fixtures are self-contained: each declares a target inside its own
// temporary directory, so nothing here edits the repository, and a run that
// dies half way cannot leave a mutation in the tree.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_gen_toolchain::toolchain;
use tempfile::{tempdir, TempDir};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package has a parent directory")
        .to_path_buf()
}

/// The line every fixture uses to name a suite that exists.
///
/// A real selector, because the mode resolves it: `cargo metadata` has to
/// find the package, the feature and the target. A fixture naming an
/// imaginary one would fail for that reason instead of the reason it is
/// written to test.
const LIVE_SELECTOR: &str = "mutation_tests -p sce-build --features cli --lib";

struct Fixture {
    _dir: TempDir,
    casefile: PathBuf,
    target: PathBuf,
}

/// A casefile and the file it studies, in a directory of their own.
///
/// `target_body` is written verbatim, and `cases` is appended to the
/// declarations, so a test spells only what it is about. `TARGET` in a case
/// body stands for the subject's path — the fixture knows it and the test
/// should not have to.
fn fixture(target_body: &str, cases: &str) -> Fixture {
    fixture_with_selector(LIVE_SELECTOR, target_body, cases)
}

fn fixture_with_selector(selector: &str, target_body: &str, cases: &str) -> Fixture {
    let dir = tempdir().expect("temp dir");
    let target = dir.path().join("subject.txt");
    fs::write(&target, target_body).expect("write the subject");

    // The oracle side of the declaration, which the harness requires of every
    // casefile: a selector says which suite runs, never which file holds the
    // assertions, so a casefile that names none leaves its verdicts unwatched
    // when that file is weakened. A `--lib` selector — what these fixtures use
    // — derives nothing, so it is spelled. A stand-in file rather than the
    // subject, because naming the subject would make the two sides of the
    // verdict one file and quietly rob every test below of the distinction.
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");
    let oracle_path = oracle.display().to_string();

    let path = target.display().to_string();
    let casefile = dir.path().join("fixture.cases");
    fs::write(
        &casefile,
        format!(
            "{selector}\nmutation_targets {path}\nmutation_oracles {oracle_path}\n\n{}",
            // `{:?}` on the path yields a quoted, escaped literal, which is
            // what a Python case body needs to name it.
            cases.replace("TARGET", &format!("{path:?}"))
        ),
    )
    .expect("write the casefile");

    Fixture {
        _dir: dir,
        casefile,
        target,
    }
}

/// Where a fixture's round keeps its in-flight record: beside the fixture,
/// never in the ambient store.
///
/// A round opens a record before it mutates and retires it after it restores,
/// and `mutation_inflight_recover` refuses to start when it finds an ABANDONED
/// record whose snapshot directory is gone — the right answer for a developer
/// tree, where that means a killed round left a mutation behind.
///
/// Without this, every test here shared one directory
/// (`mutation_ledger_root()/in-flight`) while cargo ran them concurrently, so
/// one test's finished round was another test's abandoned one: its pid had
/// exited and its `tempdir()` snapshot was already unlinked, which is exactly
/// the unrecoverable shape the guard hard-refuses. The refusal then stood
/// where the rejection under test should have been, and the assertion failed
/// reporting the wrong reason. Measured on job 98430990425 (sha 279507c14c):
/// 11 of 28 failed that way, every message naming a sibling's temp path, while
/// the same commit passed locally — the pass was ordering luck, not health.
///
/// Isolation also runs the other way: unscoped, these fixtures WRITE records
/// into the store a real round reads, so a crash here could refuse a
/// developer's next round over a mutation that was never in their tree.
/// `mutation_inflight.rs` already scopes its rounds this way.
fn inflight_dir(casefile: &Path) -> PathBuf {
    casefile
        .parent()
        .expect("a fixture casefile lives in its own directory")
        .join("in-flight")
}

/// Run the check mode over a fixture; return (success, combined output).
fn check(casefile: &Path) -> (bool, String) {
    let out = Command::new(repo_root().join("scripts/mutate"))
        .arg("--check")
        .arg(casefile)
        .env("SCE_MUTATION_INFLIGHT_DIR", inflight_dir(casefile))
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --check");

    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

/// Run the check mode over one shard of a fixture; return (success, output).
fn check_shard(casefile: &Path, shard: &str) -> (bool, String) {
    let out = Command::new(repo_root().join("scripts/mutate"))
        .arg("--check")
        .arg("--shard")
        .arg(shard)
        .arg(casefile)
        .env("SCE_MUTATION_INFLIGHT_DIR", inflight_dir(casefile))
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --check --shard");

    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), text)
}

/// The case labels a run reported a verdict on, in the order it reported them.
///
/// Read off the console rather than counted, because the property under test
/// is WHICH cases ran and a count cannot tell "the first two" from "the last
/// two". `applies` is the check mode's verdict word; the run mode's are
/// CAUGHT, SURVIVED and INCONCLUSIVE.
fn labels_reported(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix("applies "))
        .map(|label| label.trim().to_string())
        .collect()
}

/// A fixture whose cases are distinguishable by label and by anchor.
fn sharded_fixture(count: usize) -> (Fixture, Vec<String>) {
    let body: String = (0..count).map(|i| format!("line{i}\n")).collect();
    let cases: String = (0..count)
        .map(|i| {
            format!(
                "mutation_case \"case {i}\" <<'PY'\nedit(TARGET, \"line{i}\", \"LINE{i}\")\nPY\n\n"
            )
        })
        .collect();
    let labels = (0..count).map(|i| format!("case {i}")).collect();
    (fixture(&body, &cases), labels)
}

fn assert_rejected(fixture: &Fixture, expected: &str) {
    let (ok, output) = check(&fixture.casefile);
    assert!(
        !ok,
        "the check mode accepted a casefile that cannot test anything:\n{output}"
    );
    assert!(
        output.contains(expected),
        "rejected, but not for the reason under test — expected {expected:?} in:\n{output}"
    );
}

/// The N shards of a casefile partition its cases: each runs once, in
/// declaration order, and between them they run all of it.
///
/// This is what makes a casefile stop being the unit that has to fit inside a
/// CI job. `mutation-rounds.yml` used to give each casefile one job, and eight
/// of dispatch 32803356117's twenty-four rounds ran to the 330-minute ceiling
/// and were `cancelled` — an absent verdict, which reads as neither green nor
/// red. Splitting the file across jobs only helps if the split is exact:
/// overlap measures the same case twice and calls it coverage, and a gap
/// leaves cases nothing runs while every job reports success.
#[test]
fn the_shards_of_a_casefile_partition_its_cases_exactly() {
    let (f, declared) = sharded_fixture(5);

    let (ok, whole) = check(&f.casefile);
    assert!(ok, "the unsharded fixture did not pass:\n{whole}");
    assert_eq!(
        labels_reported(&whole),
        declared,
        "the fixture itself does not report its five cases in order, so nothing \
         below is measuring shards:\n{whole}"
    );

    // Three shards over five cases, so the remainder is exercised too: the
    // sizes must come out 2, 2, 1 rather than 1, 1, 3.
    let mut seen = Vec::new();
    for index in 1..=3 {
        let shard = format!("{index}/3");
        let (ok, output) = check_shard(&f.casefile, &shard);
        assert!(ok, "shard {shard} did not pass:\n{output}");
        let reported = labels_reported(&output);
        assert!(
            !reported.is_empty(),
            "shard {shard} reported a verdict on no case at all, and exited 0. \
             A round that measures nothing and passes is the failure this whole \
             harness is about:\n{output}"
        );
        assert!(
            output.contains(&format!("shard {shard}: case(s)")),
            "shard {shard} did not say which slice it was answering for, so its \
             console cannot be read afterwards for what it covered:\n{output}"
        );
        seen.extend(reported);
    }

    assert_eq!(
        seen, declared,
        "the three shards did not partition the five cases. Concatenated in \
         shard order they must be the casefile's own order, each case exactly \
         once — a repeat is the same case measured twice, and an omission is a \
         case no job runs while every job reports success."
    );
}

/// A shard the casefile cannot supply is refused, not run empty.
///
/// The lane derives N from the case count, so an out-of-range shard means the
/// selection and the casefile disagree. The dangerous answer is the quiet one:
/// a slice past the end has no cases, and a round that measures nothing exits
/// 0 and is recorded as a casefile that was judged.
#[test]
fn a_shard_the_casefile_cannot_supply_is_refused() {
    let (f, _) = sharded_fixture(2);

    let (ok, output) = check_shard(&f.casefile, "3/3");
    assert!(
        !ok,
        "a casefile of two cases accepted a third shard:\n{output}"
    );
    assert!(
        output.contains("would measure nothing"),
        "refused, but not for the reason under test:\n{output}"
    );

    for shard in ["0/2", "3/2", "2"] {
        let (ok, output) = check_shard(&f.casefile, shard);
        assert!(!ok, "`--shard {shard}` was accepted:\n{output}");
    }
}

#[test]
fn a_case_whose_anchor_is_gone_is_refused() {
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the anchor moved\" <<'PY'\n\
         edit(TARGET, \"x + 2\", \"x + 3\")\n\
         PY\n",
    );
    assert_rejected(&f, "anchor not found");
}

#[test]
fn a_case_whose_anchor_matches_twice_is_refused() {
    // The shape that cost three cases in the corpus: four backends spelled
    // one predicate identically, and the case mutated whichever came first.
    let f = fixture(
        "fn a() -> bool {\n    ready()\n}\n\nfn b() -> bool {\n    ready()\n}\n",
        "mutation_case \"which one does this mean\" <<'PY'\n\
         edit(TARGET, \"    ready()\", \"    false\")\n\
         PY\n",
    );
    assert_rejected(&f, "anchor matches 2 places");
}

#[test]
fn a_case_that_replaces_its_anchor_with_itself_is_refused() {
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"a mutation that mutates nothing\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 1\")\n\
         PY\n",
    );
    assert_rejected(&f, "replaces its anchor with itself");
}

/// A check reads its targets and writes nothing: not the mutation, and not a
/// restore of the file it never changed.
///
/// The check used to write each case's mutation into the working tree and copy
/// the snapshot back, touching every target. Anything else reading the tree in
/// that window read the mutant — a regeneration running beside a check rebuilt
/// `sce-codegen` from a mutated `script_engine_analyzer.rs` and generated a
/// `sce-static` machine with a script engine (2026-10-30) — and every check
/// left each target newer than the builds that had read it.
#[test]
fn a_check_leaves_every_target_as_it_was() {
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the sum is off by one\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 2\")\n\
         PY\n",
    );
    let before = fs::read(&f.target).expect("read the subject");
    let modified = fs::metadata(&f.target)
        .and_then(|meta| meta.modified())
        .expect("the subject's modification time");

    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "a case that applies was not reported as applying:\n{output}"
    );
    assert_eq!(
        fs::read(&f.target).expect("read the subject"),
        before,
        "the check left the subject's bytes changed"
    );
    assert_eq!(
        fs::metadata(&f.target)
            .and_then(|meta| meta.modified())
            .expect("the subject's modification time"),
        modified,
        "the check wrote the subject, though it changed nothing it kept"
    );
}

#[test]
fn a_case_whose_edits_undo_each_other_is_refused() {
    // Each edit applies and changes its anchor, and together they change
    // nothing: the case measures the unmutated code.
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"there and back\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 2\")\n\
         edit(TARGET, \"x + 2\", \"x + 1\")\n\
         PY\n",
    );
    assert_rejected(&f, "left every target byte-identical");
}

#[test]
fn a_casefile_with_no_cases_is_refused() {
    // The emptiest form of the failure: declares a suite and a target, runs
    // clean, tests nothing.
    let f = fixture("fn keep() {}\n", "");
    assert_rejected(&f, "declared no mutation_case");
}

#[test]
fn a_declared_target_that_does_not_exist_is_refused() {
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"studies a file that is gone\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 2\")\n\
         PY\n",
    );
    fs::remove_file(&f.target).expect("remove the subject");
    assert_rejected(&f, "declared target does not exist");
}

#[test]
fn a_selector_naming_a_suite_that_does_not_exist_is_refused() {
    let f = fixture_with_selector(
        "mutation_tests -p sce-build --features cli --test no_such_suite_exists",
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the suite was renamed out from under it\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 2\")\n\
         PY\n",
    );
    assert_rejected(&f, "names no test target");
}

/// A suite whose target declares `required-features` the selector does not
/// enable is one cargo refuses to build, so every case would read
/// INCONCLUSIVE; the check names the feature instead. The target is a real one
/// of this package that requires `cli`, which is what makes it a fixture of the
/// refusal and not of a typo.
#[test]
fn a_selector_that_leaves_out_a_feature_its_suite_requires_is_refused() {
    let f = fixture_with_selector(
        "mutation_tests -p sce-build --test a_static_datamodel_holds_every_variable_to_a_type",
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the suite is never built\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x + 2\")\n\
         PY\n",
    );
    assert_rejected(&f, "requires the feature(s) cli");
}

// ── A run-time target that is not read at run time ──

/// Where a package may place the source of a binary: where cargo looks for one,
/// and where the generator's manifest says its own is.
const BIN_SOURCES: [&str; 2] = ["src/bin/a_cli.rs", "crates/facade/bin/a_cli.rs"];

/// A casefile declaring one extra file, under whichever declaration and at
/// whichever relative path the test is about.
///
/// The extra file is written into the fixture's own directory rather than
/// named in the working tree, because the refusal under test is about the
/// PATH SHAPE — a file of a `bin` directory is a cargo binary's source wherever
/// it lives — and a fixture reaching into the tree would make these tests depend
/// on a file none of them is about.
fn fixture_with_extra(declaration: &str, relative: &str) -> Fixture {
    fixture_with_extra_under(LIVE_SELECTOR, declaration, relative)
}

fn fixture_with_extra_under(selector: &str, declaration: &str, relative: &str) -> Fixture {
    let dir = tempdir().expect("temp dir");
    let target = dir.path().join("subject.txt");
    fs::write(&target, "fn keep(x: u8) -> u8 {\n    x + 1\n}\n").expect("write the subject");
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");

    let extra = dir.path().join(relative);
    fs::create_dir_all(extra.parent().expect("a file has a parent"))
        .expect("create the extra file's directory");
    fs::write(&extra, "fn main() {}\n").expect("write the extra file");

    let path = target.display().to_string();
    let casefile = dir.path().join("fixture.cases");
    fs::write(
        &casefile,
        format!(
            "{selector}\n\
             mutation_targets {path}\n\
             {declaration} {}\n\
             mutation_oracles {}\n\n\
             mutation_case \"studies the subject\" <<'PY'\n\
             edit({path:?}, \"x + 1\", \"x + 2\")\n\
             PY\n",
            extra.display(),
            oracle.display()
        ),
    )
    .expect("write the casefile");

    Fixture {
        _dir: dir,
        casefile,
        target,
    }
}

/// A compiled source declared as a run-time target is refused.
///
/// `mutation_runtime_targets` is for files the tests READ WHILE THEY RUN — a
/// gate script, a JSON fixture, a Python module. A source of a `bin` directory
/// (each of `BIN_SOURCES`) is not one of those: it is compiled into a binary, and the cargo runner hashes
/// the binaries it built beside the test executables, so the reach check has
/// real evidence about it.
///
/// The declaration is not a labelling preference, which is why it is worth a
/// refusal. `mutation_compiled_targets` skips run-time files, so the reach
/// guard's first conjunct is false for every case that mutates one: the case
/// is never asked whether the mutation reached what ran, and one that reached
/// nothing comes back SURVIVED rather than INCONCLUSIVE — sending a reader to
/// strengthen a test when the defect is reach.
///
/// Measured 2026-09-09: six casefiles declared
/// `sce-build/crates/facade/bin/sce_codegen.rs` this way, every one on a cargo selector
/// that builds that very binary. Two of them carried a comment explaining
/// that a compiled listing had reported INCONCLUSIVE — a true measurement
/// with the wrong remedy, since that INCONCLUSIVE was the harness reading a
/// binary the mutation could not reach.
#[test]
fn a_compiled_bin_source_declared_as_a_runtime_target_is_refused() {
    for source in BIN_SOURCES {
        let f = fixture_with_extra("mutation_runtime_targets", source);
        assert_rejected(&f, "but it is compiled");
    }
}

/// The same file, declared the way it should be, is accepted.
///
/// Without this the test above would pass equally against a harness that
/// refused every casefile, and a refusal that fires on everything is not a
/// predicate.
///
/// ⚠ The selector names an integration test rather than using the `--lib`
/// default the other fixtures take. That is not incidental: cargo builds a
/// package's binaries for an integration test and not for `--lib`, so under
/// the default selector this casefile is refused by
/// `a_bin_source_under_a_lib_only_selector_is_refused` below — a DIFFERENT
/// refusal than the one under test here. Spelling the selector is what keeps
/// this test about the declaration.
#[test]
fn the_same_bin_source_declared_as_a_compiled_target_is_accepted() {
    let f = fixture_with_extra_under(
        "mutation_tests -p sce-build --features cli --test exit_status_contract",
        "mutation_targets",
        "src/bin/a_cli.rs",
    );
    let (ok, output) = check(&f.casefile);
    assert!(ok, "the check mode refused a sound casefile:\n{output}");
}

/// And a genuine run-time target still is.
///
/// The predicate is about compiled sources, not about the declaration: a gate
/// script IS read fresh on every run, and widening the refusal to every
/// run-time target would condemn most of this corpus. This is the case that
/// says so, so the widening cannot happen quietly.
#[test]
fn a_script_declared_as_a_runtime_target_is_accepted() {
    let f = fixture_with_extra("mutation_runtime_targets", "scripts/a_gate.sh");
    let (ok, output) = check(&f.casefile);
    assert!(ok, "the check mode refused a sound casefile:\n{output}");
}

/// A bin source under a selector that cannot build it is refused.
///
/// The refusal above forces such a source into `mutation_targets`, which
/// switches the reach check on for it. That is only safe if the round's build
/// produces the binary the check reads, and cargo only builds a package's
/// binaries for an INTEGRATION test — `--lib` alone builds none. Under a
/// `--lib`-only selector the mutation would resolve no companion, leave every
/// artifact unchanged, and report INCONCLUSIVE for every case: correct in the
/// letter, useless as a verdict, and expensive to discover.
///
/// So this is a guard for a hole its own neighbour opens. Measured
/// 2026-09-09, all six casefiles declaring `sce-build/crates/facade/bin/sce_codegen.rs`
/// carry a `--test` target, so it refuses nothing in the corpus today — but
/// the input that would be wrong is constructible, which is what separates a
/// guard from a belief, and this test constructs it.
#[test]
fn a_bin_source_under_a_lib_only_selector_is_refused() {
    for source in BIN_SOURCES {
        let f = fixture_with_extra("mutation_targets", source);
        assert_rejected(&f, "names no");
    }
}

/// The same declaration under a selector that does build the bin is accepted.
///
/// `LIVE_SELECTOR` is `--lib`-only, which is what makes the test above fire;
/// naming an integration test is the difference, and it is the difference the
/// refusal is about rather than anything else in the casefile.
#[test]
fn a_bin_source_under_a_test_selector_is_accepted() {
    let f = fixture_with_extra_under(
        "mutation_tests -p sce-build --features cli --test exit_status_contract",
        "mutation_targets",
        "src/bin/a_cli.rs",
    );
    let (ok, output) = check(&f.casefile);
    assert!(ok, "the check mode refused a sound casefile:\n{output}");
}

// ── A template target, and the step between it and the binaries ──

/// A codegen template that is in the tree, named the way a casefile names it.
///
/// A real path, because the refusal under test is about where the file lives:
/// the fixtures above write their subject into a temp directory, and a temp
/// path is not under `tools/codegen/templates/` however it is spelled. The
/// refusal fires before the snapshot, so nothing in the working tree is read
/// or written by the test that expects it.
const A_TEMPLATE: &str = "tools/codegen/templates/rust/invoke_methods.rs.jinja2";

/// The templates the two tests that are NOT refused declare, one each.
///
/// A casefile that is accepted goes on to snapshot its targets and restore them
/// after the case, and a restore is a write to the file in the working tree. The
/// tests of this binary run in parallel, so two accepted rounds naming one
/// template are two writers and a reader of one file: the round that hashes it
/// to compare against its baseline can read it half-written by the other and
/// report that the restore did not reproduce the baseline. Measured on CI
/// 2026-10-04 (`a_cargo_casefile_whose_binaries_embed_the_templates_needs_no_
/// regeneration`, which ran in the window of `..._that_declares_the_regeneration_
/// is_accepted`), and never reproduced locally in 25 runs, as a window of
/// microseconds is. Each such test has a template of its own, so no file is
/// shared by two rounds.
const A_TEMPLATE_WITH_ITS_REGENERATION_DECLARED: &str =
    "tools/codegen/templates/go/invoke_methods.go.jinja2";
const A_TEMPLATE_IN_A_ROUND_THAT_EMBEDS_IT: &str =
    "tools/codegen/templates/python/invoke_methods.py.jinja2";

/// A selector whose artifacts do NOT embed the templates.
///
/// `sce-gen-emit` writes the template tree into every binary that links it
/// through its build script, and `sce-build` links it, so a round selecting a
/// test of either reaches a template with nothing declared — which is what the
/// seven casefiles that mutate templates in a cargo round rely on. `sce-rust-runtime` links no such crate
/// (measured through `cargo metadata`: its dependency closure does not
/// contain `sce-build`), so a template mutation reaches its binaries only
/// if something regenerates what they compile. That is the shape these two
/// tests are about. `sce-rust-tests` no longer serves: its build script
/// writes its tree with `sce-build` (docs/adr/0097), which reaches the
/// templates.
const SELECTOR_WITHOUT_THE_TEMPLATES: &str =
    "mutation_tests -p sce-rust-runtime --test a_machine_whose_script_session_fails_does_not_start";

/// A casefile declaring the temp subject AND a real template, with whatever
/// extra declarations the test is about.
fn fixture_with_template(extra: &str) -> Fixture {
    fixture_with_template_under(SELECTOR_WITHOUT_THE_TEMPLATES, A_TEMPLATE, extra)
}

fn fixture_with_template_under(selector: &str, template: &str, extra: &str) -> Fixture {
    let dir = tempdir().expect("temp dir");
    let target = dir.path().join("subject.txt");
    fs::write(&target, "fn keep(x: u8) -> u8 {\n    x + 1\n}\n").expect("write the subject");
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");

    let path = target.display().to_string();
    let casefile = dir.path().join("fixture.cases");
    fs::write(
        &casefile,
        format!(
            "{selector}\n\
             mutation_targets {path}\n\
             mutation_targets {template}\n\
             mutation_oracles {}\n\
             {extra}\n\n\
             mutation_case \"studies the generated code\" <<'PY'\n\
             edit({path:?}, \"x + 1\", \"x + 2\")\n\
             PY\n",
            oracle.display()
        ),
    )
    .expect("write the casefile");

    Fixture {
        _dir: dir,
        casefile,
        target,
    }
}

/// A cargo round cannot reach a template it does not regenerate.
///
/// `cargo test --no-run` compiles the committed generated tree; the codegen
/// step that writes that tree is not part of it. Measured on CI 2026-08-21:
/// both cases of `invoke_param_is_a_value_not_source.cases` reported
/// INCONCLUSIVE — "the mutation never reached the code under test" — for
/// exactly this reason, days after the round that wrote them read as evidence.
#[test]
fn a_cargo_casefile_that_mutates_a_template_without_regenerating_it_is_refused() {
    let f = fixture_with_template("");
    assert_rejected(
        &f,
        "a codegen template is declared as a target of a cargo round",
    );
    let (_, output) = check(&f.casefile);
    assert!(
        output.contains(A_TEMPLATE),
        "the refusal did not name the template it is about:\n{output}"
    );
}

/// And the same casefile is accepted once the step is declared.
///
/// The other half of the measurement: a check that only ever refuses is
/// indistinguishable from one that refuses everything, and this suite's whole
/// subject is a mode whose verdicts nothing else re-proves.
#[test]
fn a_cargo_casefile_that_declares_the_regeneration_is_accepted() {
    let f = fixture_with_template_under(
        SELECTOR_WITHOUT_THE_TEMPLATES,
        A_TEMPLATE_WITH_ITS_REGENERATION_DECLARED,
        "mutation_regen true",
    );
    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "a template target with its regeneration declared was refused:\n{output}"
    );
}

/// A regeneration that names a script or a tree that is not there is refused.
///
/// It fails under every case, so a round answers INCONCLUSIVE for each and judges
/// nothing, and this mode passed such a casefile on every push: one named
/// `scripts/regen_static_datamodel_rust.sh` for the six weeks after a commit
/// deleted it.
#[test]
fn a_regeneration_that_cannot_be_started_is_refused() {
    for (declared, said) in [
        (
            "mutation_regen scripts/no_such_script.sh a-tree",
            "names a file that does not exist: scripts/no_such_script.sh",
        ),
        (
            "mutation_regen scripts/materialize.sh rust-integration no-such-tree",
            "names a file that does not exist: tools/codegen/trees/no-such-tree.toml",
        ),
        (
            "mutation_regen no-such-program --at all",
            "names a program that is not on PATH: no-such-program",
        ),
    ] {
        let f = fixture(
            "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
            &format!(
                "{declared}\n\n\
                 mutation_case \"studies what it writes\" <<'PY'\n\
                 edit(TARGET, \"x + 1\", \"x + 2\")\n\
                 PY\n"
            ),
        );
        assert_rejected(&f, said);
    }
}

/// And a round whose binaries CONTAIN the templates needs no declaration.
///
/// The third reading, and the one that decides whether the refusal above is
/// a rule or a nuisance: seven casefiles in the corpus mutate a template
/// under a selector that reaches `sce-build`, whose build script writes the
/// template tree into the artifact. Rebuilding it is the bridge. A check that
/// could not tell those from the inert one would have to be switched off.
#[test]
fn a_cargo_casefile_whose_binaries_embed_the_templates_needs_no_regeneration() {
    let f = fixture_with_template_under(LIVE_SELECTOR, A_TEMPLATE_IN_A_ROUND_THAT_EMBEDS_IT, "");
    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "a template target was refused under a selector that embeds it:\n{output}"
    );
}

// ── The ctest selector, and the tree it is resolved against ──────

/// A directory that looks configured to the harness, with a `build.ninja`
/// whose generator would or would not re-run cmake.
///
/// `current` writes a build.ninja with nothing out of date; the other
/// writes one whose only edge is out of date, which is the shape a tree
/// takes when a `CMakeLists.txt` moved after the last configure.
fn fake_build_tree(dir: &Path, current: bool) {
    fs::create_dir_all(dir).expect("create the build dir");
    fs::write(dir.join("CMakeCache.txt"), "// a configured tree\n").expect("write the cache");
    fs::write(dir.join("CMakeLists.txt"), "# an input\n").expect("write the input");
    fs::write(
        dir.join("build.ninja"),
        "rule RERUN_CMAKE\n  command = true\n  description = Re-running CMake...\n\
         build build.ninja: RERUN_CMAKE CMakeLists.txt\n",
    )
    .expect("write the generator file");
    // Ninja decides from mtimes, so the two trees differ in exactly that.
    // A configured-then-edited tree has an input newer than the generator
    // file; a freshly configured one has the generator file newer. Written
    // rather than slept for: a test that waits on the clock is a test that
    // is flaky on a fast filesystem and slow on every one.
    let stamp = std::time::SystemTime::now();
    let (generator_age, input_age) = if current {
        (stamp, stamp - std::time::Duration::from_secs(60))
    } else {
        (stamp - std::time::Duration::from_secs(60), stamp)
    };
    for (name, age) in [
        ("build.ninja", generator_age),
        ("CMakeLists.txt", input_age),
    ] {
        let file = fs::File::options()
            .write(true)
            .open(dir.join(name))
            .expect("open for stamping");
        file.set_times(fs::FileTimes::new().set_modified(age))
            .expect("stamp the file");
    }
    if current {
        // Mtimes are not the whole of ninja's answer: it also remembers
        // the command each edge last ran, and an edge it has never run is
        // dirty however new its output is. A configured tree has been
        // built at least once, so the fixture is too — measured, after
        // the first version of this test wrote the files and expected
        // ninja to call them current.
        Command::new("ninja")
            .args(["-C", dir.to_str().expect("utf-8 path"), "build.ninja"])
            .output()
            .expect("run the fixture's generator once");
    }
}

/// A tree that is configured but not current cannot condemn a casefile.
///
/// The defect this pins was measured on the build machine: its `build/`
/// was configured three days before the target a casefile names, so the
/// selector matched nothing and the gate reported the casefile as one
/// that "no longer applies to the tree" — a verdict about the author's
/// text drawn from the checker's own stale input. The same happens to
/// anyone who adds a ctest target and runs the gate before re-running
/// cmake.
#[test]
fn a_configured_tree_that_predates_the_casefile_cannot_condemn_it() {
    if toolchain::require_or_skip("ninja", "ask whether a configured tree is current").is_none() {
        return;
    }
    let dir = tempdir().expect("temp dir");
    let build = dir.path().join("build");
    fake_build_tree(&build, false);

    let f = fixture_with_selector(
        &format!(
            "mutation_ctest --test-dir {} -R ^NoSuchTestIsRegistered$",
            build.display()
        ),
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the arithmetic is wrong\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x - 1\")\n\
         PY\n",
    );

    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "a tree whose test list predates the casefile was read as a dead case:\n{output}"
    );
    assert!(
        output.contains("configured but not current"),
        "the skip did not say why it could not judge:\n{output}"
    );
}

/// A tree that has only drifted still checks a selector that matches.
///
/// The order the check asks its two questions in is the whole of this:
/// staleness matters only when nothing matched. A developer's tree is
/// drifted most of the time — a commit moves a CMake input and the
/// generator would re-run — and it is still right about every test that
/// existed before it. Asking about staleness first cost every ctest
/// selector its check on such a tree, which is a coverage loss traded
/// for a false red, measured on this repository's own `build/`.
#[test]
fn a_live_selector_is_still_checked_on_a_tree_that_has_only_drifted() {
    if toolchain::require_or_skip("ninja", "ask whether a configured tree is current").is_none() {
        return;
    }
    let dir = tempdir().expect("temp dir");
    let build = dir.path().join("build");
    fake_build_tree(&build, false);
    // A test registry of one, which is what makes this tree drifted
    // rather than ignorant: it knows the test the selector names.
    fs::write(
        build.join("CTestTestfile.cmake"),
        "add_test(fixture_test \"/bin/true\")\n",
    )
    .expect("write the registry");

    let f = fixture_with_selector(
        &format!(
            "mutation_ctest --test-dir {} -R ^fixture_test$",
            build.display()
        ),
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the arithmetic is wrong\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x - 1\")\n\
         PY\n",
    );

    let (ok, output) = check(&f.casefile);
    assert!(ok, "a live selector was refused:\n{output}");
    assert!(
        output.contains("selector matches 1 registered test"),
        "the selector went unchecked on a tree that knows it:\n{output}"
    );
}

/// A tree that *is* current still condemns a selector matching nothing.
///
/// The other half, and the one that keeps the check worth running: the
/// discriminator above must not become a way for every ctest casefile to
/// go unchecked.
#[test]
fn a_current_tree_still_refuses_a_selector_that_matches_nothing() {
    if toolchain::require_or_skip("ninja", "ask whether a configured tree is current").is_none() {
        return;
    }
    let dir = tempdir().expect("temp dir");
    let build = dir.path().join("build");
    fake_build_tree(&build, true);

    let f = fixture_with_selector(
        &format!(
            "mutation_ctest --test-dir {} -R ^NoSuchTestIsRegistered$",
            build.display()
        ),
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"the arithmetic is wrong\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x - 1\")\n\
         PY\n",
    );

    assert_rejected(&f, "matches no registered test");
}

#[test]
fn a_sound_case_passes_and_leaves_its_subject_where_it_found_it() {
    let body = "fn keep(x: u8) -> u8 {\n    x + 1\n}\n";
    let f = fixture(
        body,
        "mutation_case \"the arithmetic is wrong\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x - 1\")\n\
         PY\n",
    );

    let (ok, output) = check(&f.casefile);
    assert!(ok, "the check mode refused a sound casefile:\n{output}");
    assert!(
        output.contains("1/1 case(s) still apply"),
        "a sound casefile did not report as applying:\n{output}"
    );
    // The mode applies each case for real — that is what makes it evidence
    // rather than a parse — so the restore is half of what it promises.
    assert_eq!(
        fs::read_to_string(&f.target).expect("read the subject back"),
        body,
        "the check mode left its subject mutated"
    );
}

/// The harness's artifact hash, for a file on disk.
///
/// Sourced the way `scripts/mutate` sources it, so what these tests measure
/// is the function the harness actually calls.
fn artifact_hash(path: &Path) -> String {
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "MUTATION_OBJCOPY=\"$(command -v objcopy)\"; \
             source scripts/lib/mutation_artifact_hash.sh; \
             mutation_artifact_hash {}",
            path.display()
        ))
        .current_dir(repo_root())
        .output()
        .expect("run the artifact hash");
    assert!(
        out.status.success(),
        "hashing {} failed: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// This test binary, which is an ELF carrying debug info and a build-id.
fn own_executable() -> PathBuf {
    std::env::current_exe().expect("a test binary has a path")
}

/// Write a copy of this test's executable with `objcopy`, or `None` where
/// there is none. One that is there and makes no copy fails the test.
fn objcopy(args: &[&str]) -> Option<()> {
    let tool = toolchain::require_or_skip("objcopy", "write the ELF the hash is compared over")?;
    let out = Command::new(tool).args(args).output().expect("run objcopy");
    assert!(
        out.status.success(),
        "objcopy {args:?} made no copy:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(())
}

#[test]
fn the_artifact_hash_ignores_the_build_id_note() {
    // Measured on this repository's C++ build: two builds of one unchanged
    // source differ in the DWARF 5 skeleton's `DWO ID` — eight bytes the
    // compiler picks anew per invocation — and in `.note.gnu.build-id`,
    // which is a hash of the content and therefore follows. A harness that
    // hashed the whole file read that as "the restore did not reproduce the
    // baseline", which is a verdict about a mutation drawn from a nonce.
    let dir = tempdir().expect("temp dir");
    let stripped = dir.path().join("no-build-id");
    if objcopy(&[
        "--remove-section=.note.gnu.build-id",
        own_executable().to_str().expect("utf-8 path"),
        stripped.to_str().expect("utf-8 path"),
    ])
    .is_none()
    {
        return;
    }
    assert_eq!(
        artifact_hash(&own_executable()),
        artifact_hash(&stripped),
        "two ELFs that differ only in their build-id note must hash alike"
    );
}

#[test]
fn the_artifact_hash_ignores_the_debug_sections() {
    let dir = tempdir().expect("temp dir");
    let stripped = dir.path().join("no-debug");
    if objcopy(&[
        "--strip-debug",
        own_executable().to_str().expect("utf-8 path"),
        stripped.to_str().expect("utf-8 path"),
    ])
    .is_none()
    {
        return;
    }
    assert_eq!(
        artifact_hash(&own_executable()),
        artifact_hash(&stripped),
        "debugging sections must not reach the hash a verdict is drawn from"
    );
}

#[test]
fn the_artifact_hash_still_separates_two_different_programs() {
    // The direction that matters more: normalisation must not flatten the
    // question. Two different executables have to hash differently, or
    // "the mutation reached the binary" would be answerable by nothing.
    let dir = tempdir().expect("temp dir");
    let altered = dir.path().join("altered");
    // `--add-section` changes allocated content rather than debug metadata,
    // so the normalised hash is required to notice it.
    let payload = dir.path().join("payload.bin");
    fs::write(&payload, b"a section the original does not carry").expect("write payload");
    if objcopy(&[
        "--add-section",
        &format!(".sce_probe={}", payload.display()),
        own_executable().to_str().expect("utf-8 path"),
        altered.to_str().expect("utf-8 path"),
    ])
    .is_none()
    {
        return;
    }
    assert_ne!(
        artifact_hash(&own_executable()),
        artifact_hash(&altered),
        "a binary carrying content the other does not must hash differently"
    );
}

/// Feed captured runner output to one of the failure-name parsers.
fn failure_names(function: &str, captured: &str) -> Vec<String> {
    let dir = tempdir().expect("temp dir");
    let sample = dir.path().join("captured.txt");
    fs::write(&sample, captured).expect("write the sample");

    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "source scripts/lib/mutation_failures.sh; {function} < {}",
            sample.display()
        ))
        .current_dir(repo_root())
        .output()
        .expect("run the parser");
    assert!(
        out.status.success(),
        "{function} exited {}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_gtest_failure_is_named_through_ctests_job_prefix() {
    // `ctest -j` puts `N: ` in front of every line a test prints, so the
    // marker is not at the start of the line. gtest also prints each failure
    // twice — once where it happens, once in a summary that opens with a
    // COUNT where a test name would be.
    let names = failure_names(
        "mutation_failures_from_gtest",
        "1: [ RUN      ] ResumeSuite.ReturnsSomewhereTheDefaultDoesNot\n\
         1: [  FAILED  ] ResumeSuite.ReturnsSomewhereTheDefaultDoesNot (2 ms)\n\
         2: [       OK ] OtherSuite.StillGreen (1 ms)\n\
         1: [  FAILED  ] 1 test, listed below:\n\
         1: [  FAILED  ] ResumeSuite.ReturnsSomewhereTheDefaultDoesNot\n",
    );
    assert_eq!(
        names,
        vec!["ResumeSuite.ReturnsSomewhereTheDefaultDoesNot".to_string()],
        "the gtest parser must name each red test once, and must not read \
         the summary line's count as a test called `1`"
    );
}

#[test]
fn a_cargo_failure_is_named_once_and_not_again_from_the_index() {
    // libtest prints the name twice as well: the verdict line, then a
    // `failures:` index. Counting both would double whatever a caller
    // derives from this.
    let names = failure_names(
        "mutation_failures_from_cargo",
        "running 3 tests\n\
         test a_thing_that_passes ... ok\n\
         test inner::a_thing_that_does_not ... FAILED\n\
         test another_pass ... ok\n\n\
         failures:\n    inner::a_thing_that_does_not\n\n\
         test result: FAILED. 2 passed; 1 failed; 0 ignored\n",
    );
    assert_eq!(
        names,
        vec!["inner::a_thing_that_does_not".to_string()],
        "the cargo parser must name the red test exactly once"
    );
}

#[test]
fn a_green_run_names_nothing() {
    // The direction that matters for a mutation round: a parser that
    // hallucinated a name on a passing run would make every SURVIVED
    // verdict look attributable.
    assert!(failure_names(
        "mutation_failures_from_gtest",
        "1: [       OK ] OtherSuite.StillGreen (1 ms)\n1: [  PASSED  ] 1 test.\n",
    )
    .is_empty());
    assert!(failure_names(
        "mutation_failures_from_cargo",
        "running 1 test\ntest a_thing ... ok\n\n\
         test result: ok. 1 passed; 0 failed; 0 ignored\n",
    )
    .is_empty());
}

#[test]
fn a_quoted_summary_is_not_added_to_this_runs_own_tally() {
    // The counts come from lines libtest owns the START of. Before that
    // anchoring, the failed count was read with a pattern that matched
    // anywhere on any line — so a test that quoted ANOTHER run's summary had
    // that run's failures added to its own.
    //
    // Measured 2026-08-30: a suite whose probe re-executes its own binary and
    // quotes the child's output on failure made a round report `3/8 red` while
    // naming two tests. CAUGHT survived it because CAUGHT needs only a
    // non-zero count; a SURVIVED verdict read the same way would have been a
    // false one.
    let counts = failure_names(
        "mutation_counts_from_cargo",
        "running 8 tests\n\
         test a_pass ... ok\n\
         test the_probe ... FAILED\n\
         failures:\n\
         ---- the_probe stdout ----\n\
         the child half failed:\n\
         \x20   | running 1 test\n\
         \x20   | test the_probe ... FAILED\n\
         \x20   | test result: FAILED. 0 passed; 1 failed; 0 ignored\n\n\
         test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured\n",
    );
    assert_eq!(
        counts,
        vec!["8 1".to_string()],
        "the quoted child's header and summary must not reach this run's tally"
    );
}

#[test]
fn several_binaries_worth_of_tests_are_totalled() {
    // One captured stream can hold more than one `running N tests` header —
    // libtest prints one per test section — so the run count is a sum rather
    // than the last thing seen.
    let counts = failure_names(
        "mutation_counts_from_cargo",
        "running 2 tests\n\
         test result: ok. 2 passed; 0 failed; 0 ignored\n\
         running 3 tests\n\
         test result: FAILED. 1 passed; 2 failed; 0 ignored\n",
    );
    assert_eq!(
        counts,
        vec!["5 2".to_string()],
        "the tally must total every section the stream carried"
    );
}

#[test]
fn a_red_baseline_names_the_tests_it_is_made_of() {
    // The refusal above this list is a COUNT, and a count sends the reader
    // back to CI to ask which. Measured 2026-08-24: the first whole-corpus
    // sweep stopped `ci_lane_gate_selection.cases` with `baseline is not
    // green (2 failing)` and the job log carried nothing else to act on.
    let lines = failure_names(
        "mutation_baseline_failures",
        "the_push_hook_delegates_rather_than_carrying_gates\n\
         every_gate_script_is_executable\n",
    );
    assert_eq!(
        lines,
        vec![
            "the_push_hook_delegates_rather_than_carrying_gates".to_string(),
            "every_gate_script_is_executable".to_string(),
        ],
        "a red baseline must name every test it is made of"
    );
}

#[test]
fn a_wholesale_baseline_break_is_capped_and_says_how_many_it_hid() {
    // A baseline that broke wholesale can name hundreds, and the refusal is
    // what the reader must not lose off the top of the screen. Truncating
    // silently would be the same defect one size down, so the count of what
    // was hidden is part of the output.
    let many: String = (0..25)
        .map(|i| format!("some_test_{i}\n"))
        .collect::<Vec<_>>()
        .join("");
    let lines = failure_names("mutation_baseline_failures", &many);
    assert_eq!(
        lines.len(),
        21,
        "expected 20 names plus one overflow line; got {lines:?}"
    );
    assert_eq!(lines[0], "some_test_0");
    assert_eq!(
        lines[20], "(+5 more)",
        "the excerpt must say how many it did not print; got {:?}",
        lines[20]
    );
}

#[test]
fn a_baseline_the_parser_could_not_read_says_so_rather_than_nothing() {
    // The failure mode this whole file guards: a parser that stopped matching
    // the runner's format emits nothing, and nothing is indistinguishable
    // from the silence being repaired. "The run named none" and "there were
    // none" are different facts and the output has to separate them — the
    // caller only reaches this path when the count was non-zero.
    let lines = failure_names("mutation_baseline_failures", "");
    assert_eq!(lines.len(), 1, "expected exactly one line; got {lines:?}");
    assert!(
        lines[0].contains("named no failing test"),
        "an unreadable baseline must say so out loud; got {:?}",
        lines[0]
    );
}

/// Feed a captured build log to the refusal parser.
fn build_refusal(captured: &str) -> Vec<String> {
    let dir = tempdir().expect("temp dir");
    let sample = dir.path().join("build.log");
    fs::write(&sample, captured).expect("write the sample");

    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "source scripts/lib/mutation_build_refusal.sh; \
             mutation_build_refusal < {}",
            sample.display()
        ))
        .current_dir(repo_root())
        .output()
        .expect("run the parser");
    assert!(
        out.status.success(),
        "mutation_build_refusal exited {}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn a_refused_rust_build_is_quoted_from_the_compilers_first_line() {
    // The shape this parser exists for, taken verbatim from the round of
    // `7e74f5bc40`: `warnings = "deny"` turns an unused binding into a hard
    // error, and the mutation that caused it is inexpressible as written.
    // `tail` would have returned the "could not compile" line, which names no
    // file, no line and no rule — the reason three cases sat INCONCLUSIVE for
    // a week with nothing to act on.
    let lines = build_refusal(
        "   Compiling thiserror v2.0.18\n\
         warning: unused import: `core::fmt`\n\
         error: unused variable: `reading`\n  \
           --> backends/rust/runtime/src/engine.rs:1356:61\n  \
           = help: if this is intentional, prefix it with an underscore\n\
         error: could not compile `sce-rust-runtime` (lib) due to 1 previous error\n",
    );
    assert_eq!(
        lines.first().map(String::as_str),
        Some("error: unused variable: `reading`"),
        "the excerpt must open on the compiler's FIRST diagnostic, not on the \
         summary line at the end and not on a preceding warning; got {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("engine.rs:1356")),
        "the excerpt must carry far enough to name the site; got {lines:?}"
    );
}

#[test]
fn a_refused_c_build_is_quoted_though_its_error_is_mid_line() {
    // The ctest runner's compilers write `path:line:col: error:` rather than
    // starting the line with the word, so a parser anchored to the start of a
    // line would report nothing for every C and C++ casefile in the corpus —
    // and reporting nothing is exactly the silence this replaced.
    let lines = build_refusal(
        "[42/91] Building CXX object tests/CMakeFiles/x.dir/Test.cpp.o\n\
         FAILED: tests/CMakeFiles/x.dir/Test.cpp.o\n\
         /home/user/scxml-core-engine/sce/src/Engine.cpp:88:5: error: \
         'noteReading' was not declared in this scope\n\
             88 |     noteReading(event);\n\
         ninja: build stopped: subcommand failed.\n",
    );
    assert!(
        lines
            .first()
            .is_some_and(|l| l.contains("Engine.cpp:88:5: error:")),
        "the excerpt must open on the compiler's diagnostic even when the \
         word `error` is not at the start of the line; got {lines:?}"
    );
}

#[test]
fn a_refused_build_is_quoted_in_every_language_a_round_compiles() {
    // Each compiler writes its error in a form of its own. The one the parser
    // did not know was answered with the tail of the log, which for each of
    // these names no file and no rule.
    for (error, after) in [
        (
            "/repo/sce/src/Engine.cpp:3:10: fatal error: missing.h: No such file or directory",
            "compilation terminated.",
        ),
        (
            "e: file:///repo/src/main/kotlin/Engine.kt:12:9 Unresolved reference: reading",
            "FAILURE: Build failed with an exception.",
        ),
        ("./engine.go:12:2: undefined: reading", "FAIL"),
        (
            "/repo/Sources/Engine.swift:12:9: error: cannot find 'reading' in scope",
            "error: fatalError",
        ),
    ] {
        let tail = "a line of the build tool\n".repeat(20);
        let lines = build_refusal(&format!("Building\n{error}\n{after}\n{tail}"));
        assert_eq!(
            lines.first().map(String::as_str),
            Some(error),
            "the excerpt must open on the compiler's own line"
        );
    }
}

#[test]
fn a_build_that_failed_without_a_diagnostic_still_says_something() {
    // A build can refuse for a reason no compiler printed — a missing
    // toolchain, a full disk, a linker killed by the OOM killer — and those
    // arrive at the END. An excerpt that went empty whenever the parser did
    // not recognise the failure would be indistinguishable from the silence
    // this file's subject replaced, so the tail is the fallback.
    let lines = build_refusal(
        "   Compiling sce-rust-runtime v0.1.0\n\
         rustc: /usr/bin/ld: final link failed: No space left on device\n\
         collect2: fatal, exiting\n",
    );
    assert!(
        lines.iter().any(|l| l.contains("No space left on device")),
        "a failure with no `error:` line must still be quoted; got {lines:?}"
    );
}

#[test]
fn a_library_selector_resolves_against_the_crate_type_cargo_reports() {
    // `--lib` in `LIVE_SELECTOR` is the point of this test: cargo reports
    // sce-build's library target as `rlib`, and a checker matching the
    // literal string "lib" called every `--lib` casefile broken. Two in this
    // corpus use that selector, so the defect read as a dead corpus rather
    // than as a bug in the check.
    let f = fixture(
        "fn keep(x: u8) -> u8 {\n    x + 1\n}\n",
        "mutation_case \"a case behind a --lib selector\" <<'PY'\n\
         edit(TARGET, \"x + 1\", \"x - 1\")\n\
         PY\n",
    );
    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "a `--lib` selector was rejected against a workspace whose library \
         target exists:\n{output}"
    );
}

// ── A set of targets the tree decides ──

/// The source every file of a glob fixture holds, so a case can aim at any of them.
const A_MACHINE_BODY: &str = "fn keep(x: u8) -> u8 {\n    x + 1\n}\n";

/// A casefile whose targets are a subject plus a `mutation_targets_glob` pattern
/// over `machines/` in the fixture's own directory.
///
/// `machines` are the file names written there (a name ending in `/` is made a
/// directory); `pattern` is relative to `machines/`; `edited` names, relative
/// to the fixture directory, the one file the single case edits. Everything is
/// in a temporary directory, so no run here touches the working tree.
fn glob_fixture(machines: &[&str], pattern: &str, edited: &str) -> Fixture {
    let dir = tempdir().expect("temp dir");
    let target = dir.path().join("subject.txt");
    fs::write(&target, A_MACHINE_BODY).expect("write the subject");
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");
    let machine_dir = dir.path().join("machines");
    fs::create_dir_all(&machine_dir).expect("create the machine directory");
    for name in machines {
        match name.strip_suffix('/') {
            Some(directory) => {
                fs::create_dir_all(machine_dir.join(directory)).expect("create a directory")
            }
            None => fs::write(machine_dir.join(name), A_MACHINE_BODY).expect("write a machine"),
        }
    }
    let edited_path = dir.path().join(edited).display().to_string();
    let casefile = dir.path().join("fixture.cases");
    fs::write(
        &casefile,
        format!(
            "{LIVE_SELECTOR}\n\
             mutation_targets {}\n\
             mutation_targets_glob '{}/{pattern}'\n\
             mutation_oracles {}\n\n\
             mutation_case \"edits a file of the fixture\" <<'PY'\n\
             edit({edited_path:?}, \"x + 1\", \"x + 2\")\n\
             PY\n",
            target.display(),
            machine_dir.display(),
            oracle.display()
        ),
    )
    .expect("write the casefile");
    Fixture {
        _dir: dir,
        casefile,
        target,
    }
}

/// The `target` lines `scripts/mutate --declares` prints for a casefile, with
/// the fixture directory taken off the front so a test names `machines/a_sm.go`.
fn declared_targets_of(f: &Fixture) -> Vec<String> {
    let out = Command::new(repo_root().join("scripts/mutate"))
        .arg("--declares")
        .arg(&f.casefile)
        .env("SCE_MUTATION_INFLIGHT_DIR", inflight_dir(&f.casefile))
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --declares");
    assert!(
        out.status.success(),
        "--declares refused a casefile with a glob target:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let fixture_dir = f.target.parent().expect("the fixture directory");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.strip_prefix("target\t"))
        .filter_map(|path| Path::new(path).strip_prefix(fixture_dir).ok())
        .map(|relative| relative.display().to_string())
        .collect()
}

/// A pattern declares the files the tree holds under it, and only files.
///
/// The derived set is what replaced a casefile's typed list of generated
/// machines, so the two things a typed list got right by construction have to
/// hold here too: a file the pattern does not match is not a target, and a
/// directory whose name matches is not a file a case can edit.
#[test]
fn a_glob_target_declares_the_files_under_the_pattern_and_only_files() {
    let f = glob_fixture(
        &["b_sm.go", "a_sm.go", "c.go", "d_sm.go/"],
        "*_sm.go",
        "subject.txt",
    );
    let targets = declared_targets_of(&f);
    assert_eq!(
        targets,
        ["subject.txt", "machines/a_sm.go", "machines/b_sm.go"],
        "the glob must declare every file it matches in byte order after the \
         plain declarations, and neither the unmatched file nor the directory"
    );
}

/// A file added under the pattern is a target with the casefile untouched.
///
/// This is the property the typed list lacked: a new machine owed the casefile
/// a line, and the owner of the machine had to remember it. The same casefile,
/// read again after a file appears, declares it.
#[test]
fn a_file_added_under_a_glob_is_declared_without_the_casefile_changing() {
    let f = glob_fixture(&["a_sm.go"], "*_sm.go", "subject.txt");
    let before = declared_targets_of(&f);
    assert!(
        !before.contains(&"machines/z_sm.go".to_string()),
        "the fixture already declared the file this test adds: {before:?}"
    );
    let machine_dir = f
        .target
        .parent()
        .expect("the fixture directory")
        .join("machines");
    fs::write(machine_dir.join("z_sm.go"), A_MACHINE_BODY).expect("add a machine");
    let after = declared_targets_of(&f);
    assert!(
        after.contains(&"machines/z_sm.go".to_string()),
        "a file added under the pattern was not declared: {after:?}"
    );
}

/// A case may edit a file that only the pattern declared, and the check
/// restores it, which is what makes the pattern a declaration and not a note.
#[test]
fn a_case_may_edit_a_file_only_a_glob_declared() {
    let f = glob_fixture(&["a_sm.go"], "*_sm.go", "machines/a_sm.go");
    let machine = f
        .target
        .parent()
        .expect("the fixture directory")
        .join("machines/a_sm.go");
    let (ok, output) = check(&f.casefile);
    assert!(
        ok,
        "the check refused a case aimed at a glob-declared file:\n{output}"
    );
    assert!(
        output.contains("applies       edits a file of the fixture"),
        "the case aimed at a glob-declared file did not report that it applies:\n{output}"
    );
    assert_eq!(
        fs::read_to_string(&machine).expect("read the machine"),
        A_MACHINE_BODY,
        "the check left the glob-declared file mutated: the pattern did not put it under the restore"
    );
}

/// A pattern that matches nothing is refused by the check, by name.
///
/// A set derived from the tree that came back empty reads like a casefile whose
/// targets stopped mattering, so the harness says so where the tree is read.
#[test]
fn a_glob_that_matches_no_file_is_refused() {
    let f = glob_fixture(&["c.go"], "*_sm.go", "subject.txt");
    assert_rejected(&f, "mutation_targets_glob matches no file");
}

/// `--declares` is the one mode that does not refuse an empty match: it runs in
/// trees that hold the harness and the corpus and nothing else, and declares
/// what it can resolve there.
#[test]
fn a_declaration_does_not_refuse_a_glob_that_matches_nothing() {
    let f = glob_fixture(&["c.go"], "*_sm.go", "subject.txt");
    let targets = declared_targets_of(&f);
    assert_eq!(
        targets,
        ["subject.txt"],
        "an empty glob must add no target to a declaration and must not stop it"
    );
}

/// The generated machine a tree target names, by its path under the root.
const TREE_TARGET: &str =
    "rust-integration:backends/rust/tests/src/integration/ai_loop/ai_loop_sm.rs";

/// A casefile whose one target is `tree_target` (`<tree>:<path>`, docs/adr/0097)
/// and whose one case edits `anchor` in it under that name.
fn tree_fixture(tree_target: &str, anchor: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("temp dir");
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");
    let casefile = dir.path().join("fixture.cases");
    fs::write(
        &casefile,
        format!(
            "{selector}\nmutation_targets {tree_target}\nmutation_oracles {oracle}\n\n\
             mutation_case \"the machine's state type is renamed\" <<'PY'\n\
             edit({tree_target:?}, {anchor:?}, \"pub enum Renamed\")\nPY\n",
            selector = LIVE_SELECTOR,
            oracle = oracle.display(),
        ),
    )
    .expect("write the casefile");
    (dir, casefile)
}

/// A target in a tree the checkout does not commit is checked against the tree
/// its actions write: the check materializes it into its own scratch and
/// applies the case there, so the case applies and nothing in the checkout is
/// written.
#[test]
fn a_tree_target_is_checked_against_the_tree_its_actions_write() {
    let (_dir, casefile) = tree_fixture(TREE_TARGET, "pub enum AiLoopState");
    let in_checkout = repo_root().join("backends/rust/tests/src/integration/ai_loop/ai_loop_sm.rs");
    let before = fs::read(&in_checkout).ok();
    let (ok, output) = check(&casefile);
    assert!(
        ok,
        "a case that edits a tree target by an anchor the tree holds was refused:\n{output}"
    );
    assert_eq!(
        labels_reported(&output),
        ["the machine's state type is renamed"],
        "the case was not reported as applying:\n{output}"
    );
    assert_eq!(
        fs::read(&in_checkout).ok(),
        before,
        "the check wrote the tree target's path in the checkout"
    );
}

/// A tree target whose tree places nothing at its path is refused by name: a
/// target that stands for no file would leave every case reading nothing it
/// declared.
#[test]
fn a_tree_target_the_tree_does_not_place_is_refused() {
    let (_dir, casefile) = tree_fixture(
        "rust-integration:backends/rust/tests/src/integration/ai_loop/no_such_sm.rs",
        "pub enum AiLoopState",
    );
    let (ok, output) = check(&casefile);
    assert!(
        !ok,
        "a tree target the tree does not place was accepted:\n{output}"
    );
    assert!(
        output.contains("names no file the round compiles"),
        "refused, but not for the reason under test:\n{output}"
    );
}

/// The machines a pattern over a tree names, by their paths under the root.
const TREE_PATTERN: &str = "rust-integration:backends/rust/tests/src/integration/ai_loop/*_sm.rs";

/// A casefile whose targets are a subject and `pattern`, a pattern over a tree
/// the checkout does not commit (`mutation_targets_glob '<tree>:<pattern>'`),
/// and whose one case edits the subject.
fn tree_pattern_fixture(pattern: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("temp dir");
    let subject = dir.path().join("subject.txt");
    fs::write(&subject, A_MACHINE_BODY).expect("write the subject");
    let oracle = dir.path().join("oracle.txt");
    fs::write(&oracle, "the assertions that would catch it\n").expect("write the oracle");
    let casefile = dir.path().join("fixture.cases");
    let subject_path = subject.display().to_string();
    fs::write(
        &casefile,
        format!(
            "{LIVE_SELECTOR}\nmutation_targets {subject_path}\n\
             mutation_targets_glob '{pattern}'\nmutation_oracles {oracle}\n\n\
             mutation_case \"edits the subject\" <<'PY'\n\
             edit({subject_path:?}, \"x + 1\", \"x + 2\")\nPY\n",
            oracle = oracle.display(),
        ),
    )
    .expect("write the casefile");
    (dir, casefile)
}

/// A pattern over a tree is declared as it stands: the checkout holds nothing
/// for it to match until a round writes the tree, so it is expanded there and
/// not when the casefile is read.
#[test]
fn a_tree_pattern_is_declared_as_it_stands() {
    let (_dir, casefile) = tree_pattern_fixture(TREE_PATTERN);
    let out = Command::new(repo_root().join("scripts/mutate"))
        .arg("--declares")
        .arg(&casefile)
        .env("SCE_MUTATION_INFLIGHT_DIR", inflight_dir(&casefile))
        .current_dir(repo_root())
        .output()
        .expect("run scripts/mutate --declares");
    assert!(
        out.status.success(),
        "--declares refused a casefile with a pattern over a tree:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let targets: Vec<&str> = stdout
        .lines()
        .filter_map(|line| line.strip_prefix("target\t"))
        .filter(|target| !target.ends_with("subject.txt"))
        .collect();
    assert_eq!(
        targets,
        [TREE_PATTERN],
        "the pattern over a tree was not declared as it stands"
    );
}

/// A pattern over a tree is expanded where the check writes the tree, so a
/// casefile that declares one applies, and nothing in the checkout is written.
#[test]
fn a_tree_pattern_is_checked_against_the_tree_its_actions_write() {
    let (_dir, casefile) = tree_pattern_fixture(TREE_PATTERN);
    let in_checkout = repo_root().join("backends/rust/tests/src/integration/ai_loop/ai_loop_sm.rs");
    let before = fs::read(&in_checkout).ok();
    let (ok, output) = check(&casefile);
    assert!(
        ok,
        "a casefile with a pattern the tree matches was refused:\n{output}"
    );
    assert_eq!(
        labels_reported(&output),
        ["edits the subject"],
        "the case was not reported as applying:\n{output}"
    );
    assert_eq!(
        fs::read(&in_checkout).ok(),
        before,
        "the check wrote a file the pattern matches in the checkout"
    );
}

/// A pattern over a tree that matches nothing the tree writes is refused by
/// name, as a tree target the tree does not place is.
#[test]
fn a_tree_pattern_the_tree_does_not_match_is_refused() {
    let (_dir, casefile) = tree_pattern_fixture(
        "rust-integration:backends/rust/tests/src/integration/ai_loop/*_no_such.rs",
    );
    let (ok, output) = check(&casefile);
    assert!(
        !ok,
        "a pattern over a tree that matches nothing was accepted:\n{output}"
    );
    assert!(
        output.contains("names no file the round compiles"),
        "refused, but not for the reason under test:\n{output}"
    );
}

/// Run `function` of scripts/lib/sce_codegen.sh with `args`, the variables
/// that say a build machine placed the run removed and `env` set; return
/// (success, stdout, stderr).
fn codegen_locator(function: &str, args: &[&str], env: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new("bash");
    command
        .arg("-c")
        .arg("source \"$1\"; shift; \"$@\"")
        .arg("locator")
        .arg(repo_root().join("scripts/lib/sce_codegen.sh"))
        .arg(function)
        .args(args)
        .env_remove("BX_GRANT_CORES")
        .env_remove("GITHUB_ACTIONS")
        .current_dir(repo_root());
    for (name, value) in env {
        command.env(name, value);
    }
    let out = command.output().expect("run the generator's locator");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// A build machine is what bx or a hosted runner says it is: a run bx placed
/// carries its grant of cores, a hosted runner says `GITHUB_ACTIONS=true`, and
/// a shell with neither is a developer's machine.
#[test]
fn a_build_machine_is_said_by_bx_or_a_hosted_runner() {
    for (env, want) in [
        (&[][..], false),
        (&[("BX_GRANT_CORES", "4")][..], true),
        (&[("GITHUB_ACTIONS", "true")][..], true),
        (&[("GITHUB_ACTIONS", "false")][..], false),
    ] {
        let (on_one, _, stderr) = codegen_locator("sce_codegen_on_a_build_machine", &[], env);
        assert_eq!(
            on_one, want,
            "with {env:?} the locator answered that this is a build machine: {on_one}\n{stderr}"
        );
    }
}

/// Off a build machine, with no generator built from the sources, the check of
/// a tree target builds nothing and is refused with the command that runs it
/// where the build is placed. The root is an empty directory, which holds no
/// generator; a build attempted there would fail with cargo's words and not
/// these.
#[test]
fn a_check_with_no_generator_off_a_build_machine_is_refused_with_its_bx_command() {
    let root = tempdir().expect("temp dir");
    let root_text = root.path().display().to_string();
    let (ok, stdout, stderr) = codegen_locator(
        "sce_codegen_require_where_built",
        &[&root_text, "scripts/mutate", "--check", "the.cases"],
        &[],
    );
    assert!(
        !ok,
        "a locator with no generator to give gave one: {stdout}"
    );
    assert!(
        stdout.is_empty(),
        "the refusal printed a path where it built nothing: {stdout}"
    );
    assert!(
        stderr.contains("bx -- scripts/mutate --check the.cases"),
        "the refusal does not name the bx command that runs the check:\n{stderr}"
    );
    assert!(
        !root.path().join("target").exists(),
        "the refusal built in the root it refused:\n{stderr}"
    );
}
