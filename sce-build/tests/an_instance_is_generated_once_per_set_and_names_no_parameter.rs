// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An instance is generated once per set and names no parameter
//! (docs/adr/0166, D6, step 5 of its order of work): a set generates one unit
//! per distinct instance however many of its documents import it, named for
//! its generic and its arguments, on every lane; the code of an instance is
//! the document its arguments make, with no parameter left in it and nothing
//! standing in for one; a generic given no argument for a parameter generates
//! nothing of its own; two instances one set would name alike are refused;
//! and the manifest and the sourcemap name each instance's generic and
//! arguments.
//!
//! Judged through `sce-codegen` on copies of the documents of
//! `sce-build/tests/fixtures/instance/`: the generic union and the generic
//! entry, and `tag_union.scxml`, which imports the union at `uint64` and
//! 1024 and the entry at `uint64`; and, where every lane is judged, the
//! generic algorithm `entry_equal.scxml` over the entry and `tag_equal.scxml`,
//! which imports it and the entry at `uint64`.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use tempfile::tempdir;

/// The unit of the generic union at `uint64` and 1024 (D6), as the step 4
/// test of the identity pins it.
const UNION_UNIT: &str = "orset_union_T1_En6_uint64B13_merge_entries1024";

/// The unit of the generic entry at `uint64` (D6).
const ENTRY_UNIT: &str = "orset_entry_T1_En6_uint64";

/// The unit of the generic algorithm `entry_equal.scxml` at `uint64` (D6).
const EQUAL_UNIT: &str = "entry_equal_T1_En6_uint64";

/// The name the Rust lane writes the union's unit under: its file and its
/// function, the unit's name in snake case, as the generator spells every
/// forge document's.
fn union_rust_name() -> String {
    sce_build::filters::to_snake_case(UNION_UNIT.to_string())
}

/// Every lane a document is generated on, by the name `-l` takes.
fn lanes() -> impl Iterator<Item = &'static str> {
    Language::ALL
        .iter()
        .map(|language| language.canonical_name())
}

/// The module prefix the Go lane writes its imports under; the other lanes
/// read no such flag.
const GO_MODULE_PREFIX: &str = "example.com/generated";

/// The names a lane may write the unit `unit` under: the unit's name in
/// snake case (a file, a module, a package, a directory) and in Pascal case
/// (a Swift file, a type). Every lane spells a unit's file or directory by
/// one of the two.
fn lane_spellings(unit: &str) -> [String; 2] {
    [
        sce_build::filters::to_snake_case(unit.to_string()),
        sce_build::filters::to_pascal_case(unit.to_string()),
    ]
}

/// Whether `path` holds a directory or a file the generic `generic` would be
/// written under as a written document of its own name, in any lane's
/// spelling of it.
fn written_as_generic(path: &str, generic: &str) -> bool {
    let flat = |name: &str| name.replace('_', "").to_ascii_lowercase();
    Path::new(path).components().any(|component| {
        Path::new(component.as_os_str())
            .file_stem()
            .is_some_and(|stem| flat(&stem.to_string_lossy()) == flat(generic))
    })
}

/// The arguments of one `generate` on `lane` into `out`: `head`, then the
/// lane, the output directory and the Go module prefix.
fn lane_generate<'a>(head: &[&'a str], lane: &'a str, out: &'a str) -> Vec<&'a str> {
    let mut args = head.to_vec();
    args.extend([
        "-l",
        lane,
        "-o",
        out,
        "--go-module-prefix",
        GO_MODULE_PREFIX,
    ]);
    args
}

/// What a lane's run wrote for the unit `unit` and its generic `generic`:
/// some path is spelled by the unit, none by the generic, none twice, and no
/// file of the unit names a parameter of the generic.
fn assert_unit_written(lane: &str, manifest: &serde_json::Value, unit: &str, generic: &str) {
    let written = artifacts(manifest);
    let mut once = written.clone();
    once.sort();
    once.dedup();
    assert_eq!(
        once.len(),
        written.len(),
        "{lane}: no file is written twice: {written:?}"
    );
    let spellings = lane_spellings(unit);
    let of_unit: Vec<&String> = written
        .iter()
        .filter(|path| spellings.iter().any(|spelling| path.contains(spelling)))
        .collect();
    assert!(
        !of_unit.is_empty(),
        "{lane}: the unit {unit} is written under its name: {written:?}"
    );
    assert!(
        !written.iter().any(|path| written_as_generic(path, generic)),
        "{lane}: the generic {generic} generates nothing of its own: {written:?}"
    );
    for path in of_unit {
        let text = std::fs::read(path).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        for parameter in ["$E", "$merge_entries"] {
            assert!(
                !text.contains(parameter),
                "{lane}: {path} writes the parameter `{parameter}`"
            );
        }
    }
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

/// The fixtures the documents of this test are copied from.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/instance")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The generics of the fixtures, written into `dir`.
fn write_generics(dir: &Path) {
    std::fs::create_dir_all(dir).expect("create the directory");
    for name in ["orset_entry.scxml", "orset_union.scxml"] {
        std::fs::write(dir.join(name), read(&fixtures().join(name))).expect("write a generic");
    }
}

/// What one run of `sce-codegen --error-format=json <args…>` in `dir`
/// said: whether it exited 0, its stdout and its stderr.
struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn codegen(dir: &Path, args: &[&str]) -> Run {
    let out = Command::new(sce_codegen_bin())
        .current_dir(dir)
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .output()
        .expect("invoke sce-codegen");
    Run {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// The manifest a run printed: the one line of its stdout that is a JSON
/// object with a `kind`.
fn manifest(run: &Run) -> serde_json::Value {
    run.stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .find(|value| value.get("kind").is_some())
        .unwrap_or_else(|| panic!("a manifest on stdout: {}\n{}", run.stdout, run.stderr))
}

/// The diagnostic records a run wrote, one JSON object per line of stderr.
fn records(run: &Run) -> Vec<serde_json::Value> {
    run.stderr
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .filter(|value| value.get("code").is_some())
        .collect()
}

/// The instances a manifest names (`instances`), none when it names none.
fn instances(manifest: &serde_json::Value) -> Vec<serde_json::Value> {
    manifest["instances"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// The paths a manifest lists as written.
fn artifacts(manifest: &serde_json::Value) -> Vec<String> {
    manifest["artifacts"]
        .as_array()
        .expect("artifacts is a list")
        .iter()
        .map(|artifact| {
            artifact["path"]
                .as_str()
                .expect("an artifact names its path")
                .to_string()
        })
        .collect()
}

/// The union generated alone, as the instance the command line's arguments
/// make: the run, and the directory it wrote into.
fn generate_union_instance(dir: &Path) -> (Run, PathBuf) {
    write_generics(dir);
    let out = dir.join("out");
    let run = codegen(
        dir,
        &[
            "generate",
            "-l",
            "rust",
            "--type-arg",
            "E=uint64",
            "--bound-arg",
            "merge_entries=1024",
            "orset_union.scxml",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
    );
    assert!(
        run.ok,
        "the instance is generated: {}\n{}",
        run.stdout, run.stderr
    );
    (run, out)
}

/// D6: two documents of one set that import one instance of the union, and
/// one of the entry, are generated with one unit of each, named for its
/// generic and its arguments, which the set's manifest names once.
#[test]
fn one_unit_is_generated_for_an_instance_two_documents_import() {
    let dir = tempdir().expect("tempdir");
    write_generics(dir.path());
    let importer = read(&fixtures().join("tag_union.scxml"));
    std::fs::write(dir.path().join("tag_union.scxml"), &importer).expect("write an importer");
    std::fs::write(
        dir.path().join("tag_union_again.scxml"),
        importer.replace(r#"name="tag_union""#, r#"name="tag_union_again""#),
    )
    .expect("write the second importer");
    let out = dir.path().join("out");
    let run = codegen(
        dir.path(),
        &[
            "generate",
            "--with-imports",
            "-l",
            "rust",
            "tag_union.scxml",
            "tag_union_again.scxml",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
    );
    assert!(
        run.ok,
        "the set is generated: {}\n{}",
        run.stdout, run.stderr
    );
    let manifest = manifest(&run);
    let units: Vec<String> = instances(&manifest)
        .iter()
        .map(|instance| instance["unit"].as_str().expect("a unit").to_string())
        .collect();
    let unions: Vec<&String> = units
        .iter()
        .filter(|unit| unit.starts_with("orset_union_"))
        .collect();
    assert_eq!(unions, [UNION_UNIT], "one unit of the union: {units:?}");
    let entries = units
        .iter()
        .filter(|unit| unit.starts_with("orset_entry_"))
        .count();
    assert_eq!(entries, 1, "one unit of the entry: {units:?}");
    let written = artifacts(&manifest);
    let mut once = written.clone();
    once.sort();
    once.dedup();
    assert_eq!(
        once.len(),
        written.len(),
        "no file is written twice: {written:?}"
    );
    let rust_name = union_rust_name();
    assert!(
        written.iter().any(|path| path.contains(&rust_name)),
        "the union's unit is written under its name: {written:?}"
    );
    assert!(
        !written.iter().any(
            |path| Path::new(path).file_stem().and_then(|stem| stem.to_str())
                == Some("orset_union")
        ),
        "the generic generates nothing of its own: {written:?}"
    );
}

/// D6 and C4: a record of an instance is one type under every alias that
/// imports the instance, and another type than a record of another instance
/// of the same generic. `tag_union.scxml` takes whole into its `Tag` list
/// the list the union returns, of the union's own import of the entry at
/// `uint64`, which is generated; the same document importing the entry at
/// `uint32` holds a record of another document, and the list is refused as
/// one, where it is taken.
#[test]
fn a_record_of_an_instance_is_one_type_under_two_aliases_and_another_instance_another() {
    let dir = tempdir().expect("tempdir");
    write_generics(dir.path());
    let importer = read(&fixtures().join("tag_union.scxml"));
    let other = importer.replacen(
        r#"<sce:type-arg name="E" type="uint64"/>"#,
        r#"<sce:type-arg name="E" type="uint32"/>"#,
        1,
    );
    assert_ne!(other, importer, "the entry is imported at another argument");
    std::fs::write(dir.path().join("tag_union.scxml"), &importer).expect("write an importer");
    std::fs::write(
        dir.path().join("tag_union_other.scxml"),
        other.replace(r#"name="tag_union""#, r#"name="tag_union_other""#),
    )
    .expect("write the other importer");
    let generate = |document: &str| {
        let out = dir.path().join(format!("out_{document}"));
        codegen(
            dir.path(),
            &[
                "generate",
                "--with-imports",
                "-l",
                "rust",
                document,
                "-o",
                out.to_str().expect("a UTF-8 path"),
            ],
        )
    };
    let same = generate("tag_union.scxml");
    assert!(
        same.ok,
        "one instance, two aliases: {}\n{}",
        same.stdout, same.stderr
    );
    let refused = generate("tag_union_other.scxml");
    assert!(!refused.ok, "{}\n{}", refused.stdout, refused.stderr);
    let misfit = records(&refused)
        .into_iter()
        .find(|record| {
            record["message"]
                .as_str()
                .is_some_and(|message| message.contains("of another document than"))
        })
        .unwrap_or_else(|| panic!("refused as another document: {}", refused.stderr));
    assert_eq!(
        misfit["location"]["file"], "tag_union_other.scxml",
        "refused in the importer: {misfit}"
    );
}

/// D6: the Rust of an instance is the document its arguments make. No
/// parameter of its generic is left in it, as a parameter or as a type, and
/// nothing stands in for one at run time: no trait object, no `Any`.
#[test]
fn the_rust_of_an_instance_names_no_parameter_and_no_dynamic_type() {
    let dir = tempdir().expect("tempdir");
    let (run, _) = generate_union_instance(dir.path());
    let manifest = manifest(&run);
    let rust_name = union_rust_name();
    let rust: Vec<String> = artifacts(&manifest)
        .into_iter()
        .filter(|path| path.ends_with(".rs") && path.contains(&rust_name))
        .collect();
    assert!(
        !rust.is_empty(),
        "the instance's Rust is written: {manifest}"
    );
    for path in rust {
        let text = read(Path::new(&path));
        assert!(text.contains(&rust_name), "{path} names the unit");
        for forbidden in [
            "$E",
            "$merge_entries",
            "<E>",
            "<E:",
            "<E,",
            ", E>",
            "dyn ",
            "std::any",
            "Any>",
        ] {
            assert!(
                !text.contains(forbidden),
                "{path} writes `{forbidden}`:\n{text}"
            );
        }
    }
}

/// D6: a generic given no argument for its parameters generates nothing of
/// its own, refused by the command line's stage on the declaration of the
/// parameter it names.
#[test]
fn a_generic_generated_without_its_arguments_is_refused_as_uninstantiated() {
    let dir = tempdir().expect("tempdir");
    write_generics(dir.path());
    let out = dir.path().join("out");
    let run = codegen(
        dir.path(),
        &[
            "generate",
            "-l",
            "rust",
            "orset_union.scxml",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
    );
    assert!(!run.ok, "{}\n{}", run.stdout, run.stderr);
    let refused: Vec<serde_json::Value> = records(&run)
        .into_iter()
        .filter(|record| record["code"] == "type-param/uninstantiated")
        .collect();
    assert_eq!(refused.len(), 1, "{}", run.stderr);
    let record = &refused[0];
    assert_eq!(record["stage"], "cli", "{record}");
    let parameter = record["actual"].as_str().expect("the parameter is named");
    let generic = read(&dir.path().join("orset_union.scxml"));
    let declared = generic
        .lines()
        .position(|line| {
            line.contains(&format!(r#"name="{parameter}""#)) && line.contains("-param")
        })
        .map(|at| at as u64 + 1);
    assert_eq!(record["location"]["line"].as_u64(), declared, "{record}");
}

/// D6: two generics of one name, in two directories, given one set of
/// arguments make two instances one set would generate under one unit's name,
/// so one unit would stand for two documents: the set is refused where the
/// second is imported, naming both.
#[test]
fn two_instances_one_set_names_alike_are_refused() {
    let dir = tempdir().expect("tempdir");
    write_generics(&dir.path().join("a"));
    write_generics(&dir.path().join("b"));
    std::fs::write(
        dir.path().join("pick_union.scxml"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="pick_union">
  <sce:import kind="event-schema" src="a/orset_entry.scxml" as="Tag">
    <sce:type-arg name="E" type="uint64"/>
  </sce:import>
  <sce:import kind="algorithm" src="a/orset_union.scxml" as="first">
    <sce:type-arg name="E" type="uint64"/>
    <sce:bound-arg name="merge_entries" bound="1024"/>
  </sce:import>
  <sce:import kind="algorithm" src="b/orset_union.scxml" as="second">
    <sce:type-arg name="E" type="uint64"/>
    <sce:bound-arg name="merge_entries" bound="1024"/>
  </sce:import>
  <sce:signature>
    <sce:param name="a" type="list&lt;record:Tag&gt;[1024]"/>
    <sce:param name="b" type="list&lt;record:Tag&gt;[1024]"/>
    <sce:return type="list&lt;record:Tag&gt;[1024]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;record:Tag&gt;[1024]"/>
    <sce:assign target="out" expr="first(a, b)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#,
    )
    .expect("write the importer");
    let out = dir.path().join("out");
    let run = codegen(
        dir.path(),
        &[
            "generate",
            "--with-imports",
            "-l",
            "rust",
            "pick_union.scxml",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
    );
    assert!(!run.ok, "{}\n{}", run.stdout, run.stderr);
    let refused: Vec<serde_json::Value> = records(&run)
        .into_iter()
        .filter(|record| record["code"] == "type-param/instance-name-collision")
        .collect();
    assert_eq!(refused.len(), 1, "{}", run.stderr);
    let message = refused[0]["message"].as_str().expect("a message");
    assert!(message.contains(UNION_UNIT), "{message}");
    assert!(message.contains("/a/orset_union.scxml#"), "{message}");
    assert!(message.contains("/b/orset_union.scxml#"), "{message}");
    let importer = read(&dir.path().join("pick_union.scxml"));
    let second = importer
        .lines()
        .position(|line| line.contains(r#"src="b/orset_union.scxml""#))
        .map(|at| at as u64 + 1);
    assert_eq!(
        refused[0]["location"]["line"].as_u64(),
        second,
        "{}",
        refused[0]
    );
    assert!(
        !out.join(format!("{}.rs", union_rust_name())).exists(),
        "nothing is generated"
    );
}

/// D6: the manifest names the instance a run generated by its generic, its
/// canonical arguments and its unit, and the sourcemap maps the instance's
/// body to the row of its generic it was written on, naming the instance.
#[test]
fn the_manifest_and_the_sourcemap_name_the_generic_and_the_arguments() {
    let dir = tempdir().expect("tempdir");
    let (run, out) = generate_union_instance(dir.path());
    let manifest = manifest(&run);
    let listed = instances(&manifest);
    assert_eq!(listed.len(), 1, "{manifest}");
    let instance = &listed[0];
    assert_eq!(instance["unit"], UNION_UNIT, "{instance}");
    assert!(
        instance["generic"]
            .as_str()
            .is_some_and(|generic| generic.ends_with("orset_union.scxml")),
        "{instance}"
    );
    assert_eq!(
        instance["arguments"],
        serde_json::json!([
            {"name": "E", "sort": "type", "value": "uint64"},
            {"name": "merge_entries", "sort": "bound", "value": "1024"},
        ]),
        "{instance}"
    );

    let sidecar: serde_json::Value =
        serde_json::from_str(&read(&out.join("sce_sourcemap.json"))).expect("the sidecar is JSON");
    let symbols = sidecar["symbols"].as_object().expect("symbols");
    let bodies: Vec<&serde_json::Value> = symbols
        .values()
        .filter(|symbol| symbol["instance"]["unit"] == UNION_UNIT)
        .collect();
    assert_eq!(bodies.len(), 1, "{sidecar}");
    let body = bodies[0];
    assert_eq!(body["kind"], "forge_body", "{body}");
    assert_eq!(
        body["instance"], *instance,
        "the sidecar names the instance the manifest does"
    );
    assert!(
        body["scxml_file"]
            .as_str()
            .is_some_and(|file| file.ends_with("orset_union.scxml")),
        "{body}"
    );
    let generic = read(&dir.path().join("orset_union.scxml"));
    let root = generic
        .lines()
        .position(|line| line.starts_with("<scxml"))
        .map(|at| at as u64 + 1)
        .expect("the generic's root");
    assert_eq!(body["line_range"][0].as_u64(), Some(root), "{body}");
}

/// D6: `orchestrate --with-imports` generates the instances a set imports as
/// `generate --with-imports` does: one unit of the union however many of its
/// documents import it, named in its manifest once.
#[test]
fn orchestrate_generates_one_unit_for_an_instance_its_set_imports() {
    let dir = tempdir().expect("tempdir");
    write_generics(dir.path());
    let importer = read(&fixtures().join("tag_union.scxml"));
    std::fs::write(dir.path().join("tag_union.scxml"), &importer).expect("write an importer");
    std::fs::write(
        dir.path().join("tag_union_again.scxml"),
        importer.replace(r#"name="tag_union""#, r#"name="tag_union_again""#),
    )
    .expect("write the second importer");
    let out = dir.path().join("out");
    let run = codegen(
        dir.path(),
        &[
            "orchestrate",
            "--with-imports",
            "-l",
            "rust",
            "--forge",
            "tag_union.scxml",
            "--forge",
            "tag_union_again.scxml",
            "-o",
            out.to_str().expect("a UTF-8 path"),
        ],
    );
    assert!(
        run.ok,
        "the set is generated: {}\n{}",
        run.stdout, run.stderr
    );
    let manifest = manifest(&run);
    let unions: Vec<String> = instances(&manifest)
        .iter()
        .filter_map(|instance| instance["unit"].as_str())
        .filter(|unit| unit.starts_with("orset_union_"))
        .map(str::to_string)
        .collect();
    assert_eq!(unions, [UNION_UNIT], "{manifest}");
    let rust_name = union_rust_name();
    let written: Vec<String> = artifacts(&manifest)
        .into_iter()
        .filter(|path| path.contains(&rust_name))
        .collect();
    assert!(
        !written.is_empty(),
        "the union's unit is written: {manifest}"
    );
}

/// D6 on every lane: two documents of one set that import one instance of
/// `entry_equal.scxml`, and one of the entry, are generated on each lane with
/// one unit of each, written under the lane's spelling of the unit's name and
/// under no spelling of the generic's, which the set's manifest names once.
/// The importers are `tag_equal.scxml` and a copy of it under another name:
/// each hands `entry_equal` records, which cross the call of one algorithm by
/// another on every lane (SCE_FORGE.md §4.12).
#[test]
fn every_lane_generates_one_unit_for_an_instance_two_documents_import() {
    for lane in lanes() {
        let dir = tempdir().expect("tempdir");
        write_generics(dir.path());
        std::fs::write(
            dir.path().join("entry_equal.scxml"),
            read(&fixtures().join("entry_equal.scxml")),
        )
        .expect("write the generic algorithm");
        let importer = read(&fixtures().join("tag_equal.scxml"));
        std::fs::write(dir.path().join("tag_equal.scxml"), &importer).expect("write an importer");
        std::fs::write(
            dir.path().join("tag_equal_again.scxml"),
            importer.replace(r#"name="tag_equal""#, r#"name="tag_equal_again""#),
        )
        .expect("write the second importer");
        let out = dir.path().join("out");
        let out = out.to_str().expect("a UTF-8 path");
        let run = codegen(
            dir.path(),
            &lane_generate(
                &[
                    "generate",
                    "--with-imports",
                    "tag_equal.scxml",
                    "tag_equal_again.scxml",
                ],
                lane,
                out,
            ),
        );
        assert!(
            run.ok,
            "{lane}: the set is generated: {}\n{}",
            run.stdout, run.stderr
        );
        let manifest = manifest(&run);
        let units: Vec<String> = instances(&manifest)
            .iter()
            .map(|instance| instance["unit"].as_str().expect("a unit").to_string())
            .collect();
        let equals: Vec<&String> = units
            .iter()
            .filter(|unit| unit.starts_with("entry_equal_"))
            .collect();
        assert_eq!(
            equals,
            [EQUAL_UNIT],
            "{lane}: one unit of the generic algorithm"
        );
        let entries: Vec<&String> = units
            .iter()
            .filter(|unit| unit.starts_with("orset_entry_"))
            .collect();
        assert_eq!(entries, [ENTRY_UNIT], "{lane}: one unit of the entry");
        assert_eq!(units.len(), 2, "{lane}: no other instance: {units:?}");
        assert_unit_written(lane, &manifest, EQUAL_UNIT, "entry_equal");
        assert_unit_written(lane, &manifest, ENTRY_UNIT, "orset_entry");
    }
}

/// D6 on every lane: the command line's arguments make the union's instance,
/// which each lane generates as the unit they name, as a set would, and the
/// manifest names once.
#[test]
fn every_lane_generates_the_instance_its_command_line_names() {
    for lane in lanes() {
        let dir = tempdir().expect("tempdir");
        write_generics(dir.path());
        let out = dir.path().join("out");
        let out = out.to_str().expect("a UTF-8 path");
        let run = codegen(
            dir.path(),
            &lane_generate(
                &[
                    "generate",
                    "--type-arg",
                    "E=uint64",
                    "--bound-arg",
                    "merge_entries=1024",
                    "orset_union.scxml",
                ],
                lane,
                out,
            ),
        );
        assert!(
            run.ok,
            "{lane}: the instance is generated: {}\n{}",
            run.stdout, run.stderr
        );
        let manifest = manifest(&run);
        let units: Vec<String> = instances(&manifest)
            .iter()
            .filter_map(|instance| instance["unit"].as_str())
            .map(str::to_string)
            .collect();
        assert_eq!(units, [UNION_UNIT], "{lane}: {manifest}");
        assert_unit_written(lane, &manifest, UNION_UNIT, "orset_union");
    }
}

/// D6 under the Interpreter: `lower-algorithm` lowers the instance the
/// command line's arguments make, under the symbol of its unit, as each lane
/// generates it; given none it lowers nothing, refused as uninstantiated.
#[test]
fn the_interpreter_lowers_the_instance_its_command_line_names() {
    let dir = tempdir().expect("tempdir");
    write_generics(dir.path());
    let run = codegen(
        dir.path(),
        &[
            "--type-arg",
            "E=uint64",
            "--bound-arg",
            "merge_entries=1024",
            "lower-algorithm",
            "orset_union.scxml",
        ],
    );
    assert!(
        run.ok,
        "the instance is lowered: {}\n{}",
        run.stdout, run.stderr
    );
    let lowered = run
        .stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .find(|value| value["kind"] == "lower-algorithm")
        .unwrap_or_else(|| panic!("a lowering on stdout: {}\n{}", run.stdout, run.stderr));
    assert_eq!(
        lowered["symbol"], UNION_UNIT,
        "the lowered algorithm is named for its unit: {lowered}"
    );
    for parameter in ["$E", "$merge_entries"] {
        assert!(
            !run.stdout.contains(parameter),
            "the lowering writes the parameter `{parameter}`: {}",
            run.stdout
        );
    }
    let bare = codegen(dir.path(), &["lower-algorithm", "orset_union.scxml"]);
    assert!(!bare.ok, "{}\n{}", bare.stdout, bare.stderr);
    assert!(
        records(&bare)
            .iter()
            .any(|record| record["code"] == "type-param/uninstantiated"),
        "{}",
        bare.stderr
    );
}

/// A build lists each fixture's document with the flags that give it its
/// fixture's arguments (`list-fixtures --documents --with-arguments`), so
/// every lane generates the instance a fixture runs: a written document is its
/// path alone, a generic is followed by its flags. A listing of documents
/// alone, which would name the generic, is refused, and so is a format that
/// cannot keep the parts apart.
#[test]
fn a_fixture_document_is_listed_with_the_arguments_its_fixture_gives_it() {
    let root = repo_root();
    let manifest = root.join("tests/forge/conformance/fixtures.json");
    let resources = root.join("tests/forge/resources");
    let (manifest, resources) = (
        manifest.to_str().expect("a UTF-8 path"),
        resources.to_str().expect("a UTF-8 path"),
    );
    let head = [
        "list-fixtures",
        "--manifest",
        manifest,
        "--resource-dir",
        resources,
    ];
    let list = |rest: &[&str]| codegen(&root, &[&head[..], rest].concat());

    let names = list(&[]);
    let plain = list(&["--documents", "--with-arguments"]);
    assert!(plain.ok, "{}\n{}", plain.stdout, plain.stderr);
    assert_eq!(
        plain.stdout.lines().count(),
        names.stdout.lines().count(),
        "one line per fixture"
    );
    let union = plain
        .stdout
        .lines()
        .find(|line| line.contains("merge_entries=1024"))
        .unwrap_or_else(|| panic!("the union at 1024 is listed: {}", plain.stdout));
    let parts: Vec<&str> = union.split('\t').collect();
    assert!(
        parts[0].ends_with("sce-build/tests/fixtures/instance/orset_union.scxml"),
        "{union}"
    );
    assert_eq!(
        parts[1..],
        [
            "--type-arg",
            "E=uint64",
            "--bound-arg",
            "merge_entries=1024"
        ]
    );
    assert!(
        plain
            .stdout
            .lines()
            .any(|line| line == "sce:std/merge/orset_union.scxml"),
        "a written document is its path alone: {}",
        plain.stdout
    );

    let cmake = list(&["--documents", "--with-arguments", "--format", "cmake"]);
    assert!(cmake.ok, "{}\n{}", cmake.stdout, cmake.stderr);
    assert!(
        cmake
            .stdout
            .trim()
            .split(';')
            .any(|element| element.ends_with(
                "instance/orset_union.scxml|--type-arg|E=uint32|--bound-arg|merge_entries=4"
            )),
        "{}",
        cmake.stdout
    );

    let bare = list(&["--documents"]);
    assert!(
        !bare.ok,
        "a generic is listed without its arguments: {}",
        bare.stdout
    );
    assert!(bare.stderr.contains("--with-arguments"), "{}", bare.stderr);
    let space = list(&["--documents", "--with-arguments", "--format", "space"]);
    assert!(!space.ok, "{}", space.stdout);
    let alone = list(&["--with-arguments"]);
    assert!(!alone.ok, "{}", alone.stdout);
}
