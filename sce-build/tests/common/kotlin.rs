// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one way a suite starts `kotlinc`, and the one classpath a suite runs a
//! machine on the Kotlin runtime with ([`runtime_classpath`]).
//!
//! A generated Kotlin file is compiled against the runtimes Gradle builds, and
//! Gradle builds them for the JVM their `jvmToolchain(N)` names. kotlinc left
//! to its own default writes JVM 1.8 bytecode, and refuses to inline a
//! runtime function built for a later target into it ("cannot inline bytecode
//! built with JVM target 17 into bytecode that is being built with JVM target
//! 1.8"): every generated decode that calls the forge runtime's inline
//! `valueOr` was refused so, 48 times in one run. A suite that compiled
//! without the jar was not refused, and was compiling for a JVM nothing ships.
//!
//! So every suite compiles at the target the runtimes' builds declare, read
//! from those builds rather than from a second literal here that a raise of the
//! toolchain would leave behind.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The Gradle builds of the runtimes a generated file is compiled against,
/// relative to the repository root: the forge runtime a codec calls and the
/// statechart runtime a machine runs on.
const RUNTIME_BUILDS: [&str; 2] = [
    "backends/kotlin/forge-runtime/build.gradle.kts",
    "backends/kotlin/runtime/build.gradle.kts",
];

/// The JVM target the Kotlin runtimes are built for: the `N` of the
/// `jvmToolchain(N)` each runtime's Gradle build declares. Two builds that
/// declare different targets have no one target a file compiled against both
/// can take, so that is a failure here and not a choice.
pub fn jvm_target() -> String {
    let root = repository_root();
    let targets: Vec<(&str, String)> = RUNTIME_BUILDS
        .iter()
        .map(|build| {
            let text = std::fs::read_to_string(root.join(build))
                .unwrap_or_else(|e| panic!("read {build}: {e}"));
            let target = declared_toolchain(&text)
                .unwrap_or_else(|| panic!("{build} declares no `jvmToolchain(N)`"));
            (*build, target)
        })
        .collect();
    let first = targets[0].1.clone();
    assert!(
        targets.iter().all(|(_, target)| *target == first),
        "the Kotlin runtimes are built for different JVM targets: {targets:?}"
    );
    first
}

/// The repository root: `sce-build`'s parent.
fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build's parent is the repository root")
        .to_path_buf()
}

/// The common sources of the Kotlin forge runtime, relative to the repository
/// root: `com.sce.forge.runtime` as every platform has it.
const FORGE_RUNTIME_COMMON: &str = "backends/kotlin/forge-runtime/src/commonMain";

/// Every source of the Kotlin forge runtime's common code, sorted: the whole of
/// what a generated file can name of `com.sce.forge.runtime`. It imports
/// nothing but the standard library, so kotlinc compiles it beside the
/// generated files with nothing else. A suite compiles all of it rather than
/// the files it knows a generated file names today: a list falls behind the
/// first time the printer names another part of the runtime, as one that held
/// `Codec.kt` alone did when a bounded text began to measure itself by `Utf8`.
pub fn forge_runtime_sources() -> Vec<PathBuf> {
    let mut found = Vec::new();
    kotlin_files(&repository_root().join(FORGE_RUNTIME_COMMON), &mut found);
    found.sort();
    found
}

/// Every `.kt` file under `dir`, into `found`.
fn kotlin_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            kotlin_files(&path, found);
        } else if path.extension().is_some_and(|e| e == "kt") {
            found.push(path);
        }
    }
}

/// The `N` of the first `jvmToolchain(N)` in the Gradle build `text`, where
/// `N` is a number.
fn declared_toolchain(text: &str) -> Option<String> {
    const CALL: &str = "jvmToolchain(";
    let after = &text[text.find(CALL)? + CALL.len()..];
    let target = after[..after.find(')')?].trim();
    if !target.is_empty() && target.chars().all(|c| c.is_ascii_digit()) {
        Some(target.to_string())
    } else {
        None
    }
}

/// `kotlinc` at `path`, compiling at the runtimes' JVM target
/// ([`jvm_target`]); the caller adds the rest of its arguments.
pub fn kotlinc(path: impl AsRef<Path>) -> Command {
    let mut command = Command::new(path.as_ref());
    command.args(jvm_target_args());
    command
}

/// The arguments that set the JVM target, for a suite that hands its
/// arguments to a runner of its own rather than building the command here.
pub fn jvm_target_args() -> [String; 2] {
    ["-jvm-target".to_string(), jvm_target()]
}

/// The report the Kotlin runtime's Gradle build writes of the classpath a JVM
/// program that runs on the runtime is started with, relative to the
/// repository root: `writeJvmRuntimeClasspath` in
/// `backends/kotlin/runtime/build.gradle.kts`.
pub const RUNTIME_CLASSPATH_REPORT: &str =
    "backends/kotlin/runtime/build/jvm-runtime-classpath.txt";

/// The Gradle task that writes [`RUNTIME_CLASSPATH_REPORT`], for the message of
/// a suite that skips without it.
pub const RUNTIME_CLASSPATH_TASK: &str = ":sce-kotlin-runtime:writeJvmRuntimeClasspath";

/// The build directory of the Kotlin runtime, relative to the repository root:
/// where the runtime's own jar, the report's first entry, is.
const RUNTIME_BUILD_DIRECTORY: &str = "backends/kotlin/runtime/build";

/// The classpath the Kotlin runtime's build resolved, in its order: the
/// runtime's own jar, then every jar it needs at run time, each where Gradle
/// put it. `None` when the build has not written its report; the caller skips,
/// naming [`RUNTIME_CLASSPATH_TASK`].
///
/// A suite takes a JVM classpath from here and from nowhere else. Only Gradle
/// knows where it keeps a dependency: its user home is `GRADLE_USER_HOME` or
/// the JVM's `user.home`, which the JDK reads from the account database and not
/// from `$HOME`, and a dependency's version is the one resolution chose, not
/// the one the version catalog names. A suite that looked under `$HOME/.gradle`
/// for the version `gradle/libs.versions.toml` names found nothing in the
/// container a gate runs in, beside a Gradle that had just resolved that jar.
///
/// # Panics
///
/// When the report is there and is not a classpath ([`read_classpath_report`]),
/// or its first entry is not under the runtime's build directory.
pub fn runtime_classpath() -> Option<Vec<PathBuf>> {
    let root = repository_root();
    let report = root.join(RUNTIME_CLASSPATH_REPORT);
    let text = match std::fs::read_to_string(&report) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("read {}: {e}", report.display()),
    };
    let entries = read_classpath_report(&text).unwrap_or_else(|why| {
        panic!(
            "{}: {why}; run `./gradlew {RUNTIME_CLASSPATH_TASK}` again",
            report.display()
        )
    });
    let build = root.join(RUNTIME_BUILD_DIRECTORY);
    assert!(
        entries[0].starts_with(&build),
        "{}: the first entry, {}, is not the runtime's own jar under {}",
        report.display(),
        entries[0].display(),
        build.display()
    );
    Some(entries)
}

/// The entries of a classpath report as the build writes it: one path a line,
/// each absolute and naming a file that is there. Anything else is refused, so
/// a report is the build's account of a classpath or no classpath at all: a
/// relative path would be read against whatever directory a suite runs in, and
/// a path that names no file is a report older than the build it describes.
pub fn read_classpath_report(text: &str) -> Result<Vec<PathBuf>, String> {
    let entries: Vec<PathBuf> = text
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect();
    if entries.is_empty() {
        return Err("the report names no entry".to_string());
    }
    for entry in &entries {
        if !entry.is_absolute() {
            return Err(format!(
                "the entry {} is not an absolute path",
                entry.display()
            ));
        }
        if !entry.is_file() {
            return Err(format!("the entry {} is not a file", entry.display()));
        }
    }
    Ok(entries)
}
