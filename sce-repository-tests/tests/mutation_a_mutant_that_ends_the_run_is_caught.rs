// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A mutant that ends the run of the tests is caught, and the verdict says by
//! what, whichever runner the round uses.
//!
//! `scripts/mutate` holds the count of tests a mutant ran against the
//! baseline's, since a case that changes which tests exist has not been judged
//! by the same suite. A mutant that ends the process its tests run in, or that
//! breaks the fixture they wait for, changes the count too, and was read as
//! that: six Swift cases whose mutants had trapped answered "ran 80 tests,
//! baseline ran 2", and a C11 case that broke the test its judge requires
//! answered "ran 1 tests, baseline ran 2". Neither is a doubt. The baseline ran
//! those tests to their end and the mutant did not.
//!
//! `mutation_a_binary_that_dies_is_not_a_survivor` holds the cargo runner to
//! this and `mutation_a_go_panic_leaves_the_tests_red` a panic of Go's; the
//! rest is here. Each runs the real harness over a project of its own. Where a
//! tool is one a test machine need not have, a stand-in prints what the tool
//! prints: what is judged is the harness's reading of it.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use sce_gen_toolchain::toolchain;
use sce_repository_tests::mutation_probe::{account_after, verdict_of, Probe};
use sce_repository_tests::repository::root;
use tempfile::tempdir;

/// The round caught `label` by the end of the run it says `how` of.
fn assert_ended_the_run(round: &str, label: &str, how: &str) {
    let line = verdict_of(round, label);
    assert!(
        line.starts_with("CAUGHT") && line.contains("it ended the test run"),
        "a mutant that ends the run is caught by that, and was read as {line:?}:\n{round}"
    );
    assert!(
        account_after(round, label).contains(how),
        "the verdict did not say {how:?}:\n{round}"
    );
}

/// `file` of the probe, made a program.
fn executable(probe: &Probe, file: &str) {
    fs::set_permissions(probe.root().join(file), fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|e| panic!("make {file} a program: {e}"));
}

#[test]
fn a_go_binary_that_ends_without_a_word_is_caught() {
    if toolchain::require_or_skip("go", "build the probe a mutant ends").is_none() {
        return;
    }
    let p = Probe::new(
        "ends-go",
        &[
            ("go.mod", "module endsprobe\n\ngo 1.21\n"),
            (
                "subject.go",
                "package probe\n\nimport \"os\"\n\nvar leave = os.Exit\n\nfunc Value() int {\n\treturn 1\n}\n",
            ),
            (
                "subject_test.go",
                "package probe\n\nimport \"testing\"\n\n\
                 func TestFirst(t *testing.T) {}\n\n\
                 func TestSecond(t *testing.T) {\n\tif Value() != 1 {\n\t\tt.Fatal(\"not one\")\n\t}\n}\n\n\
                 func TestThird(t *testing.T) {}\n",
            ),
        ],
    );
    let ends = "the subject ends the process";
    let wrong = "the subject answers wrong";
    let round = p.round(&format!(
        "mutation_go {} .\nmutation_targets {}\nmutation_oracles {}\n\n{}{}",
        p.path("").trim_end_matches('/'),
        p.path("subject.go"),
        p.path("subject_test.go"),
        p.case(ends, "subject.go", "\treturn 1", "\tleave(3)\n\treturn 1"),
        p.case(wrong, "subject.go", "\treturn 1", "\treturn 2"),
    ));
    assert!(
        round.contains("baseline: 3 tests, 0 failing"),
        "the probe's baseline did not run its three tests:\n{round}"
    );
    assert_ended_the_run(
        &round,
        ends,
        "exited with status 3 before it reported a result",
    );
    let line = verdict_of(&round, wrong);
    assert!(
        line.starts_with("CAUGHT") && line.contains("1/3 red"),
        "a mutant whose run came to its end is counted by its tests, and was read as \
         {line:?}:\n{round}"
    );
}

#[test]
fn a_python_interpreter_that_ends_under_a_test_is_caught() {
    let Some(python) = toolchain::require_or_skip("python3", "run a round over pytest") else {
        return;
    };
    let imports = Command::new(&python)
        .args(["-c", "import pytest"])
        .output()
        .expect("run python3");
    if !imports.status.success() {
        let said = String::from_utf8_lossy(&imports.stderr);
        assert!(
            said.contains("No module named 'pytest'"),
            "python3 has a pytest that does not import:\n{said}"
        );
        toolchain::skipped("a_python_interpreter_that_ends_under_a_test_is_caught: no pytest");
        return;
    }
    let p = Probe::new(
        "ends-pytest",
        &[
            ("subject.py", "import os\n\n\ndef value():\n    return 1\n"),
            (
                "test_oracle.py",
                "import subject\n\n\ndef test_first():\n    pass\n\n\n\
                 def test_value_is_one():\n    assert subject.value() == 1\n",
            ),
        ],
    );
    let ends = "the subject ends the interpreter";
    let unread = "the subject does not import";
    let round = p.round(&format!(
        "mutation_pytest {}\nmutation_runtime_targets {}\nmutation_oracles {}\n\n{}{}",
        p.path("").trim_end_matches('/'),
        p.path("subject.py"),
        p.path("test_oracle.py"),
        p.case(ends, "subject.py", "    return 1", "    os._exit(9)"),
        p.case(unread, "subject.py", "import os", "import no_such_module"),
    ));
    assert!(
        round.contains("baseline: 2 tests, 0 failing"),
        "the probe's baseline did not run its two tests:\n{round}"
    );
    assert_ended_the_run(
        &round,
        ends,
        "exited with status 9 before it reported a result",
    );
    assert!(
        !verdict_of(&round, unread).contains("it ended the test run"),
        "pytest itself said that a test file does not import, so nothing ended it:\n{round}"
    );
}

/// What `swift` prints of two tests, and of a run a trap ended in the second:
/// SwiftPM leaves with a status of its own and says the signal in a line.
/// `swift test list` answers eighty tests, as it does for a package whatever
/// suite the round names.
const SWIFT: &str = r#"#!/bin/sh
case "$*" in
    *--show-bin-path*) printf '%s\n' "$PWD/.build/debug" ;;
    build*)
        mkdir -p .build/debug
        cp subject.txt .build/debug/ProbePackageTests.xctest
        ;;
    "test list"*) seq -f 'Probe.Suite/case%g()' 80 ;;
    test*)
        printf '✔ Test first() passed after 0.001 seconds.\n'
        if grep -q traps .build/debug/ProbePackageTests.xctest; then
            printf 'error: Exited with unexpected signal code 4\n'
            exit 1
        fi
        printf '✔ Test second() passed after 0.001 seconds.\n'
        printf '✔ Test run with 2 tests in 1 suite passed after 0.002 seconds.\n'
        ;;
esac
"#;

/// The release of Swift `bx.toml` pins, which is where the harness looks for
/// its `swift` under the home it is given.
fn pinned_swift() -> String {
    let out = Command::new("bash")
        .arg("-c")
        .arg("SCE_REPO_ROOT=$PWD; source scripts/lib/swift_pin.sh; sce_swift_pin_version")
        .current_dir(root())
        .output()
        .expect("read the pin");
    let version = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert!(!version.is_empty(), "bx.toml pins no Swift");
    version
}

#[test]
fn a_swift_test_that_traps_is_caught() {
    let p = Probe::new(
        "ends-swift",
        &[
            ("Package.swift", "// the manifest of a probe\n"),
            ("subject.txt", "answers\n"),
        ],
    );
    let home = tempdir().expect("a home of the probe's own");
    let bin = home
        .path()
        .join(".local/share/swift")
        .join(pinned_swift())
        .join("bin");
    fs::create_dir_all(&bin).expect("make the toolchain's directory");
    let swift = bin.join("swift");
    fs::write(&swift, SWIFT).expect("write the stand-in");
    fs::set_permissions(&swift, fs::Permissions::from_mode(0o755)).expect("make it a program");

    let traps = "the subject traps";
    let round = p.round_given(
        &format!(
            "mutation_swift {} --filter ProbeTests\nmutation_targets {}\nmutation_oracles {}\n\n{}",
            p.path("").trim_end_matches('/'),
            p.path("subject.txt"),
            p.path("Package.swift"),
            p.case(traps, "subject.txt", "answers", "traps"),
        ),
        &[("HOME", home.path().as_os_str())],
    );
    assert!(
        round.contains("baseline: 2 tests, 0 failing"),
        "the probe's baseline did not run its two tests:\n{round}"
    );
    assert_ended_the_run(
        &round,
        traps,
        "killed by signal 4 (ILL) before it reported a result",
    );
}

/// Gradle of one test task over two tests, whose JVM a mutant ends in the
/// second: the task fails, the status is in Gradle's words, and the report
/// holds the one test that had been judged.
const GRADLEW: &str = r#"#!/bin/sh
here="$(cd "$(dirname "$0")" && pwd)"
compile=0
artifacts=
reports=
for arg in "$@"; do
    case "$arg" in
        -Dsce.mutation.compileOnly=true) compile=1 ;;
        -Dsce.mutation.artifacts=*) artifacts="${arg#*=}" ;;
        -Dsce.mutation.reports=*) reports="${arg#*=}" ;;
    esac
done
mkdir -p "$here/build"
cp "$here/subject.txt" "$here/build/artifact.bin"
[ "$compile" = 1 ] && exit 0
mkdir -p "$artifacts" "$reports"
printf '%s\n' "$here/build/artifact.bin" > "$artifacts/ends.txt"
first='<testcase classname="ends.Subject" name="first"/>'
if grep -q halts "$here/build/artifact.bin"; then
    printf '<testsuite name="ends.Subject" tests="1" skipped="0" failures="0" errors="0">%s</testsuite>\n' \
        "$first" > "$reports/TEST-ends.Subject.xml"
    printf "Process 'Gradle Test Executor 7' finished with non-zero exit value 134\n"
    exit 1
fi
printf '<testsuite name="ends.Subject" tests="2" skipped="0" failures="0" errors="0">%s%s</testsuite>\n' \
    "$first" '<testcase classname="ends.Subject" name="second"/>' > "$reports/TEST-ends.Subject.xml"
"#;

#[test]
fn a_test_jvm_that_ends_is_caught() {
    let p = Probe::new(
        "ends-gradle",
        &[
            ("gradlew", GRADLEW),
            ("settings.gradle.kts", "include(\":ends\")\n"),
            ("subject.txt", "answers\n"),
        ],
    );
    executable(&p, "gradlew");
    let halts = "the subject halts the machine";
    let round = p.round(&format!(
        "mutation_gradle {} :ends:test\nmutation_targets {}\nmutation_oracles {}\n\n{}",
        p.path("").trim_end_matches('/'),
        p.path("subject.txt"),
        p.path("gradlew"),
        p.case(halts, "subject.txt", "answers", "halts"),
    ));
    assert!(
        round.contains("baseline: 2 tests, 0 failing"),
        "the probe's baseline did not run its two tests:\n{round}"
    );
    assert_ended_the_run(
        &round,
        halts,
        "the test JVM (killed by signal 6 (ABRT) before it reported a result)",
    );
}

// ── ctest: a fixture, and a program that is not gtest ──────────────

/// A judge that waits for what `prepare` makes, and one that waits for nothing.
const CMAKELISTS: &str = r#"cmake_minimum_required(VERSION 3.21)
project(ends_ctest C)
enable_testing()
add_executable(prepare prepare.c subject.c)
add_executable(judge judge.c)
add_executable(alone alone.c subject.c)
add_test(NAME prepare COMMAND prepare)
add_test(NAME judge COMMAND judge)
add_test(NAME alone COMMAND alone)
set_tests_properties(prepare PROPERTIES FIXTURES_SETUP prepared)
set_tests_properties(judge PROPERTIES FIXTURES_REQUIRED prepared)
"#;

const SUBJECT_C: &str =
    "int prepared(void) {\n    return 1;\n}\n\nint sound(void) {\n    return 1;\n}\n";

const PREPARE_C: &str = "#include <stdio.h>\nint prepared(void);\nint main(void) {\n    \
     if (!prepared()) {\n        printf(\"nothing was prepared\\n\");\n        return 1;\n    }\n    \
     return 0;\n}\n";

const ALONE_C: &str = "#include <stdio.h>\nint sound(void);\nint main(void) {\n    \
     if (!sound()) {\n        printf(\"the subject answered zero\\n\");\n        return 1;\n    }\n    \
     return 0;\n}\n";

/// The probe `name`, configured, with `subject` as its subject.
fn ctest_probe(name: &str, subject: &str) -> Probe {
    let p = Probe::new(
        name,
        &[
            ("CMakeLists.txt", CMAKELISTS),
            ("subject.c", subject),
            ("prepare.c", PREPARE_C),
            ("judge.c", "int main(void) {\n    return 0;\n}\n"),
            ("alone.c", ALONE_C),
        ],
    );
    let configured = Command::new("cmake")
        .arg("-S")
        .arg(p.root())
        .arg("-B")
        .arg(p.root().join("build"))
        .output()
        .expect("run cmake");
    assert!(
        configured.status.success(),
        "the probe does not configure:\n{}",
        String::from_utf8_lossy(&configured.stderr)
    );
    p
}

fn ctest_round(p: &Probe, cases: &str) -> String {
    p.round_given(
        &format!(
            "mutation_ctest --test-dir {} -R '^(judge|alone)$'\n\
             mutation_targets {}\nmutation_oracles {} {}\n\n{cases}",
            p.path("build"),
            p.path("subject.c"),
            p.path("judge.c"),
            p.path("alone.c"),
        ),
        &[("SCE_BUILD_JOBS", OsStr::new("2"))],
    )
}

#[test]
fn a_test_whose_fixture_a_mutant_broke_is_red_with_it() {
    let p = ctest_probe("ends-ctest", SUBJECT_C);
    let unprepared = "nothing is prepared";
    let unsound = "the subject is unsound";
    let round = ctest_round(
        &p,
        &format!(
            "{}{}",
            p.case(
                unprepared,
                "subject.c",
                "int prepared(void) {\n    return 1;",
                "int prepared(void) {\n    return 0;",
            ),
            p.case(
                unsound,
                "subject.c",
                "int sound(void) {\n    return 1;",
                "int sound(void) {\n    return 0;",
            ),
        ),
    );
    assert!(
        round.contains("baseline: 3 tests, 0 failing"),
        "the probe's baseline did not run its two tests and their fixture:\n{round}"
    );

    let line = verdict_of(&round, unprepared);
    assert!(
        line.starts_with("CAUGHT") && line.contains("2/3 red"),
        "the fixture and the test that waits for it are both red, and were read as \
         {line:?}:\n{round}"
    );
    assert!(
        account_after(&round, unprepared)
            .contains("judge (not started: a fixture it needs failed)"),
        "the verdict did not name the test that was not started:\n{round}"
    );

    let line = verdict_of(&round, unsound);
    assert!(
        line.starts_with("CAUGHT") && line.contains("1/3 red"),
        "a mutant that breaks no fixture is counted as it was, and was read as \
         {line:?}:\n{round}"
    );
}

#[test]
fn a_red_program_that_is_not_gtest_says_its_last_words() {
    let p = ctest_probe(
        "ends-words",
        &SUBJECT_C.replace(
            "int sound(void) {\n    return 1;",
            "int sound(void) {\n    return 0;",
        ),
    );
    let round = ctest_round(
        &p,
        &p.case(
            "any mutation",
            "subject.c",
            "int prepared(void) {\n    return 1;",
            "int prepared(void) {\n    return 0;",
        ),
    );
    assert!(
        round.contains("baseline is not green (1 failing)"),
        "the probe's subject is unsound before any case, which is a red baseline:\n{round}"
    );
    assert!(
        round.contains("---- alone ----") && round.contains("the subject answered zero"),
        "the refusal named no program, or not what it printed:\n{round}"
    );
}
