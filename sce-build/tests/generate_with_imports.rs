// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `generate --with-imports`: one run generates a design and every document it
// imports, the standard library's included, each once, below one output root
// at the directory its package requires.
//
// The design is shaped like a project outside this repository: a directory of
// its own holding a `sce-static` statechart that imports a local event-schema,
// a local enum, a local algorithm that itself imports another local algorithm,
// a standard algorithm (which imports two more of the library's) and a
// standard enum. Before this mode existed such a project re-implemented the
// import walk SCE's own regeneration scripts do in shell, with a table of
// package directories beside it.
//
// Each property is a test of its own:
//   - Kotlin: every forge unit lands in `com/sce/generated/<snake>/`, the
//     package the machine's import line names, whatever the machine's prefix,
//     and the machine in its `--kotlin-package-prefix` package;
//   - Rust: every unit lands beside the others, as `use super::` names them;
//   - a unit is written with the same bytes by every run that reaches it, a
//     leaf with its inline hint whether a document of the run calls it or not;
//   - Swift: every forge unit lands beside the others, the files of one module;
//   - no file is written twice, and the run's manifest names each once;
//   - a second run with `--assert-unchanged` passes, and an edit to one
//     imported document makes it fail;
//   - `--plan` names exactly the files the run writes, and writes nothing;
//   - a broken import is refused where it is written, the chain of imports
//     that reached it carried as `reached-from` sites, before anything is
//     written;
//   - a document the run reached that its own generation refuses is refused
//     with the same chain, and the run leaves the disk as it found it: no file
//     of the documents it generated before that one;
//   - every backend that lowers `sce-static` generates the design;
//   - a child an `<invoke src>` names by its file is generated into its
//     parent's package, and not as a machine of its own;
//   - `--write-deps` writes one depfile for the run, declaring what every
//     document read and none of what the run wrote;
//   - machines written into one directory share one sourcemap naming them
//     all;
//   - the set's manifest names each document that was rejected;
//   - a codec named by `--inline-decode-for`, by its stem or an import alias,
//     is printed in its form held in place, and a name that is no codec of the
//     set, or names two, is refused before anything is written;
//   - `--cold-codecs` gives each codec off the hot path the form the library's
//     `ColdCodecs` gives it, tables where the run names none, and is refused
//     of a run that names no hot roots;
//   - a chain named by `--inline-chain` is walked in place at its site and no
//     other is, whether its codec is hot or not, and a name of no chain of a
//     view is refused before anything is written;
//   - a run that names both keeps the codec of a chain it names printed, and
//     gives every other codec off the hot path the form it names;
//   - `orchestrate --document` takes a standard document by its library name;
//   - `orchestrate --with-imports` generates, beside a deploy, every document
//     the set reaches, a document named and reached, or named twice, once,
//     and a refusal in a reached document carries the route to it, as
//     `check --with-imports` over the set reports it;
//   - a set with imports refuses a child started by its file, which it would
//     not generate, and `check --with-imports` on a lone document is refused;
//   - `check` of a lone document judges every document the closure of its
//     imports reaches, so a document `generate --with-imports` refuses fails
//     the check with the same record;
//   - `orchestrate --with-imports` heads each unit as `generate --with-imports`
//     heads it, so the enum two documents of the set import names its own
//     document alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::forge::body_reads::BodyReadSites;
use sce_build::generator::Language;

fn codegen() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle" datamodel="sce-static" name="closure_machine">
  <sce:import kind="event-schema" src="schema_pick.scxml" as="Pick"/>
  <sce:import kind="enum" src="enum_level.scxml" as="Level"/>
  <sce:import kind="algorithm" src="algorithm_outer.scxml" as="OuterPick"/>
  <sce:import kind="algorithm" src="sce:std/time/days_from_civil.scxml" as="DaysFromCivil"/>
  <sce:import kind="enum" src="sce:std/mesh/rpc_status.scxml" as="Status"/>
  <datamodel>
    <data id="shownLevel" sce:type="enum:Level" expr="Level.low" sce:direction="out"/>
    <data id="outcome" sce:type="enum:Status" expr="Status.ok" sce:direction="out"/>
    <data id="picked" sce:type="uint8" expr="0" sce:direction="out"/>
    <data id="civilYear" sce:type="int32" expr="2026" sce:direction="out"/>
    <data id="civilMonth" sce:type="uint8" expr="9" sce:direction="out"/>
    <data id="civilDay" sce:type="uint8" expr="23" sce:direction="out"/>
    <data id="epochDays" sce:type="int64" expr="0" sce:direction="out"/>
    <data id="refusals" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="pick" type="internal">
      <assign location="picked" expr="OuterPick(_event.data.count)"/>
      <assign location="shownLevel" expr="_event.data.level"/>
    </transition>
    <transition event="civil" type="internal">
      <assign location="epochDays" expr="DaysFromCivil(civilYear, civilMonth, civilDay)"/>
      <assign location="outcome" expr="Status.notFound"/>
    </transition>
    <transition event="error.execution" type="internal">
      <assign location="refusals" expr="saturatingAdd(refusals, 1)"/>
    </transition>
  </state>
</scxml>
"#;

/// The line of `MACHINE` its import of the outer algorithm is written on.
const MACHINE_IMPORTS_OUTER_AT: u64 = 5;

const SCHEMA_PICK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="schema_pick" sce:event-name="pick">
  <sce:import src="enum_level.scxml" kind="enum" as="Level"/>
  <datamodel>
    <data id="count" sce:type="uint8" sce:direction="in"/>
    <data id="level" sce:type="enum:Level" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

const ENUM_LEVEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="enum_level" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="1"/>
      <sce:variant name="high" value="2"/>
    </data>
  </datamodel>
</scxml>
"#;

/// Named apart from its file, so a unit placed by its file's stem and not by
/// the name its import line uses lands in the wrong package.
const ALGORITHM_OUTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="outer_pick" version="1.0">
  <sce:import kind="algorithm" src="algorithm_inner.scxml" as="even"/>
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="even(n)">
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="0"/>
  </sce:body>
</scxml>
"#;

/// The line of `ALGORITHM_OUTER` its import of the inner algorithm is
/// written on.
const OUTER_IMPORTS_INNER_AT: u64 = 3;

const ALGORITHM_INNER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="inner_even" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="n % 2 === 0"/>
  </sce:body>
</scxml>
"#;

/// The forge units the design reaches, by the name each is generated under:
/// the five of its own directory and the library's three.
const FORGE_UNITS: &[&str] = &[
    "schema_pick",
    "enum_level",
    "outer_pick",
    "inner_even",
    "days_from_civil",
    "days_in_month",
    "is_leap_year",
    "rpc_status",
];

/// A project directory holding the design under `src/`, generated into
/// `out/` by the caller.
fn project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    for (file, text) in [
        ("closure_machine.scxml", MACHINE),
        ("schema_pick.scxml", SCHEMA_PICK),
        ("enum_level.scxml", ENUM_LEVEL),
        ("algorithm_outer.scxml", ALGORITHM_OUTER),
        ("algorithm_inner.scxml", ALGORITHM_INNER),
    ] {
        fs::write(src.join(file), text).expect("write a document");
    }
    tmp
}

fn machine(tmp: &Path) -> PathBuf {
    tmp.join("src").join("closure_machine.scxml")
}

/// `sce-codegen --error-format json generate <machine> --with-imports -l
/// <language> -o <out>`, plus `extra`.
fn generate(tmp: &Path, out: &Path, language: &str, extra: &[&str]) -> Output {
    Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .arg(machine(tmp))
        .args(["--with-imports", "-l", language, "--output-dir"])
        .arg(out)
        .args(extra)
        .output()
        .expect("run sce-codegen")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn succeeded(out: &Output, what: &str) {
    assert!(
        out.status.success(),
        "{what} failed (exit {:?}): {}",
        out.status.code(),
        stderr(out)
    );
}

/// The one NDJSON record a refused run leaves on stderr.
fn record(out: &Output) -> serde_json::Value {
    let text = stderr(out);
    let line = text
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no NDJSON record on stderr:\n{text}"));
    serde_json::from_str(line).unwrap_or_else(|e| panic!("record does not parse ({e}): {line}"))
}

/// The manifest's artifacts, each relative to `root` with `/` separators, in
/// the order the manifest lists them.
fn artifacts(out: &Output, root: &Path) -> Vec<String> {
    artifacts_of(out, root, "generate")
}

/// [`artifacts`], of a manifest the command `kind` printed.
fn artifacts_of(out: &Output, root: &Path, kind: &str) -> Vec<String> {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.starts_with('{'))
        .unwrap_or_else(|| panic!("no manifest on stdout:\n{stdout}"));
    let manifest: serde_json::Value =
        serde_json::from_str(line).unwrap_or_else(|e| panic!("manifest does not parse ({e})"));
    assert_eq!(manifest["kind"], kind, "{manifest}");
    assert!(
        manifest.get("document_kind").is_none(),
        "a run over a set of documents names no one kind: {manifest}"
    );
    manifest["artifacts"]
        .as_array()
        .expect("the manifest lists its artifacts")
        .iter()
        .map(|entry| relative(Path::new(entry["path"].as_str().expect("a path")), root))
        .collect()
}

fn relative(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or_else(|_| panic!("{} is not under {}", path.display(), root.display()))
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every file under `dir`, relative to it, with its bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read an output directory") {
            let path = entry.expect("dir entry").path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                files.insert(
                    relative(&path, root),
                    fs::read(&path).expect("read an output"),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(dir, dir, &mut files);
    files
}

/// `artifacts` holds no path twice.
fn each_once(artifacts: &[String]) {
    let distinct: BTreeSet<&String> = artifacts.iter().collect();
    assert_eq!(
        distinct.len(),
        artifacts.len(),
        "a file was written twice: {artifacts:?}"
    );
}

#[test]
fn kotlin_places_each_forge_unit_in_the_package_its_import_line_names() {
    let tmp = project();
    let out = tmp.path().join("out");
    let run = generate(
        tmp.path(),
        &out,
        "kotlin",
        &["--kotlin-package-prefix", "com.acme.app"],
    );
    succeeded(&run, "the Kotlin run");
    let written = artifacts(&run, &out);
    each_once(&written);

    let forge: BTreeSet<String> = written
        .iter()
        .filter(|path| path.starts_with("com/sce/generated/"))
        .cloned()
        .collect();
    let expected: BTreeSet<String> = FORGE_UNITS
        .iter()
        .map(|name| {
            let pascal = sce_build::filters::to_pascal_case(name.to_string());
            format!("com/sce/generated/{name}/{pascal}.kt")
        })
        .collect();
    assert_eq!(
        forge, expected,
        "each forge unit in the package `import com.sce.generated.<snake>.*` names"
    );
    let machine_dir = "com/acme/app/closure_machine/";
    assert!(
        written.contains(&format!("{machine_dir}closure_machineSm.kt")),
        "the machine in its prefixed package: {written:?}"
    );
    let elsewhere: Vec<&String> = written
        .iter()
        .filter(|path| !forge.contains(*path) && !path.starts_with(machine_dir))
        .collect();
    assert!(
        elsewhere.is_empty(),
        "every file is a forge unit's or the machine's: {elsewhere:?}"
    );
    for path in &written {
        assert!(out.join(path).is_file(), "{path} was not written");
    }
}

#[test]
fn rust_places_every_unit_beside_the_others() {
    let tmp = project();
    let out = tmp.path().join("out");
    let run = generate(tmp.path(), &out, "rust", &[]);
    succeeded(&run, "the Rust run");
    let written = artifacts(&run, &out);
    each_once(&written);

    let forge: BTreeSet<String> = written
        .iter()
        .filter(|path| !path.starts_with("closure_machine"))
        .cloned()
        .collect();
    let expected: BTreeSet<String> = FORGE_UNITS
        .iter()
        .map(|name| format!("{name}.rs"))
        .collect();
    assert_eq!(
        forge, expected,
        "each forge unit beside the machine, as `use super::<snake>` names it"
    );
    assert!(
        written.contains(&"closure_machine_sm.rs".to_string()),
        "{written:?}"
    );
    for path in &written {
        assert!(out.join(path).is_file(), "{path} was not written");
    }
}

/// A unit is written with the same bytes by every run that reaches it: the
/// leaf `inner_even`, which the outer algorithm calls, is one file in the run
/// of the machine, in the run of the outer algorithm and in its own run, and
/// carries the `#[inline]` a Rust leaf carries (SCE_FORGE.md §4.12) in all
/// three; the outer algorithm, which calls it, carries none in either run that
/// writes it. A build that generates one tree in several runs, each over the
/// set one document reaches, refuses a file two of its runs write apart.
#[test]
fn a_unit_is_written_alike_by_every_run_that_reaches_it() {
    let tmp = project();
    let src = tmp.path().join("src");

    let by_machine = tmp.path().join("by_machine");
    succeeded(
        &generate(tmp.path(), &by_machine, "rust", &[]),
        "the run of the machine",
    );
    let by_outer = tmp.path().join("by_outer");
    succeeded(
        &generate_documents(&[src.join("algorithm_outer.scxml")], &by_outer, "rust", &[]),
        "the run of the outer algorithm",
    );
    let by_inner = tmp.path().join("by_inner");
    succeeded(
        &generate_documents(&[src.join("algorithm_inner.scxml")], &by_inner, "rust", &[]),
        "the run of the inner algorithm",
    );

    let leaf = rust_of(&by_inner, "inner_even");
    assert!(
        leaf.contains("#[inline]\npub fn inner_even("),
        "a leaf its own run writes is hinted inline:\n{leaf}"
    );
    for (run, out) in [("machine", &by_machine), ("outer algorithm", &by_outer)] {
        assert_eq!(
            rust_of(out, "inner_even"),
            leaf,
            "the run of the {run}, which calls the leaf, writes it otherwise than its own run"
        );
    }

    let caller = rust_of(&by_outer, "outer_pick");
    assert!(
        caller.contains("pub fn outer_pick(") && !caller.contains("#[inline]\npub fn outer_pick("),
        "a caller of a generated function is not hinted inline:\n{caller}"
    );
    assert_eq!(
        rust_of(&by_machine, "outer_pick"),
        caller,
        "the run of the machine writes the outer algorithm otherwise than its own run"
    );
}

#[test]
fn a_second_run_asserts_the_tree_unchanged_until_an_import_moves() {
    let tmp = project();
    let out = tmp.path().join("out");
    let extra = ["--kotlin-package-prefix", "com.acme.app"];
    succeeded(
        &generate(tmp.path(), &out, "kotlin", &extra),
        "the writing run",
    );
    let before = tree(&out);

    let mut asserting: Vec<&str> = extra.to_vec();
    asserting.push("--assert-unchanged");
    let check = generate(tmp.path(), &out, "kotlin", &asserting);
    succeeded(&check, "the run over the tree it just wrote");
    assert_eq!(tree(&out), before, "the asserting run wrote");

    // A change to a document two imports down, which the machine never names.
    let inner = tmp.path().join("src").join("algorithm_inner.scxml");
    fs::write(&inner, ALGORITHM_INNER.replace("n % 2", "n % 3")).expect("edit the import");
    let moved = generate(tmp.path(), &out, "kotlin", &asserting);
    assert!(
        !moved.status.success(),
        "an edited import left the tree reported unchanged"
    );
    assert_eq!(
        record(&moved)["code"],
        "forge/generated-output-changed",
        "{}",
        stderr(&moved)
    );
    assert_eq!(tree(&out), before, "the failing run wrote");
}

#[test]
fn the_plan_names_exactly_the_files_the_run_writes_and_writes_nothing() {
    let tmp = project();
    let planned_root = tmp.path().join("planned");
    let plan = generate(tmp.path(), &planned_root, "rust", &["--plan"]);
    succeeded(&plan, "the planning run");
    assert!(!planned_root.exists(), "the planning run wrote");
    let planned: BTreeSet<String> = String::from_utf8_lossy(&plan.stdout)
        .lines()
        .map(|line| relative(Path::new(line), &planned_root))
        .collect();

    let out = tmp.path().join("out");
    succeeded(&generate(tmp.path(), &out, "rust", &[]), "the writing run");
    let written: BTreeSet<String> = tree(&out).into_keys().collect();
    assert_eq!(planned, written);
}

#[test]
fn a_broken_import_is_refused_with_the_chain_that_reached_it() {
    let tmp = project();
    let outer = tmp.path().join("src").join("algorithm_outer.scxml");
    fs::write(
        &outer,
        ALGORITHM_OUTER.replace("algorithm_inner.scxml", "algorithm_absent.scxml"),
    )
    .expect("break the import");
    let out = tmp.path().join("out");

    let run = generate(tmp.path(), &out, "rust", &[]);
    assert_eq!(
        run.status.code(),
        Some(5),
        "an import of a file that is not there is an import/* refusal: {}",
        stderr(&run)
    );
    let refusal = record(&run);
    assert_eq!(refusal["code"], "import/file-not-found", "{refusal}");
    let file = refusal["location"]["file"].as_str().expect("a location");
    assert!(
        file.ends_with("algorithm_outer.scxml"),
        "refused in the document that holds the broken import: {refusal}"
    );
    assert_eq!(
        refusal["location"]["line"], OUTER_IMPORTS_INNER_AT,
        "at the <sce:import> itself: {refusal}"
    );
    let related = refusal["related"]
        .as_array()
        .expect("the chain rides along");
    assert_eq!(related.len(), 1, "{refusal}");
    assert_eq!(related[0]["role"], "reached-from");
    assert!(
        related[0]["location"]["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("closure_machine.scxml")),
        "reached from the machine named on the command line: {refusal}"
    );
    assert_eq!(related[0]["location"]["line"], MACHINE_IMPORTS_OUTER_AT);
    assert!(
        !out.exists(),
        "a run whose walk was refused wrote before refusing"
    );
}

/// Rewrite the inner algorithm so that its own generation refuses it: `n + 1`
/// can reach 256, which a uint8 cannot hold, and the algorithm does not declare
/// `may-fail`. Only a run that generates the algorithm itself refuses it.
fn break_inner(tmp: &Path) {
    let inner = tmp.join("src").join("algorithm_inner.scxml");
    fs::write(
        &inner,
        ALGORITHM_INNER.replace(
            "    <sce:return expr=\"n % 2 === 0\"/>",
            "    <sce:var name=\"w\" type=\"uint8\" init=\"n + 1\"/>\n    \
             <sce:return expr=\"w % 2 === 0\"/>",
        ),
    )
    .expect("break the inner algorithm");
}

/// The `reached-from` sites `refusal` carries, each as its file's name and
/// its line, the outermost first.
fn reached_from_chain(refusal: &serde_json::Value) -> Vec<(String, u64)> {
    refusal["related"]
        .as_array()
        .expect("the chain rides along")
        .iter()
        .filter(|site| site["role"] == "reached-from")
        .map(|site| {
            let file = site["location"]["file"].as_str().expect("a file");
            let name = Path::new(file)
                .file_name()
                .expect("a file name")
                .to_string_lossy()
                .into_owned();
            (name, site["location"]["line"].as_u64().expect("a line"))
        })
        .collect()
}

/// The route to the inner algorithm: the machine's import of the outer
/// algorithm, then the outer one's of the inner.
fn route_to_inner() -> Vec<(String, u64)> {
    vec![
        (
            "closure_machine.scxml".to_string(),
            MACHINE_IMPORTS_OUTER_AT,
        ),
        ("algorithm_outer.scxml".to_string(), OUTER_IMPORTS_INNER_AT),
    ]
}

/// A refusal raised in the broken inner algorithm, carrying the route to it.
fn refused_in_inner_with_its_route(run: &Output, what: &str) {
    assert!(
        !run.status.success(),
        "{what}: the refused algorithm was generated: {}",
        stderr(run)
    );
    let refusal = record(run);
    assert!(
        refusal["location"]["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("algorithm_inner.scxml")),
        "{what}: {refusal}"
    );
    assert_eq!(
        reached_from_chain(&refusal),
        route_to_inner(),
        "{what}: the machine's import of the outer algorithm, then the outer one's of the \
         inner: {refusal}"
    );
}

#[test]
fn a_reached_document_its_own_generation_refuses_carries_the_chain() {
    let tmp = project();
    break_inner(tmp.path());
    let out = tmp.path().join("out");
    let run = generate(tmp.path(), &out, "rust", &[]);
    refused_in_inner_with_its_route(&run, "generate --with-imports");
}

/// A set one document of which is refused leaves no file: none in a directory it
/// had not written to, and in one an earlier run wrote every file as that run
/// left it, those of the documents generated before the refused one among them,
/// though they changed. Turns red where a run writes each document as it
/// generates it.
#[test]
fn a_refused_set_leaves_the_disk_as_it_was() {
    let tmp = project();
    let first = simple_frame(tmp.path());
    let documents = [first.clone(), machine(tmp.path())];
    let out = tmp.path().join("out");
    let run = generate_documents(&documents, &out, "rust", &[]);
    succeeded(&run, "the whole set");
    assert!(
        artifacts(&run, &out)
            .first()
            .is_some_and(|path| path.contains("simple_frame")),
        "the codec named first is not generated first: {:?}",
        artifacts(&run, &out)
    );
    let before = tree(&out);

    fs::write(&first, SIMPLE_FRAME.replace("msgId", "messageId")).expect("change the codec");
    break_inner(tmp.path());
    let fresh = tmp.path().join("fresh");
    for into in [&out, &fresh] {
        let run = generate_documents(&documents, into, "rust", &[]);
        refused_in_inner_with_its_route(&run, "the set with a refused document");
    }
    assert!(
        tree(&out) == before,
        "the refused run changed the tree an earlier run left"
    );
    assert!(
        !fresh.exists() || tree(&fresh).is_empty(),
        "the refused run wrote {:?}",
        tree(&fresh).keys().collect::<Vec<_>>()
    );
}

#[test]
fn every_backend_that_lowers_the_static_model_generates_the_design() {
    for language in Language::ALL
        .iter()
        .copied()
        .filter(|language| sce_build::generator::lowers_static_datamodel(*language))
    {
        let tmp = project();
        let out = tmp.path().join("out");
        let name = language.canonical_name();
        // Each flag is ignored by the backends it does not name.
        let extra = [
            "--go-module-prefix",
            "example.com/acme/generated",
            "--kotlin-package-prefix",
            "com.acme.app",
            "--no-format",
        ];
        let run = generate(tmp.path(), &out, name, &extra);
        succeeded(&run, &format!("the {name} run"));
        let written = artifacts(&run, &out);
        each_once(&written);
        assert!(
            written.len() > FORGE_UNITS.len(),
            "{name}: fewer files than units: {written:?}"
        );
        let mut asserting = extra.to_vec();
        asserting.push("--assert-unchanged");
        succeeded(
            &generate(tmp.path(), &out, name, &asserting),
            &format!("the {name} run over the tree it just wrote"),
        );
    }
}

/// `sce-codegen --error-format json generate <documents...> --with-imports -l
/// <language> -o <out>`, plus `extra`.
fn generate_documents(documents: &[PathBuf], out: &Path, language: &str, extra: &[&str]) -> Output {
    Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .args(documents)
        .args(["--with-imports", "-l", language, "--output-dir"])
        .arg(out)
        .args(extra)
        .output()
        .expect("run sce-codegen")
}

/// A statechart named `name` whose one state holds `body`.
fn plain_statechart(name: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scxml \
         xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"running\" \
         name=\"{name}\">\n  <state id=\"running\">\n{body}    <transition event=\"stop\" \
         target=\"done\"/>\n  </state>\n  <final id=\"done\"/>\n</scxml>\n"
    )
}

#[test]
fn a_child_an_invoke_names_by_its_file_is_generated_into_its_parents_package() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    fs::write(src.join("worker.scxml"), plain_statechart("worker", "")).expect("write");
    let parent = src.join("parent_machine.scxml");
    fs::write(
        &parent,
        plain_statechart(
            "parent_machine",
            "    <invoke type=\"scxml\" src=\"worker.scxml\"/>\n",
        ),
    )
    .expect("write");
    let out = tmp.path().join("out");

    let run = generate_documents(
        std::slice::from_ref(&parent),
        &out,
        "kotlin",
        &["--kotlin-package-prefix", "com.acme.app"],
    );
    succeeded(&run, "the run over a parent and its file child");
    let written = artifacts(&run, &out);
    each_once(&written);
    assert!(
        written.contains(&"com/acme/app/parent_machine/workerSm.kt".to_string()),
        "the child in its parent's package: {written:?}"
    );
    assert!(
        !written
            .iter()
            .any(|path| path.starts_with("com/acme/app/worker/")),
        "the child was also generated as a machine of its own: {written:?}"
    );
    let child = fs::read_to_string(out.join("com/acme/app/parent_machine/workerSm.kt"))
        .expect("read the child");
    assert!(
        child.contains("package com.acme.app.parent_machine"),
        "the child declares its parent's package"
    );
}

#[test]
fn one_depfile_declares_what_every_document_of_the_run_read() {
    let tmp = project();
    let out = tmp.path().join("out");
    let depfile = tmp.path().join("run.d");
    let depfile_arg = depfile.display().to_string();
    let run = generate(tmp.path(), &out, "rust", &["--write-deps", &depfile_arg]);
    succeeded(&run, "the run asked for a depfile");
    let written = artifacts(&run, &out);

    let text = fs::read_to_string(&depfile).expect("the run wrote its depfile");
    let (target, rest) = text
        .split_once(": ")
        .expect("a `target: prerequisites` line");
    assert_eq!(
        relative(Path::new(target), &out),
        written[0],
        "the target is the first file the run wrote"
    );
    let prerequisites: Vec<&str> = rest
        .split_whitespace()
        .filter(|token| *token != "\\")
        .collect();
    assert!(
        prerequisites
            .iter()
            .any(|p| p.ends_with("algorithm_inner.scxml")),
        "a document the run reached is declared: {prerequisites:?}"
    );
    assert!(
        prerequisites
            .iter()
            .any(|p| p.replace('\\', "/").contains("/forge/rust/")),
        "the forge templates the imported documents were rendered from are declared, \
         which only the members' entries name: {prerequisites:?}"
    );
    assert!(
        !prerequisites.iter().any(|p| p.starts_with("sce:std/")),
        "a standard document is in the generator, not on disk: {prerequisites:?}"
    );
    for path in &written {
        let full = out.join(path).display().to_string();
        assert!(
            !prerequisites.contains(&full.as_str()),
            "{path} is written by the run and declared as its prerequisite"
        );
    }
}

#[test]
fn one_sourcemap_names_every_machine_a_run_writes_into_one_directory() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    let documents: Vec<PathBuf> = ["door_one", "door_two"]
        .iter()
        .map(|name| {
            let path = src.join(format!("{name}.scxml"));
            fs::write(&path, plain_statechart(name, "")).expect("write");
            path
        })
        .collect();
    let out = tmp.path().join("out");

    let run = generate_documents(&documents, &out, "rust", &[]);
    succeeded(&run, "the run over two machines");
    let sidecar: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(out.join("sce_sourcemap.json")).expect("the run wrote a sidecar"),
    )
    .expect("the sidecar parses");
    let files: BTreeSet<String> = sidecar["symbols"]
        .as_object()
        .expect("the sidecar lists symbols")
        .values()
        .map(|symbol| {
            symbol["scxml_file"]
                .as_str()
                .expect("each symbol names its file")
                .to_string()
        })
        .collect();
    for name in ["door_one", "door_two"] {
        assert!(
            files.iter().any(|file| file.contains(name)),
            "{name}'s symbols are not in the directory's sidecar: {files:?}"
        );
    }
    // Each machine's header hashes its own document's closure (ADR 0094), and
    // neither document imports the other, so the two headers differ and the
    // directory's one sidecar carries the digest of both: a value that moves
    // when either machine's inputs move.
    let headers: BTreeSet<String> = ["door_one", "door_two"]
        .iter()
        .map(|name| {
            let machine = fs::read_to_string(out.join(format!("{name}_sm.rs")))
                .unwrap_or_else(|e| panic!("read {name}'s machine: {e}"));
            machine
                .lines()
                .find_map(|line| line.strip_prefix("// source-hash: "))
                .unwrap_or_else(|| panic!("{name}'s machine carries a source-hash"))
                .trim()
                .to_string()
        })
        .collect();
    assert_eq!(
        headers.len(),
        2,
        "two documents apart: each header hashes its own closure, not the directory's"
    );
    assert_eq!(
        sidecar["source_hash"].as_str().expect("a source hash"),
        sce_build::forge::sourcemap::source_hash_of_machines(&headers),
        "the sidecar of two machines of their own closures carries the digest of both hashes"
    );
}

#[test]
fn the_set_manifest_names_each_document_that_was_rejected() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    let door = src.join("door.scxml");
    fs::write(&door, plain_statechart("door", "")).expect("write");
    // A script that cannot be loaded rejects the document (W3C SCXML 5.8):
    // stubs are written in place of its code.
    let stubbed = src.join("stubbed.scxml");
    fs::write(
        &stubbed,
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<scxml \
         xmlns=\"http://www.w3.org/2005/07/scxml\" version=\"1.0\" initial=\"s\" \
         datamodel=\"ecmascript\" name=\"stubbed\">\n  <script src=\"absent.js\"/>\n  \
         <state id=\"s\"/>\n</scxml>\n",
    )
    .expect("write");
    let out = tmp.path().join("out");

    let run = generate_documents(&[door, stubbed], &out, "rust", &[]);
    succeeded(&run, "a run over a rejected document");
    let manifest: serde_json::Value = serde_json::from_slice(&run.stdout)
        .unwrap_or_else(|e| panic!("the manifest is one JSON line ({e})"));
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../schemas/sce-manifest.v1.schema.json"),
        )
        .expect("read the manifest schema"),
    )
    .expect("the schema is JSON");
    let validator = jsonschema::JSONSchema::options()
        .with_draft(jsonschema::Draft::Draft7)
        .compile(&schema)
        .expect("the schema compiles");
    let violations: Vec<String> = match validator.validate(&manifest) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.map(|e| e.to_string()).collect(),
    };
    assert!(violations.is_empty(), "{violations:?}\n{manifest}");

    assert!(
        manifest.get("rejected").is_none(),
        "a set names no one rejected document: {manifest}"
    );
    let rejected = manifest["rejected_documents"]
        .as_array()
        .unwrap_or_else(|| panic!("the rejected document is named: {manifest}"));
    assert_eq!(rejected.len(), 1, "{manifest}");
    assert_eq!(rejected[0]["spec"], "W3C SCXML 5.8");
    assert_eq!(rejected[0]["name"], "stubbed");
    assert!(
        rejected[0]["document"]
            .as_str()
            .is_some_and(|d| d.ends_with("stubbed.scxml")),
        "{manifest}"
    );
}

/// Swift places every forge unit at the root: its units are the files of one
/// module, which names each type of each unit, so no import line asks for a
/// directory. The documents are two CBOR codecs of sce-build's fixtures, one
/// importing an event schema and one an enum, reached by the walk.
///
/// Turns red if `forge_unit_dir` stops answering Swift (a run of these
/// documents panicked there until 2026-11-18, `generate --with-imports -l
/// swift`, with the CBOR pin's capture), or places a Swift unit below the root.
#[test]
fn swift_places_every_forge_unit_beside_the_others() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cbor_codec");
    let tmp = tempfile::tempdir().expect("temp dir");
    let out = tmp.path().join("out");
    let run = generate_documents(
        &[
            fixtures.join("codec_cbor_record_list.scxml"),
            fixtures.join("codec_cbor_signed_enum.scxml"),
        ],
        &out,
        "swift",
        &[],
    );
    succeeded(&run, "the Swift run");
    let written = artifacts(&run, &out);
    each_once(&written);
    let units: BTreeSet<&String> = written
        .iter()
        .filter(|path| path.ends_with(".swift"))
        .collect();
    let below_the_root: Vec<&&String> = units.iter().filter(|path| path.contains('/')).collect();
    assert!(
        below_the_root.is_empty(),
        "a Swift unit below the root: {below_the_root:?}"
    );
    for unit in [
        "CodecCborRecordList.swift",
        "CborCausalEntry.swift",
        "CodecCborSignedEnum.swift",
        "CborSignedStatus.swift",
    ] {
        assert!(
            units.iter().any(|name| name.as_str() == unit),
            "{unit}, a document the run named or reached, was not written: {written:?}"
        );
    }
    for path in &written {
        assert!(out.join(path).is_file(), "{path} was not written");
    }
}

#[test]
fn several_documents_without_the_flag_are_refused() {
    let tmp = project();
    let src = tmp.path().join("src");
    let run = Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .arg(src.join("closure_machine.scxml"))
        .arg(src.join("algorithm_outer.scxml"))
        .args(["-l", "rust", "--output-dir"])
        .arg(tmp.path().join("out"))
        .output()
        .expect("run sce-codegen");
    assert_eq!(run.status.code(), Some(20), "{}", stderr(&run));
    assert_eq!(record(&run)["code"], "cli/usage");
}

/// A codec document of one four-byte frame that imports nothing, named
/// `simple_frame`.
const SIMPLE_FRAME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="codec" sce:default-endian="big" name="simple_frame">
  <datamodel>
    <data id="msgId" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="length" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <data id="payload" sce:type="uint16" sce:byte="2" sce:bit-size="16"/>
  </datamodel>
</scxml>
"#;

/// `SIMPLE_FRAME` written into a source directory of `tmp`, and its path.
fn simple_frame(tmp: &Path) -> PathBuf {
    let src = tmp.join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    let document = src.join("simple_frame.scxml");
    fs::write(&document, SIMPLE_FRAME).expect("write the codec");
    document
}

/// The function `pub fn {name}(cursor: &mut SceReader<..` of the Rust codec
/// `simple_frame` written below `out`: the line before its signature and the
/// line after it, trimmed. The codec is built as a value, so its body read is
/// `read`, or `read_inline` where it is hot, and the one generated function of
/// that signature.
fn around_the_read(out: &Path, name: &str) -> (String, String) {
    let head = format!("pub fn {name}(cursor: &mut SceReader<");
    let found: Vec<(String, String)> = tree(out)
        .into_iter()
        .filter(|(path, _)| path.ends_with(".rs"))
        .flat_map(|(_, bytes)| {
            let code = String::from_utf8_lossy(&bytes).into_owned();
            let lines: Vec<String> = code.lines().map(str::to_string).collect();
            lines
                .iter()
                .enumerate()
                .filter(|(_, line)| line.trim_start().starts_with(&head))
                .map(|(at, _)| {
                    let before = at
                        .checked_sub(1)
                        .map(|before| lines[before].trim().to_string())
                        .unwrap_or_default();
                    let after = lines
                        .get(at + 1)
                        .map(|after| after.trim().to_string())
                        .unwrap_or_default();
                    (before, after)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(
        found.len(),
        1,
        "the run wrote one `{name}` of simple_frame: {found:?}"
    );
    found.into_iter().next().unwrap_or_default()
}

/// `--inline-decode-for` names a codec of the set, by its document's stem: its
/// body is printed in the form held in place, `#[inline(always)]`, and in its
/// entry point, which is the body itself and no call of the form held in place,
/// placed by the sites that call it, none here; a run that names none prints
/// the body in the entry point, left to the compiler, and no form held in place
/// (docs/adr/0137, docs/adr/0140).
#[test]
fn a_codec_named_hot_is_printed_in_its_form_held_in_place() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let codec = simple_frame(tmp.path());

    let plain = tmp.path().join("plain");
    let run = generate_documents(std::slice::from_ref(&codec), &plain, "rust", &[]);
    succeeded(&run, "the run that names no codec");
    let (before, plain_first) = around_the_read(&plain, "read");
    assert!(
        !before.starts_with("#[inline"),
        "the read of a body no site reads carries `{before}` with no codec named"
    );
    assert!(
        !tree(&plain)
            .values()
            .any(|bytes| String::from_utf8_lossy(bytes).contains("_inline")),
        "the run that names no codec printed a form held in place"
    );

    let hot = tmp.path().join("hot");
    let run = generate_documents(
        std::slice::from_ref(&codec),
        &hot,
        "rust",
        &["--inline-decode-for", "simple_frame"],
    );
    succeeded(&run, "the run that names simple_frame");
    let (before, held_first) = around_the_read(&hot, "read_inline");
    assert_eq!(
        before, "#[inline(always)]",
        "the body of the codec named is not held in place"
    );
    assert_eq!(
        held_first, plain_first,
        "the form held in place of the codec named does not begin as its body does"
    );
    let (before, after) = around_the_read(&hot, "read");
    assert!(
        !before.starts_with("#[inline"),
        "the entry point of a body no site reads carries `{before}`"
    );
    assert_eq!(
        after, plain_first,
        "the entry point of the codec named is not its body, as the run that names none \
         prints it"
    );
}

/// A frame that embeds the codec `body` under the alias `codec_x_body`, and, with
/// `other_as_body`, the codec `other` under the alias `body`, written into a
/// source directory of `tmp` with the codecs it imports, and its path.
fn aliased_frame(tmp: &Path, other_as_body: bool) -> PathBuf {
    let src = tmp.join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    let codec = |name: &str, imports: &str, datamodel: &str| {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <scxml xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" \
             sce:kind=\"codec\" sce:default-endian=\"big\" name=\"{name}\">\n{imports}  \
             <datamodel>\n{datamodel}  </datamodel>\n</scxml>\n"
        )
    };
    fs::write(
        src.join("body.scxml"),
        codec(
            "body",
            "",
            "    <sce:field id=\"value\" sce:type=\"uint64\" sce:byte=\"0\" sce:bit-size=\"vle\"/>\n",
        ),
    )
    .expect("write body");
    fs::write(
        src.join("other.scxml"),
        codec(
            "other",
            "",
            "    <data id=\"n\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"8\"/>\n",
        ),
    )
    .expect("write other");
    let (imports, second) = if other_as_body {
        (
            "  <sce:import src=\"body.scxml\" kind=\"codec\" as=\"codec_x_body\"/>\n  \
             <sce:import src=\"other.scxml\" kind=\"codec\" as=\"body\"/>\n",
            "    <sce:embed id=\"second\" type=\"body\" sce:byte=\"2\"/>\n",
        )
    } else {
        (
            "  <sce:import src=\"body.scxml\" kind=\"codec\" as=\"codec_x_body\"/>\n",
            "",
        )
    };
    let frame = src.join("frame.scxml");
    fs::write(
        &frame,
        codec(
            "frame",
            imports,
            &format!(
                "    <sce:field id=\"tag\" sce:type=\"uint8\" sce:byte=\"0\" sce:bit-size=\"8\"/>\n    \
                 <sce:embed id=\"first\" type=\"codec_x_body\" sce:byte=\"1\"/>\n{second}"
            ),
        ),
    )
    .expect("write frame");
    frame
}

/// The Rust a run wrote below `out` for the document `stem`, every file of it
/// joined.
fn rust_of(out: &Path, stem: &str) -> String {
    let file = format!("{stem}.rs");
    let code: Vec<String> = tree(out)
        .into_iter()
        .filter(|(path, _)| path.ends_with(&file))
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    assert!(!code.is_empty(), "the run wrote no {file}");
    code.join("\n")
}

/// `--inline-decode-for` names a codec by the alias an import of the set gives
/// it as well as by its stem: the codec the alias names is hot, read held in
/// place with its ZInt, and the frame that imports it, not named, calls its
/// entry point (docs/adr/0140).
#[test]
fn a_codec_named_by_an_import_alias_is_hot() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let frame = aliased_frame(tmp.path(), false);
    let out = tmp.path().join("out");
    let run = generate_documents(
        std::slice::from_ref(&frame),
        &out,
        "rust",
        &["--inline-decode-for", "codec_x_body"],
    );
    succeeded(&run, "the run that names body by its alias");
    let body = rust_of(&out, "body");
    assert!(
        body.contains("cursor.read_vle_u64_inline()") && body.contains("_inline("),
        "the codec the alias names is not printed held in place:\n{body}"
    );
    let frame = rust_of(&out, "frame");
    assert!(
        !frame.contains("_inline"),
        "the frame, which is not named, calls a form held in place:\n{frame}"
    );
}

/// A name that is the stem of one codec of the set and an alias an import gives
/// another names two codecs, and is refused, by its own code and before any
/// document of the set is written (docs/adr/0140).
#[test]
fn a_name_of_two_codecs_is_refused_before_anything_is_written() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let frame = aliased_frame(tmp.path(), true);
    let out = tmp.path().join("out");
    let run = generate_documents(
        std::slice::from_ref(&frame),
        &out,
        "rust",
        &["--inline-decode-for", "body"],
    );
    assert!(
        !run.status.success(),
        "a run naming two codecs by one name succeeded: {}",
        stderr(&run)
    );
    let refusal = record(&run);
    assert_eq!(
        refusal["code"], "codegen/inline-decode-codec-ambiguous",
        "{refusal}"
    );
    let message = refusal["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("'body'") && message.contains("body, other"),
        "the refusal names the name and the codecs it names: {refusal}"
    );
    assert!(
        !out.exists() || tree(&out).is_empty(),
        "the refused run wrote {:?}",
        tree(&out).keys().collect::<Vec<_>>()
    );
}

/// A name that is no codec of the set is refused, by its own code and before
/// any document of the set is written: a name misspelt would otherwise leave
/// the hot read it meant out of line with no word said (docs/adr/0139).
#[test]
fn a_name_that_is_no_codec_of_the_set_is_refused_before_anything_is_written() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let codec = simple_frame(tmp.path());
    let out = tmp.path().join("out");
    let run = generate_documents(
        std::slice::from_ref(&codec),
        &out,
        "rust",
        &["--inline-decode-for", "simple_frame,simple_fram"],
    );
    assert!(
        !run.status.success(),
        "a run naming no codec of its set succeeded: {}",
        stderr(&run)
    );
    let refusal = record(&run);
    assert_eq!(
        refusal["code"], "codegen/inline-decode-codec-not-in-set",
        "{refusal}"
    );
    let message = refusal["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("'simple_fram'") && message.contains("its codecs are simple_frame"),
        "the refusal names the name and the set's codecs: {refusal}"
    );
    assert!(
        !out.exists() || tree(&out).is_empty(),
        "the refused run wrote {:?}",
        tree(&out).keys().collect::<Vec<_>>()
    );
}

/// What the unit of a codec holds where its value states its layout to a table
/// (docs/adr/0180, D3), where it is written by one (D1), and where the size
/// model chose its form (docs/adr/0203).
const LAYOUT: &str = "::sce_forge_runtime::table::TableType for";
const TABLE_WRITE: &str = "::sce_forge_runtime::table::write";
const NOTE: &str = "by the size model (docs/adr/0203):";

/// `--cold-codecs` hands the set's build the form of its codecs off the hot path
/// (docs/adr/0180, D1; docs/adr/0203): a run that gives none writes what
/// `tables` writes; `printed` writes no codec by a table and no unit that states
/// a layout; `smaller` says in each cold codec's unit the answer the library's
/// size model gives the same set.
#[test]
fn the_form_of_the_codecs_off_the_hot_path_is_the_runs_to_name() {
    const HOT: &str = "codec_zenoh_msg_put";
    let request = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources/codec_zenoh_request.scxml");
    let tmp = tempfile::tempdir().expect("temp dir");
    let written = |label: &str, form: &[&str]| -> PathBuf {
        let out = tmp.path().join(label);
        let lists = [&["--inline-decode-for", HOT][..], form].concat();
        let run = generate_documents(std::slice::from_ref(&request), &out, "rust", &lists);
        succeeded(&run, label);
        out
    };
    let holds = |out: &Path, text: &str| {
        tree(out)
            .values()
            .any(|bytes| String::from_utf8_lossy(bytes).contains(text))
    };

    let unnamed = written("unnamed", &[]);
    let tables = written("tables", &["--cold-codecs", "tables"]);
    assert_eq!(
        tree(&unnamed),
        tree(&tables),
        "a run that names no form writes otherwise than one that names tables"
    );
    assert!(holds(&tables, TABLE_WRITE) && holds(&tables, LAYOUT));
    assert!(!holds(&tables, NOTE));

    let printed = written("printed", &["--cold-codecs", "printed"]);
    for absent in [TABLE_WRITE, LAYOUT, NOTE] {
        assert!(
            !holds(&printed, absent),
            "the printed tree holds `{absent}`"
        );
    }

    let smaller = written("smaller", &["--cold-codecs", "smaller"]);
    assert!(holds(&smaller, LAYOUT), "the smaller tree states no layout");
    let sites = BodyReadSites::of_documents(&[request.display().to_string()], &[], |_| false);
    let lists = sites
        .hot_codecs([HOT])
        .unwrap_or_else(|e| panic!("{HOT} is a codec of the set: {e}"));
    let mut cold = 0;
    for size in lists.sizes() {
        cold += 1;
        let unit = rust_of(&smaller, &size.codec);
        assert!(
            unit.contains(&format!("{NOTE} {size}.")),
            "the unit of {} does not say the library's answer ({size}):\n{unit}",
            size.codec
        );
        assert_eq!(
            unit.contains(TABLE_WRITE),
            size.table,
            "{} is not in the form its unit says ({size}):\n{unit}",
            size.codec
        );
    }
    assert!(cold > 0, "the request's set holds a cold codec");
}

/// A form of the cold codecs means nothing where the run names no hot roots,
/// since every codec of such a set is printed: it is refused, not ignored.
#[test]
fn a_form_of_the_cold_codecs_is_refused_of_a_run_that_names_no_hot_roots() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let codec = simple_frame(tmp.path());
    let out = tmp.path().join("out");
    let run = generate_documents(
        std::slice::from_ref(&codec),
        &out,
        "rust",
        &["--cold-codecs", "smaller"],
    );
    assert!(!run.status.success(), "the run succeeded: {}", stderr(&run));
    assert!(
        stderr(&run).contains("--inline-decode-for"),
        "the refusal does not name what is missing: {}",
        stderr(&run)
    );
    assert!(!out.exists() || tree(&out).is_empty());
}

/// `--inline-chain` names a chain, and that chain alone has its loop at its
/// site, whether `--inline-decode-for` names its codec or none: a run that
/// names the codec hot and not the chain prints the rule of a chain walked by
/// the one walk of its set (docs/adr/0225, D7, eleventh amendment). A chain the
/// codec has not, and one of a codec generated without its view, are refused by
/// a code of their own and before anything is written.
///
/// Turns red where the run drops a name `--inline-chain` gives, asks its codec
/// to be hot, or takes a name that holds no loop anywhere.
#[test]
fn a_chain_is_walked_in_place_only_where_the_run_names_it() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let envelope = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tests/forge/resources/codec_zenoh_ext_envelope.scxml");
    let run_with = |place: &str, extra: &[&str]| {
        let out = tmp.path().join(place);
        let run = generate_documents(std::slice::from_ref(&envelope), &out, "rust", extra);
        (out, run)
    };
    let hot = ["--views", "--inline-decode-for", "codec_zenoh_ext_envelope"];
    let chain = "codec_zenoh_ext_envelope.extensions";

    let (out, run) = run_with("hot", &hot);
    succeeded(&run, "the run that names the codec");
    let shared = rust_of(&out, "codec_zenoh_ext_envelope");
    assert!(
        !shared.contains("Straight"),
        "a chain the run does not name has its loop at its site:\n{shared}"
    );

    let named = ["--inline-chain", chain];
    let no_root = ["--views", "--inline-decode-for"];
    for (place, extra) in [
        ("named_hot", [&hot[..], &named].concat()),
        ("named_cold", [&no_root[..], &named].concat()),
    ] {
        let (out, run) = run_with(place, &extra);
        succeeded(&run, "the run that names the chain");
        let in_place = rust_of(&out, "codec_zenoh_ext_envelope");
        assert!(
            in_place.contains("::Straight::of(")
                && in_place.contains("walked in place (`--inline-chain`)"),
            "the chain the run names has no loop at its site, or does not say so \
             ({place}):\n{in_place}"
        );
    }

    for (place, extra, says) in [
        (
            "no_chain",
            [
                &hot[..],
                &["--inline-chain", "codec_zenoh_ext_envelope.entries"],
            ]
            .concat(),
            "extensions",
        ),
        (
            "no_view",
            vec!["--inline-decode-for", "--inline-chain", chain],
            "without its view",
        ),
    ] {
        let (out, run) = run_with(place, &extra);
        assert!(
            !run.status.success(),
            "a run naming no chain to hold in place succeeded: {}",
            stderr(&run)
        );
        let refusal = record(&run);
        assert_eq!(
            refusal["code"], "codegen/inline-chain-not-walkable",
            "{refusal}"
        );
        let message = refusal["message"].as_str().unwrap_or_default();
        assert!(
            message.contains(extra[extra.len() - 1]) && message.contains(says),
            "the refusal names the chain and why: {refusal}"
        );
        assert!(
            !out.exists() || tree(&out).is_empty(),
            "the refused run wrote {:?}",
            tree(&out).keys().collect::<Vec<_>>()
        );
    }
}

/// A run that names both (docs/adr/0225, D7; docs/adr/0203): the codec of a
/// chain `--inline-chain` names is printed, the loop at its site, whatever form
/// `--cold-codecs` gives the others, and each of the others is written as in the
/// run that keeps that codec printed by its own name (`--printed`). Its form is
/// none the size model chooses, so its unit states no size.
///
/// Turns red where a form `--cold-codecs` names reaches the codec of a named
/// chain, or where the name of a chain changes the form of a codec beside it.
#[test]
fn a_chain_walked_in_place_leaves_the_other_cold_codecs_the_form_the_run_names() {
    const CODEC: &str = "codec_zenoh_ext_envelope";
    const OTHERS: [&str; 4] = [
        "codec_zenoh_ext_entry",
        "codec_zenoh_ext_unit",
        "codec_zenoh_ext_zbuf",
        "codec_zenoh_ext_zint",
    ];
    let chain = format!("{CODEC}.extensions");
    let envelope = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../tests/forge/resources/{CODEC}.scxml"));
    let tmp = tempfile::tempdir().expect("temp dir");
    for (form, laid_out, sized) in [
        ("tables", true, false),
        ("printed", false, false),
        ("smaller", true, true),
    ] {
        let written = |list: &str, name: &str| -> PathBuf {
            let out = tmp.path().join(form).join(list);
            let run = generate_documents(
                std::slice::from_ref(&envelope),
                &out,
                "rust",
                &[
                    "--views",
                    "--inline-decode-for=",
                    "--cold-codecs",
                    form,
                    list,
                    name,
                ],
            );
            succeeded(&run, &format!("{list} {name} of a tree of {form}"));
            out
        };
        let named = written("--inline-chain", &chain);
        let kept = written("--printed", CODEC);

        let unit = rust_of(&named, CODEC);
        assert!(
            unit.contains("::Straight::of("),
            "{form}: the chain the run names has no loop at its site:\n{unit}"
        );
        for absent in [LAYOUT, TABLE_WRITE, NOTE] {
            assert!(
                !unit.contains(absent),
                "{form}: the codec of the chain the run names holds `{absent}`:\n{unit}"
            );
        }
        for other in OTHERS {
            assert_eq!(
                rust_of(&named, other),
                rust_of(&kept, other),
                "{form}: {other} is written otherwise where {CODEC} is kept printed for its \
                 chain than where the run keeps it printed by name"
            );
        }
        let other = rust_of(&named, "codec_zenoh_ext_zbuf");
        assert_eq!(
            (other.contains(LAYOUT), other.contains(NOTE)),
            (laid_out, sized),
            "{form}: a codec off the hot path is not in the form the run names:\n{other}"
        );
    }
}

#[test]
fn orchestrate_takes_a_standard_document_by_its_library_name() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let out = tmp.path().join("out");
    let run = Command::new(codegen())
        .args([
            "--error-format",
            "json",
            "orchestrate",
            "--document",
            "sce:std/time/is_leap_year.scxml",
            "-l",
            "rust",
            "--output-dir",
        ])
        .arg(&out)
        .output()
        .expect("run sce-codegen");
    succeeded(&run, "orchestrate over a standard document");
    assert!(
        out.join("is_leap_year.rs").is_file(),
        "the standard algorithm was not generated: {:?}",
        tree(&out).keys().collect::<Vec<_>>()
    );
}

/// A deploy whose one machine is the design's statechart.
const DEPLOY: &str = r#"
version: "1.0"
topology:
  host:
    machines:
      closure_machine:
        source: closure_machine.scxml
"#;

/// `sce-codegen --error-format json <command>`, each of `documents` named
/// with `--document`, `-l <language>`, then `extra`: `orchestrate` or
/// `check` over the set they name.
fn over_the_set(command: &str, documents: &[PathBuf], language: &str, extra: &[&str]) -> Output {
    let mut run = Command::new(codegen());
    run.args(["--error-format", "json", command]);
    for document in documents {
        run.arg("--document").arg(document);
    }
    run.args(["-l", language])
        .args(extra)
        .output()
        .expect("run sce-codegen")
}

fn utf8(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 path")
}

#[test]
fn orchestrate_with_imports_generates_every_document_a_deployed_set_reaches() {
    let tmp = project();
    let deploy = tmp.path().join("src").join("deploy.yaml");
    fs::write(&deploy, DEPLOY).expect("write the deploy");
    let out = tmp.path().join("out");

    let run = over_the_set(
        "orchestrate",
        &[machine(tmp.path())],
        "rust",
        &[
            "--with-imports",
            "--deploy",
            utf8(&deploy),
            "--output-dir",
            utf8(&out),
        ],
    );
    succeeded(&run, "orchestrate --deploy --with-imports");
    let written = artifacts_of(&run, &out, "orchestrate");
    each_once(&written);
    for name in FORGE_UNITS {
        let file = format!("{name}.rs");
        assert!(
            written.contains(&file) && out.join(&file).is_file(),
            "{file}, a document the set reaches and the caller never named, was not \
             generated: {written:?}"
        );
    }
    assert!(
        written.contains(&"closure_machine_sm.rs".to_string()),
        "{written:?}"
    );

    // The control: the same set without the flag is the one document named.
    let alone = tmp.path().join("alone");
    let run = over_the_set(
        "orchestrate",
        &[machine(tmp.path())],
        "rust",
        &["--deploy", utf8(&deploy), "--output-dir", utf8(&alone)],
    );
    succeeded(&run, "orchestrate --deploy");
    for name in ["outer_pick", "days_from_civil", "rpc_status"] {
        assert!(
            !alone.join(format!("{name}.rs")).exists(),
            "{name} was generated by a set that does not take what it reaches"
        );
    }
}

/// The provenance lines of `text`: each `// source: ` line and the
/// `// source-hash: ` line, in the order they are written.
fn provenance(text: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(text)
        .lines()
        .filter(|line| line.starts_with("// source: ") || line.starts_with("// source-hash: "))
        .map(str::to_string)
        .collect()
}

/// ADR 0094 section 4, amended 2026-12-06: a unit is headed by the documents it
/// is generated from whichever run writes it, so `orchestrate --with-imports`
/// heads the machine and every forge unit it reaches with the lines `generate
/// --with-imports` heads them with, and the enum the machine and its event
/// schema both import names its own document alone. Red if `orchestrate` heads
/// every file by every document of its set, or computes a unit's documents by
/// a rule of its own.
#[test]
fn orchestrate_heads_each_unit_as_generate_with_imports_heads_it() {
    let tmp = project();
    let generated = tmp.path().join("generated");
    succeeded(
        &generate(tmp.path(), &generated, "rust", &[]),
        "generate --with-imports",
    );
    let orchestrated = tmp.path().join("orchestrated");
    succeeded(
        &over_the_set(
            "orchestrate",
            &[machine(tmp.path())],
            "rust",
            &["--with-imports", "--output-dir", utf8(&orchestrated)],
        ),
        "orchestrate --with-imports",
    );
    let by_generate = tree(&generated);
    let by_orchestrate = tree(&orchestrated);

    let units = FORGE_UNITS
        .iter()
        .map(|name| format!("{name}.rs"))
        .chain(std::iter::once("closure_machine_sm.rs".to_string()));
    for file in units {
        let set = provenance(
            by_orchestrate
                .get(&file)
                .unwrap_or_else(|| panic!("orchestrate wrote no {file}")),
        );
        let alone = provenance(
            by_generate
                .get(&file)
                .unwrap_or_else(|| panic!("generate wrote no {file}")),
        );
        assert!(
            set.iter().any(|line| line.starts_with("// source-hash: ")),
            "{file} carries a source-hash: {set:?}"
        );
        assert_eq!(
            set, alone,
            "{file}: the set heads the unit otherwise than its own run"
        );
    }
    assert_eq!(
        provenance(&by_orchestrate["enum_level.rs"])
            .iter()
            .filter_map(|line| line.strip_prefix("// source: "))
            .collect::<Vec<_>>(),
        ["enum_level.scxml"],
        "the enum two documents of the set import names its own document alone"
    );
}

#[test]
fn orchestrate_with_imports_takes_a_document_named_and_reached_once() {
    let tmp = project();
    let outer = tmp.path().join("src").join("algorithm_outer.scxml");
    // The outer algorithm named twice and reached by the machine, and a
    // standard algorithm named by its library name and reached through
    // another standard one.
    let named = [
        machine(tmp.path()),
        outer.clone(),
        outer,
        PathBuf::from("sce:std/time/is_leap_year.scxml"),
    ];

    let reached = tmp.path().join("reached");
    let run = over_the_set(
        "orchestrate",
        &[machine(tmp.path())],
        "rust",
        &["--with-imports", "--output-dir", utf8(&reached)],
    );
    succeeded(&run, "orchestrate --with-imports over the machine");
    let reached_files: BTreeSet<String> = artifacts_of(&run, &reached, "orchestrate")
        .into_iter()
        .collect();

    let both = tmp.path().join("both");
    let run = over_the_set(
        "orchestrate",
        &named,
        "rust",
        &["--with-imports", "--output-dir", utf8(&both)],
    );
    succeeded(
        &run,
        "orchestrate --with-imports over documents also reached",
    );
    let written = artifacts_of(&run, &both, "orchestrate");
    each_once(&written);
    assert_eq!(
        written.into_iter().collect::<BTreeSet<String>>(),
        reached_files,
        "naming a document the set reaches adds no member to it"
    );

    // The control: without the flag a document named twice is two members
    // declaring one name.
    let refused = over_the_set(
        "orchestrate",
        &named,
        "rust",
        &["--output-dir", utf8(&tmp.path().join("refused"))],
    );
    assert!(
        !refused.status.success(),
        "a set naming one document twice was generated without the flag"
    );
    assert_eq!(
        record(&refused)["code"],
        "manifest/duplicate-document-name",
        "{}",
        stderr(&refused)
    );
}

#[test]
fn a_set_refuses_a_reached_document_with_the_route_to_it() {
    let tmp = project();
    break_inner(tmp.path());
    let documents = [machine(tmp.path())];
    let out = tmp.path().join("out");

    let run = over_the_set(
        "orchestrate",
        &documents,
        "rust",
        &["--with-imports", "--output-dir", utf8(&out)],
    );
    refused_in_inner_with_its_route(&run, "orchestrate --with-imports");

    let run = over_the_set("check", &documents, "rust", &["--with-imports"]);
    refused_in_inner_with_its_route(&run, "check --with-imports");

    // The control: the set of the machine alone never generates the inner
    // algorithm, so nothing refuses it.
    succeeded(
        &over_the_set("check", &documents, "rust", &[]),
        "check over the machine alone",
    );
}

#[test]
fn a_set_with_imports_refuses_a_child_it_would_not_generate() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let src = tmp.path().join("src");
    fs::create_dir_all(&src).expect("create the source directory");
    fs::write(src.join("worker.scxml"), plain_statechart("worker", "")).expect("write");
    let parent = src.join("parent_machine.scxml");
    fs::write(
        &parent,
        plain_statechart(
            "parent_machine",
            "    <invoke type=\"scxml\" src=\"worker.scxml\"/>\n",
        ),
    )
    .expect("write");
    let out = tmp.path().join("out");
    let documents = [parent];

    for (command, extra) in [
        (
            "orchestrate",
            vec!["--with-imports", "--output-dir", utf8(&out)],
        ),
        ("check", vec!["--with-imports"]),
    ] {
        let run = over_the_set(command, &documents, "rust", &extra);
        assert_eq!(
            run.status.code(),
            Some(20),
            "{command}: a child the set would not generate is a usage refusal: {}",
            stderr(&run)
        );
        let refusal = record(&run);
        assert_eq!(refusal["code"], "cli/usage", "{command}: {refusal}");
        assert_eq!(
            reached_from_chain(&refusal)
                .into_iter()
                .map(|(file, _)| file)
                .collect::<Vec<_>>(),
            ["parent_machine.scxml"],
            "{command}: reached from the parent's <invoke>: {refusal}"
        );
        assert!(!out.exists(), "{command}: the refused run wrote");
    }
}

/// `check` of the machine alone judges every document its imports reach, as
/// `generate --with-imports` generates each: the inner algorithm's own
/// generation refuses it, and the check fails with the record that run gives,
/// the route to the algorithm carried.
#[test]
fn check_of_a_lone_document_refuses_what_generate_with_imports_refuses() {
    let check = |tmp: &Path| {
        Command::new(codegen())
            .args(["--error-format", "json", "check"])
            .arg(machine(tmp))
            .args(["-l", "rust"])
            .output()
            .expect("run sce-codegen")
    };
    // The control: every document of the closure generates, and checks.
    let whole = project();
    succeeded(
        &check(whole.path()),
        "check of a design whose closure generates",
    );

    let tmp = project();
    break_inner(tmp.path());
    let generated = generate(tmp.path(), &tmp.path().join("out"), "rust", &[]);
    let checked = check(tmp.path());
    refused_in_inner_with_its_route(&checked, "check of the machine alone");
    assert_eq!(
        checked.status.code(),
        generated.status.code(),
        "check: {}\ngenerate: {}",
        stderr(&checked),
        stderr(&generated)
    );
    let (checked, generated) = (record(&checked), record(&generated));
    for field in ["code", "message", "location", "related"] {
        assert_eq!(
            checked[field], generated[field],
            "{field}: check {checked}\ngenerate {generated}"
        );
    }
}

#[test]
fn check_with_imports_is_refused_on_a_lone_document() {
    let tmp = project();
    let run = Command::new(codegen())
        .args(["--error-format", "json", "check"])
        .arg(machine(tmp.path()))
        .args(["--with-imports", "-l", "rust"])
        .output()
        .expect("run sce-codegen");
    assert_eq!(run.status.code(), Some(20), "{}", stderr(&run));
    assert_eq!(record(&run)["code"], "cli/usage", "{}", stderr(&run));
}

/// docs/adr/0213, step 8d: the machine `sm` spells its state
/// `x_0j.min_bytes` as the constant its enum `sm_state_x_0j` spells the
/// variant `min_bytes`, and a run that generates both for C11 is refused,
/// naming the identifier and both documents.
#[test]
fn generate_with_imports_refuses_two_documents_that_write_one_c_identifier() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let machine = tmp.path().join("sm.scxml");
    fs::write(
        &machine,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="x_0j.min_bytes" datamodel="sce-static" name="sm">
  <sce:import kind="enum" src="sm_state_x_0j.scxml" as="Bytes"/>
  <datamodel>
    <data id="bytes" sce:type="enum:Bytes" expr="Bytes.low" sce:direction="out"/>
  </datamodel>
  <state id="x_0j.min_bytes">
    <transition event="go" target="done"/>
  </state>
  <final id="done"/>
</scxml>
"#,
    )
    .expect("write the machine");
    fs::write(
        tmp.path().join("sm_state_x_0j.scxml"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="enum" name="sm_state_x_0j" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="min_bytes" value="1"/>
      <sce:variant name="low" value="2"/>
    </data>
  </datamodel>
</scxml>
"#,
    )
    .expect("write the enum");
    let run = Command::new(codegen())
        .args(["--error-format", "json", "generate"])
        .arg(&machine)
        .args(["--with-imports", "-l", "c11", "--output-dir"])
        .arg(tmp.path().join("out"))
        .output()
        .expect("run sce-codegen");
    assert!(
        !run.status.success(),
        "the two documents were generated together: {}",
        stderr(&run)
    );
    let refusal = record(&run);
    assert_eq!(
        refusal["code"],
        "manifest/c-identifier-collision",
        "{}",
        stderr(&run)
    );
    let message = refusal["message"].as_str().unwrap_or_default();
    for named in [
        "'SM_STATE_X_0J_MIN_BYTES'",
        "sm.scxml",
        "sm_state_x_0j.scxml",
    ] {
        assert!(message.contains(named), "`{named}` in: {message}");
    }
}
