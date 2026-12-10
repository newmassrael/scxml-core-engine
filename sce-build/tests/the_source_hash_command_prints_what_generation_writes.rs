// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `sce-codegen source-hash` prints the hash generation writes
// (docs/adr/0218).
//
// A repository that checks its committed tree against its sources calls this
// command in place of a copy of the rule, so the command and generation have
// to agree on every document, and the hash has to move with every file the
// generation of a document reads. Both are asked of the binary: the line the
// command prints beside the drift header and the sourcemap `generate` writes
// for the same document under the same options.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::drift::{parse_embedded_header, ClosureOptions, DriftHeader, InputClosure};
use tempfile::TempDir;

/// A statechart that starts the child `child.scxml` by its file, so its
/// generation reads the child.
const PARENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="parent" initial="s0">
  <state id="s0">
    <invoke type="http://www.w3.org/TR/scxml/" src="child.scxml"/>
    <transition event="done.invoke" target="s1"/>
  </state>
  <final id="s1"/>
</scxml>
"#;

/// The child [`PARENT`] starts.
const CHILD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="child" initial="done">
  <final id="done"/>
</scxml>
"#;

/// A statechart whose states are a fragment it uses by name, found through
/// an include path.
const HOST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="host" initial="phase1">
  <sce:use template="phase.sce-template.xml"/>
</scxml>
"#;

/// The fragment [`HOST`] uses.
const PHASE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
              name="phase">
  <state id="phase1">
    <transition event="tick" target="pass"/>
  </state>
  <final id="pass"/>
</sce:template>
"#;

/// `input/parent.scxml`, `input/child.scxml`, `input/host.scxml` and
/// `templates/phase.sce-template.xml` under one temporary directory, and an
/// empty `out/` beside them.
struct Tree {
    root: TempDir,
}

impl Tree {
    fn new() -> Self {
        let root = TempDir::new().expect("a temporary directory");
        for (dir, file, text) in [
            ("input", "parent.scxml", PARENT),
            ("input", "child.scxml", CHILD),
            ("input", "host.scxml", HOST),
            ("templates", "phase.sce-template.xml", PHASE),
        ] {
            let dir = root.path().join(dir);
            fs::create_dir_all(&dir).expect("a directory of the tree");
            fs::write(dir.join(file), text).expect("a file of the tree");
        }
        fs::create_dir_all(root.path().join("out")).expect("the output directory");
        Self { root }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.path().join(relative)
    }

    fn arg(&self, relative: &str) -> String {
        self.path(relative).display().to_string()
    }
}

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn sce_codegen(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(args)
        .output()
        .expect("sce-codegen runs");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The lines `source-hash` prints for `args`, which it must print.
fn source_hash(args: &[&str]) -> Vec<serde_json::Value> {
    let mut all = vec!["source-hash"];
    all.extend_from_slice(args);
    let run = sce_codegen(&all);
    assert_eq!(run.code, Some(0), "source-hash {args:?}: {}", run.stderr);
    run.stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line is JSON"))
        .collect()
}

/// The one line `source-hash` prints for `args`.
fn one_line(args: &[&str]) -> serde_json::Value {
    let mut lines = source_hash(args);
    assert_eq!(lines.len(), 1, "one line: {lines:?}");
    lines.remove(0)
}

fn text_of<'a>(line: &'a serde_json::Value, field: &str) -> &'a str {
    line[field]
        .as_str()
        .unwrap_or_else(|| panic!("no {field}: {line}"))
}

fn strings_of(line: &serde_json::Value, field: &str) -> Vec<String> {
    line[field]
        .as_array()
        .unwrap_or_else(|| panic!("no {field}: {line}"))
        .iter()
        .map(|value| value.as_str().expect("a string").to_string())
        .collect()
}

/// Generate `document` for Rust into `out`, with `extra` arguments.
fn generate(document: &str, out: &str, extra: &[&str]) {
    let mut args = vec!["generate", document, "-l", "rust", "-o", out];
    args.extend_from_slice(extra);
    let run = sce_codegen(&args);
    assert_eq!(run.code, Some(0), "generate {document}: {}", run.stderr);
}

/// The `source-hash` and the `source:` lines of the header of `file`.
fn header_of(file: &Path) -> (String, Vec<String>) {
    let text = fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{} was generated: {e}", file.display()));
    let header = parse_embedded_header(&text)
        .unwrap_or_else(|| panic!("{} carries a drift header", file.display()));
    (header.source_hash_hex, header.seeds)
}

#[test]
fn the_hash_printed_is_the_hash_generate_writes() {
    let tree = Tree::new();
    let out = tree.arg("out");
    let parent = tree.arg("input/parent.scxml");

    generate(&parent, &out, &[]);
    let (written, seeds) = header_of(&tree.path("out/parent_sm.rs"));
    let line = one_line(&[parent.as_str()]);
    assert_eq!(text_of(&line, "source_hash"), written);
    assert_eq!(strings_of(&line, "seeds"), seeds);
    assert_eq!(text_of(&line, "form"), "documents");

    let host_out = tree.path("host-out");
    fs::create_dir_all(&host_out).expect("an output directory");
    let host_out = host_out.display().to_string();
    let templates = tree.arg("templates");
    let host = tree.arg("input/host.scxml");
    generate(&host, &host_out, &["-I", templates.as_str()]);
    let (written, _) = header_of(&tree.path("host-out/host_sm.rs"));
    let sourcemap: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(tree.path("host-out/sce_sourcemap.json"))
            .expect("generate wrote the sourcemap of its one machine"),
    )
    .expect("the sourcemap is JSON");
    let line = one_line(&[host.as_str(), "-I", templates.as_str()]);
    assert_eq!(text_of(&line, "source_hash"), written);
    assert_eq!(
        text_of(&line, "source_hash"),
        text_of(&sourcemap, "source_hash")
    );
}

/// Edit each file the line names, one at a time: the hash the command prints
/// moves with each edit, and is what `generate` writes after it.
fn holds_through_an_edit_of_each_file(
    tree: &Tree,
    document: &str,
    generated: &str,
    extra: &[&str],
    files: usize,
) {
    let mut args = vec![document];
    args.extend_from_slice(extra);
    let out = tree.arg("out");
    let mut before = one_line(&args);
    let named = strings_of(&before, "files");
    assert_eq!(named.len(), files, "the files of {document}: {named:?}");
    for file in &named {
        let mut text = fs::read_to_string(file).expect("a file of the closure is read");
        text.push_str("<!-- edited -->\n");
        fs::write(file, text).expect("a file of the closure is written");
        let after = one_line(&args);
        assert_ne!(
            text_of(&after, "source_hash"),
            text_of(&before, "source_hash"),
            "an edit to {file} left the hash of {document} where it was"
        );
        generate(document, &out, extra);
        let (written, _) = header_of(&tree.path(generated));
        assert_eq!(
            text_of(&after, "source_hash"),
            written,
            "after an edit to {file}, generate wrote another hash"
        );
        before = after;
    }
}

#[test]
fn an_edit_to_any_file_of_the_closure_moves_the_hash_as_it_moves_the_header() {
    let tree = Tree::new();
    holds_through_an_edit_of_each_file(
        &tree,
        &tree.arg("input/parent.scxml"),
        "out/parent_sm.rs",
        &[],
        2,
    );
    let templates = tree.arg("templates");
    holds_through_an_edit_of_each_file(
        &tree,
        &tree.arg("input/host.scxml"),
        "out/host_sm.rs",
        &["-I", templates.as_str()],
        2,
    );
}

#[test]
fn each_document_is_a_line_and_together_they_are_one() {
    let tree = Tree::new();
    let parent = tree.path("input/parent.scxml");
    let child = tree.path("input/child.scxml");
    let (parent_arg, child_arg) = (
        tree.arg("input/parent.scxml"),
        tree.arg("input/child.scxml"),
    );
    let alone = |document: &Path| {
        DriftHeader::of(
            &InputClosure::of(&[document], ClosureOptions::default()).expect("the closure is read"),
        )
    };

    let lines = source_hash(&[parent_arg.as_str(), child_arg.as_str()]);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        text_of(&lines[0], "source_hash"),
        alone(parent.as_path()).source_hex()
    );
    assert_eq!(
        text_of(&lines[1], "source_hash"),
        alone(child.as_path()).source_hex()
    );

    let together = one_line(&["--together", parent_arg.as_str(), child_arg.as_str()]);
    let joint = DriftHeader::of(
        &InputClosure::of(
            &[parent.as_path(), child.as_path()],
            ClosureOptions::default(),
        )
        .expect("the closure is read"),
    );
    assert_eq!(text_of(&together, "source_hash"), joint.source_hex());
    assert_eq!(strings_of(&together, "seeds"), joint.seeds);
    assert_eq!(
        strings_of(&together, "seeds"),
        ["child.scxml".to_string(), "parent.scxml".to_string()]
    );
}

#[test]
fn the_set_form_is_the_closure_of_every_document_under_the_directory() {
    let tree = Tree::new();
    let (input, templates) = (tree.arg("input"), tree.arg("templates"));
    let line = one_line(&["--directory", input.as_str(), "-I", templates.as_str()]);
    let include_dirs = vec![tree.path("templates")];
    let set = DriftHeader::of(
        &InputClosure::of_directory(
            &tree.path("input"),
            ClosureOptions {
                include_dirs: &include_dirs,
                ..ClosureOptions::default()
            },
        )
        .expect("the set is read"),
    );
    assert_eq!(text_of(&line, "form"), "directory");
    assert_eq!(strings_of(&line, "seeds"), ["./".to_string()]);
    assert_eq!(text_of(&line, "source_hash"), set.source_hex());

    let empty = tree.path("empty");
    fs::create_dir_all(&empty).expect("an empty directory");
    let empty = empty.display().to_string();
    let run = sce_codegen(&[
        "--error-format=json",
        "source-hash",
        "--directory",
        empty.as_str(),
    ]);
    assert_ne!(run.code, Some(0), "a directory of no document has no hash");
    assert!(run.stdout.is_empty(), "nothing is printed: {}", run.stdout);
    assert!(
        run.stderr.contains("forge/source-hash-input-uncovered"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_document_that_cannot_be_read_is_refused_and_nothing_is_printed() {
    let tree = Tree::new();
    let (present, missing) = (
        tree.arg("input/parent.scxml"),
        tree.arg("input/missing.scxml"),
    );
    let run = sce_codegen(&[
        "--error-format=json",
        "source-hash",
        present.as_str(),
        missing.as_str(),
    ]);
    assert_ne!(
        run.code,
        Some(0),
        "a document that is not there has no hash"
    );
    assert!(
        run.stdout.is_empty(),
        "the line of the readable document is not printed either: {}",
        run.stdout
    );
    assert!(run.stderr.contains("cli/read-input"), "{}", run.stderr);
}

/// Long flags the help of `command` lists.
fn long_flags(command: &str) -> std::collections::BTreeSet<String> {
    let run = sce_codegen(&[command, "--help"]);
    assert_eq!(run.code, Some(0), "{command} --help: {}", run.stderr);
    let flag = regex::Regex::new(r"(?m)^\s+(?:-\w,\s+)?(--[a-z0-9-]+)").expect("a flag pattern");
    flag.captures_iter(&run.stdout)
        .map(|found| found[1].to_string())
        .collect()
}

#[test]
fn the_closure_options_are_spelled_as_generate_spells_them() {
    let generated = long_flags("generate");
    let own = ["--together", "--directory"];
    let source_hash = long_flags("source-hash");
    let options = [
        "--include-dir",
        "--input-root",
        "--deploy",
        "--platform-class",
    ];
    for flag in own.iter().chain(options.iter()) {
        assert!(
            source_hash.contains(*flag),
            "source-hash has no {flag}: {source_hash:?}"
        );
    }
    let foreign: Vec<&String> = source_hash
        .iter()
        .filter(|flag| !own.contains(&flag.as_str()) && !generated.contains(*flag))
        .collect();
    assert!(
        foreign.is_empty(),
        "a closure option of source-hash that generate does not take, so no \
         generation was given it: {foreign:?}"
    );
}
