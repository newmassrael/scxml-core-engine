// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen deployment` on the binary a build runs (docs/adr/0077 §7): one
//! file named by the deployment, holding what its deploy input gives each field;
//! checkable with `--assert-unchanged`, so a changed capacity is drift; and a
//! gate that is not one refused before anything is written; and the build lists
//! of the tree it serves, given as `generate` takes them, make it state itself
//! to the tree's tables.
//!
//! What the file holds and what it refuses is held by `forge_conformance`, on the
//! library. These cases hold the command's side of it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch(label: &str) -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn codec() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources/codec_repeat_basic.scxml")
}

fn deploy_input(dir: &Path, frags: u32) -> PathBuf {
    let path = dir.join("deploy.yaml");
    std::fs::write(
        &path,
        format!("codecs:\n  codec_repeat_basic:\n    capacity:\n      frags: {frags}\n"),
    )
    .expect("write deploy input");
    path
}

/// A run of the command: `extra` before it, `lists` and `gates` among its
/// own flags.
fn deployment(deploy: &Path, out: &Path, extra: &[&str], lists: &[&str], gates: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command
        .args(["--error-format", "json"])
        .args(extra)
        .arg("deployment")
        .args(lists)
        .arg("--deploy")
        .arg(deploy)
        .args(["--name", "Narrow"])
        .arg("-o")
        .arg(out);
    for gate in gates {
        command.args(["--gate", gate]);
    }
    command
        .arg(codec())
        .output()
        .expect("run sce-codegen deployment")
}

/// The file is the deployment's name, holds the capacity its input gives, and a
/// second run over the same inputs is unchanged; a changed capacity is drift.
#[test]
fn the_file_holds_its_deploy_input_and_is_checkable_for_drift() {
    let dir = scratch("deployment-drift");
    let deploy = deploy_input(&dir, 2);
    let out = dir.join("tree");
    let run = deployment(&deploy, &out, &[], &[], &[]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = std::fs::read_to_string(out.join("narrow.rs")).expect("the deployment's file");
    assert!(text.contains("pub struct Narrow;"), "{text}");
    assert!(
        text.contains("BoundedList<T, 2, ::sce_forge_runtime::portable::Inline>"),
        "{text}"
    );

    let check = deployment(&deploy, &out, &["--assert-unchanged"], &[], &[]);
    assert!(
        check.status.success(),
        "a fresh file is unchanged: {}",
        String::from_utf8_lossy(&check.stderr)
    );
    deploy_input(&dir, 3);
    let check = deployment(&deploy, &out, &["--assert-unchanged"], &[], &[]);
    assert!(!check.status.success(), "a changed capacity is drift");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A gate is `<codec>=<cfg predicate>`; one that is not is refused, and nothing
/// is written.
#[test]
fn a_gate_that_is_not_one_is_refused() {
    let dir = scratch("deployment-gate");
    let deploy = deploy_input(&dir, 2);
    let out = dir.join("tree");
    let run = deployment(&deploy, &out, &[], &[], &["codec_repeat_basic"]);
    assert!(!run.status.success());
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("a gate is `<codec>=<cfg predicate>`"),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!out.join("narrow.rs").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A deployment given the build lists of its tree (`--inline-decode-for`)
/// states itself to the tree's tables (docs/adr/0180, D2): its name, that it
/// lends nothing, and the container of each list it holds. One given none, or
/// the lists of a tree whose cold codecs are printed (`--cold-codecs printed`),
/// states nothing and holds no `unsafe` impl. A list that names no codec of
/// the set is refused, as `generate` refuses it, and nothing is written.
#[test]
fn a_deployment_given_its_trees_build_lists_states_itself_to_its_tables() {
    let dir = scratch("deployment-lists");
    let deploy = deploy_input(&dir, 2);

    let plain = dir.join("plain");
    let run = deployment(&deploy, &plain, &[], &[], &[]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = std::fs::read_to_string(plain.join("narrow.rs")).expect("the deployment's file");
    assert!(!text.contains("unsafe impl"), "{text}");

    let tables = dir.join("tables");
    let run = deployment(&deploy, &tables, &[], &["--inline-decode-for="], &[]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let text = std::fs::read_to_string(tables.join("narrow.rs")).expect("the deployment's file");
    for stated in [
        "unsafe impl ::sce_forge_runtime::table::StatedProfile for Narrow",
        "unsafe impl<'f> ::sce_forge_runtime::table::LendsFor<'f> for Narrow",
        "::sce_forge_runtime::table::StatesList<",
    ] {
        assert!(text.contains(stated), "{stated} is not in {text}");
    }

    // The tree's form of its cold codecs (`--cold-codecs`): one that prints
    // every one of them states no layout, and its deployment states itself to
    // no table; one that takes the smaller form states every layout.
    for (form, states) in [("printed", false), ("smaller", true)] {
        let out = dir.join(form);
        let run = deployment(
            &deploy,
            &out,
            &[],
            &["--inline-decode-for=", "--cold-codecs", form],
            &[],
        );
        assert!(
            run.status.success(),
            "{form}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(out.join("narrow.rs")).expect("the deployment's file");
        assert_eq!(text.contains("unsafe impl"), states, "{form}: {text}");
    }

    let refused = dir.join("refused");
    let run = deployment(
        &deploy,
        &refused,
        &[],
        &["--inline-decode-for=codec_repeat_untitled"],
        &[],
    );
    assert!(
        !run.status.success(),
        "a hot root that is no codec of the set is refused"
    );
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("codegen/inline-decode-codec-not-in-set"),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!refused.join("narrow.rs").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A codec the build compiles under a `cfg` of its own is answered for under it
/// by every impl that names one of its tags, the one that states a list to the
/// tree's tables among them (docs/adr/0077 §7, docs/adr/0180 D2): an attribute
/// holds the one item after it, so a build without the codec compiles none.
#[test]
fn every_impl_for_a_gated_codec_is_held_under_its_gate() {
    let dir = scratch("deployment-gated-tables");
    let deploy = deploy_input(&dir, 2);
    let gate = "#[cfg(feature = \"repeat\")]";
    for (label, lists) in [
        ("printed", &[][..]),
        ("tables", &["--inline-decode-for="][..]),
    ] {
        let out = dir.join(label);
        let run = deployment(
            &deploy,
            &out,
            &[],
            lists,
            &["codec_repeat_basic=feature = \"repeat\""],
        );
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        let text = std::fs::read_to_string(out.join("narrow.rs")).expect("the deployment's file");
        let lines: Vec<&str> = text.lines().collect();
        let impls: Vec<usize> = (0..lines.len())
            .filter(|&at| {
                (lines[at].starts_with("impl") || lines[at].starts_with("unsafe impl"))
                    && lines[at].contains("codec_repeat_basic::")
            })
            .collect();
        assert!(
            !impls.is_empty(),
            "{label}: no impl names the codec in {text}"
        );
        if label == "tables" {
            assert!(
                impls
                    .iter()
                    .any(|&at| lines[at].contains("table::StatesList<")),
                "{label}: the list is not stated to the tables in {text}"
            );
        }
        for at in impls {
            assert_eq!(
                lines[at - 1],
                gate,
                "{label}: {} is not held under the codec's gate in {text}",
                lines[at]
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
