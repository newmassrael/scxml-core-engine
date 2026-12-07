// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! `sce-codegen formal allowlist` judges a downstream repository at the revision of
//! SCE it pins (docs/adr/0169, D13 and D14, order step 13, and the amendment of
//! 2026-12-07): every file Git tracks that is code is generated, the body of a
//! declared seam, or exempted with a reason, or it is refused as
//! `formal/allowlist`.
//!
//! The repository is built here, in a scratch directory, from the constants of
//! this file, as a package outside this one is laid out: a tree manifest that
//! generates a statechart's machine and a seam's Rust unit, the seam, a crate of
//! bodies with one body of it, a seams manifest that declares that body, and an
//! allowlist that exempts the crate's root. It is a Git repository with a
//! commit, which a directory of fixtures in this one could not be, and its
//! generated files are what this generator writes, so it never needs
//! regenerating. An untouched repository is allowed; each refusal of order step
//! 13 is one change of it.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The checkout's one tree: the statechart's machine and the seam's unit.
const TREE: &str = r#"[tree]
name = "machines"
roots = ["machines/src/generated", "bodies/src/generated"]

[[generation]]
arguments = ["generate", "documents/lamp.scxml", "-l", "rust", "-o", "{out}"]
place = "machines/src/generated"
keep = ["*.rs"]

[[generation]]
arguments = ["generate", "seams/link_tx.scxml", "--language", "rust", "--output-dir", "{out}"]
place = "bodies/src/generated"
keep = ["*.rs"]
"#;

const LAMP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="off" version="1.0" datamodel="ecmascript" name="lamp">
  <state id="off"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off" target="off"/></state>
</scxml>
"#;

const CARGO: &str = r#"[package]
name = "bodies"
version = "0.1.0"
edition = "2021"
"#;

/// The crate's root, which declares its modules: no seam's body, exempted.
const LIB: &str = "pub mod generated {\n    pub mod link_tx;\n}\npub mod link_tx_bodies;\n";

/// The body of the seam, which implements the generator's signatures alone.
const BODY: &str = r#"use crate::generated::init_outcome::InitOutcome;
use crate::generated::link_tx::{LinkTx, LinkTxBytesFrameMax, LinkTxWorld};
use crate::generated::tx_result::TxResult;

pub const TRIES: u32 = 3;

#[derive(Debug)]
pub struct CountingLinkTx {
    staged: LinkTxBytesFrameMax,
}

impl<W: LinkTxWorld> LinkTx<W> for CountingLinkTx {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self {
            staged: LinkTxBytesFrameMax::new(),
        })
    }

    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
        self.staged.clone_from(frame);
        for _ in 0..TRIES {
            if world.transmit(&self.staged) == TxResult::Sent {
                return TxResult::Sent;
            }
        }
        TxResult::Dropped
    }
}

#[cfg(kani)]
impl crate::generated::link_tx::LinkTxAbstraction for CountingLinkTx {
    fn abstract_state(&self) -> crate::generated::link_tx::LinkTxState {
        crate::generated::link_tx::LinkTxState::initial()
    }
}
"#;

const SEAMS: &str = r#"{
  "v": 1,
  "implementations": [
    {
      "seam": "seams/link_tx.scxml",
      "lane": "rust",
      "crate": "bodies",
      "type": "CountingLinkTx",
      "file": "bodies/src/link_tx_bodies.rs",
      "interface": "crate::generated::link_tx",
      "mutants": [
        {
          "breaks": "a frame every try dropped is answered sent",
          "from": "        TxResult::Dropped\n",
          "to": "        TxResult::Sent\n"
        }
      ]
    }
  ]
}
"#;

const ALLOWLIST: &str = r#"{
  "v": 1,
  "seams": "formal/seams.json",
  "exemptions": [
    {"files": "bodies/src/lib.rs", "reason": "declares the crate's modules, and nothing else"}
  ]
}
"#;

const MANIFEST: &str = "formal-allowlist.json";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent dir")
        .to_path_buf()
}

/// What a run left: its status, its stdout, and the one diagnostic record on
/// its stderr where there is one.
struct Ran {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    record: Option<Value>,
}

/// A downstream checkout in a scratch directory, with the action cache its
/// generations are kept in.
struct Checkout {
    dir: tempfile::TempDir,
    cache: tempfile::TempDir,
}

impl Checkout {
    /// The checkout, its generated files written by this generator, every
    /// file added and committed.
    fn new() -> Self {
        let checkout = Checkout {
            dir: tempfile::tempdir().expect("a checkout"),
            cache: tempfile::tempdir().expect("an action cache"),
        };
        let seam = std::fs::read_to_string(repo_root().join("stdlib/link/link_tx.scxml"))
            .expect("the seam sce:std/link/link_tx.scxml");
        for (path, text) in [
            ("tools/codegen/trees/machines.toml", TREE),
            ("documents/lamp.scxml", LAMP),
            ("seams/link_tx.scxml", seam.as_str()),
            ("bodies/Cargo.toml", CARGO),
            ("bodies/src/lib.rs", LIB),
            ("bodies/src/link_tx_bodies.rs", BODY),
            ("formal/seams.json", SEAMS),
            (MANIFEST, ALLOWLIST),
        ] {
            checkout.write(path, text);
        }
        let made = checkout.codegen(&[
            "materialize",
            "machines",
            "--into",
            checkout.root().to_str().expect("a UTF-8 path"),
        ]);
        assert_eq!(made.status, Some(0), "materialize: {}", made.stderr);
        checkout.git(&["init", "-q"]);
        checkout.git(&["add", "-A"]);
        checkout.git(&[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-q",
            "-m",
            "the downstream checkout",
        ]);
        checkout
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, path: &str, text: &str) {
        let at = self.root().join(path);
        std::fs::create_dir_all(at.parent().expect("a directory")).expect("the directory");
        std::fs::write(&at, text).unwrap_or_else(|e| panic!("write {path}: {e}"));
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.root().join(path))
            .unwrap_or_else(|e| panic!("read {path}: {e}"))
    }

    /// Replace `from`, which is in the file at `path` once, by `to`.
    fn change(&self, path: &str, from: &str, to: &str) {
        let text = self.read(path);
        assert_eq!(text.matches(from).count(), 1, "{from:?} is in {path} once");
        self.write(path, &text.replacen(from, to, 1));
    }

    fn git(&self, args: &[&str]) {
        let ran = Command::new("git")
            .arg("-C")
            .arg(self.root())
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            ran.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }

    /// Run this generator in the checkout, with no variable that names an SCE
    /// tree, through the checkout's own action cache.
    fn codegen(&self, args: &[&str]) -> Ran {
        let ran = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .args(args)
            .current_dir(self.root())
            .env("SCE_ACTION_CACHE", self.cache.path())
            .env_remove("SCE_WORKSPACE_ROOT")
            .env_remove("SCE_TEMPLATE_DIR")
            .env_remove("SCE_SCHEMAS_DIR")
            .env_remove(sce_build::run_time_files::VARIABLE)
            .env_remove("CARGO_MANIFEST_DIR")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .expect("sce-codegen runs");
        let stderr = String::from_utf8_lossy(&ran.stderr).into_owned();
        Ran {
            status: ran.status.code(),
            stdout: String::from_utf8_lossy(&ran.stdout).into_owned(),
            record: stderr
                .lines()
                .filter_map(|line| serde_json::from_str::<Value>(line).ok())
                .find(|value| value.get("code").is_some()),
            stderr,
        }
    }

    fn manifest(&self) -> String {
        self.root()
            .join(MANIFEST)
            .to_str()
            .expect("a UTF-8 path")
            .to_string()
    }

    /// `formal allowlist` of the checkout's manifest, in the form of records,
    /// with `extra` after it.
    fn judge(&self, extra: &[&str]) -> Ran {
        let manifest = self.manifest();
        let mut args = vec![
            "--error-format=json",
            "formal",
            "allowlist",
            "--manifest",
            manifest.as_str(),
        ];
        args.extend_from_slice(extra);
        self.codegen(&args)
    }

    /// The refusals of a judgement that refused, each checked to be the
    /// record of `formal/allowlist` with nothing on stdout.
    fn refusals(&self, extra: &[&str]) -> Vec<String> {
        let ran = self.judge(extra);
        assert_eq!(ran.status, Some(1), "{}", ran.stderr);
        assert_eq!(
            ran.stdout, "",
            "a refused judgement writes nothing on stdout"
        );
        let record = ran.record.expect("a diagnostic record");
        assert_eq!(record["code"], "formal/allowlist", "{record}");
        assert_eq!(record["stage"], "formal");
        assert_eq!(record["actual"], self.manifest().as_str());
        let message = record["message"].as_str().expect("a message").to_string();
        assert!(
            message.contains("thing(s) the allowlist does not accept"),
            "{message}"
        );
        let refused = message
            .split_once("does not accept: ")
            .map(|(_, refusals)| refusals.to_string())
            .expect("the refusals");
        refused.split("; ").map(str::to_string).collect()
    }
}

/// Turns red if a checkout of generated files, a body that keeps to the
/// generator's signatures and an exempted crate root is refused anything, or
/// the report stops counting the generated files (`Judging::generated`).
#[test]
fn an_untouched_checkout_is_allowed() {
    let checkout = Checkout::new();
    let ran = checkout.judge(&[]);
    assert_eq!(ran.status, Some(0), "{}", ran.stderr);
    assert!(
        ran.stdout.contains("every file is allowed"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout
            .lines()
            .any(|line| line.starts_with("tree machines: ")
                && !line.starts_with("tree machines: 0 ")),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout
            .contains("bodies/src/link_tx_bodies.rs: CountingLinkTx implement(s) the generator's signatures alone"),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout.contains("bodies/src/lib.rs: 1 file(s) exempted"),
        "{}",
        ran.stdout
    );
}

/// Turns red if a generated file edited by hand is accepted: the
/// `Difference::Differs` arm of `Judging::generated`.
#[test]
fn a_generated_file_edited_by_hand_is_refused() {
    let checkout = Checkout::new();
    let generated = std::fs::read_dir(checkout.root().join("machines/src/generated"))
        .expect("the machine's directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .find(|name| name.ends_with(".rs"))
        .expect("a generated machine");
    let path = format!("machines/src/generated/{generated}");
    let text = checkout.read(&path);
    checkout.write(&path, &format!("{text}// edited by hand\n"));
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals.contains(&format!(
            "{path}: not the bytes the pinned generator writes (tree machines)"
        )),
        "{refusals:?}"
    );
}

/// Turns red if a body may declare a function its trait does not: the
/// `ImplItem::Fn` arm of `BodyReader::implemented`.
#[test]
fn a_body_with_a_function_its_signature_does_not_declare_is_refused() {
    let checkout = Checkout::new();
    checkout.change(
        "bodies/src/link_tx_bodies.rs",
        "        TxResult::Dropped\n    }\n}",
        "        TxResult::Dropped\n    }\n\n    fn flush(&mut self) {}\n}",
    );
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals.iter().any(|r| r
            == "bodies/src/link_tx_bodies.rs: CountingLinkTx: the function flush, which LinkTx does not declare"),
        "{refusals:?}"
    );
}

/// Turns red if a body may call what the generator did not write: the check
/// of a path's first segment in `BodyReader::path`.
#[test]
fn a_call_of_an_interface_the_generator_did_not_write_is_refused() {
    let checkout = Checkout::new();
    checkout.change(
        "bodies/src/link_tx_bodies.rs",
        "        self.staged.clone_from(frame);\n",
        "        self.staged.clone_from(frame);\n        std::fs::write(\"tx.log\", b\"sent\").ok();\n",
    );
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals.iter().any(|r| r
            == "bodies/src/link_tx_bodies.rs: std::fs::write: names what the generator did not write"),
        "{refusals:?}"
    );
}

/// Turns red if a body may keep a `static`, which every implementation in the
/// process reaches: the `Item::Static` arm of `BodyReader::item` (D13).
#[test]
fn a_static_seam_implementations_share_is_refused() {
    let checkout = Checkout::new();
    checkout.change(
        "bodies/src/link_tx_bodies.rs",
        "pub const TRIES: u32 = 3;\n",
        "pub const TRIES: u32 = 3;\n\npub static SENT: u32 = 0;\n",
    );
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals.iter().any(
            |r| r.starts_with("bodies/src/link_tx_bodies.rs: the static SENT:")
                && r.contains("a hidden channel")
        ),
        "{refusals:?}"
    );
}

/// Turns red if an exemption with no reason waives its files: the reason's
/// check in `Judging::exempted`.
#[test]
fn an_exemption_with_no_reason_is_refused() {
    let checkout = Checkout::new();
    checkout.change(
        MANIFEST,
        "\"declares the crate's modules, and nothing else\"",
        "\"\"",
    );
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals
            .iter()
            .any(|r| r.starts_with("bodies/src/lib.rs: an exemption with no reason")),
        "{refusals:?}"
    );
    assert!(
        refusals.iter().any(|r| r
            == "bodies/src/lib.rs: a Rust file that is not generated, is no body of a declared seam, and is not exempted"),
        "{refusals:?}"
    );
}

/// Turns red if a file in a language the checker does not read is accepted
/// unread, by its extension or by its `#!` (`language`).
#[test]
fn a_file_in_a_language_the_checker_does_not_read_is_refused() {
    let checkout = Checkout::new();
    checkout.write("tools/regenerate.py", "print('regenerated')\n");
    checkout.write("tools/regenerate", "#!/bin/sh\nexit 0\n");
    checkout.git(&["add", "-A"]);
    let refusals = checkout.refusals(&[]);
    assert!(
        refusals.iter().any(|r| r
            == "tools/regenerate.py: a file in Python, a language the checker does not read: refused whole, and not exempted"),
        "{refusals:?}"
    );
    assert!(
        refusals
            .iter()
            .any(|r| r.starts_with("tools/regenerate: a file in a script,")),
        "{refusals:?}"
    );
}

/// Turns red if the list may grow: an exemption the base's list lacks is
/// accepted with `--base` (`grown`), or refused without it.
#[test]
fn an_exemption_the_base_does_not_have_is_refused() {
    let checkout = Checkout::new();
    checkout.write("tools/regenerate.sh", "#!/bin/sh\nexit 0\n");
    checkout.change(
        MANIFEST,
        "  ]\n",
        "    ,{\"files\": \"tools/*.sh\", \"reason\": \"regenerates the trees\"}\n  ]\n",
    );
    checkout.git(&["add", "-A"]);
    let unjudged = checkout.judge(&[]);
    assert_eq!(unjudged.status, Some(0), "{}", unjudged.stderr);
    let refusals = checkout.refusals(&["--base", "HEAD"]);
    assert_eq!(
        refusals,
        vec![
            "tools/*.sh: an exemption the list at HEAD does not have, and the list only shrinks (docs/adr/0169, D9 and D14)"
                .to_string()
        ]
    );
}

/// Turns red if a manifest that is not one, or a base that is no commit, is
/// judged rather than refused as `formal/declaration`.
#[test]
fn a_manifest_that_is_not_one_is_refused_as_a_declaration() {
    let checkout = Checkout::new();
    let base = checkout.judge(&["--base", "no-such-revision"]);
    assert_eq!(base.status, Some(1), "{}", base.stderr);
    assert_eq!(
        base.record.expect("a diagnostic record")["code"],
        "formal/declaration"
    );
    checkout.write(MANIFEST, "{\"v\": 2}\n");
    let ran = checkout.judge(&[]);
    assert_eq!(ran.status, Some(1), "{}", ran.stderr);
    assert_eq!(ran.stdout, "");
    assert_eq!(
        ran.record.expect("a diagnostic record")["code"],
        "formal/declaration"
    );
}
