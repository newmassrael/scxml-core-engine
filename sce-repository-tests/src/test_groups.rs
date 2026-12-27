// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which program runs a test file.
//!
//! A lane names the targets cargo knows, and what a check says of a test it says of the file that
//! holds it: that the file reads the whole tree, starts `sce-codegen`, or gives a check up where a
//! tool is missing. The files of a package may be the modules of a few targets
//! (`sce-build/tests/groups`, docs/adr/0245, the amendment of 2026-12-27 on the groups), and
//! `scripts/lib/test_groups.py` is the one reader of which target holds which, for the scripts and
//! for the tests here.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use crate::repository;

/// One file of tests, and the target that runs it.
pub struct TestFile {
    pub package: String,
    pub target: String,
    /// The features cargo asks for before it builds the target.
    pub required_features: Vec<String>,
    /// The name of the file, which a casefile names it by.
    pub name: String,
    pub path: PathBuf,
}

impl TestFile {
    /// Whether the target runs other files beside this one, or could.
    pub fn is_grouped(&self) -> bool {
        self.name != self.target
    }
}

/// Every test file of the workspace.
pub fn files() -> &'static [TestFile] {
    static READ: OnceLock<Vec<TestFile>> = OnceLock::new();
    READ.get_or_init(|| {
        let out = Command::new("python3")
            .args(["-I", "scripts/lib/test_groups.py", "files"])
            .current_dir(repository::root())
            .output()
            .expect("python3 runs scripts/lib/test_groups.py");
        assert!(
            out.status.success(),
            "scripts/lib/test_groups.py files failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let read: Vec<TestFile> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(|line| {
                let fields: Vec<&str> = line.split('\t').collect();
                let [package, target, features, name, path] = fields[..] else {
                    panic!("`{line}` is not a row of scripts/lib/test_groups.py files");
                };
                TestFile {
                    package: package.to_string(),
                    target: target.to_string(),
                    required_features: features
                        .split(',')
                        .filter(|feature| !feature.is_empty())
                        .map(str::to_string)
                        .collect(),
                    name: name.to_string(),
                    path: PathBuf::from(path),
                }
            })
            .collect();
        assert!(
            read.len() > 500,
            "the workspace has {} test file(s), where it has hundreds: the reading broke",
            read.len()
        );
        read
    })
}

/// The names of the files the target `target` runs: its own where it is one file, and the name
/// itself where the workspace has no such target, which a fixture's has not.
pub fn files_of(target: &str) -> BTreeSet<String> {
    let of_the_target: BTreeSet<String> = files()
        .iter()
        .filter(|file| file.target == target)
        .map(|file| file.name.clone())
        .collect();
    if of_the_target.is_empty() {
        BTreeSet::from([target.to_string()])
    } else {
        of_the_target
    }
}

/// The targets that run the test file `name`: one, unless two packages have a file of the name.
pub fn targets_of(name: &str) -> BTreeSet<&'static str> {
    files()
        .iter()
        .filter(|file| file.name == name)
        .map(|file| file.target.as_str())
        .collect()
}
