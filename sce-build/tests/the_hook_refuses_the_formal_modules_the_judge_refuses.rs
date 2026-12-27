// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A push of a commit whose generated formal modules another semantics wrote is
//! refused before any build (docs/adr/0115, D11, "Amended 2026-12-25").
//!
//! `tools/git-hooks/formal_modules.py` answers which they are, from the commit's
//! files, in Python, since a hook has no generator to ask. The judge answers the
//! same of a directory (`formal::written_against_problem`), by the digest the
//! generator writes into each module. The reader takes the list of the semantics'
//! modules and the words of a generated module's head out of
//! `sce-build/crates/formal/src/formal/semantics.rs`, which the judge is compiled from, and this
//! suite holds the two to one answer: over a repository that holds the semantics
//! of this build, one module of each kind of head is asked of both.
//!
//! The words of the refusal, and what a commit without any such file is told, are
//! held by `a-tip-brings-the-formal-modules-its-semantics-writes` of the registry's
//! self-test and by `tools/git-hooks/test-prepush-gates.sh`.

#![cfg(unix)]

use crate::common;

use std::path::Path;
use std::process::{Command, Output};

use sce_build::formal::document_model::SEMANTICS_MODULES;
use sce_build::formal::{iteration, semantics_digest, written_against_problem};

const LIST: &str = "sce-build/crates/formal/src/formal/semantics.rs";

fn write(repository: &Path, rel: &str, text: &str) {
    let path = repository.join(rel);
    std::fs::create_dir_all(path.parent().expect("a file has a directory"))
        .expect("create the directory");
    std::fs::write(&path, text).expect("write the file");
}

fn git(repository: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args([
            "-c",
            "user.name=sandbox",
            "-c",
            "user.email=sandbox@example.invalid",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// What the reader answers of a commit that holds the semantics of this build
/// and `modules`, each by its name and its text, under `docs/formal`.
fn reader(modules: &[(&str, String)]) -> Output {
    let repository = tempfile::tempdir().expect("a repository of the test's own");
    let root = common::repository::root();
    let list = std::fs::read_to_string(root.join(LIST)).expect("the list of the semantics");
    write(repository.path(), LIST, &list);
    for (module, text) in SEMANTICS_MODULES {
        let rel = if module == iteration::MODULE {
            "sce-build/crates/formal/src/formal/iteration/Iteration.tla".to_string()
        } else {
            format!("docs/formal/{module}.tla")
        };
        write(repository.path(), &rel, text);
    }
    for (name, text) in modules {
        write(repository.path(), &format!("docs/formal/{name}.tla"), text);
    }
    git(repository.path(), &["init", "-q"]);
    git(repository.path(), &["add", "-A"]);
    git(repository.path(), &["commit", "-q", "-m", "a tip"]);
    Command::new("python3")
        .arg("-I")
        .arg(root.join("tools/git-hooks/formal_modules.py"))
        .arg("HEAD")
        .current_dir(repository.path())
        .output()
        .expect("python3 runs the reader")
}

/// Turns red if the reader hashes the semantics otherwise than the generator
/// does (a module left out, another order, another separator), or tells a
/// generated module from one a person wrote by another rule than the judge.
#[test]
fn the_hook_and_the_judge_refuse_the_same_modules() {
    let current = semantics_digest();
    let other = "0".repeat(64);
    let module =
        |name: &str, head: &str| format!("---- MODULE {name} ----\n{head}EXTENDS Naturals\n====\n");
    let written = "\\* written by `sce-codegen model`: regenerate it, never edit it.\n";
    let asked = [
        (
            "Another",
            module(
                "Another",
                &format!("{written}\\* sce-semantics-sha256: {other}\n"),
            ),
            true,
        ),
        (
            "ByAnotherCommand",
            module(
                "ByAnotherCommand",
                "\\* written by `sce-codegen formal paths`: regenerate it, never edit it.\n",
            ),
            false,
        ),
        (
            "ByHand",
            module("ByHand", "\\* A model a person wrote.\n"),
            false,
        ),
        (
            "Current",
            module(
                "Current",
                &format!("{written}\\* sce-semantics-sha256: {current}\n"),
            ),
            false,
        ),
        (
            "PastItsHead",
            format!(
                "---- MODULE PastItsHead ----\nEXTENDS Naturals\n{written}\
                 \\* sce-semantics-sha256: {other}\n====\n"
            ),
            false,
        ),
        ("Unmarked", module("Unmarked", written), true),
        (
            "Wrapped",
            module(
                "Wrapped",
                "\\* gives them, written by `sce-codegen\n\\* model --assumptions`: regenerate\n\
                 \\* it, never edit it. The flat module\n",
            ),
            true,
        ),
    ];
    let judged: Vec<&str> = asked
        .iter()
        .filter(|(name, text, _)| written_against_problem(&format!("{name}.tla"), text).is_some())
        .map(|(name, _, _)| *name)
        .collect();
    let modules: Vec<(&str, String)> = asked
        .iter()
        .map(|(name, text, _)| (*name, text.clone()))
        .collect();
    let out = reader(&modules);
    let (said, why) = (
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(out.status.success(), "the reader read the commit:\n{why}");
    let read: Vec<&str> = said
        .lines()
        .map(|line| {
            line.strip_prefix("docs/formal/")
                .and_then(|rest| rest.split_once(".tla names "))
                .map_or(line, |(name, _)| name)
        })
        .collect();
    assert_eq!(read, judged, "the hook and the judge differ:\n{said}");
    let refused: Vec<&str> = asked
        .iter()
        .filter(|(_, _, refused)| *refused)
        .map(|(name, _, _)| *name)
        .collect();
    assert_eq!(judged, refused, "the judge refuses other modules");
    assert!(
        said.contains(&format!(
            "docs/formal/Another.tla names 000000000000, and the semantics of the commit are {}\n",
            &current[..12]
        )),
        "{said}"
    );
}
