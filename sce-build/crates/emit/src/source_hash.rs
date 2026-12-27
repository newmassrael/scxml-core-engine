// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What `sce-codegen source-hash` prints (docs/adr/0218): for some documents,
//! the `source-hash` generation writes into the drift header of their files,
//! with the input closure it is the digest of.
//!
//! Nothing here computes a digest. The closure is the one generation takes
//! ([`InputClosure`], ADR 0094) and the hash is spelled by the header
//! generation renders ([`DriftHeader::source_hex`]), so a line and a file
//! generated from the same documents under the same options cannot disagree.
//! A repository that checks its committed tree against its sources asks the
//! generator it pins for the line, and keeps no copy of the rule that would
//! part from the generator the next time the rule moved.
//!
//! The generator's own identity is no input of the hash: the header leaves it
//! out on purpose (`crate::forge::drift`, "What the header does not carry"),
//! so a generator change re-stamps no committed tree. The line names the
//! generator that printed it in `generator`, as every surface a run prints
//! does, so a reader knows which revision's rule the hash was taken by.

use std::io::{self, Write};

use serde::Serialize;

use crate::forge::drift::{DriftHeader, InputClosure};
use crate::generator_witness::hex_encode;

/// The stability status of `schemas/sce-source-hash.v1.schema.json`, held to
/// the schema file's own header by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const SOURCE_HASH_SCHEMA_STATUS: &str = "pre-release";

/// The version of the line's shape, which every line states.
pub const SOURCE_HASH_VERSION: u32 = 1;

/// The form of closure a line is of: which of the two ways generation heads a
/// file it is.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum SourceHashForm {
    /// The closure of the documents a file is generated from
    /// ([`InputClosure::of`]).
    Documents,
    /// The set form, the closure of every document under a directory
    /// ([`InputClosure::of_directory`]).
    Directory,
}

/// One entry the digest folds.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClosureMember {
    /// The key the fold names the entry by ([`InputClosure::members`]).
    pub key: String,
    /// The sha256 of the entry's bytes, 64 lowercase hex characters.
    pub sha256: String,
}

/// One line of the output: one closure, its digest and what it holds.
///
/// The fields are written in this order, which a reader may rely on no more
/// than on any order of a JSON object's members.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SourceHashLine {
    v: u32,
    generator: &'static str,
    form: SourceHashForm,
    /// What the line answers for, as the command line named it: one document,
    /// the documents taken together, or one directory.
    inputs: Vec<String>,
    /// The `source-hash` value, as the header writes it.
    source_hash: String,
    /// The header's `source:` lines, as the header writes them.
    seeds: Vec<String>,
    /// Every entry the digest folds, in the order it folds them.
    members: Vec<ClosureMember>,
    /// Every file on disk whose bytes fed the digest, as a depfile names it.
    files: Vec<String>,
}

impl SourceHashLine {
    /// The line of `closure`, taken in `form` for `inputs` and written by the
    /// generator whose sources have the digest `generator`.
    pub fn of(
        generator: &'static str,
        form: SourceHashForm,
        inputs: Vec<String>,
        closure: &InputClosure,
    ) -> Self {
        let header = DriftHeader::of(closure);
        let source_hash = header.source_hex();
        Self {
            v: SOURCE_HASH_VERSION,
            generator,
            form,
            inputs,
            source_hash,
            seeds: header.seeds,
            members: closure
                .members()
                .map(|(key, digest)| ClosureMember {
                    key: key.to_string_lossy().into_owned(),
                    sha256: hex_encode(digest),
                })
                .collect(),
            files: closure
                .contributing_paths()
                .iter()
                .map(|path| path.display().to_string())
                .collect(),
        }
    }

    /// The `source-hash` value of the line.
    pub fn source_hash(&self) -> &str {
        &self.source_hash
    }

    /// The header's `source:` lines.
    pub fn seeds(&self) -> &[String] {
        &self.seeds
    }

    /// Every entry the digest folds.
    pub fn members(&self) -> &[ClosureMember] {
        &self.members
    }

    /// Every file on disk whose bytes fed the digest.
    pub fn files(&self) -> &[String] {
        &self.files
    }
}

/// Write `lines` as NDJSON, one line each.
pub fn write_lines<W: Write + ?Sized>(lines: &[SourceHashLine], writer: &mut W) -> io::Result<()> {
    for line in lines {
        let text = serde_json::to_string(line).expect(
            "SourceHashLine serialises; every field is a string, a number or a list of them",
        );
        writeln!(writer, "{text}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::drift::{parse_embedded_header, render_header, ClosureOptions};
    use crate::mesh::deploy::PlatformClass;
    use std::fs;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    const SCHEMA: &str = include_str!("../../../../schemas/sce-source-hash.v1.schema.json");

    /// The standard document [`MACHINE`] imports.
    const STANDARD: &str = "sce:std/collection/put_outcome.scxml";

    /// A statechart that reads a document beside its directory, a standard
    /// document and a fragment found through an include path.
    const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="machine" initial="phase1">
  <sce:import kind="enum" src="../shared/color.scxml" as="Color"/>
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="Put"/>
  <sce:use template="phase.sce-template.xml"/>
</scxml>
"#;

    /// The document [`MACHINE`] imports from beside its directory.
    const COLOR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="color" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="red" value="0"/>
      <sce:variant name="green" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

    /// The fragment [`MACHINE`] uses, found through `templates/`.
    const PHASE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<sce:template xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
              name="phase">
  <state id="phase1">
    <transition event="tick" target="pass"/>
  </state>
  <final id="pass"/>
</sce:template>
"#;

    /// A statechart beside [`MACHINE`] that reads nothing.
    const OTHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" name="other" initial="done">
  <final id="done"/>
</scxml>
"#;

    /// `charts/machine.scxml` and `charts/other.scxml`, the document
    /// `shared/color.scxml` and the fragment `templates/phase.sce-template.xml`,
    /// under one temporary directory.
    struct Tree {
        root: TempDir,
    }

    impl Tree {
        fn new() -> Self {
            let root = TempDir::new().expect("a temporary directory");
            for (dir, file, text) in [
                ("charts", "machine.scxml", MACHINE),
                ("charts", "other.scxml", OTHER),
                ("shared", "color.scxml", COLOR),
                ("templates", "phase.sce-template.xml", PHASE),
            ] {
                let dir = root.path().join(dir);
                fs::create_dir_all(&dir).expect("a directory of the tree");
                fs::write(dir.join(file), text).expect("a file of the tree");
            }
            Self { root }
        }

        fn path(&self, relative: &str) -> PathBuf {
            self.root.path().join(relative)
        }

        fn templates(&self) -> Vec<PathBuf> {
            vec![self.path("templates")]
        }
    }

    /// The generator the lines of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// The line of the closure of `documents` under `options`.
    fn line_of(documents: &[&Path], options: ClosureOptions<'_>) -> SourceHashLine {
        let closure = InputClosure::of(documents, options).expect("the closure is read");
        let inputs = documents
            .iter()
            .map(|document| document.display().to_string())
            .collect();
        SourceHashLine::of(WRITER, SourceHashForm::Documents, inputs, &closure)
    }

    /// The line of `charts/machine.scxml`, its fragment found through
    /// `templates/`.
    fn machine_line(tree: &Tree) -> SourceHashLine {
        let include_dirs = tree.templates();
        line_of(
            &[tree.path("charts/machine.scxml").as_path()],
            ClosureOptions {
                include_dirs: &include_dirs,
                ..ClosureOptions::default()
            },
        )
    }

    /// The set-form line of `charts/`, under a deployment and a platform
    /// class, so the entries folded beside the documents are on it too.
    fn directory_line(tree: &Tree) -> SourceHashLine {
        let include_dirs = tree.templates();
        let deploy = tree.path("deploy.yaml");
        fs::write(&deploy, "nodes: []\n").expect("a deployment");
        let root = tree.path("charts");
        let closure = InputClosure::of_directory(
            &root,
            ClosureOptions {
                include_dirs: &include_dirs,
                deploy_yaml: Some(&deploy),
                platform_class: Some(PlatformClass::Mcu),
                ..ClosureOptions::default()
            },
        )
        .expect("the set is read");
        SourceHashLine::of(
            WRITER,
            SourceHashForm::Directory,
            vec![root.display().to_string()],
            &closure,
        )
    }

    fn keys(line: &SourceHashLine) -> Vec<&str> {
        line.members()
            .iter()
            .map(|member| member.key.as_str())
            .collect()
    }

    fn digest_of(line: &SourceHashLine, key: &str) -> String {
        line.members()
            .iter()
            .find(|member| member.key == key)
            .unwrap_or_else(|| panic!("no member {key}: {:?}", keys(line)))
            .sha256
            .clone()
    }

    /// The sha256 of `bytes` in lowercase hex, computed here and not by the
    /// fold's own helper.
    fn sha256_hex(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        use std::fmt::Write as _;
        let mut hex = String::with_capacity(64);
        for byte in Sha256::digest(bytes) {
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    }

    #[test]
    fn the_line_carries_the_hash_and_the_sources_the_drift_header_renders() {
        let tree = Tree::new();
        let include_dirs = tree.templates();
        let document = tree.path("charts/machine.scxml");
        let options = ClosureOptions {
            include_dirs: &include_dirs,
            ..ClosureOptions::default()
        };
        let closure = InputClosure::of(&[document.as_path()], options).expect("the closure");
        let rendered = render_header(&DriftHeader::of(&closure), "//");
        let embedded = parse_embedded_header(&rendered).expect("the header reads back");
        let line = line_of(&[document.as_path()], options);
        assert_eq!(line.source_hash(), embedded.source_hash_hex);
        assert_eq!(line.seeds(), embedded.seeds.as_slice());
        assert_eq!(line.seeds(), ["machine.scxml".to_string()]);
    }

    #[test]
    fn every_member_is_named_with_the_digest_of_its_bytes() {
        let tree = Tree::new();
        let line = machine_line(&tree);
        let mut found = keys(&line);
        found.sort_unstable();
        let mut expected = vec![
            "../shared/color.scxml",
            "../templates/phase.sce-template.xml",
            "machine.scxml",
            STANDARD,
        ];
        expected.sort_unstable();
        assert_eq!(found, expected);
        assert_eq!(
            digest_of(&line, "machine.scxml"),
            sha256_hex(MACHINE.as_bytes())
        );
        assert_eq!(
            digest_of(&line, "../shared/color.scxml"),
            sha256_hex(COLOR.as_bytes())
        );
        assert_eq!(
            digest_of(&line, "../templates/phase.sce-template.xml"),
            sha256_hex(PHASE.as_bytes())
        );
        let standard = crate::forge::stdlib::lookup(Path::new(STANDARD)).expect("in the library");
        assert_eq!(digest_of(&line, STANDARD), sha256_hex(standard.as_bytes()));
        assert_eq!(
            line.files().len(),
            3,
            "the three files on disk, and not the standard document: {:?}",
            line.files()
        );
    }

    #[test]
    fn a_change_to_any_file_of_the_closure_moves_the_hash() {
        let tree = Tree::new();
        let mut before = machine_line(&tree);
        let files: Vec<String> = before.files().to_vec();
        assert_eq!(files.len(), 3, "{files:?}");
        for file in &files {
            let mut text = fs::read_to_string(file).expect("a member is read");
            text.push_str("<!-- edited -->\n");
            fs::write(file, text).expect("a member is written");
            let after = machine_line(&tree);
            assert_ne!(
                after.source_hash(),
                before.source_hash(),
                "an edit to {file} left the hash where it was"
            );
            assert_eq!(keys(&after), keys(&before), "an edit adds no member");
            before = after;
        }
    }

    #[test]
    fn a_fragment_the_include_path_does_not_reach_is_no_member() {
        let tree = Tree::new();
        let with = machine_line(&tree);
        let without = line_of(
            &[tree.path("charts/machine.scxml").as_path()],
            ClosureOptions::default(),
        );
        assert!(keys(&with).contains(&"../templates/phase.sce-template.xml"));
        assert!(!keys(&without).contains(&"../templates/phase.sce-template.xml"));
        assert_ne!(with.source_hash(), without.source_hash());
    }

    #[test]
    fn the_documents_together_are_one_closure_with_a_source_line_each() {
        let tree = Tree::new();
        let include_dirs = tree.templates();
        let machine = tree.path("charts/machine.scxml");
        let other = tree.path("charts/other.scxml");
        let options = ClosureOptions {
            include_dirs: &include_dirs,
            ..ClosureOptions::default()
        };
        let together = line_of(&[machine.as_path(), other.as_path()], options);
        assert_eq!(
            together.seeds(),
            ["machine.scxml".to_string(), "other.scxml".to_string()]
        );
        assert!(keys(&together).contains(&"other.scxml"));
        assert_ne!(together.source_hash(), machine_line(&tree).source_hash());
    }

    #[test]
    fn the_entries_folded_beside_the_documents_are_members() {
        let tree = Tree::new();
        let line = directory_line(&tree);
        assert_eq!(line.seeds(), ["./".to_string()]);
        let found = keys(&line);
        for key in [
            "machine.scxml",
            "other.scxml",
            "deploy.yaml",
            "platform-class",
        ] {
            assert!(found.contains(&key), "no member {key}: {found:?}");
        }
        assert_eq!(digest_of(&line, "deploy.yaml"), sha256_hex(b"nodes: []\n"));
        assert_eq!(
            digest_of(&line, "platform-class"),
            sha256_hex(PlatformClass::Mcu.as_str().as_bytes())
        );
        assert!(
            line.files()
                .iter()
                .all(|file| !file.ends_with("platform-class")),
            "the platform class is no file: {:?}",
            line.files()
        );
    }

    fn schema() -> serde_json::Value {
        serde_json::from_str(SCHEMA).expect("the source-hash schema is JSON")
    }

    fn violations(instance: &serde_json::Value) -> Vec<String> {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the source-hash schema compiles");
        let outcome = validator.validate(instance);
        match outcome {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        }
    }

    /// `from` with one `change` made to it.
    fn changed(
        from: &serde_json::Value,
        change: impl Fn(&mut serde_json::Value),
    ) -> serde_json::Value {
        let mut instance = from.clone();
        change(&mut instance);
        instance
    }

    /// What the command prints for `lines`, read back line by line.
    fn printed(lines: &[SourceHashLine]) -> Vec<serde_json::Value> {
        let mut buf = Vec::new();
        write_lines(lines, &mut buf).expect("the lines are written");
        String::from_utf8(buf)
            .expect("the lines are UTF-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a line is JSON"))
            .collect()
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(SOURCE_HASH_SCHEMA_STATUS),
            "schemas/sce-source-hash.v1.schema.json x-sce-schema-status disagrees with \
             SOURCE_HASH_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    #[test]
    fn schema_version_matches_the_producer() {
        assert_eq!(
            schema()["properties"]["v"]["const"].as_u64(),
            Some(u64::from(SOURCE_HASH_VERSION))
        );
    }

    #[test]
    fn every_line_source_hash_prints_validates_against_the_wire_schema() {
        let tree = Tree::new();
        let include_dirs = tree.templates();
        let options = ClosureOptions {
            include_dirs: &include_dirs,
            ..ClosureOptions::default()
        };
        let lines = [
            machine_line(&tree),
            line_of(
                &[
                    tree.path("charts/machine.scxml").as_path(),
                    tree.path("charts/other.scxml").as_path(),
                ],
                options,
            ),
            line_of(&[Path::new(STANDARD)], options),
            directory_line(&tree),
        ];
        let printed = printed(&lines);
        assert_eq!(printed.len(), lines.len(), "one line each");
        for line in &printed {
            assert_eq!(violations(line), Vec::<String>::new(), "{line}");
        }
        assert_eq!(
            printed[2]["files"],
            serde_json::json!([]),
            "a standard document is no file on disk"
        );
    }

    #[test]
    fn the_source_hash_schema_rejects_what_the_command_does_not_print() {
        let tree = Tree::new();
        let printed = printed(&[machine_line(&tree), directory_line(&tree)]);
        let (documents, directory) = (&printed[0], &printed[1]);
        for valid in [documents, directory] {
            assert_eq!(violations(valid), Vec::<String>::new(), "{valid}");
        }
        let changes: [(&str, serde_json::Value); 12] = [
            (
                "a generator that names no generator",
                changed(documents, |l| l["generator"] = serde_json::json!("0.1.0")),
            ),
            (
                "a source_hash that is no sha256",
                changed(documents, |l| l["source_hash"] = serde_json::json!("abc")),
            ),
            (
                "a source_hash in upper case",
                changed(documents, |l| {
                    let upper = l["source_hash"].as_str().unwrap().to_uppercase();
                    l["source_hash"] = serde_json::json!(upper);
                }),
            ),
            (
                "another version",
                changed(documents, |l| l["v"] = serde_json::json!(2)),
            ),
            (
                "a form the command does not have",
                changed(documents, |l| l["form"] = serde_json::json!("tree")),
            ),
            (
                "a member without its digest",
                changed(documents, |l| {
                    l["members"][0].as_object_mut().unwrap().remove("sha256");
                }),
            ),
            (
                "a member whose digest is no sha256",
                changed(documents, |l| {
                    l["members"][0]["sha256"] = serde_json::json!("00")
                }),
            ),
            (
                "a closure of no member",
                changed(documents, |l| l["members"] = serde_json::json!([])),
            ),
            (
                "a line without its files",
                changed(documents, |l| {
                    l.as_object_mut().unwrap().remove("files");
                }),
            ),
            (
                "a member the line does not have",
                changed(documents, |l| l["closure"] = serde_json::json!("x")),
            ),
            (
                "a set form whose source line is not ./",
                changed(directory, |l| {
                    l["seeds"] = serde_json::json!(["machine.scxml"])
                }),
            ),
            (
                "a line of documents whose source line is ./",
                changed(documents, |l| l["seeds"] = serde_json::json!(["./"])),
            ),
        ];
        for (what, instance) in changes {
            assert!(
                !violations(&instance).is_empty(),
                "the schema accepted {what}: {instance}"
            );
        }
    }
}
