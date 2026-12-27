// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! With `SCE_FILE_ROOT` naming a folder, the command reads the suite's
//! document and what a document names inside it or not at all, and says of a
//! file outside it what it says of one that is not there.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The directory `name` of this target's scratch directory, empty.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("the last run's directory is removed");
    }
    std::fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

/// How the command ends for the suite in `suite` that includes `href`,
/// `SCE_FILE_ROOT` naming `folder`, and what it prints.
fn validated(suite: &Path, href: &str, folder: Option<&Path>) -> (Option<i32>, String) {
    let document = suite.join("suite.scxml");
    std::fs::write(
        &document,
        format!(
            "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
             xmlns:xi=\"http://www.w3.org/2001/XInclude\" version=\"1.0\" \
             sce:kind=\"test-suite\" name=\"suite\">\n  <xi:include href=\"{href}\"/>\n</scxml>\n"
        ),
    )
    .expect("the suite is written");
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-ttcn3-validate"));
    command
        .env_remove("SCE_FILE_ROOT")
        .arg(&document)
        .arg(suite);
    if let Some(folder) = folder {
        command.env("SCE_FILE_ROOT", folder);
    }
    let output = command.output().expect("the validator runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The directory holds the files of an export, each empty, so a suite whose
/// documents are read ends in the words for a witness that does not read.
#[test]
fn a_file_outside_the_folder_is_answered_as_one_that_is_not_there() {
    let root = scratch("confined");
    let suite = root.join("suites");
    std::fs::create_dir(&suite).expect("the suite's directory");
    std::fs::write(
        root.join("limits.xml"),
        "<fragment xmlns:sce=\"http://sce.dev/ext\">\
         <sce:module-parameter id=\"limit\" type=\"uint8\" value=\"1\"/></fragment>",
    )
    .expect("the part is written");
    for name in ["suite_Types.ttcn", "suite.ttcn", "suite.witness.json"] {
        std::fs::write(suite.join(name), "").expect("the export is written");
    }

    for folder in [None, Some(root.as_path())] {
        let (status, said) = validated(&suite, "../limits.xml", folder);
        assert_eq!(status, Some(2), "{said}");
        assert!(
            said.contains("witness") && !said.contains("limits.xml"),
            "{folder:?}: {said}"
        );
    }

    let (status, outside) = validated(&suite, "../limits.xml", Some(&suite));
    assert_eq!(status, Some(2), "{outside}");
    assert!(outside.contains("'../limits.xml'"), "{outside}");
    let (_, absent) = validated(&suite, "../absent.xml", Some(&suite));
    assert_eq!(outside.replace("limits.xml", "absent.xml"), absent);

    // A folder that is none confines: not even the suite's document is read.
    let (status, nowhere) = validated(&suite, "../limits.xml", Some(&root.join("absent")));
    assert_eq!(status, Some(2), "{nowhere}");
    assert!(nowhere.contains("suite.scxml"), "{nowhere}");
}
