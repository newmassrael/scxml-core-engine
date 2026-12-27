// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A casefile names the test file its verdicts rest on, and the round runs that file's tests.
//!
//! The files of a package's tests may be the modules of one integration target
//! (`sce-build/tests/groups`), and cargo knows the target alone. So `scripts/mutate` reads the
//! file's name into the target's and runs of it the tests of the file (`mutation_cargo_selector`,
//! `scripts/lib/test_groups.py`). A round that ran the whole group would let a neighbour's failure
//! stand as the verdict of a file that saw nothing, and one that took a name it does not know for
//! no test at all would call every mutation a survivor.
//!
//! Held by real rounds over a probe crate whose group has a file that is red before any mutation:
//! a baseline that is green ran the named file and nothing beside it.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use sce_repository_tests::repository;
use tempfile::{tempdir, TempDir};

const MANIFEST: &str = "[package]\n\
     name = \"groupprobe\"\n\
     version = \"0.0.0\"\n\
     edition = \"2021\"\n\
     autotests = false\n\n\
     [[test]]\n\
     name = \"both\"\n\
     path = \"tests/groups/both.rs\"\n\n\
     [workspace]\n";

/// The subject every case mutates.
const LIB: &str = "pub fn value() -> u32 {\n    1\n}\n";

const GROUP: &str = "#[path = \"../named.rs\"]\nmod named;\n\
     #[path = \"../neighbour.rs\"]\nmod neighbour;\n";

/// Two tests, of which one alone reads the subject.
const NAMED: &str = "#[test]\n\
     fn the_value_is_one() {\n    assert_eq!(groupprobe::value(), 1);\n}\n\n\
     #[test]\n\
     fn nothing_is_read() {}\n";

/// Red whatever the subject says, and with a test of the same name as the named file's.
const NEIGHBOUR: &str = "#[test]\n\
     fn the_value_is_one() {\n    panic!(\"the neighbour ran\");\n}\n";

/// A probe crate under a path git ignores: `scripts/mutate` takes its root from git, and a
/// casefile names paths from there. Outside the workspace, by its own `[workspace]`.
struct Probe {
    root: PathBuf,
    path: String,
    ledger: TempDir,
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn probe(name: &str) -> Probe {
    let path = format!("tmp/group-{name}-{}", std::process::id());
    let root = repository::root().join(&path);
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("make src");
    fs::create_dir_all(root.join("tests/groups")).expect("make tests/groups");
    for (file, text) in [
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", LIB),
        ("tests/groups/both.rs", GROUP),
        ("tests/named.rs", NAMED),
        ("tests/neighbour.rs", NEIGHBOUR),
    ] {
        fs::write(root.join(file), text).expect("write a file of the probe");
    }
    Probe {
        root,
        path,
        ledger: tempdir().expect("a ledger of its own"),
    }
}

impl Probe {
    /// One round whose selector ends with `selector` and whose one case makes the subject two.
    fn round(&self, selector: &str) -> String {
        let path = &self.path;
        let casefile = self.root.join("probe.cases");
        fs::write(
            &casefile,
            format!(
                "mutation_tests --manifest-path {path}/Cargo.toml {selector}\n\
                 mutation_targets {path}/src/lib.rs\n\
                 mutation_oracles {path}/tests/named.rs\n\n\
                 mutation_case \"the subject is two\" <<'PY'\n\
                 edit(\"{path}/src/lib.rs\", \"    1\\n}}\", \"    2\\n}}\")\n\
                 PY\n"
            ),
        )
        .expect("write the casefile");
        let out = Command::new(repository::root().join("scripts/mutate"))
            .arg(&casefile)
            .current_dir(repository::root())
            .env("SCE_MUTATION_LEDGER_DIR", self.ledger.path())
            .output()
            .expect("run scripts/mutate");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    }
}

#[test]
fn a_round_runs_the_tests_of_the_file_its_casefile_names() {
    let round = probe("file").round("--test named");
    assert!(
        round.contains("baseline: 2 tests, 0 failing"),
        "the named file has two tests, both green, and its neighbour one that is red:\n{round}"
    );
    assert!(
        round.contains("CAUGHT"),
        "the file reads the subject:\n{round}"
    );
}

#[test]
fn a_filter_chooses_among_the_tests_of_the_file() {
    let probe = probe("filter");
    let round = probe.round("--test named the_value");
    assert!(
        round.contains("baseline: 1 tests, 0 failing") && round.contains("CAUGHT"),
        "the filter keeps one test of the named file, and no test of its neighbour:\n{round}"
    );
    let round = probe.round("--test named no_such_test");
    assert!(
        round.contains("ran no test: named `no_such_test` selects none in it"),
        "a filter that keeps nothing judges nothing, and is said by name:\n{round}"
    );
}

#[test]
fn a_name_that_is_no_file_is_refused_with_the_name() {
    let probe = probe("name");
    let round = probe.round("--test gone");
    assert!(
        round.contains("--test gone names no test target and no file of a group"),
        "{round}"
    );
    let round = probe.round("--test both");
    assert!(
        round.contains("--test both names a group of test files")
            && round.contains("(one of named, neighbour)"),
        "a casefile's verdicts rest on a file, so a group is not taken for one:\n{round}"
    );
}
