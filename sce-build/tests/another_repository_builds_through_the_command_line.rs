// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Another repository builds through the `sce-codegen` command line
// (docs/adr/0111, D6), and every part of that interface is asked of the
// program itself here:
//   - `--version` states the interface version `sce-codegen-build` knows;
//   - `validate` reads a document as `generate` reads it and writes nothing;
//   - `--emit include` writes each unit with its declaration beside it, and
//     leaves out what a module tree holds for a crate's own sources;
//   - `--test-vectors` keeps a unit's tests in the include form, declared
//     for a test build beside the unit, and is refused in any other form;
//   - `--check` answers 1 for a changed tree with stdout empty, 0 for one the
//     run leaves as it is, and writes nothing either way;
//   - `sce-codegen-build` runs this program as a build script would, and
//     takes it as the generator of the checkout the crate is built from.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_codegen_build::{
    judge_interface, source_checkout, Checked, Generation, Generator, Version, DEFAULT_DIRECTORY,
    GENERATOR_MANIFEST, INTERFACE_VERSION,
};

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A codec of this repository's forge fixtures, which `generate` writes as a
/// Rust unit.
fn codec() -> PathBuf {
    repo_root().join("tests/forge/resources/codec_simple_frame.scxml")
}

/// An algorithm of this repository's forge fixtures whose
/// `<sce:test-vector>` rows `generate` writes as the tests of its unit.
fn tested_algorithm() -> PathBuf {
    repo_root().join("tests/forge/resources/algorithm_crc16.scxml")
}

/// A directory of the target's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const DOOR: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" name=\"door\" initial=\"closed\">\n\
  <state id=\"closed\"><transition event=\"open\" target=\"opened\"/></state>\n\
  <state id=\"opened\"><transition event=\"close\" target=\"closed\"/></state>\n\
</scxml>\n";

const MALFORMED: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" name=\"bad\" initial=\"s0\">\n\
  <state id=\"s0\"><transition event=\"go\" target=\"s1\"\n\
</scxml>\n";

/// `sce-codegen --error-format json <args>`, run from the repository's root.
fn run<S: AsRef<OsStr>>(args: &[S]) -> Output {
    Command::new(codegen())
        .args(["--error-format", "json"])
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The code of the first diagnostic record the run wrote.
fn first_code(output: &Output) -> String {
    stderr(output)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find_map(|record| record["code"].as_str().map(str::to_string))
        .unwrap_or_else(|| panic!("no diagnostic record: {}", stderr(output)))
}

/// The files a `--plan` run names, by their names in `dir`.
fn planned(args: &[&str], dir: &Path) -> BTreeSet<String> {
    let mut line: Vec<String> = vec!["--plan".to_string()];
    line.extend(args.iter().map(|arg| arg.to_string()));
    line.extend(["--output-dir".to_string(), dir.display().to_string()]);
    let plan = run(&line);
    assert!(plan.status.success(), "the plan failed: {}", stderr(&plan));
    String::from_utf8_lossy(&plan.stdout)
        .lines()
        .filter(|line| !line.is_empty() && !line.contains('\t'))
        .map(|line| {
            Path::new(line)
                .strip_prefix(dir)
                .unwrap_or_else(|_| panic!("{line} is planned outside {}", dir.display()))
                .display()
                .to_string()
        })
        .collect()
}

/// The version states the interface version on a line of its own, and it is
/// the one `sce-codegen-build` knows: the client takes this program.
#[test]
fn the_version_states_the_interface_the_build_crate_knows() {
    let output = run(&["--version"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let version = Version::parse(&String::from_utf8_lossy(&output.stdout));
    assert!(
        version.revision.starts_with(env!("CARGO_PKG_VERSION")),
        "{version:?}"
    );
    assert_eq!(version.interface, Some(INTERFACE_VERSION), "{version:?}");
    assert_eq!(
        judge_interface(&codegen(), &version).ok(),
        Some(INTERFACE_VERSION)
    );
}

/// `validate` takes a statechart and a forge document as `generate` reads
/// them and writes nothing; a malformed document is refused as `generate`
/// refuses it, wherever it stands among the documents named.
#[test]
fn validate_reads_each_document_and_writes_nothing() {
    let scratch = Scratch::new("validate");
    let door = scratch.path().join("door.scxml");
    let malformed = scratch.path().join("malformed.scxml");
    fs::write(&door, DOOR).expect("write the statechart");
    fs::write(&malformed, MALFORMED).expect("write the malformed document");

    let valid = run(&[
        OsString::from("validate"),
        door.clone().into_os_string(),
        codec().into_os_string(),
    ]);
    assert_eq!(valid.status.code(), Some(0), "{}", stderr(&valid));
    assert!(valid.stdout.is_empty(), "validate wrote to stdout");
    let entries: BTreeSet<String> = fs::read_dir(scratch.path())
        .expect("list the scratch directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        entries,
        BTreeSet::from(["door.scxml".to_string(), "malformed.scxml".to_string()]),
        "validate wrote beside its documents"
    );

    let refused = run(&[
        OsString::from("validate"),
        door.clone().into_os_string(),
        malformed.clone().into_os_string(),
    ]);
    assert_eq!(refused.status.code(), Some(2), "{}", stderr(&refused));
    assert!(
        first_code(&refused).starts_with("xml/"),
        "{}",
        stderr(&refused)
    );
}

/// A codec whose `length-ref` field names no `sce:length-field` is refused
/// by the parser, so `validate`, `check` and `generate` each refuse it with
/// the one record, and none of them reaches a generator that would have no
/// field to read the length from.
#[test]
fn a_length_ref_that_names_no_length_field_is_refused_alike_by_every_command() {
    const NO_LENGTH_FIELD: &str = "<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
         xmlns:sce=\"http://sce.dev/ext\" sce:kind=\"codec\" name=\"x\"><datamodel>\
         <sce:field id=\"a\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"length-ref\"/>\
         </datamodel></scxml>";
    let scratch = Scratch::new("length-ref-without-field");
    let codec = scratch.path().join("x.scxml");
    fs::write(&codec, NO_LENGTH_FIELD).expect("write the codec");
    let out = scratch.path().join("out");
    let codec = codec.display().to_string();
    let out = out.display().to_string();
    let record = |args: &[&str]| -> (String, String) {
        let output = run(args);
        assert!(
            !output.status.success(),
            "{args:?} took the codec: {}",
            stderr(&output)
        );
        assert_ne!(
            output.status.code(),
            Some(101),
            "{args:?} panicked: {}",
            stderr(&output)
        );
        let first = stderr(&output)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .find(|record| record["code"].is_string())
            .unwrap_or_else(|| panic!("{args:?} wrote no record: {}", stderr(&output)));
        (
            first["code"].as_str().unwrap_or_default().to_string(),
            first["message"].as_str().unwrap_or_default().to_string(),
        )
    };
    let validated = record(&["validate", codec.as_str()]);
    assert_eq!(validated.0, "validation/missing-attribute", "{validated:?}");
    assert!(validated.1.contains("sce:length-field"), "{validated:?}");
    assert_eq!(record(&["check", "-l", "rust", codec.as_str()]), validated);
    assert_eq!(
        record(&[
            "generate",
            codec.as_str(),
            "-l",
            "rust",
            "--output-dir",
            out.as_str()
        ]),
        validated
    );
}

/// The include form plans the module form's files less the ones a module
/// tree holds for a crate's own sources (a `mod.rs`, a unit's tests), and a
/// declaration beside each unit; the declaration of a machine names its file
/// by its absolute path. Another language has no include form.
#[test]
fn the_include_form_declares_each_unit_and_leaves_out_its_tests() {
    let scratch = Scratch::new("include-form");
    let codec = codec().display().to_string();
    let out = scratch.path().join("out");

    let module = planned(&["generate", &codec, "-l", "rust"], &out);
    let include = planned(
        &["generate", &codec, "-l", "rust", "--emit", "include"],
        &out,
    );
    let units: BTreeSet<String> = module
        .iter()
        .filter_map(|file| file.strip_suffix(".rs").map(str::to_string))
        .collect();
    let mut expected: BTreeSet<String> = BTreeSet::new();
    for file in &module {
        let Some(unit) = file.strip_suffix(".rs") else {
            expected.insert(file.clone());
            continue;
        };
        let tests = unit
            .strip_suffix("_test")
            .is_some_and(|tested| units.contains(tested));
        if unit == "mod" || tests {
            continue;
        }
        expected.insert(file.clone());
        expected.insert(format!("{unit}.include.rs"));
    }
    assert!(
        expected.iter().any(|file| file.ends_with(".include.rs")),
        "the codec plans no Rust unit: {module:?}"
    );
    assert_eq!(include, expected, "module form: {module:?}");

    // A machine's declaration, written: the file by its absolute path, read
    // as a module and its items re-exported, as `compile_scxml` declares one.
    let door = scratch.path().join("door.scxml");
    fs::write(&door, DOOR).expect("write the statechart");
    let written = run(&[
        OsString::from("generate"),
        door.clone().into_os_string(),
        "-l".into(),
        "rust".into(),
        "--emit".into(),
        "include".into(),
        "--output-dir".into(),
        out.clone().into_os_string(),
    ]);
    assert!(written.status.success(), "{}", stderr(&written));
    let declaration =
        fs::read_to_string(out.join("door_sm.include.rs")).expect("the machine's declaration");
    let machine = out.join("door_sm.rs");
    assert!(machine.is_file(), "the machine is not written");
    assert!(
        declaration.contains(&format!("#[path = {:?}]", machine.to_string_lossy())),
        "{declaration}"
    );
    assert!(declaration.contains("mod door_sm;"), "{declaration}");
    assert!(declaration.contains("pub use door_sm::*;"), "{declaration}");
    assert!(
        !declaration
            .lines()
            .any(|line| line.trim_start().starts_with("#!")),
        "an include! cannot take an inner attribute: {declaration}"
    );
    // Generated code carries a marker, and the declaration's is the one the
    // machine states for itself.
    let marker_of = |text: &str| {
        text.lines()
            .find(|line| line.starts_with("// SCE-MAP: "))
            .map(str::to_string)
    };
    let machine_text = fs::read_to_string(&machine).expect("the machine");
    assert!(marker_of(&machine_text).is_some(), "{machine_text}");
    assert_eq!(
        marker_of(&declaration),
        marker_of(&machine_text),
        "{declaration}"
    );

    let out_text = out.display().to_string();
    let refused = run(&[
        "generate",
        codec.as_str(),
        "-l",
        "cpp",
        "--emit",
        "include",
        "--output-dir",
        out_text.as_str(),
    ]);
    assert_eq!(refused.status.code(), Some(20), "{}", stderr(&refused));
    assert_eq!(first_code(&refused), "cli/usage", "{}", stderr(&refused));
}

/// `--test-vectors` keeps in the include form the tests the module form
/// writes for a unit, `<unit>_test.rs`, with a declaration beside them that
/// a test build alone compiles: `#[cfg(test)]`, private, the file by its
/// absolute path. Asked of the module form, which writes the tests anyway,
/// it is refused as a usage error.
#[test]
fn the_include_form_keeps_a_units_tests_where_they_are_asked_for() {
    let scratch = Scratch::new("include-tests");
    let algorithm = tested_algorithm().display().to_string();
    let out = scratch.path().join("out");

    let without = planned(
        &["generate", &algorithm, "-l", "rust", "--emit", "include"],
        &out,
    );
    let with = planned(
        &[
            "generate",
            &algorithm,
            "-l",
            "rust",
            "--emit",
            "include",
            "--test-vectors",
        ],
        &out,
    );
    let tests: Vec<String> = with
        .iter()
        .filter_map(|file| file.strip_suffix("_test.rs"))
        .filter(|unit| with.contains(&format!("{unit}.rs")))
        .map(str::to_string)
        .collect();
    assert_eq!(tests.len(), 1, "one unit's tests are planned: {with:?}");
    let unit = &tests[0];
    let added: BTreeSet<String> = with.difference(&without).cloned().collect();
    assert_eq!(
        added,
        BTreeSet::from([format!("{unit}_test.rs"), format!("{unit}_test.include.rs")]),
        "without: {without:?}"
    );
    assert!(without.is_subset(&with), "with: {with:?}");

    let written = run(&[
        OsString::from("generate"),
        tested_algorithm().into_os_string(),
        "-l".into(),
        "rust".into(),
        "--emit".into(),
        "include".into(),
        "--test-vectors".into(),
        "--output-dir".into(),
        out.clone().into_os_string(),
    ]);
    assert!(written.status.success(), "{}", stderr(&written));
    let declaration = fs::read_to_string(out.join(format!("{unit}_test.include.rs")))
        .expect("the declaration of the unit's tests");
    let tests_file = out.join(format!("{unit}_test.rs"));
    assert!(tests_file.is_file(), "the unit's tests are not written");
    assert!(
        declaration.contains(&format!(
            "#[cfg(test)]\n#[path = {:?}]\nmod {unit}_test;",
            tests_file.to_string_lossy()
        )),
        "{declaration}"
    );
    assert!(!declaration.contains("pub mod"), "{declaration}");
    let unit_declaration =
        fs::read_to_string(out.join(format!("{unit}.include.rs"))).expect("the unit's declaration");
    assert!(
        unit_declaration.contains(&format!("pub mod {unit};"))
            && !unit_declaration.contains("#[cfg(test)]"),
        "{unit_declaration}"
    );

    let out_text = out.display().to_string();
    let refused = run(&[
        "generate",
        algorithm.as_str(),
        "-l",
        "rust",
        "--test-vectors",
        "--output-dir",
        out_text.as_str(),
    ]);
    assert_eq!(refused.status.code(), Some(20), "{}", stderr(&refused));
    assert_eq!(first_code(&refused), "cli/usage", "{}", stderr(&refused));
}

/// `--check` over the tree the same run wrote answers 0 with the manifest a
/// writing run prints; over a tree with a file edited it answers 1, names the
/// change, leaves stdout empty and the edit in place.
#[test]
fn a_check_answers_one_for_a_changed_tree_and_writes_nothing() {
    let scratch = Scratch::new("check");
    let door = scratch.path().join("door.scxml");
    fs::write(&door, DOOR).expect("write the statechart");
    let out = scratch.path().join("out");
    let generate = |mode: &[&str]| {
        let mut line: Vec<OsString> = mode.iter().map(OsString::from).collect();
        line.extend([
            "generate".into(),
            door.clone().into_os_string(),
            "-l".into(),
            "rust".into(),
            "--output-dir".into(),
            out.clone().into_os_string(),
        ]);
        run(&line)
    };
    let written = generate(&[]);
    assert!(written.status.success(), "{}", stderr(&written));

    let unchanged = generate(&["--check"]);
    assert_eq!(unchanged.status.code(), Some(0), "{}", stderr(&unchanged));
    assert!(
        !unchanged.stdout.is_empty(),
        "a check that passed prints the manifest a writing run prints"
    );

    let machine = out.join("door_sm.rs");
    let mut edited = fs::read_to_string(&machine).expect("read the machine");
    edited.push_str("// edited by hand\n");
    fs::write(&machine, &edited).expect("edit the machine");
    let changed = generate(&["--check"]);
    assert_eq!(changed.status.code(), Some(1), "{}", stderr(&changed));
    assert_eq!(
        first_code(&changed),
        "forge/generated-output-changed",
        "{}",
        stderr(&changed)
    );
    assert!(
        changed.stdout.is_empty(),
        "a check that failed printed to stdout: {}",
        String::from_utf8_lossy(&changed.stdout)
    );
    assert_eq!(
        fs::read_to_string(&machine).expect("reread the machine"),
        edited,
        "the check wrote over the edit it reported"
    );
}

/// The build crate runs this program as a consumer's build script would: it
/// takes its interface, plans and makes the run into `OUT_DIR`, lists what
/// the run read beside it, declares the machine it placed, and checks the
/// tree it made.
#[test]
fn the_build_crate_runs_this_program_as_a_build_script_would() {
    let scratch = Scratch::new("build-crate");
    let door = scratch.path().join("door.scxml");
    fs::write(&door, DOOR).expect("write the statechart");
    let out_dir = scratch.path().join("out");
    fs::create_dir_all(&out_dir).expect("an OUT_DIR");

    let generator = Generator::at(codegen())
        .expect("this program's interface is known, and it was built from this checkout");
    assert_eq!(generator.interface(), INTERFACE_VERSION);
    // The crate is a member of this repository's workspace, so it holds the
    // program to this checkout's sources, and this program, built from them,
    // answers that it was. The checkout is one by the generator's own reading.
    assert_eq!(generator.checkout(), Some(repo_root().as_path()));
    assert_eq!(source_checkout(), Some(repo_root()));
    assert!(sce_build::generator_witness::SOURCE_MARKERS.contains(&GENERATOR_MANIFEST));
    assert!(sce_build::generator_witness::holds_generator_sources(
        &repo_root()
    ));
    // And the build watches what the comparison read: the program lists the
    // set its digest is taken over, which is the witness set of this checkout.
    let witness = sce_build::generator_witness::witness_paths(&repo_root())
        .expect("the checkout's witness set is read");
    assert_eq!(generator.sources(), witness.as_slice());
    let generation = Generation::new().document(&door);
    let built = generation
        .build_with(&generator, &out_dir)
        .expect("the run is built");
    let output_dir = out_dir.join(DEFAULT_DIRECTORY);
    assert_eq!(built.output_dir, output_dir);
    // What the build told Cargo names every file of the witness set, so the
    // build script runs again, and holds the program to the checkout again,
    // when a source of the generator changes under it.
    for source in &witness {
        let instruction = format!("cargo:rerun-if-changed={}", source.display());
        assert!(
            built.instructions.contains(&instruction),
            "the build does not watch {}: {:?}",
            source.display(),
            built.instructions
        );
    }
    for file in &built.files {
        assert!(
            file.is_file(),
            "{} is planned and not written",
            file.display()
        );
        assert!(
            !file.to_string_lossy().ends_with("_test.rs"),
            "a build declares no tests: {}",
            file.display()
        );
    }
    let modules: Vec<(String, PathBuf)> = built
        .modules()
        .into_iter()
        .map(|module| (module.name, module.path))
        .collect();
    assert!(
        modules.contains(&("door_sm".to_string(), output_dir.join("door_sm.rs"))),
        "{modules:?}"
    );

    let reads: Vec<PathBuf> = fs::read_dir(&out_dir)
        .expect("list OUT_DIR")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "reads")
        })
        .collect();
    assert_eq!(reads.len(), 1, "{reads:?}");
    let listed = fs::read_to_string(&reads[0]).expect("read the list");
    let document = fs::canonicalize(&door).expect("the document");
    assert!(
        listed
            .lines()
            .any(|line| fs::canonicalize(line).is_ok_and(|read| read == document)),
        "the run's reads do not list its document: {listed}"
    );

    assert_eq!(
        generation.check(&generator, &output_dir).ok(),
        Some(Checked::Unchanged)
    );
    let machine = output_dir.join("door_sm.rs");
    let mut edited = fs::read_to_string(&machine).expect("read the machine");
    edited.push_str("// edited by hand\n");
    fs::write(&machine, edited).expect("edit the machine");
    assert!(matches!(
        generation.check(&generator, &output_dir),
        Ok(Checked::Changed(_))
    ));
}

/// A codec whose payload's bound names the limit `frame` (docs/adr/0077
/// section 8), its length held in a `uint32`.
const FRAMED: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\"\n\
       sce:kind=\"codec\" sce:default-endian=\"little\" name=\"framed\">\n\
  <datamodel>\n\
    <sce:field id=\"payload_len\" sce:type=\"uint32\" sce:byte=\"0\" sce:bit-size=\"32\"/>\n\
    <sce:field id=\"payload\" sce:type=\"bytes\" sce:byte=\"4\" sce:bit-size=\"length-ref\"\n\
               sce:length-field=\"payload_len\" sce:max-size=\"frame=1024\"/>\n\
  </datamodel>\n\
</scxml>\n";

/// A build script moves a codec's named bound with `Generation::limit`, as the
/// command line's `--limit` does: the size the generated codec states is read
/// from the number the build gave the name, and is the number written when it
/// gives none.
#[test]
fn the_build_crate_moves_a_codec_bound_by_its_name() {
    let scratch = Scratch::new("codec-limit");
    let framed = scratch.path().join("framed.scxml");
    fs::write(&framed, FRAMED).expect("write the codec");
    let generator = Generator::at(codegen())
        .expect("this program's interface is known, and it was built from this checkout");
    let built = |label: &str, generation: Generation| -> String {
        let out_dir = scratch.path().join(label);
        fs::create_dir_all(&out_dir).expect("an OUT_DIR");
        let built = generation
            .build_with(&generator, &out_dir)
            .expect("the run is built");
        built
            .files
            .iter()
            .map(|file| fs::read_to_string(file).expect("read a written file"))
            .collect()
    };
    let as_written = built("as-written", Generation::new().document(&framed));
    assert!(
        as_written.contains("pub const MAX_ENCODED_BYTES: usize = 1028;"),
        "as written the frame is its length and 1024 bytes:\n{as_written}"
    );
    let moved = built(
        "moved",
        Generation::new().document(&framed).limit("frame", 262_148),
    );
    assert!(
        moved.contains("pub const MAX_ENCODED_BYTES: usize = 262152;")
            && !moved.contains("pub const MAX_ENCODED_BYTES: usize = 1028;"),
        "`limit(\"frame\", 262148)` moves the frame to its length and 262148 bytes:\n{moved}"
    );
}
