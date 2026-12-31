// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A round of `scripts/mutate` over a project of the suite's own.
//!
//! What a round says of a mutant is decided in the runner's own loop, so a suite
//! that holds the harness to a verdict runs the real harness over a small real
//! project. The project is written under a gitignored directory of the
//! repository, since the harness takes its root from git and a casefile names
//! its paths relative to it; it is a project of its own, so neither the
//! workspace nor its lock file sees it.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::{tempdir, TempDir};

use super::repository::root;

/// A project a round is run over, removed when dropped.
pub struct Probe {
    root: PathBuf,
    rel: String,
    ledger: TempDir,
}

impl Drop for Probe {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Probe {
    /// The project `name`, which no other probe of a run may share, with `files`
    /// (a path in it, and its text).
    pub fn new(name: &str, files: &[(&str, &str)]) -> Probe {
        let rel = format!("tmp/{name}");
        let probe = Probe {
            root: root().join(&rel),
            rel,
            ledger: tempdir().expect("a directory for the round's record"),
        };
        let _ = fs::remove_dir_all(&probe.root);
        for (path, text) in files {
            probe.write(path, text);
        }
        probe
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `file` of the project as a casefile names it, relative to the repository.
    pub fn path(&self, file: &str) -> String {
        format!("{}/{file}", self.rel)
    }

    pub fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().expect("a file is in a directory"))
            .unwrap_or_else(|e| panic!("make the directory of {file}: {e}"));
        fs::write(path, text).unwrap_or_else(|e| panic!("write {file}: {e}"));
    }

    /// One case of a casefile: `label`, which writes `instead` where `file` has
    /// `anchor`. Both are plain text without a character past ASCII, which Rust
    /// and Python escape alike.
    pub fn case(&self, label: &str, file: &str, anchor: &str, instead: &str) -> String {
        format!(
            "mutation_case \"{label}\" <<'PY'\nedit({:?}, {anchor:?}, {instead:?})\nPY\n\n",
            self.path(file)
        )
    }

    /// Run the round of `casefile` and give back all it printed. Its record goes
    /// to a directory of the probe's own, and nothing this run was told about a
    /// round reaches it.
    pub fn round(&self, casefile: &str) -> String {
        self.round_given(casefile, &[])
    }

    /// The same, with `given` in the environment of the round.
    pub fn round_given(&self, casefile: &str, given: &[(&str, &OsStr)]) -> String {
        self.round_asked(&[], casefile, given).1
    }

    /// The same, with `options` before the casefile, and with the status it ended with.
    pub fn round_asked(
        &self,
        options: &[&str],
        casefile: &str,
        given: &[(&str, &OsStr)],
    ) -> (Option<i32>, String) {
        self.write("probe.cases", casefile);
        let out = Command::new(root().join("scripts/mutate"))
            .args(options)
            .arg(self.root.join("probe.cases"))
            .current_dir(root())
            .env("SCE_MUTATION_LEDGER_DIR", self.ledger.path())
            .env_remove("SCE_MUTATION_REPORT_DIR")
            .env_remove("MUTATION_ARTIFACT_TIMEOUT")
            .envs(given.iter().copied())
            .output()
            .expect("run scripts/mutate");
        let said = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code(), said)
    }

    /// The record of the last round, a line of JSON.
    pub fn record(&self) -> String {
        let kept = fs::read_to_string(self.ledger.path().join("probe.jsonl"))
            .expect("a round leaves its record");
        kept.lines().last().expect("a line a round").to_string()
    }
}

/// The verdict line of the case named `label`, which starts with its verdict.
pub fn verdict_of<'a>(round: &'a str, label: &str) -> &'a str {
    round
        .lines()
        .find(|line| line.contains(label) && !line.trim_start().starts_with("red:"))
        .unwrap_or_else(|| panic!("the round printed no verdict for {label:?}:\n{round}"))
        .trim_start()
}

/// What the round says of that verdict: the lines after it, up to the next one.
pub fn account_after(round: &str, label: &str) -> String {
    let mut lines = round.lines().skip_while(|line| !line.contains(label));
    let _ = lines.next();
    lines
        .take_while(|line| {
            let word = line.split_whitespace().next().unwrap_or("");
            !matches!(word, "CAUGHT" | "SURVIVED" | "INCONCLUSIVE")
        })
        .collect::<Vec<_>>()
        .join("\n")
}
