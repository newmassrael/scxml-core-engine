// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A document is read once. `check` and `validate` read the document they are
//! named once, into memory, and every pass after works from that text: the
//! path names the document in what is said of it and bases what it imports,
//! and nothing opens it again (`crate::confine::hold_input`). So a document
//! read from a pipe, `/dev/stdin`, which can be read once and resolves to no
//! file, gives what the same document gives from a file, an algorithm that
//! declares a local (`<sce:var>`) and so has its digest taken among them.

#![cfg(unix)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// An algorithm with locals that reads every byte of its frame below the
/// frame's length: accepted.
const READS_INSIDE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="xor_bytes" version="1.0">
  <sce:signature>
    <sce:param name="frame" type="bytes[256]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="acc" type="uint8" init="0"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(frame)" max-iter="256">
      <sce:assign target="acc" expr="acc ^ frame[i]"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="acc"/>
  </sce:body>
</scxml>
"#;

/// The same algorithm reading one byte past what its guard holds: refused.
const READS_PAST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="xor_bytes" version="1.0">
  <sce:signature>
    <sce:param name="frame" type="bytes[256]"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:var name="acc" type="uint8" init="0"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(frame)" max-iter="256">
      <sce:assign target="acc" expr="acc ^ frame[i + 1]"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="acc"/>
  </sce:body>
</scxml>
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn sce_codegen(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    command.arg("--workspace-root").arg(repo_root()).args(args);
    command
}

/// What a run of `sce-codegen <args>` says, and its exit status.
struct Said {
    code: Option<i32>,
    text: String,
}

fn said(output: std::process::Output) -> Said {
    Said {
        code: output.status.code(),
        text: String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    }
}

/// `sce-codegen <args> <file>`, `document` written to the file.
fn from_file(args: &[&str], document: &str) -> Said {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("xor_bytes.scxml");
    std::fs::write(&path, document).expect("write the document");
    let output = sce_codegen(args)
        .arg(&path)
        .output()
        .expect("run sce-codegen");
    said(output)
}

/// `sce-codegen <args> /dev/stdin`, `document` written to its standard input
/// through a pipe.
fn from_pipe(args: &[&str], document: &str) -> Said {
    let mut child = sce_codegen(args)
        .arg("/dev/stdin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run sce-codegen");
    child
        .stdin
        .take()
        .expect("a pipe to its standard input")
        .write_all(document.as_bytes())
        .expect("write the document to the pipe");
    said(child.wait_with_output().expect("wait for sce-codegen"))
}

/// The pipe gives what the file gives, and is never read again by its path.
fn alike(args: &[&str], document: &str) -> (Said, Said) {
    let file = from_file(args, document);
    let pipe = from_pipe(args, document);
    assert!(
        !pipe.text.contains("I/O error"),
        "{args:?}: the pipe was read again by its path:\n{}",
        pipe.text
    );
    assert_eq!(
        pipe.code, file.code,
        "{args:?}: the pipe and the file end alike\nfile:\n{}\npipe:\n{}",
        file.text, pipe.text
    );
    (file, pipe)
}

#[test]
fn check_reads_a_document_from_a_pipe_as_from_a_file() {
    let (file, _) = alike(&["check", "-l", "rust"], READS_INSIDE);
    assert_eq!(
        file.code,
        Some(0),
        "the document is accepted:\n{}",
        file.text
    );
    let (file, pipe) = alike(&["check", "-l", "rust"], READS_PAST);
    assert_ne!(
        file.code,
        Some(0),
        "the document is refused:\n{}",
        file.text
    );
    for run in [&file, &pipe] {
        assert!(
            run.text.contains("can read outside its collection"),
            "refused for the read it makes:\n{}",
            run.text
        );
    }
}

#[test]
fn validate_reads_a_document_from_a_pipe_as_from_a_file() {
    let (file, _) = alike(&["validate"], READS_INSIDE);
    assert_eq!(file.code, Some(0), "the document is valid:\n{}", file.text);
}
