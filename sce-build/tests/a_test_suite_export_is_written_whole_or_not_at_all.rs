// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen export-ttcn3` writes a suite's types module, its manifest,
//! its behaviour module and the correspondence witness of the two modules,
//! the text the library exports, each module under the header every
//! generated source carries, or, when the suite or the document is refused,
//! no file at all (docs/SCE_TEST_PROFILE.md §9.4, §9.5). What a file outside
//! the folder `SCE_FILE_ROOT` names is answered with is one such refusal.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::profile_suite::{write_file, write_suite_of_enum, write_suite_that_includes};
use sce_ttcn3_validator::documents::{Confinement, Directory, Documents};

fn job_suite() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_profile/job_suite.scxml")
}

/// What `export-ttcn3` does with `suite`: `global` stands before the
/// subcommand (`--error-format`), and the files go to `out`.
fn export(global: &[&str], suite: &Path, out: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(global)
        .arg("export-ttcn3")
        .arg(suite)
        .arg("--output-dir")
        .arg(out)
        .output()
        .expect("invoke sce-codegen")
}

/// The names of the files in `dir`, sorted.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("read the output directory")
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The text of the module at `path` after the header every generated source
/// carries, which it is held to open with: the banner, its `source-hash`,
/// and a `source` line naming the suite, the one document it was exported
/// from (ADR 0094).
fn below_the_header(path: &Path) -> String {
    let module = read(path);
    let mut lines = module.splitn(4, '\n');
    assert_eq!(
        lines.next(),
        Some(format!("// {}", sce_build::forge::drift::HEADER_BANNER).as_str()),
        "{}",
        path.display()
    );
    assert!(
        lines
            .next()
            .is_some_and(|line| line.starts_with("// source-hash: ")),
        "{module}"
    );
    assert_eq!(lines.next(), Some("// source: job_suite.scxml"), "{module}");
    lines.next().unwrap_or_default().to_string()
}

/// The files are the library's export, all four: each module after its two
/// header lines, and the manifest and the witness as they are, each ending
/// in a newline.
#[test]
fn a_suite_is_written_as_the_library_exports_it() {
    let out = tempfile::tempdir().expect("a scratch directory");
    let run = export(&[], &job_suite(), out.path());
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        listing(out.path()),
        [
            "job_suite.ttcn",
            "job_suite.witness.json",
            "job_suite_Types.manifest.json",
            "job_suite_Types.ttcn"
        ]
    );
    let library = sce_build::ttcn3_export::export_suite(&job_suite(), &[])
        .expect("the job suite is exported");

    assert_eq!(
        below_the_header(&out.path().join("job_suite_Types.ttcn")),
        format!("{}\n", library.types_module)
    );
    assert_eq!(
        below_the_header(&out.path().join("job_suite.ttcn")),
        format!("{}\n", library.behaviour_module)
    );
    assert_eq!(
        read(&out.path().join("job_suite_Types.manifest.json")),
        format!("{}\n", library.manifest)
    );
    assert_eq!(
        read(&out.path().join("job_suite.witness.json")),
        format!("{}\n", library.witness)
    );
}

/// A suite the export refuses is refused on the wire, and leaves no file.
#[test]
fn a_refused_suite_writes_nothing() {
    let documents = tempfile::tempdir().expect("a scratch directory");
    let suite = write_suite_of_enum(documents.path(), "inconc");
    let out = tempfile::tempdir().expect("a scratch directory");
    let run = export(&["--error-format=json"], &suite, out.path());
    assert!(!run.status.success(), "a refused suite is exported");
    let stderr = String::from_utf8_lossy(&run.stderr);
    let record: serde_json::Value = stderr
        .lines()
        .find_map(|line| serde_json::from_str(line.trim()).ok())
        .unwrap_or_else(|| panic!("a diagnostic record:\n{stderr}"));
    assert_eq!(record["code"], "test-profile/export-name", "{record}");
    assert_eq!(record["actual"], "inconc", "{record}");
    assert_eq!(listing(out.path()), Vec::<String>::new());
}

/// A document that is no test suite is refused by saying what the command
/// reads, and leaves no file.
#[test]
fn a_document_that_is_no_suite_writes_nothing() {
    let template = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/test_profile/job_report.scxml");
    let out = tempfile::tempdir().expect("a scratch directory");
    let run = export(&[], &template, out.path());
    assert!(!run.status.success(), "a template is exported as a suite");
    assert!(
        String::from_utf8_lossy(&run.stderr)
            .contains("export-ttcn3 reads a test suite (sce:kind=\"test-suite\")"),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(listing(out.path()), Vec::<String>::new());
}

/// A file an include names outside the folder `SCE_FILE_ROOT` names is
/// answered as one that is not there, by the command and by the validator of
/// its export (docs/SCE_TEST_PROFILE.md §9.4) alike: neither says that it is.
/// Inside the folder it is read.
#[test]
fn an_include_out_of_the_folder_is_answered_as_a_missing_file_by_both_readers() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_file(
        dir.path(),
        "outside/settled.xml",
        "<fragment xmlns=\"http://www.w3.org/2005/07/scxml\">\n\
         <state id=\"settled\"><transition target=\"done\"/></state>\n</fragment>\n",
    );
    let inside = dir.path().join("suites");
    std::fs::create_dir(&inside).expect("the suite's directory");
    let said = |href: &str, folder: &Path| {
        let suite =
            write_suite_that_includes(&inside, &format!("  <xi:include href=\"{href}\"/>\n"));
        let out = tempfile::tempdir().expect("a scratch directory");
        let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .env("SCE_FILE_ROOT", folder)
            .args(["--error-format", "json", "export-ttcn3"])
            .arg(&suite)
            .arg("--output-dir")
            .arg(out.path())
            .output()
            .expect("the generator runs");
        let directory =
            Directory::new(&inside).confined(Confinement::named(Some(folder.as_os_str())));
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            Documents::read(&directory, "probe_suite.scxml")
                .err()
                .map(|error| error.to_string()),
        )
    };
    // The folder that holds both directories lets the file be read.
    let (exported, stderr, refusal) = said("../outside/settled.xml", dir.path());
    assert!(exported, "{stderr}");
    assert_eq!(refusal, None);

    let (exported, stderr, outside) = said("../outside/settled.xml", &inside);
    assert!(
        !exported && stderr.contains("xml/xinclude-not-found"),
        "{stderr}"
    );
    let outside = outside.expect("a file outside the folder");
    let (exported, stderr, missing) = said("../outside/missing.xml", &inside);
    assert!(
        !exported && stderr.contains("xml/xinclude-not-found"),
        "{stderr}"
    );
    assert_eq!(
        outside.replace("settled.xml", "missing.xml"),
        missing.expect("a file that is not there"),
        "the validator says of a file outside the folder what it says of none"
    );
}
