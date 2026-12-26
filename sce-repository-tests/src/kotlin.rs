// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one way a suite starts `kotlinc`, the one jar a suite compiles generated
//! forge code against ([`forge_runtime_jar`]), and the one classpath a suite runs
//! a machine on the Kotlin runtime with ([`runtime_classpath`]).
//!
//! A generated Kotlin file is compiled against the runtimes, whose Gradle builds
//! make them for the JVM their `jvmToolchain(N)` names. kotlinc left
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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use super::kotlin_product;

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

/// The repository root: the parent of this package's directory.
fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the package's parent is the repository root")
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

/// The Kotlin statechart runtime, the module whose build the suites take a classpath from.
const RUNTIME_MODULE: &str = "backends/kotlin/runtime";

/// The classpath the Kotlin statechart runtime's build resolved, in its order: the
/// runtime's own jar, then every jar it needs at run time, each where Gradle
/// put it, as the build recorded it from this tree ([`kotlin_product::jars`]).
/// Where it has no such record, what is missing and the command that builds it:
/// the caller skips by that.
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
/// When the first jar of the record is not the runtime's own.
pub fn runtime_classpath() -> Result<Vec<PathBuf>, String> {
    let root = repository_root();
    let jars = kotlin_product::jars(&root, RUNTIME_MODULE, None)?;
    assert!(
        jars[0].starts_with(root.join(RUNTIME_MODULE)),
        "the first jar the build of {RUNTIME_MODULE} records, {}, is not the runtime's own",
        jars[0].display()
    );
    Ok(jars)
}

/// The Kotlin statechart runtime's own jar, the first of [`runtime_classpath`],
/// for a suite that compiles generated machines against it and runs none.
pub fn runtime_jar() -> Result<PathBuf, String> {
    runtime_classpath().map(|mut jars| jars.swap_remove(0))
}

/// The Kotlin forge runtime as one jar, for a suite that compiles or runs
/// generated code on it: this tree's sources ([`forge_runtime_sources`]),
/// compiled by the `kotlinc` at `compiler`.
///
/// The suite builds it rather than take the one the runtime's Gradle build
/// makes. That one lies in the module's build directory, which a checkout that
/// is used again keeps, so it was of whatever tree Gradle last ran on, and a
/// suite that found it by its place compiled this tree's generated code against
/// an older runtime ("unresolved reference", for a name the runtime had gained
/// since). The runtime's sources need nothing but the standard library, so
/// `kotlinc` alone builds them, and a suite that has it needs no Gradle.
///
/// The jar is kept in `scratch` under a name that is the digest of everything it
/// is made from ([`forge_runtime_key`]), so a run takes it from an earlier one
/// only where a build would make it again, and no run finds one of other sources.
/// Cargo names a directory for that to a test it compiles and to no library, so
/// the test hands its own on: `env!("CARGO_TARGET_TMPDIR")`, which every test
/// of its package has in common.
///
/// The tests of one program that ask for the same jar build it once: a second
/// waits for the first.
///
/// # Panics
///
/// When the compiler does not run or refuses the runtime.
pub fn forge_runtime_jar(compiler: impl AsRef<Path>, scratch: impl AsRef<Path>) -> PathBuf {
    /// The jar of each compiler and directory.
    static BUILT: Mutex<BTreeMap<(PathBuf, PathBuf), PathBuf>> = Mutex::new(BTreeMap::new());
    let (compiler, scratch) = (compiler.as_ref(), scratch.as_ref());
    BUILT
        .lock()
        .expect("no test has failed while it built the jar")
        .entry((compiler.to_owned(), scratch.to_owned()))
        .or_insert_with(|| build_forge_runtime(compiler, scratch))
        .clone()
}

fn build_forge_runtime(compiler: &Path, scratch: &Path) -> PathBuf {
    let root = repository_root();
    let paths = forge_runtime_sources();
    assert!(
        paths.len() >= 8,
        "implausibly few runtime sources ({paths:?}); the scan broke"
    );
    let sources: Vec<(String, Vec<u8>)> = paths
        .iter()
        .map(|path| {
            let name = path.strip_prefix(&root).expect("a source is in the tree");
            let text =
                std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (name.to_string_lossy().into_owned(), text)
        })
        .collect();
    let kept = scratch.join("kotlin-forge-runtime");
    let jar = kept
        .join(forge_runtime_key(
            &compiler_version(compiler),
            &jvm_target_args(),
            &sources,
        ))
        .join("forge-runtime.jar");
    if jar.is_file() {
        return jar;
    }
    // Built aside and moved into its place whole, so a run beside this one
    // finds the jar or none, and never a part of it.
    std::fs::create_dir_all(jar.parent().expect("the jar has a directory"))
        .expect("create the directory the jar is kept in");
    let aside = tempfile::tempdir_in(&kept).expect("a scratch directory beside the jar's");
    let built = aside.path().join("forge-runtime.jar");
    let output = kotlinc(compiler)
        .arg("-d")
        .arg(&built)
        .args(&paths)
        .output()
        .unwrap_or_else(|e| panic!("run {}: {e}", compiler.display()));
    assert!(
        output.status.success() && built.is_file(),
        "the Kotlin forge runtime does not build:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::rename(&built, &jar).unwrap_or_else(|e| panic!("keep {}: {e}", jar.display()));
    jar
}

/// What the `kotlinc` at `compiler` says of itself: its version and that of the
/// JVM it runs on.
fn compiler_version(compiler: &Path) -> String {
    let output = Command::new(compiler)
        .arg("-version")
        .output()
        .unwrap_or_else(|e| panic!("run {} -version: {e}", compiler.display()));
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.status.success() && !said.trim().is_empty(),
        "{} -version answers no version: {said}",
        compiler.display()
    );
    said
}

/// The name a forge runtime jar is kept under: the digest of all that decides
/// it, which is what the compiler says of itself, the arguments it is given and
/// each source by its path and its text. Each part is preceded by its length,
/// so no two lists of parts are one text.
pub fn forge_runtime_key(
    compiler: &str,
    arguments: &[String],
    sources: &[(String, Vec<u8>)],
) -> String {
    let mut parts: Vec<&[u8]> = vec![compiler.as_bytes()];
    parts.extend(arguments.iter().map(|argument| argument.as_bytes()));
    for (path, text) in sources {
        parts.push(path.as_bytes());
        parts.push(text);
    }
    let mut whole = Vec::new();
    for part in parts {
        whole.extend_from_slice(&(part.len() as u64).to_le_bytes());
        whole.extend_from_slice(part);
    }
    kotlin_product::sha256(&whole)
}
