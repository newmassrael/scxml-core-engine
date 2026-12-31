// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A round builds its restored tree once, behind the last case, and reads there
// whether anything of a case is left in what was built (docs/adr/0251, D2).
//
// A build behind every case was 23% of the minutes of 244 jobs, and said the same
// thing 1038 times. One build at the end says it for the casefile, if it looks at
// more than the executables the round runs: a library or a generated file that still
// holds a case is what the next casefile's first build starts from.
//
// The real harness runs over two small real projects, one built by cargo and one by
// CMake. Each can be told to leave something of a case behind in a file that no test
// reads, so that the tests are as green as before and their executables the same.

use std::fs;
use std::process::Command;

use sce_repository_tests::mutation_probe::{account_after, verdict_of, Probe};
use sce_repository_tests::repository::root;

const MANIFEST: &str = "[package]\n\
     name = \"leftprobe\"\n\
     version = \"0.0.0\"\n\
     edition = \"2021\"\n\n\
     [workspace]\n";

const LIB: &str = "pub fn first(given: u32) -> u32 {\n    given + 1\n}\n\n\
     pub fn second(given: u32) -> u32 {\n    given * 2\n}\n\n\
     pub fn third(given: u32) -> u32 {\n    given / 2\n}\n";

const ORACLE: &str = "#[test]\n\
     fn each_is_what_it_says() {\n    \
     assert_eq!(leftprobe::first(4), 5);\n    \
     assert_eq!(leftprobe::second(4), 8);\n    \
     assert_eq!(leftprobe::third(4), 2);\n}\n";

/// Runs for every build whose library is not the one of the build before, and says
/// so in `builds` beside the manifest. With `left-behind` there too, what it writes
/// for a library that holds the second case stays when the library no longer does.
const BUILD: &str = r#"use std::io::Write;

fn main() {
    println!("cargo::rerun-if-changed=src/lib.rs");
    let mut builds = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("builds")
        .unwrap();
    writeln!(builds, "built").unwrap();
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("made.txt"), "made of every library").unwrap();
    let library = std::fs::read_to_string("src/lib.rs").unwrap();
    if std::path::Path::new("left-behind").exists() && library.contains("given * 3") {
        std::fs::write(out.join("left.txt"), "made of the second case").unwrap();
    }
}
"#;

const LABELS: [&str; 3] = [
    "the first adds two",
    "the second is threefold",
    "the third is a third",
];

fn crate_probe(name: &str) -> (Probe, String) {
    let p = Probe::new(
        name,
        &[
            ("Cargo.toml", MANIFEST),
            ("build.rs", BUILD),
            ("src/lib.rs", LIB),
            ("tests/oracle.rs", ORACLE),
        ],
    );
    let casefile = format!(
        "mutation_tests --manifest-path {} --test oracle\n\
         mutation_targets {}\n\
         mutation_oracles {}\n\n{}{}{}",
        p.path("Cargo.toml"),
        p.path("src/lib.rs"),
        p.path("tests/oracle.rs"),
        p.case(LABELS[0], "src/lib.rs", "given + 1", "given + 2"),
        p.case(LABELS[1], "src/lib.rs", "given * 2", "given * 3"),
        p.case(LABELS[2], "src/lib.rs", "given / 2", "given / 3"),
    );
    (p, casefile)
}

/// Turns red if the restored tree is built behind a case that is not the last, which
/// is what the round used to pay for, or behind none, which would leave the last case
/// in the tree and the others unread.
#[test]
fn the_restored_tree_is_built_once_behind_the_last_case() {
    for (options, builds) in [
        // Before the first case, one a case, and one behind them.
        (&[][..], 5),
        // Before the first case, one a case, and one behind each.
        (&["--build-after-each-case"][..], 7),
    ] {
        let (p, casefile) = crate_probe(&format!("restored-{builds}"));
        let (status, round) = p.round_asked(options, &casefile, &[]);
        for label in LABELS {
            assert!(
                verdict_of(&round, label).starts_with("CAUGHT"),
                "{options:?}: {round}"
            );
        }
        assert_eq!(status, Some(0), "{options:?}: {round}");
        let built = fs::read_to_string(p.root().join("builds")).expect("the build says it ran");
        assert_eq!(built.lines().count(), builds, "{options:?}: {round}");
        assert_eq!(
            fs::read_to_string(p.root().join("src/lib.rs")).expect("the library"),
            LIB,
            "{options:?}: the source was not put back"
        );
    }
}

/// The file no test reads differs after the last case, so no verdict of the casefile
/// stands, the record says so of each case, and the caller is told which file it is.
#[test]
fn what_a_case_left_in_a_product_takes_the_verdicts_of_its_casefile() {
    let (p, casefile) = crate_probe("left-behind-once");
    p.write("left-behind", "");
    let left = p.root().join("told");
    let (status, round) = p.round_asked(
        &[],
        &casefile,
        &[("SCE_MUTATION_PRODUCTS_LEFT", left.as_os_str())],
    );
    assert_eq!(
        status,
        Some(4),
        "the tree is not the one the round began from, which is a status of its own:\n{round}"
    );
    assert!(
        round.contains("every source is the baseline's again and what is built of them is not"),
        "{round}"
    );
    assert!(
        round.contains(&format!(
            "scripts/mutate --build-after-each-case {}",
            p.root().join("probe.cases").display()
        )),
        "the round does not say how to find the case that left it:\n{round}"
    );
    let record = p.record();
    for label in LABELS {
        assert!(round.contains(&format!("not judged: {label}")), "{round}");
        assert!(
            record.contains(&format!("\"label\": \"{label}\"")),
            "{record}"
        );
    }
    assert_eq!(record.matches("\"UNJUDGED\"").count(), 3, "{record}");
    assert!(!record.contains("\"CAUGHT\""), "{record}");

    // That file and no other: what is built of the same sources is the same.
    let told = fs::read_to_string(&left).expect("the caller is told");
    assert_eq!(told.lines().count(), 1, "{told}");
    assert!(told.ends_with("/left.txt\n"), "{told}");
}

/// With a build behind each case the file is named under the case that left it, and
/// the verdicts stand, each read of a tree seen to be restored.
#[test]
fn a_build_after_each_case_names_the_case_that_left_something() {
    let (p, casefile) = crate_probe("left-behind-each");
    p.write("left-behind", "");
    let (status, round) = p.round_asked(&["--build-after-each-case"], &casefile, &[]);
    assert_eq!(status, Some(0), "{round}");
    let accounts = LABELS.map(|label| account_after(&round, label));
    assert!(
        accounts[1].contains("/left.txt") && accounts[1].contains("baseline retaken"),
        "{round}"
    );
    for account in [&accounts[0], &accounts[2]] {
        assert!(!account.contains("left.txt"), "{round}");
    }
    assert_eq!(p.record().matches("\"CAUGHT\"").count(), 3, "{round}");
}

/// A library the test links, and a file the build makes of the library's source and
/// only ever adds to, which no program reads. Its debug information is split as SCE's
/// own is, and gcc marks each compile of that with a number it picks anew, in the
/// object and so in the library (scripts/lib/mutation_artifact_hash.sh).
const CMAKELISTS: &str = r#"cmake_minimum_required(VERSION 3.16)
project(leftprobe C)
enable_testing()
add_compile_options(-gsplit-dwarf)
add_library(subject STATIC subject.c)
add_custom_command(OUTPUT note.txt
    COMMAND ${CMAKE_COMMAND} -E cat ${CMAKE_CURRENT_SOURCE_DIR}/subject.c >> note.txt
    DEPENDS subject.c)
add_custom_target(note DEPENDS note.txt)
add_executable(oracle oracle.c)
target_link_libraries(oracle PRIVATE subject)
if(NOTED)
    add_dependencies(oracle note)
endif()
add_test(NAME oracle COMMAND oracle)
"#;

const SUBJECT_C: &str = "int doubled(int x) {\n    return x * 2;\n}\n";
const ORACLE_C: &str = "int doubled(int x);\n\n\
     int main(void) {\n    return doubled(3) == 6 ? 0 : 1;\n}\n";
const TRIPLED: &str = "doubling is threefold";

fn tree_probe(name: &str, generator: &str, noted: bool) -> (Probe, String) {
    let p = Probe::new(
        name,
        &[
            ("CMakeLists.txt", CMAKELISTS),
            ("subject.c", SUBJECT_C),
            ("oracle.c", ORACLE_C),
        ],
    );
    let build = p.root().join("build");
    let out = Command::new("cmake")
        .args(["-G", generator, "-DCMAKE_BUILD_TYPE=Debug"])
        .arg(format!("-DNOTED={}", if noted { "ON" } else { "OFF" }))
        .arg("-S")
        .arg(p.root())
        .arg("-B")
        .arg(&build)
        .output()
        .expect("run cmake");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let casefile = format!(
        "mutation_ctest --test-dir {} -R '^oracle$'\n\
         mutation_targets {}\n\
         mutation_oracles {}\n\n{}",
        build.strip_prefix(root()).expect("in the tree").display(),
        p.path("subject.c"),
        p.path("oracle.c"),
        p.case(TRIPLED, "subject.c", "x * 2", "x * 3"),
    );
    (p, casefile)
}

fn ninja() -> bool {
    sce_gen_toolchain::toolchain::require_or_skip(
        "ninja",
        "the outputs a ctest round's build makes",
    )
    .is_some()
}

/// The objects and the library of a restored tree are what they were, and are looked
/// at: the one output that is not is named, though no program reads it. An output the
/// tests are not made from is none of a later casefile's.
#[test]
fn the_products_of_a_ctest_round_are_what_its_build_makes_on_the_way() {
    if !ninja() {
        return;
    }
    let (p, casefile) = tree_probe("noted", "Ninja", true);
    let left = p.root().join("told");
    let given = [("SCE_MUTATION_PRODUCTS_LEFT", left.as_os_str())];
    let (status, round) = p.round_asked(&[], &casefile, &given);
    assert_eq!(status, Some(4), "{round}");
    let told = fs::read_to_string(&left).expect("the caller is told");
    assert_eq!(told, format!("{}\n", p.path("build/note.txt")), "{round}");

    let (p, casefile) = tree_probe("unnoted", "Ninja", false);
    let (status, round) = p.round_asked(&[], &casefile, &[]);
    assert_eq!(status, Some(0), "{round}");
    assert!(verdict_of(&round, TRIPLED).starts_with("CAUGHT"), "{round}");
}

/// Where nothing names what a build makes, one build behind the last case would show
/// less than it claims, so the tree is built behind each, and the round says so.
#[test]
fn a_tree_whose_outputs_nothing_names_is_built_restored_after_each_case() {
    let (p, casefile) = tree_probe("unnamed", "Unix Makefiles", false);
    let (status, round) = p.round_asked(&[], &casefile, &[]);
    assert_eq!(status, Some(0), "{round}");
    assert!(
        round.contains("the tree is built restored after each case"),
        "{round}"
    );
}
