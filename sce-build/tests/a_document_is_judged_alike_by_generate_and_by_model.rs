// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! One document has one judgement, whichever command reads it: `generate` and
//! `check` read a statechart through `SCXMLParser::parse_file`, `model` and
//! every formal judge through `formal::document_model::read_document`, and
//! both are held to the one judge of the static data model
//! (`forge::static_datamodel::check`), so a call's argument is held to the
//! bound its parameter states (docs/adr/0192, D3) by one function.
//!
//! What moves a judgement is then what the build is given, and a bound a name
//! carries is given its number by `--limit` (docs/adr/0050): a document one
//! build takes under `--limit drawn=16` is refused by a build given no limit,
//! by either command alike, and the refusal names the limit. A deployment that
//! generates under a limit gives `model` the same one, and the model is then
//! of the machine as built (docs/adr/0156, D17).
//!
//! The documents are written beside each other in a directory of their own,
//! but for the fixtures of the static data model every lane runs, which are
//! read where they are.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::formal::document_model::read_document;
use sce_build::limits::Limits;
use sce_build::parser::SCXMLParser;
use tempfile::{tempdir, TempDir};

/// A generic algorithm whose parameter takes a byte string of at most `N`
/// bytes, and answers its length.
const FRAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="framed">
  <sce:bound-param name="N"/>
  <sce:signature>
    <sce:param name="data" type="bytes[$N]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(data)"/>
  </sce:body>
</scxml>
"#;

/// A statechart that imports `framed` at 32 and hands it `payload`, a
/// variable of `bytes[held]`.
fn statechart(held: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="framed.scxml" as="Frame">
    <sce:bound-arg name="N" bound="32"/>
  </sce:import>
  <datamodel>
    <data id="payload" sce:type="bytes[{held}]" expr="''"/>
    <data id="out" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="out" expr="Frame(payload)"/></transition>
  </state>
</scxml>
"#
    )
}

/// What the refusal of an argument past its parameter's bound says of the
/// parameter, on every command.
const PAST_THE_PARAMETER: &str = "bytes[32], the most the parameter of `Frame` takes";

/// Each document of the bundle: the bound of `payload` as written, the limits
/// the build is given, and what the refusal says of the argument, none where
/// the document is taken. A bound the limit `drawn` gives its number is said
/// with the name and the number this build gives it.
const BUNDLE: [(&str, &[&str], Option<&str>); 5] = [
    ("32", &[], None),
    ("300", &[], Some("`payload`, a bytes[300],")),
    (
        "drawn=256",
        &[],
        Some("`payload`, a bytes[drawn=256] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
    (
        "drawn=256",
        &["drawn=64"],
        Some("`payload`, a bytes[drawn=64] as this build bounds `drawn` (`--limit drawn=N`"),
    ),
    ("drawn=256", &["drawn=16"], None),
];

/// The statechart of `held` and the algorithm it calls, in a directory of
/// their own.
fn documents(held: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("framed.scxml"), FRAMED).expect("write the algorithm");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, statechart(held)).expect("write the statechart");
    (dir, path)
}

/// What the read `generate` starts from says of the document at `path`.
fn read_to_generate(path: &Path) -> Result<(), String> {
    SCXMLParser::new()
        .parse_file(&path.to_string_lossy())
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
}

/// What the read `model` starts from says of it.
fn read_to_model(path: &Path) -> Result<(), String> {
    read_document(&path.to_string_lossy(), None)
        .map(|_| ())
        .map_err(|refusal| refusal.to_string())
}

/// The two reads take the same documents of the bundle and refuse the same,
/// in the same words, under the same limits; a bound a name carries is held
/// at the number the build gives the name, and its refusal names the limit.
/// Turns red if `read_document` judges an argument otherwise than
/// `parse_file`, if either read drops the limits of the build, or if the
/// refusal of an argument whose bound a limit moves stops naming the limit.
#[test]
fn a_statechart_is_read_alike_to_generate_and_to_model() {
    for (held, given, refused_as) in BUNDLE {
        let (_dir, path) = documents(held);
        let limits = Limits::parse(given.iter().copied()).expect("the limits are well formed");
        let _scope = sce_build::limits::scope(&limits);
        let generated = read_to_generate(&path);
        let modelled = read_to_model(&path);
        assert_eq!(generated, modelled, "bytes[{held}] under {given:?}");
        match (&generated, refused_as) {
            (Ok(()), None) => {}
            (Err(why), Some(argument)) => {
                assert!(why.contains(PAST_THE_PARAMETER), "{why}");
                assert!(
                    why.contains(argument),
                    "bytes[{held}] under {given:?}: {why}"
                );
            }
            (found, _) => panic!("bytes[{held}] under {given:?}: {found:?}"),
        }
    }
}

/// Every statechart among the fixtures of the static data model, which every
/// lane runs, is read alike by the two reads: taken by both, or refused by
/// both in the same words. Turns red if the read `model` starts from holds a
/// document to a rule the generator's does not, or lets one through.
#[test]
fn the_fixtures_every_lane_runs_are_read_alike_to_generate_and_to_model() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("the fixtures of the static data model")
        .map(|entry| entry.expect("a fixture").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "scxml")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("static_"))
        })
        .collect();
    fixtures.sort();
    assert!(
        fixtures.len() >= 100,
        "{} fixtures under {}",
        fixtures.len(),
        dir.display()
    );
    let mut taken = 0;
    for path in &fixtures {
        let generated = read_to_generate(path);
        let modelled = read_to_model(path);
        assert_eq!(generated, modelled, "{}", path.display());
        taken += usize::from(generated.is_ok());
    }
    assert!(
        taken >= 50,
        "{taken} of {} fixtures are taken, so the two reads are compared on refusals alone",
        fixtures.len()
    );
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// What `sce-codegen` says of the document at `path` run as `command` under
/// the limits `given`: whether it succeeded, and all it printed.
fn run(command: &[&str], given: &[&str], path: &Path) -> (bool, String) {
    let mut run = Command::new(sce_codegen_bin());
    run.arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json");
    for limit in given {
        run.arg("--limit").arg(limit);
    }
    let out = run
        .args(command)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// The binary's two commands are given the limits of one command line, and
/// judge the bundle alike: `check`, which judges as `generate` does, and
/// `model` refuse the same documents for the argument past its parameter's
/// bound, naming the limit where one moves it, and take the same under the
/// limit that makes the argument fit. Turns red if `--limit` reaches one
/// command and not the other, or if one command judges the call and the other
/// does not.
#[test]
fn the_commands_judge_a_call_alike_under_the_limits_of_their_command_line() {
    for (held, given, refused_as) in BUNDLE {
        let (_dir, path) = documents(held);
        let (checked, check_said) = run(&["check", "-l", "rust"], given, &path);
        let (modelled, model_said) = run(&["model"], given, &path);
        for (command, succeeded, said) in [
            ("check", checked, &check_said),
            ("model", modelled, &model_said),
        ] {
            assert_eq!(
                said.contains(PAST_THE_PARAMETER),
                refused_as.is_some(),
                "{command} of bytes[{held}] under {given:?}:\n{said}"
            );
            if let Some(argument) = refused_as {
                assert!(
                    !succeeded && said.contains(argument),
                    "{command} of bytes[{held}] under {given:?}:\n{said}"
                );
            }
        }
    }
}
