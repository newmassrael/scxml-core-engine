// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A suite runs a Kotlin module's build only where that build is of the tree the suite stands in.
//!
//! A module's build directory outlives the tree it was built from: a checkout that is used again
//! keeps it. A suite that took the jar lying there compiled this tree's generated code against an
//! older runtime, and was red for a name that runtime did not have yet. A green one would have said
//! as little. So the build records what it made and what it made it from, and the suites take the
//! jars through one reader, which holds the record to the tree (`common::kotlin_product`); and the
//! forge runtime, which `kotlinc` alone builds, each suite builds itself, under a name that is the
//! digest of what it is made from (`common::kotlin::forge_runtime_jar`).
//!
//! What is asked here is the reader's answer for each way a checkout moves on after a build, that
//! the name of the forge runtime's jar moves with everything that decides it, that no suite finds a
//! jar by its place instead, and that the gate that runs the suites builds every module that
//! records. That the two sides of a record agree is what that gate shows: it runs the suites over
//! the records its own builds wrote, and counts a refused one as a failure.

use sce_repository_tests as common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use common::generator_sources::{files as generator_sources, rust_files_under, test_files};
use common::kotlin::{forge_runtime_key, jvm_target_args};
use common::kotlin_product::{jars, project_of, sha256, FORM, GRADLE, RECORD, TASK};

/// The module of the checkouts made here, whose project has another name than its directory.
const MODULE: &str = "apps/server";

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package's parent is the repository root")
        .to_path_buf()
}

/// A checkout with one module built in it, and a jar that lies outside it as a dependency does in
/// Gradle's home.
struct Built {
    checkout: tempfile::TempDir,
    home: tempfile::TempDir,
}

impl Built {
    /// The files the build reads: the settings, a file of the directory every build reads, the
    /// module's build and its source.
    const SOURCES: [&'static str; 4] = [
        "settings.gradle.kts",
        "gradle/versions.toml",
        "apps/server/build.gradle.kts",
        "apps/server/src/main/Main.kt",
    ];

    const JAR: &'static str = "apps/server/build/made/server.jar";

    /// The checkout after a build of the module. A test lies beside the source, which is no part of
    /// a jar.
    fn new() -> Self {
        let built = Self {
            checkout: tempfile::tempdir().expect("a checkout"),
            home: tempfile::tempdir().expect("a home"),
        };
        built.write(
            "settings.gradle.kts",
            "include(\":the-server\")\nproject(\":the-server\").projectDir = file(\"apps/server\")\n",
        );
        built.write("gradle/versions.toml", "kotlin = 2\n");
        built.write("apps/server/build.gradle.kts", "plugins {}\n");
        built.write("apps/server/src/main/Main.kt", "fun main() {}\n");
        built.write("apps/server/src/test/MainTest.kt", "class MainTest\n");
        built.write(Self::JAR, "the server's jar");
        std::fs::write(built.dependency(), "a dependency's jar").expect("write a jar");
        built.record(&built.lines());
        built
    }

    fn root(&self) -> &Path {
        self.checkout.path()
    }

    fn dependency(&self) -> PathBuf {
        self.home.path().join("dependency.jar")
    }

    fn write(&self, path: &str, text: &str) {
        let at = self.root().join(path);
        std::fs::create_dir_all(at.parent().expect("a file has a directory"))
            .expect("make a directory");
        std::fs::write(at, text).expect("write a file");
    }

    fn remove(&self, path: &str) {
        std::fs::remove_file(self.root().join(path)).expect("remove a file");
    }

    /// The lines of the record a build of what is in the checkout now writes.
    fn lines(&self) -> Vec<String> {
        let digest = |path: &Path| sha256(&std::fs::read(path).expect("read a file"));
        let mut lines = vec![
            FORM.to_string(),
            format!(
                "jar\t{}\t{}",
                digest(&self.root().join(Self::JAR)),
                Self::JAR
            ),
            format!(
                "jar\t{}\t{}",
                digest(&self.dependency()),
                self.dependency().display()
            ),
            "under\tapps/server/src".to_string(),
            "under\tgradle".to_string(),
            "apart\tapps/server/src/test".to_string(),
        ];
        lines.extend(
            Self::SOURCES
                .iter()
                .map(|path| format!("source\t{}\t{path}", digest(&self.root().join(path)))),
        );
        lines
    }

    fn record(&self, lines: &[String]) {
        self.write(&format!("{MODULE}/{RECORD}"), &(lines.join("\n") + "\n"));
    }

    fn jars(&self) -> Result<Vec<PathBuf>, String> {
        jars(self.root(), MODULE, None)
    }

    /// That the build is refused because of `why`, naming the module and the command that builds it.
    fn refused(&self, why: &str) {
        let expected = format!(
            "{MODULE} is not built from this tree: {why} (run `{GRADLE} :the-server:{TASK}`)"
        );
        assert_eq!(self.jars(), Err(expected));
    }
}

/// The jars a build made are taken in the order of its classpath while the checkout is as the build
/// read it, wherever each lies.
#[test]
fn a_build_of_this_tree_gives_its_jars_in_the_order_of_the_classpath() {
    let built = Built::new();
    assert_eq!(
        built.jars(),
        Ok(vec![built.root().join(Built::JAR), built.dependency()])
    );
}

/// A source that changed, one that is gone and one that was added each refuse the build by the
/// file's name, and more than one say how many.
#[test]
fn a_build_is_refused_by_the_source_that_moved_since() {
    for path in Built::SOURCES.into_iter().skip(1) {
        let built = Built::new();
        built.write(path, "another text\n");
        built.refused(&format!("{path} has changed since its build"));

        let built = Built::new();
        built.remove(path);
        built.refused(&format!("{path} is gone since its build"));
    }

    let built = Built::new();
    built.write("apps/server/src/main/deep/Added.kt", "class Added\n");
    built.refused("apps/server/src/main/deep/Added.kt is new since its build");

    let built = Built::new();
    built.write("gradle/versions.toml", "kotlin = 3\n");
    built.write("apps/server/src/main/Main.kt", "fun main() = Unit\n");
    built.write("gradle/added.gradle.kts", "\n");
    built.refused("apps/server/src/main/Main.kt has changed since its build, one of 3 files");
}

/// The settings decide every module's build, so a change of them refuses it, as any source does.
#[test]
fn a_build_is_refused_by_a_change_of_the_settings() {
    let built = Built::new();
    let settings = std::fs::read_to_string(built.root().join("settings.gradle.kts"))
        .expect("read the settings");
    built.write(
        "settings.gradle.kts",
        &format!("{settings}include(\":other\")\n"),
    );
    built.refused("settings.gradle.kts has changed since its build");
}

/// A test of the module is no part of its jar: a changed, a removed and an added one leave the build
/// what it was.
#[test]
fn a_build_stands_when_a_test_of_its_module_moves() {
    let built = Built::new();
    built.write("apps/server/src/test/MainTest.kt", "class Other\n");
    built.write("apps/server/src/test/AddedTest.kt", "class AddedTest\n");
    assert_eq!(built.jars().map(|jars| jars.len()), Ok(2));
    built.remove("apps/server/src/test/MainTest.kt");
    assert_eq!(built.jars().map(|jars| jars.len()), Ok(2));
}

/// A jar another build put in its place, and one that is gone, refuse the build, in the checkout and
/// outside it.
#[test]
fn a_build_is_refused_when_a_jar_is_not_the_one_it_made() {
    let built = Built::new();
    built.write(Built::JAR, "another build's jar");
    built.refused(&format!("{} is not the jar its build made", Built::JAR));
    built.remove(Built::JAR);
    built.refused(&format!("{}, which its build made, is gone", Built::JAR));

    let built = Built::new();
    let dependency = built.dependency();
    std::fs::remove_file(&dependency).expect("remove a jar");
    built.refused(&format!(
        "{}, which its build made, is gone",
        dependency.display()
    ));
}

/// No record is no build, whatever lies in the module's build directory, and a text that is no
/// record is refused as one.
#[test]
fn a_build_without_a_record_is_refused() {
    let record = format!("{MODULE}/{RECORD}");
    let built = Built::new();
    built.remove(&record);
    built.refused(&format!("{record} is not there"));

    let whole = built.lines();
    let without = |field: &str| -> Vec<String> {
        whole
            .iter()
            .filter(|line| !line.starts_with(&format!("{field}\t")))
            .cloned()
            .collect()
    };
    let mut other_form = whole.clone();
    other_form[0] = "sce-product-record 0".to_string();
    let mut other_line = whole.clone();
    other_line.push("jar\tone-field-short".to_string());
    for (lines, why) in [
        (Vec::new(), format!("is not of the form `{FORM}`")),
        (other_form, format!("is not of the form `{FORM}`")),
        (
            other_line,
            "has a line no record has: \"jar\\tone-field-short\"".to_string(),
        ),
        (without("jar"), "names no jar".to_string()),
        (without("source"), "names no source".to_string()),
        (without("under"), "names no source".to_string()),
    ] {
        built.record(&lines);
        built.refused(&format!("{record} {why}"));
    }
}

/// A module that compiles code the generator wrote is this tree's only where this tree's generator
/// wrote it, and a module that has none is asked for none.
#[test]
fn a_build_is_refused_when_another_generator_wrote_a_part_of_it() {
    let built = Built::new();
    assert!(
        jars(built.root(), MODULE, Some("this")).is_err_and(|why| why.contains(
            "the generator that wrote a part of it is [], and this tree's is [\"this\"]"
        ))
    );
    let mut lines = built.lines();
    lines.push("generator\tthis".to_string());
    built.record(&lines);
    assert_eq!(
        jars(built.root(), MODULE, Some("this")).map(|jars| jars.len()),
        Ok(2)
    );
    for (asked, answer) in [
        (
            Some("another"),
            "is [\"this\"], and this tree's is [\"another\"]",
        ),
        (None, "is [\"this\"], and this tree's is []"),
    ] {
        let why = jars(built.root(), MODULE, asked).expect_err("another generator wrote it");
        assert!(why.contains(answer), "{asked:?} was refused as: {why}");
    }
}

/// The name the forge runtime's jar is kept under moves with all that decides the jar, so one built
/// from anything else is never found by it.
#[test]
fn the_forge_runtimes_jar_is_named_by_all_it_is_made_from() {
    let source = |path: &str, text: &str| (path.to_string(), text.as_bytes().to_vec());
    let arguments = jvm_target_args();
    let sources = [source("a.kt", "class A"), source("b.kt", "class B")];
    let key = forge_runtime_key("kotlinc 2", &arguments, &sources);
    assert_eq!(key, forge_runtime_key("kotlinc 2", &arguments, &sources));

    let other_arguments = [arguments[0].clone(), format!("{}1", arguments[1])];
    let others = [
        forge_runtime_key("kotlinc 3", &arguments, &sources),
        forge_runtime_key("kotlinc 2", &other_arguments, &sources),
        forge_runtime_key(
            "kotlinc 2",
            &arguments,
            &[source("a.kt", "class C"), source("b.kt", "class B")],
        ),
        forge_runtime_key(
            "kotlinc 2",
            &arguments,
            &[source("c.kt", "class A"), source("b.kt", "class B")],
        ),
        forge_runtime_key("kotlinc 2", &arguments, &sources[..1]),
        // The same characters, parted otherwise between a path and its text.
        forge_runtime_key(
            "kotlinc 2",
            &arguments,
            &[source("a.ktclass A", ""), source("b.kt", "class B")],
        ),
    ];
    let distinct: BTreeSet<&String> = others.iter().chain([&key]).collect();
    assert_eq!(distinct.len(), others.len() + 1, "{key} beside {others:?}");
}

/// Where Gradle puts a module's jars and its distribution, and the directories of its cache's own
/// layout under its home, each spelled in two halves so that this file does not hold what it looks
/// for.
const PLACES: [&str; 4] = [
    concat!("build", "/libs"),
    concat!("build", "/install"),
    concat!("modules", "-2"),
    concat!("files", "-2.1"),
];

/// No suite finds a jar where Gradle happened to put one. A module's jars are taken by the record its
/// build wrote, which says whether they are this tree's; a path into the cache guesses Gradle's home
/// and a version besides, and that guess found nothing in the container a gate runs in.
#[test]
fn no_suite_finds_a_jar_by_its_place() {
    let root = repo_root();
    let mut files = generator_sources(&root);
    files.extend(test_files(&root));
    let crates = root.join("backends/rust");
    for entry in std::fs::read_dir(&crates).expect("read backends/rust") {
        // What the crates' tests share lies beside the crates.
        let path = entry.expect("a directory entry").path();
        let tests = if path.ends_with("test-support") {
            path
        } else {
            path.join("tests")
        };
        if tests.is_dir() {
            files.extend(rust_files_under(&tests));
        }
    }
    for helper in [
        "sce-repository-tests/src/kotlin.rs",
        "backends/rust/test-support/shared_library.rs",
        "backends/rust/world/tests/common/kotlin.rs",
        "backends/rust/peer-capi/tests/a_c_abi_is_what_the_lanes_call_and_replays_the_recorded_scenario.rs",
    ] {
        assert!(
            files.contains(&root.join(helper)),
            "the walk did not reach {helper}"
        );
    }
    let mut found = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        for (index, line) in text.lines().enumerate() {
            if PLACES.iter().any(|place| line.contains(place)) {
                found.push(format!("{}:{}: {}", path.display(), index + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a suite takes a jar by where Gradle puts it; take the ones the module's build recorded, \
         through common::kotlin_product:\n{}",
        found.join("\n")
    );
}

/// The Gradle script the modules record through, from the root of the repository.
const SCRIPT: &str = "gradle/sce-product-record.gradle.kts";

/// The gate that runs the suites builds every module that records what they run, and names no module
/// that does not: one it left out would be refused there as built from another tree or from none.
#[test]
fn the_gate_builds_every_module_that_records_its_product() {
    let root = repo_root();
    let modules = root.join("backends/kotlin");
    let recording: BTreeSet<String> = std::fs::read_dir(&modules)
        .expect("read backends/kotlin")
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|module| {
            std::fs::read_to_string(module.join("build.gradle.kts")).is_ok_and(|build| {
                build
                    .lines()
                    .any(|line| line.starts_with("apply(") && line.contains(SCRIPT))
            })
        })
        .map(|module| {
            let directory = module
                .strip_prefix(&root)
                .expect("the module is in the tree")
                .to_string_lossy()
                .into_owned();
            format!("{}:{TASK}", project_of(&root, &directory))
        })
        .collect();
    let gate = std::fs::read_to_string(root.join("scripts/gates/workspace-tests.sh"))
        .expect("read the gate's script");
    let built: BTreeSet<String> = gate
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .filter(|word| word.starts_with(':') && word.ends_with(&format!(":{TASK}")))
        .map(str::to_string)
        .collect();
    assert_eq!(built, recording);
    assert!(
        recording.contains(&format!(":sce-kotlin-runtime:{TASK}")),
        "the scan of the modules broke: {recording:?}"
    );
}

/// What a refusal says to run is there to be run.
#[test]
fn a_refusal_names_a_command_of_this_tree() {
    assert!(
        repo_root().join(GRADLE).is_file(),
        "a refused build says to run {GRADLE}, which is not there"
    );
}

/// The script and the reader have one name for the task, the file and the form, and one for each
/// field of a line.
#[test]
fn the_build_and_the_reader_name_a_record_alike() {
    let script = std::fs::read_to_string(repo_root().join(SCRIPT)).expect("read the script");
    let code: Vec<&str> = script
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let file = RECORD
        .strip_prefix("build/")
        .expect("below the build directory");
    let mut named = vec![
        format!("(\"{TASK}\")"),
        format!("\"{file}\""),
        format!("\"{FORM}\""),
    ];
    named.extend(
        ["generator", "jar", "under", "apart", "source"]
            .iter()
            .map(|field| format!("\"{field}\\t")),
    );
    for name in named {
        assert!(
            code.iter().any(|line| line.contains(&name)),
            "{SCRIPT} does not write {name}"
        );
    }
}
